//! Right-click menus.
use super::settings::island_name;
use smooth_platform::apps::WindowsTool;
use smooth_platform::apps::{Destination, Origin, SteamTask};
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::{Config, Edge, Island, SearchCfg};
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
    detail: Option<String>,
}
/// Resolve focus by action after layout. Loading and paging can change every index.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FileFocus {
    Settings,
    First,
    Files,
    Pins,
    Actions,
    FirstAction,
    Process,
    Edits,
    Tools,
    Management,
}

impl FileFocus {
    pub fn transition(old: &Menu, new: &Menu) -> Option<Self> {
        match (old, new) {
            (Menu::WindowsTools, Menu::SystemTools) => Some(Self::Tools),
            (Menu::Management, Menu::WindowsTools) => Some(Self::Management),
            (Menu::Process(..), Menu::AppActions(_) | Menu::App(_)) => Some(Self::Process),
            (Menu::AppEdits(_), Menu::AppActions(_)) => Some(Self::Edits),
            (Menu::AppActions(_), Menu::App(_) | Menu::StartApp(_)) => Some(Self::Actions),
            (_, Menu::AppEdits(_)) => Some(Self::FirstAction),
            (_, Menu::AppActions(_)) => Some(Self::FirstAction),
            (Menu::ManageFiles(..), Menu::AppFiles(..)) => Some(Self::Pins),
            (Menu::AppFiles(..), Menu::App(_) | Menu::StartApp(_)) => Some(Self::Files),
            (_, Menu::AppFiles(..) | Menu::ManageFiles(..)) => Some(Self::First),
            _ => None,
        }
    }

    pub fn matches(self, act: &Act) -> bool {
        matches!((self, act),
            (Self::Settings, Act::None | Act::Open(What::Settings(_)))
            | (Self::Tools, Act::Tree(Menu::WindowsTools))
            | (Self::Management, Act::Tree(Menu::Management))
            | (Self::Process, Act::Tree(Menu::Process(..)))
            | (Self::Edits, Act::Tree(Menu::AppEdits(_)))
            | (Self::Actions, Act::Tree(Menu::AppActions(_)))
            | (Self::FirstAction, Act::Launch(_) | Act::NewWindow(_) | Act::Admin(_) | Act::BarLock(..) | Act::Pin(_) | Act::Unpin(_))
            | (Self::First, Act::OpenDocument(_) | Act::Set(_))
            | (Self::Files, Act::Tree(Menu::AppFiles(..)))
            | (Self::Pins, Act::Tree(Menu::ManageFiles(..))))
    }
}

