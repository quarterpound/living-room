# Living Room

Open Steam and Xbox, navigate Windows and type from the couch with an Xbox controller. Runs on Windows 10 and 11.

**[Download for Windows x64](https://github.com/quarterpound/living-room/releases/latest/download/LivingRoom-Windows-x64.zip)** · [Release notes and SHA-256 checksum](https://github.com/quarterpound/living-room/releases/latest) · [Windows builds](https://github.com/quarterpound/living-room/actions/workflows/windows.yml)

![The Living Room home screen with Steam and Xbox and controller shortcuts](docs/home.png)

## First run

1. Extract the Windows x64 ZIP into a folder you plan to keep. Run `living-room.exe` from that folder. It fills the display by default. Press **F11** to switch between fullscreen and a window.
2. In the [controller guide](#xbox-button-setup), press **A** to turn off Game Bar shortcuts or **B** to keep them.
3. Open **Settings** with **Y**, **F1**, or the gear in the upper right. Turn on **Start at sign-in**. The switch applies to the current Windows account. You can turn it off here at any time.
4. Sign out and back in to test. Windows starts the launcher after sign-in and may delay startup briefly. If another program takes the foreground, check its own start-at-login preference.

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

![Controller guide with Windows shortcuts, typing and Game Bar setup](docs/controller-guide.png)

**View** is the overlapping rectangles button left of the Xbox logo. **Menu** is the three lines button on the right. Press View first, tap the second button and release both. Keep Living Room running in the background. LS and RS mean pressing the left and right sticks.

### Xbox button setup

When Game Bar shortcuts are enabled, the controller guide appears on first launch. Press **A** on **Turn off shortcuts** to disable Game Bar's Xbox button and View + Menu bindings for your Windows account. Press **B** to leave them unchanged. You can always reopen this page with **View + X** at Home or **Y → Controller guide**.

The change persists after you quit. It sets only `UseNexusForGameBarEnabled` and `GamepadNexusChordEnabled` to zero in `HKCU\Software\Microsoft\GameBar`. Press **X** in the guide to verify or reverse the change in Windows Settings. Look for **Allow your controller to open Game Bar** and **Use View + Menu as Guide button in apps** where available. Sign out and back in if Windows keeps using the previous settings.

Living Room never binds the Xbox logo. The foreground app needs its own support for that button. Windows can still reserve it in [Xbox mode](#xbox-mode). If Steam takes focus outside Steam, check **Steam → Settings → Controller → Guide Button Focuses Steam**. If a button produces two actions, check Steam Input's Desktop Layout or other controller remappers. Living Room reads XInput and cannot block another app from reading the same controller.

### From the couch

| Controller | Action |
| --- | --- |
| Hold View + Menu for one second | Return home |
| Hold Menu + LB + RB for one second | Alternate Home shortcut |
| View + Y | Switch apps with the D-pad, A to select or B to go back |
| View + LB | Quick Alt+Tab |
| View + B | Start menu |
| View + RB | File Explorer |
| View + LS | Windows Search with the virtual keyboard on recognized search windows |
| View + RS | Show or restore the desktop |
| View + X outside Living Room | Toggle pointer controls for the current window |
| View + A outside Living Room | Open or dismiss the keyboard for the active window |

At Home, use the D-pad or left stick to choose **Steam** or **Xbox** and **A** to open it. **X** switches apps, **Y** opens Settings and **B** minimizes Living Room. Go to **Settings → Quit launcher** to stop shortcuts. With a physical keyboard, use arrows, Enter, Esc, F1 for Settings, F2 to switch apps and Ctrl+Alt+Home to return.

### Windows controls

Start, Search, Explorer, Settings, common Windows dialogs, Notepad and supported browsers (Edge, Chrome and Firefox) enable pointer controls automatically. Other apps, including Steam, Xbox and games, keep their native controls. Use **View + X** to switch modes when needed. Changing the foreground window resets the override and waits for neutral input.

| Controller | Windows action |
| --- | --- |
| Left stick | Move the pointer, with fine control near the center |
| A / press RS | Click / right-click |
| Hold RT and move the left stick | Drag, then release RT to drop |
| Right stick up or down | Scroll |
| D-pad | Arrow keys |
| LB / RB | Previous / next control (Shift+Tab / Tab) |
| X / Y / B | Space / Enter / Escape |
| Press LS | Backspace |

Clicks target the active window, its standard menus or the taskbar. Use **View + Y** to focus a different window. For an app's network permission prompt, review the app name and requested networks. Use LB/RB to move, X to change a checkbox and Y only when the desired button is selected. Living Room never grants access automatically. [Windows restricts input to higher-privilege windows](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput). Secure UAC screens, sign-in screens or protected prompts may require physical input.

### Type without a keyboard

![Living Room controller keyboard](docs/keyboard.png)

Focus a field and press **View + A**. Release both, then use the D-pad or left stick to move and **A** to type. **LB** toggles uppercase, **Y** toggles symbols, **RB** inserts a space, and **X** erases. Press **RS** to move the keyboard between the top and bottom of the screen. The bottom row includes Tab, cursor keys, Delete and Enter. **B** closes without submitting. Enter sends the key and closes.

The keyboard supports printable English ASCII. It sends individual keys straight to the active window, without copying or keeping the text. Focus changes between windows and controller disconnection close it. Reopen it after switching windows. Some games with exclusive fullscreen or custom input may ignore simulated keystrokes or hide the overlay.

## What each tile opens

| Tile | Destination |
| --- | --- |
| Steam | Steam Big Picture. Turn off **Steam Big Picture** for the regular window. |
| Xbox | The regular Xbox app by default. Turn on **Launch in Xbox mode** to use the dedicated Windows 11 experience. |

## Xbox mode

Install or update Xbox from the Microsoft Store. On a supported Windows 11 PC, open **Settings → Gaming → Xbox mode** and enable it. If you see **Choose home app**, choose Xbox. Leave Xbox mode startup off if you want Living Room at sign-in. See [Microsoft's Xbox mode guide](https://support.microsoft.com/en-us/servicing/os/windows/docs/2025/10/windows-gaming-full-screen-experience) for availability and setup.

With **Launch in Xbox mode** enabled, the Xbox tile checks Windows for Xbox mode support and sends **Win+F11** when the mode is available and inactive. It opens the regular Xbox app if the feature is unavailable or if the launcher stays in front for four seconds without entering the mode. Turn off **Launch in Xbox mode** in Living Room settings to open Xbox as a normal desktop app.

Home checks whether Xbox mode is active even if Windows started it. If Windows captures **View + Menu**, hold **Menu + LB + RB** for one second. If the launcher cannot receive controller input in Xbox mode, hold the Xbox button to open Task View and select **Windows desktop**, or press **Win+F11**. Xbox mode can reserve the Guide button and limit desktop shortcuts.

## Build from source

Use stable Rust with the Windows MSVC toolchain and the Windows SDK. From this directory run

```sh
cargo test --locked --target x86_64-pc-windows-msvc
cargo build --release --locked --target x86_64-pc-windows-msvc
```

The binary is at `target/x86_64-pc-windows-msvc/release/living-room.exe`. This build links the Visual C++ runtime statically. Pass `--windowed` to try the interface in a window. On macOS, `cargo run --locked` starts a windowed UI preview with app launching and Windows startup disabled.

The Windows implementation is in `src/platform.rs`. Startup uses the [current user's Run key](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys) with value name `LivingRoomLauncher`. Clock and launcher preferences live in `HKCU\Software\LivingRoomLauncher`. The other modules cover controller input, menu behavior, and drawing.

## Windows CI and releases

[GitHub Actions](https://github.com/quarterpound/living-room/actions/workflows/windows.yml) runs formatting, Clippy, tests and a release build on Windows for branch pushes and pull requests. Download the **windows-x64** artifact from a successful run for the portable ZIP and its SHA-256 checksum. **Run workflow** builds a selected branch without publishing a release.

To publish a stable version, update the package version in `Cargo.toml`, run `cargo check` to refresh `Cargo.lock`, and commit both files. Push the commit and its matching tag. For example, for version 0.7.0 use

```sh
git push origin main
git tag -a v0.7.0 -m "Living Room v0.7.0"
git push origin v0.7.0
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

The Steam and Xbox marks come from [Simple Icons v11.15.0](https://github.com/simple-icons/simple-icons/tree/11.15.0). The service names and marks belong to their respective owners. The interface uses [Manrope](https://github.com/googlefonts/manrope) under the SIL Open Font License. The source folder includes the wallpaper and its generation prompt.
