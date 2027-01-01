//! A process command owns the same handles from menu entry through execution.
//! The taskbar's cached, current-desktop list is only an entry point.
use super::*;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

type Target = (isize, u32, isize);

#[derive(Debug, PartialEq, Clone)]
struct Member {
    helper: bool,
    helper_owner: Option<isize>,
    kind: String,
    target: Target,
    desktop: GUID,
    thread: u32,
    visible: bool,
    cloak: u32,
    app: String,
}

struct Process {
    handle: OwnedHandle,
    exe: String,
    app: String,
}

impl Process {
    fn open(owner: u32) -> Option<Self> {
        if owner == 0 || owner == std::process::id() || is_shell(owner) { return None; }
        unsafe {
            let raw = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, owner).ok()?;
            let handle = OwnedHandle::from_raw_handle(raw.0);
            let mut path = [0u16; 1024];
            let mut len = path.len() as u32;
            QueryFullProcessImageNameW(raw, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len).ok()?;
            let exe = String::from_utf16(&path[..len as usize]).ok()?;
            if exe.is_empty() || exe.to_ascii_lowercase().ends_with("\\explorer.exe") { return None; }
            let mut name = [0u16; 256];
            let mut size = name.len() as u32;
            let result = GetApplicationUserModelId(raw, &mut size, Some(PWSTR(name.as_mut_ptr())));
            let app = if result.is_ok() { text(&name) }
                else if matches!(result, APPMODEL_ERROR_NO_APPLICATION | APPMODEL_ERROR_NO_PACKAGE) { String::new() }
                else { return None };
            Some(Self { handle, exe, app })
        }
    }

    fn raw(&self) -> HANDLE { HANDLE(self.handle.as_raw_handle()) }

    fn live(&self, owner: u32) -> bool {
        unsafe {
            let shell = pid(GetShellWindow());
            shell != 0 && owner != shell && GetProcessId(self.raw()) == owner && WaitForSingleObject(self.raw(), 0) == WAIT_TIMEOUT
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeError {
    Changed,
    Access,
    Identity,
    Desktop,
    Inspection,
}

pub struct TaskScope {
    processes: HashMap<u32, Process>,
    listed: Vec<Target>,
    members: Vec<Member>,
    tray: Option<isize>,
}

// No taskbar visibility, owner, style, title or current-desktop filter. A hidden
// untitled, uncloaked utility host is not a user window.
fn user_window(visible: bool, cloak: u32, titled: bool) -> bool {
    visible || cloak != 0 || titled
}

// Include even hidden helpers in the enumeration fence. A process could have
// opened a new window while we were asking the shell about another one.
fn enumerate(processes: &HashMap<u32, Process>) -> Option<Vec<(isize, u32, u32)>> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    unsafe { EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize)).ok()?; }
    let mut targets = vec![];
    for h in all {
        let mut owner = 0;
        let thread = unsafe { GetWindowThreadProcessId(h, Some(&mut owner)) };
        if thread == 0 || owner == 0 { return None; }
        if processes.contains_key(&owner) { targets.push((id(h), owner, thread)); }
    }
    targets.sort_unstable();
    Some(targets)
}

// Chromium and Electron use hidden top-level message sinks with nonempty
// titles. Never infer a helper from a browser executable, title or widget
// class. Keep its ownership, app identity and thread in the comparison.
fn message_sink(visible: bool, cloak: u32, kind: &str) -> bool {
    !visible && cloak == 0 && matches!(kind, "Chrome_MessageWindow" | "Chrome_SystemMessageWindow" | "Base_PowerMessageWindow")
}

fn classify(dock: bool, visible: bool, cloak: u32, kind: &str, desktop: GUID) -> std::result::Result<bool, ScopeError> {
    let helper = dock && message_sink(visible, cloak, kind);
    if !helper && desktop == GUID::zeroed() { return Err(ScopeError::Desktop); }
    Ok(helper)
}

// Windows returns TYPE_E_ELEMENTNOTFOUND for these zero-area service
// popups. Neither a generic lookup failure nor a null desktop is enough.
const NO_DESKTOP_ENTRY: HRESULT = HRESULT(0x8002802B_u32 as i32);

