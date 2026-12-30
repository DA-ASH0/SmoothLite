//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 384.0;
const PAD: f32 = 16.0;
const TRAY_COLS: usize = 8;

fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

fn registered(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, t)| !t.of_windows()).map(|(i, _)| i).collect()
}
fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        st.tray[i].pin_key.strip_prefix("app:").and_then(|key| key.rsplit_once(':')).map(|(name, _)| name.to_string()).unwrap_or_else(|| tr("App in the background").to_string())
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn pinned(cfg: &smooth_core::config::Config, key: &String) -> bool {
    cfg.bar.tray_pins.contains(key) || cfg.look.auto_tray && !cfg.look.hidden_tray.contains(key) && !cfg.look.notify_pins.contains(key)
}
pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| {
        let on = pinned(cfg, &key);
        cfg.bar.tray_pins.retain(|k| k != &key);
        cfg.look.hidden_tray.retain(|k| k != &key);
        cfg.look.notify_pins.retain(|k| k != &key);
        if on {
            cfg.look.hidden_tray.push(key.clone())
        } else {
            pin_visible(cfg, &key)
        }
    }))
}
fn rows(n: usize, cols: usize, h: f32) -> f32 {
    if n == 0 {
        0.
    } else {
        n.div_ceil(cols) as f32 * (h + 8.) + 4.
    }
}
fn bg_icons(st: &State) -> Vec<usize> {
    if st.cfg.look.hide_background {
        vec![]
    } else {
        tray(st)
    }
}
fn grid(n: usize) -> (usize, usize) {
    let cols = n.clamp(1, 5);
    (cols, n.div_ceil(cols).max(1))
}
pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(if q.w > 40. { 20. } else { 16. }, if q.w > 40. { 20. } else { 16. }));
}
fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Audio(bool),
    Devices(usize, Option<usize>),
    Brightness,
    Shortcuts,
    Background(usize),
    Microphone,
    Footer(bool),
}

impl Row {
    fn height(self) -> f32 {
        match self {
            Self::Audio(true) => 88.,
            Self::Audio(false) | Self::Brightness => 44.,
            Self::Devices(..) => 56.,
            Self::Shortcuts => 40.,
            Self::Background(n) => 32. + n as f32 * 42.,
            Self::Footer(_) | Self::Microphone => 36.,
        }
    }
}

// One plan drives both measurement and paint. Keep custom device order and
// visibility. Master volume and mixer remain available even with Sound hidden.
fn controls(st: &State, ctx: Ctx) -> Vec<Row> {
    let mut devices = Vec::new();
    for &id in &st.cfg.look.wide {
        if id < 4 && !devices.contains(&id) {
            devices.push(id);
        }
    }
    let footer_power = devices.last() == Some(&3);
    if footer_power {
        devices.pop();
    }
    let mut plan = vec![];
    if !devices.contains(&2) {
        plan.push(Row::Audio(false));
    }
    let mut it = devices.into_iter().peekable();
    while let Some(id) = it.next() {
        plan.push(if id == 2 { Row::Audio(true) } else { Row::Devices(id, it.next_if(|next| *next != 2)) });
    }
    if !st.cfg.look.hide_brightness && brightness(st, ctx).is_some() {
        plan.push(Row::Brightness);
    }
    plan.push(Row::Shortcuts);
    let background = bg_icons(st).len().div_ceil(TRAY_COLS);
    if background > 0 {
        plan.push(Row::Background(background));
    }
    if st.battery.is_none() && !st.in_use.microphone.is_empty() {
        plan.push(Row::Microphone);
    }
    plan.push(Row::Footer(footer_power));
    plan
}

fn control_height(plan: &[Row]) -> f32 {
    plan.iter().map(|r| r.height()).sum::<f32>() + plan.len().saturating_sub(1) as f32 * 8.
}

