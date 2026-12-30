//! A short-lived, passive presentation of already permitted Windows notifications.
//! Keep only IDs here. The listener snapshot owns text, and Home owns actions.
use crate::ui::{g, Ui};
use smooth_core::{rect, Rect};
use smooth_platform::notify::Note;
use std::time::{Duration, Instant};

pub const HEIGHT: f32 = 96.;
pub const COMPACT: f32 = 58.;
pub const WIDTH: f32 = 384.;

#[derive(Default)]
pub struct Queue {
    pub monitor: isize,
    entries: Vec<Entry>,
    last_sound: Option<Instant>,
    pub sound_failed: bool,
}

struct Entry {
    id: u32,
    deadline: Instant,
    shown: bool,
    batch: Instant,
    announced: bool,
}

impl Queue {
    pub fn clear(&mut self) {
        self.entries.clear();
    }
    pub fn active(&self) -> bool {
        !self.entries.is_empty()
    }
    pub fn next(&self) -> Option<Instant> {
        self.entries.iter().map(|e| e.deadline).min()
    }
    pub fn retain(&mut self, notes: &[Note], muted: &[String], now: Instant) {
        self.entries.retain(|e| e.deadline > now && notes.iter().any(|n| n.id == e.id && !muted.contains(&n.aumid)));
    }
    pub fn push(&mut self, monitor: isize, id: u32, now: Instant) {
        if self.entries.iter().any(|e| e.id == id) {
            return;
        }
        if !self.active() {
            self.monitor = monitor;
        }
        self.entries.insert(0, Entry { id, deadline: now + Duration::from_secs(30), shown: false, batch: now, announced: false });
        self.entries.truncate(12);
    }
    pub fn ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.entries.iter().map(|e| e.id)
    }
    // A renderer-confirmed batch earns one chime and one lifetime. A reposition never does.
    pub fn presented(&mut self, ids: &[u32], now: Instant, seconds: u32, sound: bool) -> bool {
        let mut batches = vec![];
        for e in &mut self.entries {
            if !e.shown && ids.contains(&e.id) {
                e.shown = true;
                e.deadline = now + Duration::from_secs(seconds.clamp(4, 20) as u64);
                if !e.announced {
                    batches.push(e.batch);
                }
            }
        }
        for e in &mut self.entries {
            e.announced |= batches.contains(&e.batch);
        }
        if !batches.is_empty() && sound && self.last_sound.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(2)) {
            self.last_sound = Some(now);
            return true;
        }
        false
    }
}

// Coordinates are logical pixels on this monitor only. Include fading surfaces.
pub fn slots(work: Rect, obstacles: impl IntoIterator<Item = Rect>, count: usize) -> Vec<Rect> {
    let width = WIDTH.min(work.w - 24.);
    if width < 240. || count == 0 {
        return vec![];
    }
    let right = work.right() - 12.;
    let left = right - width;
    let mut bottom = work.bottom() - 12.;
    for r in obstacles {
        if r.x < right + 8. && r.right() > left - 8. && r.bottom() > work.y && r.y < work.bottom() {
            bottom = bottom.min(r.y - 12.);
        }
    }
    let mut out = vec![];
    for _ in 0..count.min(3) {
        let room = bottom - work.y - 12.;
        let height = if room >= HEIGHT {
            HEIGHT
        } else if out.is_empty() && room >= COMPACT {
            COMPACT
        } else {
            break;
        };
        out.push(rect(left, bottom - height, width, height));
        bottom -= height + 8.;
    }
    out
}

