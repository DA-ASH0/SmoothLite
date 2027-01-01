//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_platform::net::{Access, Net, Route};
use smooth_core::{rect, Rect};
const W: f32 = 384.0;
const PAD: f32 = 16.0;
const TRAY_COLS: usize = 8;

fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

fn icon_count(st: &State) -> usize {
    st.tray.iter().filter(|icon| icon.available()).count()
}

fn tray_label(st: &State, i: usize) -> String {
    let icon = &st.tray[i];
    let tip = icon.tip.trim();
    if tip.is_empty() && icon.image.is_none() {
        return format!("{} {}", tr("App in the background"), icon.ordinal);
    }
    if tip.is_empty() {
        st.tray[i].pin_key.strip_prefix("app:").and_then(|key| key.rsplit_once(':')).map(|(name, _)| name.to_string()).unwrap_or_else(|| tr("App in the background").to_string())
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let key = TrayKey::from(&ui.st.tray[i]);
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.tray_key = Some(Box::new(key));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    if ui.st.tray[i].image.is_some() {
        ui.picture(&IconRef::File(format!("tray:{i}")), q.center(20., 20.));
    } else {
        ui.p.icon(g::WINDOW, q, 18., ui.c.text);
    }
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
    Background(usize),
    Microphone,
    Footer,
}

impl Row {
    fn height(self) -> f32 {
        match self {
            Self::Audio(true) => 88.,
            Self::Audio(false) | Self::Brightness => 44.,
            Self::Devices(..) => 56.,
            Self::Background(n) => 40. + n as f32 * ICON_ROW,
            Self::Footer | Self::Microphone => 36.,
        }
    }
}

// One plan drives both measurement and paint. Keep custom device order and
// visibility. Master volume and mixer remain available even with Sound hidden.
fn controls(st: &State, ctx: Ctx) -> Vec<Row> {
    let mut devices = Vec::new();
    for &id in &st.cfg.look.wide {
        if id < 3 && !devices.contains(&id) {
            if id == 0 && st.net.ethernet_present {
                devices.push(3);
                if !st.net.wifi_present && st.net.wifi.is_none() && !st.net.wireless { continue; }
            }
            devices.push(id);
        }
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
    let rows = icon_count(st).div_ceil(TRAY_COLS);
    if rows > 0 {
        plan.push(Row::Background(rows.min(3)));
    }
    if st.battery.is_none() && !st.in_use.microphone.is_empty() {
        plan.push(Row::Microphone);
    }
    plan.push(Row::Footer);
    // Reserve room for one sound row before expansion so the controls stay put.
    let room = max_height(st, ctx) - 2. * PAD - APPS_HEADING - SESSION_ROW;
    let excess = (control_height(&plan) - room).max(0.);
    if let Some(Row::Background(n)) = plan.iter_mut().find(|r| matches!(r, Row::Background(_))) {
        *n = n.saturating_sub((excess / ICON_ROW).ceil() as usize).max(1);
    }
    plan
}

fn control_height(plan: &[Row]) -> f32 {
    plan.iter().map(|r| r.height()).sum::<f32>() + plan.len().saturating_sub(1) as f32 * 8.
}

const ICON_ROW: f32 = 40.;
const OUTPUT_ROW: f32 = 44.;

fn max_height(st: &State, ctx: Ctx) -> f32 {
    (ctx.h - crate::layout::strip(st) - 20.).max(100.)
}

fn detail_height(st: &State) -> f32 {
    match st.audio_pane {
        Some(AudioPane::Mixer) => session_height(st),
        Some(AudioPane::Outputs) => st.sound.devices.len().max(1) as f32 * OUTPUT_ROW,
        None => 0.,
    }
}

fn row_height(st: &State) -> f32 {
    if st.audio_pane == Some(AudioPane::Outputs) { OUTPUT_ROW } else { SESSION_ROW }
}

// Keep Sound at a constant distance from the dock even on short screens.
// There the lower controls scroll together and the audio header pages one row.
fn compact_audio(st: &State, ctx: Ctx, plan: &[Row]) -> bool {
    control_height(plan) + 2. * PAD + APPS_HEADING + SESSION_ROW > max_height(st, ctx)
}

// If even Sound and one other row cannot fit, keep every control reachable
// with one scrolling page instead of creating a zero-height scroll surface.
fn tiny(st: &State, ctx: Ctx) -> bool {
    max_height(st, ctx) < 20. + APPS_HEADING + SESSION_ROW + Row::Audio(st.cfg.look.wide.contains(&2)).height() + 8. + ICON_ROW
}

fn scroll_plan(st: &State, ctx: Ctx) -> Vec<Row> {
    let mut plan = controls(st, ctx);
    if !tiny(st, ctx) { plan.retain(|row| !matches!(row, Row::Audio(_))); }
    for row in &mut plan {
        if let Row::Background(n) = row {
            *n = icon_count(st).div_ceil(TRAY_COLS);
        }
    }
    plan
}

fn grid_scrolls(st: &State, plan: &[Row]) -> bool {
    plan.iter().any(|r| matches!(r, Row::Background(rows) if icon_count(st) > rows * TRAY_COLS))
}

fn audio_space(st: &State, ctx: Ctx, plan: &[Row]) -> f32 {
    let room = max_height(st, ctx) - 2. * PAD - control_height(plan) - APPS_HEADING;
    let row = row_height(st);
    let visible = (room / row).floor().clamp(1., 8.) * row;
    // Keep every icon reachable while audio is open. If both lists overflow,
    // the grid scrolls and audio uses the same pager as a short screen.
    if detail_height(st) > visible && grid_scrolls(st, plan) { row } else { detail_height(st).min(visible) }
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Background => {
            let rows = icon_count(st).div_ceil(TRAY_COLS).max(1);
            let height = 56. + rows as f32 * ICON_ROW;
            let room = max_height(st, ctx) - super::bar::TAB_HEIGHT - 12.;
            return (348_f32.min((ctx.w - 24.).max(1.)), height.min(room.max(96.)));
        }
        Quick::Calendar => return super::home::calendar_size(st, ctx),
        Quick::Main => {
            let plan = controls(st, ctx);
            let base = PAD * 2. + control_height(&plan);
            if compact_audio(st, ctx, &plan) {
                let reserved = APPS_HEADING + SESSION_ROW;
                max_height(st, ctx) - if st.audio_pane.is_none() && !tiny(st, ctx) { reserved } else { 0. }
            } else if st.audio_pane.is_some() {
                base + APPS_HEADING + audio_space(st, ctx, &plan)
            } else {
                base
            }
        }
        Quick::Wifi | Quick::Bluetooth => 440.,
    };
    (W.min((ctx.w - 24.).max(240.)), h.min(max_height(st, ctx)))
}

fn detail(ui: &mut Ui, mut a: Rect, paged: bool) {
    let Some(pane) = ui.st.audio_pane else { return };
    let mut head = a.cut_top(APPS_HEADING).inset(4., 0.);
    let title = tr(if pane == AudioPane::Mixer { "Volume mixer" } else { "Play through" });
    ui.icon_button(head.cut_right(32.), g::DOWN, "Collapse audio", Act::CollapseAudio);
    let count = ui.st.audio_count();
    let index = ui.st.audio_index.min(count.saturating_sub(1));
    if paged && count > 1 {
        ui.icon_button(head.cut_right(32.), g::RIGHT, "Next audio item", Act::AudioStep(true));
        ui.center(&format!("{} / {count}", index + 1), head.cut_right(60.), 12., 500, ui.c.dim);
        ui.icon_button(head.cut_right(32.), g::LEFT, "Previous audio item", Act::AudioStep(false));
    }
    ui.text(title, head, 13., 600, ui.c.text);
    if paged {
        audio_rows(ui, a, index, 1);
    } else if a.h >= detail_height(ui.st) {
        audio_rows(ui, a, 0, usize::MAX);
    } else {
        ui.out.body = Some((a, detail_height(ui.st)));
    }
}

fn audio_rows(ui: &mut Ui, mut a: Rect, start: usize, count: usize) {
    if ui.st.audio_pane == Some(AudioPane::Mixer) {
        sessions(ui, a, start, count);
    } else if ui.st.sound.devices.is_empty() {
        ui.text(tr("No output"), a, 13., 400, ui.c.dim);
    } else {
        for d in ui.st.sound.devices.iter().skip(start).take(count) {
            let r = a.cut_top(OUTPUT_ROW).inset(0., 2.);
            choice(ui, r, &d.name, d.id == ui.st.sound.device, Act::Output(d.id.clone()));
        }
    }
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let mut a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => {
            let plan = controls(ui.st, ui.ctx);
            if compact_audio(ui.st, ui.ctx, &plan) {
                a = ui.p.area().inset(PAD, 10.);
                let mut total = control_height(&scroll_plan(ui.st, ui.ctx));
                if tiny(ui.st, ui.ctx) {
                    if ui.st.audio_pane.is_some() { total += APPS_HEADING + SESSION_ROW; }
                } else {
                    if ui.st.audio_pane.is_some() {
                        detail(ui, a.cut_top(APPS_HEADING + SESSION_ROW), true);
                    }
                    let output = ui.st.cfg.look.wide.contains(&2);
                    audio(ui, a.cut_top(Row::Audio(output).height()), output);
                    a.cut_top(8.);
                }
                ui.out.body = Some((a, total));
            } else {
                let base = a.cut_bottom(control_height(&plan));
                detail(ui, a, grid_scrolls(ui.st, &plan) && a.h < APPS_HEADING + detail_height(ui.st));
                main(ui, base, &plan);
            }
        }
        Quick::Background => {
            let card = ui.p.area().inset(8., 8.);
            background(ui, card, true);
            if icon_count(ui.st) == 0 {
                ui.text("No visible tray icons", card.inset(12., 4.).cut_bottom(40.), 13., 400, ui.c.dim);
            }
        }
        Quick::Calendar => super::home::clock_calendar(ui),
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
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

pub(super) fn wifi_toggle(n: &smooth_platform::net::Net) -> Option<bool> {
    n.wifi.filter(|_| n.ethernet_present || n.wireless || n.links_known && !matches!(n.access, Access::Internet(_)) && n.name.is_empty())
}

pub(super) fn network(n: &Net) -> (&'static str, &'static str) {
    match n.access {
        Access::Internet(Route::Ethernet) => ("Ethernet", if n.wireless { "Internet · Wi-Fi connected" } else { "Internet" }),
        Access::Internet(Route::Wifi) => ("Wi-Fi", if n.ethernet { "Internet · Ethernet connected" } else { "Internet" }),
        Access::Internet(Route::Other) => (tr("Network"), "Internet"),
        Access::Unknown => (tr("Network"), "Status unknown"),
        Access::Local => (tr("Network"), "No internet"),
        Access::Offline => (tr("Network"), tr("Not connected")),
    }
}

fn link_status(n: &Net, link: Route) -> &'static str {
    match n.access {
        Access::Internet(route) if route == link => "Internet",
        Access::Internet(_) => tr("Connected"),
        Access::Local | Access::Offline => "No internet",
        Access::Unknown => "Status unknown",
    }
}

fn device(ui: &mut Ui, mut r: Rect, id: usize) {
    let (st, c) = (ui.st, ui.c);
    let n = &st.net;
    let more = |q| Act::Open(What::Quick(q));
    let (glyph, title, sub, switch, open) = match id {
        0 => {
            let (title, sub) = if n.wireless {
                ("Wi-Fi", link_status(n, Route::Wifi))
            } else if n.wifi_present && n.wifi.is_none() || n.access == Access::Unknown && !n.ethernet_present && wifi_toggle(n) == Some(true) {
                ("Wi-Fi", "Status unknown")
            } else if n.ethernet_present || wifi_toggle(n).is_some() {
                ("Wi-Fi", if n.wifi == Some(false) { tr("Off") } else { tr("Not connected") })
            } else { network(n) };
            let toggle = wifi_toggle(n).map(|on| (on, Act::Wifi(!on)));
            let open = if n.wifi.is_some() { more(Quick::Wifi) }
                else if n.wifi_present || n.wireless { Act::Url("ms-settings:network-wifi".into()) }
                else { Act::Url("ms-settings:network".into()) };
            let glyph = if n.wireless {
                super::bar::wifi_glyph(n.bars)
            } else if n.wifi_present && n.wifi.is_none() || n.access == Access::Unknown && !n.ethernet_present && n.wifi != Some(false) {
                Some(g::INFO)
            } else if title == "Wi-Fi" {
                Some(g::WIFI[0])
            } else { super::bar::net_glyph(n) };
            (glyph, title, sub, toggle, open)
        }
        3 => (Some(g::ETHERNET), "Ethernet", if n.ethernet { link_status(n, Route::Ethernet) } else { tr("Not connected") },
            None, Act::Url("ms-settings:network-ethernet".into())),
        1 => {
            let on = n.bluetooth.unwrap_or(false);
            let name = match n.devices.iter().find(|d| d.connected) {
                _ if n.bluetooth.is_none() => tr("Not available"),
                _ if !on => tr("Off"),
                Some(d) => &d.name,
                None => tr("On"),
            };
            (Some(g::BLUETOOTH), "Bluetooth", name, n.bluetooth.map(|b| (b, Act::Bluetooth(!b))), if n.bluetooth.is_some() { more(Quick::Bluetooth) } else { Act::Url("ms-settings:bluetooth".into()) })
        }
        _ => return,
    };
    ui.p.fill(r, 16., c.card);
    let label = if id == 0 && n.wireless && !n.wifi_name.is_empty() {
        format!("{title}: {sub} · {}", n.wifi_name)
    } else { format!("{title}: {sub}") };
    let whole = r;
    let icon = r.cut_left(48.);
    let circle = icon.center(36., 36.);
    let target = if let Some((on, act)) = switch {
        ui.p.fill(circle, 18., if on { c.accent } else { c.track });
        super::bar::network_icon(ui, glyph, circle, 17., if on { c.on_accent } else { c.text });
        ui.spot(icon, &label, 16., act).role = Role::Toggle(on);
        r
    } else {
        let connected = id == 0 && n.wireless || id == 3 && n.ethernet;
        if connected { ui.p.fill(circle, 18., c.accent); }
        super::bar::network_icon(ui, glyph, circle, 17., if connected { c.on_accent } else { c.text });
        whole
    };
    let destination = match open {
        Act::Open(What::Quick(Quick::Wifi)) => "Wi-Fi networks",
        Act::Url(_) if id == 3 => "Ethernet settings",
        Act::Url(_) if id == 0 => tr("Network settings"),
        _ => tr("more"),
    };
    let s = ui.spot(target, &format!("{title}: {destination}"), 14., open);
    s.detail = if id == 0 && n.wireless { label.clone() } else { sub.into() };
    s.tip = Some(if id == 0 { format!("{label} · {destination}") } else { label });
    ui.p.icon(g::RIGHT, r.cut_right(24.), 11., c.dim);
    ui.text(title, rect(r.x, r.cy() - 18., r.w, 18.), 13., 600, c.text);
    ui.text(sub, rect(r.x, r.cy() + 1., r.w, 16.), 11.5, 400, c.dim);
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
        let s = ui.spot(top, &format!("{}: {name}", tr("Sound")), 12., Act::AudioPane(AudioPane::Outputs));
        s.tip = Some(name.into());
        s.role = Role::Toggle(st.audio_pane == Some(AudioPane::Outputs));
        ui.p.icon(if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER }, top.cut_left(36.), 17., c.text);
        ui.p.icon(g::RIGHT, top.cut_right(24.), 11., c.dim);
        ui.text(name, top, 13., 600, c.text);
    } else {
        r.cut_right(40.);
        master_volume(ui, r);
    }
    ui.p.fill(mix, 11., c.accent.alpha(0.14));
    let mut text = mix;
    ui.p.icon(if st.audio_pane == Some(AudioPane::Mixer) { g::DOWN } else { '\u{E9E9}' }, text.cut_left(36.), 16., c.accent);
    if output {
        ui.text(mixer, text, 12.5, 600, c.text);
    }
    let toggle = ui.spot(mix, mixer, 11., Act::AudioPane(AudioPane::Mixer));
    toggle.role = Role::Toggle(st.audio_pane == Some(AudioPane::Mixer));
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
            Row::Background(_) => background(ui, r, false),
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
            Row::Footer => footer(ui, r),
        }
        a.cut_top(8.);
    }
}

