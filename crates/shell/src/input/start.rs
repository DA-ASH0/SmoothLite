//! Start owns a captured contact until release or cancellation. Nothing in
//! the pointer path writes a config or launches an app after a hold or drag.
use super::*;
use crate::organize::{Item, Mark};

#[derive(PartialEq, Debug, Clone, Copy)]
enum Phase {
    Tap,
    Hold,
    Drag,
    Pan,
}

pub(super) fn hold_delay(since: u32, now: u32) -> u64 {
    450u64.saturating_sub(now.wrapping_sub(since) as u64)
}

pub struct StartPress {
    pub(super) win: isize,
    slot: Slot,
    item: Item,
    all: bool,
    pub(super) result: Option<usize>,
    touch: bool,
    origin: (f32, f32),
    at: (f32, f32),
    since: u32,
    phase: Phase,
    center: Option<(Item, u32)>,
    edge_armed: bool,
}
impl StartPress {
    pub(super) fn new(win: isize, slot: Slot, item: Item, all: bool, touch: bool, x: f32, y: f32, since: u32) -> Self {
        Self { win, slot, item, all, result: None, touch, origin: (x, y), at: (x, y), since, phase: Phase::Tap, center: None, edge_armed: false }
    }
    fn hold_due(&self, time: u32) -> bool {
        self.phase == Phase::Tap && hold_delay(self.since, time) == 0
    }
    // A movement may arm a scroll but only a timer may advance it. The
    // pending deadline must survive every intervening movement sample.
    fn edge_step(&mut self, at_edge: bool, timer: bool) -> bool {
        let armed = std::mem::replace(&mut self.edge_armed, at_edge);
        armed && at_edge && timer
    }
    fn source(&self) -> Command {
        match (&self.item, self.result) {
            (Item::App(id), Some(i)) => Command::SearchApp(i, id.clone()),
            _ => Command::Tile(self.item.clone(), self.all),
        }
    }
    fn motion(&mut self, x: f32, y: f32, editing: bool, selected: bool) {
        self.at = (x, y);
        let (dx, dy) = (x - self.origin.0, y - self.origin.1);
        if matches!(self.phase, Phase::Tap | Phase::Hold) && dx.hypot(dy) > if self.touch { 9. } else { 5. } {
            self.phase = if self.touch && self.phase == Phase::Tap && (!editing || !selected && dy.abs() > dx.abs()) { Phase::Pan } else { Phase::Drag };
        }
    }
    fn click(&self, time: u32) -> Option<Command> {
        if self.phase != Phase::Tap {
            return None;
        }
        Some(if hold_delay(self.since, time) == 0 { Command::Edit(Some(self.item.clone())) } else { self.source() })
    }
    fn target(&mut self, hit: Option<(Command, Rect)>, root: bool, now: u32) -> Option<Mark> {
        let prev = self.center.take();
        let (cmd, r) = hit?;
        if cmd == Command::Back && matches!(self.item, Item::App(_)) {
            return Some(Mark::Out);
        }
        let Command::Tile(x, false) = cmd else { return None };
        if x == self.item {
            return None;
        }
        let at = (self.at.0 - r.x) / r.w;
        if !(0.25..=0.75).contains(&at) || matches!(self.item, Item::Folder(_)) || !root {
            return Some(Mark::Edge(x, at > 0.5));
        }
        if matches!(x, Item::Folder(_)) {
            return Some(Mark::Group(x));
        }
        let start = prev.filter(|(v, _)| *v == x).map_or(now, |(_, t)| t);
        self.center = Some((x.clone(), start));
        Some(if now.wrapping_sub(start) >= 280 { Mark::Group(x) } else { Mark::Wait(x) })
    }
}
fn scroll_rows(first: usize, selected: usize, count: usize, capacity: usize, steps: isize) -> (usize, usize) {
    let first = crate::views::start::search_first(first, selected, count, capacity);
    let next = first.saturating_add_signed(steps).min(count.saturating_sub(capacity));
    (next, selected.clamp(next, next + capacity - 1))
}