fn service_popup(kind: &str, style: u32, ex: u32, empty: bool, owned: bool) -> bool {
    if !empty || ex != 0 { return false; }
    let popup = WS_POPUP.0 | WS_CLIPSIBLINGS.0;
    match kind {
        "IME" | "MSCTFIME UI" => owned && style == (popup | WS_DISABLED.0),
        "OleDdeWndClass" => !owned && style == popup,
        _ => false,
    }
}

fn service_candidate(dock: bool, visible: bool, cloak: u32, failure: Option<HRESULT>) -> bool {
    dock && !visible && cloak == 0 && failure == Some(NO_DESKTOP_ENTRY)
}

fn service_owner(h: HWND, kind: &str, process: u32) -> Option<isize> {
    unsafe {
        let mut r = RECT::default();
        GetWindowRect(h, &mut r).ok()?;
        let style = GetWindowLongW(h, GWL_STYLE) as u32;
        SetLastError(ERROR_SUCCESS);
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        if ex == 0 && GetLastError() != ERROR_SUCCESS { return None; }
        SetLastError(ERROR_SUCCESS);
        let owner = match GetWindow(h, GW_OWNER) {
            Ok(parent) if pid(parent) == process => id(parent),
            Err(_) if GetLastError() == ERROR_SUCCESS => 0,
            _ => return None,
        };
        service_popup(kind, style, ex, r.left == r.right && r.top == r.bottom, owner != 0).then_some(owner)
    }
}

fn inspect(processes: &HashMap<u32, Process>, dock: bool) -> std::result::Result<Vec<Member>, ScopeError> {
    use ScopeError::*;
    let mut members = vec![];
    unsafe {
        let desktops: IVirtualDesktopManager = CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL).map_err(|_| Desktop)?;
        // A destroyed, unrelated HWND can invalidate the first enumeration.
        // Restart the whole pass once. Never accept a partial list or retry the closing fence.
        let initial = enumerate(processes).or_else(|| enumerate(processes)).ok_or(Inspection)?;
        for &(window, owner, thread) in &initial {
            let process = &processes[&owner];
            let h = hwnd(window);
            let visible = IsWindowVisible(h).as_bool();
            let mut cloak = 0u32;
            DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloak as *mut _ as _, 4).map_err(|_| Inspection)?;
            SetLastError(ERROR_SUCCESS);
            let length = GetWindowTextLengthW(h);
            if length == 0 && GetLastError() != ERROR_SUCCESS { return Err(Inspection); }
            if !user_window(visible, cloak, length > 0) { continue; }
            let monitor = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize;
            let kind = class(h);
            if monitor == 0 || kind.is_empty() || kind == "ApplicationFrameWindow" { return Err(Identity); }
            let lookup = desktops.GetWindowDesktopId(h);
            let helper_owner = if service_candidate(dock, visible, cloak, lookup.as_ref().err().map(|e| e.code())) {
                service_owner(h, &kind, owner)
            } else { None };
            let desktop = lookup.unwrap_or_default();
            let helper = helper_owner.is_some() || classify(dock, visible, cloak, &kind, desktop)?;
            let props: IPropertyStore = SHGetPropertyStoreForWindow(h).map_err(|_| Identity)?;
            let mut app = props.GetValue(&PKEY_AppUserModel_ID).map_err(|_| Identity)?.to_string();
            if app.is_empty() { app.clone_from(&process.app); }
            if pid(h) != owner { return Err(Changed); }
            members.push(Member { helper, helper_owner, kind, target: (id(h), owner, monitor), desktop, thread, visible, cloak, app });
        }
        if enumerate(processes).ok_or(Inspection)? != initial { return Err(Changed); }
    }
    Ok(members)
}

// An input service can have no AppUserModelID even when its owning
// window has one. Resolve only through inspected same-thread owners.
// Preserve raw IDs and owner links in the snapshot for reinspection.
fn member_app<'a>(mut m: &'a Member, members: &'a [Member]) -> Option<&'a str> {
    let original = m;
    for depth in 0..members.len() {
        if !m.helper {
            return (original.app.is_empty() || original.app.eq_ignore_ascii_case(&m.app)).then_some(&m.app);
        }
        if !matches!(m.kind.as_str(), "IME" | "MSCTFIME UI") {
            // A standalone message sink cannot establish another helper's identity.
            return (depth == 0).then_some(&m.app);
        }
        let owner = m.helper_owner.filter(|&h| h != 0)?;
        m = members.iter().find(|w| w.target.0 == owner && w.target.1 == m.target.1 && w.thread == m.thread)?;
    }
    None // Cyclic ownership.
}

