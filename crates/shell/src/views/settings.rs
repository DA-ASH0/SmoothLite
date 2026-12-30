//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;

use smooth_core::i18n::{plural, tr};

use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 932.0;
pub const H: f32 = 646.0;
const NAV: f32 = 242.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

pub fn symbol(s: Section) -> char {
    match s {
        Section::Appearance => g::BRUSH,
        Section::Functionality => g::SPEED,
        Section::Features => g::APPS,
        Section::System => g::SETTINGS,
    }
}

pub fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::Desktop => (g::SPEAKER, "Quick controls"),
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, "Themes and glass"),
        Page::Dock => (g::APPS, "Dock and Start"),
        Page::Motion => (g::BRUSH, "Animations"),
        Page::Behaviour => (g::SETTINGS, "Taskbar behaviour"),
        Page::Widgets => (g::APPS, "Visible widgets"),
        Page::Tray => (g::APPS, "Background apps"),
        Page::Bar => (g::APPS, "Widget layout"),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, "About and updates"),
    }
}

pub fn quit_color(dark: bool) -> smooth_core::color::Color {
    smooth_core::color::rgb(if dark { 0xffaaaa } else { 0x861527 })
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let short = a.h < 420.;
    let mut top = a.cut_top(if short { 38. } else { 50. }).inset(12., 0.);
    let close = top.cut_right(36.).center(34., 32.);
    let handle = ui.spot(top, "Move Settings", 10., Act::MoveSettings);
    handle.glow = None;
    handle.detail = "Drag or use arrow keys to move. Home centers the window.".into();
    ui.icon_button(close, g::CLOSE, tr("Close"), Act::Close);
    let grip = top.cx() + 18.;
    for i in -2..=2 {
        ui.p.circle(grip + i as f32 * 6., top.cy(), 1.3, c.dim);
    }
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top.cut_left(90.), 15.0, 600, c.text);
    if a.w > 480. {
        ui.text(tr("Settings"), top, 13., 400, c.dim);
    }
    ui.p.fill(a.cut_top(1.), 0., c.line);
    let mut footer = a.cut_bottom(if short { 46. } else { 56. });
    ui.p.fill(footer.cut_top(1.), 0., c.line);
    footer = footer.inset(12., 0.);
    let mut nav = a.cut_left(if a.w < 760. { 200. } else { NAV }).inset(10., if short { 4. } else { 12. });
    let active = p.section();
    let count = Section::ALL.len() + active.pages().len();
    let compact = nav.h < count as f32 * 35.;
    let step = (nav.h / if compact { 5. } else { count as f32 }).min(42.);
    let update = ui.st.update.newer().is_some();
    for group in Section::ALL {
        let expanded = group == active;
        let r = nav.cut_top(step).inset(0., 2.);
        let mut q = r.inset(12., 0.);
        let colour = if expanded { c.accent } else { c.dim };
        ui.p.icon(symbol(group), q.cut_left(18.), 16., colour);
        q.cut_left(10.);
        ui.p.icon(if expanded { g::DOWN } else { g::RIGHT }, q.cut_right(14.), 11., colour);
        ui.text(group.label(), q, 14., 600, if expanded { c.accent } else { c.text });
        if !expanded && group == Section::System && update {
            ui.p.circle(q.right() - 12., q.cy(), 3., c.accent);
        }
        ui.spot(r, group.label(), 10., Act::Open(What::Settings(group.pages()[0]))).role = Role::Radio(expanded);
        if !expanded {
            continue;
        }
        if compact {
            let mut r = nav.cut_top(step).inset(0., 2.);
            r.cut_left(12.);
            ui.p.fill(r, 10., c.accent.mix(c.card, 0.86));
            ui.spot(r, page(p).1, 10., Act::Open(What::Menu(Menu::SettingsPages(p)))).detail = "Choose a page".into();
            let mut q = r.inset(9., 0.);
            ui.p.icon(g::DOWN, q.cut_right(14.), 11., c.accent);
            ui.text(page(p).1, q, 13., 600, c.text);
            continue;
        }
        let rail = nav.x + 21.;
        ui.p.fill(rect(rail, nav.y + 5., 1., step * group.pages().len() as f32 - 10.), 0., c.line);
        for &x in group.pages() {
            let on = x == p;
            let mut r = nav.cut_top(step).inset(0., 2.);
            r.cut_left(32.);
            if on {
                ui.p.fill(r, 10., c.accent.mix(c.card, 0.86));
                ui.p.circle(rail, r.cy(), 3., c.accent);
                ui.out.ring = Some((r, 10.));
            }
            let name = page(x).1;
            ui.spot(r, name, 10., Act::Open(What::Settings(x))).role = Role::Radio(on);
            ui.text(name, r.inset(12., 0.), 13., if on { 600 } else { 400 }, if on { c.accent } else { c.text });
            if x == Page::About && update {
                ui.p.circle(r.right() - 13., r.cy(), 3., c.accent);
            }
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let quit = footer.cut_left(148.).center(148., 34.);
    let red = quit_color(c.dark);
    ui.p.fill(quit, 11., red.alpha(0.12));
    let mut q = quit.inset(12., 0.);
    ui.p.icon(g::POWER, q.cut_left(16.), 15., red);
    q.cut_left(7.);
    ui.text("Quit SmoothLite", q, 13., 600, red);
    ui.spot(quit, "Quit SmoothLite", 11., Act::Quit).detail = "Ask before quitting".into();
    footer.cut_left(8.);
    ui.button(footer.cut_left(96.).center(96., 34.), Some(g::REFRESH), "Reload", Kind::Normal, Act::Reload).detail = "Reload the interface without restarting".into();
    if ui.st.cfg.bar.locked {
        let mut hint = footer.cut_right(184.);
        ui.p.icon(g::LOCK, hint.cut_left(24.), 14., c.dim);
        ui.text("Right-click Start to unlock", hint, 12., 400, c.text);
    } else {
        ui.button(footer.cut_right(148.).center(148., 34.), Some(g::LOCK), "Lock taskbar", Kind::Normal, Act::BarLock(true, Island::Apps));
    }
    let mut a = a.inset(if a.w < 520. { 12. } else { 24. }, if short { 4. } else { 12. });
    ui.text(page(p).1, a.cut_top(if short { 30. } else { 40. }), 20.0, 600, c.text);
    if a.h >= 260. && matches!(p, Page::General | Page::Look | Page::Bar | Page::Motion | Page::Widgets) {
        preview(ui, a.cut_top(86.).inset(0., 3.));
    }
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w - 10., 1e5), dry: true, page: p };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let mut a = ui.p.area();
    a.cut_right(10.);
    rows(&mut List { ui, a, dry: false, page: p }, p);
}

