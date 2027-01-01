//! What screen readers and other tools see: every screen is a small tree of groups with buttons,
//! switches, sliders and fields in them.
//!
//! The answers come from a copy of what is shown, made after every repaint, so a question never
//! has to wait for the program or look into it halfway through a change.
// The names of the constants come from Windows.
#![allow(non_upper_case_globals)]
use crate::app::App;
use crate::overlay::Slot;
use crate::state::{Act, Field, SettingsCommand, What};
use crate::surface::Place;
use crate::ui::Role;
use crate::win::{self, Ev};
use smooth_core::config::Island;
use smooth_core::Rect;
use smooth_platform::util::{hwnd, id as handle};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

/// What somebody wants from a place.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Press,
    Focus,
    Value(f32),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
enum DockAction {
    Background,
    App(String),
    Tray(usize, Option<Box<crate::ui::TrayKey>>),
}

/// Start, dock and menu places are recycled. Carry their lifetime and command through both
/// the COM provider and the event queue, even when the HWND stays the same.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub id: usize,
    generation: u64,
    start: bool,
    command: Option<crate::organize::Command>,
    dock: Option<DockAction>,
    wifi: Option<Box<crate::ui::WifiKey>>,
    audio: Option<crate::state::AudioControl>,
    action: Option<(std::mem::Discriminant<Act>, Option<SettingsCommand>, String)>,
}

impl Target {
    #[cfg(test)]
    fn new(id: usize, generation: u64, spot: Option<&crate::ui::Spot>) -> Self {
        Self::surface(id, generation, None, spot)
    }
    fn surface(id: usize, generation: u64, start: Option<u64>, spot: Option<&crate::ui::Spot>) -> Self {
        let menu = id >> 20 == surface_no(Slot::Menu);
        let command = spot.and_then(|s| match &s.act {
            Act::Organize(c) => Some(c.clone()),
            _ => None,
        });
        let action = spot.filter(|s| start.is_some() || menu || s.role == Role::Text || id >> 20 == surface_no(Slot::Settings)).map(|s| {
            let command = match s.act { Act::ConfirmSettings(cmd) => Some(cmd), _ => None };
            (std::mem::discriminant(&s.act), command, s.label.clone())
        });
        let dock = spot.and_then(|s| match &s.act {
            Act::Toggle(What::Quick(crate::state::Quick::Background)) => Some(DockAction::Background),
            Act::App(app) => Some(DockAction::App(app.clone())),
            Act::Tray(i) => Some(DockAction::Tray(*i, s.tray_key.clone())),
            _ => None,
        });
        Self { id, dock, wifi: spot.and_then(|s| s.wifi_key.clone()), audio: spot.and_then(|s| s.act.audio_control()), generation: start.unwrap_or(if menu { generation } else { 0 }), start: start.is_some(), command, action }
    }
    pub fn current_registration(&self, icons: &[smooth_platform::tray::Icon]) -> bool {
        match &self.dock {
            Some(DockAction::Tray(i, Some(key))) => icons.get(*i)
                .is_some_and(|icon| icon.available() && **key == crate::ui::TrayKey::from(icon)),
            Some(DockAction::Tray(_, None)) => false,
            _ => true,
        }
    }
    pub fn matches_surface(&self, generation: u64, start: Option<u64>, spot: &crate::ui::Spot) -> bool {
        *self == Self::surface(self.id, generation, start, Some(spot))
    }
    #[cfg(test)]
    fn matches(&self, generation: u64, spot: &crate::ui::Spot) -> bool {
        self.matches_surface(generation, None, spot)
    }
}

#[derive(Clone)]
struct Node {
    target: Target,
    id: usize,
    /// The group it is in; 0 for groups.
    parent: usize,
    name: String,
    role: Option<Role>,
    /// In pixels of the window.
    r: Rect,
    value: f32,
    text: Option<String>,
    secret: bool,
    hidden: bool,
}

