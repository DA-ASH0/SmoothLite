//! Start and search are one panel: typing turns the first into the second.
use crate::organize::{Command, Editor, Item, Mark, Page, Pins};
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
fn cols(st: &State) -> usize {
    st.cfg.look.start_cols.clamp(4, 8)
}
fn icon(st: &State) -> f32 {
    st.cfg.look.start_icon.clamp(20, 40) as f32
}
fn tile_h(st: &State) -> f32 {
    icon(st) + 52.
}
pub const ROWS: usize = 7;
pub const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
/// The apps listed below the pins.
fn listed(st: &State) -> &[smooth_platform::apps::App] {
    if st.cfg.search.all_apps {
        &st.apps
    } else {
        &[]
    }
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    ((st.cfg.look.start_width as f32).min(ctx.w - 24.), (st.cfg.look.start_height as f32).min(ctx.h - 24.))
}

fn error_status(ui: &mut Ui, r: Rect, text: &str) {
    ui.p.circle(r.x + 5., r.cy(), 4., ui.c.bad);
    ui.text(text, r.inset(14., 0.), 12., 600, ui.c.text);
    let status = ui.spot(r, text, 8., Act::None);
    status.role = Role::Text;
    status.glow = None;
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut top = a.cut_top(48.);
    let e = &st.start;
    let pins = Editor::model(st);
    if matches!(e.page, Page::Name(_)) {
        ui.button(top.cut_right(68.).inset(2., 4.), None, "Save", Kind::Primary, Act::Submit(Field::FolderName));
        ui.button(top.cut_right(78.).inset(2., 4.), None, "Cancel", Kind::Normal, Act::Organize(Command::Return));
        ui.field(top.inset(2., 0.), Field::FolderName, "Folder name", Some(g::FOLDER), 14.);
        let title = match (&e.page, &e.selected) {
            (_, Some(Item::Folder(_))) => "Rename folder".into(),
            (Page::Name(Some(x)), Some(y)) => format!("New folder · {} + {}", x.label(st), y.label(st)),
            (_, Some(x)) => format!("New folder · {}", x.label(st)),
            _ => "New folder".into(),
        };
        ui.text(&title, a.cut_top(48.), 16., 600, c.text);
        let note = a.cut_top(32.);
        if e.error.is_empty() {
            ui.text("Enter a unique name up to 32 characters.", note, 13., 400, c.dim);
        } else {
            if let Some(field) = ui.out.spots.iter_mut().find(|s| matches!(s.act, Act::Field(Field::FolderName))) {
                field.detail = e.error.into();
            }
            error_status(ui, note, e.error);
        }
        return;
    } else if e.page != Page::Grid {
        ui.button(top.cut_left(84.).inset(2., 4.), Some(g::BACK), "Back", Kind::Normal, Act::Organize(Command::Return));
        top.cut_left(10.);
        let item = e.selected.as_ref().map(|x| x.label(st)).unwrap_or_default();
        let title = match &e.page {
            Page::Positions(dest) => format!("Move {item} in {}", dest.as_deref().unwrap_or("Pinned")),
            _ => format!("Move {item} to"),
        };
        ui.text(&title, top, 15., 600, c.text);
        a.cut_top(8.);
        ui.out.body = Some((a, choices(st, &pins).len() as f32 * 46.));
        return;
    } else if e.editing() {
        let done = top.cut_right(68.);
        let cancel = top.cut_right(76.);
        if e.can_undo() {
            ui.button(top.cut_right(64.).inset(2., 4.), None, "Undo", Kind::Normal, Act::Organize(Command::Undo));
        }
        ui.button(cancel.inset(2., 4.), None, "Cancel", Kind::Normal, Act::Organize(Command::Cancel));
        ui.button(done.inset(2., 4.), None, "Done", Kind::Primary, Act::Organize(Command::Done));
        let title = e.selected.as_ref().map(|x| x.label(st)).unwrap_or_else(|| "Edit Start".into());
        ui.text(&title, top.inset(4., 0.), 14., 600, c.text);
    } else {
        let compact = top.w < 500.;
        let edit = top.cut_right(if compact { 86. } else { 114. }).inset(2., 4.);
        ui.button(edit, (!compact).then_some(g::EDIT), "Edit Start", Kind::Normal, Act::Organize(Command::Edit(None)));
        let layout = top.cut_right(74.).inset(2., 4.);
        ui.button(layout, None, "Layout", Kind::Normal, Act::Open(What::Menu(Menu::Layout)));
        top.cut_right(6.);
        ui.field(top, Field::Search, if compact { "Search apps" } else { tr("Search apps, files and the web") }, Some(g::SEARCH), 15.);
    }
    a.cut_top(10.);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.);
    a.cut_bottom(8.);
    let home = e.inside.is_none() && !e.editing();
    if let Some(name) = &e.inside {
        let mut row = a.cut_top(42.);
        let back = row.cut_left(104.).inset(2., 2.);
        ui.button(back, Some(g::BACK), "Pinned", Kind::Normal, Act::Organize(Command::Back)).detail = "Back to Pinned".into();
        if e.mark == Some(Mark::Out) {
            ui.p.stroke(back, 13., 2., c.accent);
        }
        ui.text(name, row.inset(10., 0.), 14., 600, c.text);
    }
    let count = pins.items(e.inside.as_deref()).len();
    let mut height = if e.inside.is_some() { 0. } else { 30. };
    height += count.div_ceil(cols(st)).max(1) as f32 * tile_h(st);
    if home {
        if recent(st) > 0 {
            height += 34. + recent(st).div_ceil(2) as f32 * 48.;
        }
        if !listed(st).is_empty() {
            height += 34. + listed(st).len().div_ceil(cols(st)) as f32 * tile_h(st);
        }
    }
    ui.out.body = Some((a, height));
    if e.editing() {
        if !e.error.is_empty() {
            error_status(ui, foot, e.error);
            return;
        }
        let mut actions = vec![];
        match &e.selected {
            Some(Item::Folder(_)) => actions.extend([("Open", Command::Open), ("Rename", Command::Rename)]),
            Some(Item::App(_)) if e.inside.is_some() => actions.push(("Move out", Command::Out)),
            Some(Item::App(_)) => actions.push(("New folder…", Command::New(None))),
            None => {
                ui.text("Select an app or folder to organize it.", foot, 13., 400, c.dim);
                return;
            }
        }
        actions.push(("Move…", Command::Move));
        for ((text, cmd), r) in actions.iter().zip(foot.columns(actions.len(), 0.)) {
            ui.button(r.inset(3., 1.), None, text, Kind::Normal, Act::Organize(cmd.clone()));
        }
        return;
    }
    if e.reversible(&pins) {
        ui.button(foot.cut_left(72.).inset(2., 2.), None, "Undo", Kind::Normal, Act::Organize(Command::Undo)).detail = "Undo saved Start edits".into();
        foot.cut_left(8.);
    }
    let me = foot.cut_left((foot.w - 128.).min(260.));
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