fn grid(ui: &mut Ui, mut a: Rect) {
    for row in tray(ui.st).chunks(TRAY_COLS).take((a.h / ICON_ROW).round() as usize) {
        for (&i, r) in row.iter().zip(a.cut_top(ICON_ROW).columns(TRAY_COLS, 0.)) {
            tray_icon(ui, i, r.inset(1., 1.));
        }
    }
}

fn background(ui: &mut Ui, mut a: Rect, direct: bool) {
    let count = icon_count(ui.st);
    ui.p.fill(a, 16., ui.c.card);
    a = a.inset(6., 4.);
    let mut heading = a.cut_top(32.).inset(6., 0.);
    if direct {
        let button = heading.cut_right(32.);
        ui.icon_button(button, g::REFRESH, "Refresh background apps", Act::RefreshTray)
            .tip = Some("Ask apps to register their icons again".into());
        heading.cut_right(6.);
    }
    let height = count.div_ceil(TRAY_COLS) as f32 * ICON_ROW;
    if height > a.h {
        ui.right(&format!("{count} · Scroll"), heading.cut_right(90.), 12., 400, ui.c.dim);
        ui.out.body = Some((a, height));
    } else {
        ui.right(&count.to_string(), heading.cut_right(50.), 12., 400, ui.c.dim);
        grid(ui, a);
    }
    let focused = ui.st.focused_tray.filter(|&i| ui.st.tray.get(i).is_some_and(|t| t.available())).map(|i| tray_label(ui.st, i));
    ui.text(focused.as_deref().unwrap_or("Background apps"), heading, 13., 600, ui.c.text);
}