#[derive(Default)]
struct Snap {
    origin: (i32, i32),
    nodes: Vec<Node>,
    focus: usize,
}
impl Snap {
    fn hit(&self, x: f32, y: f32) -> Option<&Node> {
        // Keep layer priority, but allow the raised dock button outside its pill.
        self.kids(0).find_map(|g| {
            let inside = g.r.contains(x, y);
            self.kids(g.id).rfind(|n| !n.hidden && (inside || n.target.dock == Some(DockAction::Background))
                && n.r.contains(x, y)).or_else(|| inside.then_some(g))
        })
    }
    fn node(&self, id: usize) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    fn kids(&self, id: usize) -> impl DoubleEndedIterator<Item = &Node> {
        self.nodes.iter().filter(move |n| n.parent == id)
    }
}

thread_local! {
    static SNAPS: RefCell<HashMap<isize, Rc<Snap>>> = RefCell::default();
    /// What was chosen in a list last time, so that a change is said once.
    static CHOSEN: RefCell<String> = RefCell::default();
}
fn snap(win: isize) -> Rc<Snap> {
    SNAPS.with_borrow(|s| s.get(&win).cloned().unwrap_or_default())
}

// Numbers for places: the surface, whether it is the scrolled part, and which one in it.
const GROUP: usize = 0x7ffff;
fn surface_no(s: Slot) -> usize {
    match s {
        Slot::Menu => 1,
        Slot::Settings => 64,
        Slot::Sheet => 2,
        Slot::Pop => 3,
        Slot::Bar(i) => 4 + Island::ALL.iter().position(|x| *x == i).unwrap_or(0),
    }
}
fn encode(s: Slot, p: Place) -> usize {
    let (body, n) = match p {
        Place::Chrome(n) => (0, n),
        Place::Body(n) => (1, n),
    };
    surface_no(s) << 20 | body << 19 | (n & 0x3ffff)
}
pub fn decode(id: usize) -> Option<(Slot, Place)> {
    let slot = match id >> 20 {
        1 => Slot::Menu,
        64 => Slot::Settings,
        2 => Slot::Sheet,
        3 => Slot::Pop,
        n => Slot::Bar(*Island::ALL.get(n.checked_sub(4)?)?),
    };
    let n = id & 0x3ffff;
    Some((slot, if id >> 19 & 1 == 1 { Place::Body(n) } else { Place::Chrome(n) }))
}

/// The menu is modal for automation just as it is for keyboard input.
pub fn available(menu: bool, slot: Slot) -> bool {
    !menu || slot == Slot::Menu
}

