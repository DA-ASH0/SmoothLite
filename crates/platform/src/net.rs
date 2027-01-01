//! Connection, Wi-Fi networks, Bluetooth.
use crate::Post;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Bluetooth::*;
use windows::Devices::Enumeration::*;
use windows::Devices::Radios::*;
use windows::Networking::Connectivity::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::WiFi::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Wifi {
    pub ssid: String,
    /// 0–100.
    pub signal: u32,
    pub secure: bool,
    pub known: bool,
    pub connected: bool,
    /// What Windows calls it; not always the name of the network.
    pub profile: String,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bluetooth {
    pub name: String,
    pub connected: bool,
    pub battery: Option<u8>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route { Ethernet, Wifi, Other }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Access {
    #[default]
    Unknown,
    Offline,
    Local,
    Internet(Route),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Net {
    pub access: Access,
    /// Name of the connection; the network's name on Wi-Fi.
    pub name: String,
    /// Live physical links, independent of the preferred internet profile.
    pub ethernet: bool,
    pub ethernet_present: bool,
    pub wireless: bool,
    pub links_known: bool,
    pub wifi_name: String,
    /// 0–4.
    pub bars: Option<u8>,
    /// None means absent, unavailable or ambiguous. Never infer Off from an error.
    pub wifi_present: bool,
    pub wifi_adapter: Option<GUID>,
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub networks: Vec<Wifi>,
    pub scanning: bool,
    /// Windows wants the location permission before it lists networks.
    pub blocked: bool,
    /// The failed target and whether the attempt used a newly entered password.
    pub failed: Option<(Network, bool)>,
    pub devices: Vec<Bluetooth>,
}
/// Identity of a displayed network. Signal strength can change without replacing it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub adapter: GUID,
    pub ssid: String,
    secure: bool,
    known: bool,
    connected: bool,
    profile: String,
}

impl Network {
    fn new(adapter: GUID, w: &Wifi) -> Self {
        Self { adapter, ssid: w.ssid.clone(), secure: w.secure, known: w.known, connected: w.connected, profile: w.profile.clone() }
    }
    fn matches(&self, adapter: Option<GUID>, w: &Wifi) -> bool {
        adapter == Some(self.adapter) && self.ssid == w.ssid && self.secure == w.secure
            && self.known == w.known && self.connected == w.connected && self.profile == w.profile
    }
}

impl Net {
    pub fn join_failed(&self, w: &Wifi) -> bool {
        self.failed.as_ref().is_some_and(|(target, _)| target.matches(self.wifi_adapter, w))
    }

    pub fn password_help(&self, entry: Option<&str>) -> bool {
        !self.blocked && self.networks.iter().any(|w| w.secure && !w.connected &&
            ((!w.known && entry == Some(w.ssid.as_str())) || (self.join_failed(w) && matches!(self.failed, Some((_, true))))))
    }

    pub fn network(&self, ssid: &str, connected: bool) -> Option<Network> {
        if self.wifi != Some(true) { return None; }
        let w = unique(self.networks.iter().filter(|w| w.ssid == ssid && w.connected == connected))?;
        Some(Network::new(self.wifi_adapter?, w))
    }
}

#[test]
fn password_help_requires_entry_or_the_same_failed_password_attempt() {
    let mut net = Net { wifi: Some(true), wifi_adapter: Some(GUID::from_u128(1)),
        networks: vec![Wifi { ssid: "Sample".into(), ..Default::default() }], ..Default::default() };
    net.failed = Some((net.network("Sample", false).unwrap(), false));
    assert!(!net.password_help(None));
    net.networks[0].secure = true;
    assert!(net.password_help(Some("Sample")));
    net.networks[0].known = true;
    let target = net.network("Sample", false).unwrap();
    net.failed = Some((target.clone(), false));
    assert!(!net.password_help(None));
    net.failed = Some((target, true));
    assert!(net.password_help(None));
    net.networks[0].profile = "Different".into();
    assert!(!net.password_help(None));
}

#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
    Subscribe,
    Recheck,
    /// Look around for Wi-Fi networks.
    Scan,
    Scanned(Instant),
    /// List paired Bluetooth devices.
    Devices,
    WifiPower(Option<GUID>, bool),
    BluetoothPower(bool),
    Connect(Network, Option<String>),
    Check(u64, Network, u8, bool),
    Disconnect(Network),
}

fn radio(kind: RadioKind) -> Option<Radio> {
    let radios = Radio::GetRadiosAsync().ok()?.join().ok()?;
    let mut matched = None;
    for r in radios {
        if r.Kind().ok()? != kind { continue; }
        if kind != RadioKind::WiFi { return Some(r); }
        if matched.is_some() { return None; }
        matched = Some(r);
    }
    matched
}
fn power(kind: RadioKind, on: bool) {
    let _ = Radio::RequestAccessAsync().and_then(|a| a.join());
    if let Some(r) = radio(kind) {
        let _ = r.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).and_then(|a| a.join());
    }
}

