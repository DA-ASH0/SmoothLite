//! Notification-area icons. Programs send them to whatever window is called `Shell_TrayWnd`;
//! this one stands in front of Explorer's, keeps a copy, and passes every message on.
use crate::image::{self, Pixels};
use crate::util::{hwnd, id, text};
use crate::Post;
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Icon {
    pub hwnd: isize,
    pub uid: u32,
    guid: u128,
    /// Window handles, list positions and tooltips can all change during a session.
    pub pin_key: String,
    pub tip: String,
    pub image: Option<std::sync::Arc<Pixels>>,
    pub hidden: bool,
    /// Session-local sequence, independent of the icon's current grid position.
    pub ordinal: u32,
    pid: u32,
    callback: u32,
    version: u32,
}

impl Icon {
    pub fn available(&self) -> bool {
        !self.hidden && !self.of_windows() && (self.image.is_some() || self.fallback())
    }

    // A real callback registration may have no image, or HICON conversion may
    // fail. Never manufacture a target from the Windows icon cache or a PID.
    fn fallback(&self) -> bool {
        self.hwnd != 0 && self.pid != 0 && (WM_USER..=0xffff).contains(&self.callback)
    }

    pub fn registration(&self) -> (u32, u32, u128) {
        (self.pid, self.callback, self.guid)
    }

    /// Volume, network, battery and notifications, which Windows itself puts there.
    pub fn of_windows(&self) -> bool {
        (0x7820_AE73..=0x7820_AE76).contains(&(self.guid as u32))
    }

    fn matches(&self, guid: u128, hwnd: isize, uid: u32) -> bool {
        if guid != 0 {
            self.guid == guid
        } else {
            self.guid == 0 && self.hwnd == hwnd && self.uid == uid
        }
    }
}

fn pin_key(r: &Request, by_guid: bool) -> String {
    if by_guid {
        return format!("guid:{:032x}", r.guid);
    }
    let h = hwnd(r.hwnd);
    if let Some(path) = crate::util::process_path(crate::wins::pid(h)) {
        return format!("app:{}:{}", crate::util::file_stem(&path).to_lowercase(), r.uid);
    }
    // A higher-integrity process may not allow a query for its executable.
    let mut name = [0u16; 256];
    let len = unsafe { GetClassNameW(h, &mut name) };
    format!("class:{}:{}", String::from_utf16_lossy(&name[..len as usize]), r.uid)
}

/// Counts only, cumulative for this listener lifetime.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Diagnostics {
    pub stale: u32,
    pub partial: u32,
    pub invalid_owner: u32,
    pub invalid_identity: u32,
    pub recovered: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Icons(Vec<Icon>, Diagnostics),
    /// An old-style balloon: icon owner, title, text.
    Balloon {
        hwnd: isize,
        title: String,
        body: String,
    },
}

/// One request to add, change or remove an icon, as it travels between processes.
#[derive(Debug, PartialEq)]
struct Request {
    what: u32,
    hwnd: isize,
    uid: u32,
    flags: u32,
    callback: u32,
    hicon: isize,
    tip: String,
    state: u32,
    mask: u32,
    info: String,
    version: u32,
    title: String,
    guid: u128,
}
fn parse(b: &[u8]) -> Option<Request> {
    let u = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let s = |at: usize, n: usize| b.get(at..at + n * 2).map(|x| text(&x.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())).unwrap_or_default();
    if u(0)? != 0x3475_3423 {
        return None;
    }
    const N: usize = 8;
    Some(Request {
        what: u(4)?,
        // Handles travel as 32 bits and are sign-extended.
        hwnd: u(N + 4)? as i32 as isize,
        uid: u(N + 8)?,
        flags: u(N + 12)?,
        callback: u(N + 16)?,
        hicon: u(N + 20)? as i32 as isize,
        tip: s(N + 24, 128),
        state: u(N + 280).unwrap_or(0),
        mask: u(N + 284).unwrap_or(0),
        info: s(N + 288, 256),
        version: u(N + 800).unwrap_or(0),
        title: s(N + 804, 64),
        guid: b.get(N + 936..N + 952).map_or(0, |x| u128::from_le_bytes(x.try_into().unwrap())),
    })
}

/// The icon clicked last and its place on screen.
struct Clicked {
    hwnd: isize,
    uid: u32,
    guid: u128,
    place: RECT,
}
static CLICKED: Mutex<Option<Clicked>> = Mutex::new(None);

/// A program asks where its icon is (`Shell_NotifyIconGetRect`), often to put a menu there. It asks
/// twice, for the corner and for the size. Explorer would name a place on its hidden taskbar.
/// Only the icon clicked last is known. Questions about others still go to Explorer.
fn whereabouts(b: &[u8], clicked: &Clicked) -> Option<isize> {
    let u = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    if u(0)? != 0x3475_3423 {
        return None;
    }
    let guid = u128::from_le_bytes(b.get(24..40)?.try_into().unwrap());
    let same = if guid != 0 { guid == clicked.guid } else { (u(16)? as i32 as isize, u(20)?) == (clicked.hwnd, clicked.uid) };
    let (x, y) = match u(4)? {
        1 => (clicked.place.left, clicked.place.top),
        2 => (clicked.place.right - clicked.place.left, clicked.place.bottom - clicked.place.top),
        _ => return None,
    };
    same.then_some(((y as i16 as i32) << 16 | x as u16 as i32) as isize)
}