/// Copy what is shown now.
pub fn publish(a: &App) {
    let all = a.screens.iter().flat_map(|s| std::iter::once(s.input).chain(s.settings_handle()).map(move |h| (s, h))).map(|(s, h)| {
        let mut out = Snap { origin: (s.m.x, s.m.y), ..Default::default() };
        let slots = [Slot::Menu, Slot::Sheet, Slot::Settings, Slot::Pop].into_iter().chain(s.bar.iter().map(|b| Slot::Bar(b.0)));
        for slot in slots {
            if s.handle(slot) != h || !available(a.shown.menu.is_some(), slot) {
                continue;
            }
            let Some(f) = s.surface(slot).filter(|_| !matches!(slot, Slot::Bar(i) if !s.side.shows(i))) else { continue };
            if slot == Slot::Menu && !a.shown.menu.as_ref().is_some_and(|p| p.monitor == s.m.id && p.what == f.what) {
                continue;
            }
            let start = (f.what == What::Start).then_some(a.start_generation);
            if start.is_some() && (a.start_painted != a.start_generation || !a.shown.panel.as_ref().is_some_and(|p| p.what == What::Start && p.monitor == s.m.id)) {
                continue;
            }
            let group = surface_no(slot) << 20 | GROUP;
            let px = |r: Rect| crate::surface::px(r, s.scale);
            let node = Node { target: Target::surface(group, a.menu_generation, start, None), id: group, parent: 0, name: crate::views::title(&a.st, &f.what), role: None, r: px(f.rect), value: 0.0, text: None, secret: false, hidden: false };
            if slot == Slot::Menu {
                // Until a row is focused the menu group owns focus, never Start search.
                out.focus = group;
            }
            out.nodes.push(node.clone());
            for p in f.page.order() {
                let (Some(spot), Some(r)) = (f.page.spot(p), f.page.place(p)) else { continue };
                let field = match spot.act {
                    Act::Field(x) => Some(x),
                    _ => None,
                };
                let id = encode(slot, p);
                if field.is_some() && field == a.st.field {
                    out.focus = id;
                }
                let hidden = matches!(p, Place::Body(_)) && !f.page.in_view(r);
                out.nodes.push(Node {
                    target: Target::surface(id, a.menu_generation, start, Some(spot)),
                    id,
                    parent: group,
                    name: if spot.detail.is_empty() { spot.label.clone() } else { format!("{}, {}", spot.label, spot.detail) },
                    role: Some(spot.role),
                    r: px(r.offset(f.rect.x, f.rect.y)),
                    value: spot.value,
                    text: field.map(|x| if x == Field::WifiPassword { String::new() } else { a.st.draft(x).to_string() }),
                    secret: field == Some(Field::WifiPassword),
                    hidden,
                });
            }
        }
        if let Some((_, slot, p)) = a.focus.filter(|f| f.0 == h && available(a.shown.menu.is_some(), f.1)) {
            out.focus = encode(slot, p);
        }
        (h, Rc::new(out))
    });
    let all: HashMap<_, _> = all.collect();
    SNAPS.set(all);
    if a.shown.menu.is_some() {
        return;
    }
    // The keyboard stays in the field while the arrows move through a list: say what is chosen.
    let chosen = match a.panel() {
        Some(What::Start) if !a.st.start.error.is_empty() => Some(a.st.start.error.to_string()),
        Some(What::Start) => a.st.results.get(a.st.selected).map(|h| format!("{}, {}", h.title, h.kind)),
        Some(What::Clips) => a.st.clips.get(a.st.selected).and_then(|id| a.st.stash.get(*id)).map(crate::views::clips::title),
        Some(What::Switcher) => a.st.switch.get(a.st.selected).and_then(|h| a.st.wins.iter().find(|w| w.hwnd == *h)).map(|w| w.title.clone()),
        _ => None,
    };
    let chosen = chosen.unwrap_or_default();
    if CHOSEN.with_borrow(|c| *c != chosen) {
        announce(a, &chosen);
        CHOSEN.set(chosen);
    }
}
/// Say something that has no place of its own, such as a notification.
pub fn announce(a: &App, text: &str) {
    if text.is_empty() || !listening() {
        return;
    }
    if let Some(s) = a.screens.iter().find(|s| s.m.id == a.st.monitor) {
        let root: IRawElementProviderSimple = Root { win: s.input }.into();
        unsafe {
            let _ = UiaRaiseNotificationEvent(&root, NotificationKind_Other, NotificationProcessing_ImportantMostRecent, &BSTR::from(text), &BSTR::from("smooth"));
        }
    }
}
fn listening() -> bool {
    unsafe { UiaClientsAreListening().as_bool() }
}
/// The keyboard is somewhere else now.
pub fn focused(a: &App) {
    let Some((win, slot, p)) = a.focus else { return };
    if listening() {
        publish(a);
        let snapshot = snap(win);
        let Some(node) = snapshot.node(encode(slot, p)) else { return };
        let it: IRawElementProviderSimple = Item { win, target: node.target.clone() }.into();
        unsafe {
            let _ = UiaRaiseAutomationEvent(&it, UIA_AutomationFocusChangedEventId);
        }
    }
}
/// The window is about to go.
pub fn forget(win: isize) {
    if SNAPS.with_borrow_mut(|s| s.remove(&win)).is_some() {
        unsafe {
            UiaReturnRawElementProvider(hwnd(win), WPARAM(0), LPARAM(0), None);
        }
    }
}

pub fn answer(h: HWND, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    let win = handle(h);
    if l.0 as i32 != UiaRootObjectId || !SNAPS.with_borrow(|s| s.contains_key(&win)) {
        return None;
    }
    let root: IRawElementProviderSimple = Root { win }.into();
    Some(unsafe { UiaReturnRawElementProvider(h, w, l, &root) })
}

