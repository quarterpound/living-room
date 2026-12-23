# Living Room

Open Steam, Xbox, Netflix, Plex and YouTube TV from one full-screen menu on a Windows 10 or 11 PC. Use an Xbox controller, keyboard or mouse.

**[Download for Windows x64](https://github.com/quarterpound/living-room/releases/latest/download/LivingRoom-Windows-x64.zip)** · [Release notes and SHA-256 checksum](https://github.com/quarterpound/living-room/releases/latest) · [Windows builds](https://github.com/quarterpound/living-room/actions/workflows/windows.yml)

![The Living Room home screen with five app tiles and controller shortcuts](docs/home.png)

## First run

1. Extract the Windows x64 ZIP into a folder you plan to keep. Run `living-room.exe` from that folder. It fills the display by default. Press **F11** to switch between fullscreen and a window.
2. Open **Settings** with **Y**, **F1**, or the gear in the upper right. Turn on **Start at sign-in**. The switch applies to the current Windows account. You can turn it off here at any time.
3. Sign out and back in to test. Windows starts the launcher after sign-in and may delay startup briefly. If another program takes the foreground, check its own start-at-login preference.

The launcher leaves Windows sign-in and the desktop intact. Turn off **Start at sign-in** before moving or deleting the executable. After moving it, open it at the new location and turn the switch back on.

## Updates

Open **Settings → Check for updates** with **Y** or **F1**. The installed version appears beside the Settings heading. The check contacts the public GitHub Releases API only when selected. It compares stable versions and looks for a completed Windows ZIP. No Git client or GitHub account is required.

If a new version is available, select **View release on GitHub** to open the download page. Download the ZIP, select **Settings → Quit launcher**, and extract the new files over the old ones in the same folder. Run `living-room.exe` again. Your saved settings and startup path stay in place.

## Controls

**Hold View + Menu together for one second to return to the launcher.** On an Xbox controller these are the two small buttons on either side of the Xbox button, marked with overlapping rectangles and three horizontal lines. Older controllers call them Back and Start. Release both before using the shortcut again.

Leave Living Room running. While in Steam or another app, use the controller shortcut or press **Ctrl+Alt+Home**. Both shortcuts restore Living Room from the taskbar and keep your selection. If another app has claimed the keyboard shortcut, the guide shows **Alt+Tab** instead. Games may also respond to the controller buttons. If a game blocks the shortcut, use **Alt+Tab** to choose Living Room. Switching back leaves the other app running, so playback may continue.

| Action | Xbox or XInput controller | Keyboard |
| --- | --- | --- |
| Return to the launcher | Hold View + Menu for 1 second | Ctrl+Alt+Home |
| Toggle launcher fullscreen | — | F11 |
| Move between tiles or settings | D-pad or left stick | Arrows |
| Open or select | A | Enter or Space |
| Show settings | Y | F1 |
| Close settings | B | Esc |
| Minimize to desktop from the home screen | B | Esc |
| Exit completely | Settings → Quit launcher | Alt+F4 |

You can also click a tile or the gear. Only the return shortcut works while Living Room is in the background. Individual apps and web players handle their own controls, so keep a keyboard or remote handy for browser playback and initial sign-in.

## What each tile opens

| Tile | Destination |
| --- | --- |
| Steam | Installed Steam client in Big Picture. Turn off **Steam Big Picture** in Settings for the regular window. |
| Xbox | Xbox mode on supported Windows 11 PCs, with the installed Xbox app as a fallback. |
| Netflix | The Windows app, with [Netflix in the browser](https://www.netflix.com/browse) as a fallback. |
| Plex | Plex HTPC first, then Plex desktop in common Windows install folders, then [Plex Web](https://app.plex.tv/desktop/). |
| YouTube TV | [YouTube TV](https://tv.youtube.com/) in a separate Chrome app window when Chrome is in a standard install location. Otherwise it uses your default browser. |

For YouTube TV, sign in to your membership in Chrome first. If you use the browser fallback, check [Google's list of supported browsers](https://support.google.com/youtubetv/answer/7129767?co=GENIE.Platform%3DDesktop). The launcher never asks for your credentials.

## Xbox mode

Install or update Xbox from the Microsoft Store. On a supported Windows 11 PC, open **Settings → Gaming → Xbox mode** and enable it. If you see **Choose home app**, choose Xbox. Leave Xbox mode startup off if you want Living Room at sign-in. See [Microsoft's Xbox mode guide](https://support.microsoft.com/en-us/servicing/os/windows/docs/2025/10/windows-gaming-full-screen-experience) for availability and setup.

The Xbox tile checks Windows for Xbox mode support and sends **Win+F11** when the mode is available and inactive. It opens the regular Xbox app if the feature is unavailable or if the launcher stays in front for four seconds without entering the mode. When Living Room starts Xbox mode, the return shortcut also requests a switch back to the desktop. Windows may limit desktop shortcuts in Xbox mode. In that case press **Win+F11** or hold the **Xbox button** and choose **Windows desktop** in Task View.

## Build from source

Use stable Rust with the Windows MSVC toolchain and the Windows SDK. From this directory run

```sh
cargo test --locked --target x86_64-pc-windows-msvc
cargo build --release --locked --target x86_64-pc-windows-msvc
```

The binary is at `target/x86_64-pc-windows-msvc/release/living-room.exe`. This build links the Visual C++ runtime statically. Pass `--windowed` to try the interface in a window. On macOS, `cargo run --locked` starts a windowed UI preview with app launching and Windows startup disabled.

The Windows implementation is in `src/platform.rs`. Startup uses the [current user's Run key](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys) with value name `LivingRoomLauncher`. Clock and Steam preferences live in `HKCU\Software\LivingRoomLauncher`. The other modules cover controller input, menu behavior, and drawing.

## Windows CI and releases

[GitHub Actions](https://github.com/quarterpound/living-room/actions/workflows/windows.yml) runs formatting, Clippy, tests and a release build on Windows for branch pushes and pull requests. Download the **windows-x64** artifact from a successful run for the portable ZIP and its SHA-256 checksum. **Run workflow** builds a selected branch without publishing a release.

To publish a stable version, update the package version in `Cargo.toml`, run `cargo check` to refresh `Cargo.lock`, and commit both files. Push the commit and its matching tag. For example, for version 0.4.0 use

```sh
git push origin main
git tag -a v0.4.0 -m "Living Room v0.4.0"
git push origin v0.4.0
```

The tag build checks that the version matches, then publishes the tested ZIP and checksum to GitHub Releases. Run `cargo test --locked live_release_check -- --ignored --nocapture` to exercise the live update endpoint. The normal test suite runs offline.

## Artwork

The Steam and Xbox marks come from [Simple Icons v11.15.0](https://github.com/simple-icons/simple-icons/tree/11.15.0). The [Plex](https://commons.wikimedia.org/wiki/File:Plex_logo_2022_full-color-on-black.svg) and [YouTube TV](https://commons.wikimedia.org/wiki/File:YouTube_TV_logo_2024.svg) wordmarks come from Wikimedia Commons. The Netflix N is drawn with SVG paths. The service names and marks belong to their respective owners. The interface uses [Manrope](https://github.com/googlefonts/manrope) under the SIL Open Font License. The source folder includes the wallpaper and its generation prompt.
