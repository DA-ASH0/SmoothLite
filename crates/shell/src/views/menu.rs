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
const ROW: f32 = 34.0;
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
            let link = |gl, label, path: &str| i(gl, label, Act::Url(path.into()));
            vec![
                i(g::EDIT, "Edit taskbar", menu(Menu::EditBar(Island::Apps))),
                i(g::APPS, "Add or remove widgets", menu(Menu::Widgets)),
                i(g::PIN, "Manage tray icons", Act::Open(What::Quick(Quick::Tray))),
                i(g::SETTINGS, "SmoothLite settings", Act::Open(What::Settings(Page::General))),
                i(g::DOWNLOAD, "Check for updates", Act::Open(What::Update)),
                None,
                link(g::SPEED, "Task Manager", "taskmgr.exe"),
                link(g::SETTINGS, "Control Panel", "control.exe"),
                link(g::SETTINGS, "Windows Settings", "ms-settings:"),
                link(g::FOLDER, "File Explorer", "explorer.exe"),
                link(g::WINDOW, "Windows Terminal", "wt.exe"),
                link(g::APPS, "Installed apps", "ms-settings:appsfeatures"),
                link(g::WINDOW, "Device Manager", "devmgmt.msc"),
                link(g::GLOBE, "Network connections", "ms-settings:network"),
                link(g::WINDOW, "Display settings", "ms-settings:display"),
                link(g::POWER, "Power options", "ms-settings:powersleep"),
                None,
                i(g::POWER, "Power and sign out", menu(Menu::Power)),
            ]
        }
        Menu::EditBar(which) => {
            let k = *which;
            let l = &st.cfg.look;
            let f = l.finish.get(&k).copied().unwrap_or_default();
            let zone = ["Left", "Centre", "Right"][l.zone(k) as usize];
            let mut rows = vec![i(QUESTION, island_name(k), Act::None)];
            if k == Island::Tray {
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
            }
            if k == Island::Apps {
                rows.push(adjust(&format!("App icons    {} px", st.cfg.bar.icon_size), Rc::new(|c| c.bar.icon_size = if c.bar.icon_size >= 32. { 18. } else { c.bar.icon_size + 2. })));
                rows.push(toggle("Magnify on hover", st.cfg.bar.magnify, Rc::new(|c| c.bar.magnify ^= true)));
            }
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
                "Reset widget style",
                Rc::new(move |c| {
                    c.look.finish.remove(&k);
                }),
            ));
            if !matches!(k, Island::Status | Island::Apps) {
                rows.push(i(g::HIDE, "Hide this widget", Act::Set(Rc::new(move |c| if k == Island::Pill { c.look.hide_pill = true } else { c.bar.order.retain(|v| *v != k) }))));
            }
            rows.extend([
                None,
                i(g::APPS, "Add or remove widgets", menu(Menu::Widgets)),
                adjust(&format!("Spacing    {} px", l.gap), Rc::new(|c| c.look.gap = if c.look.gap >= 16 { 0 } else { c.look.gap + 2 })),
                toggle("Top of screen", st.cfg.bar.edge == Edge::Top, Rc::new(|c| c.bar.edge = if c.bar.edge == Edge::Top { Edge::Bottom } else { Edge::Top })),
                i(g::SETTINGS, "More options", menu(Menu::Bar)),
            ]);
            rows
        }
        Menu::Widgets => {
            let mut rows = vec![i(QUESTION, "Show on taskbar", Act::None)];
            for &k in Island::ALL {
                if matches!(k, Island::Apps | Island::Status) {
                    continue;
                }
                let on = st.cfg.bar.order.contains(&k) && !(k == Island::Pill && st.cfg.look.hide_pill);
                rows.push(toggle(
                    island_name(k),
                    on,
                    Rc::new(move |c| {
                        if k == Island::Pill {
                            c.look.hide_pill = on;
                        } else if on {
                            c.bar.order.retain(|v| *v != k);
                        } else {
                            c.bar.order.push(k);
                        }
                    }),
                ));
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
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::EDIT, "Edit taskbar", menu(Menu::EditBar(Island::Apps))));
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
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
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)), None];
            }
            v.extend([
                i(g::APPS, "Add or remove widgets", menu(Menu::Widgets)),
                i(g::PIN, "Manage tray icons", Act::Open(What::Quick(Quick::Tray))),
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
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
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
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
    let w = w.fold(120.0, f32::max).min(320.0);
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
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}