// A shared process cannot silently add another app to the command. Do not
// infer the identity of an off-list window from its title or filename.
fn consistent(listed: &[Target], members: &[Member], wins: &[Win]) -> bool {
    !listed.is_empty() && listed.iter().all(|w| members.iter().any(|m| !m.helper && m.target == *w))
        && members.iter().all(|m| {
            let Some(app) = member_app(m, members) else { return false };
            listed.iter().any(|w| w.1 == m.target.1) && listed.iter().filter(|w| w.1 == m.target.1).all(|w| {
                wins.iter().any(|v| (v.hwnd, v.pid, v.monitor) == *w && v.aumid.eq_ignore_ascii_case(app))
            })
        })
}

// Inspect every owner before acting on the first. Execution receives only the
// retained objects, never a numeric PID to resolve again.
fn checked_batch<H>(
    held: &HashMap<u32, H>, before: &[Member], after: Option<Vec<Member>>,
    live: impl Fn(u32, &H) -> bool, apply: impl FnOnce(&HashMap<u32, H>) -> bool,
) -> bool {
    !held.is_empty() && after.as_deref() == Some(before)
        && held.iter().all(|(&pid, handle)| live(pid, handle)) && apply(held)
}

impl TaskScope {
    pub fn capture(listed: &[Target], wins: &[Win]) -> std::result::Result<Self, ScopeError> {
        let mut processes = HashMap::new();
        for &(h, owner, _) in listed {
            if let std::collections::hash_map::Entry::Vacant(slot) = processes.entry(owner) {
                slot.insert(Process::open(owner).ok_or(ScopeError::Access)?);
            }
            let w = wins.iter().find(|w| w.hwnd == h && w.pid == owner).ok_or(ScopeError::Changed)?;
            if !processes[&owner].exe.eq_ignore_ascii_case(&w.exe) { return Err(ScopeError::Identity); }
        }
        let members = inspect(&processes, true)?;
        if !consistent(listed, &members, wins) { return Err(ScopeError::Identity); }
        if !processes.iter().all(|(&pid, p)| p.live(pid)) { return Err(ScopeError::Changed); }
        Ok(Self { processes, listed: listed.to_vec(), members, tray: None })
    }

    // The tray retains its separate confirmation and may have no user windows.
    pub fn capture_tray(owner: u32, icon: isize) -> Option<Self> {
        let process = Process::open(owner)?;
        let processes = HashMap::from([(owner, process)]);
        let members = inspect(&processes, false).ok()?;
        if members.iter().any(|m| m.app != members[0].app) { return None; }
        if pid(hwnd(icon)) != owner || !processes[&owner].live(owner) { return None; }
        Some(Self { processes, listed: vec![], members, tray: Some(icon) })
    }

    pub fn tray_matches(&self, owner: u32, icon: isize) -> bool {
        self.tray == Some(icon) && self.processes.contains_key(&owner) && pid(hwnd(icon)) == owner
    }

    pub fn listed(&self) -> &[Target] { &self.listed }
    pub fn targets(&self) -> Vec<Target> { self.members.iter().filter(|m| !m.helper).map(|m| m.target).collect() }

    fn checked(&self, apply: impl FnOnce(&HashMap<u32, Process>) -> bool) -> bool {
        checked_batch(&self.processes, &self.members, inspect(&self.processes, self.tray.is_none()).ok(),
            |owner, p| p.live(owner) && self.tray.is_none_or(|icon| pid(hwnd(icon)) == owner), apply)
    }

    pub fn terminate(self) -> bool {
        self.checked(|held| held.values().all(|p| unsafe { TerminateProcess(p.raw(), 1).is_ok() }))
    }

    pub fn request_close(&self) -> bool {
        self.checked(|held| {
            if held.len() != 1 || self.tray.is_some() { return false; }
            for m in self.members.iter().filter(|m| !m.helper) {
                if pid(hwnd(m.target.0)) != m.target.1 { return false; }
                close(m.target.0);
            }
            true
        })
    }