const UNLOCK: char = '\u{E785}';
const UNDO: char = '\u{E7A7}';
pub fn parent(m: &Menu) -> Option<Menu> {
    match m {
        Menu::Branch(k, _) => Some(Menu::EditBar(*k)),
        Menu::Widgets(k) => Some(Menu::Branch(*k, Section::Features)),
        Menu::WindowsTools => Some(Menu::SystemTools),
        Menu::Management => Some(Menu::WindowsTools),
        Menu::AppActions(root) | Menu::AppFiles(root, _) => Some(*root.clone()),
        Menu::ManageFiles(root, from, _) => Some(Menu::AppFiles(root.clone(), *from)),
        Menu::Process(_, from) | Menu::AppEdits(from) => Some(*from.clone()),
        Menu::ConfirmEnd(id, _, from) | Menu::ConfirmRestart(id, _, from) => Some(Menu::Process(id.clone(), from.clone())),
        Menu::ConfirmExplorer(k) => Some(Menu::Branch(*k, Section::System)),
        Menu::ConfirmTray(pid, key) => Some(Menu::Tray(Some(*pid), key.clone())),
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
fn documents(st: &State, id: &str) -> Vec<(Destination, bool)> {
    let mut list: Vec<_> = st.cfg.search.app_files.get(st.document_key(id)).into_iter().flatten()
        .filter_map(|p| Destination::local(p).map(|d| (d, true))).collect();
    if st.cfg.search.recent && !st.defer_destinations {
        // The worker has already merged the two lists. Only compare with the four local pins.
        let pins = list.len();
        for d in &st.destinations {
            if let Some((pin, _)) = list[..pins].iter_mut().find(|(doc, _)| doc.same(d)) {
                *pin = pin.clone().from_list(d.origin());
            } else {
                list.push((d.clone(), false));
            }
        }
    }
    list
}

// Keep only metadata between paints. Actions, folder details and labels are
// materialized for the requested slice, including in the pin editor.
pub struct FileIndex {
    key: String,
    pins: Vec<String>,
    history: bool,
    docs: Vec<(Destination, bool)>,
    duplicates: Vec<(usize, usize)>,
    editable: Vec<usize>,
    legacy: Vec<usize>,
}

fn file_index(st: &State, id: &str) -> Rc<FileIndex> {
    let key = st.document_key(id);
    let pins = st.cfg.search.app_files.get(key).map(Vec::as_slice).unwrap_or_default();
    let history = st.cfg.search.recent && !st.defer_destinations;
    if let Some(index) = st.file_index.borrow().as_ref() {
        if index.key == key && index.pins == pins && index.history == history {
            return index.clone();
        }
    }
    let docs = documents(st, id);
    let mut groups = std::collections::HashMap::<String, Vec<usize>>::new();
    let mut editable = vec![];
    for (n, (doc, pinned)) in docs.iter().enumerate() {
        groups.entry(doc.label().to_ascii_lowercase()).or_default().push(n);
        if doc.local_path().is_some() && (*pinned || pins.len() < SearchCfg::MAX_APP_PINS) {
            editable.push(n);
        }
    }
    let mut duplicates = vec![(1, 1); docs.len()];
    for group in groups.values().filter(|g| g.len() > 1) {
        for (i, &n) in group.iter().enumerate() {
            duplicates[n] = (group.len(), i + 1);
        }
    }
    let legacy = pins.iter().enumerate().filter_map(|(i, p)| (!smooth_platform::apps::document(p)).then_some(i)).collect();
    let index = Rc::new(FileIndex { key: key.into(), pins: pins.to_vec(), history, docs, duplicates, editable, legacy });
    *st.file_index.borrow_mut() = Some(index.clone());
    index
}

pub fn prepare_files(st: &State, menu: &Menu) {
    match menu {
        Menu::App(id) | Menu::StartApp(id) => { file_index(st, id); }
        Menu::AppFiles(root, _) | Menu::ManageFiles(root, ..) | Menu::AppActions(root) => prepare_files(st, root),
        _ => {}
    }
}

impl FileIndex {
    fn len(&self, manage: bool) -> usize {
        if manage { self.editable.len() + self.legacy.len() } else { self.docs.len() }
    }

    fn rows(&self, manage: bool, offset: usize, limit: usize) -> Vec<Item> {
        (offset..self.len(manage).min(offset.saturating_add(limit))).map(|i| self.row(manage, i)).collect()
    }

    fn row(&self, manage: bool, i: usize) -> Item {
        if manage && i >= self.editable.len() {
            // Unsupported legacy values are opaque, removable and never executable.
            let index = self.legacy[i - self.editable.len()];
            let (key, original) = (self.key.clone(), self.pins[index].clone());
            let act = Act::Set(Rc::new(move |cfg| {
                let Some(pins) = cfg.search.app_files.get_mut(&key) else { return };
                if pins.get(index) == Some(&original) {
                    pins.remove(index);
                    if pins.is_empty() { cfg.search.app_files.remove(&key); }
                }
            }));
            return Item { glyph: g::UNPIN, label: format!("Remove unsupported pin {}", index + 1), act, bad: false, detail: None };
        }
        let n = if manage { self.editable[i] } else { i };
        let (doc, pinned) = &self.docs[n];
        let pinned = *pinned;
        let (count, ordinal) = self.duplicates[n];
        let name = doc.label();
        let folder = doc.local_path().and_then(|p| std::path::Path::new(p).parent());
        let label = if count > 1 {
            match folder.and_then(|p| p.file_name()).and_then(|s| s.to_str()) {
                Some(dir) => format!("{ordinal}/{count} · {dir} · {name}"),
                None => format!("{ordinal}/{count} · {name}"),
            }
        } else { name };
        let detail = folder.map(|p| p.to_string_lossy().into_owned());
        if manage {
            let (key, path) = (self.key.clone(), doc.local_path().expect("indexed local pin").to_owned());
            let act = Act::Set(Rc::new(move |cfg| cfg.search.set_pin(&key, &path, !pinned)));
            let (glyph, verb) = if pinned { (g::UNPIN, "Unpin") } else { (g::PIN, "Pin") };
            Item { glyph, label: format!("{verb} {label}"), act, bad: false, detail }
        } else {
            let glyph = if pinned { g::PIN } else { g::CLOCK };
            Item { glyph, label, act: Act::OpenDocument(doc.clone()), bad: false, detail }
        }
    }
}

fn with_files(st: &State, root: &Menu, id: &str, mut rows: Vec<Option<Item>>) -> Vec<Option<Item>> {
    if id.starts_with("steam:") {
        return rows;
    }
    let client = st.apps.iter().find(|app| app.steam_client && (app.id == id || app.target.eq_ignore_ascii_case(id))).map(|app| &app.target);
    let mut files: Vec<_> = if let Some(exe) = client {
        [('\u{E8F1}', "Library", SteamTask::Library), ('\u{E7BF}', "Store", SteamTask::Store), (g::SETTINGS, "Settings", SteamTask::Settings)]
            .into_iter().map(|(glyph, label, task)| Some(Item {
                glyph, label: label.into(), act: Act::Steam(task, exe.clone()), bad: false, detail: Some("Steam".into()),
            })).collect()
    } else if st.cfg.look.actions_first {
        vec![]
    } else {
        file_index(st, id).rows(false, 0, 3).into_iter().map(Some).collect()
    };
    let more = Some(Item { glyph: g::FILE, label: "Files and pins".into(), act: Act::Tree(Menu::AppFiles(Box::new(root.clone()), 0)), bad: false, detail: None });
    if client.is_some() && st.cfg.look.actions_first {
        let at = rows.iter().position(Option::is_none).unwrap_or(rows.len());
        files.insert(0, None);
        files.push(more);
        rows.splice(at..at, files);
        rows
    } else if files.is_empty() {
        let at = rows.iter().position(Option::is_none).unwrap_or(rows.len());
        rows.insert(at, more);
        rows
    } else {
        files.extend([more, None]);
        files.extend(rows);
        files
    }
}

// Do nothing before taking focus or dismissing an adjacent panel for a menu with no actions.
pub fn suppressed(st: &State, m: &Menu) -> bool {
    matches!(m, Menu::Tray(None, _)) || st.cfg.bar.locked && matches!(m, Menu::Bar | Menu::EditBar(_) | Menu::Branch(..) | Menu::Widgets(_))
}

fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    items_for_page(st, monitor, m, 6)
}

fn items_for_page(st: &State, monitor: isize, m: &Menu, capacity: usize) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false, detail: None });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true, detail: None });
    let menu = |m| Act::Open(What::Menu(m));
    let adjust = |label: &str, f: Change| i(g::EDIT, label, Act::Adjust(f));
    let toggle = |label: &str, on: bool, f: Change| i(if on { g::CHECK } else { NONE }, &format!("{label}    {}", if on { "On" } else { "Off" }), Act::Adjust(f));
    match m {
        Menu::SystemTools | Menu::WindowsTools | Menu::Management => {
            use WindowsTool::*;
            let tool = |glyph, label, cmd| i(glyph, label, Act::WindowsTool(cmd));
            let settings = |glyph, label, uri: &str| i(glyph, label, Act::Url(uri.into()));
            let management = [
                tool(g::DEVICES, "Device Manager", Devices),
                settings(g::GLOBE, "Network connections", "ms-settings:network"),
                tool(g::DISK, "Disk Management", Disks),
                tool(g::MANAGE, "Computer Management", Computer),
            ];
            if matches!(m, Menu::Management) {
                let mut rows = vec![i(g::BACK, "Management", Act::Tree(Menu::WindowsTools)), None];
                rows.extend(management);
                return rows;
            }
            let mut rows = vec![];
            if matches!(m, Menu::WindowsTools) {
                rows.extend([i(g::BACK, "Windows tools", Act::Tree(Menu::SystemTools)), None]);
            }
            rows.push(settings(g::APPS, "Installed apps", "ms-settings:appsfeatures"));
            if st.battery.is_some() {
                rows.push(tool(g::LAPTOP, "Mobility Center", Mobility));
            }
            rows.extend([
                settings(g::POWER, "Power options", "ms-settings:powersleep"),
                tool(g::REPORT, "Event Viewer", Events),
                settings(g::INFO, "System", "ms-settings:about"),
            ]);
            if matches!(m, Menu::WindowsTools) {
                rows.push(i(g::MANAGE, "Management", Act::Tree(Menu::Management)));
            } else {
                rows.extend(management);
            }
            rows.extend([
                tool(g::TERMINAL, "Windows PowerShell", PowerShell(false)),
                tool(g::SHIELD, "Windows PowerShell (Admin)", PowerShell(true)),
            ]);
            if matches!(m, Menu::WindowsTools) { return rows; }
            rows.extend([
                None,
                tool(g::SPEED, "Task Manager", Tasks),
                settings(g::SETTINGS, "Windows Settings", "ms-settings:"),
                tool(g::FOLDER, "File Explorer", Explorer),
                tool(g::SEARCH, "Search", Search),
                tool(g::WINDOW, "Run", Run),
                None,
                i(g::SCREEN, "Desktop", Act::ShowDesktop),
                None,
            ]);
            if st.cfg.bar.locked {
                rows.push(i(UNLOCK, "Unlock taskbar", Act::BarLock(false, Island::Apps)));
            } else {
                rows.push(i(g::EDIT, "Edit taskbar", Act::Tree(Menu::EditBar(Island::Apps))));
                rows.push(i(g::LOCK, "Lock taskbar", Act::BarLock(true, Island::Apps)));
            }
            rows
        }
        Menu::QuickSettings => vec![
            i(g::REFRESH, "Check for updates", Act::Open(What::QuickUpdate)),
            i(g::SETTINGS, "SmoothLite settings", Act::Open(What::Settings(Page::General))),
        ],
        _ if suppressed(st, m) => vec![],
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
                    rows.push(i(g::APPS, "Dock and Start", Act::Open(What::Settings(Page::Dock))));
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
                    rows.push(i(g::SPEAKER, "Quick controls", Act::Open(What::Settings(Page::Desktop))));

                    rows.push(i(g::BELL, "Notifications", Act::Open(What::Settings(Page::Alerts))));
                    if !matches!(k, Island::Apps | Island::Status | Island::Tray) {
                        let on = st.cfg.bar.order.contains(&k) && !(k == Island::Pill && l.hide_pill);
                        rows.push(None);
                        rows.push(toggle(island_name(k), on, visibility(k, on)));
                    }
                }
                Section::System => {
                    rows.extend([
                        i(g::SHIELD, "Privacy", Act::Open(What::Settings(Page::Privacy))),
                        i(g::SETTINGS, "Windows Settings", Act::Url("ms-settings:".into())),
                        None,
                        i(g::RESTART, "Restart Explorer…", Act::Tree(Menu::ConfirmExplorer(k))),
                    ]);
                }
            }
            if *section != Section::System && !st.bar_undo.is_empty() {
                rows.extend([None, i(UNDO, "Undo last edit", Act::UndoBar)]);
            }
            rows
        }
        Menu::Widgets(which) => {
            let mut rows = vec![i(g::BACK, "Widgets", Act::Tree(Menu::Branch(*which, Section::Features))), None];
            for &k in Island::ALL {
                if matches!(k, Island::Apps | Island::Status | Island::Tray) {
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
        Menu::AppEdits(from) => {
            let Menu::AppActions(root) = &**from else { return vec![] };
            if !matches!(**root, Menu::App(_)) { return vec![]; }
            let mut rows = vec![i(g::BACK, "Taskbar edits", Act::Tree(*from.clone())), None];
            rows.extend(items(st, monitor, root).into_iter().filter(taskbar_edit));
            tidy(&mut rows);
            rows
        }
        Menu::AppActions(root) => {
            if !matches!(**root, Menu::App(_) | Menu::StartApp(_)) { return vec![]; }
            let mut rows = vec![i(g::BACK, "App actions", Act::Tree(*root.clone())), None];
            rows.extend(items(st, monitor, root).into_iter().filter(|row| !primary(row)));
            for row in rows.iter_mut().flatten() {
                if let Act::Tree(Menu::Process(_, from)) = &mut row.act {
                    *from = Box::new(m.clone());
                }
            }
            tidy(&mut rows);
            rows
        }
        Menu::AppFiles(root, page) | Menu::ManageFiles(root, _, page) => {
            let (Menu::App(id) | Menu::StartApp(id)) = &**root else { return vec![] };
            let key = st.document_key(id);
            let manage = matches!(m, Menu::ManageFiles(..));
            let mut rows = vec![i(g::BACK, if manage { "SmoothLite pins" } else { "Files and pins" }, Act::Tree(parent(m).unwrap())), None];
            let used = st.cfg.search.app_files.get(key).map_or(0, Vec::len);
            let room = used < SearchCfg::MAX_APP_PINS;
            let docs = file_index(st, id);
            let can_manage = docs.len(true) > 0;
            let last = docs.len(manage).saturating_sub(1) / capacity;
            let page = (*page).min(last);
            let go = |n| Act::Tree(match m {
                Menu::ManageFiles(_, from, _) => Menu::ManageFiles(root.clone(), *from, n),
                _ => Menu::AppFiles(root.clone(), n),
            });
            rows.extend(docs.rows(manage, page * capacity, capacity).into_iter().map(Some));
            if page > 0 {
                rows.push(i(g::UP, "Previous page", go(page - 1)));
            }
            if page < last {
                rows.push(i(g::DOWN, &format!("Next page ({}/{})", page + 2, last + 1), go(page + 1)));
            }
            if !manage {
                if can_manage {
                    rows.push(None);
                    rows.push(i(g::EDIT, "SmoothLite pins", Act::Tree(Menu::ManageFiles(root.clone(), page, 0))));
                }
                if room {
                    rows.push(i(g::PIN, "Pin a file to SmoothLite…", Act::PickDocument(key.to_owned())));
                }
            }
            if st.cfg.search.recent && st.loading_files {
                rows.push(i(QUESTION, "Loading files…", Act::None));
            } else if st.cfg.search.recent && st.defer_destinations {
                let pins = st.cfg.search.app_files.get(key).map(Vec::as_slice).unwrap_or_default();
                let new_files = st.destinations.iter().any(|d| match d.local_path() {
                    Some(path) => (!manage || room) && !pins.iter().any(|p| p.eq_ignore_ascii_case(path)),
                    None => !manage,
                });
                rows.push(if new_files {
                    i(g::FILE, "Show latest files", go(page))
                } else {
                    i(QUESTION, "No additional files", Act::None)
                });
            }
            rows
        }
        Menu::Process(id, from) => {
            let target = st.process_windows(id);
            let mut rows = vec![i(g::BACK, &format!("Manage {}", st.app_name(id)), Act::Tree(*from.clone())), None];
            if !target.is_empty() && !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                if !id.starts_with("steam:") && target.iter().all(|w| w.1 == target[0].1) {
                    rows.push(i(g::RESTART, "Restart process…", Act::Tree(Menu::ConfirmRestart(id.clone(), target.clone(), from.clone()))));
                }
                rows.push(bad(g::STOP, "End process…", Act::Tree(Menu::ConfirmEnd(id.clone(), target, from.clone()))));
            }
            rows
        }
        Menu::ConfirmRestart(id, target, _) | Menu::ConfirmEnd(id, target, _) => {
            let restart = matches!(m, Menu::ConfirmRestart(..));
            vec![
                i(QUESTION, &format!("{} {}?", if restart { "Restart" } else { "End" }, st.app_name(id)), Act::None),
                i(QUESTION, if restart { "Close all windows and reopen on exit?" } else { "All windows close. Unsaved work may be lost." }, Act::None),
                None,
                i(g::CLOSE, "Cancel", Act::None),
                if restart { i(g::RESTART, "Restart process", Act::RestartTask(id.clone(), target.clone())) }
                else { bad(g::STOP, "End process", Act::EndTask(id.clone(), target.clone())) },
            ]
        }
        Menu::ConfirmTray(pid, key) => vec![
            i(QUESTION, &format!("End tray process {pid}?"), Act::None),
            i(QUESTION, "Unsaved work may be lost.", Act::None),
            None,
            i(g::CLOSE, "Cancel", Act::None),
            bad(g::STOP, "End process", Act::EndProcess(*pid, key.clone())),
        ],
        Menu::ConfirmExplorer(_) => vec![
            i(QUESTION, "Restart Windows Explorer?", Act::None),
            i(QUESTION, "File transfers may be interrupted.", Act::None),
            None, i(g::CLOSE, "Cancel", Act::None), bad(g::RESTART, "Restart Explorer", Act::RestartExplorer)
        ],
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
            if !st.cfg.bar.locked {
                v.push(None);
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
                    v.insert(v.len() - 1, i(g::SPEED, "Manage process", Act::Tree(Menu::Process(id.clone(), Box::new(m.clone())))));
                }
            }
            tidy(&mut v);
            with_files(st, m, id, v)
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.push(i(g::FOLDER, "Move to folder", menu(Menu::Folder(id.clone(), 0))));
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            with_files(st, m, id, v)
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false, detail: None };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::RecentDocument(path) => {
            let Some(doc) = Destination::local(path) else { return vec![] };
            vec![i(g::FILE, tr("Open"), Act::OpenDocument(doc)), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::SettingsPages(p) => p.section().pages().iter().map(|&x| {
            i(if x == *p { g::CHECK } else { NONE }, super::settings::page(x).1, Act::Open(What::Settings(x)))
        }).collect(),
        Menu::SettingsPrompt(action, failed) => {
            use SettingsCommand::*;
            let title = action.prompt(*failed);
            let mut cancel = i(g::BACK, tr("Cancel"), Act::None);
            cancel.as_mut().unwrap().detail = Some(title.into());
            let confirm = Act::ConfirmSettings(*action);
            let go = match action {
                Quit => bad(g::POWER, if *failed { "Retry save and quit" } else { "Quit SmoothLite" }, confirm),
                Reload => i(g::REFRESH, if *failed { "Retry reload" } else { "Reload" }, confirm),
            };
            vec![i(QUESTION, title, Act::None), None, cancel, go]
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
            let mut rows = vec![];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, "End process…", Act::Tree(Menu::ConfirmTray(*pid, key.clone()))));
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

fn taskbar_edit(row: &Option<Item>) -> bool {
    matches!(row, Some(Item { act: Act::Pin(_) | Act::Unpin(_) | Act::ChooseIcon(_) | Act::ResetIcon(_) | Act::HideApp(_) | Act::Tree(Menu::EditBar(_)), .. }))
}

fn primary(row: &Option<Item>) -> bool {
    matches!(row, Some(Item { act: Act::OpenDocument(_) | Act::Steam(..) | Act::Tree(Menu::AppFiles(..)), .. }))
}

fn tidy(rows: &mut Vec<Option<Item>>) {
    rows.dedup_by(|a, b| a.is_none() && b.is_none());
    if rows.first().is_some_and(Option::is_none) { rows.remove(0); }
    if rows.last().is_some_and(Option::is_none) { rows.pop(); }
}

fn layout_rows(st: &State, ctx: Ctx, m: &Menu) -> Vec<Option<Item>> {
    let available = ctx.h - crate::layout::strip(st) - 26.;
    // Back, two page controls, pin management, picker and result status.
    let capacity = (((available - 2. * GAP) / 26.).floor() as usize).saturating_sub(6).clamp(1, 6);
    let mut rows = items_for_page(st, ctx.monitor, m, capacity);
    // Keep Task Manager and unlocking on the root even when the full Win+X list cannot fit.
    if matches!(m, Menu::SystemTools) && rows.iter().flatten().count() as f32 * 26. + 3. * GAP > available {
        let first_group = rows.iter().position(Option::is_none).unwrap();
        rows.splice(..first_group, [Some(Item {
            glyph: g::TOOLS, label: "Windows tools".into(), act: Act::Tree(Menu::WindowsTools), bad: false, detail: None,
        })]);
        if rows.iter().flatten().count() as f32 * 24. + 3. * GAP > available {
            // Lock is also available on the Edit taskbar page.
            rows.retain(|row| !matches!(row, Some(Item { act: Act::BarLock(true, _), .. })));
        }
    }
    if matches!(m, Menu::AppActions(_)) && rows.iter().flatten().count() as f32 * 26. + rows.iter().filter(|r| r.is_none()).count() as f32 * GAP > available {
        if let Some(at) = rows.iter().position(taskbar_edit) {
            rows.retain(|row| !taskbar_edit(row));
            rows.insert(at, Some(Item { glyph: g::EDIT, label: "Taskbar edits".into(), act: Act::Tree(Menu::AppEdits(Box::new(m.clone()))), bad: false, detail: None }));
            tidy(&mut rows);
        }
    }
    if let Menu::App(id) | Menu::StartApp(id) = m {
        // The complete list is always available through Files and pins.
        while rows.len() as f32 * 29. > available {
            let Some(pos) = rows.iter().rposition(|r| matches!(r, Some(Item { act: Act::OpenDocument(_), .. }))) else { break };
            rows.remove(pos);
        }
        if rows.iter().flatten().count() as f32 * 26. + rows.iter().filter(|r| r.is_none()).count() as f32 * GAP > available {
            rows.retain(primary);
            let actions = Some(Item { glyph: g::MORE, label: "App actions".into(), act: Act::Tree(Menu::AppActions(Box::new(m.clone()))), bad: false, detail: None });
            if st.cfg.look.actions_first { rows.insert(0, actions); } else { rows.push(actions); }
        }
        if (rows.iter().flatten().count() + 1) as f32 * 26. + rows.iter().filter(|r| r.is_none()).count() as f32 * GAP <= available {
            rows.insert(0, Some(Item { glyph: QUESTION, label: st.app_name(id), act: Act::None, bad: false, detail: None }));
        }
    }
    rows
}

fn source(doc: &Destination) -> &'static str {
    match doc.origin() {
        Origin::Local => "",
        Origin::Recent => "Recent",
        Origin::Frequent => "Frequent",
        Origin::Both => "Recent + frequent",
    }
}

