use std::{
    env, fs,
    io::Write,
    path::Path,
    process::Command,
    thread,
    time::{Duration, Instant},
};

const PREFIX: &str = ".living-room-update-";
const TICKET: &str = "--living-room-update=";
const BACKUP: &str = "previous.exe";
const WRITE_ERROR: &str = "Folder not writable";
const RESTART_ERROR: &str = "Restart failed";

pub fn restart(exe: &[u8]) -> Result<(), &'static str> {
    let path = env::current_exe().map_err(|_| WRITE_ERROR)?;
    let mut command = Command::new(&path);
    if env::args_os().any(|a| a == "--windowed") {
        command.arg("--windowed");
    }
    replace(&path, exe, command)
}

fn replace(path: &Path, exe: &[u8], mut command: Command) -> Result<(), &'static str> {
    // Stay on the installation volume. Windows permits renaming a running image
    // but cannot delete it until the old process exits.
    let stage = tempfile::Builder::new()
        .prefix(PREFIX)
        .rand_bytes(16)
        .tempdir_in(path.parent().ok_or(WRITE_ERROR)?)
        .map_err(|_| WRITE_ERROR)?;
    let next = stage.path().join("new.exe");
    let backup = stage.path().join(BACKUP);
    let ready = stage.path().join("ready");
    {
        let mut file = fs::File::create_new(&next).map_err(|_| WRITE_ERROR)?;
        file.write_all(exe)
            .and_then(|_| file.sync_all())
            .map_err(|_| "Cannot save update")?;
    }
    #[cfg(all(test, unix))]
    fs::set_permissions(&next, fs::metadata(path).unwrap().permissions()).unwrap();
    let name = stage
        .path()
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(WRITE_ERROR)?;
    command.arg(format!("{TICKET}{name}"));
    fs::File::create_new(stage.path().join("pending")).map_err(|_| WRITE_ERROR)?;
    fs::rename(path, &backup).map_err(|_| "Launcher locked")?;
    // From here, never let TempDir cleanup delete our only working copy.
    let stage = stage.keep();
    let result = fs::rename(&next, path)
        .and_then(|_| command.spawn())
        .and_then(|mut child| {
            let start = Instant::now();
            loop {
                if child.try_wait()?.is_some() {
                    return Ok(false);
                }
                if ready.is_file() {
                    let _ = fs::remove_file(&ready);
                    return Ok(true);
                }
                if start.elapsed() >= Duration::from_secs(30) {
                    // Only stop the replacement we launched, never an existing app.
                    child.kill()?;
                    child.wait()?;
                    return Ok(false);
                }
                thread::sleep(Duration::from_millis(50));
            }
        });
    if matches!(result, Ok(true)) {
        return Ok(());
    }
    // Move a failed new build out of the way before restoring the old one.
    if path.exists() && fs::rename(path, &next).is_err() {
        return Err("Backup in update folder");
    }
    fs::rename(&backup, path).map_err(|_| "Backup in update folder")?;
    let _ = fs::remove_dir_all(stage);
    Err(RESTART_ERROR)
}

// Called by the new copy only after eframe has initialized the window and artwork.
// The argument is a single random directory name, never an arbitrary path.
pub fn finish_restart() -> bool {
    let Some(name) = env::args_os()
        .filter_map(|a| a.into_string().ok())
        .find_map(|a| a.strip_prefix(TICKET).map(str::to_owned))
    else {
        return false;
    };
    let Ok(path) = env::current_exe() else {
        return false;
    };
    finish(&path, &name)
}

fn finish(path: &Path, name: &str) -> bool {
    if !name
        .strip_prefix(PREFIX)
        .is_some_and(|token| token.len() == 16 && token.bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        return false;
    }
    let Some(parent) = path.parent() else {
        return false;
    };
    let stage = parent.join(name);
    let backup = stage.join(BACKUP);
    let ready = stage.join("ready");
    if !stage.symlink_metadata().is_ok_and(|m| m.is_dir())
        || !backup.is_file()
        || fs::rename(stage.join("pending"), &ready).is_err()
    {
        return false;
    }
    // Wait for acknowledgement and the old process to release the executable
    // (and its global hotkey). A cleanup problem must never block startup forever.
    for _ in 0..100 {
        if !ready.exists() && fs::remove_file(&backup).is_ok() {
            let _ = fs::remove_dir(&stage);
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_launch_restores_the_previous_executable() {
        let folder = tempfile::tempdir().unwrap();
        let app = folder.path().join("living-room.exe");
        fs::write(&app, b"old").unwrap();
        let result = replace(
            &app,
            b"new",
            Command::new(folder.path().join("missing.exe")),
        );
        assert_eq!(result, Err(RESTART_ERROR));
        assert_eq!(fs::read(&app).unwrap(), b"old");
        assert_eq!(folder.path().read_dir().unwrap().count(), 1);
        assert!(!finish(&app, "../somewhere"));
    }

    #[test]
    fn running_launcher_can_replace_itself_and_restart() {
        // Run both sides of the actual handoff in disposable copies of this test binary.
        // This exercises Windows' image locking without opening a window in CI.
        const TEST: &str =
            "updates::install::tests::running_launcher_can_replace_itself_and_restart";
        let test_binary = env::current_exe().unwrap();
        let dir = test_binary.parent().unwrap();
        if env::args().any(|s| s.starts_with(TICKET)) {
            assert!(finish_restart());
            fs::write(dir.join("restarted"), b"ok").unwrap();
            return;
        }
        if test_binary.file_name().unwrap() == "test launcher.exe" {
            let image = fs::read(&test_binary).unwrap();
            let mut command = Command::new(&test_binary);
            command.args(["--exact", TEST, "--"]);
            replace(&test_binary, &image, command).unwrap();
            return;
        }

        let folder = tempfile::tempdir().unwrap();
        let app = folder.path().join("test launcher.exe");
        fs::copy(&test_binary, &app).unwrap();
        let output = Command::new(&app).args(["--exact", TEST]).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        for _ in 0..100 {
            if folder.path().join("restarted").exists() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(fs::read(folder.path().join("restarted")).unwrap(), b"ok");
        assert!(app.is_file());
        assert_eq!(folder.path().read_dir().unwrap().count(), 2);
    }
}
