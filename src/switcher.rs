use crate::menu::Action;

pub struct Window {
    pub id: isize,
    #[cfg(windows)]
    pid: u32,
    pub title: String,
}

pub struct Switcher {
    pub windows: Vec<Window>,
    pub selected: usize,
    previous: Option<usize>,
}

pub enum Choice {
    Stay,
    Close,
    Activate(usize),
}

impl Switcher {
    pub fn open(previous: Option<isize>) -> Self {
        #[cfg(windows)]
        let windows = native::list();
        #[cfg(not(windows))]
        let windows = Vec::new();
        Self::new(windows, previous)
    }

    fn new(windows: Vec<Window>, previous: Option<isize>) -> Self {
        let previous = windows.iter().position(|w| Some(w.id) == previous);
        let selected = usize::from(previous == Some(0) && windows.len() > 1);
        Self {
            windows,
            previous,
            selected,
        }
    }

    pub fn navigate(&mut self, action: Action) -> Choice {
        let count = self.windows.len();
        match action {
            Action::Back | Action::Switch => {
                return self.previous.map_or(Choice::Close, Choice::Activate);
            }
            Action::Open if count > 0 => return Choice::Activate(self.selected),
            Action::Open => return Choice::Close,
            Action::Left | Action::Up if count > 0 => {
                self.selected = (self.selected + count - 1) % count
            }
            Action::Right | Action::Down if count > 0 => {
                self.selected = (self.selected + 1) % count
            }
            _ => {}
        }
        Choice::Stay
    }

    pub fn activate(&self, index: usize) -> bool {
        #[cfg(windows)]
        return self.windows.get(index).is_some_and(native::activate);
        #[cfg(not(windows))]
        {
            let _ = index;
            false
        }
    }
}

#[cfg(windows)]
mod native {
    use super::Window;
    use windows::{
        Win32::{
            Foundation::{HWND, LPARAM},
            Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
            UI::WindowsAndMessaging::*,
        },
        core::BOOL,
    };

    // EnumWindows calls this synchronously with a pointer to list()'s local Vec.
    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0
                || pid == std::process::id()
                || !IsWindowVisible(hwnd).as_bool()
                || hwnd == GetShellWindow()
            {
                return true.into();
            }
            let style = WINDOW_EX_STYLE(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32);
            if style.contains(WS_EX_TOOLWINDOW)
                || style.contains(WS_EX_NOACTIVATE)
                || (!style.contains(WS_EX_APPWINDOW) && GetWindow(hwnd, GW_OWNER).is_ok())
            {
                return true.into();
            }
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                (&raw mut cloaked).cast(),
                size_of::<u32>() as u32,
            );
            if cloaked != 0 {
                return true.into();
            }
            let mut text = [0u16; 512];
            let n = GetWindowTextW(hwnd, &mut text);
            if n > 0 {
                let title =
                    String::from_utf16_lossy(&text[..n as usize]).replace(['\r', '\n'], " ");
                if !title.trim().is_empty() {
                    let windows = &mut *(data.0 as *mut Vec<Window>);
                    windows.push(Window {
                        id: hwnd.0 as isize,
                        pid,
                        title,
                    });
                }
            }
            true.into()
        }
    }

    pub fn list() -> Vec<Window> {
        let mut windows = Vec::new();
        let _ = unsafe { EnumWindows(Some(collect), LPARAM((&raw mut windows) as isize)) };
        windows
    }

    pub fn activate(window: &Window) -> bool {
        unsafe {
            let hwnd = HWND(window.id as *mut _);
            let mut owner = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut owner));
            if owner != window.pid || !IsWindowVisible(hwnd).as_bool() {
                return false;
            }
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindowAsync(hwnd, SW_RESTORE);
            }
            let popup = GetLastActivePopup(hwnd);
            let target = if IsWindowVisible(popup).as_bool() {
                popup
            } else {
                hwnd
            };
            SetForegroundWindow(target).as_bool()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switcher_prefers_another_window_and_back_restores_the_original() {
        let windows = (1..4)
            .map(|id| Window {
                id,
                title: id.to_string(),
                #[cfg(windows)]
                pid: 1,
            })
            .collect();
        let mut switcher = Switcher::new(windows, Some(1));
        assert!(matches!(
            switcher.navigate(Action::Open),
            Choice::Activate(1)
        ));
        switcher.navigate(Action::Up);
        switcher.navigate(Action::Left);
        assert_eq!(switcher.selected, 2);
        assert!(matches!(
            switcher.navigate(Action::Back),
            Choice::Activate(0)
        ));
        let mut empty = Switcher::new(vec![], None);
        empty.navigate(Action::Down);
        assert!(matches!(empty.navigate(Action::Open), Choice::Close));
    }
}