pub fn draw(ui: &mut Ui, id: u32, extra: usize, compact: bool) {
    let Some(n) = ui.st.notes.iter().find(|n| n.id == id) else { return };
    let a = ui.p.area();
    let x = 62.;
    let w = a.w - x - 16.;
    let icon = rect(14., if compact { 11. } else { 16. }, 36., 36.);
    ui.p.fill(icon, 12., ui.c.accent.alpha(0.20));
    ui.p.icon(g::BELL, icon, 18., ui.c.accent);
    let name = if n.app.is_empty() { "Notification" } else { &n.app };
    let badge = if extra == 0 { 0. } else { 64. };
    ui.text(name, rect(x, 8., w - badge, 20.), 12., 500, ui.c.dim);
    if extra > 0 {
        ui.right(&format!("+{extra} more"), rect(x + w - badge, 8., badge, 20.), 12., 600, ui.c.text);
    }
    let details = ui.st.cfg.alerts.banner_text;
    let title = if !details {
        "New notification"
    } else if n.title.is_empty() {
        &n.body
    } else {
        &n.title
    };
    ui.text(title, rect(x, 27., w, 22.), 14., 600, ui.c.text);
    if !compact {
        let body = if !details {
            "Open Notification Center to read it."
        } else if n.title.is_empty() {
            ""
        } else {
            &n.body
        };
        ui.para(body, rect(x, 51., w, 35.), 13., ui.c.dim);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_and_closing_flyouts_reflow_without_hiding_controls() {
        let work = rect(20., 40., 1100., 760.);
        let quick = rect(724., 500., 384., 280.);
        let menu = rect(650., 370., 240., 140.);
        let other = rect(30., 55., 300., 450.);
        for (blocked, expected) in [(vec![quick, menu, other], 358.), (vec![quick, other], 488.), (vec![other], 788.)] {
            let stack = slots(work, blocked, 5);
            assert_eq!(stack[0].bottom(), expected);
            assert!(stack.iter().all(|r| r.right() == 1108. && r.y >= 52.));
            assert!(stack.windows(2).all(|p| p[0].y >= p[1].bottom() + 8.));
            assert_eq!(stack.len(), 3);
        }
    }
    #[test]
    fn small_work_area_compacts_or_waits() {
        let work = rect(0., 0., 300., 360.);
        assert_eq!(slots(work, [rect(0., 96., 300., 250.)], 3), vec![rect(12., 26., 276., 58.)]);
        assert!(slots(work, [rect(0., 79., 300., 250.)], 1).is_empty());
        assert!(slots(rect(0., 0., 220., 500.), [], 1).is_empty());
        assert!(slots(work, [], 0).is_empty());
    }
    #[test]
    fn queued_items_expire_and_only_chime_after_first_presentation() {
        let now = Instant::now();
        let mut q = Queue::default();
        q.push(1, 11, now);
        q.push(2, 11, now);
        q.push(2, 12, now);
        assert_eq!(q.monitor, 1);
        assert_eq!(q.ids().collect::<Vec<_>>(), [12, 11]);
        assert!(!q.presented(&[], now, 6, true));
        assert_eq!(q.next(), Some(now + Duration::from_secs(30)));
        let opened = now + Duration::from_secs(4);
        assert!(q.presented(&[12, 11], opened, 6, true));
        assert!(!q.presented(&[11], opened + Duration::from_secs(3), 6, true));
        assert_eq!(q.next(), Some(opened + Duration::from_secs(6)));
        q.clear();
        assert!(!q.active());
    }
    #[test]
    fn overflow_and_reflow_do_not_replay_a_batch() {
        let mut q = Queue::default();
        let now = Instant::now();
        q.push(1, 1, now);
        q.push(1, 2, now);
        assert!(q.presented(&[2], now, 6, true));
        assert!(!q.presented(&[1], now + Duration::from_secs(6), 6, true));
    }
    #[test]
    fn dismiss_mute_and_timeout_drop_pending_ids() {
        let mut q = Queue::default();
        let now = Instant::now();
        let n = Note { id: 1, app: "Mail".into(), aumid: "m".into(), title: String::new(), body: String::new(), at: 0, face: None, link: None };
        for id in 1..=15 {
            q.push(3, id, now);
        }
        assert_eq!(q.ids().count(), 12);
        q.retain(&[], &[], now);
        assert!(!q.active());
        q.push(3, 1, now);
        q.retain(std::slice::from_ref(&n), &["m".into()], now);
        assert!(!q.active());
        q.push(3, 1, now);
        q.retain(&[n], &[], now + Duration::from_secs(30));
        assert!(!q.active());
    }
    #[test]
    fn older_settings_leave_all_new_options_off() {
        let mut cfg: smooth_core::config::Alerts = serde_json::from_str(r#"{"in_pill":false,"seconds":10}"#).unwrap();
        assert!(!cfg.banners && !cfg.chime && !cfg.banner_text);
        cfg.banners = true;
        assert_eq!(cfg.seconds, 10);
        let cfg = smooth_core::config::Config { alerts: cfg, ..Default::default() };
        assert!(cfg.reads_notifications());
    }
}