fn footer(ui: &mut Ui, mut foot: Rect) {
    let (st, c) = (ui.st, ui.c);
    let settings = foot.cut_right(36.);
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(28.), 18., c.text);
        let left = b.minutes.map_or(String::new(), |m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60)));
        ui.text(&(smooth_core::i18n::percent(b.percent) + &left), foot, 12.5, 400, c.text);
    }
    ui.icon_button(settings, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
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
    let settings = ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    if on && (st.wifi_ask.is_some() || st.net.failed.is_some()) {
        let help = "Windows may save an incorrect password.\nForget the network in Network settings, then retry.";
        settings.detail = help.replace('\n', " ");
        ui.para(help, a.cut_bottom(42.0), 11.5, ui.c.text);
    }
    a.cut_bottom(10.0);
    if !on {
        if st.net.wifi.is_none() {
            ui.empty(a, g::INFO, "Status unknown", tr("Network settings"));
        } else {
            ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
        }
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
        Quick::Background => grid(ui, a),
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, 12.0, if w.connected { Act::Disconnect(w.ssid.clone()) } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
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
        Quick::Main => {
            let plan = controls(st, ui.ctx);
            if compact_audio(st, ui.ctx, &plan) {
                if tiny(st, ui.ctx) && st.audio_pane.is_some() {
                    detail(ui, a.cut_top(APPS_HEADING + SESSION_ROW), true);
                }
                main(ui, a, &scroll_plan(st, ui.ctx));
            } else if grid_scrolls(st, &plan) {
                grid(ui, a);
            } else {
                audio_rows(ui, a, 0, usize::MAX);
            }
        }
        _ => {}
    }
}