fn choices(st: &State, pins: &Pins) -> Vec<(String, Command)> {
    let e = &st.start;
    let mut rows = vec![];
    match &e.page {
        Page::Destinations => {
            rows.push(("Pinned".into(), Command::Destination(None)));
            if matches!(e.selected, Some(Item::App(_))) {
                for x in pins.items(None) {
                    if let Item::Folder(n) = x {
                        rows.push((format!("Folder · {n}"), Command::Destination(Some(n))))
                    }
                }
            }
        }
        Page::Positions(dest) => {
            for x in pins.items(dest.as_deref()) {
                if Some(&x) != e.selected.as_ref() {
                    rows.push((format!("Before {}", x.label(st)), Command::Place(dest.clone(), Some(x), false)));
                }
            }
            rows.push(("At the end".into(), Command::Place(dest.clone(), None, false)));
        }
        _ => (),
    }
    rows
}

fn tile(ui: &mut Ui, r: Rect, item: &Item, all: bool, pins: &Pins) {
    let st = ui.st;
    let name = item.label(st);
    let q = r.inset(4., 3.);
    let size = icon(st).min((q.w - 8.).max(16.));
    let pic = rect(q.cx() - size / 2., q.y + 10., size, size);
    let mut detail = String::new();
    if !all && st.start.dragging.as_ref().or(st.start.selected.as_ref()) == Some(item) {
        ui.p.fill(q, 12., ui.c.accent.alpha(0.15));
        ui.p.stroke(q, 12., 1.5, ui.c.accent);
        detail = "Selected. ".into();
    }
    if !all {
        match &st.start.mark {
            Some(Mark::Edge(x, after)) if x == item => {
                let x = if *after { r.right() - 1.5 } else { r.x + 1.5 };
                ui.p.fill(rect(x - 1., q.y + 5., 2., q.h - 10.), 1., ui.c.accent);
                for y in [q.y + 5., q.bottom() - 5.] {
                    ui.p.circle(x, y, 3., ui.c.accent);
                }
            }
            Some(Mark::Wait(x)) if x == item => ui.p.stroke(q, 12., 1., ui.c.dim),
            Some(Mark::Group(x)) if x == item => {
                ui.p.fill(q, 12., ui.c.accent.alpha(0.24));
                ui.p.stroke(q, 12., 2., ui.c.accent);
            }
            _ => (),
        }
    }
    let draw = |ui: &mut Ui, id: &str, bounds: Rect| {
        let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
        ui.picture(&IconRef::App(key.into()), bounds);
    };
    match item {
        Item::App(id) => draw(ui, id, pic),
        Item::Folder(n) => {
            let members = pins.items(Some(n));
            detail.push_str(&format!("Folder, {} apps. Open inside Start.", members.len()));
            let frame = pic.inset(-3., -3.);
            ui.p.fill(frame, 8., ui.c.accent.alpha(0.18));
            ui.p.stroke(frame, 8., 1., ui.c.accent.alpha(0.55));
            let half = size / 2.;
            for (i, member) in members.iter().take(4).enumerate() {
                if let Item::App(id) = member {
                    draw(ui, id, rect(pic.x + (i % 2) as f32 * half, pic.y + (i / 2) as f32 * half, half - 1., half - 1.));
                }
            }
        }
    }
    // The full cell owns the gutter too, so releasing on the insertion
    // line between two painted tiles still lands on their shared boundary.
    let spot = ui.spot(r, &name, 12., Act::Organize(Command::Tile(item.clone(), all)));
    spot.detail = detail;
    if let Item::App(id) = item {
        if !st.start.editing() {
            spot.alt = Act::Open(What::Menu(Menu::StartApp(id.clone())));
        }
    }
    spot.tip = Some(name.clone());
    let font = if ui.p.measure(&name, 12., 400) > q.w - 4. { 11. } else { 12. };
    if ui.p.measure(&name, font, 400) > q.w - 4. {
        if let Some((a, b)) = name.split_once(' ').filter(|(a, b)| [a, b].iter().all(|v| ui.p.measure(v, 11., 400) <= q.w - 4.)) {
            ui.center(a, rect(q.x + 2., q.bottom() - 32., q.w - 4., 15.), 11., 400, ui.c.text);
            ui.center(b, rect(q.x + 2., q.bottom() - 17., q.w - 4., 15.), 11., 400, ui.c.text);
            return;
        }
    }
    ui.center(&name, rect(q.x + 2., q.bottom() - 28., q.w - 4., 20.), font, 400, ui.c.text);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let model = Editor::model(st);
    if st.start.page != Page::Grid {
        for (label, cmd) in choices(st, &model) {
            ui.button(a.cut_top(46.).inset(3., 3.), None, &label, Kind::Normal, Act::Organize(cmd));
        }
        return;
    }
    if st.start.inside.is_none() {
        let text = match &st.start.mark {
            Some(Mark::Wait(_)) => "Hold to create a folder",
            Some(Mark::Group(Item::App(_))) => "Release to create a folder",
            Some(Mark::Group(Item::Folder(_))) => "Release to move into folder",
            _ => tr("Pinned"),
        };
        ui.text(text, a.cut_top(30.).inset(6., 0.), 13., 600, c.dim);
    }
    let items = model.items(st.start.inside.as_deref());
    if items.is_empty() {
        ui.text("Hold an app in All apps or right-click to pin.", a.cut_top(tile_h(st)).inset(6., 0.), 13., 400, c.dim);
    }
    for row in items.chunks(cols(st)) {
        for (item, r) in row.iter().zip(a.cut_top(tile_h(st)).columns(cols(st), 0.)) {
            tile(ui, r, item, false, &model);
        }
    }
    if st.start.inside.is_some() || st.start.editing() {
        return;
    }
    if recent(st) > 0 {
        ui.text(tr("Recent"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                let Some(doc) = smooth_platform::apps::Destination::local(path) else { continue };
                let icon = IconRef::File(format!("document:{}", doc.extension().to_ascii_lowercase()));
                ui.spot(r, name, 12.0, Act::OpenDocument(doc)).alt = Act::Open(What::Menu(Menu::RecentDocument(path.clone())));
                r.cut_left(8.0);
                ui.picture(&icon, r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(10.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
    // The list takes a moment after the start.
    if !listed(st).is_empty() {
        ui.text(tr("All apps"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    }
    for row in listed(st).chunks(cols(st)) {
        for (app, r) in row.iter().zip(a.cut_top(tile_h(st)).columns(cols(st), 0.0)) {
            tile(ui, r, &Item::App(app.id.clone()), true, &model);
        }
    }
}

// Bind both the result row and its Open button to the rendered app.
fn result_action(index: usize, act: &Act) -> Act {
    match act {
        Act::Launch(id) => Act::Organize(Command::SearchApp(index, id.clone())),
        _ => Act::Result(index),
    }
}

#[test]
fn only_launch_results_are_organizable() {
    assert!(matches!(result_action(2, &Act::Launch("Notes".into())), Act::Organize(Command::SearchApp(2, id)) if id == "Notes"));
    for target in ["sample.pdf", "https://example.invalid"] {
        assert!(matches!(result_action(2, &Act::Url(target.into())), Act::Result(2)));
    }
}

// Keep keyboard selection visible, including after a resize or wrap.
pub fn search_first(first: usize, selected: usize, count: usize, capacity: usize) -> usize {
    first.min(selected).max((selected + 1).saturating_sub(capacity)).min(count.saturating_sub(capacity))
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    // High scaling can leave room for fewer rows above the dock. Keep the
    // selected result visible, including when keyboard navigation wraps.
    let capacity = ((a.h / ROW).floor() as usize).clamp(1, ROWS);
    ui.out.search_rows = Some((a, capacity));
    let offset = search_first(st.start.search_first, st.selected, st.results.len().min(ROWS), capacity);
    for (i, h) in st.results.iter().take(ROWS).enumerate().skip(offset).take(capacity) {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, result_action(i, &h.act));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    // On short displays reserve the text and Open target before the artwork.
    if side.h >= if file { 178. } else { 164. } {
        let pic = side.cut_top(if file { 76.0 } else { 62.0 });
        match &h.icon {
            IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
            i => ui.picture(i, pic.center(58.0, 58.0)),
        }
        side.cut_top(10.0);
    }
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, result_action(st.selected, &h.act));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}

pub fn groups(st: &State) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut groups = std::collections::BTreeMap::<String, Vec<String>>::new();
    for id in pinned(st) {
        if let Some(name) = st.cfg.look.folders.get(&id) {
            groups.entry(name.clone()).or_default().push(id);
        }
    }
    groups
}
