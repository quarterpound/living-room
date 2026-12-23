mod install;
mod package;

use eframe::egui::{Context, OpenUrl, ViewportCommand};
use semver::Version;
use std::{io::Read, sync::mpsc, thread};

pub use install::finish_restart;

const LATEST: &str = "https://api.github.com/repos/quarterpound/living-room/releases/latest";
const PACKAGE: &str = "LivingRoom-Windows-x64.zip";
const INVALID: &str = "Invalid release";
type Check = Result<Option<Release>, &'static str>;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Release {
    version: Version,
    size: u64,
    sha256: [u8; 32],
}

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Checking(mpsc::Receiver<Check>),
    Current,
    Available(Release),
    Downloading(u8, mpsc::Receiver<Download>),
    Installing(mpsc::Receiver<Result<(), &'static str>>),
    Failed(&'static str),
}

enum Download {
    Progress(u8),
    Finished(Result<Vec<u8>, &'static str>),
}

#[derive(Default)]
pub struct Updates(State);

impl Updates {
    pub fn select(&mut self, ctx: &Context) {
        match &self.0 {
            State::Checking(_) | State::Downloading(..) | State::Installing(_) => return,
            State::Available(release) => {
                if !cfg!(all(windows, target_arch = "x86_64")) {
                    ctx.open_url(OpenUrl::new_tab(format!(
                        "{}/releases/tag/v{}",
                        env!("CARGO_PKG_REPOSITORY"),
                        release.version
                    )));
                    return;
                }
                let release = release.clone();
                let (tx, rx) = mpsc::channel();
                self.0 = State::Downloading(0, rx);
                let ctx = ctx.clone();
                thread::spawn(move || {
                    let result = package::download(&release, |percent| {
                        let sent = tx.send(Download::Progress(percent)).is_ok();
                        ctx.request_repaint();
                        sent
                    });
                    let _ = tx.send(Download::Finished(result));
                    ctx.request_repaint();
                });
                return;
            }
            _ => {}
        }
        let (tx, rx) = mpsc::channel();
        self.0 = State::Checking(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(check());
            ctx.request_repaint();
        });
    }

    pub fn busy(&self) -> bool {
        matches!(self.0, State::Downloading(..) | State::Installing(_))
    }

    pub fn can_cancel(&self) -> bool {
        matches!(self.0, State::Downloading(..))
    }

    pub fn cancel(&mut self) {
        if self.can_cancel() {
            // Dropping the receiver also prevents a completed download from being installed.
            self.0 = State::Idle;
        }
    }

    pub fn poll(&mut self, ctx: &Context) {
        use mpsc::TryRecvError::{Disconnected, Empty};
        self.0 = match &mut self.0 {
            State::Checking(rx) => match rx.try_recv() {
                Ok(Ok(Some(release))) => State::Available(release),
                Ok(Ok(None)) => State::Current,
                Ok(Err(error)) => State::Failed(error),
                Err(Empty) => return,
                Err(Disconnected) => State::Failed("Check interrupted"),
            },
            State::Downloading(percent, rx) => loop {
                match rx.try_recv() {
                    Ok(Download::Progress(value)) => *percent = value,
                    Ok(Download::Finished(Ok(exe))) => {
                        let (tx, rx) = mpsc::channel();
                        let ctx = ctx.clone();
                        thread::spawn(move || {
                            let _ = tx.send(install::restart(&exe));
                            ctx.request_repaint();
                        });
                        break State::Installing(rx);
                    }
                    Ok(Download::Finished(Err(error))) => break State::Failed(error),
                    Err(Empty) => return,
                    Err(Disconnected) => break State::Failed("Download interrupted"),
                }
            },
            State::Installing(rx) => match rx.try_recv() {
                Ok(Ok(())) => {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    State::Current
                }
                Ok(Err(error)) => State::Failed(error),
                Err(Empty) => return,
                Err(Disconnected) => State::Failed("Install interrupted"),
            },
            _ => return,
        };
    }

    pub fn row(&self) -> (&'static str, String) {
        match &self.0 {
            State::Idle => ("Check for updates", "GitHub".into()),
            State::Checking(_) => ("Checking for updates…", String::new()),
            State::Current => ("Check for updates", "Up to date".into()),
            State::Available(release) => {
                let label = if cfg!(all(windows, target_arch = "x86_64")) {
                    "Download & restart"
                } else {
                    "View release on GitHub"
                };
                (label, format!("v{}", release.version))
            }
            State::Downloading(100, _) => ("Verifying update…", String::new()),
            State::Downloading(percent, _) => ("Downloading update", format!("{percent}%")),
            State::Installing(_) => ("Installing & restarting…", String::new()),
            State::Failed(error) => ("Check again", error.to_string()),
        }
    }

    pub fn progress(&self) -> f32 {
        if let State::Downloading(percent, _) = &self.0 {
            f32::from(*percent) / 100.0
        } else {
            1.0
        }
    }
}

fn request(url: &str) -> minreq::Request {
    minreq::get(url)
        .with_header(
            "User-Agent",
            concat!("Living-Room/", env!("CARGO_PKG_VERSION")),
        )
        .with_follow_redirects(false)
        .with_max_headers_size(32 * 1024)
}

fn check() -> Check {
    latest(env!("CARGO_PKG_VERSION"))
}

fn latest(installed: &str) -> Check {
    let response = request(LATEST)
        .with_header("Accept", "application/vnd.github+json")
        .with_timeout(10)
        .send_lazy()
        .map_err(|_| "Cannot reach GitHub")?;
    match response.status_code {
        200 => {
            let release =
                serde_json::from_reader(Read::take(response, 512 * 1024)).map_err(|_| INVALID)?;
            compare(&release, installed)
        }
        403 | 429 => Err("Try again later"),
        404 => Err("No release found"),
        _ => Err("GitHub unavailable"),
    }
}

fn compare(release: &serde_json::Value, installed: &str) -> Check {
    let tag = release["tag_name"]
        .as_str()
        .and_then(|name| name.strip_prefix('v'))
        .ok_or(INVALID)?;
    let version = Version::parse(tag).map_err(|_| INVALID)?;
    if release["draft"] != false
        || release["prerelease"] != false
        || !version.pre.is_empty()
        || !version.build.is_empty()
    {
        return Err(INVALID);
    }
    if version
        .cmp_precedence(&Version::parse(installed).map_err(|_| INVALID)?)
        .is_le()
    {
        return Ok(None);
    }
    let asset = release["assets"]
        .as_array()
        .and_then(|assets| {
            assets
                .iter()
                .find(|a| a["name"] == PACKAGE && a["state"] == "uploaded")
        })
        .ok_or("Windows build pending")?;
    let size = asset["size"]
        .as_u64()
        .filter(|v| (1..=package::MAX_DOWNLOAD).contains(v))
        .ok_or(INVALID)?;
    let hex = asset["digest"]
        .as_str()
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("No valid checksum")?;
    // The length and all hex digits have been validated above.
    let sha256 = std::array::from_fn(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap());
    Ok(Some(Release {
        version,
        size,
        sha256,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release() -> serde_json::Value {
        json!({"tag_name":"v0.10.0", "draft":false, "prerelease":false,
            "assets":[{"name":PACKAGE,"state":"uploaded","size":1234, "digest": format!("sha256:{}", "AB".repeat(32))}]})
    }

    #[test]
    fn compares_numeric_versions_without_offering_downgrades() {
        let update = compare(&release(), "0.9.9").unwrap().unwrap();
        assert_eq!(update.version, Version::new(0, 10, 0));
        assert_eq!(update.sha256, [0xab; 32]);
        assert_eq!(compare(&release(), "0.10.0"), Ok(None));
        assert_eq!(compare(&release(), "1.0.0"), Ok(None));
    }

    #[test]
    fn requires_a_stable_release_with_a_finished_windows_build() {
        for tag in ["v1.0.0-rc.2", "not-a-version", "v2.0.0/other", "v1.0.0+dev"] {
            let mut item = release();
            item["tag_name"] = json!(tag);
            assert!(compare(&item, "0.1.0").is_err());
        }
        for field in ["draft", "prerelease"] {
            let mut item = release();
            item[field] = json!(true);
            assert!(compare(&item, "0.1.0").is_err());
        }
        for (field, value) in [
            ("state", json!("new")),
            ("name", json!("wrong.zip")),
            ("size", json!(0)),
            ("size", json!(package::MAX_DOWNLOAD + 1)),
            ("digest", json!(null)),
            ("digest", json!("sha256:1234")),
            ("digest", json!(format!("sha256:{}", "gg".repeat(32)))),
        ] {
            let mut item = release();
            item["assets"][0][field] = value;
            assert!(compare(&item, "0.1.0").is_err());
        }
    }

    #[test]
    fn checking_never_installs_and_cancelling_discards_the_download() {
        let ctx = Context::default();
        let (tx, rx) = mpsc::channel();
        let mut updates = Updates(State::Checking(rx));
        updates.select(&ctx);
        tx.send(compare(&release(), "0.1.0")).unwrap();
        updates.poll(&ctx);
        assert!(matches!(updates.0, State::Available(_)));
        assert_eq!(updates.row().1, "v0.10.0");
        let (tx, rx) = mpsc::channel();
        updates.0 = State::Downloading(0, rx);
        tx.send(Download::Progress(54)).unwrap();
        updates.poll(&ctx);
        assert_eq!(updates.row().1, "54%");
        updates.cancel();
        assert!(tx.send(Download::Finished(Ok(vec![]))).is_err());
        updates.poll(&ctx);
        assert!(!updates.busy());
    }

    #[test]
    fn only_successful_restart_closes_the_old_launcher() {
        for success in [true, false] {
            let (tx, rx) = mpsc::channel();
            let mut updates = Updates(State::Installing(rx));
            updates.cancel();
            assert!(updates.busy());
            tx.send(if success {
                Ok(())
            } else {
                Err("Restart failed")
            })
            .unwrap();
            let frame = Context::default().run(Default::default(), |ctx| updates.poll(ctx));
            let close = frame.viewport_output[&eframe::egui::ViewportId::ROOT]
                .commands
                .iter()
                .any(|c| matches!(c, ViewportCommand::Close));
            assert_eq!(close, success);
        }
    }

    #[test]
    #[ignore = "contacts the public GitHub Releases API"]
    fn live_release_check() {
        println!(
            "Update result: {:?}",
            check().expect("GitHub stable release")
        );
    }

    #[test]
    #[ignore = "downloads the latest GitHub release without installing it"]
    fn live_package_check() {
        let release = latest("0.0.0").unwrap().unwrap();
        let mut progress = 0;
        let exe = package::download(&release, |p| {
            progress = p;
            true
        })
        .unwrap();
        assert_eq!(progress, 100);
        println!(
            "Verified v{} ({} bytes extracted)",
            release.version,
            exe.len()
        );
    }
}