fn shortcut_height(st: &State) -> f32 {
    rows(st.cfg.look.tiles.len(), 4, 66.) + 38.
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Calendar => return super::home::calendar_size(st),
        Quick::Main if st.mixer => {
            let fixed = PAD * 2. + Row::Audio(st.cfg.look.wide.contains(&2)).height() + APPS_HEADING;
            // Keep the master controls fixed and scroll only whole session rows.
            let room = ctx.h - crate::layout::strip(st) - 20. - fixed;
            let visible = (room / SESSION_ROW).floor().clamp(1., 8.);
            fixed + session_height(st).min(visible * SESSION_ROW)
        }
        Quick::Main => PAD * 2. + control_height(&controls(st, ctx)),
        Quick::Shortcuts => PAD * 2. + 48. + shortcut_height(st),
        Quick::Wifi | Quick::Bluetooth => 440.,
        Quick::Overflow => {
            let n = super::bar::split_tray(st, ctx).1.len();
            let (cols, lines) = grid(n);
            return (if n == 0 { 186. } else { cols as f32 * 50. + 12. }, (lines.min(8) as f32 * 50. + 12.).min(ctx.h - 24.));
        }
        Quick::Tray => {
            let extra = if st.cfg.look.dock == smooth_core::config::Dock::Quiet { 46. } else { 0. };
            (PAD * 2.0 + 48.0 + 104. + extra + registered(st).len().max(1) as f32 * 46.0).min(620.0)
        }
        Quick::Sound => (PAD * 2.0 + 48.0 + 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)).min(620.0),
        Quick::Power => PAD * 2.0 + 48.0 + if st.battery.is_some() { 76.0 } else { 0.0 } + if st.mode.is_some() { 28.0 + 40.0 + 12.0 } else { 0.0 } + 28.0 + st.plans.len() as f32 * 42.0 + 44.0,
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main if ui.st.mixer => {
            let mut a = a;
            let output = ui.st.cfg.look.wide.contains(&2);
            audio(ui, a.cut_top(Row::Audio(output).height()), output);
            let heading = a.cut_top(APPS_HEADING).inset(4., 0.);
            let mut label = tr("Apps").to_owned();
            if session_height(ui.st) > a.h {
                label = format!("{label} ({})", ui.st.sound.sessions.len());
            }
            ui.text(&label, heading, 12.5, 600, ui.c.dim);
            ui.out.body = Some((a, session_height(ui.st)));
        }
        Quick::Main => {
            let plan = controls(ui.st, ui.ctx);
            let h = control_height(&plan);
            if h > a.h {
                ui.out.body = Some((a, h));
            } else {
                main(ui, a, &plan);
            }
        }
        Quick::Shortcuts => {
            let mut a = a;
            head(ui, &mut a, tr("Shortcuts"), None);
            ui.out.body = Some((a, shortcut_height(ui.st)));
        }
        Quick::Calendar => super::home::clock_calendar(ui),
        Quick::Overflow => {
            let a = ui.p.area().inset(6., 6.);
            let n = super::bar::split_tray(ui.st, ui.ctx).1.len();
            if n == 0 {
                ui.center("No hidden icons", a, 13., 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, grid(n).1 as f32 * 50.));
            }
        }
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None);
            if ui.st.cfg.look.dock == smooth_core::config::Dock::Quiet {
                ui.text("Quiet keeps pins and alerts behind the arrow.", a.cut_top(23.), 12., 600, ui.c.text);
                ui.text("Switch to Split dock or Balanced to show them.", a.cut_top(23.), 12., 400, ui.c.dim);
            }
            let n = registered(ui.st).len();
            let mut tools = a.cut_top(40.);
            ui.button(tools.cut_left(148.).inset(2., 2.), Some(g::REFRESH), "Refresh icons", Kind::Normal, Act::RefreshTray);
            ui.button(tools.inset(2., 2.), None, "Windows tray settings", Kind::Quiet, Act::Url("ms-settings:taskbar".into()));
            let label = format!("{} registered  ·  {} usable  ·  Tray icons only", n, tray(ui.st).len());
            ui.text(&label, a.cut_top(34.), 12., 400, ui.c.dim);
            let cloud = ui.st.tray.iter().filter(|t| !t.of_windows()).find(|t| {
                t.tip.to_ascii_lowercase().contains("icloud")
                    || t.pin_key.starts_with("app:icloud")
                    || ui.st.icloud_pids.as_ref().is_some_and(|ids| !ids.is_empty() && ids.contains(&smooth_platform::tray::owner_pid(t)))
            });
            let note = match cloud {
                Some(t) if t.hidden => "iCloud hid its own icon",
                Some(t) if t.image.is_none() => "iCloud registered without an icon image",
                Some(_) => "iCloud icon available below",
                None if ui.st.icloud_pids.as_ref().is_some_and(|ids| !ids.is_empty()) => "iCloud process detected · No matching tray icon",
                _ => "Only apps that register icons can appear here",
            };
            ui.text(note, a.cut_top(30.), 12., 400, ui.c.dim);
            if n == 0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, n as f32 * 46.0));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            let st = ui.st;
            ui.out.body = Some((a, 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)));
        }
        Quick::Power => power(ui, a),
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Main)));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