fn links(rows: &[windows::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2], adapter: Option<GUID>) -> (bool, bool, bool, Route) {
    let mut route = Route::Other;
    use windows::Win32::NetworkManagement::{IpHelper::*, Ndis::*};
    let mut present = false;
    let mut wired = false;
    let mut wireless = false;
    for row in rows {
        // MIB_IF_ROW2 packs HardwareInterface into bit 0 and FilterInterface into bit 1.
        if row.InterfaceAndOperStatusFlags._bitfield & 3 != 1 { continue; }
        let ethernet = row.Type == IF_TYPE_ETHERNET_CSMACD && row.PhysicalMediumType != NdisPhysicalMediumBluetooth;
        present |= ethernet;
        if row.OperStatus != IfOperStatusUp || row.MediaConnectState != MediaConnectStateConnected {
            continue;
        }
        if adapter == Some(row.InterfaceGuid) {
            if ethernet { route = Route::Ethernet; }
            if row.Type == IF_TYPE_IEEE80211 { route = Route::Wifi; }
        }
        wired |= ethernet;
        wireless |= row.Type == IF_TYPE_IEEE80211;
    }
    (wired, wireless, present, route)
}

#[derive(Default, Debug, PartialEq, Clone, Copy)]
struct Wireless {
    present: bool,
    target: Option<GUID>,
}

fn unique<T>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let value = values.next()?;
    values.next().is_none().then_some(value)
}

fn wireless(rows: &[windows::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2], preferred: Option<GUID>) -> Wireless {
    use windows::Win32::NetworkManagement::{IpHelper::*, Ndis::*};
    let candidates = rows.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 3 == 1
        && r.Type == IF_TYPE_IEEE80211 && r.OperStatus != IfOperStatusNotPresent && r.InterfaceGuid != GUID::zeroed());
    let present = candidates.clone().next().is_some();
    let connected = candidates.clone().filter(|r| r.OperStatus == IfOperStatusUp && r.MediaConnectState == MediaConnectStateConnected)
        .map(|r| r.InterfaceGuid);
    let target = if connected.clone().next().is_some() {
        preferred.filter(|id| connected.clone().any(|g| g == *id)).or_else(|| unique(connected))
    } else {
        unique(candidates.filter(|r| r.AdminStatus == NET_IF_ADMIN_STATUS_UP).map(|r| r.InterfaceGuid))
    };
    Wireless { present, target }
}

#[test]
fn wifi_target_uses_connected_hardware_and_refuses_ambiguous_fallbacks() {
    use windows::Win32::NetworkManagement::{IpHelper::*, Ndis::*};
    let first = GUID::from_u128(1);
    let second = GUID::from_u128(2);
    let mut a = MIB_IF_ROW2 { Type: IF_TYPE_IEEE80211, InterfaceGuid: first, AdminStatus: NET_IF_ADMIN_STATUS_UP,
        OperStatus: IfOperStatusDown, MediaConnectState: MediaConnectStateDisconnected, ..Default::default() };
    a.InterfaceAndOperStatusFlags._bitfield = 1;
    let mut b = MIB_IF_ROW2 { InterfaceGuid: second, ..a };
    assert_eq!(wireless(&[a, b], None), Wireless { present: true, target: None });
    b.OperStatus = IfOperStatusNotPresent;
    assert_eq!(wireless(&[b, a], Some(second)).target, Some(first));
    b.OperStatus = IfOperStatusUp;
    b.MediaConnectState = MediaConnectStateConnected;
    assert_eq!(wireless(&[a, b], Some(first)).target, Some(second));
    a.MediaConnectState = MediaConnectStateConnected;
    a.OperStatus = IfOperStatusUp;
    assert_eq!(wireless(&[a, b], None).target, None);
    assert_eq!(wireless(&[a, b], Some(second)).target, Some(second));
    b.InterfaceAndOperStatusFlags._bitfield = 3;
    assert_eq!(wireless(&[b, a], Some(second)).target, Some(first));
    assert_eq!(wireless(&[b], None), Wireless::default());
}

fn physical_links(adapter: Option<GUID>) -> Option<((bool, bool, bool, Route), Wireless)> {
    use windows::Win32::NetworkManagement::IpHelper::*;
    unsafe {
        let mut table = std::ptr::null_mut();
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return None;
        }
        // Windows allocates NumEntries contiguous rows and owns the allocation until FreeMibTable.
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let result = (links(rows, adapter), wireless(rows, adapter));
        FreeMibTable(table.cast());
        Some(result)
    }
}

