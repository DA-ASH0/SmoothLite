# Smooth Lite

A Windows 11 taskbar built on [Smooth 0.6.0](https://github.com/fursonek/smooth). This independent fork keeps Smooth's original glass panels and adds a desktop layout editor, compact Start menu and a separate monthly calendar.

## Update from 0.6.3 or 0.6.4

In SmoothLite use **Settings → About → Check for updates → Update and restart**. The update backs up the config and checks the downloaded program against the release metadata. This Windows x64 build is unsigned.

## Install

Download the ZIP from [Releases](https://github.com/DA-ASH0/SmoothLite/releases). Quit any running copy through its own menu. If switching from original Smooth, uninstall that copy yourself and keep its settings if you want to migrate them. Extract the archive and run `Install.cmd` as your regular user. The installer asks about starting at sign-in. This preview is unsigned.

The installer targets `%USERPROFILE%/Tools/Apps/SmoothLite` and backs up configuration files in `%LOCALAPPDATA%/SmoothLite`. The app hides the Explorer taskbar while replacement is active. To switch back, turn off **General → Replace the taskbar** or quit Smooth Lite. If needed, run `Restore-Windows-Taskbar.cmd` after quitting.

## Taskbar editing in 0.6.5

The taskbar starts locked on upgrade. Right-click a widget and choose **Unlock taskbar**. The editor opens at the same spot. Select one category at a time. Use the back arrow, Left or Escape to go up a level.

- **Appearance** changes colours, glass, spacing, widget layout and animation.
- **Functionality** controls placement, auto-hide, app behaviour, Start and shortcuts.
- **Features** groups visible widgets, the tray, Quick controls, Home, notifications and integrations.
- **System** contains general preferences, privacy and updates.

Drag widgets while unlocked. A right-click edit takes effect immediately. **Undo last edit** steps back through up to 16 recent widget layout and style changes in this session. It does not undo pinning or changes made in full Settings. Choose **Lock taskbar** when finished to clear this history and prevent accidental drags. Your lock choice is saved.

Full Settings remains available while locked. Select a group in the sidebar to reveal its pages. The button at the bottom switches the taskbar lock.

## Using the bar

- Click the clock for a month with appointments, independent of the media pill.
- Click network or sound to open Quick controls. Expand the volume mixer to use the available height.
- Right-click Start for Task Manager, Control Panel, other Windows tools, power and updates. While unlocked, right-click an app for pinning and icon controls.
- The tray arrow counts distinct owner processes among overflow icons, not every background process. Click it for a five-column grid. While unlocked, Shift + right-click an icon to pin or unpin it. The upgrade moves automatic pins to the flyout when the previous limit was Max. Explicit pins stay. Use **Features > System tray** to restore automatic pinning.
- **Manage tray icons** lists registered third-party icons including hidden or missing images. **Refresh icons** asks running apps to register again. On opening or refreshing this view, a local check for process names starting with iCloud helps distinguish a running helper from an icon. No process list is saved. Some apps never publish a tray icon.
- Open Start and click **Layout** to adjust width, height, columns, icon size, recent files or all apps. Search uses its own results layout. Import Windows pins if the OS supports export. Right-click an app → **Move to folder** to create or pick a collapsible category. Move the last app out to remove a folder.
- **About → Check for updates** reads stable releases from this repository. Choosing **Update and restart** checks the release asset size, GitHub SHA-256 digest and version and starts the replacement. These checks do not provide a separate publisher signature. Automatic checks are disabled.

## Build and test

Use Windows x64, Rust MSVC, Visual Studio C++ Build Tools and the Windows SDK. In the repository, follow the [local workflow](tools/WORKFLOW.md) for isolated tests, sample renders and packaging. For a source-only ZIP, set `SMOOTH_HOME` to a new empty temporary directory for the test session before running `cargo test --locked --workspace`. Build with `cargo build --locked --release`. The release asset is `target/release/smooth.exe` renamed to `SmoothLite.exe`. Do not publish personal settings, local logs or signing keys.

## Credits and changes

Modified 29 December 2026. Changes since upstream include isolated installation and preferences, taskbar positioning, Steam icon fallback, Start pin import, Hibernate, quick controls, tray management, a month panel, appearance previews and manual fork updates. The unreliable local Codex activity indicator is disabled. Optional integrations can use the network. All original copyright and license notices remain applicable. See [LICENSE](LICENSE) for GPL-3.0-only terms and the component directories for their additional notices.