fn missing() -> Error {
    Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32))
}
/// "There is none" is not an error, but this is how it is said.
fn nothing<T>() -> Result<T> {
    Err(Error::empty())
}
fn on_screen(win: isize, r: Rect) -> UiaRect {
    let (ox, oy) = snap(win).origin;
    UiaRect { left: (ox as f32 + r.x) as f64, top: (oy as f32 + r.y) as f64, width: r.w as f64, height: r.h as f64 }
}
fn ask(win: isize, id: Target, a: Ask) {
    win::push(Ev::Ask(win, id, a));
    // The question may have come in the middle of waiting; look at the list again.
    win::nudge(win);
}

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
struct Root {
    win: isize,
}
impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        nothing()
    }
    fn GetPropertyValue(&self, p: UIA_PROPERTY_ID) -> Result<VARIANT> {
        Ok(match p {
            UIA_NamePropertyId => VARIANT::from(smooth_core::APP),
            UIA_ControlTypePropertyId => VARIANT::from(UIA_PaneControlTypeId.0),
            UIA_IsKeyboardFocusablePropertyId => VARIANT::from(true),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        unsafe { UiaHostProviderFromHwnd(hwnd(self.win)) }
    }
}
impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let s = snap(self.win);
        let to = match d {
            NavigateDirection_FirstChild => s.kids(0).next(),
            NavigateDirection_LastChild => s.kids(0).next_back(),
            _ => None,
        };
        to.map(|n| Item { win: self.win, target: n.target.clone() }.into()).ok_or(Error::empty())
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let mut w = RECT::default();
        unsafe { GetWindowRect(hwnd(self.win), &mut w)? };
        Ok(UiaRect { left: w.left as f64, top: w.top as f64, width: (w.right - w.left) as f64, height: (w.bottom - w.top) as f64 })
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root { win: self.win }.into())
    }
}
impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let zero = on_screen(self.win, Rect::default());
        let (x, y) = ((x - zero.left) as f32, (y - zero.top) as f32);
        let s = snap(self.win);
        s.hit(x, y).map(|n| Item { win: self.win, target: n.target.clone() }.into()).ok_or(Error::empty())
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let s = snap(self.win);
        s.node(s.focus).map(|n| Item { win: self.win, target: n.target.clone() }.into()).ok_or(Error::empty())
    }
}

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IInvokeProvider, IToggleProvider, ISelectionItemProvider, IRangeValueProvider, IValueProvider)]
struct Item {
    win: isize,
    target: Target,
}
impl Item {
    fn get<T>(&self, f: impl FnOnce(&Node) -> T) -> Result<T> {
        snap(self.win).node(self.target.id).filter(|n| n.target == self.target).map(f).ok_or_else(missing)
    }
    fn again(&self) -> Item {
        Item { win: self.win, target: self.target.clone() }
    }
    fn press(&self) -> Result<()> {
        self.request(Ask::Press)
    }
    fn request(&self, action: Ask) -> Result<()> {
        self.get(|_| ())?;
        ask(self.win, self.target.clone(), action);
        Ok(())
    }
}
impl IRawElementProviderSimple_Impl for Item_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }
    fn GetPatternProvider(&self, p: UIA_PATTERN_ID) -> Result<IUnknown> {
        let role = self.get(|n| n.role)?;
        match (p, role) {
            (UIA_InvokePatternId, Some(Role::Button | Role::Radio(_))) => IInvokeProvider::from(self.again()).cast(),
            (UIA_TogglePatternId, Some(Role::Toggle(_))) => IToggleProvider::from(self.again()).cast(),
            (UIA_SelectionItemPatternId, Some(Role::Radio(_))) => ISelectionItemProvider::from(self.again()).cast(),
            (UIA_RangeValuePatternId, Some(Role::Slider)) => IRangeValueProvider::from(self.again()).cast(),
            (UIA_ValuePatternId, Some(Role::Field)) => IValueProvider::from(self.again()).cast(),
            _ => nothing(),
        }
    }
    fn GetPropertyValue(&self, p: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let focus = snap(self.win).focus == self.target.id;
        self.get(|n| match p {
            UIA_NamePropertyId => VARIANT::from(n.name.as_str()),
            UIA_ControlTypePropertyId => VARIANT::from(
                match n.role {
                    None => UIA_GroupControlTypeId,
                    Some(Role::Text) => UIA_TextControlTypeId,
                    Some(Role::Button) => UIA_ButtonControlTypeId,
                    Some(Role::Toggle(_)) => UIA_CheckBoxControlTypeId,
                    Some(Role::Radio(_)) => UIA_RadioButtonControlTypeId,
                    Some(Role::Slider) => UIA_SliderControlTypeId,
                    Some(Role::Field) => UIA_EditControlTypeId,
                }
                .0,
            ),
            UIA_IsKeyboardFocusablePropertyId => VARIANT::from(n.role.is_some()),
            UIA_HasKeyboardFocusPropertyId => VARIANT::from(focus),
            UIA_IsEnabledPropertyId | UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => VARIANT::from(true),
            UIA_IsOffscreenPropertyId => VARIANT::from(n.hidden),
            UIA_IsPasswordPropertyId => VARIANT::from(n.secret),
            UIA_AutomationIdPropertyId => VARIANT::from(format!("{:x}", n.id).as_str()),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        nothing()
    }
}
impl IRawElementProviderFragment_Impl for Item_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let s = snap(self.win);
        let me = s.node(self.target.id).filter(|n| n.target == self.target).ok_or_else(missing)?;
        let near = |by: isize| {
            let all: Vec<&Node> = s.kids(me.parent).collect();
            let i = all.iter().position(|n| n.id == me.id)?;
            all.get(i.checked_add_signed(by)?).copied()
        };
        let to = match d {
            NavigateDirection_Parent if me.parent == 0 => return Ok(Root { win: self.win }.into()),
            NavigateDirection_Parent => s.node(me.parent),
            NavigateDirection_NextSibling => near(1),
            NavigateDirection_PreviousSibling => near(-1),
            NavigateDirection_FirstChild => s.kids(me.id).next(),
            NavigateDirection_LastChild => s.kids(me.id).next_back(),
            _ => None,
        };
        to.map(|n| Item { win: self.win, target: n.target.clone() }.into()).ok_or(Error::empty())
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        unsafe {
            self.get(|_| ())?;
            let g = self.target.generation;
            let parts = [UiaAppendRuntimeId as i32, self.target.id as i32, g as i32, (g >> 32) as i32];
            let len = if self.target.start || self.target.id >> 20 == surface_no(Slot::Menu) { 4 } else { 2 };
            let a = SafeArrayCreateVector(VT_I4, 0, len as u32);
            for (i, v) in parts[..len].iter().enumerate() {
                SafeArrayPutElement(a, &(i as i32), v as *const i32 as _)?;
            }
            Ok(a)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        self.get(|n| on_screen(self.win, n.r))
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        self.request(Ask::Focus)
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root { win: self.win }.into())
    }
}
impl IInvokeProvider_Impl for Item_Impl {
    fn Invoke(&self) -> Result<()> {
        self.press()
    }
}
impl IToggleProvider_Impl for Item_Impl {
    fn Toggle(&self) -> Result<()> {
        self.press()
    }
    fn ToggleState(&self) -> Result<ToggleState> {
        self.get(|n| if n.role == Some(Role::Toggle(true)) { ToggleState_On } else { ToggleState_Off })
    }
}
impl ISelectionItemProvider_Impl for Item_Impl {
    fn Select(&self) -> Result<()> {
        self.press()
    }
    fn AddToSelection(&self) -> Result<()> {
        self.press()
    }
    fn RemoveFromSelection(&self) -> Result<()> {
        Ok(())
    }
    fn IsSelected(&self) -> Result<BOOL> {
        self.get(|n| BOOL::from(n.role == Some(Role::Radio(true))))
    }
    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        nothing()
    }
}
impl IRangeValueProvider_Impl for Item_Impl {
    fn SetValue(&self, v: f64) -> Result<()> {
        self.request(Ask::Value((v / 100.0).clamp(0.0, 1.0) as f32))
    }
    fn Value(&self) -> Result<f64> {
        self.get(|n| (n.value as f64 * 100.0).round())
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(false.into())
    }
    fn Maximum(&self) -> Result<f64> {
        Ok(100.0)
    }
    fn Minimum(&self) -> Result<f64> {
        Ok(0.0)
    }
    fn LargeChange(&self) -> Result<f64> {
        Ok(10.0)
    }
    fn SmallChange(&self) -> Result<f64> {
        Ok(5.0)
    }
}
impl IValueProvider_Impl for Item_Impl {
    fn SetValue(&self, v: &PCWSTR) -> Result<()> {
        self.request(Ask::Text(unsafe { v.to_string()? }))
    }
    fn Value(&self) -> Result<BSTR> {
        self.get(|n| BSTR::from(n.text.as_deref().unwrap_or_default()))
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(false.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wifi_requests_bind_adapter_network_action_and_password_destination() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = crate::state::State::new(Default::default(), look);
        st.net.wifi = Some(true);
        st.net.wifi_adapter = Some(GUID::from_u128(1));
        st.net.networks = vec![
            smooth_platform::net::Wifi { ssid: "A".into(), secure: true, ..Default::default() },
            smooth_platform::net::Wifi { ssid: "B".into(), secure: true, ..Default::default() },
        ];
        st.wifi_ask = Some("A".into());
        let id = encode(Slot::Pop, Place::Body(0));
        let paint = |st: &crate::state::State, act| crate::ui::Spot {
            wifi_key: crate::ui::WifiKey::capture(st, &act), act, r: Rect::default(),
            alt: Act::None, label: "Same".into(), detail: String::new(), role: Role::Button, glow: None,
            value: 0., tip: None, drag: None, take: None, pic: None, tray_key: None,
        };
        for act in [Act::Wifi(false), Act::Connect("A".into(), true), Act::Submit(Field::WifiPassword), Act::Field(Field::WifiPassword)] {
            let spot = paint(&st, act.clone());
            assert!(spot.current_wifi(&st));
            let original = Target::new(id, 0, Some(&spot));
            st.net.wifi_adapter = Some(GUID::from_u128(2));
            assert!(!spot.current_wifi(&st));
            assert!(!original.matches(0, &paint(&st, act)));
            st.net.wifi_adapter = Some(GUID::from_u128(1));
        }
        let submit = paint(&st, Act::Submit(Field::WifiPassword));
        st.wifi_ask = Some("B".into());
        assert!(!submit.current_wifi(&st));
        let connect = paint(&st, Act::Connect("A".into(), true));
        let target = Target::new(id, 0, Some(&connect));
        assert!(!target.matches(0, &paint(&st, Act::Connect("B".into(), true))));
        st.net.networks[0].connected = true;
        assert!(!connect.current_wifi(&st));
        let disconnect = paint(&st, Act::Disconnect("A".into()));
        st.net.networks[0].connected = false;
        st.net.networks[1].connected = true;
        assert!(!disconnect.current_wifi(&st));
        assert!(!Target::new(id, 0, Some(&disconnect)).matches(0, &paint(&st, Act::Disconnect("B".into()))));
    }

    #[test]
    fn raised_button_and_replaced_dock_targets_use_their_own_identity() {
        let win = -79;
        let id = encode(Slot::Bar(Island::Apps), Place::Chrome(3));
        let mut spot = crate::ui::Spot {
            act: Act::Toggle(What::Quick(crate::state::Quick::Background)), r: Rect::default(),
            alt: Act::None, label: "Same".into(), detail: String::new(), role: Role::Button, glow: None,
            value: 0., tip: None, drag: None, take: None, pic: None, tray_key: None, wifi_key: None,
        };
        let tab = Target::new(id, 0, Some(&spot));
        let row = Node { id, target: tab.clone(), parent: GROUP, name: "Same".into(), role: Some(Role::Button),
            r: Rect::default(), value: 0., text: None, secret: false, hidden: false };
        for y in [6., 80.] {
            let group = Node { id: GROUP, parent: 0, r: smooth_core::rect(0., 30., 200., 50.), ..row.clone() };
            let raised = Node { r: smooth_core::rect(140., y, 24., 24.), ..row.clone() };
            let mut s = Snap { nodes: vec![group, raised.clone()], ..Default::default() };
            assert_eq!(s.hit(152., y + 12.).unwrap().id, id);
            assert!(s.hit(20., y + 12.).is_none());
            s.nodes.insert(0, Node { id: 8, parent: 0, ..raised });
            assert_eq!(s.hit(152., y + 12.).unwrap().id, 8);
        }
        let replaced = |old: Target, spot: &crate::ui::Spot| {
            let target = Target::new(old.id, 0, Some(spot));
            let next = Node { id: old.id, target, ..row.clone() };
            SNAPS.with_borrow_mut(|s| s.insert(win, Rc::new(Snap { nodes: vec![next], ..Default::default() })));
            assert!(!old.matches(0, spot));
            assert!(Item { win, target: old }.get(|_| ()).is_err());
        };
        spot.act = Act::App("A".into());
        replaced(tab, &spot);
        let app = Target::new(id, 0, Some(&spot));
        spot.act = Act::App("B".into());
        replaced(app, &spot);

        let mut icon = smooth_platform::tray::Icon::default();
        icon.hwnd = 1;
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into());
        spot.act = Act::Tray(0);
        spot.tray_key = Some(Box::new((&icon).into()));
        let tray = Target::new(encode(Slot::Pop, Place::Body(0)), 0, Some(&spot));
        assert!(tray.current_registration(&[icon.clone()]));
        icon.uid += 1;
        assert!(!tray.current_registration(&[icon.clone()]));
        spot.tray_key = Some(Box::new((&icon).into()));
        replaced(tray, &spot);
        SNAPS.with_borrow_mut(|s| s.remove(&win));
    }