#[test]
fn physical_links_ignore_tunnels_and_disconnected_radios() {
    use windows::Win32::NetworkManagement::{IpHelper::*, Ndis::*};
    let mut nic = MIB_IF_ROW2 { Type: IF_TYPE_ETHERNET_CSMACD, OperStatus: IfOperStatusUp, MediaConnectState: MediaConnectStateConnected, ..Default::default() };
    assert_eq!(links(&[nic], None), (false, false, false, Route::Other));
    nic.InterfaceAndOperStatusFlags._bitfield = 1;
    let mut wlan = MIB_IF_ROW2 { Type: IF_TYPE_IEEE80211, InterfaceGuid: GUID::from_u128(1), ..nic };
    assert_eq!(links(&[nic, wlan], Some(wlan.InterfaceGuid)).3, Route::Wifi);
    assert_eq!(links(&[nic, wlan], Some(nic.InterfaceGuid)).3, Route::Ethernet);
    assert_eq!(links(&[nic, wlan], Some(GUID::from_u128(2))).3, Route::Other);
    assert_eq!(links(&[nic, wlan], None), (true, true, true, Route::Other));
    wlan.MediaConnectState = MediaConnectStateDisconnected;
    assert_eq!(links(&[nic, wlan], None), (true, false, true, Route::Other));
    nic.MediaConnectState = MediaConnectStateDisconnected;
    assert_eq!(links(&[nic], None), (false, false, true, Route::Other));
    nic.InterfaceAndOperStatusFlags._bitfield = 3;
    assert_eq!(links(&[nic], None), (false, false, false, Route::Other));
    nic.InterfaceAndOperStatusFlags._bitfield = 1;
    nic.PhysicalMediumType = NdisPhysicalMediumBluetooth;
    assert_eq!(links(&[nic, wlan], None), (false, false, false, Route::Other));
}

fn access(level: Option<NetworkConnectivityLevel>, route: Route, linked: Option<bool>) -> Access {
    match level {
        Some(NetworkConnectivityLevel::InternetAccess) => Access::Internet(route),
        Some(NetworkConnectivityLevel::LocalAccess | NetworkConnectivityLevel::ConstrainedInternetAccess) => Access::Local,
        Some(NetworkConnectivityLevel::None) => match linked {
            Some(true) => Access::Local,
            Some(false) => Access::Offline,
            None => Access::Unknown,
        },
        _ => Access::Unknown,
    }
}

fn profile_level(result: &Result<ConnectionProfile>) -> Option<NetworkConnectivityLevel> {
    // windows-rs represents a successful null profile as Error::empty(). Keep
    // real API failures distinct from Windows reporting no active profile.
    match result {
        Ok(p) => p.GetNetworkConnectivityLevel().ok(),
        Err(e) if e.code() == S_OK => Some(NetworkConnectivityLevel::None),
        Err(_) => None,
    }
}

fn radio_state(value: Option<RadioState>) -> Option<bool> {
    match value {
        Some(RadioState::On) => Some(true),
        Some(RadioState::Off) => Some(false),
        _ => None,
    }
}

#[test]
fn radio_lookup_errors_and_disabled_states_do_not_mean_off() {
    assert_eq!(radio_state(None), None);
    assert_eq!(radio_state(Some(RadioState::Unknown)), None);
    assert_eq!(radio_state(Some(RadioState::Disabled)), None);
    assert_eq!(radio_state(Some(RadioState::Off)), Some(false));
    assert_eq!(radio_state(Some(RadioState::On)), Some(true));
    assert_eq!(unique([1, 2].into_iter()), None);
    assert_eq!(unique([2].into_iter()), Some(2));
}

// Read only connectivity metadata. Do not start a scan or request location access.
fn secondary_profile(id: GUID) -> Option<ConnectionProfile> {
    let profiles = NetworkInformation::GetConnectionProfiles().ok()?;
    unique(profiles.into_iter().filter(|p| p.NetworkAdapter().and_then(|a| a.NetworkAdapterId()).ok() == Some(id)
        && p.IsWlanConnectionProfile().unwrap_or(false)
        && p.GetNetworkConnectivityLevel().is_ok_and(|l| l != NetworkConnectivityLevel::None)))
}

fn status(n: &mut Net) {
    let result = NetworkInformation::GetInternetConnectionProfile();
    let level = profile_level(&result);
    let profile = result.ok();
    let adapter = profile.as_ref().and_then(|p| p.NetworkAdapter().ok())
        .and_then(|a| a.NetworkAdapterId().ok());
    let physical = physical_links(adapter);
    n.links_known = physical.is_some();
    let (links, wifi) = physical.unwrap_or(((false, false, false, Route::Other), Wireless::default()));
    n.wifi_adapter = wifi.target;
    n.wifi_present = wifi.present;
    let mut route;
    (n.ethernet, n.wireless, n.ethernet_present, route) = links;
    n.name.clear();
    n.wifi_name.clear();
    n.bars = None;
    if let Some(p) = profile.filter(|_| level != Some(NetworkConnectivityLevel::None)) {
        n.name = p.ProfileName().map(|s| s.to_string()).unwrap_or_default();
        if p.IsWlanConnectionProfile().unwrap_or(false) || route == Route::Wifi {
            route = Route::Wifi;
            n.wireless = true;
            n.wifi_present = true;
            if n.wifi_adapter != adapter { n.wifi_adapter = None; }
            n.wifi_name.clone_from(&n.name);
            n.bars = p.GetSignalBars().and_then(|b| b.Value()).ok().filter(|v| *v <= 4);
        }
    }
    if n.wireless && route != Route::Wifi {
        if let Some(p) = n.wifi_adapter.and_then(secondary_profile) {
            n.wifi_name = p.ProfileName().map(|s| s.to_string()).unwrap_or_default();
            n.bars = p.GetSignalBars().and_then(|b| b.Value()).ok().filter(|v| *v <= 4);
        }
    }
    n.access = access(level, route, n.links_known.then_some(n.ethernet || n.wireless));
}

