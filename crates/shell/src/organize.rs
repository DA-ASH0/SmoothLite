//! Start keeps the original flat pin list. The first member anchors a folder
//! tile, and filtering the list gives the order inside it. No profile rewrite.
use crate::app::App;
use crate::state::{Field, State, What};
use crate::views::{start::pinned, topic};
use smooth_core::{config::Config, edit::TextBox};
use std::collections::{BTreeMap, HashSet};

pub const NAME_ERROR: &str = "Use a unique name of 1–32 characters.";
pub const SAVE_ERROR: &str = "Pins changed elsewhere. Cancel and reopen Start.";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    App(String),
    Folder(String),
}
impl Command {
    pub fn edit_selected_result(&self, st: &State) -> Option<Self> {
        match self {
            Self::SearchApp(i, id) if *i == st.selected && self.live(st) => Some(Self::Edit(Some(Item::App(id.clone())))),
            _ => None,
        }
    }
    pub fn live(&self, st: &State) -> bool {
        match self {
            Self::SearchApp(i, id) => {
                !st.start.editing() && !st.draft(Field::Search).trim().is_empty() && matches!(st.results.get(*i).map(|h| &h.act), Some(crate::state::Act::Launch(current)) if current == id)
            }
            _ => true,
        }
    }
}

impl Item {
    pub fn label(&self, st: &State) -> String {
        match self {
            Self::App(id) => st.app_name(id),
            Self::Folder(name) => name.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    SearchApp(usize, String),
    Tile(Item, bool), // true for the duplicate in All apps
    Edit(Option<Item>),
    Back,
    Open,
    Rename,
    New(Option<Item>),
    Move,
    Destination(Option<String>),
    Place(Option<String>, Option<Item>, bool),
    Out,
    Undo,
    Cancel,
    Done,
    Return,
    Assign(String, Option<String>),
}

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Pins {
    pub ids: Vec<String>,
    pub folders: BTreeMap<String, String>,
}
impl Pins {
    pub fn read(st: &State) -> Self {
        Self { ids: pinned(st), folders: st.cfg.look.folders.clone() }
    }
    pub fn save(self, c: &mut Config) {
        c.bar.start_pins = Some(self.ids);
        c.look.folders = self.folders;
        c.look.collapsed.retain(|n| c.look.folders.values().any(|v| v == n));
    }
    /// Keep a shortcut's folder when Windows resolves it to an application ID.
    pub fn remap(&self, mend: impl Fn(&[String]) -> Vec<String>) -> BTreeMap<String, String> {
        let mut map = self.folders.clone();
        for id in &self.ids {
            if let Some(name) = self.folders.get(id) {
                if let Some(new) = mend(std::slice::from_ref(id)).first().filter(|v| *v != id) {
                    map.remove(id);
                    map.entry(new.clone()).or_insert_with(|| name.clone());
                }
            }
        }
        map
    }
    pub fn parent(&self, item: &Item) -> Option<String> {
        match item {
            Item::App(id) => self.folders.get(id).cloned(),
            Item::Folder(_) => None,
        }
    }
    pub fn items(&self, inside: Option<&str>) -> Vec<Item> {
        let mut seen = HashSet::new();
        self.ids
            .iter()
            .filter_map(|id| {
                let group = self.folders.get(id);
                match (inside, group) {
                    (None, Some(n)) if seen.insert(n) => Some(Item::Folder(n.clone())),
                    (None, None) => Some(Item::App(id.clone())),
                    (Some(n), Some(g)) if n == g => Some(Item::App(id.clone())),
                    _ => None,
                }
            })
            .collect()
    }
    fn members(&self, item: &Item) -> Vec<String> {
        match item {
            Item::App(id) => vec![id.clone()],
            Item::Folder(n) => self.ids.iter().filter(|id| self.folders.get(*id) == Some(n)).cloned().collect(),
        }
    }
    // Move whole top-level units when necessary. Moving the first member
    // out of an interleaved legacy folder must not shift the folder itself.
    fn units(&self) -> Vec<(Item, Vec<String>)> {
        self.items(None)
            .into_iter()
            .map(|x| {
                let ids = self.members(&x);
                (x, ids)
            })
            .collect()
    }
    fn place(&mut self, item: &Item, dest: Option<String>, anchor: Option<&Item>, after: bool) -> bool {
        if dest.is_some() && matches!(item, Item::Folder(_)) || anchor == Some(item) {
            return false;
        }
        let moved = self.members(item);
        if moved.is_empty() {
            return false;
        }
        let mut units = self.units();
        for (_, ids) in &mut units {
            ids.retain(|id| !moved.contains(id));
        }
        let at = |i: usize| i + usize::from(after);
        if let Some(name) = dest {
            let Some((_, ids)) = units.iter_mut().find(|(k, _)| *k == Item::Folder(name.clone())) else { return false };
            let pos = match anchor {
                Some(Item::App(id)) => {
                    let Some(i) = ids.iter().position(|v| v == id) else { return false };
                    at(i)
                }
                Some(_) => return false,
                None => ids.len(),
            };
            self.folders.insert(moved[0].clone(), name);
            ids.splice(pos..pos, moved);
        } else {
            let pos = match anchor {
                Some(k) => {
                    let Some(i) = units.iter().position(|(v, _)| v == k) else { return false };
                    at(i)
                }
                None => units.len(),
            };
            if let Item::App(id) = item {
                self.folders.remove(id);
            }
            units.insert(pos, (item.clone(), moved));
        }
        self.ids = units.into_iter().flat_map(|(_, ids)| ids).collect();
        true
    }
    fn name(&mut self, item: &Item, other: Option<&Item>, name: &str) -> bool {
        if name.is_empty()
            || name.chars().count() > 32
            || name.chars().any(char::is_control)
            || self.folders.values().any(|v| v.to_lowercase() == name.to_lowercase() && !matches!(item,Item::Folder(old) if old==v))
        {
            return false;
        }
        match item {
            Item::Folder(old) => {
                for n in self.folders.values_mut().filter(|v| *v == old) {
                    *n = name.to_string();
                }
            }
            Item::App(id) => {
                if let Some(target) = other {
                    if !matches!(target, Item::App(_)) || self.parent(target).is_some() || !self.place(item, None, Some(target), true) {
                        return false;
                    }
                    if let Item::App(t) = target {
                        self.folders.insert(t.clone(), name.into());
                    }
                } else if !self.ids.contains(id) {
                    self.ids.push(id.clone());
                }
                self.folders.insert(id.clone(), name.into());
            }
        }
        true
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub enum Page {
    #[default]
    Grid,
    Name(Option<Item>),
    Destinations,
    Positions(Option<String>),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Edge(Item, bool),
    Wait(Item),
    Group(Item),
    Out,
}

struct Saved {
    expected: Pins,
    previous: Pins,
    implicit: bool,
    collapsed: Vec<String>,
}
impl Saved {
    fn capture(cfg: &Config, previous: Pins, expected: Pins) -> Self {
        Self { expected, previous, implicit: cfg.bar.start_pins.is_none(), collapsed: cfg.look.collapsed.clone() }
    }
    fn restore(self, cfg: &mut Config, dock: &[String]) {
        let inherit = self.implicit && self.previous.ids == dock;
        self.previous.save(cfg);
        cfg.look.collapsed = self.collapsed;
        if inherit {
            cfg.bar.start_pins = None;
        }
    }
}

#[derive(Default)]
pub struct Editor {
    pub search_first: usize,
    pub search_wheel: i32,
    pub search_pan: f32,
    pub inside: Option<String>,
    pub selected: Option<Item>,
    pub page: Page,
    pub draft: Option<Pins>,
    base: Option<Pins>,
    undo: Vec<(Pins, Item)>,
    pub mark: Option<Mark>,
    pub dragging: Option<Item>,
    pub error: &'static str,
    pub focus: Option<Command>,
    // One session-local reversal of Done. Restore inheritance only if the
    // underlying dock still matches the snapshot the user actually edited.
    saved: Option<Saved>,
}
impl Editor {
    pub fn model(st: &State) -> Pins {
        st.start.draft.clone().unwrap_or_else(|| Pins::read(st))
    }
    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn begin(&mut self, pins: Pins, selected: Option<Item>) {
        if !self.editing() {
            self.base = Some(pins.clone());
            self.draft = Some(pins);
        }
        self.selected = selected;
    }
    pub(crate) fn apply(&mut self, next: Pins, item: Item) {
        if let Some(old) = self.draft.replace(next.clone()).filter(|p| *p != next) {
            if self.undo.len() >= 64 {
                self.undo.remove(0);
            }
            self.undo.push((old, self.selected.clone().unwrap_or_else(|| item.clone())));
        }
        self.page = Page::Grid;
        self.inside = next.parent(&item);
        self.selected = Some(item.clone());
        self.focus = Some(Command::Tile(item, false));
    }
    fn undo(&mut self) {
        if let Some((prev, item)) = self.undo.pop() {
            let parent = prev.parent(&item);
            let selected = if prev.items(parent.as_deref()).contains(&item) { Some(item) } else { prev.items(None).into_iter().next() };
            self.inside = selected.as_ref().and_then(|x| prev.parent(x));
            self.focus = Some(selected.clone().map_or(Command::Cancel, |x| Command::Tile(x, false)));
            self.selected = selected;
            self.draft = Some(prev);
            self.page = Page::Grid;
        }
    }
    pub fn reversible(&self, current: &Pins) -> bool {
        self.saved.as_ref().is_some_and(|saved| &saved.expected == current)
    }
    fn cancel(&mut self) {
        *self = Self { saved: self.saved.take(), ..Default::default() };
    }
    fn finish(&mut self, current: &Pins) -> Result<Option<Pins>, ()> {
        if self.base.as_ref() != Some(current) {
            return Err(());
        }
        let changed = self.draft.take().filter(|next| next != current);
        self.cancel();
        Ok(changed)
    }
}

impl App {
    pub fn start_command(&mut self, cmd: Command) {
        use Command::*;
        if !matches!(self.panel(), Some(What::Start)) {
            return;
        }
        if !cmd.live(&self.st) || (cmd == Undo && self.st.start.editing() && !self.st.start.can_undo()) {
            return;
        }
        self.start_generation = self.start_generation.wrapping_add(1);
        self.show_focus(None);
        let mut pins = Editor::model(&self.st);
        let e = &mut self.st.start;
        e.error = "";
        let selected = e.selected.clone();
        match cmd {
            SearchApp(_, id) => return self.launch(id, false),
            Tile(item, all) => {
                if e.page != Page::Grid {
                    return;
                }
                if e.editing() {
                    if selected.as_ref() == Some(&item) && matches!(item, Item::Folder(_)) {
                        return self.start_command(Open);
                    }
                    e.selected = Some(item.clone());
                    e.focus = Some(Tile(item, all));
                } else {
                    match item {
                        Item::Folder(n) => {
                            e.inside = Some(n);
                            e.focus = Some(Back);
                        }
                        Item::App(id) => return self.launch(id, false),
                    }
                }
            }
            Edit(item) => {
                if let Some(ref x) = item {
                    e.inside = pins.parent(x)
                }
                e.begin(pins.clone(), item.clone());
                if let Some(x) = item {
                    if matches!(&x,Item::App(id) if !pins.ids.contains(id)) {
                        pins.place(&x, None, None, false);
                        e.apply(pins, x);
                    } else {
                        e.focus = Some(Tile(x, false))
                    }
                }
            }
            Assign(id, dest) => {
                let x = Item::App(id);
                e.begin(pins.clone(), Some(x.clone()));
                if pins.place(&x, dest, None, false) {
                    e.apply(pins, x)
                }
            }
            Back => {
                if let Some(n) = e.inside.take() {
                    let x = Item::Folder(n);
                    e.selected = e.editing().then_some(x.clone());
                    e.focus = Some(Tile(x, false));
                }
            }
            Undo if !e.editing() => {
                if !e.reversible(&pins) {
                    return;
                }
                let Some(saved) = e.saved.take() else { return };
                e.inside = None;
                let dock = self.st.pins().to_vec();
                self.set(|c| saved.restore(c, &dock));
            }
            _ if !e.editing() => return,
            Open => {
                if let Some(Item::Folder(n)) = selected {
                    e.inside = Some(n);
                    e.selected = None;
                    e.focus = Some(Back);
                }
            }
            Rename | New(_) => {
                let Some(x) = selected else { return };
                let (name, other) = match (&x, cmd) {
                    (Item::Folder(n), Rename) => (n.as_str(), None),
                    (Item::App(_), New(other)) => ("", other),
                    _ => return,
                };
                e.page = Page::Name(other);
                e.focus = None;
                let mut text = TextBox::new(name);
                text.select_all();
                self.st.drafts.insert(Field::FolderName, text);
            }
            Move => {
                if matches!(selected, Some(Item::Folder(_))) {
                    e.page = Page::Positions(None)
                } else {
                    e.page = Page::Destinations
                }
            }
            Destination(dest) => e.page = Page::Positions(dest),
            Out | Place(..) => {
                let Some(x) = selected else { return };
                let (dest, anchor, after) = match cmd {
                    Place(d, a, b) => (d, a, b),
                    _ => (None, None, false),
                };
                if pins.place(&x, dest, anchor.as_ref(), after) {
                    e.apply(pins, x)
                }
            }
            Undo => e.undo(),
            Return => {
                e.page = if matches!(e.page, Page::Positions(_)) && !matches!(selected, Some(Item::Folder(_))) { Page::Destinations } else { Page::Grid };
                if e.page == Page::Grid {
                    if matches!(&selected,Some(Item::App(id)) if !pins.ids.contains(id)) {
                        e.selected = None;
                    }
                    e.focus = e.selected.clone().map(|x| Tile(x, false))
                }
            }
            Cancel => e.cancel(),
            Done => {
                let current = Pins::read(&self.st);
                match self.st.start.finish(&current) {
                    Ok(Some(updated)) => {
                        self.st.start.saved = Some(Saved::capture(&self.st.cfg, current, updated.clone()));
                        self.set(|c| updated.save(c))
                    }
                    Ok(None) => (),
                    Err(()) => self.st.start.error = SAVE_ERROR,
                }
            }
        }
        let e = &self.st.start;
        let field = if matches!(e.page, Page::Name(_)) {
            Some(Field::FolderName)
        } else if e.editing() {
            None
        } else {
            Some(Field::Search)
        };
        if field != Some(Field::FolderName) {
            self.st.drafts.remove(&Field::FolderName);
        }
        if e.editing() || e.inside.is_some() {
            self.st.drafts.insert(Field::Search, TextBox::default());
            self.st.results.clear();
            self.st.selected = 0;
        }
        self.set_field(field);
        self.dirty |= topic::VIEW | topic::EDIT | topic::SEARCH;
    }
    pub fn save_start_name(&mut self, text: &str) {
        if !matches!(self.panel(), Some(What::Start)) {
            return;
        }
        self.start_generation = self.start_generation.wrapping_add(1);
        self.show_focus(None);
        let e = &mut self.st.start;
        let (Some(mut pins), Some(item), Page::Name(other)) = (e.draft.clone(), e.selected.clone(), &e.page) else { return };
        if pins.name(&item, other.as_ref(), text) {
            e.apply(pins, Item::Folder(text.into()));
            e.error = "";
            self.set_field(None);
            self.st.drafts.remove(&Field::FolderName);
        } else {
            e.error = NAME_ERROR;
            self.set_field(Some(Field::FolderName));
        }
        self.dirty |= topic::VIEW | topic::EDIT;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app(s: &str) -> Item {
        Item::App(s.into())
    }
    fn folder(s: &str) -> Item {
        Item::Folder(s.into())
    }
    fn demo() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: false, h24: true, language: "en", accent: None };
        let mut st = State::new(Config::default(), look);
        st.taskbar_pins = ["A", "B", "C", "D"].map(String::from).to_vec();
        st.cfg.look.folders = [("A".into(), "Old".into()), ("C".into(), "Old".into())].into();
        st
    }
    #[test]
    fn changed_app_results_cannot_launch_or_edit_a_replacement() {
        let mut st = demo();
        st.drafts.insert(Field::Search, TextBox::new("a"));
        st.results = vec![crate::search::app_hit(&st, "A", 1), crate::search::app_hit(&st, "B", 1)];
        let cmd = Command::SearchApp(0, "A".into());
        assert!(cmd.live(&st));
        st.selected = 1;
        assert_eq!(cmd.edit_selected_result(&st), None);
        assert_eq!(Command::SearchApp(1, "B".into()).edit_selected_result(&st), Some(Command::Edit(Some(app("B")))));
        st.selected = 0;
        st.results.swap(0, 1);
        assert_eq!(cmd.edit_selected_result(&st), None);
        assert!(!cmd.live(&st));
        st.results.swap(0, 1);
        st.start.begin(Pins::read(&st), None);
        assert!(!cmd.live(&st));
        st.start.cancel();
        st.drafts.clear();
        assert!(!cmd.live(&st));
    }
    #[test]
    fn old_interleaved_pins_keep_tile_and_member_order_without_materializing_the_dock() {
        let st = demo();
        let base = Pins::read(&st);
        assert_eq!(base.items(None), [folder("Old"), app("B"), app("D")]);
        assert_eq!(base.items(Some("Old")), [app("A"), app("C")]);
        let mut editor = Editor::default();
        editor.begin(base.clone(), None);
        assert!(editor.finish(&base).unwrap().is_none());
        assert_eq!(st.cfg.bar.start_pins, None);
        assert_eq!(st.cfg.bar.pins, None);
    }
    #[test]
    fn moving_out_preserves_anchor_and_undo_restores_exact_legacy_sequence() {
        let st = demo();
        let mut e = Editor::default();
        let mut p = Pins::read(&st);
        e.begin(p.clone(), None);
        assert!(p.place(&app("A"), None, Some(&app("B")), true));
        assert_eq!(p.items(None), [folder("Old"), app("B"), app("A"), app("D")]);
        e.apply(p, app("A"));
        e.undo();
        assert_eq!(e.draft, Some(Pins::read(&st)));
        assert!(!e.can_undo());
        assert_eq!(e.inside.as_deref(), Some("Old"));
        assert_eq!(e.selected, Some(app("A")));
        assert_eq!(e.focus, Some(Command::Tile(app("A"), false)));
    }
    #[test]
    fn undo_rename_and_new_pin_recover_visible_targets() {
        let base = Pins::read(&demo());
        let mut e = Editor::default();
        e.begin(base.clone(), Some(folder("Old")));
        let mut renamed = base.clone();
        assert!(renamed.name(&folder("Old"), None, "Games"));
        e.apply(renamed, folder("Games"));
        e.undo();
        assert_eq!(e.focus, Some(Command::Tile(folder("Old"), false)));
        for (prev, target) in [(base, Command::Tile(folder("Old"), false)), (Pins::default(), Command::Cancel)] {
            e.cancel();
            let mut next = prev.clone();
            e.begin(prev, Some(app("New")));
            assert!(next.place(&app("New"), None, None, false));
            e.apply(next, app("New"));
            e.undo();
            assert_eq!(e.focus, Some(target));
        }
    }
    #[test]
    fn saved_undo_restores_legacy_metadata_and_respects_dock_changes() {
        for changed in [false, true] {
            let mut st = demo();
            st.cfg.look.collapsed.push("Old".into());
            let base = Pins::read(&st);
            let mut next = base.clone();
            assert!(next.name(&folder("Old"), None, "Games"));
            let saved = Saved::capture(&st.cfg, base.clone(), next.clone());
            next.save(&mut st.cfg);
            assert!(st.cfg.look.collapsed.is_empty());
            if changed { st.taskbar_pins.push("E".into()); }
            let dock = st.pins().to_vec();
            saved.restore(&mut st.cfg, &dock);
            assert_eq!(st.cfg.look.collapsed, ["Old"]);
            assert_eq!(st.cfg.bar.start_pins.is_some(), changed);
            assert_eq!(Pins::read(&st), base);
            assert_eq!(st.pins(), dock);
        }
    }
    #[test]
    fn pair_rename_reorder_inside_and_outside_and_save_only_start() {
        let mut st = demo();
        let dock = st.pins().to_vec();
        let base = Pins::read(&st);
        let mut p = base.clone();
        let mut e = Editor::default();
        e.begin(base.clone(), None);
        assert!(p.name(&app("B"), Some(&app("D")), "Art"));
        assert_eq!(p.items(Some("Art")), [app("D"), app("B")]);
        for bad in ["", "ART", "bad\nname", "123456789012345678901234567890123"] {
            assert!(!p.name(&folder("Old"), None, bad));
        }
        assert!(p.name(&folder("Art"), None, "art"));
        assert!(p.name(&folder("art"), None, "Games"));
        assert!(p.place(&app("B"), Some("Games".into()), Some(&app("D")), false));
        assert!(p.place(&folder("Games"), None, Some(&folder("Old")), false));
        assert!(!p.place(&folder("Old"), Some("Games".into()), None, false));
        assert!(p.place(&app("E"), Some("Old".into()), None, false));
        e.apply(p.clone(), app("E"));
        assert_eq!(Pins::read(&st), base);
        e.finish(&base).unwrap().unwrap().save(&mut st.cfg);
        assert_eq!(st.pins(), dock);
        assert_eq!(st.cfg.bar.pins, None);
        assert_eq!(Pins::read(&st), p);
        assert_eq!(p.ids, ["B", "D", "A", "C", "E"]);
        assert_eq!(p.items(None), [folder("Games"), folder("Old")]);
        assert_eq!(p.items(Some("Old")), [app("A"), app("C"), app("E")]);
    }
    #[test]
    fn cancelled_edits_and_concurrent_import_never_overwrite_real_pins() {
        let mut st = demo();
        let original = st.cfg.clone();
        let mut p = Pins::read(&st);
        st.start.begin(p.clone(), None);
        assert!(p.name(&app("D"), None, "Other"));
        st.start.apply(p.clone(), folder("Other"));
        st.start = Editor::default();
        assert_eq!(st.cfg, original);
        let base = Pins::read(&st);
        st.start.begin(base.clone(), None);
        st.start.apply(p, folder("Other"));
        crate::lite::merge(&mut st.cfg, vec!["C".into(), "X".into(), "X".into()], &base.ids);
        let now = Pins::read(&st);
        assert_eq!(now.ids, ["X", "A", "B", "C", "D"]);
        assert_eq!(now.items(Some("Old")), [app("A"), app("C")]);
        assert!(st.start.finish(&now).is_err());
        assert_eq!(Pins::read(&st), now);
        assert_eq!(st.pins(), base.ids);
    }
    #[test]
    fn explicit_start_order_and_names_survive_save_reload_and_overlapping_import() {
        let mut st = demo();
        st.cfg.bar.pins = Some(vec!["Dock only".into()]);
        st.cfg.bar.start_pins = Some(["D", "A", "B", "C"].map(String::from).to_vec());
        let mut p = Pins::read(&st);
        assert!(p.name(&folder("Old"), None, "Games"));
        p.save(&mut st.cfg);
        let path = std::env::temp_dir().join(format!("smooth-start-{}-{}.toml", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        st.cfg.save(&path).unwrap();
        st.cfg = Config::load(&path);
        std::fs::remove_file(path).unwrap();
        let existing = Pins::read(&st);
        assert_eq!(existing.ids, ["D", "A", "B", "C"]);
        crate::lite::merge(&mut st.cfg, vec!["C".into(), "X".into()], &existing.ids);
        let next = Pins::read(&st);
        assert_eq!(next.ids, ["X", "D", "A", "B", "C"]);
        assert_eq!(next.items(Some("Games")), [app("A"), app("C")]);
        assert_eq!(st.cfg.bar.pins.unwrap(), ["Dock only"]);
    }
    #[test]
    fn folders_keep_pins_unique_and_restore_them() {
        let mut st = demo();
        let mut p = Pins::read(&st);
        st.cfg.look.collapsed.push("Old".into());
        assert!(p.place(&app("A"), Some("Old".into()), None, false));
        assert_eq!(p.items(Some("Old")), [app("C"), app("A")]);
        for id in ["A", "C"] {
            assert!(p.place(&app(id), None, None, false));
        }
        p.save(&mut st.cfg);
        assert!(st.cfg.look.folders.is_empty());
        assert!(st.cfg.look.collapsed.is_empty());
        assert_eq!(st.cfg.bar.start_pins.unwrap(), ["B", "D", "A", "C"]);
    }
    #[test]
    fn shell_shortcut_resolution_carries_membership() {
        let pins = Pins::read(&demo());
        let next = pins.remap(|v| v.iter().map(|id| format!("{id}.exe")).collect());
        assert_eq!(next.get("A.exe").unwrap(), "Old");
        assert!(!next.contains_key("A"));
    }
}