struct List<'u, 'a, 'p> {
    page: Page,
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.dim);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn start_marks(&mut self, selected: u8) {
        let w = 352f32.min(self.a.w - 2. * ROW_PAD - 106.);
        let Some(q) = self.row("Start button", "", w) else { return };
        let r = rect(q.right() - w, q.cy() - 17., w, 34.);
        let ui = &mut self.ui;
        ui.p.fill(r, 12., ui.c.well);
        for (n, (name, cell)) in ["Petals", "Tiles", "Home", "Orbit"].into_iter().zip(r.inset(3., 3.).columns(4, 3.)).enumerate() {
            let mark = n as u8;
            let on = selected == mark;
            if on {
                ui.p.fill(cell, 9.5, ui.c.raised);
            }
            let mut label = cell.inset(4., 0.);
            let icon_only = cell.w < 70.;
            let icon = if icon_only { cell } else { label.cut_left(24.) };
            draw_sprite(ui.p, &ui.c, &Drawn::Mark(mark), icon.center(20., 20.));
            if !icon_only {
                ui.center(name, label, 12.5, if on { 600 } else { 400 }, if on { ui.c.text } else { ui.c.dim });
            }
            let s = ui.spot(cell, name, 9.5, Act::Set(Rc::new(move |cfg| cfg.look.start_mark = mark)));
            s.role = Role::Radio(on);
            s.detail = "Start button".into();
            s.tip = icon_only.then(|| name.into());
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        // Keep the controls in place when the description changes.
        let r = if matches!(self.page, Page::Dock | Page::Alerts) && self.a.w < 560. {
            let card = self.a.cut_top(102.).inset(0., 3.);
            if self.dry {
                return;
            }
            self.ui.p.fill(card, ROW_RADIUS, self.ui.c.card);
            let mut q = card.inset(ROW_PAD, 8.);
            self.ui.text(title, q.cut_top(20.), 13.5, 400, self.ui.c.text);
            self.ui.text(sub, q.cut_top(20.), 12., 400, self.ui.c.dim);
            q.cut_bottom(34.)
        } else {
            let Some(q) = self.row(title, sub, w) else { return };
            rect(q.right() - w, q.cy() - 17.0, w, 34.0)
        };
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::ShowDesktop => tr("Show desktop"),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Dock => {
            let look = &cfg.look;
            l.section("Taskbar");
            let desc = match look.dock {
                Dock::Split => "Keep pinned apps in their own group",
                Dock::Balanced => "Keep all apps together in one row",
                Dock::Quiet => "Keep all apps together in one row",
            };
            l.pick("App layout", desc, picks!(if look.dock == Dock::Quiet { Dock::Balanced } else { look.dock }, look.dock; "Split dock"=>Dock::Split, "Balanced"=>Dock::Balanced));
            let compact = look.compact_bar;
            let size = cfg.bar.icon_size;
            let size_hint = if (compact && size == 24.) || (!compact && size == 30.) { "Choose how much space icons have".to_string() } else { format!("Custom · {} px icons", size as u32) };
            l.pick(
                "Taskbar size",
                &size_hint,
                &[
                    (
                        "Comfortable",
                        !compact && size == 30.,
                        Rc::new(|c| {
                            c.look.compact_bar = false;
                            c.bar.icon_size = 30.;
                        }),
                    ),
                    (
                        "Compact",
                        compact && size == 24.,
                        Rc::new(|c| {
                            c.look.compact_bar = true;
                            c.bar.icon_size = 24.;
                        }),
                    ),
                ],
            );
            let hover = if cfg.bar.magnify {
                "Make nearby icons bigger"
            } else if look.lift_icons {
                "Raise the icon a little"
            } else {
                "Keep icons in place"
            };
            l.pick(
                "When pointing at an app",
                hover,
                &[
                    (
                        "Still",
                        !cfg.bar.magnify && !look.lift_icons,
                        Rc::new(|c| {
                            c.bar.magnify = false;
                            c.look.lift_icons = false;
                        }),
                    ),
                    (
                        "Lift",
                        !cfg.bar.magnify && look.lift_icons,
                        Rc::new(|c| {
                            c.bar.magnify = false;
                            c.look.lift_icons = true;
                        }),
                    ),
                    ("Enlarge", cfg.bar.magnify, Rc::new(|c| c.bar.magnify = true)),
                ],
            );
            l.pick("App indicators", "Show which apps are open or active", picks!(look.corner_badges, look.corner_badges; "Dots and bars"=>false, "Corner badges"=>true));
            let solid = look.glass == Glass::Solid;
            let tinted = look.glass == Glass::Live && look.tint == 0.42;
            let frosted = look.glass == Glass::Live && look.tint == smooth_core::config::FROSTED_TINT;
            let glass = if solid {
                "Hide the background for contrast"
            } else if tinted {
                "Let more background colour through"
            } else if frosted {
                "Blur what is behind the bar"
            } else {
                "Custom · See Themes and glass"
            };
            l.pick(
                "Glass",
                glass,
                &[
                    (
                        "Tinted",
                        tinted,
                        Rc::new(|c| {
                            c.look.glass = Glass::Live;
                            c.look.tint = 0.42;
                        }),
                    ),
                    (
                        "Frosted",
                        frosted,
                        Rc::new(|c| {
                            c.look.glass = Glass::Live;
                            c.look.tint = smooth_core::config::FROSTED_TINT;
                        }),
                    ),
                    ("Solid", solid, Rc::new(|c| c.look.glass = Glass::Solid)),
                ],
            );
            l.section("Start menu");
            let join = match look.start_join {
                StartJoin::Full => "Join the entire shortcut group",
                StartJoin::Petals => "Join just the Start button",
                StartJoin::Swept => "Curve out from the Start button",
            };
            l.pick("Connect to the dock", join, picks!(look.start_join, look.start_join; "Full pill"=>StartJoin::Full, "Petals bridge"=>StartJoin::Petals, "Swept edge"=>StartJoin::Swept));
            let motion = match look.start_effect {
                StartEffect::Grow => "Grow out of the Start button",
                StartEffect::Slide => "Slide in from the taskbar",
                StartEffect::Fade => "Fade into view without moving",
                StartEffect::Instant => "Open and close without animation",
            };
            l.pick(
                "Opening and closing",
                motion,
                picks!(look.start_effect, look.start_effect; "Grow"=>StartEffect::Grow, "Slide"=>StartEffect::Slide, "Fade"=>StartEffect::Fade, "Instant"=>StartEffect::Instant),
            );
            if !st.look.animations {
                l.note("Windows has turned off animations. Start will appear immediately.");
            }
            l.note("To fine-tune the icon size, open Functionality and choose Taskbar behaviour.");
        }
        Page::Look => {
            l.section("Appearance");
            l.choose(
                "Presets",
                "Hover for a preview",
                &["Obsidian", "Frost", "Native", "Minimal"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, name)| {
                        let mut v = cfg.look.clone();
                        v.preset(i);
                        (name.to_string(), v == cfg.look, Act::Set(Rc::new(move |c| c.look.preset(i))))
                    })
                    .collect::<Vec<_>>(),
            );
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
        }
        Page::Motion => {
            l.section("Taskbar movement");
            l.pick("Show and hide", "Hover to preview", picks!(cfg.look.transition, look.transition; "Wave"=>0, "Slide"=>1, "Fade"=>2, "Zoom"=>3));
            l.pick("Duration", "Relative to speed", picks!(cfg.look.pace,look.pace;"75%"=>75,"100%"=>100,"140%"=>140));
            l.pick("Delay", "Before movement", picks!(cfg.look.delay,look.delay;"None"=>0,"50 ms"=>50,"100 ms"=>100));
            l.pick("Bounce", "Bar movement", picks!(cfg.look.bounce,look.bounce;"Off"=>0,"Auto"=>1,"Extra"=>2));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Tray => {
            l.section("Background apps");
            l.note("Open Quick controls to see all available app icons. Right-click an icon for its app menu.");
            l.button("Refresh icons", "Ask apps to register their icons again", "Refresh", Act::RefreshTray);
        }
        Page::Desktop => {
            l.section("Display");
            l.toggle("Brightness slider", "For supported displays", !cfg.look.hide_brightness, |c| c.look.hide_brightness ^= true);
            l.section("Devices");
            let order: Vec<_> = cfg.look.wide.iter().copied().filter(|&id| id < 3).collect();
            for (id, label) in ["Network", "Bluetooth", "Sound"].into_iter().enumerate() {
                let pos = order.iter().position(|&i| i == id);
                let mut actions = vec![];
                if let Some(j) = pos {
                    for (name, dest) in [("Earlier", j.saturating_sub(1)), ("Later", (j + 1).min(order.len() - 1))] {
                        if j != dest {
                            actions.push((name.to_owned(), false, Act::Set(Rc::new(move |c| {
                                let v = &mut c.look.wide;
                                v.retain(|&i| i < 3);
                                if v.len() > j.max(dest) {
                                    v.swap(j, dest);
                                    c.look.custom_device_order = true;
                                }
                            }))));
                        }
                    }
                }
                actions.push((if pos.is_some() { "Hide" } else { "Show" }.to_owned(), false, Act::Set(Rc::new(move |c| {
                    c.look.custom_device_order = true;
                    let v = &mut c.look.wide;
                    if v.contains(&id) { v.retain(|&i| i != id) } else { v.push(id) }
                }))));
                let status = pos.map_or("Hidden".to_owned(), |j| format!("Position {}", j + 1));
                l.choose(label, &status, &actions);
            }
        }
        Page::Bar => {
            l.section("Layout editor");
            l.pick("System widgets", "Group or separate when locked", picks!(cfg.look.shared_strip,look.shared_strip;"Separate pills"=>false,"Shared strip"=>true));
            l.note(if cfg.bar.locked {
                "Use these controls while locked. Right-click Start to unlock dragging."
            } else {
                "Right-click a widget to edit it. Lock the taskbar when you finish."
            });
            l.toggle("Three zones", "Drag widgets across the bar", cfg.look.zones, |c| c.look.zones ^= true);
            l.pick("Spacing", "Between widgets", picks!(cfg.look.gap,look.gap;"4"=>4,"6"=>6,"8"=>8,"10"=>10,"14"=>14));
            let visible: Vec<_> = cfg.bar.order.iter().copied().filter(|i| !matches!(*i, Island::ShowDesktop | Island::Tray) && !(*i == Island::Pill && cfg.look.hide_pill)).collect();
            let len = visible.len();
            if len > 0 {
                let pos = cfg.look.edit % len;
                let i = visible[pos];
                l.choose(
                    "Edit widget",
                    island_name(i),
                    &[("Previous".into(), false, Act::Set(Rc::new(move |c| c.look.edit = (pos + len - 1) % len))), ("Next".into(), false, Act::Set(Rc::new(move |c| c.look.edit = (pos + 1) % len)))],
                );
                if cfg.look.zones {
                    l.choose(
                        "Position",
                        island_name(i),
                        &["Left", "Centre", "Right"]
                            .into_iter()
                            .enumerate()
                            .map(|(z, s)| {
                                (
                                    s.to_string(),
                                    cfg.look.zone(i) == z as u8,
                                    Act::Set(Rc::new(move |c| {
                                        c.look.align.insert(i, z as u8);
                                    })),
                                )
                            })
                            .collect::<Vec<_>>(),
                    );
                }
                let neighbours = visible.iter().enumerate().filter(|(_, other)| cfg.look.zone(**other) == cfg.look.zone(i)).map(|(index, other)| (index, *other)).collect::<Vec<_>>();
                let here = neighbours.iter().position(|(_, other)| *other == i).unwrap_or(0);
                if neighbours.len() > 1 {
                    let buttons = [("Earlier", here.saturating_sub(1)), ("Later", (here + 1).min(neighbours.len() - 1))].map(|(text, j)| {
                        let (newpos, other) = neighbours[j];
                        (
                            text.to_string(),
                            false,
                            Act::Set(Rc::new(move |c| {
                                let items = &mut c.bar.order;
                                if let (Some(a), Some(b)) = (items.iter().position(|p| *p == i), items.iter().position(|p| *p == other)) {
                                    items.swap(a, b);
                                    c.look.edit = newpos;
                                }
                            })),
                        )
                    });
                    l.choose("Order", island_name(i), &buttons);
                }
                let f = cfg.look.finish.get(&i).copied().unwrap_or_default();
                macro_rules! style{($title:expr,$field:ident,$($name:expr=>$v:expr),+)=>{l.choose($title,island_name(i),&[$(($name.into(),f.$field==$v,Act::Set(Rc::new(move |c|c.look.finish.entry(i).or_default().$field=$v)))),+]);}}
                style!("Colour",color,"Auto"=>0,"Accent"=>1,"Ice"=>2,"Iris"=>3);
                style!("Corners",radius,"Square"=>0,"Soft"=>10,"Round"=>255);
                style!("Outline",border,"Off"=>0,"Fine"=>1,"Bold"=>3);
                style!("Glass tint",opacity,"Auto"=>0,"40%"=>40,"70%"=>70,"95%"=>95);
            }
        }
        Page::Widgets => {
            l.section("Media and Home");
            l.toggle("Centre pill", "Show media, alerts and timers", !cfg.look.hide_pill, |c| c.look.hide_pill ^= true);
            l.toggle("Home popup", "Open Home when clicking the pill", !cfg.look.hide_home, |c| c.look.hide_home ^= true);
            l.section("Widgets");
            l.note(if cfg.bar.locked { "Right-click Start to unlock the taskbar for dragging and editing widgets." } else { "Drag widgets to rearrange them. Right-click a widget to edit it." });
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray) {
                let on = cfg.bar.order.contains(&i);
                l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
            }
            if cfg.bar.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
        }
        Page::Behaviour => {
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            l.pick(
                tr("Hide by itself"),
                tr("Touch the screen edge to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                _ if cfg.look.hide_pill => l.note("Touch the screen edge to bring the bar back."),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            l.section(tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.button("Icon movement", "Choose Still, Lift or Enlarge", "Dock and Start", Act::Open(What::Settings(Page::Dock)));
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section("Start menu");
            l.start_marks(cfg.look.start_mark);
            l.pick("App menus", if cfg.look.actions_first { "Show files after app actions" } else { "Show files above app actions" }, picks!(cfg.look.actions_first,look.actions_first;"Files first"=>false,"Actions first"=>true));
            l.pick("App icons", "Size in pixels", picks!(cfg.look.start_icon,look.start_icon;"20"=>20,"24"=>24,"28"=>28,"32"=>32,"40"=>40));
            l.pick("Columns", "Pinned and all apps", picks!(cfg.look.start_cols,look.start_cols;"4"=>4,"5"=>5,"6"=>6,"7"=>7,"8"=>8));
            l.button("Windows Start pins", &st.pin_result, "Import again", Act::ImportPins);
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "Start and app menus", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle("SmoothLite banners", "Read Windows notifications locally and show them above panels", cfg.alerts.banners, |c| c.alerts.banners ^= true);
            if cfg.alerts.banners {
                use smooth_platform::desktop_alerts::Status;
                match st.listener {
                    Status::Ready => l.note("Access allowed. Check delivery before silencing Windows. Banners replace the notification pill and code suggestions."),
                    Status::Partial => l.note("Some senders are unreadable or unidentified. Keep Windows alerts on for them."),
                    Status::Checking => l.note("Checking Windows notification access. Keep Windows alerts on."),
                    Status::Quiet => l.note("Windows is limiting notifications. Banners and sound are paused, including priority alerts."),
                    Status::Denied => {
                        l.button("Access needed", "Request local notification access", "Allow access", Act::AlertAccess);
                        l.button("If Windows denied access", "Check notification privacy permissions", "Open settings", Act::Url("ms-settings:privacy-notifications".into()));
                    }
                    Status::Unavailable => l.button("Banners unavailable", "Restore Windows banners and sound", "Retry", Act::RetryAlerts),
                }
                l.toggle("Show message text", "May reveal private messages and login codes", cfg.alerts.banner_text, |c| c.alerts.banner_text ^= true);
                l.toggle("Ripple chime", "Play once for a group of new banners", cfg.alerts.chime, |c| c.alerts.chime ^= true);
                if matches!(st.listener, Status::Ready | Status::Partial) && !cfg.alerts.do_not_disturb && !st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none()) {
                    l.button("Preview Ripple", "Plays once at the current volume", "Listen", Act::ListenRipple);
                }
                if st.banners.sound_failed {
                    l.note("Ripple could not play. Check audio output or restore Windows sound.");
                }
                l.button("Windows notifications", "Windows controls each app separately", "Open settings", Act::Url("ms-settings:notifications".into()));
                l.note("Keep notifications and Notification Center on. After testing each app, turn off its Windows banners and sound to avoid duplicates. Restore both if SmoothLite stops or loses access. Keep critical alerts on Windows.");
            } else {
                l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
                l.note("If you silenced apps in Windows, restore their banners and sound in Windows notification settings.");
            }
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            if !cfg.alerts.banners {
                l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            }
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            if cfg.alerts.banners {
                let mut seen = std::collections::HashSet::new();
                for n in &st.notes {
                    if n.aumid.is_empty() || cfg.alerts.muted.contains(&n.aumid) || !seen.insert(n.aumid.as_str()) {
                        continue;
                    }
                    let id = n.aumid.clone();
                    let name = if n.app.is_empty() { st.app_name(&id) } else { n.app.clone() };
                    l.button(
                        &name,
                        "Use Windows alerts only",
                        "Mute in SmoothLite",
                        Act::Set(Rc::new(move |c| {
                            if !c.alerts.muted.contains(&id) {
                                c.alerts.muted.push(id.clone());
                            }
                        })),
                    );
                }
            }
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied && !cfg.alerts.banners {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            if !cfg.alerts.banners {
                l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
            }
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits"));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
                (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
                (false, _, true) => (Claude::Off, tr("Nothing is read")),
                _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            ways.retain(|w| w.1 != Claude::App || st.found.claude);
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(tr("Login codes are forgotten when Smooth closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note("Update checks are manual. Weather, calendars and GitHub activity use the network when enabled.");
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            l.button(concat!("Smooth Lite ", env!("CARGO_PKG_VERSION")), "DA-ASH0/SmoothLite on GitHub", "Check for updates", Act::Open(What::Update));
            l.note("Checks are manual. Only published stable releases appear here. Changes on GitHub’s main branch arrive with the next release.");
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

fn preview(ui: &mut Ui, a: Rect) {
    use smooth_core::color::{rgb, Color, Palette};
    let st = ui.st;
    let cfg = st.sample.as_ref().unwrap_or(&st.cfg);
    let look = &cfg.look;
    let dark = match look.theme {
        Theme::Auto => st.look.dark,
        Theme::Dark => true,
        _ => false,
    };
    let accent = if look.accent == "windows" { st.look.accent.map(rgb) } else { Color::parse(&look.accent) }.unwrap_or(st.accent);
    let c = Palette::new(dark, accent, look.tint);
    let base = if dark { rgb(0x101218) } else { rgb(0xeff3fa) };
    let bg = base.mix(
        accent,
        if look.glass == Glass::Solid {
            0.02
        } else if look.glass == Glass::Live {
            0.19
        } else {
            0.11
        },
    );
    ui.p.fill(a, 14., bg);
    let label = match look.transition {
        1 => "Slide",
        2 => "Fade",
        3 => "Zoom",
        _ => "Wave",
    };
    let draft = st.draft(Field::Font);
    let sample_font = st.drafts.contains_key(&Field::Font) && draft != look.font;
    if sample_font {
        ui.p.shared().set_family(draft);
    }
    let head = format!(
        "{}   /   {}   /   {:?}   /   {:?}   /   {} px   /   {}% tint",
        if sample_font || st.sample.is_some() { "Preview" } else { "Current" },
        label,
        look.style,
        look.speed,
        cfg.bar.icon_size as u32,
        (look.tint * 100.).round() as u32
    );
    ui.text(&head, rect(a.x + 14., a.y + 3., a.w - 26., 20.), 11., 600, c.text);
    let time = if st.look.animations { st.sample_time.elapsed().as_secs_f32() } else { 2. };
    let rate = match look.speed {
        MotionSpeed::Relaxed => 0.76,
        MotionSpeed::Snappy => 1.35,
        _ => 1.,
    };
    let mut pieces = Vec::new();
    let mut grouped = false;
    for piece in &cfg.bar.order {
        if cfg.bar.locked && look.shared_strip && super::bar::metric(*piece) {
            if !grouped {
                pieces.push((*piece, "Metrics"));
                grouped = true;
            }
            continue;
        }
        let text = match piece {
            Island::Cpu => "CPU",
            Island::Memory => "RAM",
            Island::Network => "Net",
            Island::Apps => "Apps",
            Island::Status => "12:45",
            Island::Tray => continue,
            Island::Ai => "AI",
            Island::Pill if look.hide_pill => continue,
            Island::Pill if look.hide_home => "Media",
            Island::Pill => "Home",
            Island::Disk => {
                if cfg.bar.disk == DiskShows::Free {
                    "SSD"
                } else {
                    "I/O"
                }
            }
            Island::Github => "Git",
            Island::Wallpaper => "Art",
            Island::ScreenTime => "Time",
            Island::ShowDesktop => "Desk",
        };
        pieces.push((*piece, text));
    }
    if cfg.bar.edge == Edge::Top {
        ui.p.fill(rect(a.x + 16., a.y + 23., a.w - 32., 1.), 0., c.accent);
    }
    if cfg.bar.floating_panels && st.sample.as_ref().is_some_and(|s| s.bar.floating_panels != st.cfg.bar.floating_panels) {
        ui.p.fill(rect(a.right() - 78., a.y + 7., 58., 13.), 5., c.accent);
    }
    pieces.sort_by_key(|(i, _)| look.zone(*i));
    let step = (a.w - 20.) / (pieces.len().max(1) as f32 + if look.zones { 1. } else { 0. });
    let size = match cfg.general.size {
        Size::Small => 0.88,
        Size::Normal => 1.,
        Size::Large => 1.1,
        Size::Larger => 1.18,
    };
    for (i, (piece, t)) in pieces.iter().enumerate() {
        let f = look.finish.get(piece).copied().unwrap_or_default();
        let time = (time - look.delay as f32 / 1000.) * 100. / look.pace.clamp(60, 160) as f32;
        let dt = (time * rate - if look.transition == 0 { i as f32 * 0.022 } else { 0. }).max(0.);
        let u = ((dt - 0.15) / 0.31).clamp(0., 1.) - ((dt - 0.69) / 0.4).clamp(0., 1.);
        let k = if look.bounce == 2 || look.bounce == 1 && look.style == MotionStyle::Springy {
            u * u * (3. - 2. * u) - (if look.bounce == 2 { 0.24 } else { 0.125 }) * (u * std::f32::consts::PI).sin()
        } else {
            u * u * (3. - 2. * u)
        };
        let x = a.x + 10. + step * (i as f32 + 0.5 + if look.zones { look.zone(*piece) as f32 * 0.5 } else { 0. });
        let pose = crate::overlay::transition(look.transition, if cfg.bar.edge == Edge::Bottom { 23. } else { -23. }, (a.cx() - x) * 0.16, 0.65);
        let z = (1. + (pose.scale - 1.) * k) * size;
        let w = (step - look.gap.clamp(2, 18) as f32 * 0.65).max(1.) * z.min(1.);
        let y = a.y + 50. + pose.y * k;
        if k >= 0.97 {
            continue;
        }
        let r = rect(x + pose.x * k - w * 0.5, y - 18. * z, w, 36. * z);
        let rad = (16. * z).min(f.radius as f32);
        let col = match f.color {
            2 => rgb(0x56b9ee),
            3 => rgb(0xac82ef),
            _ => accent,
        };
        let tint = if f.opacity == 0 { look.tint } else { f.opacity as f32 / 100. };
        let fill = base.mix(col, if f.color == 0 { 0.05 + 0.14 * tint } else { 0.32 }).mix(bg, 1. - (1. - k) * tint);
        let surface = |q: Rect| {
            ui.p.fill(q, rad, fill.mix(c.text, 0.10 * f.border.min(3) as f32));
            ui.p.fill(q.inset(1., 1.), (rad - 1.).max(0.), fill);
        };
        let split = *piece == Island::Apps && look.dock == Dock::Split && r.w > 44.;
        if split {
            surface(rect(r.x, r.y, r.w * 0.38, r.h));
            surface(rect(r.x + r.w * 0.38 + 4., r.y, r.w * 0.62 - 4., r.h));
        } else {
            surface(r);
        }
        if *t == "Apps" {
            let d = (cfg.bar.icon_size * 0.57).min(step / 4.5) * z;
            for j in -1..=1 {
                let b = if j == 0 && cfg.bar.magnify { d * 1.22 } else { d };
                let mid = if split { r.x + r.w * [0.19, 0.56, 0.80][(j + 1) as usize] } else { r.cx() + (j as f32) * (d + 4.) };
                let lift = if j == 0 && look.lift_icons && !cfg.bar.magnify && st.look.animations { 2. } else { 0. };
                ui.p.fill(rect(mid - b / 2., y - b / 2. - lift, b, b), b * 0.27, [c.accent, c.text, c.accent][(j + 1) as usize].mix(bg, k));
            }
        } else {
            let text = if *t == "12:45" && cfg.general.clock == Clock::H12 {
                "12:45 PM".into()
            } else {
                t.to_string()
            };
            ui.center(&text, r, (11.5 * z).min(w / ((text.len() as f32) * 0.63)), 600, c.text.mix(bg, k));
        }
    }
    if sample_font {
        ui.p.shared().set_family(&look.font);
    }
}
