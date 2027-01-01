# How SmoothLite works

## Release checks for 0.6.15

Compare wired internet with secondary Wi-Fi, unknown and off radio states, and password recovery for secured versus open networks. Verify that delayed actions reject replacement targets. Inspect background app diagnostics and process commands at normal and constrained sizes. Treat live adapter transitions, registration recovery and process commands as separate desktop checks.

## Release checks for 0.6.14

Compare Background apps with an empty grid and a crowded grid at both taskbar edges. Verify that Refresh remains reachable. In Start, check search selection, F2 and editor focus. Synthetic checks cannot establish whether a third-party app responds to a registration request.

## Network status in 0.6.13

The status pill follows the internet profile Windows selects. A WLAN profile identifies Wi-Fi. For Ethernet, match the profile adapter to a connected physical interface. Keep unmatched internet profiles such as tunnels on the globe. A barred globe means no internet, and the tooltip distinguishes a local connection from being disconnected. An information symbol means Windows status is unavailable. A question mark beneath a wireless arc means signal strength is unavailable.

Quick keeps separate Ethernet settings, Wi-Fi chooser and radio actions. **Internet** marks the preferred link. **Connected** on a second link describes its physical state only. The Wi-Fi name remains in the details and tooltip when available. This supersedes the older Ethernet-first summary.

Match secondary Wi-Fi details to the connected physical adapter even when Ethernet is preferred. Read name and signal from a single matching active Windows profile, without requesting a scan. Keep missing signal distinct from zero bars. A failed, disabled or ambiguous Wi-Fi radio lookup does not mean Off. Show Status unknown when no link can be confirmed and offer Windows Wi-Fi settings in place of unsupported controls. Keep the network list and queued connection actions bound to the selected adapter. Drop obsolete scans and password drafts on adapter changes.

Recheck Wi-Fi controls against the painted adapter, network, profile and intended action before dispatch, including delayed accessibility requests. Bind retries to the current connection attempt. Failed joins, denied scans and timeouts never delete or overwrite Windows profiles. During password entry or after that specific password attempt fails, Network settings exposes a recovery hint to screen readers and in the panel. If Windows saved a wrong password, open Network settings, choose Manage known networks, forget that specific network and reconnect.

Use passive Windows notifications, resume, opening Quick and entering the status control. Schedule one follow-up 1.8 seconds after the last relevant change, independently of the Wi-Fi scan deadline. Retry failed network notification registration after a minute. No idle polling on a healthy subscription and no connectivity probes.

If Windows supplies no active profile and interface enumeration fails, show unknown status. While the pointer stays on the status button, resolve its tooltip from the repainted button on that monitor. This also keeps volume current without issuing another network request. Run `tip-local`, `tip-offline`, `tip-unknown` and `tip-both` with `verify-network` for detached status changes under one hover.

Compare `status-both`, `status-wired`, `status-no-signal`, `status-other`, `status-offline` and `status-unknown` with the corresponding `quick-` samples. Include `quick-both-wired`, `quick-local`, `quick-unplugged` and `mixer` at `compact scale=1.5 verify-audio`. Live route changes, sleep recovery, assistive technology and mixed DPI require separate desktop checks.

## Start recovery in 0.6.12

Undo restores the draft selection and folder metadata. An unchanged Windows import preserves implicit dock inheritance. Check both the visible layout and the effect of a subsequent dock edit.

## Calendar year boundaries

Timed events that cross into another year use day, month and year at both ends of the tooltip and Windows UI Automation description. Same-year ranges retain weekdays. The agenda row still shows the start time. Compare `calendar-year` and `calendar-long` with `verify-agenda` at normal scale and with `short scale=1.5`.

## Manage process recovery

If process verification fails, the dock keeps the menu open and announces the reason. Retry rechecks the original group. If membership changed, Back comes first and receives focus so the user can refresh the selection. Other errors focus Retry. Back, Escape and Left return to the invoking app menu or App actions. Reopen Manage process to select a changed group. A successful check leaves the available commands unselected. Labels are simply Restart and End. Menu activation ignores held Enter and Space repeats. A second click or tap from the same gesture is consumed across process menu transitions, including failed checks, repeated Retry and Back to either parent. Windows message times and the destination menu generation keep Back from also triggering Close or Close all windows. A fresh choice acts immediately.

Visible, cloaked and ordinary titled windows require a verified virtual desktop. Alongside the existing hidden message sinks, the dock recognizes hidden, uncloaked, zero-area IME, MSCTFIME UI and OLE DDE service popups only for the exact styles and owner patterns in `wins/scope.rs` when Windows reports no desktop entry. A null desktop ID alone, denied access or unavailable desktop manager cannot qualify them. An input helper without an app ID must resolve through inspected owners on the same thread and process. Reject conflicts, cycles and missing links. Compare the effective identity and owner links again before dispatch. A missing window ID falls back to the process app ID when available. Helpers stay outside the counts and normal close requests. The tray retains its separate confirmation and desktop requirements.

Synthetic samples `menu-retry` and `menu-changed` check detached focus, order and hit targets. Compare with `menu-process`, `menu-end` and short `menu-actions-edit`. Live app compatibility, screen reader announcements and popup transitions still need owner review.

## Start input and constrained search

Start routes each primary contact by input window and pointer ID through release or cancellation. Mouse events cannot finish a touch gesture. A queued movement or release checks the hold deadline before pan classification. Drag samples update insertion targets immediately while a 40 ms timer alone advances edge scrolling. With search focused, F2 edits the selected app only if its rendered ID still matches the live result. Editor Tab order follows Undo (when available), Cancel, Done from left to right.

Start uses the original Windows message times for holds and folder dwell, including across clock wrap. While Start is the front panel, keep delivered movement samples through queued dispatch so a swipe back to the origin stays cancelled and a centre exit resets dwell. Windows may combine motion before delivery.

Wheel and touch scroll overflowing search results by complete rows. Keep the selection in view and clamp it to the nearest visible row when scrolling past it. Arrow navigation still wraps from the search field. Short details cards omit artwork to preserve Open. Use the synthetic `search-last` sample with `verify-start`, including `short` and `compact`, to check visible row and Open hit targets and focus frames.

## Compact Start folders in 0.6.11

A folder uses the first member’s slot and previews up to four apps. The existing ordered Start IDs and app-to-folder map are enough to rebuild both levels. Reading a legacy layout leaves its interleaved pins intact. Moving an item rebuilds top-level units in visual order, including each folder’s ordered members. Shortcut resolution carries the folder mapping to the replacement ID. Windows import prepends only new IDs, using the effective dock list when Start is still implicit.

An overlap-only import leaves dock inheritance intact. Draft Undo reselects the original tile in its original folder or grid and restores keyboard focus. If a newly added tile disappears, focus moves to the first pinned tile or Cancel on an empty grid. Reversing Done restores legacy collapsed folder names together with the pin list.

The editor owns a draft, up to 64 undo steps and one reversal of the last Done while Start stays open. A concurrent change to saved pins blocks a stale save. Closing Start discards the draft. Neither the editor nor its undo writes dock pins. Layout and existing pin commands outside the editor keep their own behavior.

Pointer capture distinguishes a click, a 450 ms hold, a drag and vertical touch scrolling. The center of a second app needs 280 ms of continuous dwell before release can open naming. No gesture opens a document or launches the held app after the threshold. Only the Start panel takes primary pointer contacts directly. Settings keeps its separate input window. Move and position rows share the same model as drag. Stable item identity restores focus after a move.

App search rows and the matching Open button carry the rendered app ID and result index. Both use the same hold guard as pins, including the elapsed-time check on release if the timer ran late. Document and web results keep their ordinary actions. Before editing, a touch swipe in any direction pans or cancels. After a hold, or on a selected tile in the editor, movement can drag. Vertical swipes on unselected tiles still scroll.

Start automation targets bind the item, command and generation. Navigation, editing, search changes and reordering invalidate earlier requests before the next dispatch. Stale controls cannot follow a recycled position. Validation and save conflicts publish read-only status text and request a screen reader announcement. The name field also carries its current error. Use the synthetic renderer with verify-start on search, start-invalid and start-conflict to check the actual control tree.

