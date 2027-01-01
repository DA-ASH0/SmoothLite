//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Banner(u32, usize, bool),
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    /// Same manual updater, attached to Quick controls on the status island.
    QuickUpdate,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Background,
    Calendar,
    Main,
    Wifi,
    Bluetooth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioPane {
    Outputs,
    Mixer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AudioControl {
    Pane(AudioPane),
    Collapse,
    Step(bool),
    Output(String),
    MasterMute,
    MasterVolume,
    AppMute(String),
    AppVolume(String),
}

impl Act {
    pub fn audio_control(&self) -> Option<AudioControl> {
        Some(match self {
            Self::AudioPane(pane) => AudioControl::Pane(*pane),
            Self::CollapseAudio => AudioControl::Collapse,
            Self::AudioStep(forward) => AudioControl::Step(*forward),
            Self::Output(id) => AudioControl::Output(id.clone()),
            Self::Mute => AudioControl::MasterMute,
            Self::Slide(Slide::Volume) => AudioControl::MasterVolume,
            Self::MuteApp(exe, _) => AudioControl::AppMute(exe.clone()),
            Self::Slide(Slide::App(exe)) => AudioControl::AppVolume(exe.clone()),
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    SettingsPages(Page),
    SettingsPrompt(SettingsCommand, bool),
    App(String),
    StartApp(String),
    AppActions(Box<Menu>),
    AppEdits(Box<Menu>),
    AppFiles(Box<Menu>, usize),
    // Freeze the displayed scope until dismissal, including each window's display.
    Process(String, Box<Menu>, Vec<(isize, u32, isize)>),
    ProcessUnavailable(Box<Menu>, os::wins::ScopeError),
    ConfirmExplorer(Island),
    ConfirmTray(u32, String),
    SystemTools,
    QuickSettings,
    EditBar(Island),
    Branch(Island, Section),
    Widgets(Island),
    WindowsTools,
    Management,
    Layout,
    Folder(String, usize),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    RecentDocument(String),
    File(String),
    Bar,
    Power,
    /// The languages to choose from.
    Language,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Appearance,
    Functionality,
    Features,
    System,
}
impl Section {
    pub const ALL: [Self; 4] = [Self::Appearance, Self::Functionality, Self::Features, Self::System];
    pub fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Functionality => "Functionality",
            Self::Features => "Features",
            Self::System => "System",
        }
    }
    pub fn pages(self) -> &'static [Page] {
        use Page::*;
        match self {
            Self::Appearance => &[Look, Dock, Bar, Motion],
            Self::Functionality => &[Behaviour, Search, Keys],
            Self::Features => &[Widgets, Tray, Desktop, Home, Alerts, Ai, Feeds],
            Self::System => &[General, Privacy, About],
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Dock,
    Motion,
    Behaviour,
    Widgets,
    Tray,
    Desktop,
    General,
    Look,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub fn section(self) -> Section {
        Section::ALL.into_iter().find(|g| g.pages().contains(&self)).expect("settings page has a category")
    }
    pub const ALL: [Page; 17] = [
        Page::Dock,
        Page::Motion,
        Page::Behaviour,
        Page::Widgets,
        Page::Tray,
        Page::General,
        Page::Look,
        Page::Bar,
        Page::Desktop,
        Page::Home,
        Page::Search,
        Page::Alerts,
        Page::Keys,
        Page::Ai,
        Page::Feeds,
        Page::Privacy,
        Page::About,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    FolderName,
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    IconSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    Hibernate,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsCommand {
    Quit,
    Reload,
}

impl SettingsCommand {
    pub fn prompt(self, failed: bool) -> &'static str {
        match (self, failed) {
            (Self::Quit, false) => "Quit SmoothLite and restore the Windows taskbar?",
            (Self::Reload, false) => "Reload the interface and keep your settings?",
            (Self::Quit, true) => "Couldn’t save changes. SmoothLite is still running.",
            (Self::Reload, true) => "Reload failed. The previous interface is still active.",
        }
    }
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    Organize(crate::organize::Command),
    AlertAccess,
    ListenRipple,
    RetryAlerts,
    MoveSettings,
    Reload,
    ConfirmSettings(SettingsCommand),
    Tree(Menu),
    BarLock(bool, Island),
    UndoBar,
    ImportPins,
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String, Vec<(isize, u32, isize)>),
    RestartTask(String, Vec<(isize, u32, isize)>),
    Steam(os::apps::SteamTask, String),
    OpenDocument(os::apps::Destination),
    EndProcess(u32, String),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    ShiftMonth(i32),
    Month,
    AgendaOffset(usize),
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect(String),
    Output(String),
    AudioPane(AudioPane),
    CollapseAudio,
    AudioStep(bool),
    Mute,
    MuteApp(String, bool),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    WindowsTool(os::apps::WindowsTool),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Adjust(Change),
    NewFolder(String),
    RefreshTray,
    Autostart(bool),
    Claude(Claude),
    /// Read release metadata without downloading an executable.
    CheckUpdate,
    /// Download the verified newer version and restart.
    Update,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A previous result must not remain actionable while a fresh check is in flight.
    pub fn begin_check(&mut self) -> bool {
        if self.busy() || self.stage == Stage::Looking {
            return false;
        }
        self.stage = Stage::Looking;
        self.release = None;
        self.looked = None;
        true
    }
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct AgendaEntry<'a> {
    pub start: i64,
    pub end: i64,
    pub title: &'a str,
    pub place: &'a str,
    pub own: Option<usize>,
    pub all_day: bool,
}

pub struct State {
    pub cfg: Config,
    pub bar_undo: VecDeque<BarLayout>,
    pub drag_origin: Option<BarLayout>,
    pub activity: u8,
    pub pin_result: String,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub start: crate::organize::Editor,
    pub audio_pane: Option<AudioPane>,
    pub audio_index: usize,
    pub focused_tray: Option<usize>,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub banners: crate::banners::Queue,
    pub listener: os::desktop_alerts::Status,
    pub generation: u64,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,
    pub tray_counts: os::tray::Diagnostics,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub document_request: u64,
    pub defer_destinations: bool,
    pub destinations: Vec<os::apps::Destination>,
    pub file_index: RefCell<Option<Rc<crate::views::menu::FileIndex>>>,
    pub loading_files: bool,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    preferred_day: Option<u8>,
    pub month: bool,
    pub agenda_offset: usize,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    pub fn audio_count(&self) -> usize {
        match self.audio_pane {
            Some(AudioPane::Mixer) => self.sound.sessions.len(),
            Some(AudioPane::Outputs) => self.sound.devices.len(),
            None => 0,
        }
    }

    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            bar_undo: VecDeque::new(),
            drag_origin: None,
            activity: 0,
            pin_result: "Merge Windows pins with your existing Start pins".into(),
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            start: Default::default(),
            audio_pane: None,
            audio_index: 0,
            focused_tray: None,
            net: Default::default(),
            battery: None,
            screens: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            banners: Default::default(),
            listener: Default::default(),
            generation: 0,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            tray_counts: Default::default(),
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            document_request: 0,
            defer_destinations: false,
            destinations: vec![],
            file_index: RefCell::new(None),
            loading_files: false,
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            preferred_day: None,
            month: false,
            agenda_offset: 0,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn accept_files(&mut self, request: u64, files: Vec<os::apps::Destination>, active: bool) -> bool {
        if request != self.document_request || !self.cfg.search.recent || !self.loading_files {
            return false;
        }
        self.loading_files = false;
        self.defer_destinations = active;
        self.file_index.get_mut().take();
        self.destinations = files;
        true
    }

    /// Pinned executables can use a path on the dock and an AppUserModelID in Start.
    pub fn document_key<'a>(&'a self, id: &'a str) -> &'a str {
        if id.contains(":\\") {
            let mut matching = self.apps.iter().filter(|a| a.target.eq_ignore_ascii_case(id));
            if let (Some(a), None) = (matching.next(), matching.next()) {
                return &a.id;
            }
        }
        id
    }
    pub fn steam_target(&self, id: &str) -> Option<&String> {
        self.apps.iter().find(|app| app.steam_client && (app.id == id || app.target.eq_ignore_ascii_case(id))).map(|app| &app.target)
    }
    pub fn supports_history(&self, id: &str) -> bool {
        let key = self.document_key(id);
        self.cfg.search.recent && !key.is_empty() && !key.contains([':', '\\', '/'])
            && !id.starts_with("steam:") && self.steam_target(id).is_none()
    }
    pub fn owns_scope(&self, id: &str, target: &[(isize, u32, isize)]) -> bool {
        !target.is_empty() && !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER)
            && !target.iter().any(|&(_, pid, _)| pid == 0 || pid == std::process::id()
                || self.wins.iter().any(|w| w.pid == pid && self.owner.get(&w.hwnd).is_none_or(|o| o != id)))
    }
    pub fn process_windows(&self, id: &str) -> Vec<(isize, u32, isize)> {
        let mut windows: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| (w.hwnd, w.pid, w.monitor)).collect();
        windows.sort_unstable();
        windows
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    /// Never turn a raw window-supplied ID into a launch command. Outside
    /// AppsFolder use only a process image or an existing profile shortcut.
    pub fn can_pin(&self, id: &str) -> bool {
        if id.is_empty() || id.contains(['"', '\0']) {
            return false;
        }
        if let Some(game) = id.strip_prefix("steam://rungameid/") {
            return self.app(id).is_some() && !game.is_empty() && game.bytes().all(|b| b.is_ascii_digit());
        }
        if id.contains(":\\") {
            let path = std::path::Path::new(id);
            let ext = path.extension().and_then(|v| v.to_str()).unwrap_or_default();
            return path.is_absolute() && id.matches(':').count() == 1
                && (ext.eq_ignore_ascii_case("exe") && self.wins.iter().any(|w| w.exe.eq_ignore_ascii_case(id))
                    || ext.eq_ignore_ascii_case("lnk") && self.shortcuts.iter().any(|s| s.file.eq_ignore_ascii_case(id)));
        }
        !id.contains([':', '/', '\\']) && self.app(id).is_some()
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        let mut tasks =
            if self.own_only(monitor) { smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor)) } else { self.tasks.clone() };
        // The overflow list and Win+number must use the same order as the dock.
        if self.cfg.look.dock == smooth_core::config::Dock::Split {
            tasks.sort_by_key(|task| !task.pinned);
        }
        tasks
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    pub fn select_day(&mut self, day: Date) {
        self.day = day;
        self.preferred_day = None;
        self.agenda_offset = 0;
    }
    pub fn shift_month(&mut self, delta: i32) {
        let preferred = *self.preferred_day.get_or_insert(self.day.d);
        self.day = self.day.add_months(delta);
        self.day.d = preferred.min(self.day.month_len());
        self.agenda_offset = 0;
    }
    pub fn agenda(&self, day: Date) -> Vec<AgendaEntry<'_>> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| AgendaEntry {
                start: if e.all_day { a } else { e.start },
                end: if e.all_day { b } else { e.end },
                title: &e.title, place: &e.place, own: None, all_day: e.all_day,
            })
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| AgendaEntry {
            start: e.start, end: e.start, title: &e.title, place: "", own: Some(i), all_day: minutes(e.start) == 0,
        }));
        v.sort_by_key(|e| (e.start, e.title));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_clear_old_offers_but_never_interrupt_a_download() {
        let r = Release { version: Version(99, 0, 0), notes: vec![], url: String::new(), api: String::new(), size: 1, sum: String::new(), page: String::new() };
        let mut u = Update { release: Some(r), looked: Some(1), stage: Stage::Fetching(0.5) };
        assert!(!u.begin_check());
        assert!(u.newer().is_some());
        u.stage = Stage::Failed("offline".into());
        assert!(u.begin_check());
        assert!(u.release.is_none() && u.looked.is_none());
        assert!(!u.begin_check());
        assert_eq!(u.stage, Stage::Looking);
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn month_arrows_remember_the_selected_day_until_an_explicit_selection() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        for (year, last) in [(2027, 28), (2028, 29)] {
            let jan = Date::new(year, 1, 31);
            st.select_day(jan);
            st.shift_month(1);
            assert_eq!(st.day, Date::new(year, 2, last));
            st.shift_month(-1);
            assert_eq!(st.day, jan);
            st.shift_month(1);
            st.select_day(st.day);
            st.shift_month(1);
            assert_eq!(st.day, Date::new(year, 3, last));
        }
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert!(v[0].all_day);
            assert_eq!((v.len(), v[0].start, v[0].end), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}

// Undo only taskbar layout and style, never account or application preferences.
#[derive(Clone, Debug, PartialEq)]
pub struct BarLayout {
    order: Vec<Island>,
    align: BTreeMap<Island, u8>,
    zones: bool,
    finish: BTreeMap<Island, smooth_core::config::Finish>,
    gap: u8,
    hide_pill: bool,
    icon_size: f32,
    magnify: bool,
    labels: bool,
    floating: bool,
    hide: smooth_core::config::Hide,
    reserve: bool,
    edge: smooth_core::config::Edge,
    transition: u8,
}
impl BarLayout {
    pub fn capture(c: &Config) -> Self {
        let (b, l) = (&c.bar, &c.look);
        Self {
            order: b.order.clone(),
            align: l.align.clone(),
            zones: l.zones,
            finish: l.finish.clone(),
            gap: l.gap,
            hide_pill: l.hide_pill,
            icon_size: b.icon_size,
            magnify: b.magnify,
            labels: b.labels,
            floating: b.floating_panels,
            hide: b.hide,
            reserve: b.reserve_space,
            edge: b.edge,
            transition: l.transition,
        }
    }
    pub fn apply(self, c: &mut Config) {
        let (b, l) = (&mut c.bar, &mut c.look);
        b.order = self.order;
        l.align = self.align;
        l.zones = self.zones;
        l.finish = self.finish;
        l.gap = self.gap;
        l.hide_pill = self.hide_pill;
        b.icon_size = self.icon_size;
        b.magnify = self.magnify;
        b.labels = self.labels;
        b.floating_panels = self.floating;
        b.hide = self.hide;
        b.reserve_space = self.reserve;
        b.edge = self.edge;
        l.transition = self.transition;
    }
}
impl State {
    pub fn remember_layout(&mut self, old: BarLayout) {
        if !self.cfg.bar.locked && old != BarLayout::capture(&self.cfg) {
            if self.bar_undo.len() >= 16 {
                self.bar_undo.pop_front();
            }
            self.bar_undo.push_back(old);
        }
    }
}