    #[test]
    fn parked_settings_cannot_reuse_an_old_button_for_another_action() {
        let id = encode(Slot::Settings, Place::Chrome(8));
        let mut spot = crate::ui::Spot {
            act: Act::Reload, r: Rect::default(), alt: Act::None, label: "Reload".into(),
            detail: String::new(), role: Role::Button, glow: None, value: 0., tip: None, drag: None, take: None, pic: None, tray_key: None, wifi_key: None,
        };
        let target = Target::new(id, 1, Some(&spot));
        assert!(target.matches(2, &spot));
        spot.act = Act::Quit;
        assert!(!target.matches(2, &spot));
    }

    #[test]
    fn audio_provider_cannot_follow_a_recycled_slot() {
        let id = encode(Slot::Pop, Place::Body(1));
        let mut spot = crate::ui::Spot {
            act: Act::Output("a".into()), r: Rect::default(), alt: Act::None, label: "Speakers".into(),
            detail: String::new(), role: Role::Button, glow: None, value: 0., tip: None, drag: None, take: None, pic: None, tray_key: None, wifi_key: None,
        };
        let target = Target::new(id, 0, Some(&spot));
        spot.act = Act::Output("b".into());
        assert!(!target.matches(0, &spot));
    }

    #[test]
    fn start_providers_and_queued_requests_expire_on_navigation_reorder_and_edit() {
        use crate::organize::{Command, Item as Tile};
        let win = -71;
        let id = encode(Slot::Sheet, Place::Body(0));
        let spot = |cmd| crate::ui::Spot {
            act: Act::Organize(cmd), r: Rect::default(), alt: Act::None, label: "Tools".into(),
            detail: String::new(), role: Role::Button, glow: None, value: 0., tip: None, take: None, drag: None, pic: None, tray_key: None, wifi_key: None,
        };
        let open = spot(Command::Tile(Tile::Folder("Tools".into()), false));
        let app = spot(Command::Tile(Tile::App("Tools".into()), false));
        let publish_row = |target| {
            let row = Node { id, target, parent: GROUP, name: "Tools".into(), role: Some(Role::Button),
                r: Rect::default(), value: 0., text: None, secret: false, hidden: false };
            SNAPS.with_borrow_mut(|s| s.insert(win, Rc::new(Snap { nodes: vec![row], ..Default::default() })));
        };
        let original = Target::surface(id, 0, Some(5), Some(&open));
        let provider = Item { win, target: original.clone() };
        publish_row(original.clone());
        assert!(provider.get(|_| ()).is_ok());
        assert!(original.matches_surface(0, Some(5), &open));
        assert!(!original.matches_surface(0, None, &open));
        // Identical displayed names can refer to an app, a folder or a new operation.
        assert!(!original.matches_surface(0, Some(5), &app));
        assert!(!original.matches_surface(0, Some(5), &spot(Command::Rename)));
        for (generation, current) in [(6, &app), (7, &open), (8, &open)] {
            assert!(!original.matches_surface(0, Some(generation), current));
            publish_row(Target::surface(id, 0, Some(generation), Some(current)));
            assert!(provider.again().request(Ask::Press).is_err());
            assert!(provider.again().request(Ask::Focus).is_err());
        }
        SNAPS.with_borrow_mut(|s| s.remove(&win));
    }