const ADD: u32 = 0;
const MODIFY: u32 = 1;
const DELETE: u32 = 2;
const SETVERSION: u32 = 4;

#[cfg(test)]
fn apply(list: &mut Vec<Icon>, r: &Request, image: impl Fn(isize) -> Option<Pixels>, removed: impl FnOnce(Icon), owner: impl Fn(isize) -> u32) -> Option<bool> {
    reconcile(list, r, image, removed, owner, &mut Diagnostics::default())
}

/// Count outcomes, not apps. No identifiers or request history are retained.
fn reconcile(list: &mut Vec<Icon>, r: &Request, image: impl Fn(isize) -> Option<Pixels>, removed: impl FnOnce(Icon), owner: impl Fn(isize) -> u32, counts: &mut Diagnostics) -> Option<bool> {
    let by_guid = r.flags & NIF_GUID.0 != 0;
    if by_guid && r.guid == 0 {
        // A truncated GUID request must never alias the numeric icon at the same slot.
        counts.invalid_identity = counts.invalid_identity.saturating_add(1);
        return None;
    }
    let guid = if by_guid { r.guid } else { 0 };
    let at = list.iter().position(|i| i.matches(guid, r.hwnd, r.uid));
    match r.what {
        DELETE => at.map(|i| {
            removed(list.remove(i));
            true
        }),
        SETVERSION => at.map(|i| {
            let changed = list[i].version != r.version;
            list[i].version = r.version;
            changed
        }),
        ADD | MODIFY => {
            let window = if r.hwnd != 0 { r.hwnd } else { at.map_or(0, |i| list[i].hwnd) };
            let pid = if window == 0 { 0 } else { owner(window) };
            if pid == 0 {
                counts.invalid_owner = counts.invalid_owner.saturating_add(1);
                return None;
            }
            let replaced = at.is_some_and(|i| list[i].pid != pid || list[i].hwnd != window);
            let reconstruct = r.what == MODIFY && (at.is_none() || replaced);
            if reconstruct {
                let callback = r.flags & NIF_MESSAGE.0 != 0 && (WM_USER..=0xffff).contains(&r.callback);
                let artwork = r.flags & NIF_ICON.0 != 0 && r.hicon != 0;
                let visibility = r.flags & NIF_STATE.0 != 0 && r.mask & NIS_HIDDEN.0 != 0;
                // With no image, require explicit visibility. Do not combine unrelated
                // fragments or carry partial state across an ownership change.
                if r.hwnd == 0 || !callback || (!artwork && (!visibility || replaced)) {
                    if replaced {
                        counts.invalid_identity = counts.invalid_identity.saturating_add(1);
                    } else {
                        counts.partial = counts.partial.saturating_add(1);
                    }
                    return None;
                }
            }
            // A recycled handle must never inherit an old callback or artwork.
            static NEXT: AtomicU32 = AtomicU32::new(1);
            let fresh = || Icon { hwnd: window, uid: r.uid, guid, pid, ordinal: NEXT.fetch_add(1, Relaxed),
                pin_key: pin_key(r, by_guid), ..Default::default() };
            let i = at.unwrap_or_else(|| { list.push(fresh()); list.len() - 1 });
            let before = list[i].clone();
            let o = &mut list[i];
            if replaced {
                *o = fresh();
            }
            // A program that names its icon by GUID may leave its window out of later requests.
            // Keep the one we know, or the icon is taken for dead and removed.
            if r.hwnd != 0 {
                (o.hwnd, o.uid) = (r.hwnd, r.uid);
            }
            if r.flags & NIF_MESSAGE.0 != 0 {
                o.callback = r.callback;
            }
            if r.flags & NIF_TIP.0 != 0 {
                o.tip = r.tip.clone();
            }
            if r.flags & NIF_ICON.0 != 0 {
                if let Some(p) = image(r.hicon) {
                    if o.image.as_deref() != Some(&p) {
                        o.image = Some(p.into());
                    }
                }
            }
            if r.flags & NIF_STATE.0 != 0 && r.mask & NIS_HIDDEN.0 != 0 {
                o.hidden = r.state & NIS_HIDDEN.0 != 0;
            }
            // Only count verified transitions to a usable registration, never a
            // duplicate, an ordinary unhide, or a stale owner's replacement alone.
            if r.what == MODIFY && o.available() && o.fallback()
                && (reconstruct || (!before.hidden && !before.available())) {
                counts.recovered = counts.recovered.saturating_add(1);
            }
            Some(before != list[i] || at.is_none())
        }
        _ => Some(false),
    }
}

/// On TaskbarCreated some programs (e.g. Proton VPN) delete their icon before adding it
/// again. The delete can come to us and the add go to Explorer's new window.
#[derive(Default)]
struct Restart {
    bar: isize,
    wait: u8,
    removed: Vec<Removed>,
}
struct Removed {
    guid: u128,
    hwnd: isize,
    uid: u32,
    pid: u32,
}
impl Restart {
    fn remember(&mut self, i: &Icon, owner: impl Fn(isize) -> u32) {
        // A delete can precede the first tick of a restart. Ignore ordinary deletes
        // while the taskbar from the last tick is still alive.
        if !i.available() || (self.wait == 0 && owner(self.bar) != 0) {
            return;
        }
        let pid = owner(i.hwnd);
        if pid != 0 && pid != std::process::id() {
            self.removed.push(Removed { guid: i.guid, hwnd: i.hwnd, uid: i.uid, pid });
        }
    }