Synthetic review uses start-grid, start-folder, start-edit, start-name, start-move, start-insert, start-compact and start-inside. Compact samples use 420 by 360 logical units. Sample icons can use initials. Check hardware touch, real icons, screen reader announcements, cross-monitor capture, taskbar transitions and outside clicks with independent Settings on an authorized desktop.

## Maintenance in 0.6.11

More apps uses the dock's monitor order and a scrolling grid of up to five columns. Tab and arrow navigation bring the focused tile into view even with only one row of space. Hide and Show again compare the complete app ID without ASCII case distinctions. Different profile suffixes remain separate.

Month arrows remember the selected day across shorter months. Selecting a date or Today starts a new preference. Imported events retain their explicit all-day status. A timed event lasting a full day or longer still shows its start time. Local entries without a time keep the midnight convention. Visible agenda rows expose read-only text to Windows UI Automation, including the full event title, timing and location. The bank and Islamic legend labels explain outlined markers on hover and through automation. Only local entries have a separate Delete button.

An outside press cancels the 30 ms reveal delay even when reduced motion skips the edge animation. Replayed pointer coordinates stay suppressed. Moving back even one pixel can reach the edge again. The switcher keeps its own movement threshold.

For offline checks render `more-apps` with `verify-overflow` and `calendar-long` with `verify-agenda` at normal scale and with `short scale=1.5`. The detached checks traverse 33 overflow tiles in both directions and inspect the second event in a single-row agenda. Compare `calendar-region` and `calendar-scroll` at the same scale. Live input, screen reader output, monitor changes and dismissal timing still need separate desktop checks.

## Outside clicks in 0.6.10

Activation alone misses clicks in an already active window. While a transient surface or a revealed bar can be dismissed, observe mouse button presses with a temporary low-level mouse hook. Queue only the press position in memory and always forward the input. The UI thread checks the native input windows across displays, including the joined Start dock. Keep drag capture, the colour picker and tray owner menus independent. If observation fails, the existing activation and pointer rules still apply.

On an outside press, cancel pending reveals and hover previews. Close menus through their normal invalidation path without restoring foreground. Use one reduced-motion update, detach outgoing visuals and hide the display surface immediately when empty. Suppress only the current pill deadlines so fresh alerts can still appear. Respect Never and the per-display Covered decision. Settings has its own window, retains the caret and drafts when parked, and does not hold a bar open. Its page selector and confirmations keep their own click handling.

Detached checks on 90698f0 plus this change cover Settings and the Start join at 100% and compact 150%, including interruption of a closing join. In desktop testing, click an already active app near each edge, click Settings through an unrelated menu and reopen from the edge. Verify actual delivery, focus, IME handling, drag capture, Narrator, mixed DPI and compositor timing.

## App dock in 0.6.10

Split retains the saved layout value, one glass backing and one input region. Count only visible app buttons when drawing the divider. Start and overflow do not create a group. Keep the existing per-monitor filter, running indicators and Windows process controls. The full Start join spans the pill. Balanced and legacy Quiet retain their ordering.

Pin and Unpin belong on the dock and Start app menu roots while locked or editing. They stay out of App actions and Taskbar edits. Recheck the target before adding a pin. Explicitly pinning a hidden app reveals only that app, keeping an existing pin in its original position. Prefer registered identities and separate browser profile shortcuts. For an unregistered program, use the process image path, preserving its spelling across windows. Never capture the window title, browsing address or command line for a new pin. Leave file and tray controls alone.

Use detached bar and start-dock samples with browser, pinned, compact, small-bar, top and verify-dock. Compare menu-browser with browser and short at 150% before and after pinned. Also check menu-steam-edit and menu-steam-start on a short display. Real Firefox profiles, keyboard return, Narrator, hover magnification, live glass and mixed displays still need desktop testing.

## Independent Settings window in 0.6.9

The existing normal-order Settings window has a separate surface and automation slot. Only one panel owns keyboard input. Switching to Start, Quick or a dock app parks Settings with its page and scroll intact. Returning to the window resumes it without reopening the page. A new Settings command opens General at the top. Named page shortcuts and internal navigation retain their targets. Menus remain modal and confirmation requests retain their generation and command checks.

Settings uses the monitor work area. Verify both the Windows move result and the measured rectangle before caching a position. Retry once, then try the center of the available area. If all attempts fail, hide the unusable window and offer reopening. Display changes restore the logical scroll offset within the new limits. Fullscreen temporarily suspends Settings and returns it without requesting focus.

General, Themes and glass, Widget layout, Animations and Visible widgets use the full space below the page title. The sample strip, hover configuration and animation timer have been removed. Changes apply through the existing configuration path. Name, typeface and GitHub fields commit on focus change. A failed write keeps the pending batch for retry and prevents Quit.

Run the detached verify-settings check with settings-look and settings-motion at 100% and 150%. It creates Start alongside Settings and checks scrolling, focus, footer hit targets and Reload rollback. Check compact descriptions and the search engine selector for truncation. Live focus handoff, Narrator, mixed DPI, fullscreen return, real save failures and taskbar restoration still require a separately authorized desktop session.

## Quick controls and dock in 0.6.9

These changes supersede the combined network button in 0.6.8. The Network preference controls the wired and wireless group. Track hardware Ethernet presence separately from link state. Ignore filter interfaces, virtual adapters without the hardware flag and Bluetooth PAN. A disconnected physical adapter keeps its wired settings action. Wi-Fi retains its own network chooser and switch. If Windows reports WLAN connectivity without radio access, use Windows Wi-Fi settings. The status pill still summarizes both links.

Audio identity includes the action and, where applicable, the endpoint ID or grouped executable. Collapse and the two pane openers are distinct. Restore the compact page before repaint and resolve keyboard focus after repaint even when the item count stays the same. A removed item returns focus to Sound or the mixer when Sound is hidden. Reject stale accessibility commands at recycled rows.

Use the normal palette on both sides of the Start join. Interpolate between facing edges, exclude the rounded dock backing from the bridge and suppress the joined rim while open. Keep explicit island overrides, solid mode, active app highlights and shared hover behaviour. All Start marks fill the app icon square and share its vertical offset. Individual app artwork can include transparent padding.

Detached checks use quick-both or mixer with verify-audio and start-dock with verify-dock. Review short and compact samples at 150%, including disconnected Ethernet, both radios, top and bottom joins, split and continuous docks and sizes from 16 to 32. Live network changes, audio routing, Narrator, transparency over real windows, hover motion and mixed-monitor DPI still need desktop verification.

## Right-click menus in 0.6.9

This section supersedes earlier release notes on app documents, process confirmation and Start shortcuts. Start places SmoothLite Settings directly above Unlock or Edit, with a sliders icon distinct from the Windows Settings gear. Both SmoothLite entry points open General. In tight layouts, group Desktop with Run before hiding the direct Lock shortcut. Edit taskbar retains Lock.

Use supported Windows Recent and Frequent results for a resolvable app ID. Respect history preferences, retain Excel view-only links, and exclude Steam games and the verified client. Hide legacy file pins and preserve their stored records on save. Files first and Actions first determine order. Show three inline and page the remainder from the fourth. Reserve the final loading row so focused commands keep their positions. Show latest files applies late results on demand.

Manage process has no initial keyboard selection. Escape or Left returns to the invoking page. Restart and End execute immediately without displaying window or display counts. The taskbar identifies candidate processes only. On submenu entry, hold their process handles and count all their visible, cloaked or titled top-level windows, including other virtual desktops, dialogs and windows excluded from the bar. Hidden, untitled and uncloaked utility hosts are excluded from the count. Reject incomplete enumeration, ambiguous app identity, unverifiable virtual desktops and changed membership. At activation compare the taskbar group and the full snapshot, including desktop IDs, monitors, window threads and ownership. Check every retained process before dispatch and never reopen a PID for termination. Windows cannot make inspection and termination atomic across several processes. Restart requires one eligible owner, requests normal closure and waits up to 15 seconds. End forcibly terminates targeted owners and can lose unsaved work. Tray, Explorer, Reload and Quit retain confirmations.