    #[test]
    fn queued_manage_or_retry_cannot_invoke_a_replacement_process_command() {
        use crate::state::Menu;
        let id = encode(Slot::Menu, Place::Chrome(1));
        let spot = |act, label: &str| crate::ui::Spot {
            act, r: Rect::default(), alt: Act::None, label: label.into(), detail: String::new(),
            role: Role::Button, glow: None, value: 0., tip: None, drag: None, take: None, pic: None, tray_key: None, wifi_key: None,
        };
        let group = vec![(1, 42, 1)];
        let request = Menu::Process("Demo".into(), Box::new(Menu::App("Demo".into())), group.clone());
        for label in ["Manage process", "Retry"] {
            let entry = spot(Act::Tree(request.clone()), label);
            let queued = Target::new(id, 1, Some(&entry));
            assert!(queued.matches(1, &entry));
            assert!(!queued.matches(2, &entry));
            for row in [spot(Act::RestartTask("Demo".into(), group.clone()), "Restart"),
                        spot(Act::EndTask("Demo".into(), group.clone()), "End")] {
                assert!(!queued.matches(2, &row));
                let fresh = Target::new(id, 2, Some(&row));
                assert!(fresh.matches(2, &row));
                assert!(!fresh.matches(3, &row));
            }
        }
    }

