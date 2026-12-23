# Living Room

Open Steam, Xbox, Netflix, Plex and YouTube TV from one full-screen menu on a Windows 10 or 11 PC. Use an Xbox controller, keyboard or mouse.

**[Download for Windows x64](https://github.com/quarterpound/living-room/releases/latest/download/LivingRoom-Windows-x64.zip)** · [Release notes and SHA-256 checksum](https://github.com/quarterpound/living-room/releases/latest) · [Windows builds](https://github.com/quarterpound/living-room/actions/workflows/windows.yml)

![The Living Room home screen with five app tiles and controller shortcuts](docs/home.png)

## First run

1. Extract the Windows x64 ZIP into a folder you plan to keep. Run `living-room.exe` from that folder. It fills the display by default. Press **F11** to switch between fullscreen and a window.
2. Open **Settings** with **Y**, **F1**, or the gear in the upper right. Turn on **Start at sign-in**. The switch applies to the current Windows account. You can turn it off here at any time.
3. Sign out and back in to test. Windows starts the launcher after sign-in and may delay startup briefly. If another program takes the foreground, check its own start-at-login preference.

The launcher leaves Windows sign-in and the desktop intact. Turn off **Start at sign-in** before moving or deleting the executable. After moving it, open it at the new location and turn the switch back on.

### Windows asks to allow changes every time

Living Room and its updater work without administrator rights. If you see [User Account Control](https://learn.microsoft.com/en-us/windows/security/application-security/application-control/user-account-control/how-it-works), check the program name and path in **Show more details**. Decline the request if you weren't expecting it. For `living-room.exe` specifically, try these steps.

1. In File Explorer, right-click `living-room.exe` and open **Properties → Compatibility**. Clear **Run this program as an administrator** if checked.
2. If you use a shortcut, also clear **Run as administrator** under **Properties → Shortcut → Advanced**. Try opening the EXE directly from File Explorer.
3. For in-app updates, keep the extracted files in a folder your account can write to, such as `%LOCALAPPDATA%\LivingRoom`. If you move the launcher, update the sign-in setting as described above.

Keep UAC enabled. A [verified publisher](#windows-publisher-and-signing) identifies who signed an executable. Windows still asks for consent when a program requests administrator access.

## Updates

1. Press **Y** or **F1** to open Settings. Choose **Check for updates** with **A** or **Enter**.
2. If a newer stable version is available, select **Download & restart**. You can cancel during the download with **B**, **Esc**, or the on-screen button.
3. Living Room checks the download size and SHA-256 digest against GitHub's release metadata, then checks the Windows x64 executable inside the ZIP. It replaces the launcher in the same folder and restarts automatically. The old launcher stays open until the replacement initializes. If the new copy fails to start, Living Room tries to restore the previous executable.

Checks run only when selected and require no Git client or GitHub account. Keep the launcher in a folder your Windows account can write to. Your settings, sign-in path and other files stay in place. If Windows blocks the update, close any extra copies and retry. If you see **Backup in update folder**, quit Living Room and restore `previous.exe` from the `.living-room-update-…` folder beside it under the original executable name.

**Upgrading from v0.3.0 or earlier?** Quit Living Room and extract the [latest ZIP](https://github.com/quarterpound/living-room/releases/latest/download/LivingRoom-Windows-x64.zip) over the existing files once. In-app installation is available starting with v0.4.0.

## Controls

![Controller guide with shortcuts for Home, app switching, pointer and dialog controls](docs/controller-guide.png)

Press **Y → Controller guide** in Living Room for a quick reference and a link to Windows Game Bar settings. Leave Living Room running in the background. **View** is the small button with overlapping rectangles left of the Xbox logo. **Menu** has three horizontal lines on the right.

| Action | Xbox or XInput controller | Keyboard |
| --- | --- | --- |
| Return to Living Room | Hold **View + Menu** for 1 second | Ctrl+Alt+Home |
| Alternate Home shortcut | Hold **Menu + LB + RB** for 1 second | Alt+Tab to Living Room |
| Show open windows | Hold View and tap **Y**, or press **X** on the home screen | F2 in Living Room |
| Switch to the previous app | Hold View and tap **LB** | Alt+Tab |
| Toggle the pointer in another app | Hold View and tap **X** | — |
| Toggle launcher fullscreen | — | F11 |
| Move between items | D-pad or left stick | Arrows |
| Open or select | A | Enter or Space |
| Show settings | Y | F1 |
| Go back | B | Esc |
| Minimize from the home screen | B | Esc |
| Exit completely | Settings → Quit launcher | Alt+F4 |

Release the shortcut buttons before pressing another combination. In **Switch apps**, choose a window with the D-pad or left stick, then press **A**. Press **B** to go back. The list includes minimized apps and skips hidden windows. Home and Switch apps request a return to the desktop if Xbox mode is active. Other apps keep running and may still respond to the controller or continue playback.

### Windows prompts and Plex for Windows

Pointer controls turn on automatically when the Plex desktop player is in front. **View + X** toggles them for the current window. In another app or a normal Windows dialog, hold View, tap X, and release both to enable the controls. On the launcher, this combination opens the controller guide. Changing windows resets the manual override.

| Controller | Pointer controls |
| --- | --- |
| Left stick and A | Move the pointer and click in the active window |
| Right stick up or down | Scroll |
| D-pad | Arrow keys |
| LB and RB | Previous and next control (Shift+Tab and Tab) |
| X | Space for a checkbox or play/pause where supported |
| Y | Enter |
| B | Escape |

For an app's network permission prompt, review the app name and the requested networks. Use **LB/RB** to move, **X** to change a checkbox, and **Y** only when the desired button is selected. Living Room never chooses a network or grants permission automatically. [Windows restricts input to higher-privilege windows](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput). A protected security prompt or a dimmed UAC screen can require a physical mouse or keyboard.

Plex HTPC uses its own controller bindings. If you see a browser player or a different Plex build, use **View + X** manually.

### Xbox logo button

Living Room never binds the Xbox logo (Guide) button. From **Settings → Controller guide → Open Game Bar settings**, turn off **Allow your controller to open Game Bar** and **Use View + Menu as Guide button in apps** if shown. With Windows Settings in front, use **View + X** for pointer controls. If Steam takes the button outside Steam, check **Steam → Settings → Controller → Guide Button Focuses Steam**. Windows and other apps can reserve the logo button even when Living Room leaves it alone.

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

The Xbox tile checks Windows for Xbox mode support and sends **Win+F11** when the mode is available and inactive. It opens the regular Xbox app if the feature is unavailable or if the launcher stays in front for four seconds without entering the mode. Turn off **Launch in Xbox mode** in Living Room settings to open Xbox as a normal desktop app.

Home checks whether Xbox mode is active even if Windows started it. If Windows captures **View + Menu**, hold **Menu + LB + RB** for one second. If the launcher cannot receive controller input in Xbox mode, hold the Xbox button to open Task View and select **Windows desktop**, or press **Win+F11**. Xbox mode can reserve the Guide button and limit desktop shortcuts.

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

To publish a stable version, update the package version in `Cargo.toml`, run `cargo check` to refresh `Cargo.lock`, and commit both files. Push the commit and its matching tag. For example, for version 0.6.0 use

```sh
git push origin main
git tag -a v0.6.0 -m "Living Room v0.6.0"
git push origin v0.6.0
```

The tag build checks that the version matches, then publishes the tested ZIP and checksum to GitHub Releases. Keep the ZIP name and root `living-room.exe` entry stable. The new launcher acknowledges startup in `updates::finish_restart` before taking over the global hotkey. The offline tests exercise this handoff in temporary copies of the test executable. Run `cargo test --locked live_ -- --ignored --nocapture` to check GitHub and verify the current download without installing it.

## Windows publisher and signing

File properties show `quarterpound`, the project name and version. The embedded manifest requests standard user privileges (`asInvoker`). Windows uses a trusted Authenticode certificate to show a verified publisher. [SmartScreen can still warn on a new signed build](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation). A network permission request is a separate Windows Firewall decision.

The release workflow supports optional [Microsoft Artifact Signing](https://github.com/Azure/artifact-signing-action) using GitHub OpenID Connect. Signing is off by default. To configure it for future releases, follow these steps.

1. Set up a public trust certificate profile with a verified identity in Microsoft Artifact Signing. Grant the Azure application the **Artifact Signing Certificate Profile Signer** role scoped to that profile.
2. Create a protected GitHub environment named `windows-signing` restricted to release tags. Configure the Azure federated identity for the GitHub environment subject `repo:quarterpound/living-room:environment:windows-signing`.
3. Set the environment secrets `AZURE_CLIENT_ID`, `AZURE_TENANT_ID`, and `AZURE_SUBSCRIPTION_ID`. Set the environment variables `ARTIFACT_SIGNING_ENDPOINT`, `ARTIFACT_SIGNING_ACCOUNT`, and `ARTIFACT_SIGNING_PROFILE` to the Azure endpoint URL, account name and profile name.
4. Set the **repository** Actions variable `WINDOWS_SIGNING` to `true`. Future tag runs must sign and verify the timestamped executable before publishing. The workflow recalculates the ZIP checksum after signing. If signing fails, publication stops. Branch and pull request builds have no signing credentials.

## Artwork

The Steam and Xbox marks come from [Simple Icons v11.15.0](https://github.com/simple-icons/simple-icons/tree/11.15.0). The [Plex](https://commons.wikimedia.org/wiki/File:Plex_logo_2022_full-color-on-black.svg) and [YouTube TV](https://commons.wikimedia.org/wiki/File:YouTube_TV_logo_2024.svg) wordmarks come from Wikimedia Commons. The Netflix N is drawn with SVG paths. The service names and marks belong to their respective owners. The interface uses [Manrope](https://github.com/googlefonts/manrope) under the SIL Open Font License. The source folder includes the wallpaper and its generation prompt.
