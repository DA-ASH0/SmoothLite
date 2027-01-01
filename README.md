# Smooth Lite

A Windows 11 taskbar built on [Smooth 0.6.0](https://github.com/fursonek/smooth). This independent fork keeps Smooth's original glass panels and adds a desktop layout editor, compact Start menu and a separate monthly calendar.

> **Save your work first.** Manage process → End acts immediately and can lose unsaved work on other displays and virtual desktops.

## 0.6.15 · Wi-Fi, background apps and process controls

Quick controls can show the connected Wi-Fi signal even when Ethernet provides internet. If Windows cannot identify the right radio, use Network settings. Windows may save a mistyped password. Forget the affected network in Windows settings before trying a new password.

Settings → Features → Background apps separates recovered icons, stale removals and rejected requests. One app may send several requests. Apps that never register or hide their icons can still be absent.

Manage process now shows **Restart** and **End** when available, without window counts. Both commands still act immediately on the verified targets.

## 0.6.14 · Background app recovery and Start editing

If a tray icon is missing, open **Background apps** and choose **Refresh**. SmoothLite asks apps to register again. Apps that hide their icons or ignore the request can remain absent. See local counts in **Settings → Features → Background apps**.

In Start search, use **F2** to edit the selected app. **Tab** now follows the visible order of the editor controls. Touch holds and mouse gestures stay separate, and dragging near an edge scrolls at a steady rate.

## 0.6.13 · Background apps, connection status and process checks

Select the small arrow above the last visible app to open **Background apps** directly. On a top taskbar, the arrow sits below the app. It hides while Start is joined to the dock. You can still open Background apps through Quick controls.

The network icon follows the internet connection Windows selects. In Quick controls, **Internet** marks the preferred link and **Connected** can indicate a second link. Hover over the status area for connection details and volume.

**Manage process** now recognizes specific hidden Windows service windows that can lack a virtual desktop entry in apps such as Chrome and ChatGPT. SmoothLite still checks ownership and blocks actions when it cannot verify the target.

## 0.6.12 · Manage process, Start and calendar

If **Manage process** cannot verify the app, the menu stays open. Choose **Retry** to check again. If the windows changed, choose **Back** and reopen **Manage process** to review the new group. SmoothLite checks recognized hidden message windows separately and guards against repeated clicks, taps and held keys. A fresh **End** command still acts immediately.

Start keeps the original timing of holds and folder drops. Scroll long search results with the wheel or touch on short displays. **Undo** restores focus and folder details. Importing an unchanged pin list keeps Start linked to the dock if it was already linked.

Calendar tooltips and accessible descriptions show both years when a timed event crosses New Year.

## 0.6.11 · Start folders

Open a folder tile to see its apps. Use **← Pinned** to go back. Choose **Edit Start**, hold a tile for about half a second or focus it and press **F2**. Holding an unpinned app in All apps or search adds it to the draft. On a touchscreen, hold before dragging. Swiping first scrolls or cancels the gesture.

- Drag to a tile edge to reorder. Pause over the middle of another pinned app until the folder prompt appears, then release and name the folder. Drop on a folder to move into it.
- To move out, drag an app to **← Pinned** or choose **Move out**. An empty folder disappears.
- Without dragging, select a tile and choose **Move** to pick a destination and position. Use **New folder** on an app or **Rename** on a folder. Tab and the arrow keys move focus. Enter or Space activates a button.
- **Undo** or Ctrl+Z reverses a draft change. **Done** saves the layout. **Cancel** discards the draft. Escape cancels a drag or naming step, goes back a level, then leaves editing. You can undo the last save while Start is still open.

Start initially follows the dock. Saving a changed Start layout creates an independent pin list and leaves the dock alone. Import adds new Windows pins ahead of the existing Start list while keeping local order and folders.

## 0.6.11 · Dock and calendar

**More apps** scrolls to keep keyboard focus visible, even when only one row fits. Clicking outside cancels a pending taskbar reveal.

Move from January 31 through February to March and the calendar returns to March 31. Long timed events keep their start time. Screen readers can access agenda details and Start editing errors through Windows UI Automation.

## 0.6.10 · Calendar

Month navigation stays in place across six full weeks. Select a day and scroll through its details without moving the calendar. Home uses the same layout where space permits.

The offline Belgian calendar applies current public holiday rules to 1974–9999 and lists bank branch dates for 2026–2028. It excludes employer-specific replacements. Selected Islamic observances cover 2026–2027. An outlined diamond marks a tentative date. All 2027 observances are estimates. Check local announcements for changes.

## 0.6.10 · Outside clicks

Click the desktop or another app to dismiss Start, Quick controls, the calendar and their menus. An auto-hidden bar disappears with them, even if you only brought the bar out at the edge. Move back to the edge to reveal it again. A bar set to stay visible remains in place.

Settings stays open on its current page. You can click straight into Settings from a flyout. Switching away keeps unfinished text until you return and finish editing. A Settings confirmation still requires an explicit choice to run the action.

## 0.6.10 · App dock

**Split dock** uses one pill. A thin line separates pinned apps on the left from other open apps on the right when both groups are visible. Unpin an open app and it stays on the right until its last window closes. Pinning stays available on short displays. **Balanced** keeps its existing layout. Pinning a hidden app makes it visible again and keeps its previous position if already pinned. Start search updates the action to **Unpin from the bar**.

## 0.6.9 · Settings

Leave Settings open while you use Start, Quick controls or another app. Click the existing Settings window to continue on the same page at the same scroll position. Choosing **SmoothLite Settings** from a menu or using the Quick controls gear opens **General**. Links to specific pages still go directly there.

Changes apply to the real taskbar. The sample strip is gone. Finish typing a font or name by pressing Enter or moving to another control. Use **Close**, Escape or Alt+F4 to dismiss Settings. **Reload** and **Quit SmoothLite** still ask for confirmation.

## 0.6.9 · Quick controls and Start

Select **Ethernet** to open Windows wired settings, including when a physical adapter is unplugged. Select the **Wi-Fi** name to choose a network or use its separate radio switch. Both links can appear together. Keyboard focus follows the same audio control when the list changes. If that item disappears, focus returns to Sound, or to Volume mixer when Sound is hidden.

The dock and Start use the same glass palette as the side controls. Custom dock finishes still apply. All four Start marks use the same size and vertical alignment as app icons.

## 0.6.9 · Desktop banners

In **Settings → Features → Notifications**, turn on **SmoothLite banners** to display alerts above open panels. Message previews and the Ripple chime are separate choices, both off by default. This mode reads permitted notifications locally, replaces the notification pill and pauses automatic login-code suggestions. Use Home or Windows Notification Center to read and dismiss messages.

SmoothLite banners are off by default. Live permission and delivery are unverified. Keep Windows notifications and Notification Center enabled. Test a noncritical app first. To avoid duplicates, turn off only that app’s Windows banners and sound after confirming delivery. Leave important calls and alarms on Windows. Use **Mute in SmoothLite** for those senders when listed. If access fails, SmoothLite closes or you turn off banners, restore Windows banners and sound manually. See [delivery limits and privacy](docs/DESIGN.md#desktop-notifications-in-069).

## Update from 0.6.3 through 0.6.13

In versions 0.6.5 through 0.6.13 open **Settings → System → About and updates**. In earlier versions open **Settings → About**. Choose **Check for updates**, then **Update and restart** when ready. The update backs up the config and checks the downloaded program against the release metadata. This Windows x64 build is unsigned.

## Install

Download the ZIP from [Releases](https://github.com/DA-ASH0/SmoothLite/releases). Quit any running copy through its own menu. If switching from original Smooth, uninstall that copy yourself and keep its settings if you want to migrate them. Extract the archive and run `Install.cmd` as your regular user. The installer asks about starting at sign-in. This preview is unsigned.

The installer targets `%USERPROFILE%/Tools/Apps/SmoothLite` and backs up configuration files in `%LOCALAPPDATA%/SmoothLite`. The app hides the Explorer taskbar while replacement is active. To switch back, turn off **General → Replace the taskbar** or quit Smooth Lite. If needed, run `Restore-Windows-Taskbar.cmd` after quitting.

## Settings in 0.6.8

Drag the title bar to move Settings. Its position lasts for the current session. To change displays, release it on another screen running the SmoothLite bar. With keyboard focus on the title bar, use the arrows to move, Shift with an arrow for a smaller step, or Home to center. Escape cancels a drag. On short screens, choose a group and use the selector underneath to see its pages.

**Close** dismisses Settings. **Reload** redraws the taskbar and Settings in memory without restarting the program or reading preferences from disk. **Quit SmoothLite** exits and returns control to Windows. Both footer actions ask first. If saving fails, SmoothLite stays open so you can retry.

## Quick controls in 0.6.8

Click network or volume, or press **Win+A** when enabled. Choose the output name to switch speakers, or **Volume mixer** to adjust apps. Both expand above the controls on a bottom taskbar. Escape collapses the audio list. On short screens use the previous and next buttons to change audio rows. Scroll below Sound for more controls.

The network button reports physical Ethernet and Wi-Fi independently of the connection name. When both are active it shows **Ethernet** with **Wi-Fi connected**. In 0.6.9, use the separate Wi-Fi control to browse networks. The Bluetooth button keeps its separate switch and device list.

Right-click network or volume for **Check for updates** and **SmoothLite settings**. With Quick controls open, press **Shift+F10** or the **Menu** key, then **Down** and **Enter** to check for updates. Focused tray icons keep their own menus. Download and restart require a separate choice.

## Right-click menus in 0.6.9

Right-click Start and choose **SmoothLite Settings** above the taskbar lock controls to open General. **Windows Settings** opens the Windows app. Network and volume still offer the SmoothLite shortcut.

With recent files enabled, app menus show up to three supported documents from Windows Recent and Frequent. **More files** starts with the fourth. Select **Show latest files** if results arrive while you are navigating. Previous SmoothLite file pins remain stored but hidden. Steam provides Library, Store and Settings shortcuts. Windows pin state and private Jump Lists remain unavailable.

**Manage process** shows **End** and, when available, **Restart**. Both commands act immediately. **End can lose unsaved work** and terminates the targeted processes across displays and virtual desktops. Restart requests normal closure and waits up to 15 seconds for exit before relaunching. Use Escape or Left to go back without choosing either command.

## Earlier changes in 0.6.6

- Start now opens from the split dock. Adjust both under **Appearance → Dock and Start**. Saved size, magnification and glass settings override the new defaults.
- Right-click an app in Start or on the dock to browse its files. With recent files enabled, supported apps can show recent and frequent documents. Version 0.6.6 allowed up to four manual file pins per app. Windows pins may appear without a pin marker or be missing. Native custom categories and app-specific Jump List commands remain unavailable.
- Supported direct HTTPS workbook links on SharePoint and OneDrive open through an Excel **View only** request. Your handler and account determine access. Sharing links with queries, ambiguous targets and extra switches are skipped. Cloud files cannot be pinned in SmoothLite.
- In 0.6.6, general Start Recent could include executable targets. Version 0.6.7 restricts that list to supported local documents.
- System panels show more detail. You can group metrics in a shared strip and retry failed update checks.

Verification covered automated tests and sample renders. Live Windows desktop, Excel, screen reader and upgrade behaviour remain untested for this release.

## Taskbar editing

New profiles start locked. Existing profiles keep their saved lock choice. Right-click **Start** on the taskbar and choose **Unlock taskbar**. With the keyboard, open Start with Win, leave the search box empty with no item selected and press Shift+F10 or the Menu key. The Start panel’s padlock locks your Windows session. Select one category at a time. Use the back arrow, Left or Escape to go up a level.

- **Appearance** changes colours, glass, spacing, widget layout and animation.
- **Functionality** controls placement, auto-hide, app behaviour, Start and shortcuts.
- **Features** groups visible widgets, background apps, Quick controls, Home, notifications and integrations.
- **System** contains general preferences, privacy and updates.

Drag widgets while unlocked. A right-click edit takes effect immediately. **Undo last edit** steps back through up to 16 recent widget layout and style changes in this session. It does not undo pinning or changes made in full Settings. Choose **Lock taskbar** when finished to clear this history and prevent accidental drags. Your lock choice is saved.

Full Settings remains available while locked. Select a group in the sidebar to reveal its pages. While locked, Settings directs you to the Start button to unlock the taskbar. While editing, you can lock it again from Settings.

## Using the bar

- Click the clock for a month with appointments, independent of the media pill.
- Click network or sound to open Quick controls. Select the volume mixer to adjust individual apps.
- Right-click Start for Task Manager, Windows Settings, Power options and other Windows tools. Short displays group some commands under **Windows tools → Management**. Right-click network or volume for updates and SmoothLite settings. Right-click an app on the dock or in Start for **Pin to the bar** or **Unpin from the bar**, even when locked. Unlock for icon and layout changes.
- Use the chevron above the last visible app (below it on a top bar) or open **Quick controls → Background apps** for all available third-party tray icons, including icons hidden by earlier SmoothLite preferences. When enabled, **Win+B** focuses the first icon. Right-click for the app menu. Shift + right-click offers a confirmed end-process action for eligible owners.
- Select **Refresh** in the Background apps flyout to ask apps to register again. **Settings → Features → Background apps** also shows local counts. A generic icon can appear when a registered app provides a callback but no usable image. Apps that hide their icon or never register one stay out of the grid.
- Open Start and click **Layout** to adjust width, height, columns, icon size, recent files or all apps. Search uses its own results layout. Import Windows pins if the OS supports export. Choose **Edit Start** to organize pins into folders, then choose **Done**.
- **System → About and updates → Check for updates** reads stable releases from this repository. Choosing **Update and restart** checks the release asset size, GitHub SHA-256 digest and version and starts the replacement. These checks do not provide a separate publisher signature. Automatic checks are disabled.

## Build and test

Use Windows x64, Rust MSVC, Visual Studio C++ Build Tools and the Windows SDK. In the repository, follow the [local workflow](tools/WORKFLOW.md) for isolated tests, sample renders and packaging. For a source-only ZIP, set `SMOOTH_HOME` to a new empty temporary directory for the test session before running `cargo test --locked --workspace`. Build with `cargo build --locked --release`. The release asset is `target/release/smooth.exe` renamed to `SmoothLite.exe`. Do not publish personal settings, local logs or signing keys.

## Credits and changes

Modified 30 December 2026. Changes since upstream include isolated installation and preferences, taskbar positioning, Steam icon fallback, Start pin import, Hibernate, quick controls, tray management, a month panel, movable Settings and manual fork updates. The unreliable local Codex activity indicator is disabled. Optional integrations can use the network. All original copyright and license notices remain applicable. See [LICENSE](LICENSE) for GPL-3.0-only terms and the component directories for their additional notices.