    /// Once the new taskbar has settled, ask only owners whose icons never came back.
    fn tick(&mut self, bar: isize, in_front: bool, icons: &[Icon], pid: impl Fn(isize) -> u32) -> Vec<isize> {
        if bar != self.bar {
            self.bar = bar;
            self.wait = 2;
            return vec![];
        }
        if self.wait == 0 {
            self.removed.clear();
            return vec![];
        }
        self.wait -= 1;
        if self.wait > 0 {
            return vec![];
        }
        let mut ask = vec![];
        for r in self.removed.drain(..) {
            if bar == 0 || !in_front || icons.iter().any(|i| i.matches(r.guid, r.hwnd, r.uid)) {
                continue;
            }
            if !ask.contains(&r.hwnd) && pid(r.hwnd) == r.pid {
                ask.push(r.hwnd);
            }
        }
        ask
    }
}

/// Reuse the two-second host timer. One settled retry after startup or
/// Explorer replacement, never a periodic registration broadcast.
#[derive(Default)]
struct Recovery {
    pending: Option<Instant>,
    last: Option<Instant>,
}

impl Recovery {
    fn schedule(&mut self, now: Instant) {
        self.pending = Some(now + Duration::from_secs(4));
    }

    fn ready(&mut self, now: Instant, front: bool, targeted: &[isize], queue: impl FnOnce() -> bool) -> bool {
        // A targeted request may reach a message-only owner. Defer the wider
        // retry until the next quiet tick, including after a manual refresh.
        if !front || !targeted.is_empty() || self.pending.is_none_or(|due| now < due)
            || self.last.is_some_and(|last| now.duration_since(last) < Duration::from_secs(60)) {
            return false;
        }
        if !queue() { return false; }
        self.pending = None;
        self.last = Some(now);
        true
    }
}

struct Host {
    icons: Vec<Icon>,
    post: Post<Event>,
    restart: Restart,
    diagnostics: Diagnostics,
    pending_counts: bool,
    recovery: Recovery,
}
thread_local!(static HOST: RefCell<Option<Host>> = const { RefCell::new(None) });
static WINDOW: AtomicIsize = AtomicIsize::new(0);

