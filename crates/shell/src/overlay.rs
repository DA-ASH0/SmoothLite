//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views::{self, topic};
use crate::win;
use smooth_compose::parts::{Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer, Thumbs};
use smooth_core::config::{Edge, Island, StartEffect};
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::taskbar::Strip;
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
}

impl Panel {
    pub fn quick_origin(&self, monitor: isize) -> Option<Rect> {
        (self.monitor == monitor && matches!(self.what, What::Quick(Quick::Main))).then_some(self.from)
    }
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
}

/// Which island a panel grows out of, if it does.
pub fn grows_from(st: &State, w: &What) -> Option<Island> {
    if matches!(w, What::Start) || st.cfg.bar.floating_panels || st.cfg.look.hide_pill && panel_owner(w) == Some(Island::Pill) {
        None
    } else {
        panel_owner(w)
    }
}

/// The island that normally expands, even when the panel is set to float.
pub fn panel_owner(w: &What) -> Option<Island> {
    match w {
        What::Home | What::Start | What::Code | What::Clips | What::Shot | What::Update => Some(Island::Pill),
        What::Quick(Quick::Background) => None,
        What::Quick(_) | What::QuickUpdate => Some(Island::Status),
        _ => None,
    }
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Start | What::Settings(_) | What::Welcome(_) | What::Switcher)
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Clone)]
pub enum Tooltip {
    Fixed(Panel),
    Status { monitor: isize },
}

