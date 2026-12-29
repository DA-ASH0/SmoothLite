//! Right-click menus.
use super::settings::island_name;
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::{Config, Edge, Island};
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;
use std::rc::Rc;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const UNLOCK: char = '\u{E785}';
const UNDO: char = '\u{E7A7}';
pub fn parent(m: &Menu) -> Option<Menu> {
    match m {
        Menu::Branch(k, _) => Some(Menu::EditBar(*k)),
        Menu::Widgets(k) | Menu::TraySettings(k) => Some(Menu::Branch(*k, Section::Features)),
        Menu::WindowsTools => Some(Menu::SystemTools),
        _ => None,
    }
}
fn visibility(k: Island, on: bool) -> Change {
    Rc::new(move |c| {
        if k == Island::Pill {
            c.look.hide_pill = on;
        } else if on {
            c.bar.order.retain(|v| *v != k);
        } else if !c.bar.order.contains(&k) {
            c.bar.order.push(k);
        }
    })
}
const ROW: f32 = 35.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    let menu = |m| Act::Open(What::Menu(m));
    let adjust = |label: &str, f: Change| i(g::EDIT, label, Act::Adjust(f));
    let toggle = |label: &str, on: bool, f: Change| i(if on { g::CHECK } else { NONE }, &format!("{label}    {}", if on { "On" } else { "Off" }), Act::Adjust(f));
    match m {
        Menu::SystemTools => {
            let mut rows = vec![
                i(g::SPEED, "Task Manager", Act::Url("taskmgr.exe".into())),
                i(g::SETTINGS, "Control Panel", Act::Url("control.exe".into())),
                i(g::SETTINGS, "Windows Settings", Act::Url("ms-settings:".into())),
                i(g::WINDOW, "More Windows tools", Act::Tree(Menu::WindowsTools)),
                None,
            ];
            if st.cfg.bar.locked {
                rows.push(i(UNLOCK, "Unlock taskbar", Act::BarLock(false, Island::Apps)));
            } else {
                rows.push(i(g::EDIT, "Edit taskbar", Act::Tree(Menu::EditBar(Island::Apps))));
                rows.push(i(g::LOCK, "Lock taskbar", Act::BarLock(true, Island::Apps)));
            }
            rows.extend([
                i(g::SETTINGS, "SmoothLite settings", Act::Open(What::Settings(Page::General))),
                i(g::DOWNLOAD, "Check for updates", Act::Open(What::Update)),
                None,
                i(g::POWER, "Power and sign out", menu(Menu::Power)),
            ]);
            rows
        }
        Menu::WindowsTools => {
            let link = |gl, label, path: &str| i(gl, label, Act::Url(path.into()));
            vec![
                i(g::BACK, "Windows tools", Act::Tree(Menu::SystemTools)),
                None,
                link(g::FOLDER, "File Explorer", "explorer.exe"),
                link(g::WINDOW, "Windows Terminal", "wt.exe"),
                link(g::APPS, "Installed apps", "ms-settings:appsfeatures"),
                link(g::WINDOW, "Device Manager", "devmgmt.msc"),
                link(g::GLOBE, "Network connections", "ms-settings:network"),
                link(g::WINDOW, "Display settings", "ms-settings:display"),
                link(g::POWER, "Power options", "ms-settings:powersleep"),
            ]
        }
        Menu::EditBar(k) | Menu::Branch(k, _) | Menu::Widgets(k) | Menu::TraySettings(k) if st.cfg.bar.locked => {
            vec![
                i(UNLOCK, "Unlock taskbar", Act::BarLock(false, *k)),
                i(g::SPEED, "Task Manager", Act::Url("taskmgr.exe".into())),
                i(g::SETTINGS, "SmoothLite settings", Act::Open(What::Settings(Page::General))),
                None,
                i(g::CLOSE, "Quit SmoothLite", Act::Quit),
            ]
        }
        Menu::EditBar(k) => {
            let mut rows = vec![i(QUESTION, island_name(*k), Act::None)];
            for group in Section::ALL {
                rows.push(i(super::settings::symbol(group), group.label(), Act::Tree(Menu::Branch(*k, group))));
            }
            rows.push(None);
            if !st.bar_undo.is_empty() {
                rows.push(i(UNDO, "Undo last edit", Act::UndoBar));
            }
            rows.push(i(g::LOCK, "Lock taskbar", Act::BarLock(true, *k)));
            rows
        }
        Menu::Branch(which, section) => {
            let k = *which;
            let l = &st.cfg.look;
            let f = l.finish.get(&k).copied().unwrap_or_default();
            let zone = ["Left", "Centre", "Right"][l.zone(k) as usize];
            let mut rows = vec![i(g::BACK, section.label(), Act::Tree(Menu::EditBar(k))), None];
            match section {
                Section::Appearance => {
                    rows.push(i(QUESTION, island_name(k), Act::None));
                    rows.push(adjust(
                        &format!("Colour    {}", ["Auto", "Accent", "Ice", "Iris"][f.color.min(3) as usize]),
                        Rc::new(move |c| c.look.finish.entry(k).or_default().color = (f.color.min(3) + 1) % 4),
                    ));
                    rows.push(adjust(
                        &format!(
                            "Corners    {}",
                            match f.radius {
                                0 => "Square",
                                255 => "Round",
                                _ => "Soft",
                            }
                        ),
                        Rc::new(move |c| {
                            c.look.finish.entry(k).or_default().radius = match f.radius {
                                0 => 10,
                                10 => 255,
                                _ => 0,
                            }
                        }),
                    ));
                    rows.push(adjust(
                        &format!("Tint    {}", if f.opacity == 0 { "Auto".into() } else { format!("{}%", f.opacity) }),
                        Rc::new(move |c| {
                            c.look.finish.entry(k).or_default().opacity = match f.opacity {
                                0 => 40,
                                40 => 70,
                                70 => 95,
                                _ => 0,
                            }
                        }),
                    ));
                    rows.push(adjust(
                        &format!(
                            "Outline    {}",
                            match f.border {
                                0 => "Off",
                                1 => "Fine",
                                _ => "Bold",
                            }
                        ),
                        Rc::new(move |c| {
                            c.look.finish.entry(k).or_default().border = match f.border {
                                0 => 1,
                                1 => 3,
                                _ => 0,
                            }
                        }),
                    ));
                    rows.push(adjust(
                        "Reset widget style",
                        Rc::new(move |c| {
                            c.look.finish.remove(&k);
                        }),
                    ));

                    rows.push(None);
                    rows.push(adjust(&format!("Spacing    {} px", l.gap), Rc::new(|c| c.look.gap = if c.look.gap >= 16 { 0 } else { c.look.gap + 2 })));
                    if k == Island::Apps {
                        rows.push(adjust(&format!("App icons    {} px", st.cfg.bar.icon_size), Rc::new(|c| c.bar.icon_size = if c.bar.icon_size >= 32. { 16. } else { c.bar.icon_size + 2. })));
                    }
                    rows.push(adjust(
                        &format!("Animation    {}", ["Wave", "Slide", "Fade", "Zoom"][l.transition.min(3) as usize]),
                        Rc::new(|c| c.look.transition = (c.look.transition.min(3) + 1) % 4),
                    ));
                    rows.push(i(g::BRUSH, "Themes and glass", Act::Open(What::Settings(Page::Look))));
                }
                Section::Functionality => {
                    use smooth_core::config::Hide;
                    rows.push(i(QUESTION, island_name(k), Act::None));
                    if k != Island::ShowDesktop {
                        for (name, delta) in [("Move left", -1isize), ("Move right", 1)] {
                            rows.push(adjust(
                                name,
                                Rc::new(move |c| {
                                    let z = c.look.zone(k);
                                    let order = &mut c.bar.order;
                                    if let Some(at) = order.iter().position(|v| *v == k) {
                                        let mut j = at as isize + delta;
                                        while let Some(&next) = order.get(j as usize) {
                                            if c.look.zone(next) == z && !(next == Island::Pill && c.look.hide_pill) {
                                                order.swap(at, j as usize);
                                                break;
                                            }
                                            j += delta;
                                        }
                                    }
                                }),
                            ));
                        }
                        rows.push(adjust(
                            &format!("Alignment    {zone}"),
                            Rc::new(move |c| {
                                let z = c.look.zone(k);
                                c.look.zones = true;
                                c.look.align.insert(k, (z + 1) % 3);
                            }),
                        ));
                    }
                    rows.push(None);
                    rows.push(adjust(
                        &format!(
                            "Auto-hide    {}",
                            match st.cfg.bar.hide {
                                Hide::Never => "Never",
                                Hide::Covered => "When covered",
                                Hide::Always => "Always",
                            }
                        ),
                        Rc::new(|c| {
                            c.bar.hide = match c.bar.hide {
                                Hide::Never => Hide::Covered,
                                Hide::Covered => Hide::Always,
                                Hide::Always => Hide::Never,
                            }
                        }),
                    ));
                    rows.push(toggle("Top of screen", st.cfg.bar.edge == Edge::Top, Rc::new(|c| c.bar.edge = if c.bar.edge == Edge::Top { Edge::Bottom } else { Edge::Top })));
                    rows.push(toggle("Floating panels", st.cfg.bar.floating_panels, Rc::new(|c| c.bar.floating_panels ^= true)));
                    if k == Island::Apps {
                        rows.push(toggle("Magnify on hover", st.cfg.bar.magnify, Rc::new(|c| c.bar.magnify ^= true)));
                        rows.push(toggle("Show app names", st.cfg.bar.labels, Rc::new(|c| c.bar.labels ^= true)));
                    }
                    rows.push(i(g::SEARCH, "Start and search", Act::Open(What::Settings(Page::Search))));
                    rows.push(i(g::KEYBOARD, "Keyboard shortcuts", Act::Open(What::Settings(Page::Keys))));
                }
                Section::Features => {
                    rows.push(i(g::APPS, "Widgets", Act::Tree(Menu::Widgets(k))));
                    rows.push(i(g::PIN, "System tray", Act::Tree(Menu::TraySettings(k))));
                    rows.push(i(g::SPEAKER, "Quick controls", Act::Open(What::Settings(Page::Desktop))));

                    rows.push(i(g::BELL, "Notifications", Act::Open(What::Settings(Page::Alerts))));
                    if !matches!(k, Island::Apps | Island::Status) {
                        let on = st.cfg.bar.order.contains(&k) && !(k == Island::Pill && l.hide_pill);
                        rows.push(None);
                        rows.push(toggle(island_name(k), on, visibility(k, on)));
                    }
                }
                Section::System => {
                    rows.extend([
                        i(g::SETTINGS, "SmoothLite settings", Act::Open(What::Settings(Page::General))),
                        i(g::SHIELD, "Privacy", Act::Open(What::Settings(Page::Privacy))),
                        i(g::DOWNLOAD, "Check for updates", Act::Open(What::Update)),
                        None,
                        i(g::SPEED, "Task Manager", Act::Url("taskmgr.exe".into())),
                        i(g::SETTINGS, "Windows Settings", Act::Url("ms-settings:".into())),
                        None,
                        i(g::CLOSE, "Quit SmoothLite", Act::Quit),
                    ]);
                }
            }
            if *section != Section::System && !st.bar_undo.is_empty() {
                rows.extend([None, i(UNDO, "Undo last edit", Act::UndoBar)]);
            }
            rows
        }
        Menu::TraySettings(which) => {
            let l = &st.cfg.look;
            let mut rows = vec![i(g::BACK, "System tray", Act::Tree(Menu::Branch(*which, Section::Features))), None];
            rows.push(i(g::PIN, "Manage tray icons", Act::Open(What::Quick(Quick::Tray))));
            rows.push(toggle(
                "Pin new icons automatically",
                l.auto_tray,
                Rc::new(|c| {
                    c.look.auto_tray ^= true;
                    if c.look.auto_tray {
                        c.look.tray_limit = 255;
                    }
                }),
            ));
            rows.push(i(g::REFRESH, "Refresh tray icons", Act::RefreshTray));

            rows.push(adjust(
                &format!("Visible pins    {}", if l.tray_limit == 255 { "Max".into() } else { l.tray_limit.to_string() }),
                Rc::new(|c| {
                    c.look.tray_limit = match c.look.tray_limit {
                        0 => 1,
                        1 => 2,
                        2 => 4,
                        4 => 255,
                        _ => 0,
                    }
                }),
            ));
            rows.push(toggle("Quick controls row", !l.hide_background, Rc::new(|c| c.look.hide_background ^= true)));
            if !st.bar_undo.is_empty() {
                rows.extend([None, i(UNDO, "Undo last edit", Act::UndoBar)]);
            }
            rows
        }
        Menu::Widgets(which) => {
            let mut rows = vec![i(g::BACK, "Widgets", Act::Tree(Menu::Branch(*which, Section::Features))), None];
            for &k in Island::ALL {
                if matches!(k, Island::Apps | Island::Status) {
                    continue;
                }
                let on = st.cfg.bar.order.contains(&k) && !(k == Island::Pill && st.cfg.look.hide_pill);
                rows.push(toggle(island_name(k), on, visibility(k, on)));
            }
            if !st.bar_undo.is_empty() {
                rows.extend([None, i(UNDO, "Undo last edit", Act::UndoBar)]);
            }
            rows
        }
        Menu::Layout => {
            let l = &st.cfg.look;
            let mut rows = vec![i(QUESTION, &format!("Start    {} × {}", l.start_width, l.start_height), Act::None)];
            for (label, wide, d) in [("Wider", true, 60), ("Narrower", true, -60), ("Taller", false, 60), ("Shorter", false, -60)] {
                rows.push(adjust(
                    label,
                    Rc::new(move |c| {
                        let v = if wide { &mut c.look.start_width } else { &mut c.look.start_height };
                        *v = v.saturating_add_signed(d);
                    }),
                ));
            }
            rows.extend([
                adjust(&format!("Columns    {}", l.start_cols), Rc::new(|c| c.look.start_cols = if c.look.start_cols >= 8 { 4 } else { c.look.start_cols + 1 })),
                adjust(&format!("Icon size    {} px", l.start_icon), Rc::new(|c| c.look.start_icon = if c.look.start_icon >= 40 { 20 } else { c.look.start_icon + 4 })),
                toggle("Recent files", st.cfg.search.recent, Rc::new(|c| c.search.recent ^= true)),
                toggle("All apps", st.cfg.search.all_apps, Rc::new(|c| c.search.all_apps ^= true)),
                i(g::PIN, "Import Windows pins", Act::ImportPins),
                adjust(
                    "Reset size and grid",
                    Rc::new(|c| {
                        c.look.start_width = 640;
                        c.look.start_height = 680;
                        c.look.start_cols = 6;
                        c.look.start_icon = 28;
                    }),
                ),
            ]);
            rows
        }
        Menu::Folder(id, page) => {
            let mut rows = vec![i(g::ADD, "New folder…", Act::NewFolder(id.clone()))];
            let groups = super::start::groups(st);
            let assign = |name: String| {
                let id = id.clone();
                let pins = super::start::pinned(st);
                Act::Set(Rc::new(move |c: &mut Config| super::start::assign(c, &pins, &id, &name)))
            };
            if st.cfg.look.folders.contains_key(id) {
                rows.push(i(g::PIN, "Move to Pinned", assign(String::new())));
            }
            for name in groups.keys().skip(page * 8).take(8) {
                rows.push(i(g::FOLDER, name, assign(name.clone())));
            }
            if *page > 0 {
                rows.push(i(g::UP, "Previous folders", menu(Menu::Folder(id.clone(), page - 1))));
            }
            if groups.len() > (page + 1) * 8 {
                rows.push(i(g::DOWN, "More folders", menu(Menu::Folder(id.clone(), page + 1))));
            }
            rows
        }
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            if st.cfg.bar.locked {
                v.push(i(UNLOCK, "Unlock taskbar", Act::BarLock(false, Island::Apps)));
            } else {
                v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
                v.push(if st.cfg.bar.icons.contains_key(id) {
                    i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone()))
                } else {
                    i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone()))
                });
                v.push(i(g::EDIT, "Edit taskbar", Act::Tree(Menu::EditBar(Island::Apps))));
                v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            }
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.push(i(g::FOLDER, "Move to folder", menu(Menu::Folder(id.clone(), 0))));
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => items(st, monitor, &Menu::EditBar(Island::Apps)),
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            if smooth_platform::util::session::can_hibernate() { i(g::MOON, "Hibernate", Act::Session(Session::Hibernate)) } else { None },
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if super::quick::pinned(&st.cfg, key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = if st.cfg.bar.locked {
                vec![i(UNLOCK, "Unlock taskbar", Act::BarLock(false, Island::Tray))]
            } else {
                vec![i(glyph, label, super::quick::toggle_pin(key.clone())), i(g::EDIT, "Edit tray", Act::Tree(Menu::TraySettings(Island::Tray)))]
            };
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(if matches!(m, Menu::EditBar(_) | Menu::Branch(..) | Menu::TraySettings(_) | Menu::Widgets(_) | Menu::SystemTools | Menu::WindowsTools) { 208. } else { 120. }, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        let branch = matches!(i.act, Act::Tree(_)) && i.glyph != g::BACK;
        let editing = matches!(i.act, Act::Adjust(_));
        let header = i.glyph == g::BACK && matches!(i.act, Act::Tree(_));
        let lock = matches!(i.act, Act::BarLock(..));
        if header || lock {
            ui.p.fill(r, 10., c.card);
        }
        ui.spot(r, &i.label, 10.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        if branch {
            ui.p.icon(g::RIGHT, q.cut_right(16.), 11., c.dim);
        }
        if let Some((key, val)) = i.label.split_once("    ").filter(|_| editing) {
            let width = ui.p.measure(val, 12., 600) + 18.;
            let badge = q.cut_right(width).inset(0., 6.);
            ui.p.fill(badge, 7., if val == "Off" { c.card } else { c.accent.mix(c.card, 0.84) });
            ui.center(val, badge, 12., 600, if val == "Off" { c.dim } else { c.accent });
            q.cut_right(5.);
            ui.text(key, q, 13., 400, col);
        } else {
            ui.text(&i.label, q, 13., if header || lock { 600 } else { 400 }, if lock { c.accent } else { col });
        }
    }
}

#[cfg(test)]
mod editor_tests {
    use super::*;
    fn state() -> State {
        State::new(Config::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None })
    }
    #[test]
    fn old_config_locks_and_explicit_unlock_survives() {
        assert!(Config::parse("[bar]\nicon_size = 24.0").bar.locked);
        assert!(!Config::parse("[bar]\nlocked = false").bar.locked);
    }
    #[test]
    fn locked_bar_hides_every_edit_branch() {
        let st = state();
        let k = Island::Apps;
        for m in [Menu::Bar, Menu::EditBar(k), Menu::Widgets(k), Menu::TraySettings(k), Menu::App("Notes".into()), Menu::Tray(None, "Notes".into())]
            .into_iter()
            .chain(Section::ALL.map(|s| Menu::Branch(k, s)))
        {
            let list = items(&st, 0, &m);
            assert!(list.iter().flatten().any(|i| matches!(i.act, Act::BarLock(false, _))));
            assert!(!list.iter().flatten().any(|i| matches!(i.act, Act::Adjust(_) | Act::Tree(_) | Act::Pin(_) | Act::Unpin(_))));
        }
    }
    #[test]
    fn editor_matches_settings_and_has_a_route_back() {
        let mut st = state();
        st.cfg.bar.locked = false;
        let k = Island::Network;
        let list = items(&st, 0, &Menu::EditBar(k));
        let mut labels = vec![];
        for i in list.iter().flatten() {
            if let Act::Tree(m) = &i.act {
                labels.push(i.label.as_str());
                assert!(matches!(parent(m), Some(Menu::EditBar(Island::Network))));
            }
        }
        assert_eq!(labels, Section::ALL.map(|s| s.label()));
        for p in Page::ALL {
            assert_eq!(Section::ALL.iter().flat_map(|g| g.pages()).filter(|x| **x == p).count(), 1);
        }
    }
    #[test]
    fn undo_restores_visuals_without_changing_pins() {
        let mut st = state();
        st.cfg.bar.locked = false;
        let old = BarLayout::capture(&st.cfg);
        let before = st.cfg.look.gap;
        st.cfg.look.gap = before + 2;
        st.remember_layout(old);
        st.cfg.bar.pins = Some(vec!["Notes".into()]);
        st.bar_undo.pop_back().unwrap().apply(&mut st.cfg);
        assert_eq!(st.cfg.look.gap, before);
        assert_eq!(st.cfg.bar.pins.unwrap(), vec!["Notes"]);
    }
}