Synthetic review covers Steam, Excel, late results, the two process commands and End alone, plus full and 350-unit Start menus. Live keyboard, screen reader, process handling, real history and multi-display behavior require separate desktop verification.

## Desktop notifications in 0.6.9

The opt-in path uses the public [Windows notification listener](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/notification-listener). Enabling banners switches the reader for Home and desktop alerts. This path does not use SQLite, parse launch data or load remote images. The older pill reader remains unchanged when banners are off. Desktop mode replaces mirrored notification pills and automatic login-code capture. Local screenshots, timers and update messages retain their own paths. Message text is hidden in banners by default. Opening Home can still expose permitted contents. Notification bodies and IDs stay in memory. An explicit mute stores the app identifier in existing preferences.

Access is requested only through the Allow access action in desktop mode. Check the user session, permission and [Windows notification mode](https://learn.microsoft.com/en-us/uwp/api/windows.ui.notifications.toastnotificationmanagerforuser.notificationmode) on delivery and before presenting a queued batch. Any restriction silences all custom alerts, including apps Windows might permit as exceptions. Local Quiet, a running focus timer, hidden displays and full-screen coverage also suppress banners. A lost listener, unknown mode or denied access cannot restore a Windows preference. Tell the user how to restore native alerts. Leave critical senders on Windows and mute them in SmoothLite.

The worker uses foreground change callbacks where available and reconciles snapshots within four seconds. Unpackaged hosts that reject registration use a 1.5 second fallback. Failed access backs off to 15 seconds. The first snapshot and recovery snapshots are silent. New identified IDs must be fresh within five seconds. An unchanged ID can refresh Home text without ringing. Unidentified senders and unreadable payloads remain Windows-only for banners. Transient or replaced messages, independent app audio, custom popups and tray-only balloons are outside the listener guarantee. The listener cannot infer whether a sender requested silent delivery.

One monitor owns the burst. A stack of at most three passive surfaces uses the same logical coordinates as visible islands, Quick, calendar, Settings, menus, tooltips and closing surfaces. Allow 12 logical pixels above the highest horizontal intersection. Use a single compact card if needed. Keep up to 12 pending IDs for 30 seconds when there is no space. The display timeout starts on presentation. A single Ripple can play per batch with a two-second cooldown. The compositor uses the normal popover entrance and skips it for reduced motion. Repositioning and privacy removal are immediate. No focus, input mask or activation is attached to these surfaces. Read or dismiss messages in Home or Windows. Clearing in desktop mode submits only the IDs present when clicked.

Sample render names include `banner-quick`, `banner-private`, `banner-wifi`, `banner-calendar`, `alerts-on`, `alerts-partial`, `alerts-quiet`, `alerts-denied` and `alerts-unavailable`. Use `short scale=1.5` for compact placement and `verify-settings` for detached keyboard and scrolling checks. Before recommending a native handoff, validate the standalone executable on a consented test machine with synthetic data. Include a history of more than three notifications because the legacy reader records a stability concern with Windows bindings. Test access denial and revocation, missed events, lock and resume, DND and priority exceptions, audible volume, native duplication, screen readers, mixed DPI and display changes. Never switch off notifications globally.

## 0.6.8 release

### Automation and keyboard focus

Each open, dismissal and branch change invalidates the previous menu generation. UI Automation providers and queued requests check the original menu generation and action, including the exact Settings confirmation command. A stale Reload request must never invoke Quit at the same row. Quick controls uses the same Wi-Fi toggle visibility rule for layout and rendering. After the layout changes, restore the focused action if still present and clear focus if it disappeared.

### Movable Settings and interface recovery

Settings uses an independent, normal-Z-order window with a rounded input region. Its content uses the same logical coordinates as the taskbar. The topmost overlay excludes the Settings sheet from its input mask. The title drag keeps capture on the original display until release, then uses the destination display's scale and available work area. Screen-relative positions last for the session. A missing display falls back to an active SmoothLite screen. A compact page selector keeps the four groups visible on short screens. Unlock remains exclusive to Start.

Settings opens confirmations above the invoking button with Cancel focused. Escape and cancellation return to the initiating control. Quit commits pending edits and checks saves before entering normal shutdown. Reload stages fresh taskbar and Settings pages on the existing glass surfaces, preserves scroll and retires the old pages only after all replacements are ready. Failed preparation drops the batch and offers retry. The process, services, desktop reservation and preference files stay in place.

Sample review on f793c14 plus this change covered settings-look, settings-edit, settings-background, settings-pages, settings-quit, settings-reload, settings-retry and settings-save-error. Compare short and compact light at 150% with menu-quick and start-dock. The verify-settings render option exercises detached composition, footer hit targets, focus, scroll and replacement rollback. Live checks remain for window stacking and focus, Narrator, drag capture across mixed DPI, disappearing displays, fullscreen and auto-hide, actual disk and device failures and Windows taskbar restoration.

### Quick controls and background apps

The chevron on the last visible app opens Background apps directly. It shares the Apps surface, moves with auto-hide and sits outside app hit targets. Mirror it below a top bar and omit it during the Start join or when no task is visible. Keep Quick controls as a second route. Hover previews clear the raised target on both edges. Screen readers can hit the tab outside the pill. Reject stale accessibility commands when a slot changes app or tray registration. The eight-column grid preserves registration indices and shows every available third-party icon regardless of old Pin, Alert, Flyout or visibility preferences. Leave serialized legacy choices readable. Ignore the old dock island during layout and editing. The former Quiet layout uses Balanced geometry. Keep Refresh under Features → Background apps and keep the owner’s click, double-click, right-click and confirmed process actions. Win+B targets the first available icon. The heading identifies keyboard focus.

Output and mixer share one expansion. The base keeps its bottom offset on a bottom taskbar. Up to eight sessions fit above Sound. On short displays Sound stays first, one audio row pages at a time and the other controls scroll together. When both the grid and the audio list overflow, the grid owns scrolling and audio uses the same pager. Escape restores the initiating control when present. Use existing compositor motion and reduced-motion behavior. No notification placement changes.

Use operational, connected hardware interfaces to identify Ethernet and Wi-Fi. An internet profile can identify WLAN or provide a network name. A non-WLAN profile alone does not establish Ethernet. Report unknown connection types conservatively. Keep Bluetooth and supported monitor brightness. Retire the panel shortcuts, session commands and power plan worker.

Synthetic checks on 0c04103 plus this phase cover the dock, 24 and 47 icons, simultaneous overflow, audio output, mixer, compact and short screens, network combinations and Quick menus. Verify real app callbacks, changing adapters, keyboard and screen reader behavior, animation, auto-hide, multiple monitors and mixed DPI separately.

### Start and context menus

Right-click Start for the three Win+X shortcut groups, followed by taskbar locking and editing. Power options goes to the Windows power settings page. Session commands stay in their existing panels. Task Manager is a built-in shortcut only here. Ordinary app search and Windows keyboard shortcuts remain available.

The stock Control Panel link resolves to Windows Settings. Use fixed destinations and the stock Windows PowerShell pair, with explicit elevation only for Admin. Explorer may substitute Terminal on some systems. Show Mobility Center when battery data is available. These are equivalents, not a live copy of Explorer’s menu. Keep the confirmed Restart Explorer command under the unlocked editor’s System section.

Start uses distinct Segoe Fluent symbols for each visible shortcut. Keep the text labels and the administrator shield in both full and compact layouts.

Quick’s context menu offers Check for updates first for keyboard continuity, then SmoothLite settings. Locked surfaces without applicable actions leave focus alone. App menus, tray owner actions and widget controls retain their own commands. Quit remains in Settings.

Synthetic review on 246ee5a plus these changes covered system-tools, system-tools-edit, windows-tools and management at full or constrained height, including 150% light mode. At 800 × 350 logical pixels the grouped pages keep Task Manager and unlocking on the root. Both menu-quick states match. CPU and Memory reclaim the footer space. Retest real Windows launches, consent cancellation, focus, screen readers and mixed-DPI anchoring separately.

### Steam shortcuts and Excel history

AppsFolder can return ERROR_NOT_FOUND for the argument string of the plain Steam client. For a target matching the verified client and protocol registration, read the typed property directly. Accept only a successful VT_EMPTY or a valid empty VT_LPWSTR. Errors, unsupported types, null strings, game IDs and nonempty arguments never qualify. Keep the existing selection-time registration check.

For read-only verification, pass installed app metadata through both Start and dock menu builders without dispatching actions. Compare aggregate Recent and Frequent counts with the merged Excel entries. An identical supported cloud workbook gets one View only row with both sources and no pin action. When selection is active, keep the current rows stable until navigation or Show latest files. Never record real document labels, paths or URLs.

## 0.6.7 release

### Taskbar locking and compact app menus

Only the Start button’s context menu offers Unlock taskbar. Left-click still opens Start. With Start open on an empty search and no selected item, Shift+F10 or the Menu key invokes the same button on that display. Focused items retain their own commands. The action handler checks the originating menu. Settings points to Start while locked and offers Lock taskbar while editing. The session lock in Start and Quick controls still locks Windows.

Review on e1c52ae plus these changes compared system-tools and system-tools-edit, locked-bar and edit-bar, menu-quick and menu-quick-edit. Only the locked Start sample shows Unlock. The volume menu still leads with Check for updates and Quick controls still opens with Sound. At 800 × 350 logical pixels, menu-actions-edit with the short flag groups icon, pin, edit and hide commands under Taskbar edits. This keeps the menu above or below the reserved strip. Manage process returns to its originating page and row. Test keyboard and screen reader behavior, live anchors, lock persistence and mixed DPI on the desktop separately.

The menu keeps a per-request index of duplicate ordinals and editable documents. Opening a page builds only the visible actions. New results, pin changes and history visibility invalidate the index. Closing the menu drops it. Steam tasks require a successful, empty AppsFolder argument read in addition to the client and protocol checks below.

### App menus

This supersedes the app menu and general Recent notes for 0.6.6 below. With history enabled, request both complete [Windows document lists](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-iapplicationdocumentlists-getlist) on the worker. Merge Recent before Frequent and retain both labels on matches. SmoothLite pins stay first and keep their own marker. Windows pin state, custom categories and task lists remain unavailable.

Direct document links require a successful read of the complete argument property with no arguments. Only the existing registered Excel adapter can interpret a single workbook argument. Start Recent accepts direct supported documents only. Both Open routes recheck the document and local drive before dispatch. Ordinary search results retain their own actions. Request type icons by extension without reading document content.

A plain desktop Steam entry must match the installed client path and a recognized protocol registration. Validate again on selection and pass only a fixed Library, Store or Settings URI to the client. Never interpret a task command line or attach these actions to game IDs. These are SmoothLite shortcuts. Actual navigation depends on the client.

The first sample review on 3933440 plus these changes found matching glyphs for Library and All windows. The revised Library uses books. Compare menu-steam, menu-steam-start, menu-excel and menu-files with menu-steam-edit and menu-actions-edit at compact 150% in light mode. Up to three destinations appear on the root. Short displays reduce inline documents, shorten file pages and move secondary commands into App actions when needed. The compact unlocked sample retained the window and editing commands in that branch. The file sample separated type icons, pin state and source labels. Synthetic app headers may show initials. Menu previews no longer enumerate personal wallpaper folders.

Verify live icons, Steam navigation, real Windows lists, default handlers, keyboard and screen reader return, late results, monitor edges, mixed DPI and reduced motion separately. Sample renders and model tests do not establish desktop behavior.

### Sound first and manual update access

The default 384-unit Quick panel puts output, mixer, mute and master volume together. The old default device sequence [0, 1, 2, 3] becomes [2, 0, 1, 3] on load. The old format cannot distinguish a deliberate return to that exact default. Other orders and hidden devices carry over. New edits set custom_device_order so a later network-first choice survives reload. Hiding Sound leaves volume and mixer available. Display brightness still depends on the active monitor and the existing preference.

The volume mixer measures the master controls and Apps heading, then reserves one row for an empty list or up to eight visible sessions. Short screens reduce that count. Only the session list scrolls. Compare mixer-empty, mixer and mixer-long with and without the compact flag.

The radio icon toggles its device. The name opens details. Power mode lives in the footer when last in the device order. On batteryless systems the microphone indicator opens microphone privacy settings separately. The Shortcuts page keeps the existing tool order, visibility and actions. Its manual update button remains reachable even with every tool hidden. Back opens the main page. Escape retains the existing panel dismissal and Wi-Fi password cancellation rules.

Right-click the network and volume button for **Check for updates** above the status commands. The idle bar has no general keyboard traversal. Open Quick controls with Win+A when enabled, then Shift+F10 or Menu, Down, Enter. A focused tray icon retains its own context menu. Keyboard and UI Automation users can also activate Shortcuts then Check for updates directly. QuickUpdate resolves the status button on the originating monitor and shares the existing updater, including busy and retry handling. Other update routes retain their original owner. Download and restart require another action.

Sample review on 341dca5 plus these changes covered quick, quick-display, quick-desktop, quick-shortcuts, tray-quick, mixer-long, menu-quick, menu-quick-edit, update-checking and update-offline. At compact 150% the tray and footer fit, and the mixer keeps its header above the scrolling sessions. Long network names use an ellipsis and retain their full detail. Verify real focus, assistive technology, mixed-DPI placement, auto-hide, audio hot-plug and transitions separately.

SmoothLite builds on Smooth 0.6.0. The fork-specific status below takes precedence over inherited architecture notes. See the [local workflow](../tools/WORKFLOW.md) for verification and releases.

## 0.6.6 release

These changes supersede the corresponding 0.6.5 baseline rows. Verification used automated tests and sample renders. Live desktop checks remain open.

The Start join uses the painted curve for its input region. Reopening clears the closing panel and join before drawing replacements. Instant and Windows reduced motion apply to Petals as well as the menu. Quiet temporarily moves pinned and alert icons behind the tray arrow and preserves their settings. Frosted uses the default 62% tint. Other saved live tints outside the presets appear as Custom.

When desktop space is reserved, Comfortable uses 62 logical pixels and Compact uses 58 to accommodate the 46-pixel resting notification pill. Auto-hide leaves the desktop unreserved. Check maximised windows on both edges after changing sizes during desktop verification.

| Area | Behaviour | Desktop verification still required |
| --- | --- | --- |
| Start | Start stays horizontally centred on the active monitor. Full pill rises from Petals and widens across the shortcuts with a continuous blue-violet join. Closing reverses the curves. Normal speed uses 225 ms in and 160 ms out. Reduced motion uses zero. | Check mouse and Win key, rapid reversals, hidden dock, left and centre layouts, search, mixed DPI and display changes. |
| Dock | Split dock keeps pins in place when opened and groups other window apps separately. More apps stays separate from the tray. New profiles use Comfortable (50 logical pixels tall with 30-pixel icons), Lift, Frosted and Dots and bars. Saved sizes, magnification and glass preferences take precedence. | Check pin changes, overflow, the divider between visible groups, tray focus, live blur and the join on both edges. |
| Appearance → Dock and Start | Alternatives include Balanced, Quiet, Compact, Still, Enlarge, Corner badges, Tinted, Solid, Petals bridge, Swept edge, Slide, Fade and Instant. Descriptions stack above choices on narrow screens. Use the sample renderer with `start-dock` and `settings-dock`. The optional `verify-dock` flag exercises the compositor off-screen with sample data. | Verify keyboard and screen reader access, scrolling and persistence on the desktop. Static samples cannot confirm live animation timing. |
| Settings | Functionality → Start and search offers Petals by default, Tiles, Home and Orbit. Files first shows up to three files. Actions first keeps them under Files and pins. Appearance → Widget layout offers Separate pills by default or Shared strip. | Verify keyboard focus and persistence across a normal user-initiated relaunch. Check scrolling and screen reader names. |
| App files | With Show recent files on, Start and dock app menus request up to 32 entries each from Recent and Frequent, in that order. SmoothLite pins come first (up to four local files per app). Files first shows three entries. Files and pins and SmoothLite pins have six entries per page. Late results wait for navigation or Show latest files when a selection is active. | Verify keyboard focus and pointer stability, paging, mixed DPI, missing files and registered default handlers. |
| Excel | Direct local documents use their default handler. A shortcut must match the app's registered Excel executable and contain just one supported workbook. Supported cloud entries say View only. The worker keeps results in memory for the menu. Cloud entries cannot be pinned in SmoothLite. | Compare with native Excel using disposable fixtures after separate desktop approval. Check account prompts, unavailable handlers, actual argument formats and read-only behaviour. |
| App actions | Open and Run as administrator precede organisation controls in Start. Locked dock menus retain launch, window and process actions. Manage process confirms the target across displays. Restart requests normal closure for a single process, then waits up to 15 seconds for exit. End is forceful. Start → More Windows tools has a separate Restart Explorer confirmation. | Verify PowerShell consent and cancellation. Use disposable apps to test changed targets, blocked exits, unsaved prompts and timeout. Test Explorer recovery separately with approval and no file operations in progress. |
| Shared strip | Enabled CPU, RAM, traffic, disk and AI readings share the first metric's position while locked. Each opens its own details. Unlocking restores the individual widgets for editing. | Check narrow widths, multiple AI accounts, both traffic rates, individual hit targets, unlock and relock. |
| Manual updates | A check clears any previous offer, suppresses duplicate requests and displays the time of a successful check. A failed check can retry only the lookup. A failed download or verification names the running version and explicitly labels the restart on retry. | Check the panel with and without connectivity, dismissal while fetching and recovery after an interrupted download. The in-memory probe stops before replacement. |
| System panels | CPU and RAM show top apps and open Task Manager. Download and upload have independent scales and peaks over the displayed samples. Drives separate activity from capacity, with scrolling above a fixed action. AI usage shows the last update for older data and stops predicting exhaustion after 30 minutes without a fresh reading. | Check scrolling, keyboard navigation, high DPI and long translated labels. Compare idle and active traffic, mounted drives, round trips to Windows settings, and real provider refresh. |

### App menu input and recovery

An open menu owns keyboard input and Windows UI Automation focus, including before a row is selected. Editing and clipboard shortcuts cannot target the search field behind it. Paging focuses the first file or pin command after layout. Back returns to SmoothLite pins on the originating page or Files and pins in the app menu. Loading is a status row. When focus or hover would be displaced, the same space offers Show latest files once new items are available.

Duplicate names use numbered labels. Local duplicates also show a parent folder when available. Local pin controls expose the folder to screen readers and on hover. Cloud duplicates use only their number and view-only filename. Older unsupported pins count toward the same four slots until removed individually in SmoothLite pins. Their saved values are never presented or launched. Check focus announcements, duplicate labels, pagination and delayed results on the desktop before closing live verification.

### Separate follow-up for general Start Recent

The inherited general Start Recent list in platform apps::recent accepts existing shortcut targets including executable files. Start displays those through Act::Url. This is separate from the per-app document reader. Review target filtering and compatibility with synthetic fixtures in a later change. General Start Recent behaviour is unchanged here.

### Windows menu parity remains open

[GetList](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-iapplicationdocumentlists-getlist) can return items also pinned in Windows. It offers no reliable pin marker or complete pinned category. Only explicit SmoothLite file pins get a pin glyph. Windows taskbar app pins, SmoothLite app layout and SmoothLite file pins remain separate. [Custom destination lists](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-icustomdestinationlist) let apps publish their own tasks. No supported general way to enumerate or invoke another app's entire task list was identified. Existing launch, window, tray and confirmed process actions remain available. Native custom categories, app-specific Jump List commands and complete Windows pin management remain unresolved.

The reader checks the full [argument property](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ishelllinkw-getarguments) without resolving or executing a shortcut. Excel links accept xlsx, xls, xlsm and xlsb. Cloud support is limited to direct HTTPS paths on a single tenant label under sharepoint.com or d.docs.live.net with simple ASCII segments and %20 spaces. Sharing links with queries, fragments, other escapes, additional switches, UNC paths and ambiguous targets are skipped. The click builds an [Excel view request](https://learn.microsoft.com/en-us/office/client-developer/office-uri-schemes) from the validated address. The handler and account control access. SmoothLite keeps cloud URLs out of settings, labels, tooltips, accessibility text and diagnostics. History is never queried when disabled.

### Sample review

The native renderer accepts start-dock, menu-excel, menu-files, menu-more-files, menu-duplicates, menu-legacy, menu-loading, menu-ready, menu-powershell, menu-process, menu-end and menu-explorer. Optional arguments include mark=0 through mark=3, actions and strip. Fixtures use sample data. The preview uses initials for packaged apps. No fixture performs an app action.

Review A found ambiguous process targets and a missing upload rate in the strip. Review B restored the upload rate, named the target and action, added icon samples and clarified Files and pins. Static renders cannot establish motion, Windows data availability or real input behaviour. Owner acceptance remains open.

The next review used 9c7f0b9 plus local widget and updater changes. The first update failure preview buried a verification error below release notes. The final stuck and update-offline previews put the cause and recovery controls together. The original shared chart made small uploads hard to read. The new separate traces use the same sample history with a peak label per direction. A constrained CPU preview exposed a scrollbar over the numeric column. Compact panels now reserve space and end at whole rows. Sample light-theme warning labels were below 4.5 to 1 contrast. Revised label colours have a regression test against the sampled backgrounds.

Use the renderer with widget-cpu, widget-memory, widget-network, widget-disk and widget-ai. The optional empty-stats, many-drives and compact arguments exercise unavailable data, scrolling and an 800 × 450 logical display. The update states include update-checking, updated, update-missing, update-offline, update, updating and stuck. All versions and errors in those renders are fixtures.

## Feature status at 0.6.5

These are source and sample-render findings. The last column needs separate desktop verification or further work.

| Area | Implemented | Limits and checks |
| --- | --- | --- |
| Taskbar | Per-display overlays, Explorer hide/restore and a detached watcher. Lock defaults on. Unlock enables drag, zones, spacing, app icon size and per-widget colour, corners, tint and outline. | Layout is shared. Test mixed DPI, reconnects and recovery. Undo covers up to 16 in-session layout/style snapshots and clears on lock. Pins and general settings are outside its scope. |
| Settings | The sidebar and editor group Appearance, Functionality, Features and System. Full Settings is available while locked. The sample strip previews presets, type and motion. | Direct edits can take effect immediately. The strip approximates glass. Check keyboard access, scroll cues and dim helper text. Some new strings bypass localization. |
| Motion and placement | Wave, Slide, Fade and Zoom, Windows animation preference, panel anchors and an entrance delay for flyouts. Start uses the centre of its display. | Centred sheets bypass the reveal delay. Test rapid reversals, top and bottom edges, reduced motion and focus across displays. |
| Tray | Five-column maximum overflow, owner count, Pin/Flyout/Alert, registration refresh, forwarded clicks and a management list. | Multiple icons can share an owner. Check real third-party menus, elevated apps and refresh on each screen. See [diagnostics](#notification-area-icons). |
| Start | Search, adjustable dimensions, 4–8 columns, 20–40 px icons, folders, recent files, app list, Windows tools and conditional Hibernate. | Windows export depends on OS support. Import flattens native folders and merges unique IDs ahead of existing pins. Check local folders and order after repeated imports. Sample app icons can fall back to blank document glyphs. |
| Clock and controls | Independent monthly calendar with events. Quick controls include configurable shortcuts, audio devices, expanding mixer, network, Bluetooth, power and display brightness. | Battery and display controls depend on hardware. Check a desktop without a battery, a long session list, month navigation and small work areas. |
| Widgets | Two-line traffic rates, CPU, RAM, disk, AI limits, visibility options, custom icons and Steam fallback. The fork disables Codex activity at config load. | Check long values and disabled integration activity. Keep usage limits independent of activity tracking. |

## Priorities for review

1. **Recovery first.** Prove startup readiness, prevent competing installs and make rollback preserve configuration. Test the existing watcher before considering extra recovery machinery. Preserve the separately confirmed Restart Explorer command and verify its recovery path. Tray refresh already requests registration without restarting Explorer.
2. **Desktop reliability.** Exercise tray callbacks, popup timing, keyboard focus, mixed scaling and accessibility. Measure idle CPU/GPU, memory and wakeups with hidden widgets, auto-hide and reduced motion before adding OLED options. Improve sample icon fidelity and reuse shared panel styles.
3. **Editing clarity.** Compare a temporary unlocked indicator and drag handles, setting search and per-section reset with undo. Consider favourites, recent changes and shortcut remapping only after observing navigation problems.
4. **Portable layouts.** Design versioned backup and restore with a preview and sensitive fields excluded from exports. Use this foundation for optional profiles and display overrides with a safe fallback when hardware changes.

These are candidates for planning. No release scope is implied.

## Rules

1. **The taskbar can always be brought back.** Everything that touches it is written so that the program may die on the next line.
2. **Nothing runs when nothing happens.** The program sleeps in `GetMessageW`. There are no frames, no polling for things that can
   announce themselves, and what must be polled (processor load, for example) is polled only while it is on screen.
3. **What moves is moved by the compositor.** The program says where things should end up; Windows' own compositor gets them
   there, on its own thread and at the refresh rate of each screen. A busy program does not make a movement stutter.
4. **What can be decided without Windows is decided in `core`** and has tests.
5. **No guest code in other programs.** No injection, no hooks inside other processes, no changed system files.

## Crates

```
motion   springs; no dependencies            ┐
shapes   colours, palettes, rectangles       ├ MIT or Apache-2.0, usable on their own
compose  glass, text, small moving parts     ┘
core     settings, dates, search, parsers, which button belongs to which window
platform windows, keys, sound, media, network, notifications, taskbar, tray
shell    state, views, input, and the loop that ties them together
```

`compose` knows nothing about the shell, `platform` draws nothing, and `core` has no Windows in it.

## One screen

Each monitor has a pair of windows covering all of it:

- the **showing** window has no redirection bitmap, holds the tree of visuals and lets every click through;
- the **input** window is invisible and has a region cut to the islands and panels, so clicks elsewhere reach whatever is below.

One pair per screen, however many islands there are, is what makes a pill able to grow into a panel without any window being
resized. With *Floating panels* enabled, the same pair draws the panel separately and leaves the islands in place.
Neither window ever takes part in Alt+Tab, Win+Tab or “show desktop”.

Above the painted content come live window pictures from the window manager (`compose/thumbs.rs`).

## Glass

A `Glass` is a backdrop, a tint, a rim, a shadow and content. All of them are tied by expressions to **five numbers in one property
set**: x, y, width, height, corner radius. The springs run on those numbers. The parts cannot drift apart while the shape
changes, because none of them has a size of its own.

Three backdrops: *live* (blurred windows behind, from the host backdrop brush), *wallpaper* (a blurred picture painted once, the
cheapest that still looks like glass) and *solid* (also used when Windows is told to show no transparency).

The live backdrop shows what is behind the *window*, never the glass below in the same window. So a menu, which opens over panels, has a second
blur between backdrop and tint that takes care of those (`Glass::over`).

## Movement

`motion` describes springs by angular frequency and damping, and keeps an exact model of each one that runs. When a movement is
interrupted, the model supplies the position and the velocity at that moment and the next spring starts from there. This avoids asking
the compositor, whose answer would be a frame old.

Measured, because the documentation says otherwise: what the Windows spring animation calls `Period` is `1/ω`, not the time of one
oscillation.

Three things move on layers of their own, so that they never have to know about each other:

- An island sits in a *carrier* (`compose/play.rs`) that takes it over the edge of the screen and back. All islands set out from the pointer: the delay grows
  with the distance to it, and what is close starts smaller and is damped less, so it swings further. That is why the bar looks fullest where the
  pointer is. A carrier that is called back halfway turns around where it is.
- An app icon is two visuals. The outer one glides along the bar and grows under the pointer, by an expression; the inner one is squashed by a click
  and hops.
- The highlight of a button is squeezed, and a round light clipped to the button spreads from the click. It is thrown away afterwards.

To put a moving value somewhere *at once*, start an animation of a millisecond (`glass::put`). Stopping the old one and setting the value looks right
and is wrong now and then: the compositor skips a value it believes to be there already, and does not know where an animation has left it.
For the same reason a spring from a value to the same value is not started at all.

If Windows is set to show no animations, values jump and only short fades remain.

## Painting

A view is a function `fn(&mut Ui)`. It draws itself and, in the same pass, records what it is made of: clickable spots with their action and
accessible name, and things that must move (progress, wave, caret, running text). The record is then used for hit
testing, keyboard focus, hover frames and screen readers. There is no tree of widgets that could disagree with the picture.

Everything that changes has a topic (a bit). A message sets bits, and a surface repaints if it cares about one of them. Long lists are
painted in strips, only near what is visible.

Direct2D draws into composition surfaces. The device is WARP, Windows' software rasteriser: the pictures are small and
rarely change, and on the computer this was written on the driver of a hardware device alone took the program from 31 to 110 MB. The blur, the springs and the blending are done by
the compositor on the graphics card either way. The device can be lost at any time, so everything on it can be rebuilt.

Icons are taken straight from the files they are in. The usual way, `IShellItemImageFactory`, leaves every icon it has touched in a list of the shell's, at
256×256 and for as long as the process lives, which made 48 MB for some 230 apps.
A program with no icon in its file is asked for the one its window shows.

## The loop

```
wait → window procedures write events into a queue → events and messages from
threads change the state and set topics → repaint what cares → publish names
for screen readers → wait
```

A window procedure only writes down what happened. Nothing re-enters the program halfway through a change, which is what makes one
mutable `App` possible without locks.

Four things learned the hard way:

- wait in `GetMessageW` with a timer, not in `MsgWaitForMultipleObjects`: the compositor sends out changes from inside `GetMessageW`;
- `GetMessageW` handles *sent* messages without returning, so an event written down there is followed by a posted one;
- the dispatcher queue controller must live as long as its thread;
- do not touch the compositor in a tick that changes nothing, because every touch makes it draw a frame.

Slow work (files, network, icons, sound, media) lives on other threads and answers with messages.

## Keys

The low-level keyboard hook has a thread to itself and only runs a small state machine (`platform/keys.rs`, tested key by key). If the hook did
not return within the time Windows allows, it would be removed without notice, so nothing else may happen there. The machine also compares
its idea of the held keys with the real one, since key releases disappear behind the lock screen and administrator prompts. And a release always
goes where its press went: if Windows saw Ctrl go down and not come up, it would stay down for every program.

Windows opens its own Start when Win is released and no other key came in between, so a key without a meaning is slipped in. While some games
run, even minimised, Windows takes no keys from other programs. That is tried out at every press of Win. If it fails, Windows never hears
that Win is down, and what it would have done with Win+E and the like is done by the shell (`Key::Native`). In a game only Win on its own and Alt+Tab
are taken, everything else stays with Windows.

Not everything that changes the volume is a key. A gesture on the touchpad goes straight to Explorer, which shows its bubble. When that window
appears and the volume changes at the same moment, the window is hidden and the pill speaks instead (`core/bubble.rs`). One without the other is
somebody else's business: a program that sets the volume by itself, or the brightness, which has the same window.

## Handing on the keyboard

Start needs the keyboard, so its window is the one in front when something is launched from it. Windows lets a program we start take over from there,
but takes that right back at the next key, and the release of Enter is one. A browser that is running already never had it. The new window would then
lie on top without the keyboard. So whoever starts something says so (`App::expect`), and the first window that is new, or that flashes because it may
not come forward, is brought to the front by us. If the keyboard has moved on in the meantime, nothing happens. If no window comes, the keyboard
goes back to where it was before Start.

## What was copied

`core/stash.rs` keeps the list, `shell/clips.rs` does everything with it. Pictures are saved the way they were copied, each in a folder
of its own, so that the file can have a name that says something wherever it is dragged to. The folder is named after the
picture, so the same one is never there twice. There is room for 60 pictures and 150 other things; what is kept for good does not count.

Pasting is a short wait rather than an action. The thing goes on the clipboard, the window from before gets the keyboard back, and Ctrl+V is only
pressed once that window has had it for a moment and *every key is up*. An Enter still held down would repeat in the other window, and in a chat that
sends the message. If the window does not come, or runs as administrator, it stays with copying, and the pill says so.

A picture counts as a screenshot if it comes from a program that takes them, or right after the keys for one. It then flies from
the pointer to its place in the pill. While the editor of the Snipping Tool is in front, each stroke copies the picture again;
only the last version is worth keeping, so it replaces the one before.

Windows runs a drag in a loop of its own until the button is let go. That loop has a thread for itself (`shell/take.rs`), which borrows the state of the
mouse from ours, or the bar would stand still for as long. Only copying is offered, so no program can take the file out of the list.
The picture on the pointer is ours: Windows draws one only over programs that ask for it, and none on the way there. It leans back from the way it
goes, and a screenshot that nobody took flies back into the pill.

## Taskbar

1. `hide` writes the current state of the taskbar to `taskbar.txt`, then sets it to hide itself and hides its windows. While the file
   exists there is something to put back.
2. The guard process waits for the main one to end, for whatever reason, and puts it back. It is started by an intermediate process that ends at once,
   so it does not belong to the process tree of the main one and “End process tree” does not reach it.
   If Explorer is down at that moment, the guard keeps trying for ten minutes.
3. If both die, the next start (or `smooth --restore`) finds the file.
4. If Explorer restarts, it broadcasts `TaskbarCreated`. The new taskbar is hidden again.

Whoever asks Explorer for something waits for its answer. That is what the thread `taskbar` is for: the interface only ever leaves a
request there and goes on, even if Explorer never answers. On the way out it waits two seconds, and leaves the rest to the guard.

The bar reserves its strip as an ordinary app bar, so maximised windows end above it. A bar that hides by itself reserves nothing.
When our tray host forwards an app bar message to Explorer, it re-allocates the shared `APPBARDATA` block for Explorer's process and
copies Explorer's updated rectangle back, so in-process, elevated, and third-party app bars work without spawning helper processes.

## Hiding

What a screen shows of the bar is one of four things (`Side` in `shell/overlay.rs`): all of it, only the pill, only a panel in the middle
of the screen, or nothing. A pure function decides, from whether the bar is unwanted there (a full-screen window, the setting, a window that
reaches it), whether the pointer called it back, whether something of it is open, and whether the pill has something to say.

- The islands are one row in the middle of the screen. A pill that comes out alone takes the middle itself, and slides to its place in the row
  if the rest of the bar follows.
- With nothing to show, the window is hidden too, so the system can hand the screen to a video or a game directly.
- The input window keeps a thread of two pixels along the edge. Touching it lights up the place at once, and 30 ms later the bar comes out
  from there. It leaves once the pointer is 80 units away.
- What is full screen has the edge to itself, without the thread. A video has buttons down there, and in many games the pointer wanders about
  unseen while the mouse turns the view.
- The space between an island and the edge belongs to the island. The pointer that called the bar is right there, so it already points at something,
  and the edge is easy to hit.
- To notice windows that come close, Smooth listens to the end of every move, and to changes of place only from the thread of the window in
  front: listened to globally, they are reported for everything that moves, the pointer included. A look every two seconds catches the rest.

## Moving windows

A preview dragged out of the bar becomes a card of its own (`Overlay::haul`). It follows the pointer without a spring, on every
screen it touches, so between two screens each shows its part. The outline is where the window will go; no outline means that
letting go changes nothing: over the bar, over the place the preview came from, or on the same screen for a maximised window.

`wins::landing` works that out from the window as it is now, and `wins::move_to` does it. An ordinary window keeps its size,
corrected for the scale of the other screen, and its invisible edges do not count. A maximised one has to be restored first:
Windows keeps it on its screen otherwise. Everything is posted, never sent, so a program that hangs cannot take the bar with it.

The live picture is moved, not registered again, or it would blink with every step of the mouse.

## Notification-area icons

Quick controls and the direct flyout share live third-party registrations. Keep GUID and numeric identities distinct, including multiple icons from one owner. A hidden or Windows system icon stays excluded. A generic glyph replaces missing artwork only for a live registered owner with an app-range callback. Recheck the window owner before sending actions. Never infer an actionable icon from Windows history or a running executable.

The flyout and Settings offer Refresh with a four-second cooldown. Reuse the tray listener timer for one settled retry after startup or Explorer replacement, with at least a minute between automatic retries. Preserve targeted recovery for known missing owners. No healthy idle broadcasts. Settings separates current inventory from session events. Count usable callback registrations newly reconstructed or completed by a modification, stale removals and rejected requests (incomplete, invalid owner or invalid identity). Recovery counts are transitions, not a count of all missing apps. Without artwork an unknown modification must supply a live owner, valid callback and explicit visibility. Never assemble unrelated updates or infer a target from Windows history. An app that ignores re-registration can remain absent. Keep these diagnostics in memory without logging icon text.

Programs send their icons to the window of class `Shell_TrayWnd`. Smooth has one of the same name in front of Explorer's, reads each request, and
passes it on unchanged, so Explorer stays up to date and takes over without a gap when Smooth ends. The layout of those requests is
not documented by Microsoft; the notes of the [ManagedShell](https://github.com/cairoshell/ManagedShell) project (Apache-2.0) were the source.
The parser accepts any bytes without panicking.

## Limits and faces

Plan limits are read, never asked for. `core/usage.rs` turns each source into the same accounts: the files T3 Code refreshes in
`~/.t3/caches` (only the limits; the rest of those files is left alone), the sessions Codex writes down, what Claude Code hands to its status
line, the history the Claude app keeps of its percentages (without when they start over; that is taken from another reading if one knows), and files or addresses in a format of our own. The same account from two sources is one account, with the newer numbers. An
account T3 Code has not refreshed for a day longer than the others is a leftover and is not shown. Numbers, bars and rings say what is left, unless the settings ask for what is used.

The agents of T3 Code come from its database, `userdata/statev2.sqlite`. It is opened read-only and only for the length of one query (3 ms on a
database of 1.2 GB), because T3 Code replaces the file when it tidies up, and only after its write-ahead log has changed. The query asks for
titles and states, never for messages. `core/agents.rs` decides what they mean, by the rules T3 Code applies itself. A database this does not
understand is the same as none.

Windows gives other programs the words of a notification but not its picture. That is in the original text, which Windows keeps in
`wpndatabase.db`; it is opened read-only, with the SQLite that comes with Windows, and only when there is a new notification. That there is one shows in the size and
the time of that file and its write-ahead log: asking Windows for the list takes several calls into another process for every notification in it, which with
50 of them was all the work an idle Smooth did (`core/looks.rs`). If reading ever stops working, the icon of the app
is shown instead.

The same text can say where a click leads. An address that anybody can open is opened; what only the sender understands is not guessed at, and the app
comes forward instead. A message never puts a window away, as a click on the icon does.

## Uninstalling

Windows has a list of apps and a list of uninstallers, and nothing that ties one to the other. `core/removal.rs` does, by the name without its
version, the program the entry shows as its icon, and the folder. A folder that holds several entries proves nothing, and two entries that fit equally
well are none. Then, and for everything without an entry, the menu leads to *Installed apps* in the settings of Windows.

Packages are removed by Windows directly, games by Steam, and the rest by their own uninstaller. Quite a few of those ask nothing, so Smooth does, and
names what the entry says: “Git”, not the “Git Bash” that was clicked. As uninstallers copy themselves elsewhere and end at once, the end of the
process means nothing. An app counts as gone when its entry is, and only then do its pins go.

## Updating

The fork disables automatic checks in `crates/shell/src/lite.rs`. A manual check reads Latest from DA-ASH0/SmoothLite. `crates/core/src/release.rs` checks the stable numeric version, fork URL prefixes, size (1 byte through 64 MiB) and SHA-256 metadata for `SmoothLite.exe`. The shell offers only newer versions. A missing response can trigger a local GitHub CLI fallback.

The platform example `probe release` checks the public release metadata, parses it with the app's release reader and verifies the executable size and digest in memory. It never writes or runs the download. It compares with the build version. Verify the installed file separately before drawing conclusions about the desktop. The probe does not test the GitHub CLI fallback or the replacement and restart sequence.

After confirmation, `crates/shell/src/update.rs` verifies length and digest before executing the download. The unsigned executable and digest depend on the same publishing account. Independent signature verification would require a separate trust anchor.

### Handover and failure cases

1. Copy an existing config to `config.before-X.Y.Z.bak`. Write the sibling `SmoothLite.new.exe`, flush and require the exact `--version` response `SmoothLite X.Y.Z`.
2. Rename the running binary to `SmoothLite.old.exe`, promote the new one and start the old file with `--handover`. Rename and spawn errors have best-effort recovery.
3. Wait up to 20 seconds for the original process. A timeout returns after the swap. Otherwise start the promoted executable. A spawn failure or early unsuccessful exit attempts binary rollback. A successful exit or survival for 20 seconds counts as success even without a window. A hung launch can therefore pass.
4. Normal startup schedules cleanup of the old and staged files. A failed launch does not automatically restore the config. A retry of the same version can overwrite its backup.

The app mutex is per data directory. The installer checks for running copies and the UI blocks repeated downloads while busy. Neither is a shared installation lock. Future validation should cover concurrent operations, failed backup, rename failure, a stalled launch and configuration migration. Preserve the asset name and version response for earlier clients.

## Files

In `%LOCALAPPDATA%\SmoothLite` (or the folder in `SMOOTH_HOME`):

| | |
|---|---|
| `config.toml` | settings; a wrong value falls back alone, an unreadable file is kept as `config.broken.toml` |
| `todos.json`, `events.json`, `stash.json`, `screen.json` | your data |
| `stash` | the pictures that were copied |
| `taskbar.txt` | there only while the taskbar is hidden |
| `timer.json` | there only during an update: the timer that was running |
| `update.json` | which version ran last, and which one you have been told about |
| `claude.json` | the last plan limits Claude Code reported |
| `crash.txt` | the last panic, if there was one; it is not sent anywhere |

The shared store uses atomic replacement. Configuration backups and executable handover are separate operations.

## Trying things

- Use the off-screen renderer for development. `--try` starts a live shell and is outside routine testing.
- `smooth --render <view> out.png [light] [pl|ru] [scale=1.5] [wall=picture.jpg]` paints one view with made-up data and no window: `bar`, `home`,
  `month`, `notes`, `start`, `search`, `clips`, `clips-pictures`, `shot`, `quick`, `wifi`, `sound`, `weather`, `switcher`, `settings-look`, `widget-ai`, `pill-timer`, `update`, `updating`…
- `smooth --render layers <folder> <view>…` takes views apart: the content without the glass, icons on their own, and `layers.json` with where it all goes.
  Views can have a value there, such as `pill-volume:0.4` or `search:timer 10`. Pictures and the film are put together from these.
- `SMOOTH_HOME` is the data folder. Two copies with different folders can run at once.
- `SMOOTH_SCREEN=1` uses that monitor only, counted from 0; `1,2` uses both. `SMOOTH_TEST=1` is for automatic checks: the program takes neither the focus nor the clipboard.
- `cargo run -p smooth-platform --example probe -- <part>` prints what the platform layer sees.

## Left out on purpose

- An assistant to chat with: not before 1.0. It needs keys, a renderer for answers, and a good reason to be in a shell.
- Updates that install themselves: a shell should not restart in the middle of something.
- Replacing Win+Tab and virtual desktops: Windows has no public interface for them.

## Belgian calendar and day details in 0.6.10

The clock shows six whole weeks, including dates outside the displayed month. The month title still switches to one week. Month arrows, Today, weekday labels and the event editor keep their positions as selection, month length or event count changes. Home shares the same layout. Where Home cannot fit the calendar it offers a shortcut to the separate calendar. One, two or three complete detail rows fit depending on the work area. Scroll over the details or activate their arrows. The adjacent Home list retains its own scroll position.

A green circle marks a statutory date. A yellow square marks a branch closure, outlined for a regional weekend without a fixed substitute. A filled purple diamond denotes a Belgian announcement and an outlined diamond an estimate. A short bar indicates calendar events. The selected cell uses contrasting ink. Its accessible date includes the year, holiday names, scope, status and event count. Only owned events have a delete command. These labels do not enter imported calendars, search, reminders or saved preferences.

### Updating the bundled data

Review crates/core/src/holidays.rs before annual rollover, before releases and when Belgian announcements become available. Changes travel with reviewed application updates. There is no background fetch or assumption about a person's region or religion. Offline data can lag announcements. Keep missing years explicit and never carry a forecast forward automatically.

1. Check the [Belgian employment authority](https://emploi.belgique.be/fr/themes/jours-feries-et-conges/jours-feries). Apply the current ten-date rule to civil dates, including weekends and coincident holidays. This is a rule projection, not a historical archive. Leave contractual and employer-specific replacements out.
2. Transcribe each [Febelfin annual branch list](https://febelfin.be/en/themes/working-financial-sector/when-are-the-bank-branches-closed) independently. The bundled 2026–28 lists include 26 March and 7 May 2027 and 26 December 2028. Use the actual closure dates, avoiding inconsistent weekday annotations for the original weekend dates. July 11 is limited to the Dutch-language area and September 27 to the French-language area. Neither applies in Brussels. Brussels and the German-language area have no fixed regional date. Do not invent replacements for weekend regional days or imply online banking is unavailable.
3. For each of six observances, check Belgian EMB and Council of Theologians announcements. The 2026 first fasting day was [19 February](https://www.emb-net.be/fr/voeux-de-lemb-pour-le-mois-de-ramadan-20261447), Eid al-Fitr [20 March](https://www.emb-net.be/fr/node/2377) and Eid al-Adha [27 May](https://www.emb-net.be/fr/ied-al-adha-2026). Replace the corresponding estimate when an announcement is verified, including any date correction. Confirmation describes that announcement only. Local practice varies.
4. Keep published daytime estimates tentative. Islamic Relief UK supplies [2026](https://www.islamic-relief.org.uk/resources/islamic-calendar/2026-calendar/) Islamic New Year, Ashura and Mawlid, and the [2027 calendar](https://www.islamic-relief.org.uk/resources/islamic-calendar/) plus [2027 Mawlid](https://www.islamic-relief.org.uk/resources/islamic-calendar/rabi-al-awwal/12th-rabi-al-awwal-the-birth-commemoration-of-prophet-muhammad-pbuh/). The 2027 estimates are 8 February, 10 March, 16 May, 6 June, 15 June and 14 August respectively for Ramadan, both Eids, Islamic New Year, Ashura and Mawlid. Recheck rolling links and year headings. Update coverage text and test totals alongside the data.
5. Run both project suites. Compare calendar-jan, calendar-feb and calendar-may. Check calendar-region and calendar-scroll with short scale=1.5, plus calendar-week, calendar-gap, calendar-confirmed, lite-clock, banner-calendar and home. Verify arrow focus, scrolling, personal event editing, popup edges and mixed DPI separately on an authorized desktop.

The synthetic short review exposed a single-row range such as 4–4 / 5. The revised counter reads 4 of 5. Holiday names and status text currently use English. The app translates the date, event count label and previous/next entry actions.