#[test]
fn connectivity_is_independent_of_link_and_lookup_failure() {
    use NetworkConnectivityLevel as Level;
    // A null profile (Level::None) alone cannot establish disconnection.
    let absent = profile_level(&Err(windows::core::Error::empty()));
    assert_eq!(absent, Some(Level::None));
    assert_eq!(access(absent, Route::Other, None), Access::Unknown);
    assert_eq!(access(Some(Level::InternetAccess), Route::Other, None), Access::Internet(Route::Other));
    assert_eq!(access(None, Route::Ethernet, Some(true)), Access::Unknown);
    assert_eq!(access(Some(Level::None), Route::Other, Some(false)), Access::Offline);
    assert_eq!(access(Some(Level::None), Route::Other, Some(true)), Access::Local);
    assert_eq!(access(Some(Level::ConstrainedInternetAccess), Route::Wifi, Some(true)), Access::Local);
    assert_eq!(access(Some(Level::LocalAccess), Route::Ethernet, Some(true)), Access::Local);
    assert_eq!(access(Some(Level::InternetAccess), Route::Other, Some(false)), Access::Internet(Route::Other));
}

struct Entry {
    wifi: Wifi,
    auth: DOT11_AUTH_ALGORITHM,
    cipher: DOT11_CIPHER_ALGORITHM,
}
struct Wlan {
    handle: HANDLE,
    interface: GUID,
}
impl Wlan {
    fn open(target: Option<GUID>) -> Option<Wlan> {
        let target = target?;
        unsafe {
            let (mut v, mut h) = (0, HANDLE::default());
            if WlanOpenHandle(2, None, &mut v, &mut h) != 0 {
                return None;
            }
            let mut l = std::ptr::null_mut();
            let mut w = Wlan { handle: h, interface: GUID::zeroed() };
            if WlanEnumInterfaces(h, None, &mut l) != 0 || l.is_null() {
                return None;
            }
            let ifaces = std::slice::from_raw_parts((*l).InterfaceInfo.as_ptr(), (*l).dwNumberOfItems as usize);
            let picked = ifaces.iter().find(|i| i.InterfaceGuid == target && i.isState != wlan_interface_state_not_ready)
                .map(|i| i.InterfaceGuid);
            WlanFreeMemory(l as _);
            picked.map(|interface| {
                w.interface = interface;
                w
            })
        }
    }
    fn entries(&self) -> std::result::Result<Vec<Entry>, u32> {
        unsafe {
            let mut l = std::ptr::null_mut();
            let r = WlanGetAvailableNetworkList(self.handle, &self.interface, 0, None, &mut l);
            if r != 0 || l.is_null() {
                return Err(r);
            }
            let mut out: Vec<Entry> = vec![];
            for n in std::slice::from_raw_parts((*l).Network.as_ptr(), (*l).dwNumberOfItems as usize) {
                let s = &n.dot11Ssid;
                let ssid = String::from_utf8_lossy(&s.ucSSID[..(s.uSSIDLength as usize).min(32)]).into_owned();
                if ssid.is_empty() {
                    continue;
                }
                let w = Wifi {
                    ssid,
                    signal: n.wlanSignalQuality,
                    secure: n.bSecurityEnabled.as_bool(),
                    known: n.dwFlags & 2 != 0,
                    connected: n.dwFlags & 1 != 0,
                    profile: crate::util::text(&n.strProfileName),
                };
                match out.iter_mut().find(|o| o.wifi.ssid == w.ssid) {
                    Some(o) => {
                        if (!o.wifi.secure && w.secure) || (w.secure == o.wifi.secure && w.signal > o.wifi.signal) {
                            o.auth = n.dot11DefaultAuthAlgorithm;
                            o.cipher = n.dot11DefaultCipherAlgorithm;
                        }
                        o.wifi.signal = o.wifi.signal.max(w.signal);
                        o.wifi.known |= w.known;
                        // Two different ones can have the same name. Better to ask for a password in vain.
                        o.wifi.secure |= w.secure;
                        if o.wifi.profile.is_empty() {
                            o.wifi.profile = w.profile;
                        }
                        o.wifi.connected |= w.connected;
                    }
                    None => out.push(Entry { wifi: w, auth: n.dot11DefaultAuthAlgorithm, cipher: n.dot11DefaultCipherAlgorithm }),
                }
            }
            WlanFreeMemory(l as _);
            out.sort_by_key(|e| (!e.wifi.connected, !e.wifi.known, std::cmp::Reverse(e.wifi.signal)));
            Ok(out)
        }
    }
    fn read(&self, net: &mut Net) {
        match self.list() {
            Ok(l) => (net.networks, net.blocked) = (l, false),
            Err(e) => { net.networks.clear(); net.blocked = e == ERROR_ACCESS_DENIED.0; }
        }
    }
    fn list(&self) -> std::result::Result<Vec<Wifi>, u32> {
        self.entries().map(|v| v.into_iter().map(|e| e.wifi).collect())
    }
    fn connect(&self, target: &Network, password: Option<&str>) -> Option<bool> {
        let entries = self.entries().ok()?;
        let e = unique(entries.iter().filter(|e| target.matches(Some(self.interface), &e.wifi)))?;
        if e.wifi.connected { return None; }
        let ssid = target.ssid.as_str();
        // Windows provides no ownership token for a saved profile. Never replace or delete
        // a profile by name, including when a connection fails or times out.
        let name = match password {
            None if e.wifi.known => e.wifi.profile.as_str(),
            pw if !e.wifi.known && pw.is_some() == e.wifi.secure => {
                let Some(xml) = profile_for(ssid, pw.unwrap_or_default(), e.auth, e.cipher) else { return Some(false) };
                let mut why = 0;
                if unsafe { WlanSetProfile(self.handle, &self.interface, 0, &HSTRING::from(xml), None, false, None, &mut why) } != 0 {
                    return Some(false);
                }
                ssid
            }
            _ => return None,
        };
        let name = HSTRING::from(name);
        let c = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(name.as_ptr()), dot11BssType: dot11_BSS_type_any, ..Default::default() };
        Some(unsafe { WlanConnect(self.handle, &self.interface, &c, None) } == 0)
    }
    fn disconnect(&self, target: &Network) {
        if self.list().is_ok_and(|list| list.iter().any(|w| w.connected && target.matches(Some(self.interface), w))) {
            unsafe { WlanDisconnect(self.handle, &self.interface, None); }
        }
    }
}
impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.handle, None);
        }
    }
}