    #[test]
    fn stale_reload_provider_and_queued_press_cannot_authorize_quit() {
        let win = -1;
        let id = encode(Slot::Menu, Place::Chrome(1));
        let spot = |cmd| crate::ui::Spot {
            act: Act::ConfirmSettings(cmd), r: Rect::default(), alt: Act::None, label: "Confirm".into(),
            detail: String::new(), role: Role::Button, glow: None, value: 0., tip: None, drag: None, take: None, pic: None, tray_key: None, wifi_key: None,
        };
        let reload = spot(SettingsCommand::Reload);
        let quit = spot(SettingsCommand::Quit);
        let publish_row = |target| {
            let row = Node { id, target, parent: GROUP, name: "Confirm".into(), role: Some(Role::Button),
                r: Rect::default(), value: 0., text: None, secret: false, hidden: false };
            SNAPS.with_borrow_mut(|s| s.insert(win, Rc::new(Snap { nodes: vec![row], ..Default::default() })));
        };
        let target = Target::new(id, 1, Some(&reload));
        publish_row(target.clone());
        let provider = Item { win, target: target.clone() };
        assert!(provider.get(|_| ()).is_ok());
        assert!(target.matches(1, &reload));
        assert!(!target.matches(1, &quit));
        assert!(!target.matches(2, &reload));
        publish_row(Target::new(id, 2, Some(&quit)));
        assert_eq!(provider.again().press().unwrap_err().code(), missing().code());
        assert!(!target.matches(2, &quit));
        publish_row(Target::new(id, 3, Some(&reload)));
        assert!(provider.request(Ask::Focus).is_err());
        SNAPS.with_borrow_mut(|s| s.remove(&win));
    }

    #[test]
    fn menu_excludes_background_focus_and_actions_until_dismissed() {
        for slot in [Slot::Pop, Slot::Sheet, Slot::Settings, Slot::Bar(Island::Pill)] {
            assert!(!available(true, slot));
            assert!(available(false, slot));
        }
        assert!(available(true, Slot::Menu));
    }
    #[test]
    fn numbers_lead_back_to_places() {
        let slots = [Slot::Menu, Slot::Sheet, Slot::Settings, Slot::Pop].into_iter().chain(Island::ALL.iter().map(|i| Slot::Bar(*i)));
        for s in slots {
            for p in [Place::Chrome(0), Place::Chrome(7), Place::Body(0), Place::Body(900)] {
                assert_eq!(decode(encode(s, p)), Some((s, p)));
            }
        }
        assert_eq!(decode(0), None);
    }
}