fn explorer() -> Option<HWND> {
    crate::taskbar::explorer_bars().into_iter().next()
}
/// Explorer sends this to whichever window is called `Shell_TrayWnd` while it starts its taskbar.
/// Forwarded with `SendMessage`, Explorer runs the startup inside our synchronous send and
/// aborts; posted, Explorer handles it in its own loop, as it expects.
const START_TASKBAR: u32 = 0x574;
fn forward(m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(h) = explorer() else { return LRESULT(0) };
    if m == START_TASKBAR {
        let _ = unsafe { PostMessageW(Some(h), m, w, l) };
        return LRESULT(0);
    }
    let mut out = 0usize;
    unsafe {
        SendMessageTimeoutW(h, m, w, l, SMTO_ABORTIFHUNG | SMTO_NOTIMEOUTIFNOTHUNG, 1500, Some(&mut out));
    }
    LRESULT(out as isize)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarDataV2 {
    size: u32,
    hwnd: u32,
    callback: u32,
    edge: u32,
    rect: RECT,
    param: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarMsg {
    data: AppBarDataV2,
    message: u32,
    _pad0: u32,
    shared: i64,
    source_pid: u32,
    _pad1: u32,
}

type FarProc = unsafe extern "system" fn() -> isize;
type ShAllocSharedFn = unsafe extern "system" fn(*const c_void, u32, u32) -> *mut c_void;
type ShLockSharedFn = unsafe extern "system" fn(*mut c_void, u32) -> *mut c_void;
type ShUnlockSharedFn = unsafe extern "system" fn(*mut c_void) -> BOOL;
type ShFreeSharedFn = unsafe extern "system" fn(*mut c_void, u32) -> BOOL;

struct ShShared {
    alloc: ShAllocSharedFn,
    lock: ShLockSharedFn,
    unlock: ShUnlockSharedFn,
    free: ShFreeSharedFn,
}

fn sh_shared() -> Option<&'static ShShared> {
    static API: OnceLock<Option<ShShared>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let m = LoadLibraryExW(w!("shlwapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let alloc = std::mem::transmute::<FarProc, ShAllocSharedFn>(GetProcAddress(m, s!("SHAllocShared"))?);
        let lock = std::mem::transmute::<FarProc, ShLockSharedFn>(GetProcAddress(m, s!("SHLockShared"))?);
        let unlock = std::mem::transmute::<FarProc, ShUnlockSharedFn>(GetProcAddress(m, s!("SHUnlockShared"))?);
        let free = std::mem::transmute::<FarProc, ShFreeSharedFn>(GetProcAddress(m, s!("SHFreeShared"))?);
        Some(ShShared { alloc, lock, unlock, free })
    })
    .as_ref()
}

fn appbar_needs_remarshal(cb_data: u32, msg: &AppBarMsg) -> bool {
    cb_data as usize == size_of::<AppBarMsg>() && msg.data.size as usize == size_of::<AppBarDataV2>() && msg.shared != 0 && msg.source_pid != 0
}

/// `SHAppBarMessage` allocates its shared `APPBARDATA` block for whichever process owns the
/// topmost `Shell_TrayWnd` (us). Re-allocate it for Explorer's process before forwarding so
/// in-process, elevated, and third-party AppBar calls (`ABM_QUERYPOS`, `ABM_SETPOS`, etc.) all
/// succeed and receive Explorer's updated rectangle back.
unsafe fn forward_appbar(w: WPARAM, c: &COPYDATASTRUCT) -> LRESULT {
    let raw = || forward(WM_COPYDATA, w, LPARAM(c as *const _ as isize));
    if c.lpData.is_null() || c.cbData as usize != size_of::<AppBarMsg>() {
        return raw();
    }
    let mut msg = unsafe { std::ptr::read_unaligned(c.lpData as *const AppBarMsg) };
    if !appbar_needs_remarshal(c.cbData, &msg) {
        return raw();
    }
    let (Some(eh), Some(sh)) = (explorer(), sh_shared()) else {
        return raw();
    };
    let mut explorer_pid = 0u32;
    unsafe { GetWindowThreadProcessId(eh, Some(&mut explorer_pid)) };
    if explorer_pid == 0 {
        return raw();
    }
    let old = unsafe { (sh.lock)(msg.shared as *mut c_void, msg.source_pid) };
    if old.is_null() {
        return raw();
    }
    let new_h = unsafe { (sh.alloc)(old, size_of::<AppBarDataV2>() as u32, explorer_pid) };
    if new_h.is_null() {
        unsafe {
            let _ = (sh.unlock)(old);
        }
        return raw();
    }
    msg.shared = new_h as isize as i64;
    msg.source_pid = explorer_pid;
    let fwd = COPYDATASTRUCT { dwData: c.dwData, cbData: size_of::<AppBarMsg>() as u32, lpData: &mut msg as *mut _ as *mut c_void };
    let mut out = 0usize;
    let sent = unsafe { SendMessageTimeoutW(eh, WM_COPYDATA, w, LPARAM(&fwd as *const _ as isize), SMTO_ABORTIFHUNG | SMTO_NOTIMEOUTIFNOTHUNG, 1500, Some(&mut out)) };
    if sent.0 != 0 {
        let back = unsafe { (sh.lock)(new_h, explorer_pid) };
        if !back.is_null() {
            unsafe {
                std::ptr::copy_nonoverlapping(back as *const u8, old as *mut u8, size_of::<AppBarDataV2>());
                let _ = (sh.unlock)(back);
            }
        }
    }
    unsafe {
        let _ = (sh.free)(new_h, explorer_pid);
        let _ = (sh.unlock)(old);
    }
    LRESULT(out as isize)
}

/// Programs look on the first taskbar for the window that keeps the list of tasks. Without it `ITaskbarList` refuses to
/// work at all, which some programs do not survive. Explorer still has one, and a new one whenever it starts again.
unsafe fn lend_tasks(h: HWND) -> isize {
    const NAME: PCWSTR = w!("TaskbandHWND");
    unsafe {
        let bar = explorer();
        let real = bar.map(|e| GetPropW(e, NAME)).unwrap_or_default();
        if real != GetPropW(h, NAME) {
            let _ = if real.is_invalid() { RemovePropW(h, NAME).map(|_| ()) } else { SetPropW(h, NAME, Some(real)) };
        }
        bar.map_or(0, id)
    }
}

const RAISE: usize = 1;

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_COPYDATA => {
                let c = &*(l.0 as *const COPYDATASTRUCT);
                if c.dwData == 3 && !c.lpData.is_null() {
                    let bytes = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                    if let Some(at) = CLICKED.lock().unwrap().as_ref().and_then(|i| whereabouts(bytes, i)) {
                        return LRESULT(at);
                    }
                }
                let through = if c.dwData == 0 { forward_appbar(w, c) } else { forward(m, w, l) };
                if c.dwData != 1 || c.lpData.is_null() {
                    return through;
                }
                let bytes = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                let Some(r) = parse(bytes) else { return through };
                let mut ok = through;
                let mut events = vec![];
                HOST.with_borrow_mut(|host| {
                    let Some(host) = host else { return };
                    let previous = host.diagnostics;
                    match reconcile(&mut host.icons, &r, |i| image::from_hicon(HICON(i as _)), |i| host.restart.remember(&i, window_pid), window_pid, &mut host.diagnostics) {
                        Some(changed) => {
                            ok = LRESULT(1);
                            if changed {
                                events.push((host.post.clone(), Event::Icons(host.icons.clone(), host.diagnostics)));
                            }
                        }
                        None => {
                            if host.diagnostics != previous {
                                host.pending_counts = true;
                            }
                            ok = LRESULT(0);
                        }
                    }
                    if r.what <= MODIFY && r.flags & NIF_INFO.0 != 0 && !r.info.is_empty() {
                        events.push((host.post.clone(), Event::Balloon { hwnd: r.hwnd, title: r.title.clone(), body: r.info.clone() }));
                    }
                });
                for (p, e) in events {
                    p(e);
                }
                ok
            }
            WM_TIMER => {
                let bar = lend_tasks(h);
                // Explorer raises its own window now and then; whoever is in front gets the icons.
                let mut first = FindWindowW(w!("Shell_TrayWnd"), None).ok();
                if first.is_some_and(|f| f != h) {
                    let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                    first = FindWindowW(w!("Shell_TrayWnd"), None).ok();
                }
                let mut ask = vec![];
                let dead = HOST.with_borrow_mut(|host| {
                    let host = host.as_mut()?;
                    let n = host.icons.len();
                    host.icons.retain(|i| owner_pid(i) != 0);
                    host.diagnostics.stale = host.diagnostics.stale.saturating_add((n - host.icons.len()) as u32);
                    let now = Instant::now();
                    if bar != host.restart.bar {
                        host.recovery.schedule(now);
                    }
                    ask = host.restart.tick(bar, first == Some(h), &host.icons, window_pid);
                    host.recovery.ready(now, first == Some(h) && bar != 0, &ask, refresh);
                    (std::mem::take(&mut host.pending_counts) || n != host.icons.len()).then(|| (host.post.clone(), host.icons.clone(), host.diagnostics))
                });
                if let Some((p, i, counts)) = dead {
                    p(Event::Icons(i, counts));
                }
                for owner in ask {
                    let _ = PostMessageW(Some(hwnd(owner)), RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(h);
                LRESULT(0)
            }
            WM_DESTROY => {
                let _ = RemovePropW(h, w!("TaskbandHWND"));
                PostQuitMessage(0);
                LRESULT(0)
            }
            // Everything else that programs ask of the taskbar goes to the real one.
            _ if m >= WM_USER => forward(m, w, l),
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// Only on demand in the tray manager. Keep matching PIDs in memory, never save names or paths.
pub fn icloud_pids() -> Option<Vec<u32>> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut entry).is_ok();
        let mut found = ok.then(Vec::new);
        while ok {
            if text(&entry.szExeFile).to_ascii_lowercase().starts_with("icloud") {
                if let Some(ids) = found.as_mut() {
                    ids.push(entry.th32ProcessID);
                }
            }
            ok = Process32NextW(snap, &mut entry).is_ok();
        }
        let _ = CloseHandle(snap);
        found
    }
}
/// Ask notification owners to re-register without restarting Explorer.
pub fn refresh() -> bool {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let host = WINDOW.load(Relaxed);
    let mut last = LAST.lock().unwrap();
    if host == 0 || last.is_some_and(|t| t.elapsed() < Duration::from_secs(4)) { return false; }
    *last = Some(Instant::now());
    crate::util::thread("tray-refresh", move || unsafe {
        let msg = RegisterWindowMessageW(w!("TaskbarCreated"));
        if msg != 0 && WINDOW.load(Relaxed) == host {
            let _ = SendNotifyMessageW(HWND_BROADCAST, msg, WPARAM(0), LPARAM(0));
        }
    });
    true
}
/// Start collecting icons. Programs are asked to send theirs again.
pub fn start(post: Post<Event>) {
    if WINDOW.load(Relaxed) != 0 {
        return;
    }
    crate::util::thread("tray", move || unsafe {
        let Ok(hi) = GetModuleHandleW(None) else { return };
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: w!("Shell_TrayWnd"), ..Default::default() };
        RegisterClassW(&wc);
        HOST.set(Some(Host { icons: vec![], post, restart: Restart::default(), diagnostics: Diagnostics::default(), pending_counts: false, recovery: Recovery::default() }));
        let Ok(h) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Shell_TrayWnd"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None) else { return };
        // Programs look for the notification area inside.
        let _ = CreateWindowExW(Default::default(), w!("Static"), None, WS_CHILD, 0, 0, 0, 0, Some(h), None, Some(hi.into()), None);
        // Programs running as administrator are allowed to talk to us, and so are the ones below.
        let _ = ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, None);
        let bar = lend_tasks(h);
        HOST.with_borrow_mut(|host| {
            if let Some(host) = host {
                host.restart.bar = bar;
                host.recovery.schedule(Instant::now());
            }
        });
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        WINDOW.store(id(h), Relaxed);
        SetTimer(Some(h), RAISE, 2000, None);
        let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
        WINDOW.store(0, Relaxed);
        let _ = UnregisterClassW(w!("Shell_TrayWnd"), Some(hi.into()));
    });
}
pub fn stop() {
    let h = WINDOW.load(Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        for _ in 0..100 {
            if WINDOW.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    Left,
    /// The second click; the first was already sent.
    Double,
    Right,
    Middle,
}

/// Tell the icon's owner it was clicked at a point on screen. `place`: where the icon itself is.
pub fn click(i: &Icon, c: Click, x: i32, y: i32, place: RECT) {
    unsafe {
        let pid = owner_pid(i);
        if i.callback == 0 || pid == 0 {
            return;
        }
        *CLICKED.lock().unwrap() = Some(Clicked { hwnd: i.hwnd, uid: i.uid, guid: i.guid, place });
        let _ = AllowSetForegroundWindow(pid);
        let modern = i.version >= 4;
        let send = |msg: u32| {
            let (w, l) = if modern { (((y as u16 as usize) << 16) | x as u16 as usize, ((i.uid << 16) | msg) as isize) } else { (i.uid as usize, msg as isize) };
            let _ = SendNotifyMessageW(hwnd(i.hwnd), i.callback, WPARAM(w), LPARAM(l));
        };
        send(WM_MOUSEMOVE);
        match c {
            Click::Left => {
                send(WM_LBUTTONDOWN);
                send(WM_LBUTTONUP);
                if i.version >= 3 {
                    send(NIN_SELECT);
                }
            }
            Click::Double => {
                send(WM_LBUTTONDBLCLK);
                send(WM_LBUTTONUP);
            }
            Click::Right => {
                send(WM_RBUTTONDOWN);
                send(WM_RBUTTONUP);
                if i.version >= 3 {
                    send(WM_CONTEXTMENU);
                }
            }
            Click::Middle => {
                send(WM_MBUTTONDOWN);
                send(WM_MBUTTONUP);
            }
        }
    }
}
fn window_pid(w: isize) -> u32 {
    crate::wins::pid(hwnd(w))
}
pub fn owner_pid(i: &Icon) -> u32 {
    if i.pid != 0 && window_pid(i.hwnd) == i.pid { i.pid } else { 0 }
}
pub fn double_click_time() -> std::time::Duration {
    std::time::Duration::from_millis(unsafe { GetDoubleClickTime() } as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wire(what: u32, uid: u32, flags: u32, tip: &str) -> Vec<u8> {
        let mut b = vec![0u8; 8 + 956];
        let mut put = |at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(0, 0x3475_3423);
        put(4, what);
        put(8 + 4, 0xFFFF_FF00);
        put(8 + 8, uid);
        put(8 + 12, flags);
        put(8 + 16, 1234);
        for (i, u) in tip.encode_utf16().enumerate() {
            b[8 + 24 + i * 2..][..2].copy_from_slice(&u.to_le_bytes());
        }
        b
    }
    #[test]
    fn recovery_waits_for_a_settled_host_and_cannot_loop() {
        let mut recovery = Recovery::default();
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        recovery.schedule(start);
        assert!(!recovery.ready(at(3), true, &[], || true));
        assert!(!recovery.ready(at(4), false, &[], || true));
        assert!(recovery.ready(at(5), true, &[], || true));
        assert!(!recovery.ready(at(6), true, &[], || true));
        recovery.schedule(at(10));
        recovery.schedule(at(12));
        assert!(!recovery.ready(at(64), true, &[], || true));
        assert!(recovery.ready(at(65), true, &[], || true));
        assert!(!recovery.ready(at(600), true, &[], || true));
    }

    #[test]
    fn targeted_restart_does_not_consume_the_coincident_wider_retry() {
        let mut recovery = Recovery::default();
        let mut restart = Restart::default();
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        recovery.schedule(start);
        let owner = |_: isize| 7;
        assert!(restart.tick(10, true, &[], owner).is_empty());
        restart.removed.push(Removed { hwnd: 42, uid: 3, guid: 0, pid: 7 });
        assert!(restart.tick(10, true, &[], owner).is_empty());
        let ask = restart.tick(10, true, &[], owner);
        assert_eq!(ask, [42]);
        assert!(!recovery.ready(at(4), true, &ask, || panic!("duplicate request")));
        assert!(!recovery.ready(at(6), true, &[], || false), "manual cooldown");
        assert!(recovery.ready(at(8), true, &[], || true));
        assert!(!recovery.ready(at(10), true, &[], || true));
    }

    #[test]
    fn missing_image_requires_a_live_callback_and_respects_visibility() {
        let mut icons = vec![];
        let mut r = parse(&wire(ADD, 1, NIF_MESSAGE.0 | NIF_ICON.0, "")).unwrap();
        r.hicon = 42;
        let go = |l: &mut Vec<Icon>, r: &Request, pid| apply(l, r, |_| None, drop, |_| pid);
        assert_eq!(go(&mut icons, &r, 0), None);
        assert!(icons.is_empty());
        assert_eq!(go(&mut icons, &r, 12), Some(true));
        assert!(icons[0].available());
        r.what = MODIFY;
        r.flags = NIF_STATE.0;
        r.state = NIS_HIDDEN.0;
        r.mask = r.state;
        go(&mut icons, &r, 12);
        assert!(!icons[0].available());
        r.state = 0;
        go(&mut icons, &r, 12);
        assert!(icons[0].available());
        assert_eq!(go(&mut icons, &r, 13), None, "partial update for recycled owner");
        r.what = ADD;
        go(&mut icons, &r, 13);
        assert!(!icons[0].available(), "new owner did not supply a callback");
        r.flags = NIF_MESSAGE.0;
        r.callback = WM_CLOSE;
        go(&mut icons, &r, 13);
        assert!(!icons[0].available());
    }

    #[test]
    fn independent_guids_and_numeric_icons_can_share_an_owner_and_id() {
        let mut icons = vec![];
        let mut r = parse(&wire(ADD, 0, NIF_MESSAGE.0 | NIF_GUID.0, "")).unwrap();
        for id in [5, 6, 6, 0, 0, 0x7820_AE73] {
            r.guid = id;
            r.flags = NIF_MESSAGE.0 | if id == 0 { 0 } else { NIF_GUID.0 };
            apply(&mut icons, &r, |_| None, drop, |_| 1);
        }
        assert_eq!(icons.len(), 4);
        assert_ne!(icons[0].ordinal, icons[1].ordinal);
        assert_eq!(icons.iter().filter(|i| i.available()).count(), 3);
        r.what = DELETE;
        r.flags = 0;
        r.guid = 0;
        apply(&mut icons, &r, |_| None, drop, |_| 1);
        assert!(icons.iter().all(|i| i.guid != 0));
    }

    #[test]
    fn late_callback_and_version_reach_the_snapshot_without_an_image() {
        let mut icons = vec![];
        let mut r = parse(&wire(ADD, 8, 0, "")).unwrap();
        let go = |list: &mut Vec<Icon>, r: &Request| apply(list, r, |_| None, drop, |_| 5);
        assert_eq!(go(&mut icons, &r), Some(true));
        assert!(!icons[0].available());
        r.what = MODIFY;
        r.flags = NIF_MESSAGE.0;
        assert_eq!(go(&mut icons, &r), Some(true));
        assert!(icons[0].available());
        r.what = SETVERSION;
        r.version = 4;
        assert_eq!(go(&mut icons, &r), Some(true));
        assert_eq!(go(&mut icons, &r), Some(false));
    }

    #[test]
    fn incomplete_modification_needs_live_owner_callback_and_explicit_visibility() {
        let mut r = parse(&wire(MODIFY, 3, NIF_MESSAGE.0, "")).unwrap();
        let mut list = Vec::new();
        let mut counts = Diagnostics::default();
        let mut go = |r: &Request, pid| reconcile(&mut list, r, |_| None, drop, |_| pid, &mut counts);
        assert_eq!(go(&r, 0), None);
        assert_eq!(go(&r, 7), None);
        r.flags |= NIF_STATE.0;
        r.mask = NIS_HIDDEN.0;
        assert_eq!(go(&r, 7), Some(true));
        assert_eq!(go(&r, 7), Some(false));
        assert_eq!(go(&r, 8), None);
        r.flags |= NIF_GUID.0;
        assert_eq!(go(&r, 7), None);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].pid, 7);
        assert!(list[0].available());
        assert_eq!(counts, Diagnostics { recovered: 1, partial: 1, invalid_owner: 1, invalid_identity: 2, stale: 0 });
    }

    #[test]
    fn recycled_guid_owner_cannot_be_inferred_from_an_old_handle() {
        let mut r = parse(&wire(ADD, 8, NIF_GUID.0 | NIF_MESSAGE.0 | NIF_ICON.0, "")).unwrap();
        r.guid = 7;
        r.hicon = 2;
        let mut list = Vec::new();
        apply(&mut list, &r, |_| None, drop, |_| 1);
        r.what = MODIFY;
        r.hwnd = 0;
        assert_eq!(apply(&mut list, &r, |_| None, drop, |_| 2), None);
        assert_eq!(list[0].pid, 1);
    }

    #[test]
    fn hidden_reconstruction_and_unhide_are_not_visible_recoveries() {
        let mut r = parse(&wire(MODIFY, 1, NIF_MESSAGE.0 | NIF_STATE.0, "")).unwrap();
        r.state = NIS_HIDDEN.0;
        r.mask = r.state;
        let mut list = Vec::new();
        let mut counts = Diagnostics::default();
        let go = |l: &mut Vec<Icon>, r: &Request, c: &mut Diagnostics| reconcile(l, r, |_| None, drop, |_| 5, c);
        assert_eq!(go(&mut list, &r, &mut counts), Some(true));
        assert!(!list[0].available());
        r.state = 0;
        assert_eq!(go(&mut list, &r, &mut counts), Some(true));
        assert!(list[0].available());
        assert_eq!(counts.recovered, 0);
        r.what = ADD;
        r.uid = 2;
        r.flags = 0;
        go(&mut list, &r, &mut counts);
        r.what = MODIFY;
        r.flags = NIF_MESSAGE.0;
        go(&mut list, &r, &mut counts);
        go(&mut list, &r, &mut counts);
        assert_eq!(counts.recovered, 1);
    }

    #[test]
    fn recovers_complete_modification_only_once() {
        let mut r = parse(&wire(MODIFY, 7, NIF_ICON.0 | NIF_MESSAGE.0, "")).unwrap();
        r.hicon = 5;
        let mut list = vec![];
        assert_eq!(apply(&mut list, &r, |_| None, drop, |_| 1), Some(true));
        r.what = ADD;
        apply(&mut list, &r, |_| None, drop, |_| 1);
        assert_eq!(list.len(), 1);
    }
    #[test]
    fn life_of_an_icon() {
        let mut l = vec![];
        let go = |l: &mut Vec<Icon>, b: Vec<u8>| apply(l, &parse(&b).unwrap(), |_| None, drop, |_| 1);
        assert_eq!(go(&mut l, wire(MODIFY, 7, 5, "x")), None, "changing an unknown icon fails");
        assert_eq!(go(&mut l, wire(ADD, 7, 5, "Zażółć")), Some(true));
        assert_eq!((l[0].tip.as_str(), l[0].hwnd, l[0].callback), ("Zażółć", -256, 1234));
        assert_eq!(go(&mut l, wire(MODIFY, 7, 4, "Zażółć")), Some(false), "same tip, nothing to redraw");
        assert_eq!(go(&mut l, wire(DELETE, 7, 0, "")), Some(true));
        assert!(l.is_empty());
    }
    /// As Proton VPN does it: the window comes with the icon and is left out afterwards.
    #[test]
    fn an_icon_named_by_guid_keeps_its_window() {
        let named = |what: u32, window: u32, state: u32| {
            let mut b = wire(what, 0, NIF_GUID.0 | NIF_STATE.0, "");
            let mut put = |at: usize, v: u32| b[8 + at..][..4].copy_from_slice(&v.to_le_bytes());
            put(4, window);
            put(280, state);
            put(284, NIS_HIDDEN.0);
            put(936, 0x5048_7227);
            b
        };
        let mut l = vec![];
        let go = |l: &mut Vec<Icon>, b: Vec<u8>| apply(l, &parse(&b).unwrap(), |_| None, drop, |_| 1);
        assert_eq!(go(&mut l, named(ADD, 67296, NIS_HIDDEN.0)), Some(true));
        let key = l[0].pin_key.clone();
        assert_eq!(go(&mut l, named(MODIFY, 0, 0)), Some(true), "it comes out of hiding");
        assert_eq!((l.len(), l[0].hwnd, l[0].hidden), (1, 67296, false));
        go(&mut l, named(DELETE, 67296, 0));
        go(&mut l, named(ADD, 72951, 0));
        assert_eq!(l[0].pin_key, key);
    }
    #[test]
    fn ask_once_for_an_icon_that_went_to_explorer() {
        let mut restart = Restart { bar: 10, ..Default::default() };
        let owner = |h| if h == 42 { 7 } else { 0 };
        let icon = Icon { hwnd: 42, guid: 123, image: Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into()), ..Default::default() };
        let mut list = vec![icon.clone()];
        let mut delete = parse(&wire(DELETE, 0, NIF_GUID.0, "")).unwrap();
        delete.hwnd = 0;
        delete.guid = 123;
        // The old bar is gone, but we haven't had a timer tick yet.
        assert_eq!(apply(&mut list, &delete, |_| None, |i| restart.remember(&i, owner), owner), Some(true));
        assert!(list.is_empty());
        assert_eq!(restart.removed.len(), 1);
        assert!(restart.tick(0, true, &list, owner).is_empty());
        assert!(restart.tick(0, true, &list, owner).is_empty());
        assert!(restart.tick(11, false, &list, owner).is_empty());
        restart.remember(&Icon { guid: 456, ..icon }, owner);
        assert!(restart.tick(12, false, &list, owner).is_empty());
        assert!(restart.tick(12, true, &list, owner).is_empty());
        assert_eq!(restart.tick(12, true, &list, owner), [42], "one message even for two icons");
        assert!(restart.tick(12, true, &list, owner).is_empty());
    }
    #[test]
    fn skip_normal_deletes_returned_icons_and_reused_windows() {
        let mut restart = Restart { bar: 10, ..Default::default() };
        let icon = Icon { hwnd: 42, guid: 123, image: Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into()), ..Default::default() };
        restart.remember(&icon, |_| 7);
        assert!(restart.removed.is_empty(), "old taskbar still alive");
        let owner = |h| if h == 10 { 0 } else { 7 };
        restart.remember(&icon, owner);
        restart.remember(&Icon { hwnd: 43, guid: 0, ..icon.clone() }, owner);
        assert_eq!(restart.removed.len(), 2);
        let list = [Icon { hwnd: 44, ..icon }];
        for _ in 0..3 {
            assert!(restart.tick(11, true, &list, |h| if h == 43 { 8 } else { 7 }).is_empty());
        }
        assert!(restart.removed.is_empty());
    }
    #[test]
    fn a_program_learns_where_its_icon_was_clicked() {
        let ask = |what: u32, window: u32, uid: u32, guid: u128| {
            let mut b: Vec<u8> = [0x3475_3423, what, 40, 0, window, uid].iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
            b.extend(guid.to_le_bytes());
            b
        };
        // On a screen to the left of the main one.
        let mut i = Clicked { hwnd: -256, uid: 7, guid: 0, place: RECT { left: -300, top: 1030, right: -268, bottom: 1062 } };
        let pair = |v: Option<isize>| v.map(|v| (v as i16, (v >> 16) as i16));
        assert_eq!(pair(whereabouts(&ask(1, 0xFFFF_FF00, 7, 0), &i)), Some((-300, 1030)));
        assert_eq!(pair(whereabouts(&ask(2, 0xFFFF_FF00, 7, 0), &i)), Some((32, 32)), "the size and not the other corner");
        assert_eq!(whereabouts(&ask(1, 0xFFFF_FF00, 8, 0), &i), None, "another icon");
        assert_eq!(whereabouts(&ask(1, 0, 0, 5), &i), None);
        i.guid = 5;
        assert_eq!(pair(whereabouts(&ask(1, 0, 0, 5), &i)), Some((-300, 1030)));
        assert_eq!(whereabouts(&ask(1, 0, 0, 5)[..30], &i), None);
        assert_eq!(whereabouts(&[], &i), None);
    }
    #[test]
    fn rubbish_is_refused() {
        assert_eq!(parse(&[]), None);
        assert_eq!(parse(&[1; 40]), None);
        assert!(parse(&wire(ADD, 1, 0, "a")[..40]).is_some_and(|r| r.tip.is_empty()));
    }
    #[test]
    fn appbar_wire_layout_matches_windows() {
        assert_eq!(size_of::<AppBarDataV2>(), 40);
        assert_eq!(size_of::<AppBarMsg>(), 64);
        assert_eq!(std::mem::offset_of!(AppBarDataV2, rect), 16);
        assert_eq!(std::mem::offset_of!(AppBarMsg, message), 40);
        assert_eq!(std::mem::offset_of!(AppBarMsg, shared), 48);
        assert_eq!(std::mem::offset_of!(AppBarMsg, source_pid), 56);
        let mut msg =
            AppBarMsg { data: AppBarDataV2 { size: 40, hwnd: 1, callback: 0, edge: 3, rect: RECT::default(), param: 0 }, message: ABM_SETPOS, _pad0: 0, shared: 0x1234, source_pid: 42, _pad1: 0 };
        assert!(appbar_needs_remarshal(64, &msg));
        assert!(!appbar_needs_remarshal(32, &msg));
        msg.shared = 0;
        assert!(!appbar_needs_remarshal(64, &msg));
        msg.shared = 0x1234;
        msg.data.size = 48;
        assert!(!appbar_needs_remarshal(64, &msg));
    }
}