// WlanScan returns before Windows has a new list. Keep the handle until the
// answer, without holding up requests to join a network or switch Wi-Fi off.
struct Scan {
    // Dropped first: WlanCloseHandle waits for callbacks using `notice`.
    wlan: Wlan,
    notice: Arc<Notice>,
}
struct Notice {
    interface: GUID,
    until: Instant,
    tx: Sender<Cmd>,
}
unsafe extern "system" fn scanned(data: *mut L2_NOTIFICATION_DATA, context: *mut std::ffi::c_void) {
    let (Some(d), Some(n)) = (unsafe { data.as_ref() }, unsafe { context.cast::<Notice>().as_ref() }) else { return };
    if d.NotificationSource != WLAN_NOTIFICATION_SOURCE_ACM || d.InterfaceGuid != n.interface {
        return;
    }
    let code = WLAN_NOTIFICATION_ACM(d.NotificationCode as i32);
    if code == wlan_notification_acm_scan_complete || code == wlan_notification_acm_scan_fail {
        let _ = n.tx.send(Cmd::Scanned(n.until));
    }
}
impl Scan {
    fn start(wlan: Wlan, tx: Sender<Cmd>) -> Option<Self> {
        let notice = Arc::new(Notice { interface: wlan.interface, until: Instant::now() + Duration::from_secs(4), tx });
        let scan = Self { wlan, notice };
        let w = &scan.wlan;
        unsafe {
            // If notifications are unavailable the deadline still gives us one fresh read.
            WlanRegisterNotification(w.handle, WLAN_NOTIFICATION_SOURCE_ACM, false, Some(scanned), Some(Arc::as_ptr(&scan.notice).cast()), None, None);
            (WlanScan(w.handle, &w.interface, None, None, None) == 0).then_some(scan)
        }
    }
}

fn profile_for(ssid: &str, password: &str, auth: DOT11_AUTH_ALGORITHM, cipher: DOT11_CIPHER_ALGORITHM) -> Option<String> {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let enc = if cipher == DOT11_CIPHER_ALGO_TKIP { "TKIP" } else { "AES" };
    let (auth_name, enc_name, mode, has_key) = match auth {
        DOT11_AUTH_ALGO_80211_OPEN => ("open", "none", "manual", false),
        DOT11_AUTH_ALGO_WPA3_SAE => ("WPA3SAE", "AES", "auto", true),
        DOT11_AUTH_ALGO_RSNA_PSK => ("WPA2PSK", enc, "auto", true),
        DOT11_AUTH_ALGO_WPA_PSK => ("WPAPSK", enc, "auto", true),
        _ => return None,
    };
    if has_key && password.is_empty() {
        return None;
    }
    let key = if has_key { format!("<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", esc(password)) } else { String::new() };
    // Anybody can put up an open network with the same name, so those are never joined unasked.
    let s = esc(ssid);
    Some(format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{s}</name><SSIDConfig><SSID><name>{s}</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>{mode}</connectionMode><MSM><security><authEncryption><authentication>{auth_name}</authentication><encryption>{enc_name}</encryption><useOneX>false</useOneX></authEncryption>{key}</security></MSM></WLANProfile>"))
}

fn paired() -> Vec<Bluetooth> {
    const CONNECTED: &HSTRING = h!("System.Devices.Aep.IsConnected");
    const BATTERY: &HSTRING = h!("{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2");
    let ask = |selector: Result<HSTRING>| -> Result<Vec<Bluetooth>> {
        let props: windows_collections::IIterable<HSTRING> = vec![CONNECTED.clone()].into();
        let all = DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&selector?, &props)?.join()?;
        Ok(all
            .into_iter()
            .filter_map(|d| {
                let on = d.Properties().ok()?.Lookup(CONNECTED).ok().and_then(|v| v.cast::<windows::Foundation::IReference<bool>>().ok()?.Value().ok()).unwrap_or(false);
                Some(Bluetooth { name: d.Name().ok()?.to_string(), connected: on, battery: None })
            })
            .collect())
    };
    let mut out = ask(BluetoothDevice::GetDeviceSelectorFromPairingState(true)).unwrap_or_default();
    for d in ask(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)).unwrap_or_default() {
        match out.iter_mut().find(|o| o.name == d.name) {
            Some(o) => o.connected |= d.connected,
            None => out.push(d),
        }
    }
    // Battery levels hang on a driver-level device with a similar name.
    if out.iter().any(|d| d.connected) {
        let levels = || -> Result<Vec<(String, u8)>> {
            let props: windows_collections::IIterable<HSTRING> = vec![BATTERY.clone()].into();
            let all = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(h!("System.Devices.DeviceInstanceId:~<\"BTH\""), &props, DeviceInformationKind::Device)?.join()?;
            Ok(all
                .into_iter()
                .filter_map(|d| {
                    let v = d.Properties().ok()?.Lookup(BATTERY).ok()?.cast::<windows::Foundation::IReference<u8>>().ok()?.Value().ok()?;
                    Some((d.Name().ok()?.to_string(), v))
                })
                .collect())
        };
        for (name, v) in levels().unwrap_or_default() {
            if let Some(d) = out.iter_mut().find(|d| d.connected && name.starts_with(&d.name)) {
                d.battery = Some(v.min(100));
            }
        }
    }
    out.retain(|d| !d.name.is_empty());
    out.sort_by_key(|d| (!d.connected, d.name.to_lowercase()));
    out
}