fn small(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    let lit = on == Some(true);
    ui.p.fill(r, 15.0, if lit { c.accent } else { c.card });
    ui.p.icon(glyph, rect(r.x, r.y + 9.0, r.w, 24.0), 17.0, if lit { c.on_accent } else { c.text });
    ui.center(label, rect(r.x + 3.0, r.bottom() - 25.0, r.w - 6.0, 16.0), 10.8, 400, if lit { c.on_accent } else { c.dim });
    let s = ui.spot(r, label, 15.0, act);
    if let Some(v) = on {
        s.role = Role::Toggle(v);
    }
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

fn device(ui: &mut Ui, mut r: Rect, id: usize) {
    let (st, c) = (ui.st, ui.c);
    let n = &st.net;
    let more = |q| Act::Open(What::Quick(q));
    let (glyph, title, sub, switch, open) = match id {
        0 => {
            let name = if n.name.is_empty() { tr("Not connected") } else { &n.name };
            match n.wifi {
                Some(on) if n.wireless || n.name.is_empty() => (if on { net_glyph(st) } else { g::WIFI[0] }, "Wi-Fi", if on { name } else { tr("Off") }, Some((on, Act::Wifi(!on))), more(Quick::Wifi)),
                wifi => (net_glyph(st), tr("Network"), name, None, if wifi.is_some() { more(Quick::Wifi) } else { Act::Url("ms-settings:network".into()) }),
            }
        }
        1 => {
            let on = n.bluetooth.unwrap_or(false);
            let name = match n.devices.iter().find(|d| d.connected) {
                _ if n.bluetooth.is_none() => tr("Not available"),
                _ if !on => tr("Off"),
                Some(d) => &d.name,
                None => tr("On"),
            };
            (g::BLUETOOTH, "Bluetooth", name, n.bluetooth.map(|b| (b, Act::Bluetooth(!b))), if n.bluetooth.is_some() { more(Quick::Bluetooth) } else { Act::Url("ms-settings:bluetooth".into()) })
        }
        _ => (power_icon(st), tr("Power"), plan_name(st), None, more(Quick::Power)),
    };
    ui.p.fill(r, 16., c.card);
    let label = format!("{title}: {sub}");
    let whole = r;
    let icon = r.cut_left(48.);
    let circle = icon.center(36., 36.);
    let target = if let Some((on, act)) = switch {
        ui.p.fill(circle, 18., if on { c.accent } else { c.track });
        ui.p.icon(glyph, circle, 17., if on { c.on_accent } else { c.text });
        ui.spot(icon, &label, 16., act).role = Role::Toggle(on);
        r
    } else {
        ui.p.icon(glyph, circle, 17., c.text);
        whole
    };
    let s = ui.spot(target, &format!("{title}: {}", tr("more")), 14., open);
    s.detail = sub.into();
    s.tip = Some(label);
    ui.p.icon(g::RIGHT, r.cut_right(24.), 11., c.dim);
    ui.text(title, rect(r.x, r.cy() - 18., r.w, 18.), 13., 600, c.text);
    ui.text(sub, rect(r.x, r.cy() + 1., r.w, 16.), 11.5, 400, c.dim);
}

fn power_icon(st: &State) -> char {
    if st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency) {
        g::LEAF
    } else {
        g::SPEED
    }
}

fn plan_name(st: &State) -> &str {
    st.mode.map(mode_name).or(st.plans.iter().find(|p| p.active).map(|p| p.name.as_str())).unwrap_or(tr("Power"))
}

