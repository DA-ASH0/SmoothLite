# Smooth Lite

A Windows 11 taskbar built on [Smooth 0.6.0](https://github.com/fursonek/smooth). This independent fork keeps Smooth's original glass panels and adds a desktop layout editor, compact Start menu and a separate monthly calendar.

## Install

Download the ZIP from [Releases](https://github.com/DA-ASH0/SmoothLite/releases). Quit any running copy through its own menu. If switching from original Smooth, uninstall that copy yourself and keep its settings if you want to migrate them. Extract the archive and run `Install.cmd` as your regular user. The installer asks about starting at sign-in. This preview is unsigned.

The installer targets `%USERPROFILE%/Tools/Apps/SmoothLite` and backs up configuration files in `%LOCALAPPDATA%/SmoothLite`. The app hides the Explorer taskbar while replacement is active. To switch back, turn off **General → Replace the taskbar** or quit Smooth Lite. If needed, run `Restore-Windows-Taskbar.cmd` after quitting.

## Using the bar

- Click the clock for a month with appointments, independent of the media pill.
- Click network or sound to open Quick controls. Expand the volume mixer to use the available height.
- **Settings → Quick controls** lets you reorder or hide device and shortcut tiles. Manage tray icons here. New icons are pinned automatically. The arrow shows overflow, grouped by owner process for counting. Apps must register a usable notification icon.
- **Start and search** controls icon size, columns and importing Windows Start pins. Import depends on Windows being able to export the layout.
- **Appearance** offers presets and animation controls. **Bar** changes widget placement and styling.
- **About → Check for updates** reads stable releases from this repository. Choosing **Update and restart** checks the release asset size, GitHub SHA-256 digest and version and starts the replacement. These checks do not provide a separate publisher signature. Automatic checks are disabled.

## Build and test

Use Windows x64, Rust MSVC, Visual Studio C++ Build Tools and the Windows SDK. Run `cargo test --locked --workspace` and `cargo build --locked --release`. The release asset is `target/release/smooth.exe` renamed to `SmoothLite.exe`. Use a numeric version tag such as `v0.6.3`. Do not publish personal settings, local logs or signing keys.

## Credits and changes

Modified 28 December 2026. Changes since upstream include isolated installation and preferences, taskbar positioning, Steam icon fallback, Start pin import, Hibernate, quick controls, tray management, a month panel, appearance previews and manual fork updates. The unreliable local Codex activity indicator is disabled. Optional integrations can use the network. All original copyright and license notices remain applicable. See [LICENSE](LICENSE) for GPL-3.0-only terms and the component directories for their additional notices.