#[derive(Default)]
struct Recovery {
    recheck: Option<Instant>,
}

impl Recovery {
    fn observe(&mut self, cmd: &Cmd, now: Instant) {
        if matches!(cmd, Cmd::Refresh | Cmd::Subscribe | Cmd::WifiPower(..) | Cmd::Disconnect(_) | Cmd::Connect(..)) {
            // Profile and adapter events can arrive out of order. Keep a single
            // trailing deadline even when notifications arrive in a burst.
            self.recheck = Some(now + Duration::from_millis(1800));
        }
    }

    fn next(&mut self, rx: &Receiver<Cmd>, scan: Option<Instant>) -> Option<Cmd> {
        let Some(until) = scan.into_iter().chain(self.recheck).min() else { return rx.recv().ok() };
        match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(c) => Some(c),
            Err(RecvTimeoutError::Disconnected) => None,
            Err(RecvTimeoutError::Timeout) if scan == Some(until) => Some(Cmd::Scanned(until)),
            Err(RecvTimeoutError::Timeout) => {
                self.recheck = None;
                Some(Cmd::Recheck)
            }
        }
    }
}

#[test]
fn refresh_bursts_settle_after_the_last_event_without_delaying_scans() {
    let (_tx, rx) = channel();
    let mut recovery = Recovery::default();
    let start = Instant::now() - Duration::from_secs(5);
    recovery.observe(&Cmd::Subscribe, start);
    recovery.observe(&Cmd::Refresh, start + Duration::from_millis(1750));
    recovery.observe(&Cmd::Devices, start + Duration::from_secs(2));
    let end = start + Duration::from_millis(3550);
    assert_eq!(recovery.recheck, Some(end));
    let scan = start + Duration::from_secs(3);
    assert!(matches!(recovery.next(&rx, Some(scan)), Some(Cmd::Scanned(t)) if t == scan));
    assert_eq!(recovery.recheck, Some(end));
    let cmd = recovery.next(&rx, Some(Instant::now())).unwrap();
    assert!(matches!(cmd, Cmd::Recheck));
    recovery.observe(&cmd, Instant::now());
    assert_eq!(recovery.recheck, None);
}

// Only the latest attempt on the same adapter may update the network list.
#[derive(Default)]
struct Attempts(u64);

impl Attempts {
    fn invalidate(&mut self) { self.0 = self.0.wrapping_add(1); }
    fn pending(&self, token: u64, target: &Network, net: &Net) -> bool {
        self.current(token, target.adapter, net) && !net.blocked &&
            net.networks.iter().any(|w| !w.connected && target.matches(net.wifi_adapter, w))
    }

    fn current(&self, token: u64, adapter: GUID, net: &Net) -> bool {
        self.0 == token && net.wifi_adapter == Some(adapter) && net.wifi == Some(true)
    }
}

#[test]
fn delayed_check_rejects_replaced_attempts_profiles_and_unavailable_lists() {
    let mut net = Net { wifi: Some(true), wifi_adapter: Some(GUID::from_u128(1)),
        networks: vec![Wifi { ssid: "Sample".into(), profile: "Saved".into(), known: true, ..Default::default() }], ..Default::default() };
    let mut attempts = Attempts::default();
    let target = net.network("Sample", false).unwrap();
    attempts.invalidate();
    assert!(attempts.pending(1, &target, &net));
    attempts.invalidate();
    assert!(!attempts.pending(1, &target, &net));
    net.networks[0].signal = 92;
    assert!(attempts.pending(2, &target, &net));
    net.blocked = true;
    assert!(!attempts.pending(2, &target, &net));
    net.blocked = false;
    net.wifi_adapter = Some(GUID::from_u128(2));
    assert!(!attempts.pending(2, &target, &net));
    net.wifi_adapter = Some(target.adapter);
    net.networks[0].connected = true;
    assert!(!attempts.pending(2, &target, &net));
    net.networks[0].connected = false;
    net.networks[0].profile = "Other".into();
    assert!(!attempts.pending(2, &target, &net));
    net.networks.clear();
    assert!(!attempts.pending(2, &target, &net));
}

