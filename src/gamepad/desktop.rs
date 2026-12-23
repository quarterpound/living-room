use super::remote::{Command, desktop_app};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND},
        System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{PWSTR, w},
};

pub fn foreground() -> (isize, u32) {
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        (hwnd.0 as isize, pid)
    }
}

fn class(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..len as usize])
}

pub fn auto_pointer((window, pid): (isize, u32)) -> bool {
    let hwnd = HWND(window as *mut _);
    let name = process_name(pid);
    if desktop_app(&name) || class(hwnd) == "#32770" {
        return true;
    }
    // On older Windows builds the Settings window belongs to a shared host.
    if name.eq_ignore_ascii_case("ApplicationFrameHost.exe") {
        unsafe {
            if let Ok(child) =
                FindWindowExW(Some(hwnd), None, w!("Windows.UI.Core.CoreWindow"), None)
            {
                let mut child_pid = 0;
                GetWindowThreadProcessId(child, Some(&mut child_pid));
                return process_name(child_pid).eq_ignore_ascii_case("SystemSettings.exe");
            }
        }
    }
    false
}

pub fn process_name(pid: u32) -> String {
    // Query just the foreground executable, and only when the window changes.
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        if result.is_err() {
            return String::new();
        }
        let path = &path[..len as usize];
        String::from_utf16_lossy(
            path.rsplit(|c| *c == b'\\' as u16)
                .next()
                .unwrap_or_default(),
        )
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, dx: i32, dy: i32, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data as u32,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn key(code: VIRTUAL_KEY, up: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS::default();
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if matches!(
        code,
        VK_LEFT | VK_RIGHT | VK_DOWN | VK_UP | VK_DELETE | VK_LWIN
    ) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: code,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

// Always pair our own mouse-down with mouse-up, even on disconnect or
// focus loss. No new click is issued to the next window.
pub struct Drag(pub usize);

impl Drop for Drag {
    fn drop(&mut self) {
        unsafe {
            SendInput(
                &[mouse(MOUSEEVENTF_LEFTUP, 0, 0, 0)],
                size_of::<INPUT>() as i32,
            );
        }
    }
}

pub fn send(target: (isize, u32), command: Command) -> bool {
    // Recheck at the point of dispatch so a newly focused dialog doesn't inherit input.
    if target.0 == 0 || target.1 == 0 || foreground() != target {
        return false;
    }
    if [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]
        .iter()
        .any(|key| unsafe { GetAsyncKeyState(key.0.into()) < 0 })
    {
        return false;
    }
    let emit = |inputs: &[INPUT]| unsafe {
        SendInput(inputs, size_of::<INPUT>() as i32) == inputs.len() as u32
    };
    let tap = |k| emit(&[key(k, false), key(k, true)]);
    let chord = |modifier, k| {
        emit(&[
            key(modifier, false),
            key(k, false),
            key(k, true),
            key(modifier, true),
        ])
    };
    match command {
        Command::Move(dx, dy) => emit(&[mouse(MOUSEEVENTF_MOVE, dx, dy, 0)]),
        Command::Scroll(delta) => emit(&[mouse(MOUSEEVENTF_WHEEL, 0, 0, delta)]),
        Command::Click | Command::RightClick | Command::BeginDrag => {
            // Permit the active app's popups and Windows taskbar, even though
            // they are separate top-level windows. Never click through a dialog.
            let mut point = Default::default();
            unsafe {
                if GetCursorPos(&mut point).is_err() {
                    return false;
                }
                let root = GetAncestor(WindowFromPoint(point), GA_ROOT);
                let active = HWND(target.0 as *mut _);
                if root != active
                    && !matches!(
                        class(root).as_str(),
                        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
                    )
                    && !(class(root) == "#32768"
                        && GetWindowThreadProcessId(root, None)
                            == GetWindowThreadProcessId(active, None))
                {
                    return false;
                }
            }
            if command == Command::BeginDrag {
                return unsafe { GetAsyncKeyState(VK_LBUTTON.0.into()) >= 0 }
                    && emit(&[mouse(MOUSEEVENTF_LEFTDOWN, 0, 0, 0)]);
            }
            let (down, up) = if command == Command::RightClick {
                (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
            } else {
                (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
            };
            emit(&[mouse(down, 0, 0, 0), mouse(up, 0, 0, 0)])
        }
        Command::Type(ascii) => {
            let unicode = |flags| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wScan: ascii.into(),
                        dwFlags: KEYEVENTF_UNICODE | flags,
                        ..Default::default()
                    },
                },
            };
            emit(&[
                unicode(KEYBD_EVENT_FLAGS::default()),
                unicode(KEYEVENTF_KEYUP),
            ])
        }
        Command::Backspace => tap(VK_BACK),
        Command::Delete => tap(VK_DELETE),
        Command::Start => tap(VK_LWIN),
        Command::Explorer => chord(VK_LWIN, VK_E),
        Command::Search => chord(VK_LWIN, VK_S),
        Command::ShowDesk => chord(VK_LWIN, VK_D),
        Command::Enter => tap(VK_RETURN),
        Command::Escape => tap(VK_ESCAPE),
        Command::Space => tap(VK_SPACE),
        Command::Next => tap(VK_TAB),
        Command::Previous => chord(VK_SHIFT, VK_TAB),
        Command::Left => tap(VK_LEFT),
        Command::Right => tap(VK_RIGHT),
        Command::Up => tap(VK_UP),
        Command::Down => tap(VK_DOWN),
        Command::AltTab => chord(VK_MENU, VK_TAB),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn query_foreground_image_by_pid_without_sending_input() {
        let expected = std::env::current_exe().unwrap();
        assert_eq!(
            super::process_name(std::process::id()),
            expected.file_name().unwrap().to_string_lossy()
        );
        assert!(!super::send((0, 0), super::Command::Enter));
    }
}