    pub fn exited(self) -> bool {
        self.processes.len() == 1 && self.processes.values().all(|p| unsafe { WaitForSingleObject(p.raw(), 15000) == WAIT_OBJECT_0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(h: isize, desktop: u128, cloak: u32) -> Member {
        Member { helper: false, helper_owner: None, kind: "Chrome_WidgetWin_1".into(), target: (h, 42, 1), desktop: GUID::from_u128(desktop), thread: 7, visible: true, cloak, app: "Demo".into() }
    }

    #[test]
    fn only_exact_hidden_service_popups_can_use_the_missing_desktop_entry_path() {
        let missing = Some(NO_DESKTOP_ENTRY);
        assert!(service_candidate(true, false, 0, missing));
        assert!(!service_candidate(false, false, 0, missing));
        assert!(!service_candidate(true, true, 0, missing));
        assert!(!service_candidate(true, false, 2, missing));
        assert!(!service_candidate(true, false, 0, None));
        assert!(!service_candidate(true, false, 0, Some(E_ACCESSDENIED)));
        for (kind, style, owned) in [("IME", 0x8c000000, true), ("MSCTFIME UI", 0x8c000000, true),
                                      ("OleDdeWndClass", 0x84000000, false)] {
            assert!(service_popup(kind, style, 0, true, owned));
            assert!(!service_popup(kind, style, 0, false, owned));
            assert!(!service_popup(kind, style, 0, true, !owned));
            assert!(!service_popup(kind, style | WS_CAPTION.0, 0, true, owned));
            assert!(!service_popup(kind, style, WS_EX_APPWINDOW.0, true, owned));
            assert!(!service_popup("Chrome_WidgetWin_1", style, 0, true, owned));
            assert_eq!(classify(true, false, 0, kind, GUID::zeroed()), Err(ScopeError::Desktop));
            assert_eq!(classify(true, true, 0, kind, GUID::from_u128(1)), Ok(false));
        }
    }

    #[test]
    fn input_helpers_need_an_unambiguous_chain_and_stable_membership() {
        let wins = [Win { hwnd: 1, title: String::new(), exe: String::new(), aumid: "Demo".into(), pid: 42, minimized: false, monitor: 1 }];
        let listed = vec![(1, 42, 1)];
        let service = |h, owner, kind: &str, app: &str| Member {
            helper: true, helper_owner: Some(owner), kind: kind.into(), app: app.into(), visible: false, ..window(h, 0, 0)
        };
        let members = vec![window(1, 10, 0), service(2, 1, "IME", ""), service(3, 2, "MSCTFIME UI", "")];
        assert!(consistent(&listed, &members, &wins));
        let mut packaged = members.clone();
        packaged.push(service(4, 0, "OleDdeWndClass", "Demo"));
        assert!(consistent(&listed, &packaged, &wins));
        let scope = TaskScope { processes: HashMap::new(), listed: listed.clone(), members: packaged.clone(), tray: None };
        assert_eq!(scope.targets(), listed);
        packaged[3].app.clear();
        assert!(!consistent(&listed, &packaged, &wins));
        let mut named = members.clone();
        named[1].app = "Demo".into();
        assert!(consistent(&listed, &named, &wins));
        named[1].helper_owner = Some(3);
        assert!(!consistent(&listed, &named, &wins));
        for change in 0..7 {
            let mut altered = members.clone();
            match change {
                0 => altered[1].helper_owner = Some(3),
                1 => altered[1].helper_owner = Some(99),
                2 => altered[1].thread += 1,
                3 => altered[1].target.1 += 1,
                4 => altered[1].app = "Other".into(),
                5 => altered[1].helper = false,
                _ => altered[1].helper_owner = None,
            }
            assert!(!consistent(&listed, &altered, &wins));
        }
        let mut relinked = members.clone();
        relinked[2].helper_owner = Some(1);
        assert!(consistent(&listed, &relinked, &wins));
        assert!(!checked_batch(&HashMap::from([(42, ())]), &members, Some(relinked), |_, _| true, |_| panic!("owner changed")));
    }

    #[test]
    fn hidden_message_sinks_remain_in_the_fence_but_not_in_the_command() {
        for kind in ["Chrome_MessageWindow", "Chrome_SystemMessageWindow", "Base_PowerMessageWindow"] {
            let missing = GUID::zeroed();
            assert_eq!(classify(true, false, 0, kind, missing), Ok(true));
            for (dock, visible, cloak) in [(true, true, 0), (true, false, 2), (false, false, 0)] {
                assert_eq!(classify(dock, visible, cloak, kind, missing), Err(ScopeError::Desktop));
                assert_eq!(classify(dock, visible, cloak, kind, GUID::from_u128(1)), Ok(false));
            }
        }
        for kind in ["Chrome_WidgetWin_0", "Chrome_WidgetWin_1", "#32770", "Document"] {
            assert_eq!(classify(true, false, 0, kind, GUID::zeroed()), Err(ScopeError::Desktop));
        }
        let wins = [Win { hwnd: 1, title: String::new(), exe: String::new(), aumid: "Demo".into(), pid: 42, minimized: false, monitor: 1 }];
        let listed = vec![(1, 42, 1)];
        let helper = Member { helper: true, visible: false, kind: "Chrome_MessageWindow".into(), ..window(2, 0, 0) };
        let mut members = vec![window(1, 10, 0), helper];
        assert!(consistent(&listed, &members, &wins));
        let scope = TaskScope { processes: HashMap::new(), listed: listed.clone(), members: members.clone(), tray: None };
        assert_eq!(scope.targets(), listed);
        members[1].app = "Other".into();
        assert!(!consistent(&listed, &members, &wins));
        members[1].app = "Demo".into();
        members[1].target.1 = 43;
        assert!(!consistent(&listed, &members, &wins));
        members[1].target.1 = 42;
        members[1].helper = false;
        assert!(!checked_batch(&HashMap::from([(42, ())]), &scope.members, Some(members), |_, _| true, |_| panic!("changed helper")));
    }

    #[test]
    fn off_list_and_cloaked_documents_count_on_the_same_display() {
        let wins = [Win { hwnd: 1, title: String::new(), exe: String::new(), aumid: "Demo".into(), pid: 42, minimized: false, monitor: 1 }];
        let listed = [(1, 42, 1)];
        let mut members = vec![window(1, 10, 0), window(2, 20, 2), window(3, 10, 0)];
        assert!(user_window(false, 2, false));
        assert!(user_window(false, 0, true));
        assert!(user_window(true, 0, false));
        assert!(!user_window(false, 0, false));
        assert!(consistent(&listed, &members, &wins));
        let scope = TaskScope { processes: HashMap::new(), listed: listed.to_vec(), members: members.clone(), tray: None };
        assert_eq!(scope.listed(), [(1, 42, 1)]);
        assert_eq!(scope.targets(), [(1, 42, 1), (2, 42, 1), (3, 42, 1)]);
        members[1].app = "Other".into();
        assert!(!consistent(&listed, &members, &wins));
        assert!(!consistent(&listed, &members[2..], &wins));
    }

    #[test]
    fn failed_inspection_changed_desktop_owner_display_or_membership_cancels_the_batch() {
        let held = HashMap::from([(42, "original")]);
        let before = vec![window(1, 10, 0), window(2, 20, 2)];
        let reject = |after| assert!(!checked_batch(&held, &before, after, |_, _| true, |_| panic!("unexpected dispatch")));
        reject(None);
        reject(Some(before[..1].to_vec()));
        let mut extra = before.clone();
        extra.push(window(3, 30, 2));
        reject(Some(extra));
        for change in 0..6 {
            let mut now = before.clone();
            match change {
                0 => now[1].desktop = GUID::from_u128(30),
                1 => now[1].target.1 = 99,
                2 => now[1].target.2 = 2,
                3 => now[1].thread += 1,
                4 => now[1].app = "Other".into(),
                _ => now[1].cloak = 0,
            }
            reject(Some(now));
        }
    }

    #[test]
    fn dead_original_prevents_all_dispatch_even_if_pid_has_a_new_owner() {
        let held = HashMap::from([(42, "original"), (43, "second")]);
        let before = vec![window(1, 10, 0)];
        let mut current = held.clone();
        current.insert(42, "replacement");
        assert!(!checked_batch(&held, &before, Some(before.clone()),
            |pid, handle| current.get(&pid) == Some(handle), |_| panic!("partial dispatch")));
        assert!(checked_batch(&held, &before, Some(before.clone()), |_, _| true,
            |batch| std::ptr::eq(batch, &held) && batch[&42] == "original"));
    }
}