fn selected(id: GUID, net: &Net) -> Option<Wlan> {
    if net.wifi_adapter != Some(id) || net.wifi != Some(true) { return None; }
    let mut fresh = Net::default();
    status(&mut fresh);
    if radio_state(radio(RadioKind::WiFi).and_then(|r| r.State().ok())) != Some(true) { return None; }
    Wlan::open(fresh.wifi_adapter.filter(|v| *v == id))
}

pub fn start(post: Post<Net>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("network", move || {
        for kind in [RadioKind::WiFi, RadioKind::Bluetooth] {
            if let Some(r) = radio(kind) {
                let send = own.clone();
                let _ = r.StateChanged(&windows::Foundation::TypedEventHandler::new(move |_, _| {
                    let _ = send.send(Cmd::Refresh);
                    Ok(())
                }));
                // Keep it: the event dies with the object.
                std::mem::forget(r);
            }
        }
        let mut net = Net::default();
        let mut pending: Option<Scan> = None;
        let mut last = None;
        let mut attempts = Attempts::default();
        let mut cmd = Cmd::Subscribe;
        let mut recovery = Recovery::default();
        loop {
            let scan = matches!(cmd, Cmd::Scan);
            let previous = net.wifi_adapter;
            let devices = matches!(cmd, Cmd::Devices);
            recovery.observe(&cmd, Instant::now());
            if matches!(cmd, Cmd::Connect(..) | Cmd::Disconnect(_) | Cmd::WifiPower(..)) {
                attempts.invalidate();
                net.failed = None;
            }
            match cmd {
                Cmd::Subscribe => {
                    let send = own.clone();
                    if NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(move |_| {
                        let _ = send.send(Cmd::Refresh);
                        Ok(())
                    })).is_err() {
                        // Only retry while the notification source is unavailable.
                        later(&own, 60_000, Cmd::Subscribe);
                    }
                }
                Cmd::Scanned(until) => {
                    // An answer can arrive just after its timeout, even during another scan.
                    if let Some(done) = pending.take_if(|s| s.notice.until == until) {
                        done.wlan.read(&mut net);
                    }
                }
                Cmd::WifiPower(id, on) => {
                    if id.is_some() && id == net.wifi_adapter && physical_links(None).and_then(|(_, w)| w.target) == id {
                        power(RadioKind::WiFi, on);
                    }
                }
                Cmd::BluetoothPower(on) => power(RadioKind::Bluetooth, on),
                Cmd::Connect(mut target, pw) => {
                    if let Some(w) = selected(target.adapter, &net) {
                        match w.connect(&target, pw.as_deref()) {
                            Some(true) => {
                                // A new profile was just saved under the SSID. Only follow
                                // that profile, even if a different one later uses this SSID.
                                if !target.known {
                                    target.known = true;
                                    target.profile.clone_from(&target.ssid);
                                }
                                later(&own, 1500, Cmd::Check(attempts.0, target, 10, pw.is_some()));
                            }
                            Some(false) => net.failed = Some((target, pw.is_some())),
                            None => w.read(&mut net),
                        }
                    }
                }
                Cmd::Check(token, target, left, entered) if attempts.current(token, target.adapter, &net) => {
                    if let Some(w) = selected(target.adapter, &net) {
                        w.read(&mut net);
                        if attempts.pending(token, &target, &net) {
                            if left > 0 {
                                later(&own, 1500, Cmd::Check(token, target, left - 1, entered));
                            } else if !net.networks.iter().any(|w| w.connected) {
                                net.failed = Some((target, entered));
                            }
                        }
                    }
                }
                Cmd::Disconnect(target) => {
                    if let Some(w) = selected(target.adapter, &net) { w.disconnect(&target); }
                }
                _ => {}
            }
            status(&mut net);
            let on = |k| radio(k).map(|r| r.State().is_ok_and(|s| s == RadioState::On));
            let wifi = radio(RadioKind::WiFi);
            net.wifi_present |= wifi.is_some();
            net.wifi = net.wifi_adapter.and_then(|_| radio_state(wifi.and_then(|r| r.State().ok())))
                .filter(|on| *on || !net.wireless);
            net.bluetooth = on(RadioKind::Bluetooth);
            if previous != net.wifi_adapter || net.wifi != Some(true) {
                attempts.invalidate();
                pending = None;
                net.networks.clear();
                net.failed = None;
                net.blocked = false;
            }
            if net.wifi == Some(true) && scan && pending.is_none() {
                if let Some(w) = Wlan::open(net.wifi_adapter) {
                    w.read(&mut net);
                    if !net.blocked {
                        pending = Scan::start(w, own.clone());
                    }
                } else {
                    net.networks.clear();
                    net.wifi = None;
                }
            }
            net.scanning = pending.is_some();
            if devices {
                net.devices = if net.bluetooth == Some(true) { paired() } else { vec![] };
            }
            if last.as_ref() != Some(&net) {
                last = Some(net.clone());
                post(net.clone());
            }
            let Some(c) = recovery.next(&rx, pending.as_ref().map(|s| s.notice.until)) else { break };
            cmd = c;
        }
    });
    tx
}
fn later(tx: &Sender<Cmd>, ms: u64, c: Cmd) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(ms));
        let _ = tx.send(c);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_again_only_when_our_adapter_finishes_scanning() {
        let (tx, rx) = channel();
        let n = Notice { interface: GUID::from_u128(1), until: Instant::now(), tx };
        let notify = |interface, code: WLAN_NOTIFICATION_ACM| {
            let mut data = L2_NOTIFICATION_DATA { NotificationSource: WLAN_NOTIFICATION_SOURCE_ACM, NotificationCode: code.0 as u32, InterfaceGuid: interface, ..Default::default() };
            unsafe { scanned(&mut data, std::ptr::from_ref(&n).cast_mut().cast()) };
        };
        notify(GUID::from_u128(2), wlan_notification_acm_scan_complete);
        notify(n.interface, wlan_notification_acm_connection_complete);
        assert!(rx.try_recv().is_err());
        for code in [wlan_notification_acm_scan_complete, wlan_notification_acm_scan_fail] {
            notify(n.interface, code);
            assert!(matches!(rx.try_recv(), Ok(Cmd::Scanned(t)) if t == n.until));
        }
    }

    #[test]
    fn a_missing_notification_leaves_other_requests_free_and_still_updates_the_list() {
        let (tx, rx) = channel();
        tx.send(Cmd::Refresh).unwrap();
        assert!(matches!(Recovery::default().next(&rx, Some(Instant::now() + Duration::from_secs(4))), Some(Cmd::Refresh)));
        let until = Instant::now();
        assert!(matches!(Recovery::default().next(&rx, Some(until)), Some(Cmd::Scanned(t)) if t == until));
    }
    #[test]
    fn open_profile() {
        let p = profile_for("open", "", DOT11_AUTH_ALGO_80211_OPEN, DOT11_CIPHER_ALGO_NONE).unwrap();
        assert!(
            p.contains("<authentication>open</authentication>") && p.contains("<encryption>none</encryption>") && p.contains("<connectionMode>manual</connectionMode>") && !p.contains("sharedKey")
        );
    }
    #[test]
    fn wpa2_and_wpa_profiles() {
        let wpa2_aes = profile_for("home", "secret", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(
            wpa2_aes.contains("<authentication>WPA2PSK</authentication>")
                && wpa2_aes.contains("<encryption>AES</encryption>")
                && wpa2_aes.contains("<connectionMode>auto</connectionMode>")
                && wpa2_aes.contains("<keyMaterial>secret</keyMaterial>")
        );
        let wpa2_tkip = profile_for("home", "secret", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_TKIP).unwrap();
        assert!(wpa2_tkip.contains("<authentication>WPA2PSK</authentication>") && wpa2_tkip.contains("<encryption>TKIP</encryption>"));
        let wpa_aes = profile_for("old", "secret", DOT11_AUTH_ALGO_WPA_PSK, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(wpa_aes.contains("<authentication>WPAPSK</authentication>") && wpa_aes.contains("<encryption>AES</encryption>"));
        let wpa_tkip = profile_for("old", "secret", DOT11_AUTH_ALGO_WPA_PSK, DOT11_CIPHER_ALGO_TKIP).unwrap();
        assert!(wpa_tkip.contains("<authentication>WPAPSK</authentication>") && wpa_tkip.contains("<encryption>TKIP</encryption>"));
    }
    #[test]
    fn wpa3_sae_profile() {
        let p = profile_for("modern", "secret", DOT11_AUTH_ALGO_WPA3_SAE, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(
            p.contains("<authentication>WPA3SAE</authentication>") && p.contains("<encryption>AES</encryption>") && p.contains("<connectionMode>auto</connectionMode>") && p.contains("<sharedKey>")
        );
    }
    #[test]
    fn names_cannot_break_the_profile() {
        let p = profile_for("a<b>&\"c", "p&<w\">", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(p.contains("<name>a&lt;b&gt;&amp;&quot;c</name>") && p.contains("<keyMaterial>p&amp;&lt;w&quot;&gt;</keyMaterial>"));
    }
    #[test]
    fn enterprise_and_empty_password_rejected() {
        for auth in [DOT11_AUTH_ALGO_RSNA, DOT11_AUTH_ALGO_WPA, DOT11_AUTH_ALGO_WPA3, DOT11_AUTH_ALGO_WPA3_ENT, DOT11_AUTH_ALGO_WPA3_ENT_192] {
            assert!(profile_for("corp", "secret", auth, DOT11_CIPHER_ALGO_CCMP).is_none());
        }
        for auth in [DOT11_AUTH_ALGO_RSNA_PSK, DOT11_AUTH_ALGO_WPA_PSK, DOT11_AUTH_ALGO_WPA3_SAE] {
            assert!(profile_for("home", "", auth, DOT11_CIPHER_ALGO_CCMP).is_none());
        }
    }
}