impl Tooltip {
    /// Resolve after the bar has repainted. Do not replay hover or request a
    /// network refresh. A missing control or a different display gets no tip.
    pub fn resolve(&self, monitor: isize, status: Option<&Surface>) -> Option<Panel> {
        match self {
            Self::Fixed(p) if p.monitor == monitor => Some(p.clone()),
            Self::Status { monitor: owner } if *owner == monitor => {
                let bar = status.filter(|s| s.what == What::Island(Island::Status))?;
                let spot = bar.page.out.spots.iter().find(|s| matches!(s.act, Act::Toggle(What::Quick(Quick::Main))))?;
                let text = spot.tip.as_ref().filter(|t| !t.is_empty())?;
                Some(Panel { what: What::Tip(text.clone()), monitor, from: spot.r.offset(bar.rect.x, bar.rect.y) })
            }
            _ => None,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    // Only the foreground panel owns keyboard input. An inactive Settings
    // window keeps its own surface, native target and scroll position.
    pub parked_settings: Option<Panel>,
    pub settings_field: Option<Field>,
    pub settings_scroll: Option<f32>,
    pub settings_hidden: bool,
    /// Logical offsets relative to each display. Never persisted as desktop pixels.
    pub settings_positions: std::collections::HashMap<isize, (f32, f32)>,
    pub menu: Option<Panel>,
    pub tip: Option<Tooltip>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// An island under the pointer while it is being dragged, and the pointer's place.
    pub held: Option<(Island, f32)>,
    pub cargo: Option<Cargo>,
}

impl Shown {
    pub fn settings_menu(&self) -> bool {
        matches!(self.menu.as_ref().map(|m| &m.what), Some(What::Menu(Menu::SettingsPrompt(..) | Menu::SettingsPages(_))))
    }

    pub fn transient(&self) -> Option<&Panel> {
        self.panel.as_ref().filter(|p| !matches!(p.what, What::Settings(_) | What::Welcome(_)))
    }

    pub fn watches_clicks(&self, revealed: Option<isize>, pending: bool) -> bool {
        pending || revealed.is_some() || self.transient().is_some() || self.menu.is_some()
    }

    pub fn dismisses(&self, h: isize, windows: impl IntoIterator<Item = (isize, Option<isize>)>) -> bool {
        let prompt = self.settings_menu();
        !windows.into_iter().any(|(input, settings)| input == h || prompt && settings == Some(h))
    }

    pub fn suspend_field(&mut self, field: &mut Option<Field>) {
        if matches!(self.panel.as_ref().map(|p| &p.what), Some(What::Settings(_))) {
            self.settings_field = field.take();
        }
    }

    pub fn holds_bar(&self, id: isize) -> bool {
        self.transient().is_some_and(|p| p.monitor == id && !matches!(p.what, What::Shot | What::Switcher))
            || self.menu.as_ref().is_some_and(|m| m.monitor == id && !self.settings_menu())
    }


    pub fn settings(&self) -> Option<&Panel> {
        self.panel.as_ref().filter(|p| matches!(p.what, What::Settings(_))).or(self.parked_settings.as_ref())
    }

    pub fn present(&mut self, p: Panel) {
        if matches!(p.what, What::Settings(_)) {
            self.parked_settings = None;
            self.settings_hidden = false;
            self.settings_field = None;
            self.settings_scroll = Some(0.);
        } else {
            self.dismiss(false);
        }
        self.panel = Some(p);
    }

    pub fn resume_settings(&mut self) -> Option<isize> {
        let p = self.parked_settings.take()?;
        let monitor = p.monitor;
        self.panel = Some(p);
        Some(monitor)
    }

    pub fn dismiss(&mut self, explicit: bool) -> Option<Panel> {
        let p = self.panel.take()?;
        if matches!(p.what, What::Settings(_)) {
            if explicit {
                self.settings_field = None;
                self.settings_scroll = None;
            } else {
                self.parked_settings = Some(p.clone());
            }
        }
        Some(p)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Settings,
    Menu,
    Sheet,
    Pop,
    Bar(Island),
}

/// Settings has its own non-topmost target. No desktop-sized input window or curtain.
struct SettingsWindow {
    h: isize,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    bounds: Option<Rect>,
}

// Do not accept a requested rectangle until Windows confirms it. Even
// after an unsuccessful move the native bounds may have changed.
fn confirmed_position(want: Rect, center: Rect, mut place: impl FnMut(Rect) -> bool) -> Option<Rect> {
    [want, want, center].into_iter().find(|&r| place(r))
}

impl SettingsWindow {
    fn new(gfx: &Gfx) -> Result<Self> {
        let h = win::settings_window()?;
        let create = || -> Result<Self> {
            let target = unsafe { gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(h), false)? };
            let root = gfx.compositor.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            Ok(Self { h, _target: target, root, bounds: None })
        };
        create().inspect_err(|_| win::destroy(h))
    }

    fn place(&mut self, want: Rect, center: Rect, m: &Monitor, radius: i32) -> Result<Option<Rect>> {
        if self.bounds == Some(want) { return Ok(Some(want)); }
        let Some(r) = confirmed_position(want, center, |r| {
            win::place_settings(self.h, m.x + r.x as i32, m.y + r.y as i32, r.w as i32, r.h as i32)
        }) else {
            self.bounds = None;
            win::visible(self.h, false);
            return Ok(None);
        };
        self.root.SetOffset(windows_numerics::Vector3 { X: -r.x, Y: -r.y, Z: 0. })?;
        if self.bounds.is_none_or(|old| old.w != r.w || old.h != r.h) {
            win::region(self.h, (0, 0), &[(0, 0, r.w as i32, r.h as i32, radius)]);
        }
        if self.bounds.is_none() { win::visible(self.h, true); }
        self.bounds = Some(r);
        Ok(Some(r))
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        crate::uia::forget(self.h);
        win::destroy(self.h);
    }
}

pub struct Overlay {
    settings: Option<SettingsWindow>,
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    panels: ContainerVisual,
    touch: Touch,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    thumbs: Thumbs,
    thumbs_at: Option<Instant>,
    thumbs_for: Vec<(isize, Rect)>,
    strip: Option<Strip>,
    strip_at: Option<Instant>,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    banners: Vec<Surface>,
    pop: Option<Surface>,
    preferences: Option<Surface>,
    pub placement_failed: bool,
    pub recentered: bool,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    tip: Option<Surface>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// Drag previews fading out after a drop, and when to remove them.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Only one screenshot can own the pill. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    hide_at: Option<Instant>,
    reveal_at: Option<Instant>,
}

/// A second press can beat the next compositor cleanup deadline.
pub(crate) fn remove_closing_start(panels: &ContainerVisual, leaving: &mut Vec<(Surface, Option<Carrier>)>) -> Result<()> {
    while let Some(i) = leaving.iter().position(|(s, _)| s.what == What::Start) {
        panels.Children()?.Remove(&leaving[i].0.glass.root)?;
        leaving.swap_remove(i);
    }
    Ok(())
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        let scale = m.scale * st.cfg.general.size.factor();
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            settings: None,
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            show,
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
            bars,
            panels,
            touch,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st))?,
            wall: None,
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(show),
            thumbs_at: None,
            thumbs_for: vec![],
            strip: None,
            strip_at: None,
            bar: vec![],
            carriers: vec![],
            banners: vec![],
            pop: None,
            preferences: None,
            placement_failed: false,
            recentered: false,
            sheet: None,
            menu: None,
            tip: None,
            cargo: None,
            target: None,
            leaving: vec![],
            fading_drags: vec![],
            shot_flight: None,
            held: None,
            region: vec![],
            side: Side::Here,
            alone: false,
            unseen: false,
            kept_off: false,
            hide_at: None,
            reveal_at: None,
        };
        win::visible(show, true);
        win::visible(input, true);
        Ok(o)
    }
    fn shadow(st: &State) -> f32 {
        if st.pal.dark {
            1.0
        } else {
            0.55
        }
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    /// Pixels of the desktop as units of the interface on this screen.
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }

    /// Glass made of a blurred picture of the wallpaper; `None` for live blur or a plain colour.
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => Backdrop::Live,
        };
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st))?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.preferences, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            s.redo(&cx, &self.style)?;
        }
        for s in &mut self.banners { s.redo(&cx, &self.style)?; }
        self.target = None;
        Ok(())
    }

    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.strip = None;
            self.strip_at = None;
            return;
        }
        let height = (layout::strip(st) * self.scale).round() as i32;
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, st.cfg.bar.edge == Edge::Top, height);
        self.strip_at = Some(Instant::now());
    }
    /// Re-apply the reserved strip if Explorer dropped it from this screen's work area.
    pub fn check_strip(&mut self, st: &State) {
        if self.strip.is_none() || self.strip_at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        let height = (layout::strip(st) * self.scale).round() as i32;
        let top = st.cfg.bar.edge == Edge::Top;
        if smooth_platform::taskbar::work_area(self.m.id).is_some_and(|w| smooth_platform::taskbar::strip_uncovered(w, &self.m, top, height)) {
            self.reserve(st, true);
        }
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, ((layout::strip(st) + 4.0 - layout::MARGIN) * self.scale).round() as i32);
        match st.cfg.bar.edge {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
        self.strip_at = None;
    }

    pub fn prepare_reload<'a>(&'a mut self, st: &State, motion: Motion, batch: &mut Vec<crate::surface::Replacement<'a>>) -> Result<()> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain(self.preferences.iter_mut()) {
            batch.push(s.prepare_reload(&cx)?);
        }
        Ok(())
    }

    pub fn settings_handle(&self) -> Option<isize> {
        self.settings.as_ref().filter(|w| w.bounds.is_some()).map(|w| w.h)
    }
    pub fn owns(&self, h: isize) -> bool {
        self.input == h || self.settings_handle() == Some(h)
    }
    pub fn handle(&self, slot: Slot) -> isize {
        if slot == Slot::Settings { self.settings_handle().unwrap_or(self.input) } else { self.input }
    }
    pub fn input_origin(&self, slot: Slot) -> (i32, i32) {
        if slot == Slot::Settings {
            if let Some(r) = self.settings.as_ref().and_then(|w| w.bounds) { return (r.x as i32, r.y as i32); }
        }
        (self.input_bounds.0, self.input_bounds.1)
    }
    fn settings_area(&self, st: &State) -> Rect {
        let m = &self.m;
        let (l, t, r, b) = smooth_platform::taskbar::work_area(m.id).unwrap_or((m.x, m.y, m.x+m.w, m.y+m.h));
        let strip = layout::strip(st);
        let (mut x, mut y) = self.desktop_point(l, t);
        let (right, mut bottom) = self.desktop_point(r, b);
        x = x.max(0.);
        y = y.max(0.);
        if st.cfg.bar.edge == Edge::Top { y = y.max(strip); } else { bottom = bottom.min(self.ctx.h - strip); }
        rect(x, y, (right.min(self.ctx.w) - x).max(1.), (bottom.min(self.ctx.h) - y).max(1.))
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu) = (mine(&shown.panel), mine(&shown.menu));
        let panel = panel.filter(|p| !matches!(p.what, What::Settings(_)));
        let prefs = shown.settings().filter(|p| !shown.settings_hidden && p.monitor == self.m.id).cloned();
        let settings = prefs.is_some();
        let work = settings.then(|| self.settings_area(st));
        let pos = shown.settings_positions.get(&self.m.id).copied();
        if settings && self.settings.is_none() {
            let window = SettingsWindow::new(&self.gfx)?;
            self.settings = Some(window);
        } else if !settings && self.settings.is_some() {
            self.preferences = None;
            self.settings = None;
        }
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, &p.what)?, views::size(st, &sh, self.ctx, &p.what))));
        let mut places = layout::islands(st, &sh, &mut self.ctx, grown);
        if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                p.1.x = ((self.ctx.w - p.1.w) / 2.0).round();
            }
        }
        if let Some((i, x)) = shown.held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                p.1.x = x - p.1.w / 2.0;
            }
        }
        let bottom = st.cfg.bar.edge == Edge::Bottom;
        let edge = if bottom { (0.5, 1.0) } else { (0.5, 0.0) };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = std::mem::take(&mut self.bar);
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = shown.held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen => None,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    let refresh = views::bar::strip(st, *i) && dirty & (topic::LIMITS | topic::STATS | topic::CLOCK) != 0;
                    s.update(&cx, &what, *r, if refresh { topic::ALL } else { dirty }, spring)?;
                    if opens || held {
                        s.glass.lift(0.0, motion.feedback())?;
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    if *i == Island::Apps {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &what, *r, edge)?;
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.side.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else {
                        s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover())?;
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            s.glass.pop_out(motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet);
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1);
        let tray = self.surface(Slot::Bar(Island::Apps)).and_then(Surface::tray_button);
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            let r = match &p.what {
                What::Start => layout::start(st, cx.ctx, p.from, s),
                What::Quick(Quick::Background) => layout::background(st, cx.ctx, tray.unwrap_or(p.from), s),
                What::Settings(_) => layout::settings(cx.ctx, s, work.unwrap(), pos),
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Menu(Menu::SettingsPrompt(..)) if work.is_some() => layout::settings_prompt(work.unwrap(), p.from, s),
                What::Menu(Menu::SettingsPages(_)) if work.is_some() => layout::settings(cx.ctx, s, work.unwrap(), Some((p.from.x, p.from.y))),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                // Magnified apps reach above the bar.
                What::Tip(_) => layout::above(st, cx.ctx, p.from, s, if apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy())) { 19.0 } else { 9.0 }),
                w if st.cfg.bar.floating_panels && (panel_owner(w).is_some() || matches!(w, What::Weather | What::Widget(_) | What::Windows(_))) => layout::popover(st, cx.ctx, p.from, s),
                _ => layout::above(st, cx.ctx, p.from, s, 10.0),
            };
            if matches!(p.what, What::Windows(_) | What::Tip(_)) {
                layout::clear_tab(st, cx.ctx, r, tray)
            } else {
                r
            }
        };
        if panel.as_ref().is_some_and(|p| p.what == What::Start) {
            remove_closing_start(&self.panels, &mut self.leaving)?;
        }
        let tip = mine(&shown.picker).or_else(|| {
            shown.tip.as_ref()?.resolve(self.m.id, self.surface(Slot::Bar(Island::Status)))
        });
        let slots = [(&mut self.preferences, prefs, (0.5, 0.5)), (&mut self.pop, floating(&panel, false), edge), (&mut self.sheet, floating(&panel, true), (0.5, 0.5)), (&mut self.menu, menu, (0.0, 0.0)), (&mut self.tip, tip, edge)];
        let effect = st.cfg.look.start_effect;
        let slide = if bottom { 16. } else { -16. } * self.scale;
        let delay = self.reveal_at.map_or(Duration::ZERO, |t| t.saturating_duration_since(Instant::now()));
        let mut start_at = None;
        if let Some((_, apps)) = self.bar.iter_mut().find(|b| b.0 == Island::Apps) {
            let menu = panel.as_ref().filter(|p| p.what == What::Start).map(rect_of);
            apps.start_tab(&cx, menu, delay)?;
            start_at = Some((apps.rect.x + 5. + views::bar::slot(st) / 2., apps.rect.cy()));
        }
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Settings(_)) || matches!(p.what, What::Menu(_)) && s.what != p.what;
                    // From one app to the next the pointer is waiting for the pictures.
                    let quick = s.what == p.what || matches!((&s.what, &p.what), (What::Windows(_), What::Windows(_)));
                    if (s.what == What::Start) != (p.what == What::Start) {
                        s.glass.outline(p.what != What::Start)?;
                        s.glass.style(&self.style, &crate::surface::finish(st, &p.what))?;
                        let a = if p.what == What::Start { edge } else { anchor };
                        s.glass.set_anchor(a.0, a.1)?;
                    }
                    s.update(&cx, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| quick).or(motion.panel()) })?;
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    let anchor = if p.what == What::Start { edge } else { anchor };
                    let s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                    if matches!(p.what, What::Settings(_)) {
                        self.settings.as_ref().unwrap().root.Children()?.InsertAtTop(&s.glass.root)?;
                        s.glass.show()?;
                        *slot = Some(s);
                        continue;
                    }
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let at = match &p.what {
                        What::Start => start_at.unwrap_or_else(|| p.from.center_point()),
                        What::Menu(_) => (p.from.x, p.from.y),
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        _ => (p.from.cx(), if bottom { r.bottom() } else { r.y }),
                    };
                    let time = if p.what == What::Switcher { motion.popover().mul_f32(0.6) } else { motion.popover() };
                    let wait = if in_the_middle(&p.what) && p.what != What::Start { Duration::ZERO } else { self.reveal_at.map_or(Duration::ZERO, |t| t.saturating_duration_since(Instant::now())) };
                    let origin = (at.0 * self.scale, at.1 * self.scale);
                    if p.what == What::Start {
                        s.glass.outline(false)?;
                        let time = crate::surface::start_motion(motion, effect).start_open();
                        if effect == StartEffect::Grow {
                            s.glass.open_tab(origin, time, delay)?;
                        } else {
                            s.glass.grow_from(origin, time, delay, 1.)?;
                        }
                        if effect == StartEffect::Slide {
                            smooth_compose::glass::slide_y(&s.glass.root, slide, true, time, delay)?;
                        }
                    } else {
                        s.glass.pop_after(origin, time, wait)?;
                    }
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    if s.what == What::Start {
                        let time = crate::surface::start_motion(motion, effect).start_close();
                        if effect == StartEffect::Slide {
                            smooth_compose::glass::slide_y(&s.glass.root, slide, false, time, Duration::ZERO)?;
                        }
                        if effect == StartEffect::Grow {
                            s.glass.close_tab(time)?;
                        } else {
                            s.glass.shrink_to(time, 1.)?;
                        }
                    } else {
                        s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                    }
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        if let (Some(window), Some(sheet)) = (&mut self.settings, &mut self.preferences) {
            let center = layout::settings(cx.ctx, (sheet.rect.w, sheet.rect.h), work.unwrap(), None);
            let want = px(sheet.rect, self.scale);
            let radius = (crate::surface::corners(st, &sheet.what, sheet.rect.h) * self.scale) as i32;
            match window.place(want, px(center, self.scale), &self.m, radius)? {
                None => self.placement_failed = true,
                Some(actual) if actual != want => {
                    self.recentered = true;
                    sheet.update(&cx, &sheet.what.clone(), center, topic::POSITION, None)?;
                }
                _ => {}
            }
            if let Some(at) = shown.settings_scroll { sheet.page.restore_scroll(&cx, &sheet.what, at)?; }
        }
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        if st.banners.active() || !self.banners.is_empty() { self.arrange_banners(st, motion, dirty)?; }
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        Ok(())
    }

    // Separate passive surfaces, deliberately excluded from the input mask, keyboard slots
    // and activation logic. They share the same logical coordinates as actual flyouts.
    fn arrange_banners(&mut self, st: &State, motion: Motion, dirty: u32) -> Result<()> {
        let q = &st.banners;
        let mut wanted = Vec::new();
        if q.active() && q.monitor == self.m.id && !self.kept_off && self.cargo.is_none() {
            let obstacles = self
                .bar
                .iter()
                .filter(|(i, _)| self.side.shows(*i))
                .map(|(_, s)| s.rect)
                .chain([&self.pop, &self.sheet, &self.preferences, &self.menu, &self.tip].into_iter().flatten().map(|s| s.rect))
                .chain(self.leaving.iter().map(|(s, _)| s.rect));
            let count = q.ids().count();
            let slots = crate::banners::slots(self.settings_area(st), obstacles, count);
            let extra = count - slots.len();
            for (i, (r, id)) in slots.into_iter().zip(q.ids()).enumerate() {
                wanted.push((What::Banner(id, if i == 0 { extra } else { 0 }, r.h < crate::banners::HEIGHT), r));
            }
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let children = self.panels.Children()?;
        for i in (0..self.banners.len()).rev() {
            if !wanted.iter().any(|(w, _)| *w == self.banners[i].what) {
                children.Remove(&self.banners[i].glass.root)?;
                self.banners.remove(i);
            }
        }
        for (what, r) in wanted {
            if let Some(s) = self.banners.iter_mut().find(|s| s.what == what) {
                // Jump to safe coordinates before an expanding panel can obscure anything.
                s.update(&cx, &what, r, dirty, None)?;
            } else {
                let s = Surface::new(&cx, &self.style, size, &what, r, (0.5, 0.5))?;
                if motion.reduced {
                    s.glass.show()?;
                } else {
                    s.glass.pop_in(px(r, self.scale).center_point(), motion.popover())?;
                }
                children.InsertAtTop(&s.glass.root)?;
                self.banners.push(s);
            }
        }
        Ok(())
    }

    pub fn presented(&self) -> impl Iterator<Item = u32> + '_ {
        self.banners.iter().filter_map(|s| if let What::Banner(id, _, _) = s.what { Some(id) } else { None })
    }

    /// Cut short exits already in progress, including a previous menu branch.
    pub fn finish_dismissal(&mut self) {
        for (i, c) in &self.carriers {
            if !self.side.shows(*i) { let _ = c.stow(); }
        }
        for (s, carrier) in self.leaving.drain(..) {
            let _ = match carrier {
                Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
            };
        }
        self.reveal_at = None;
        let _ = self.touch.visual.SetOpacity(0.);
        if self.side == Side::Gone {
            self.hide_at = None;
            win::visible(self.show, false);
        }
    }

    pub fn dismissing(&self) -> bool {
        self.side == Side::Pill || self.closing() || self.hide_at.is_some()
    }

    pub fn closing(&self) -> bool {
        !self.leaving.is_empty()
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
                self.thumbs_for.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture.
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self, st: &State) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let r = if st.cfg.bar.edge == Edge::Bottom { rect(r.x, r.y, r.w, self.ctx.h - r.y) } else { rect(r.x, 0.0, r.w, r.bottom()) };
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// Drop the thumbnail composition device after a display or graphics reset and refresh any open preview.
    pub fn recover_thumbs(&mut self) {
        self.thumbs.recover();
        self.thumbs_for.clear();
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs_at = None;
        } else {
            self.thumbs_for = list;
            self.thumbs_at = Some(Instant::now());
        }
    }
    /// Rebuild thumbnails only when their composition device has been lost.
    pub fn check_thumbs(&mut self) {
        if !self.thumbs.healthy() {
            self.recover_thumbs();
        }
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand. They
    /// cannot travel with it: they go when it sets out, and come when it is there.
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        let now = Instant::now();
        let there = self.pop.as_ref().map_or(Duration::ZERO, |s| s.glass.left(now));
        let delay = if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover().max(there) };
        match plan_thumbs(&list, self.thumbs.shows(&list), self.thumbs_at, &self.thumbs_for, now, delay) {
            ThumbPlan::Clear => {
                self.thumbs.clear();
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Shown => {
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Keep => {}
            ThumbPlan::Wait(at) => {
                if !self.thumbs.any(&list) {
                    // The windows of another app, whose panel this was a moment ago.
                    self.thumbs.clear();
                }
                self.thumbs_for = list;
                self.thumbs_at = Some(at);
            }
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            let y = if st.cfg.bar.edge == Edge::Bottom { self.m.h - strip } else { 0 };
            v.push((0, y, self.m.w, y + strip, 0));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu].into_iter().flatten()) {
            if matches!(s.what, What::Settings(_)) { continue; }
            if let Some(tab) = s.tray_button() {
                let r = px(tab, k);
                v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
            }
            if let Some(join) = s.page.join() {
                join.input_rows(k, &mut v);
            }
            if let What::Island(i) = s.what {
                let r = px(self.to_the_edge(st, i, s.rect), k);
                v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
            }
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (crate::surface::corners(st, &s.what, s.rect.h) * k) as i32));
        }
        if v != self.region {
            let bounds = smooth_core::layout::input_bounds(&v, self.m.w, self.m.h);
            if bounds != self.input_bounds {
                win::place(self.input, self.m.x + bounds.0, self.m.y + bounds.1, bounds.2, bounds.3);
                self.input_bounds = bounds;
            }
            win::region(self.input, (bounds.0, bounds.1), &v);
            self.region = v;
        }
    }

    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar. The button for the
    /// desktop has all of its corner.
    fn to_the_edge(&self, st: &State, i: Island, r: Rect) -> Rect {
        let corner = i == Island::ShowDesktop && r.right() > self.ctx.w - layout::MARGIN - 1.0;
        let r = if corner { rect(r.x, r.y, self.ctx.w - r.x, r.h) } else { r };
        match st.cfg.bar.edge {
            Edge::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Edge::Top => rect(r.x, 0.0, r.w, r.cy()),
        }
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Settings, &mut self.preferences), (Slot::Menu, &mut self.menu)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Settings => self.preferences.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Settings => self.preferences.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    pub fn window_hit(&self, h: isize, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        if self.settings_handle() == Some(h) {
            let f = self.preferences.as_ref()?;
            let (x, y) = f.local(x, y)?;
            return Some((Slot::Settings, f.page.hit(x, y)));
        }
        self.hit(st, x, y)
    }

    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = vec![Slot::Menu, Slot::Sheet, Slot::Pop];
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let What::Island(i) = f.what else { return None };
                self.to_the_edge(st, i, f.rect).contains(x, y).then(|| ((x - f.rect.x).min(f.rect.w - 1.0), f.rect.h / 2.0))
            };
            let (lx, ly) = f.local(x, y).or_else(below)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }

    /// The pointer is over the apps, at `x` in units of the interface, or no longer there.
    pub fn magnify(&self, x: Option<f32>, motion: Motion) {
        let _ = match x {
            Some(x) => {
                let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
                self.lens.follow((x - left) * self.scale)
            }
            None => Ok(()),
        }
        .and_then(|_| self.lens.strength(x.is_some() as u8 as f32, motion.popover()));
    }
    pub fn lens_to(&self, x: f32) {
        let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
        let _ = self.lens.follow((x - left) * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        let dy = if st.cfg.bar.edge == Edge::Bottom { 76.0 } else { -76.0 } * self.scale;
        // The pill alone comes out from below itself.
        let far = |r: Rect| if self.alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let look = &st.cfg.look;
        let speed = look.pace.clamp(60, 160) as f32 / 100.;
        let tune = |s: Option<smooth_motion::Spring>| {
            s.map(|mut s| {
                s.omega /= speed;
                s.zeta = match look.bounce {
                    0 => 1.,
                    2 => 0.62,
                    _ => s.zeta,
                };
                s
            })
        };
        let delay = if motion.popover().is_zero() { Duration::ZERO } else { Duration::from_millis(look.delay as u64) };
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let dy = if s.tray_button().is_some() { dy + dy.signum() * views::bar::TAB_HEIGHT * self.scale } else { dy };
            let f = far(s.rect);
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone { 0.0 } else { ((x - s.rect.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let mode = st.cfg.look.transition;
                let after = delay + if mode == 0 { motion.wave(f - first) } else { Duration::ZERO };
                if mode == 0 && i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(transition(mode, dy, pull, 0.66 - 0.36 * near), tune(motion.emerge(near)), after, motion.content_out().mul_f32(speed))
            } else {
                // The furthest go first, the last one is where the pointer was.
                let mode = st.cfg.look.transition;
                let after = delay + if mode == 0 { motion.wave((last - f) * 0.4) } else { Duration::ZERO };
                longest = longest.max(after);
                c.leave(transition(mode, dy, pull * 0.6, 0.72), tune(motion.sink()), after, motion.popover().mul_f32(speed))
            };
        }
        longest + motion.popover().mul_f32(speed)
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        if side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= !was.shows(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        self.reveal_at =
            (side == Side::Here && !time.is_zero()).then(|| Instant::now() + Duration::from_millis(st.cfg.look.delay as u64) + motion.popover().mul_f32(st.cfg.look.pace.clamp(60, 160) as f32 / 160.));
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    pub fn keep_off(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.kept_off, on) != on {
            self.mask(st);
        }
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let _ = self.touch.at(x * self.scale, if st.cfg.bar.edge == Edge::Bottom { self.m.h as f32 } else { 0.0 }, time);
    }
    /// An island rises to meet the pointer.
    pub fn lift(&self, st: &State, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && (!up || matches!(s.what, What::Island(_)))) else { return };
        let dy = if st.cfg.bar.edge == Edge::Bottom { -3.0 } else { 3.0 } * self.scale;
        let _ = s.glass.lift(if up && !motion.reduced { dy.round() } else { 0.0 }, motion.follow());
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.pill() != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_place(st)?.offset(pill.x, pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.preferences, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            soon(s.tick(now));
        }
        for s in &mut self.banners { soon(s.tick(now)); }
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
                };
            }
            keep
        });
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }
        soon(self.thumbs_at);
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        next
    }
    pub fn raise(&self) {
        if self.side != Side::Gone {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        self.strip = None;
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[derive(Debug, PartialEq)]
enum ThumbPlan {
    Clear,
    Shown,
    Keep,
    Wait(Instant),
}

/// Decide whether live window previews need a new reveal timer. Repeated refreshes while a popover
/// is still opening must keep the first deadline instead of pushing it forward indefinitely.
fn plan_thumbs(list: &[(isize, Rect)], shown: bool, pending_at: Option<Instant>, pending_for: &[(isize, Rect)], now: Instant, delay: Duration) -> ThumbPlan {
    if list.is_empty() {
        return ThumbPlan::Clear;
    }
    if shown {
        return ThumbPlan::Shown;
    }
    if pending_at.is_some() && pending_for == list {
        return ThumbPlan::Keep;
    }
    ThumbPlan::Wait(now + delay)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bare_reveal_watches_outside_clicks_with_or_without_settings() {
        let mut shown = Shown::default();
        for settings in [false, true] {
            if settings {
                shown.present(Panel { what: What::Settings(Page::General), monitor: 4, from: rect(0., 0., 0., 0.) });
            }
            assert!(shown.watches_clicks(Some(4), false));
            assert!(shown.dismisses(99, [(10, Some(11))]));
            assert!(!shown.watches_clicks(None, false));
            assert!(shown.watches_clicks(None, true));
            let closed = Scene { away: true, used: shown.holds_bar(4), ..Default::default() };
            assert_eq!(Side::of(closed), Side::Gone);
            assert_eq!(Side::of(Scene { away: false, ..closed }), Side::Here);
            assert_eq!(Side::of(Scene { revealed: true, ..closed }), Side::Here);
        }
    }

    #[test]
    fn settings_does_not_hold_either_display_and_keeps_a_pending_field_under_start() {
        let mut shown = Shown::default();
        let settings = Panel { what: What::Settings(Page::General), monitor: 1, from: rect(0., 0., 0., 0.) };
        shown.present(settings.clone());
        shown.settings_scroll = Some(96.);
        assert!(!shown.holds_bar(1) && shown.transient().is_none());
        let mut field = Some(Field::Name);
        shown.suspend_field(&mut field);
        assert!(field.is_none());
        for what in [What::Start, What::Quick(Quick::Calendar), What::Quick(Quick::Wifi), What::Windows(String::new())] {
            shown.present(Panel { what, monitor: 2, from: settings.from });
            assert!(shown.holds_bar(2) && !shown.holds_bar(1));
            shown.dismiss(false);
            assert!(!shown.holds_bar(2));
        }
        assert_eq!(shown.resume_settings(), Some(1));
        assert_eq!(shown.settings(), Some(&settings));
        assert_eq!(shown.settings_scroll, Some(96.));
        assert_eq!(shown.settings_field, Some(Field::Name));
    }

    #[test]
    fn unrelated_nested_menu_dismisses_on_settings_but_confirmation_owns_its_click() {
        let windows = [(10, Some(11)), (20, None)];
        let mut shown = Shown::default();
        let menu = |m| Some(Panel { what: What::Menu(m), monitor: 2, from: rect(0., 0., 0., 0.) });
        shown.menu = menu(Menu::AppActions(Box::new(Menu::App(String::new()))));
        assert!(shown.holds_bar(2) && !shown.holds_bar(1));
        for h in [10, 20] { assert!(!shown.dismisses(h, windows.into_iter())); }
        for h in [11, 99] { assert!(shown.dismisses(h, windows.into_iter())); }
        shown.menu = menu(Menu::SettingsPrompt(SettingsCommand::Quit, false));
        assert!(!shown.holds_bar(2));
        assert!(!shown.dismisses(11, windows.into_iter()));
        assert!(shown.dismisses(99, windows.into_iter()));
    }

    #[test]
    fn settings_survives_focus_loss_start_and_other_panels_until_explicit_close() {
        let panel = |what| Panel { what, monitor: 7, from: rect(0., 0., 0., 0.) };
        let settings = panel(What::Settings(Page::Motion));
        let mut shown = Shown::default();
        shown.present(settings.clone());
        shown.dismiss(false);
        assert!(shown.panel.is_none());
        assert_eq!(shown.resume_settings(), Some(7));
        for other in [What::Start, What::Quick(Quick::Main), What::Switcher, What::Weather] {
            shown.present(panel(other.clone()));
            assert_eq!(shown.panel.as_ref().unwrap().what, other);
            assert_eq!(shown.settings(), Some(&settings));
            shown.dismiss(true);
            assert_eq!(shown.resume_settings(), Some(7));
            assert_eq!(shown.panel.as_ref(), Some(&settings));
        }
        shown.dismiss(true);
        assert!(shown.settings().is_none());
    }

    #[test]
    fn explicit_launch_replaces_parked_page_and_scroll_but_return_does_not() {
        let mut shown = Shown::default();
        let launch = |page| Panel { what: What::Settings(page), monitor: 3, from: rect(0., 0., 0., 0.) };
        shown.present(launch(Page::Search));
        shown.settings_scroll = Some(88.);
        shown.dismiss(false);
        shown.resume_settings();
        assert_eq!(shown.settings_scroll, Some(88.));
        shown.dismiss(false);
        shown.present(launch(Page::General));
        assert_eq!(shown.settings(), Some(&launch(Page::General)));
        assert_eq!(shown.settings_scroll, Some(0.));
        assert!(shown.parked_settings.is_none());
    }

    #[test]
    fn native_position_retries_then_centers_and_never_accepts_a_failed_move() {
        let want = rect(65., 121., 700., 550.);
        let center = rect(300., 200., 700., 550.);
        for success in 1..=4 {
            let mut attempts = vec![];
            let actual = confirmed_position(want, center, |r| {
                attempts.push(r);
                attempts.len() == success
            });
            assert_eq!(attempts, [want, want, center][..success.min(3)]);
            assert_eq!(actual, [Some(want), Some(want), Some(center), None][success - 1]);
        }
    }

    #[test]
    fn refreshes_do_not_starve_pending_window_previews() {
        let t0 = Instant::now();
        let delay = Duration::from_millis(180);
        let a = [(1, rect(10.0, 20.0, 160.0, 90.0))];
        let b = [(2, rect(10.0, 20.0, 160.0, 90.0))];

        assert_eq!(plan_thumbs(&a, false, None, &[], t0, delay), ThumbPlan::Wait(t0 + delay));
        // Another refresh arrives before the reveal deadline: keep the original deadline.
        assert_eq!(plan_thumbs(&a, false, Some(t0 + delay), &a, t0 + Duration::from_millis(80), delay), ThumbPlan::Keep);
        // Once shown on a healthy device, no extra timer is armed.
        assert_eq!(plan_thumbs(&a, true, None, &[], t0 + delay, delay), ThumbPlan::Shown);
        // Switching to another app reschedules for the new target.
        assert_eq!(plan_thumbs(&b, false, Some(t0 + delay), &a, t0 + Duration::from_millis(100), delay), ThumbPlan::Wait(t0 + Duration::from_millis(100) + delay));
        // If the preview device is lost (`shown == false`), a refresh schedules recovery immediately.
        assert_eq!(plan_thumbs(&a, false, None, &[], t0 + Duration::from_secs(5), delay), ThumbPlan::Wait(t0 + Duration::from_secs(5) + delay));
        assert_eq!(plan_thumbs(&[], false, Some(t0 + delay), &a, t0, delay), ThumbPlan::Clear);
    }
    #[test]
    fn start_respects_motion_preferences() {
        let mut motion = smooth_motion::Motion::default();
        assert!(motion.start_open().abs_diff(Duration::from_millis(225)) < Duration::from_micros(1));
        assert!(motion.start_close().abs_diff(Duration::from_millis(160)) < Duration::from_micros(1));
        motion.reduced = true;
        assert!(motion.start_open().is_zero() && motion.start_close().is_zero());
    }
    #[test]
    fn quick_updates_never_inherit_another_monitors_anchor() {
        let mut panel = Panel { what: What::Quick(Quick::Main), monitor: 2, from: smooth_core::rect(810., 4., 70., 28.) };
        assert_eq!(panel.quick_origin(2), Some(panel.from));
        assert_eq!(panel.quick_origin(1), None);
        panel.what = What::Quick(Quick::Calendar);
        assert_eq!(panel.quick_origin(2), None);
    }

    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for floating in [false, true, false] {
            st.cfg.bar.floating_panels = floating;
            assert!(in_the_middle(&What::Start));
            assert_eq!(grows_from(&st, &What::Start), None);
            for what in [What::Home, What::Clips, What::Code, What::Shot, What::Update] {
                assert_eq!(grows_from(&st, &what), (!floating).then_some(Island::Pill));
            }
            assert_eq!(panel_owner(&What::QuickUpdate), Some(Island::Status));
            assert_eq!(grows_from(&st, &What::QuickUpdate), (!floating).then_some(Island::Status));
            assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), (!floating).then_some(Island::Status));
            assert_eq!(grows_from(&st, &What::Widget(Island::Github)), None);
        }
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
}

// Shared end poses for arrival and departure. The carrier also animates opacity.
pub(crate) fn transition(mode: u8, dy: f32, pull: f32, zoom: f32) -> Away {
    match mode {
        1 => Away { x: 0., y: dy, scale: 1. },
        2 => Away { x: 0., y: 0., scale: 1. },
        3 => Away { x: 0., y: dy * 0.18, scale: 0.48 },
        _ => Away { x: pull, y: dy, scale: zoom },
    }
}