const APPS_HEADING: f32 = 32.;
const SESSION_ROW: f32 = 56.;

fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * SESSION_ROW
}

fn sessions(ui: &mut Ui, mut a: Rect, start: usize, count: usize) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for s in st.sound.sessions.iter().skip(start).take(count) {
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
    fn unnamed_fallback_labels_survive_reordering_without_private_keys() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for ordinal in [4, 8] {
            let mut icon = smooth_platform::tray::Icon::default();
            icon.ordinal = ordinal;
            icon.tip = "  ".into();
            icon.pin_key = "app:example:3".into();
            st.tray.push(icon);
        }
        let label = tray_label(&st, 1);
        assert!(!label.contains("example"));
        assert_ne!(tray_label(&st, 0), label);
        st.tray.remove(0);
        assert_eq!(tray_label(&st, 0), label);
    }

    #[test]
    fn all_available_icons_ignore_legacy_visibility_and_keep_their_indices() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.look.hide_background = true;
        st.cfg.look.hidden_tray.push("mail".into());
        st.cfg.look.wide = vec![2, 0, 3, 1];
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "mail".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray = vec![icon; 36];
        st.tray[0].hidden = true;
        st.tray[3].image = None;
        assert_eq!(tray(&st), (1..36).filter(|i| *i != 3).collect::<Vec<_>>());
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920., h: 1080. };
        assert_eq!(controls(&st, ctx), [Row::Audio(true), Row::Devices(0, Some(1)), Row::Background(3), Row::Footer]);
        let base = size(&st, ctx, Quick::Main).1;
        for pane in [AudioPane::Mixer, AudioPane::Outputs] {
            st.audio_pane = Some(pane);
            assert_eq!(size(&st, ctx, Quick::Main).1 - APPS_HEADING - detail_height(&st), base);
        }
        let short = Ctx { h: 350., ..ctx };
        assert!(compact_audio(&st, short, &controls(&st, short)));
        assert!(scroll_plan(&st, short).contains(&Row::Background(5)));
        let tiny_screen = Ctx { h: 240., ..short };
        assert!(scroll_plan(&st, tiny_screen).contains(&Row::Audio(true)));
        assert!(size(&st, tiny_screen, Quick::Main).1 > 2. * PAD);
        st.sound.sessions = vec![smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true }; 16];
        st.audio_pane = Some(AudioPane::Mixer);
        let plan = controls(&st, ctx);
        assert!(grid_scrolls(&st, &plan));
        assert_eq!(audio_space(&st, ctx, &plan), SESSION_ROW);
        for height in [350., 450., 550., 1080.] {
            let display = Ctx { h: height, w: 800., ..ctx };
            let expanded = size(&st, display, Quick::Main);
            st.audio_pane = None;
            let collapsed = size(&st, display, Quick::Main);
            st.audio_pane = Some(AudioPane::Mixer);
            let anchor = rect(430., height - 58., 96., 50.);
            let before = crate::layout::popover(&st, display, anchor, collapsed);
            let after = crate::layout::popover(&st, display, anchor, expanded);
            assert_eq!(before.bottom(), after.bottom());
            assert_eq!(before.y - after.y, APPS_HEADING + SESSION_ROW);
        }
    }

    #[test]
    fn independent_wired_and_wireless_controls_respect_visibility() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920., h: 1080. };
        st.cfg.look.wide = vec![0, 1];
        st.net.ethernet_present = true;
        assert!(controls(&st, ctx).contains(&Row::Devices(3, Some(1))));
        st.net.wifi = Some(true);
        for connected in [true, false] {
            st.net.ethernet = connected;
            assert!(controls(&st, ctx).contains(&Row::Devices(3, Some(0))));
            assert_eq!(wifi_toggle(&st.net), Some(true));
        }
        st.cfg.look.wide.clear();
        assert!(!controls(&st, ctx).iter().any(|r| matches!(r, Row::Devices(..))));
    }

    #[test]
    fn status_icon_never_claims_an_unconfirmed_route_or_signal() {
        use super::super::bar::net_glyph;
        let mut n = Net { ethernet: true, wireless: true, ..Default::default() };
        assert_eq!(net_glyph(&n), Some(g::INFO));
        n.access = Access::Internet(Route::Wifi);
        assert_eq!(net_glyph(&n), None);
        n.bars = Some(3);
        assert_eq!(net_glyph(&n), Some(g::WIFI[3]));
        n.access = Access::Internet(Route::Ethernet);
        assert_eq!(net_glyph(&n), Some(g::ETHERNET));
        n.access = Access::Internet(Route::Other);
        assert_eq!(net_glyph(&n), Some(g::GLOBE));
        for access in [Access::Local, Access::Offline] {
            n.access = access;
            assert_eq!(net_glyph(&n), Some(g::OFFLINE));
        }
    }

    #[test]
    fn preferred_route_and_local_links_have_separate_labels() {
        let mut n = Net { ethernet: true, wireless: true, name: "Ethernet".into(), ..Default::default() };
        assert_eq!(network(&n).1, "Status unknown");
        n.access = Access::Internet(Route::Wifi);
        assert_eq!(network(&n), ("Wi-Fi", "Internet · Ethernet connected"));
        assert_eq!(link_status(&n, Route::Ethernet), tr("Connected"));
        n.access = Access::Internet(Route::Ethernet);
        assert_eq!(network(&n), ("Ethernet", "Internet · Wi-Fi connected"));
        n.access = Access::Internet(Route::Other);
        assert_eq!(network(&n), (tr("Network"), "Internet"));
        n.access = Access::Local;
        assert_eq!(link_status(&n, Route::Wifi), "No internet");
        n.access = Access::Offline;
        assert_eq!(network(&n).1, tr("Not connected"));
    }

    #[test]
    fn mixer_fits_sessions_and_scrolls_only_the_list() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        st.audio_pane = Some(AudioPane::Mixer);
        let session = smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true };
        for output in [true, false] {
            st.cfg.look.wide.retain(|i| *i != 2);
            if output { st.cfg.look.wide.push(2); }
            let fixed = 2. * PAD + control_height(&controls(&st, ctx)) + APPS_HEADING;
            for count in [0, 1, 3, 8, 16] {
                st.sound.sessions = vec![session.clone(); count];
                assert_eq!(size(&st, ctx, Quick::Main).1, fixed + count.clamp(1, 8) as f32 * 56.);
                assert_eq!(session_height(&st), count.max(1) as f32 * 56.);
            }
            for height in [450., 550.] {
                let small = Ctx { h: height, ..ctx };
                let h = size(&st, small, Quick::Main).1;
                assert!(h <= height - crate::layout::strip(&st) - 20.);
                assert!((h - fixed) >= SESSION_ROW && (h - fixed) < session_height(&st));
                assert_eq!((h - fixed) % SESSION_ROW, 0.);
            }
        }
    }
}