fn pan_steps(remainder: &mut f32, dy: f32) -> isize {
    *remainder += dy;
    let steps = (*remainder / crate::views::start::ROW).trunc() as isize;
    *remainder %= crate::views::start::ROW;
    steps
}

impl App {
    pub(super) fn scroll_search(&mut self, capacity: usize, steps: isize) {
        let count = self.st.results.len().min(crate::views::start::ROWS);
        if count <= capacity || steps == 0 {
            return;
        }
        let current = (self.st.start.search_first, self.st.selected);
        let next = scroll_rows(current.0, current.1, count, capacity, steps);
        if next != current {
            self.show_focus(None);
            self.hover = None;
            self.start_generation = self.start_generation.wrapping_add(1);
            (self.st.start.search_first, self.st.selected) = next;
            self.dirty |= topic::SEARCH;
        }
    }

    pub(super) fn pan_start(&mut self, n: usize, slot: Slot, dy: f32) {
        if let Some((_, capacity)) = self.screens[n].surface(slot).and_then(|s| s.page.out.search_rows) {
            let steps = pan_steps(&mut self.st.start.search_pan, dy);
            self.scroll_search(capacity, steps);
        } else {
            let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.scroll(cx, &s.what, dy));
        }
    }

    pub(crate) fn sync_start(&mut self) {
        let pane = self.front().filter(|(n, slot)| self.screens[*n].surface(*slot).is_some_and(|s| s.what == What::Start));
        win::start_area(pane.map(|(n, slot)| {
            let s = &self.screens[n];
            let r = s.surface(slot).unwrap().rect;
            (s.input, rect(s.m.x as f32 + r.x * s.scale, s.m.y as f32 + r.y * s.scale, r.w * s.scale, r.h * s.scale))
        }));
        let (Some((n, slot)), Some(cmd)) = (pane, self.st.start.focus.take()) else { return };
        let page = &self.screens[n].surface(slot).unwrap().page;
        if let Some(place) = page.order().into_iter().find(|p| matches!(page.spot(*p).map(|s|&s.act),Some(Act::Organize(c)) if *c==cmd)) {
            self.focus_on(n, slot, place);
        }
    }
    pub(crate) fn discard_start(&mut self) {
        if self.start_contact.is_some() || matches!(self.grab, Grab::Start(_) | Grab::StartPan(..)) {
            win::capture(None);
            self.let_go();
        }
        self.start_generation = self.start_generation.wrapping_add(1);
        self.st.start = Default::default();
        self.st.drafts.remove(&Field::FolderName);
        win::start_area(None);
    }
    pub(super) fn clear_start_gesture(&mut self) {
        self.cancel(Tick::StartGesture);
        let was_dragging = self.st.start.dragging.take().is_some();
        if self.st.start.mark.take().is_some() || was_dragging {
            self.dirty |= topic::VIEW;
        }
    }
    fn start_hit(&self, n: usize, p: &StartPress) -> Option<(Command, Rect)> {
        let (x, y) = p.at;
        let s = &self.screens[n];
        let (slot, place) = s.window_hit(p.win, &self.st, x, y)?;
        if slot != p.slot {
            return None;
        }
        let (spot, r) = s.spot(slot, place?)?;
        if let Act::Organize(cmd) = &spot.act {
            cmd.live(&self.st).then(|| (cmd.clone(), r))
        } else {
            None
        }
    }
    pub(super) fn start_motion(&mut self, n: usize, h: isize, x: f32, y: f32, time: u32) {
        let Grab::Start(p) = &mut self.grab else { return };
        if p.win != h {
            return;
        }
        let dy = if p.phase == Phase::Tap { p.origin.1 } else { p.at.1 } - y;
        p.motion(x, y, self.st.start.editing(), self.st.start.selected.as_ref() == Some(&p.item));
        let slot = p.slot;
        match p.phase {
            Phase::Pan => {
                self.cancel(Tick::StartGesture);
                self.pan_start(n, slot, dy);
            }
            Phase::Drag => self.start_tick_at(time, false),
            _ => (),
        }
    }
    pub(super) fn catch_up_hold(&mut self, h: isize, time: u32) {
        // Queued pointer messages are drained before timers. Check the last
        // in-slop position before a delayed move could turn a hold into a pan.
        if matches!(&self.grab, Grab::Start(p) if p.win == h && p.hold_due(time)) {
            self.start_tick_at(time, false);
        }
    }
    pub(crate) fn start_tick(&mut self) {
        self.start_tick_at(win::input_time(), true);
    }
    fn start_tick_at(&mut self, time: u32, timer: bool) {
        let Grab::Start(p) = &self.grab else { return };
        let Some(n) = self.index(p.win) else { return };
        if self.panel() != Some(&What::Start) || self.shown.menu.is_some() {
            return;
        }
        let hit = self.start_hit(n, p);
        let Grab::Start(p) = &mut self.grab else { return };
        if p.phase == Phase::Tap {
            if hit.as_ref().is_some_and(|(c, _)| *c == p.source()) {
                p.phase = Phase::Hold;
                let x = p.item.clone();
                self.start_command(Command::Edit(Some(x)));
            }
        } else if p.phase == Phase::Drag {
            if self.st.start.dragging.is_none() {
                self.st.start.dragging = Some(p.item.clone());
                self.dirty |= topic::VIEW;
            }
            let mark = p.target(hit, self.st.start.inside.is_none(), time);
            let slot = p.slot;
            let (x, y) = p.at;
            let scroll = self.screens[n].surface(slot).and_then(|s| {
                let (x, y) = s.local(x, y)?;
                let (area, _) = s.page.out.body?;
                if !area.contains(x, y) {
                    return None;
                }
                if y < area.y + 18. {
                    Some(-14.)
                } else if y > area.bottom() - 18. {
                    Some(14.)
                } else {
                    None
                }
            });
            let armed = p.edge_armed;
            let step = p.edge_step(scroll.is_some(), timer);
            if let Some(by) = scroll {
                if step {
                    let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| s.page.scroll(cx, &s.what, by));
                }
                if !armed || step {
                    self.later(Tick::StartGesture, 40);
                }
            } else if matches!(mark, Some(Mark::Wait(_))) {
                self.later(Tick::StartGesture, 30);
            } else {
                self.cancel(Tick::StartGesture);
            }
            if self.st.start.mark != mark {
                self.st.start.mark = mark;
                self.dirty |= topic::VIEW;
            }
        }
    }
    pub(super) fn start_release(&mut self, n: usize, mut p: StartPress, x: f32, y: f32, time: u32) {
        if self.panel() != Some(&What::Start) || self.shown.menu.is_some() {
            return;
        }
        let dy = if p.phase == Phase::Tap { p.origin.1 } else { p.at.1 } - y;
        p.motion(x, y, self.st.start.editing(), self.st.start.selected.as_ref() == Some(&p.item));
        if p.phase == Phase::Pan {
            self.pan_start(n, p.slot, dy);
            return;
        }
        let hit = self.start_hit(n, &p);
        match p.phase {
            Phase::Tap if hit.as_ref().is_some_and(|(c, _)| *c == p.source()) => {
                if let Some(cmd) = p.click(time) {
                    self.start_command(cmd)
                }
            }
            Phase::Drag => {
                let parent = self.st.start.inside.clone();
                let cmd = match p.target(hit, parent.is_none(), time) {
                    Some(Mark::Edge(x, after)) => Command::Place(parent, Some(x), after),
                    Some(Mark::Group(Item::Folder(n))) => Command::Place(Some(n), None, false),
                    Some(Mark::Group(x)) => Command::New(Some(x)),
                    Some(Mark::Out) => Command::Out,
                    _ => return,
                };
                self.st.start.begin(crate::organize::Editor::model(&self.st), Some(p.item));
                self.start_command(cmd);
            }
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn contact(touch: bool) -> StartPress {
        StartPress::new(1, Slot::Sheet, Item::App("A".into()), false, touch, 10., 10., 0)
    }
    fn target(item: Item) -> Option<(Command, Rect)> {
        Some((Command::Tile(item, false), rect(100., 0., 100., 80.)))
    }
    #[test]
    fn movement_frequency_does_not_drive_or_cancel_edge_steps() {
        for samples in [1, 10, 1000] {
            let mut p = contact(true);
            for _ in 0..3 {
                for _ in 0..samples {
                    assert!(!p.edge_step(true, false));
                }
                assert!(p.edge_step(true, true));
            }
            assert!(!p.edge_step(false, false));
            assert!(!p.edge_step(true, true)); // stale dwell tick only arms
        }
    }
    #[test]
    fn expired_touch_hold_precedes_pan_classification() {
        for (elapsed, expected) in [(449, Phase::Pan), (450, Phase::Drag), (2000, Phase::Drag)] {
            let mut p = contact(true);
            if p.hold_due(elapsed) { p.phase = Phase::Hold; }
            p.motion(10., 50., false, false);
            assert_eq!(p.phase, expected);
            assert!(!p.hold_due(3000));
            assert_eq!(p.click(3000), None);
        }
    }
    #[test]
    fn delayed_batch_and_clock_wrap_preserve_hold_and_swipe() {
        let mut p = contact(true);
        p.since = u32::MAX - 99;
        p.result = Some(3);
        assert_eq!(hold_delay(p.since, 300), 50);
        assert_eq!(p.click(349), Some(p.source()));
        assert_eq!(p.click(350), Some(Command::Edit(Some(p.item.clone()))));
        p.motion(10., 90., false, false);
        p.motion(10., 10., false, false);
        assert_eq!(p.click(349), None);
    }
    #[test]
    fn center_exit_and_reentry_in_one_batch_restart_dwell() {
        let mut p = contact(false);
        let b = Item::App("B".into());
        for (x, time, mark) in [(150., 10, Mark::Wait(b.clone())), (110., 275, Mark::Edge(b.clone(), false)),
            (150., 280, Mark::Wait(b.clone())), (150., 290, Mark::Wait(b.clone())), (150., 560, Mark::Group(b.clone()))] {
            p.motion(x, 25., false, false);
            assert_eq!(p.target(target(b.clone()), true, time), Some(mark));
        }
    }
    #[test]
    fn search_scroll_clamps_and_keyboard_wrap_stays_visible() {
        let mut dy = 0.;
        assert_eq!(pan_steps(&mut dy, 24.), 0);
        assert_eq!(pan_steps(&mut dy, 27.), 1);
        assert_eq!(pan_steps(&mut dy, -101.), -2);
        assert_eq!(scroll_rows(0, 0, 7, 3, 1), (1, 1));
        assert_eq!(scroll_rows(1, 1, 7, 3, 9), (4, 4));
        assert_eq!(scroll_rows(4, 6, 7, 3, -9), (0, 2));
        for capacity in 1..=7 {
            for selected in 0..7 {
                for first in 0..7 {
                    let offset = crate::views::start::search_first(first, selected, 7, capacity);
                    assert!((offset..offset + capacity).contains(&selected));
                    assert!(offset + capacity <= 7);
                }
            }
        }
    }
    #[test]
    fn release_at_hold_threshold_selects_and_never_activates_even_if_timer_is_late() {
        let mut p = contact(false);
        assert_eq!(p.click(449), Some(Command::Tile(p.item.clone(), false)));
        assert_eq!(p.click(450), Some(Command::Edit(Some(p.item.clone()))));
        for phase in [Phase::Pan, Phase::Drag, Phase::Hold] {
            p.phase = phase;
            assert_eq!(p.click(500), None);
        }
    }
    #[test]
    fn search_release_guard_survives_late_timer_and_held_release() {
        let mut p = contact(false);
        p.result = Some(2);
        assert_eq!(p.click(449), Some(Command::SearchApp(2, "A".into())));
        assert_eq!(p.click(450), Some(Command::Edit(Some(p.item.clone()))));
        p.phase = Phase::Hold;
        assert_eq!(p.click(600), None);
    }
    #[test]
    fn touch_needs_hold_or_edit_before_horizontal_or_diagonal_drag() {
        for (x, y) in [(45., 10.), (45., 28.), (45., 45.), (12., 60.)] {
            let mut p = contact(true);
            p.motion(x, y, false, false);
            assert_eq!(p.phase, Phase::Pan);
            assert_eq!(p.click(600), None);
            p.motion(10., 10., true, true);
            assert_eq!(p.phase, Phase::Pan);
            let mut held = contact(true);
            held.phase = Phase::Hold;
            held.motion(x, y, true, false);
            assert_eq!(held.phase, Phase::Drag);
            let mut selected = contact(true);
            selected.motion(x, y, true, true);
            assert_eq!(selected.phase, Phase::Drag);
        }
        let mut edit = contact(true);
        edit.motion(35., 12., true, false);
        assert_eq!(edit.phase, Phase::Drag);
        let mut pan = contact(true);
        pan.motion(11., 45., true, false);
        assert_eq!(pan.phase, Phase::Pan);
    }
    #[test]
    fn touch_pan_never_becomes_a_tap_or_drop_and_hold_never_becomes_a_launch() {
        let mut p = contact(true);
        p.motion(10., 21., false, false);
        assert_eq!(p.phase, Phase::Pan);
        p.motion(10., 10., false, true);
        assert_eq!(p.phase, Phase::Pan);
        let mut p = contact(true);
        p.phase = Phase::Hold;
        p.motion(11., 11., false, true);
        assert_eq!(p.phase, Phase::Hold);
        p.motion(11., 40., false, true);
        assert_eq!(p.phase, Phase::Drag);
        p.motion(10., 10., false, true);
        assert_eq!(p.phase, Phase::Drag);
    }
    #[test]
    fn edges_reorder_center_requires_an_uninterrupted_dwell() {
        let mut p = contact(false);
        let b = Item::App("B".into());
        let t = 1000u32;
        p.motion(105., 25., false, false);
        assert_eq!(p.phase, Phase::Drag);
        assert_eq!(p.target(target(b.clone()), true, t), Some(Mark::Edge(b.clone(), false)));
        p.motion(150., 25., false, false);
        assert_eq!(p.target(target(b.clone()), true, t), Some(Mark::Wait(b.clone())));
        assert_eq!(p.target(target(b.clone()), true, t + 279), Some(Mark::Wait(b.clone())));
        assert_eq!(p.target(target(b.clone()), true, t + 280), Some(Mark::Group(b.clone())));
        assert_eq!(p.target(None, true, t), None);
        assert_eq!(p.target(target(b.clone()), true, t + 2000), Some(Mark::Wait(b.clone())));
        assert_eq!(p.target(target(b.clone()), false, t), Some(Mark::Edge(b.clone(), false)));
        p.motion(186., 25., false, false);
        assert_eq!(p.target(target(b.clone()), false, t), Some(Mark::Edge(b, true)));
    }
    #[test]
    fn pinned_back_target_moves_out_and_folder_tiles_cannot_nest() {
        let mut p = contact(false);
        let f = Item::Folder("Tools".into());
        p.motion(145., 25., false, false);
        assert_eq!(p.target(target(f.clone()), true, 1000u32), Some(Mark::Group(f.clone())));
        assert_eq!(p.target(Some((Command::Back, rect(0., 0., 100., 40.))), false, 1000u32), Some(Mark::Out));
        p.item = Item::Folder("Games".into());
        assert_eq!(p.target(target(f.clone()), true, 1000u32), Some(Mark::Edge(f, false)));
    }
}