fn level(ui: &mut Ui, mut r: Rect, value: f32, label: &str, slide: Slide) {
    let v = value.clamp(0., 1.);
    ui.right(&percent(v), r.cut_right(46.), 12., 600, ui.c.text);
    // Match input::slide's thumb-centre mapping on full-height sliders.
    let line = r.inset(r.h / 2., 0.);
    let track = rect(line.x, line.cy() - 3., line.w, 6.);
    ui.p.fill(track, 3., ui.c.track);
    ui.p.fill(rect(track.x, track.y, (track.w * v).max(6.), 6.), 3., ui.c.accent);
    ui.p.circle(line.x + line.w * v, line.cy(), 7., ui.c.accent.mix(ui.c.text, 0.35));
    let s = ui.spot(r, label, 0., Act::Slide(slide));
    s.role = Role::Slider;
    s.glow = None;
    s.value = v;
}

fn audio(ui: &mut Ui, mut r: Rect, output: bool) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 16., c.card);
    r = r.inset(6., 4.);
    let mut top = if output { r.cut_top(40.) } else { r };
    let mixer = tr("Volume mixer");
    let width = if output { (ui.p.measure(mixer, 12.5, 600) + 46.).min(158.) } else { 36. };
    let mix = top.cut_right(width).center(width, 34.);
    if output {
        top.cut_right(6.);
        let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
        let name = out.map_or(if st.sound.device.is_empty() { tr("No output") } else { tr("Sound") }, |d| &d.name);
        let s = ui.spot(top, &format!("{}: {name}", tr("Sound")), 12., Act::Open(What::Quick(Quick::Sound)));
        s.tip = Some(name.into());
        ui.p.icon(if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER }, top.cut_left(36.), 17., c.text);
        ui.p.icon(g::RIGHT, top.cut_right(24.), 11., c.dim);
        ui.text(name, top, 13., 600, c.text);
    } else {
        r.cut_right(40.);
        master_volume(ui, r);
    }
    ui.p.fill(mix, 11., c.accent.alpha(0.14));
    let mut text = mix;
    ui.p.icon(if st.mixer { g::UP } else { '\u{E9E9}' }, text.cut_left(36.), 16., c.accent);
    if output {
        ui.text(mixer, text, 12.5, 600, c.text);
    }
    let toggle = ui.spot(mix, mixer, 11., Act::Mixer);
    toggle.role = Role::Toggle(st.mixer);
    toggle.tip = Some(mixer.into());
    if output {
        master_volume(ui, r);
    }
}

fn master_volume(ui: &mut Ui, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.device.is_empty() {
        ui.p.icon(g::MUTE, r.cut_left(36.), 15., c.faint);
        ui.text(tr("Not available"), r.inset(6., 0.), 12., 400, c.dim);
        return;
    }
    let mute = ui.icon_button(r.cut_left(36.), volume_glyph(st), tr("Mute"), Act::Mute);
    mute.role = Role::Toggle(st.sound.muted);
    mute.tip = Some(tr(if st.sound.muted { "Unmute" } else { "Mute" }).into());
    r.cut_right(6.);
    level(ui, r, if st.sound.muted { 0. } else { st.sound.volume }, tr("Volume"), Slide::Volume);
}