fn row_height(st: &State, ctx: Ctx, rows: &[Option<Item>]) -> f32 {
    let count = rows.iter().flatten().count();
    let space = ctx.h - crate::layout::strip(st) - 26. - (rows.len() - count) as f32 * GAP;
    (space / count.max(1) as f32).clamp(24., ROW)
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = layout_rows(st, ctx, m);
    let row = row_height(st, ctx, &v);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let minimum = match m {
        Menu::AppFiles(..) => 210.,
        Menu::App(_) | Menu::StartApp(_) | Menu::AppActions(_) | Menu::AppEdits(_) => 182.,
        Menu::QuickSettings | Menu::EditBar(_) | Menu::Branch(..) | Menu::Widgets(_) | Menu::SystemTools | Menu::WindowsTools | Menu::Management => 208.,
        _ => 120.,
    };
    let w = w.fold(minimum, f32::max).min(320.0);
    let extra = if matches!(m, Menu::AppFiles(..)) {
        v.iter().flatten().filter_map(|row| match &row.act {
            Act::OpenDocument(d) => Some(sh.measure(source(d), 11.5, 400, None).0 + 14. + if row.glyph == g::PIN { 21. } else { 0. }),
            _ => None,
        }).fold(0., f32::max)
    } else { 0. };
    ((w.ceil() + 68.0 + extra.ceil()).min(ctx.w - 16.), v.iter().map(|i| if i.is_some() { row } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    let rows = layout_rows(ui.st, ui.ctx, m);
    let height = row_height(ui.st, ui.ctx, &rows);
    for i in rows {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(height);
        if i.glyph == QUESTION {
            let mut title = r.inset(11., 0.);
            if let Menu::App(id) | Menu::StartApp(id) = m {
                let key = ui.st.cfg.bar.icons.get(id).unwrap_or(id);
                ui.picture(&IconRef::App(key.clone()), title.cut_left(28.).cut_left(16.).center(18., 18.));
            }
            ui.text(&i.label, title, 13.0, 600, c.text);
            continue;
        }
        let branch = matches!(i.act, Act::Tree(_)) && !matches!(i.glyph, g::BACK | g::UP | g::DOWN);
        let editing = matches!(i.act, Act::Adjust(_));
        let header = i.glyph == g::BACK && matches!(i.act, Act::Tree(_));
        let lock = matches!(i.act, Act::BarLock(..));
        if header || lock {
            ui.p.fill(r, 10., c.card);
        }
        let tip = match &i.act {
            Act::OpenDocument(doc) => Some(doc.local_path().unwrap_or(&i.label).to_owned()),
            _ => i.detail.clone(),
        };
        let doc = match &i.act {
            Act::OpenDocument(doc) => Some((format!("document:{}", doc.extension().to_ascii_lowercase()), source(doc))),
            _ => None,
        };
        let mut spoken = i.label.clone();
        if let Some((_, origin)) = &doc {
            if i.glyph == g::PIN { spoken = format!("{spoken}, pinned in SmoothLite"); }
            if !origin.is_empty() { spoken = format!("{spoken}, {origin}"); }
        }
        let spot = ui.spot(r, &spoken, 10.0, i.act);
        spot.detail = i.detail.unwrap_or_default();
        spot.tip = tip;
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad && matches!(m, Menu::SettingsPrompt(..)) { super::settings::quit_color(c.dark) } else if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if let Some((key, origin)) = doc {
            if let Some(bitmap) = ui.st.icon(&key) {
                ui.p.image_fit(&bitmap, place.center(17., 17.), 1.);
            } else {
                ui.p.icon(g::FILE, place, 14., c.dim);
            }
            if i.glyph == g::PIN {
                ui.p.icon(g::PIN, q.cut_right(21.), 13., c.accent);
            }
            if matches!(m, Menu::AppFiles(..)) && !origin.is_empty() {
                let width = ui.p.measure(origin, 11.5, 400) + 12.;
                ui.right(origin, q.cut_right(width), 11.5, 400, c.dim);
            }
        } else if i.glyph != NONE {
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
    fn settings_prompts_default_to_cancel_and_retry_only_the_requested_action() {
        let st = state();
        for action in [SettingsCommand::Quit, SettingsCommand::Reload] {
            for failed in [false, true] {
                let rows = items(&st, 1, &Menu::SettingsPrompt(action, failed));
                let mut buttons = rows.iter().flatten().filter(|row| row.glyph != QUESTION);
                let cancel = buttons.next().unwrap();
                assert!(matches!(cancel.act, Act::None) && FileFocus::Settings.matches(&cancel.act));
                assert_eq!(cancel.detail.as_deref(), Some(action.prompt(failed)));
                let go = buttons.next().unwrap();
                assert!(matches!(go.act, Act::ConfirmSettings(x) if x == action));
                assert_eq!(go.bad, action == SettingsCommand::Quit);
                assert!(buttons.next().is_none());
            }
        }
    }

    #[test]
    fn compact_settings_reaches_every_page_in_its_group() {
        let st = state();
        for page in Page::ALL {
            let rows = items(&st, 1, &Menu::SettingsPages(page));
            let pages = rows.iter().flatten().map(|row| {
                let Act::Open(What::Settings(p)) = row.act else { panic!("unexpected command") };
                assert_eq!(row.glyph == g::CHECK, p == page);
                p
            }).collect::<Vec<_>>();
            assert_eq!(pages, page.section().pages());
        }
    }

    #[test]
    fn only_the_registered_steam_client_gets_tasks_and_actions_remain_reachable() {
        let mut st = state();
        let exe = r"C:\Demo\Steam.exe";
        st.apps.push(smooth_platform::apps::App { id: "Client".into(), name: "Steam".into(), target: exe.into(), steam_client: true, ..Default::default() });
        st.cfg.search.recent = false;
        st.cfg.bar.locked = false;
        let ctx = Ctx { apps: 8, monitor: 1, w: 800., h: 350. };
        for root in [Menu::StartApp("Client".into()), Menu::App(exe.into())] {
            for first in [true, false] {
                st.cfg.look.actions_first = first;
                let rows = items(&st, 1, &root);
                assert_eq!(rows.iter().flatten().filter(|i| matches!(i.act, Act::Steam(..))).count(), 3);
                assert_eq!(matches!(rows[0].as_ref().unwrap().act, Act::Steam(SteamTask::Library, _)), !first);
                let small = layout_rows(&st, ctx, &root);
                let branch = Menu::AppActions(Box::new(root.clone()));
                assert!(small.iter().flatten().any(|i| matches!(&i.act, Act::Tree(m) if m == &branch)));
                assert_eq!(parent(&branch), Some(root.clone()));
                let sub = layout_rows(&st, ctx, &branch);
                let focus = FileFocus::transition(&root, &branch).unwrap();
                assert!(sub.iter().flatten().any(|i| focus.matches(&i.act)));
                let count = sub.iter().flatten().map(|row| match &row.act {
                    Act::Tree(m @ Menu::AppEdits(_)) => layout_rows(&st, ctx, m).iter().flatten().count() - 1,
                    _ => 1,
                }).sum::<usize>();
                assert_eq!(rows.iter().flatten().filter(|i| !matches!(i.act, Act::Steam(..) | Act::Tree(Menu::AppFiles(..)))).count() + 1, count);
            }
        }
        for id in ["steam://rungameid/100", "Steam", r"D:\Other\Steam.exe"] {
            assert!(!items(&st, 1, &Menu::App(id.into())).iter().flatten().any(|i| matches!(i.act, Act::Steam(..))));
        }
    }

    #[test]
    fn short_app_actions_fit_both_edges_and_process_back_restores_the_row() {
        let mut st = state();
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 8, monitor: 1, w: 800., h: 350. };
        st.cfg.bar.locked = false;
        let id = "Demo";
        st.apps.push(smooth_platform::apps::App { id: id.into(), name: "Steam".into(), target: r"C:\Demo\steam.exe".into(), steam_client: true, ..Default::default() });
        for hwnd in [7, 8] {
            st.owner.insert(hwnd, id.into());
            st.wins.push(smooth_platform::wins::Win { hwnd, pid: 42, monitor: 1, title: String::new(), exe: String::new(), aumid: String::new(), minimized: false });
        }
        let root = Menu::App(id.into());
        let actions = Menu::AppActions(Box::new(root.clone()));
        let edits = Menu::AppEdits(Box::new(actions.clone()));
        let process = Menu::Process(id.into(), Box::new(actions.clone()));
        let rows = layout_rows(&st, ctx, &actions);
        for child in [&edits, &process] {
            assert_eq!(parent(child).as_ref(), Some(&actions));
            let focus = FileFocus::transition(child, &actions).unwrap();
            let row = rows.iter().flatten().find(|r| focus.matches(&r.act)).unwrap();
            assert!(matches!(&row.act, Act::Tree(dest) if dest == child));
            assert!(matches!(&items(&st, 1, child)[0].as_ref().unwrap().act, Act::Tree(dest) if dest == &actions));
        }
        for item in items(&st, 1, &process).iter().flatten().skip(1) {
            if let Act::Tree(confirm) = &item.act { assert_eq!(parent(confirm).as_ref(), Some(&process)); }
        }
        for edge in [Edge::Top, Edge::Bottom] {
            st.cfg.bar.edge = edge;
            let depth = crate::layout::strip(&st);
            let y = if edge == Edge::Top { 1. } else { ctx.h - 1. };
            for menu in [&root, &actions, &edits, &process, &Menu::SystemTools, &Menu::WindowsTools, &Menu::Management, &Menu::QuickSettings] {
                let dimensions = size(&st, &sh, ctx, menu);
                let r = crate::layout::at(&st, ctx, 798., y, dimensions);
                assert!(r.x >= 8. && r.right() <= ctx.w - 8. && r.y >= 8. && r.bottom() <= ctx.h - 8., "{menu:?} {r:?}");
                assert!(if edge == Edge::Top { r.y >= depth + 3.99 } else { r.bottom() <= ctx.h - depth - 3.99 }, "{menu:?} {r:?}");
            }
        }
    }

    #[test]
    fn long_history_reuses_indices_until_results_or_pins_change() {
        let mut st = state();
        st.loading_files = true;
        let files = (0..4096).map(|i| Destination::local(&format!(r"C:\Demo\{i}\Report.pdf")).unwrap()).collect();
        assert!(st.accept_files(st.document_request, files, false));
        let root = Menu::App("Demo".into());
        prepare_files(&st, &root);
        let index = file_index(&st, "Demo");
        assert_eq!(index.rows(true, 4092, 6).len(), 4);
        assert!(index.rows(false, 4095, 6)[0].label.starts_with("4096/4096"));
        for page in [0, 17, 256, 682] {
            let _ = items(&st, 1, &Menu::AppFiles(Box::new(root.clone()), page));
            assert!(Rc::ptr_eq(&index, &file_index(&st, "Demo")));
        }
        st.cfg.search.set_pin("Demo", r"C:\Demo\7\Report.pdf", true);
        let pinned = file_index(&st, "Demo");
        assert!(!Rc::ptr_eq(&index, &pinned));
        assert_eq!(pinned.rows(false, 0, 1)[0].glyph, g::PIN);
        st.loading_files = true;
        assert!(st.accept_files(st.document_request, vec![], false));
        assert_eq!(file_index(&st, "Demo").len(false), 1);
    }

    #[test]
    fn recent_document_menu_revalidates_its_path_and_search_remains_separate() {
        let st = state();
        for path in [r"C:\Demo\Run.exe", r"C:\Demo\a.pdf.lnk", r"C:\Demo\Run.cmd", r"\\server\file.txt"] {
            assert!(items(&st, 1, &Menu::RecentDocument(path.into())).is_empty());
        }
        let safe = items(&st, 1, &Menu::RecentDocument(r"C:\Demo\File.pdf".into()));
        assert!(matches!(safe[0].as_ref().unwrap().act, Act::OpenDocument(_)));
        assert!(matches!(items(&st, 1, &Menu::File("search".into()))[0].as_ref().unwrap().act, Act::Url(_)));
    }

    #[test]
    fn constrained_pages_reach_every_file_and_preserve_the_pin_source() {
        let mut st = state();
        let root = Menu::App("Demo".into());
        st.cfg.search.set_pin("Demo", r"C:\Demo\File 0.pdf", true);
        st.destinations = (0..83).map(|i| Destination::local(&format!(r"C:\Demo\File {i}.pdf")).unwrap().from_list(Origin::Both)).collect();
        let ctx = Ctx { apps: 8, monitor: 1, w: 640., h: 360. };
        let mut page = Menu::AppFiles(Box::new(root), 0);
        let mut total = 0;
        loop {
            let rows = layout_rows(&st, ctx, &page);
            let mut next = None;
            for row in rows.iter().flatten() {
                if let Act::OpenDocument(d) = &row.act {
                    assert_eq!(row.glyph == g::PIN, total == 0);
                    assert!(d.origin() == Origin::Both);
                    assert_eq!(d.label(), format!("File {total}.pdf"));
                    total += 1;
                }
                if let Act::Tree(m) = &row.act {
                    if row.glyph == g::DOWN { next = Some(m.clone()); }
                }
            }
            if let Some(m) = next { page = m; } else { break; }
        }
        assert_eq!(total, 83);
    }

    #[test]
    fn files_first_is_per_app_and_recent_is_optional() {
        let mut st = state();
        let id = "Office.Excel";
        st.apps.push(smooth_platform::apps::App { id: id.into(), target: r"C:\Demo\EXCEL.EXE".into(), ..Default::default() });
        st.cfg.search.app_files.insert(id.into(), vec![r"C:\Demo\Budget.xlsx".into()]);
        st.destinations = [r"C:\demo\budget.xlsx", r"C:\Demo\Summary.xlsx"].map(|p| Destination::local(p).unwrap()).to_vec();
        let root = Menu::App(r"C:\Demo\excel.exe".into());
        let files = Menu::AppFiles(Box::new(root.clone()), 0);
        let rows = items(&st, 1, &root);
        assert_eq!(rows[0].as_ref().unwrap().label, "Budget.xlsx");
        assert_eq!(rows[1].as_ref().unwrap().label, "Summary.xlsx");
        assert_eq!(parent(&files), Some(root.clone()));
        assert_eq!(parent(&Menu::ManageFiles(Box::new(root.clone()), 0, 0)), Some(files.clone()));
        st.defer_destinations = true;
        assert!(!items(&st, 1, &root).iter().flatten().any(|i| i.label == "Summary.xlsx"));
        st.cfg.look.actions_first = true;
        st.cfg.search.recent = false;
        assert!(matches!(items(&st, 1, &root)[0].as_ref().unwrap().act, Act::Launch(_)));
        assert_eq!(items(&st, 1, &files).iter().flatten().filter(|i| matches!(i.act, Act::OpenDocument(_))).count(), 1);
        assert!(documents(&st, "Word").is_empty());
    }
    #[test]
    fn late_files_wait_for_navigation_and_stale_requests_never_replace_them() {
        let mut st = state();
        let root = Menu::StartApp("Excel".into());
        let files = Menu::AppFiles(Box::new(root.clone()), 0);
        let labels = |st: &State, m: &Menu| items(st, 1, m).into_iter().flatten().map(|i| i.label).collect::<Vec<_>>();
        st.document_request = 5;
        st.loading_files = true;
        let before = [labels(&st, &root), labels(&st, &files)];
        let loading = items(&st, 1, &files);
        let last = loading.iter().flatten().last().unwrap();
        assert_eq!(last.glyph, QUESTION);
        assert!(matches!(last.act, Act::None));
        assert!(crate::views::title(&st, &What::Menu(files.clone())).contains("loading files"));
        let cloud = Destination::cloud("https://sample.sharepoint.com/Demo/Plan.xlsx").unwrap().from_list(Origin::Both);
        assert!(!st.accept_files(4, vec![], false));
        assert!(st.accept_files(5, vec![], true));
        let empty = items(&st, 1, &files);
        assert!(matches!(empty.last().unwrap(), Some(Item { glyph: QUESTION, act: Act::None, .. })));
        st.loading_files = true;
        assert!(st.accept_files(5, vec![cloud], true));
        assert_eq!(before[0], labels(&st, &root));
        let after = labels(&st, &files);
        assert_eq!(before[1].last().unwrap(), "Loading files…");
        assert_eq!(after.last().unwrap(), "Show latest files");
        assert_eq!(before[1][..before[1].len()-1], after[..after.len()-1]);
        assert!(!st.accept_files(5, vec![], false));
        assert!(items(&st, 1, &files).iter().flatten().any(|i| matches!(&i.act, Act::Tree(m) if m == &files)));
        st.defer_destinations = false;
        assert_eq!(labels(&st, &root)[0], "View only · Plan.xlsx");
        let refreshed = items(&st, 1, &files);
        let mut docs = refreshed.iter().flatten().filter_map(|row| match &row.act {
            Act::OpenDocument(doc) => Some(doc),
            _ => None,
        });
        assert!(docs.next().is_some_and(|doc| doc.origin() == Origin::Both && doc.local_path().is_none()));
        assert!(docs.next().is_none());
        assert!(!items(&st, 1, &files).iter().flatten().any(|i| matches!(i.act, Act::Tree(Menu::ManageFiles(..)))));
        st.cfg.search.recent = false;
        st.loading_files = true;
        assert!(!st.accept_files(5, vec![], false));
        assert!(!labels(&st, &files).iter().any(|s| s.contains("Plan.xlsx")));
    }

    #[test]
    fn both_file_lists_reach_every_page_and_return_to_the_originating_page() {
        let mut st = state();
        let root = Box::new(Menu::App("Demo".into()));
        st.destinations = (0..15).map(|n| Destination::local(&format!(r"C:\Demo\Book {n}.xlsx")).unwrap()).collect();
        let origin = Menu::AppFiles(root.clone(), 1);
        for manage in [false, true] {
            let at = |page| if manage { Menu::ManageFiles(root.clone(), 1, page) } else { Menu::AppFiles(root.clone(), page) };
            let mut count = 0;
            for page in 0..3 {
                let rows = items(&st, 1, &at(page));
                count += rows.iter().flatten().filter(|i| matches!(i.act, Act::OpenDocument(_) | Act::Set(_))).count();
                assert_eq!(parent(&at(page)), Some(if manage { origin.clone() } else { *root.clone() }));
                if page > 0 {
                    assert!(rows.iter().flatten().any(|i| matches!(&i.act, Act::Tree(m) if m == &at(page - 1))));
                }
                if page < 2 {
                    assert!(rows.iter().flatten().any(|i| matches!(&i.act, Act::Tree(m) if m == &at(page + 1))));
                }
            }
            assert_eq!(count, 15);
        }
    }

    #[test]
    fn file_focus_follows_commands_across_pages_and_back_in_both_entry_points() {
        let mut st = state();
        st.destinations = (1..=13).map(|n| Destination::local(&format!(r"C:\Demo\Book {n}.xlsx")).unwrap()).collect();
        let target = |old: &Menu, new: &Menu| {
            let goal = FileFocus::transition(old, new).unwrap();
            items(&st, 1, new).into_iter().flatten().find(|row| goal.matches(&row.act)).unwrap().label
        };
        for root in [Menu::StartApp("Demo".into()), Menu::App("Demo".into())] {
            let files = |n| Menu::AppFiles(Box::new(root.clone()), n);
            let pins = |n| Menu::ManageFiles(Box::new(root.clone()), 1, n);
            assert_eq!(target(&root, &files(0)), "Book 1.xlsx");
            assert_eq!(target(&files(0), &files(1)), "Book 7.xlsx");
            assert_eq!(target(&files(1), &files(0)), "Book 1.xlsx");
            assert_eq!(target(&files(1), &pins(0)), "Pin Book 1.xlsx");
            assert_eq!(target(&pins(0), &pins(1)), "Pin Book 7.xlsx");
            assert_eq!(target(&pins(1), &files(1)), "SmoothLite pins");
            assert_eq!(target(&files(1), &root), "Files and pins");
        }
    }

    #[test]
    fn duplicate_names_have_distinct_labels_and_only_local_folders_in_details() {
        let mut st = state();
        st.cfg.search.set_pin("Excel", r"C:\Demo\North\Plan.xlsx", true);
        st.destinations = vec![
            Destination::local(r"C:\Demo\South\Plan.xlsx").unwrap(),
            Destination::cloud("https://sample.sharepoint.com/Private/Plan.xlsx").unwrap(),
            Destination::cloud("https://sample.sharepoint.com/Other/Plan.xlsx").unwrap(),
        ];
        let files = file_index(&st, "Excel").rows(false, 0, 6);
        assert!(files[0].label.contains("North") && files[1].label.contains("South"));
        assert_ne!(files[2].label, files[3].label);
        for row in &files[2..] {
            assert!(row.label.ends_with("View only · Plan.xlsx"));
            assert!(!row.label.contains("Private") && !row.label.contains("Other") && !row.label.contains("sharepoint"));
            assert!(row.detail.is_none());
        }
        let pins = file_index(&st, "Excel").rows(true, 0, 6);
        assert_eq!(pins.len(), 2);
        assert_eq!(pins[0].detail.as_deref(), Some(r"C:\Demo\North"));
        assert_eq!(pins[1].detail.as_deref(), Some(r"C:\Demo\South"));
    }

    #[test]
    fn legacy_pins_use_real_capacity_and_only_offer_guarded_removal() {
        let mut st = state();
        st.cfg.search.recent = false;
        st.cfg.search.app_files.insert("Demo".into(), vec!["private-old-link".into(), "old2".into(), "old3".into(), "old4".into()]);
        let files = Menu::AppFiles(Box::new(Menu::App("Demo".into())), 0);
        let list = items(&st, 1, &files);
        assert!(!list.iter().flatten().any(|r| matches!(r.act, Act::PickDocument(_) | Act::OpenDocument(_))));
        assert!(list.iter().flatten().any(|r| matches!(r.act, Act::Tree(Menu::ManageFiles(..)))));
        let pins = file_index(&st, "Demo").rows(true, 0, 6);
        assert_eq!(pins.len(), 4);
        assert!(pins.iter().all(|r| r.label.starts_with("Remove unsupported pin") && r.detail.is_none()));
        let Act::Set(remove) = &pins[0].act else { panic!() };
        remove(&mut st.cfg);
        remove(&mut st.cfg);
        assert_eq!(st.cfg.search.app_files["Demo"], ["old2", "old3", "old4"]);
        assert!(items(&st, 1, &files).iter().flatten().any(|r| matches!(r.act, Act::PickDocument(_))));
    }

    #[test]
    fn locked_start_exposes_admin_without_editor_controls() {
        let st = state();
        let rows = items(&st, 1, &Menu::StartApp("PowerShell".into()));
        assert!(matches!(&rows[1].as_ref().unwrap().act, Act::Admin(id) if id == "PowerShell"));
        assert!(!rows.iter().flatten().any(|i| matches!(i.act, Act::Pin(_) | Act::Unpin(_))));
        assert!(!items(&st, 1, &Menu::StartApp("steam:1".into())).iter().flatten().any(|i| matches!(i.act, Act::Admin(_) | Act::Tree(Menu::AppFiles(..)))));
    }
    #[test]
    fn process_confirmations_default_to_cancel_and_keep_the_original_target() {
        let mut st = state();
        let root = Menu::Process("Notes".into(), Box::new(Menu::App("Notes".into())));
        for (hwnd, pid) in [(7, 42), (8, 42)] {
            st.owner.insert(hwnd, "Notes".into());
            st.wins.push(smooth_platform::wins::Win { hwnd, pid, monitor: hwnd, title: String::new(), exe: String::new(), aumid: String::new(), minimized: false });
        }
        let rows = items(&st, 1, &root);
        let Some(Item { act: Act::Tree(Menu::ConfirmRestart(id, snapshot, from)), .. }) = &rows[2] else { panic!() };
        assert_eq!(snapshot, &[(7, 42), (8, 42)]);
        st.wins[1].pid = 99;
        assert_ne!(st.process_windows(id), *snapshot);
        assert!(!items(&st, 1, &root).iter().flatten().any(|i| matches!(i.act, Act::Tree(Menu::ConfirmRestart(..)))));
        for m in [Menu::ConfirmRestart(id.clone(), snapshot.clone(), from.clone()), Menu::ConfirmEnd(id.clone(), snapshot.clone(), from.clone()), Menu::ConfirmExplorer(Island::Apps), Menu::ConfirmTray(42, "Demo".into())] {
            let rows = items(&st, 1, &m);
            assert!(matches!(rows.iter().flatten().find(|i| i.glyph != QUESTION).unwrap().act, Act::None));
            assert!(parent(&m).is_some());
        }
    }
    #[test]
    fn old_config_locks_and_explicit_unlock_survives() {
        assert!(Config::parse("[bar]\nicon_size = 24.0").bar.locked);
        assert!(!Config::parse("[bar]\nlocked = false").bar.locked);
    }
    #[test]
    fn quick_has_only_update_and_settings_and_empty_menus_never_open() {
        let mut st = state();
        for locked in [true, false] {
            st.cfg.bar.locked = locked;
            let rows = items(&st, 1, &Menu::QuickSettings);
            assert_eq!(rows.len(), 2);
            assert!(matches!(rows[0].as_ref().unwrap().act, Act::Open(What::QuickUpdate)));
            assert!(matches!(rows[1].as_ref().unwrap().act, Act::Open(What::Settings(Page::General))));
            for menu in [Menu::Bar, Menu::EditBar(Island::Status), Menu::Branch(Island::Apps, Section::System)] {
                let rows = items(&st, 1, &menu);
                assert_eq!(suppressed(&st, &menu), locked);
                assert_eq!(rows.is_empty(), locked);
                assert!(!rows.iter().flatten().any(|i| matches!(i.act, Act::Quit | Act::WindowsTool(WindowsTool::Tasks) | Act::Open(What::Settings(Page::General) | What::Update))));
            }
            let empty = Menu::Tray(None, "Demo".into());
            assert!(suppressed(&st, &empty) && items(&st, 1, &empty).is_empty());
            let owner = Menu::Tray(Some(42), "Demo".into());
            assert!(!suppressed(&st, &owner));
            assert_eq!(items(&st, 1, &owner).len(), 1);
        }
    }
    #[test]
    fn start_tools_preserve_destinations_at_both_heights() {
        let mut st = state();
        st.battery = Some(smooth_platform::power::Battery { percent: 73, charging: false, plugged: false, saver: false, minutes: None });
        for locked in [true, false] {
            st.cfg.bar.locked = locked;
            let mut ctx = Ctx { apps: 8, monitor: 1, w: 800., h: 900. };
            let full = layout_rows(&st, ctx, &Menu::SystemTools);
            let labels = |rows: &[Option<Item>]| rows.iter().flatten().filter(|i| !matches!(i.act, Act::Tree(_) | Act::BarLock(..))).map(|i| i.label.clone()).collect::<Vec<_>>();
            let mut expected = labels(&full);
            assert_eq!(expected.len(), 17);
            let check_icons = |rows: &[Option<Item>]| {
                let mut glyphs = std::collections::HashSet::new();
                for row in rows.iter().flatten() {
                    assert!(row.glyph != NONE && glyphs.insert(row.glyph), "Missing or repeated icon for {}", row.label);
                }
            };
            check_icons(&full);
            assert!(full.iter().flatten().all(|i| matches!(&i.act, Act::WindowsTool(_) | Act::Url(_) | Act::ShowDesktop | Act::BarLock(..) | Act::Tree(Menu::EditBar(_)))));
            assert!(full.iter().flatten().any(|i| matches!(&i.act, Act::Url(u) if u == "ms-settings:powersleep")));
            ctx.h = 350.;
            let mut compact = Vec::new();
            for menu in [Menu::SystemTools, Menu::WindowsTools, Menu::Management] {
                let rows = layout_rows(&st, ctx, &menu);
                check_icons(&rows);
                let height: f32 = rows.iter().map(|r| if r.is_some() { row_height(&st, ctx, &rows) } else { GAP }).sum();
                assert!(height <= ctx.h - crate::layout::strip(&st) - 25.9, "{menu:?} {height}");
                assert_eq!(rows.iter().flatten().any(|i| matches!(i.act, Act::WindowsTool(WindowsTool::Tasks))), menu == Menu::SystemTools);
                if let Some(back) = parent(&menu) {
                    let focus = FileFocus::transition(&menu, &back).unwrap();
                    assert!(layout_rows(&st, ctx, &back).iter().flatten().any(|i| focus.matches(&i.act)));
                }
                compact.extend(labels(&rows));
            }
            compact.sort();
            expected.sort();
            assert_eq!(compact, expected);
        }
    }
    #[test]
    fn locked_bar_hides_every_edit_branch() {
        let st = state();
        let k = Island::Apps;
        assert_eq!(items(&st, 0, &Menu::SystemTools).iter().flatten().filter(|i| matches!(i.act, Act::BarLock(false, Island::Apps))).count(), 1);
        for m in [Menu::Bar, Menu::QuickSettings, Menu::WindowsTools, Menu::StartApp("Notes".into()), Menu::EditBar(k), Menu::Widgets(k), Menu::App("Notes".into()), Menu::Tray(None, "Notes".into())]
            .into_iter()
            .chain(Island::ALL.iter().copied().map(Menu::EditBar))
            .chain(Section::ALL.map(|s| Menu::Branch(k, s)))
        {
            let list = items(&st, 0, &m);
            assert!(!list.iter().flatten().any(|i| matches!(i.act, Act::BarLock(false, _))));
            assert!(!list.iter().flatten().any(|i| matches!(i.act, Act::Adjust(_) | Act::Tree(Menu::EditBar(_) | Menu::Branch(..) | Menu::Widgets(_)) | Act::Pin(_) | Act::Unpin(_))));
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