fn main(ui: &mut Ui, mut a: Rect, plan: &[Row]) {
    for &row in plan {
        let r = a.cut_top(row.height());
        match row {
            Row::Audio(output) => audio(ui, r, output),
            Row::Devices(first, Some(second)) => {
                let cells = r.columns(2, 8.);
                device(ui, cells[0], first);
                device(ui, cells[1], second);
            }
            Row::Devices(id, None) => device(ui, r, id),
            Row::Brightness => {
                if let Some(s) = brightness(ui.st, ui.ctx) {
                    ui.p.fill(r, 16., ui.c.card);
                    let mut line = r.inset(6., 4.);
                    ui.p.icon(g::SUN, line.cut_left(36.), 17., ui.c.text);
                    line.cut_right(6.);
                    level(ui, line, s.level, tr("Brightness"), Slide::Brightness(s.monitor));
                }
            }
            Row::Shortcuts => {
                ui.p.fill(r, 13., ui.c.card);
                let mut line = r;
                ui.p.icon(g::APPS, line.cut_left(48.), 16., ui.c.text);
                ui.p.icon(g::RIGHT, line.cut_right(36.), 11., ui.c.dim);
                ui.text(tr("Shortcuts"), line, 13., 600, ui.c.text);
                ui.spot(r, tr("Shortcuts"), 13., Act::Open(What::Quick(Quick::Shortcuts)));
            }
            Row::Background(_) => background(ui, r),
            Row::Microphone => {
                if let Some(app) = ui.st.in_use.microphone.first() {
                    let label = tr("{} is listening").replace("{}", &ui.st.app_name(app));
                    let mut line = r;
                    ui.p.icon(g::MIC, line.cut_left(36.), 15., ui.c.warn);
                    ui.p.icon(g::RIGHT, line.cut_right(36.), 11., ui.c.dim);
                    ui.text(&label, line, 12.5, 400, ui.c.text);
                    ui.spot(r, &label, 12., Act::Url("ms-settings:privacy-microphone".into())).tip = Some(label.clone());
                }
            }
            Row::Footer(power) => footer(ui, r, power),
        }
        a.cut_top(8.);
    }
}

fn background(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let icons = bg_icons(st);
    if !icons.is_empty() {
        let mut heading = a.cut_top(28.0).inset(4.0, 0.0);
        let label = tr("Pin icons");
        let width = ui.p.measure(label, 13.0, 600) + 40.0;
        ui.button(heading.cut_right(width), Some(g::PIN), label, Kind::Normal, Act::Open(What::Quick(Quick::Tray)));
        ui.text(tr("In the background"), heading, 12.5, 600, c.dim);
        for row in icons.chunks(TRAY_COLS) {
            for (i, r) in row.iter().zip(a.cut_top(42.0).columns(TRAY_COLS, 0.0)) {
                tray_icon(ui, *i, r.center(38.0, 38.0));
            }
        }
    }
}

fn footer(ui: &mut Ui, mut foot: Rect, power: bool) {
    let (st, c) = (ui.st, ui.c);
    let shutdown = foot.cut_right(36.);
    let settings = foot.cut_right(36.);
    let lock = foot.cut_right(36.);
    if power {
        let s = ui.spot(foot, &format!("{}: {}", tr("Power"), plan_name(st)), 12., Act::Open(What::Quick(Quick::Power)));
        s.tip = Some(plan_name(st).into());
        ui.p.icon(g::RIGHT, foot.cut_right(24.), 11., c.dim);
    }
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(28.), 18., c.text);
        let left = b.minutes.map_or(String::new(), |m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60)));
        ui.text(&(smooth_core::i18n::percent(b.percent) + &left), foot, 12.5, 400, c.text);
    } else if power {
        ui.p.icon(power_icon(st), foot.cut_left(28.), 16., c.text);
        ui.text(plan_name(st), foot, 12.5, 400, c.text);
    }
    ui.icon_button(lock, g::LOCK, tr("Lock"), Act::Session(Session::Lock));
    ui.icon_button(settings, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    ui.icon_button(shutdown, g::POWER, &format!("{} / {}", tr("Power"), tr("Sign out")), Act::Open(What::Menu(Menu::Power)));
}

fn shortcuts(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let tiles: [(char, &str, Option<bool>, Act); 8] = [
        (g::BELL, tr("Quiet"), Some(st.cfg.alerts.do_not_disturb), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
        (g::FOCUS, tr("Focus"), Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
        (g::BRUSH, if c.dark { tr("Dark") } else { tr("Light") }, Some(c.dark), {
            let dark = c.dark;
            Act::Set(Rc::new(move |c| c.look.theme = if dark { smooth_core::config::Theme::Light } else { smooth_core::config::Theme::Dark }))
        }),
        (g::PICTURE, tr("Screenshot"), None, Act::Url("ms-screenclip:".into())),
        (g::PICKER, tr("Colour picker"), None, Act::ColorPicker),
        (g::NIGHT, tr("Night light"), None, Act::Url("ms-settings:nightlight".into())),
        (g::CAST, tr("Cast"), None, Act::Url("ms-settings-connectabledevices:devicediscovery".into())),
        (g::ACCESS, tr("Accessibility"), None, Act::Url("ms-settings:easeofaccess".into())),
    ];
    let mut it = st.cfg.look.tiles.iter().filter_map(|&i| tiles.get(i).cloned());
    for _ in 0..st.cfg.look.tiles.len().div_ceil(4) {
        for r in a.cut_top(66.0).columns(4, 8.0) {
            if let Some((gl, l, on, act)) = it.next() {
                small(ui, r, gl, l, on, act);
            }
        }
        a.cut_top(8.0);
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let mut foot = a.cut_bottom(36.0);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(8.0);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    let foot = a.cut_bottom(36.0);
    ui.button(foot, Some(g::ADD), tr("Devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(44.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), 17.0, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.text(tr("Mode"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    ui.text(tr("Plan"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    for p in &st.plans {
        let r = a.cut_top(42.0).inset(0.0, 2.0);
        choice(ui, r, &p.name, p.active, Act::Plan(p.id));
    }
    a.cut_top(8.0);
    ui.button(a.cut_top(36.0), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 12.0, if on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(14.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, 12.0, act).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Overflow => {
            let items = super::bar::split_tray(st, ui.ctx).1;
            let cols = grid(items.len()).0;
            for row in items.chunks(cols) {
                let r = a.cut_top(50.);
                for (&i, tile) in row.iter().zip(r.columns(cols, 0.)) {
                    tray_icon(ui, i, tile.inset(2., 2.));
                }
            }
        }
        Quick::Tray => {
            for i in registered(st) {
                let r = a.cut_top(46.0).inset(0.0, 2.0);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                let on = pinned(&st.cfg, &key);
                ui.p.fill(r, 13.0, c.card);
                let alert = st.cfg.look.notify_pins.contains(&key);
                let options = ["Flyout", "Pin", "Alert"]
                    .into_iter()
                    .enumerate()
                    .map(|(idx, name)| {
                        let key = key.clone();
                        (
                            name.to_string(),
                            idx == if on {
                                1
                            } else if alert {
                                2
                            } else {
                                0
                            },
                            Act::Set(Rc::new(move |cfg| {
                                cfg.bar.tray_pins.retain(|k| k != &key);
                                cfg.look.notify_pins.retain(|k| k != &key);
                                cfg.look.hidden_tray.retain(|k| k != &key);
                                if idx == 0 {
                                    cfg.look.hidden_tray.push(key.clone());
                                }
                                if idx == 1 {
                                    pin_visible(cfg, &key)
                                } else if idx == 2 {
                                    cfg.look.notify_pins.push(key.clone())
                                }
                            })),
                        )
                    })
                    .collect::<Vec<_>>();
                let mut row = r.inset(12.0, 0.0);
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                if st.tray[i].available() {
                    ui.segments(row.cut_right(163.), &options);
                } else {
                    ui.center(if st.tray[i].hidden { "Hidden by app" } else { "No icon image" }, row.cut_right(132.), 12., 500, c.dim);
                }
                ui.text(&label, row, 13.0, 500, c.text);
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, 12.0, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if w.connected { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let mut r = a.cut_top(48.0).inset(12.0, 2.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 12.5, 600, c.dim);
                }
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(if d.connected { tr("Connected") } else { tr("Paired") }, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            for d in &st.sound.devices {
                let r = a.cut_top(44.0).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            a.cut_top(4.0);
            sessions(ui, a);
        }
        Quick::Main if st.mixer => sessions(ui, a),
        Quick::Main => main(ui, a, &controls(st, ui.ctx)),
        Quick::Shortcuts => {
            shortcuts(ui, a.cut_top(rows(st.cfg.look.tiles.len(), 4, 66.)));
            ui.button(a.cut_top(38.), Some(g::REFRESH), "Check for updates", Kind::Normal, Act::Open(What::QuickUpdate));
        }
        _ => {}
    }
}

const APPS_HEADING: f32 = 32.;
const SESSION_ROW: f32 = 56.;

fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * SESSION_ROW
}

fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for s in &st.sound.sessions {
        let mut r = a.cut_top(SESSION_ROW).inset(4.0, 2.0);
        let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
        let i = r.cut_left(32.0).center(30.0, 30.0);
        if s.exe.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(s.exe.clone()), i);
        }
        ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(24.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 11.5, 400, c.dim);
        ui.text(&name, top, 12.5, 600, c.text);
        let line = r.cut_top(18.0);
        let v = if s.muted { 0.0 } else { s.volume };
        let b = rect(line.x, line.cy() - 3.0, line.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
        ui.p.circle(b.x + 6.0 + (b.w - 12.0) * v, b.cy(), 7.0, c.accent.mix(c.text, 0.35));
        let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overflow_is_a_compact_grid() {
        assert_eq!(grid(1), (1, 1));
        assert_eq!(grid(5), (5, 1));
        assert_eq!(grid(6), (5, 2));
        assert_eq!(grid(42), (5, 9));
    }
    #[test]
    fn pin_by_default_respects_exclusions() {
        let mut cfg = smooth_core::config::Config::default();
        cfg.look.auto_tray = true;
        let key = "mail".to_string();
        assert!(pinned(&cfg, &key));
        cfg.look.hidden_tray.push(key.clone());
        assert!(!pinned(&cfg, &key));
        cfg.look.hidden_tray.clear();
        cfg.look.notify_pins.push(key.clone());
        assert!(!pinned(&cfg, &key));
    }
    #[test]
    fn sound_first_keeps_custom_devices_and_shortcuts_reachable() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 800., h: 450. };
        assert_eq!(controls(&st, ctx), [Row::Audio(true), Row::Devices(0, Some(1)), Row::Shortcuts, Row::Footer(true)]);
        assert_eq!(size(&st, ctx, Quick::Main), (384., 276.));
        st.cfg.look.wide = vec![3, 0, 2, 1];
        assert_eq!(controls(&st, ctx), [Row::Devices(3, Some(0)), Row::Audio(true), Row::Devices(1, None), Row::Shortcuts, Row::Footer(false)]);
        st.cfg.look.wide.clear();
        st.cfg.look.tiles.clear();
        assert_eq!(controls(&st, ctx), [Row::Audio(false), Row::Shortcuts, Row::Footer(false)]);
        assert_eq!(shortcut_height(&st), 38.);
        st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.5 });
        st.cfg.look.hide_brightness = false;
        assert!(controls(&st, ctx).contains(&Row::Brightness));
        st.in_use.microphone.push("sample".into());
        assert!(controls(&st, ctx).ends_with(&[Row::Microphone, Row::Footer(false)]));
        let short = Ctx { h: 190., ..ctx };
        assert_eq!(size(&st, short, Quick::Main).1, 166.);
        assert!(control_height(&controls(&st, short)) > 166.);
    }

    #[test]
    fn mixer_fits_sessions_and_scrolls_only_the_list() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        st.mixer = true;
        let session = smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true };
        for output in [true, false] {
            st.cfg.look.wide.retain(|i| *i != 2);
            if output { st.cfg.look.wide.push(2); }
            let fixed = 2. * PAD + if output { 88. } else { 44. } + 32.;
            for count in [0, 1, 3, 8, 16] {
                st.sound.sessions = vec![session.clone(); count];
                assert_eq!(size(&st, ctx, Quick::Main).1, fixed + count.clamp(1, 8) as f32 * 56.);
                assert_eq!(session_height(&st), count.max(1) as f32 * 56.);
            }
            for height in [350., 450.] {
                let small = Ctx { h: height, ..ctx };
                let h = size(&st, small, Quick::Main).1;
                assert!(h <= height - crate::layout::strip(&st) - 20.);
                assert!((h - fixed) >= SESSION_ROW && (h - fixed) < session_height(&st));
                assert_eq!((h - fixed) % SESSION_ROW, 0.);
            }
        }
    }
}

fn pin_visible(cfg: &mut smooth_core::config::Config, key: &str) {
    cfg.bar.toggle_tray_pin(key);
    if cfg.bar.tray_pins.last().is_some_and(|p| p == key) {
        cfg.bar.tray_pins.rotate_right(1);
        if cfg.look.tray_limit == 0 {
            cfg.look.tray_limit = 1;
        }
    }
}
