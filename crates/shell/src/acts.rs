//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{grows_from, panel_owner, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::config::Island;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

fn can_unlock(slot: Slot, menu: Option<&What>, island: Island) -> bool {
    slot == Slot::Menu && island == Island::Apps && matches!(menu, Some(What::Menu(Menu::SystemTools)))
}

#[test]
fn unlock_requires_the_start_context_menu() {
    let start = What::Menu(Menu::SystemTools);
    assert!(can_unlock(Slot::Menu, Some(&start), Island::Apps));
    assert!(!can_unlock(Slot::Pop, Some(&start), Island::Apps));
    assert!(!can_unlock(Slot::Menu, Some(&What::Menu(Menu::Bar)), Island::Apps));
    assert!(!can_unlock(Slot::Menu, None, Island::Apps));
}

fn process_origin(current: &Menu, requested: &Menu) -> bool {
    let Menu::Process(_, from, _) = requested else { return false };
    current == from.as_ref() || matches!(current, Menu::ProcessUnavailable(original, _) if original.as_ref() == requested)
}

#[test]
fn retry_cannot_substitute_another_app_window_or_parent() {
    let root = Menu::App("Demo".into());
    let original = Menu::Process("Demo".into(), Box::new(root.clone()), vec![(1, 42, 1)]);
    let error = Menu::ProcessUnavailable(Box::new(original.clone()), wins::ScopeError::Desktop);
    assert!(process_origin(&root, &original));
    assert!(process_origin(&error, &original));
    for changed in [
        Menu::Process("Other".into(), Box::new(root.clone()), vec![(1, 42, 1)]),
        Menu::Process("Demo".into(), Box::new(root.clone()), vec![(2, 42, 1)]),
        Menu::Process("Demo".into(), Box::new(Menu::AppActions(Box::new(root))), vec![(1, 42, 1)]),
    ] { assert!(!process_origin(&error, &changed)); }
}

impl App {
    pub fn switch_tree(&mut self, mut m: Menu) {
        if matches!(m, Menu::Process(..)) && !matches!(&self.shown.menu,
            Some(p) if matches!(&p.what, What::Menu(current) if process_origin(current, &m))) {
            return;
        }
        self.task_scope = None;
        if let Menu::Process(id, _, target) = &mut m {
            self.windows();
            let result = if self.st.owns_scope(id, target) && self.st.process_windows(id) == *target {
                wins::TaskScope::capture(target, &self.st.wins)
            } else {
                Err(wins::ScopeError::Changed)
            };
            match result {
                Ok(scope) => {
                    *target = scope.targets();
                    self.task_scope = Some(scope);
                }
                Err(reason) => {
                    crate::uia::announce(self, crate::views::menu::process_error(reason));
                    m = Menu::ProcessUnavailable(Box::new(m), reason);
                }
            }
        } else if let Menu::ConfirmTray(owner, key) = &m {
            self.task_scope = self.st.tray.iter().find(|i| i.pin_key == *key && tray::owner_pid(i) == *owner)
                .and_then(|i| wins::TaskScope::capture_tray(*owner, i.hwnd));
            if self.task_scope.is_none() {
                self.close_menu();
                self.say("Action cancelled", "Could not verify the tray process.");
                return;
            }
        }
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        if let Some(p) = self.shown.menu.as_mut() {
            self.menu_focus = match &p.what {
                What::Menu(old) => crate::views::menu::FileFocus::transition(old, &m),
                _ => None,
            };
            self.st.defer_destinations = false;
            crate::views::menu::prepare_files(&self.st, &m);
            self.menu_generation = self.menu_generation.wrapping_add(1);
            p.what = What::Menu(m);
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn show_desktop(&mut self) {
        self.close(false);
        if !taskbar::toggle_desktop() {
            self.say(tr("Show desktop"), tr("That did not work"));
        }
    }
    pub fn act(&mut self, a: Act, at: At) {
        // Immediate process commands must still belong to this exact open submenu.
        let mut task_scope = None;
        if let Act::EndTask(id, target) | Act::RestartTask(id, target) = &a {
            if at.slot != Slot::Menu || !matches!(&self.shown.menu, Some(p) if p.monitor == at.monitor &&
                matches!(&p.what, What::Menu(Menu::Process(owner, _, snapshot)) if owner == id && target == snapshot)) {
                return;
            }
            task_scope = self.task_scope.take();
        } else if let Act::EndProcess(owner, key) = &a {
            if at.slot != Slot::Menu || !matches!(&self.shown.menu, Some(p) if p.monitor == at.monitor &&
                matches!(&p.what, What::Menu(Menu::ConfirmTray(pid, k)) if pid == owner && k == key)) {
                return;
            }
            task_scope = self.task_scope.take();
        }
        // A menu is gone once something was chosen from it.
        if let Act::ConfirmSettings(action) = a {
            // Reject stale input, including a queued invoke after dismissal or a page switch.
            if at.slot != Slot::Menu || !matches!(self.panel(), Some(What::Settings(_)))
                || !matches!(self.shown.menu.as_ref(), Some(p) if p.monitor == at.monitor && matches!(p.what, What::Menu(Menu::SettingsPrompt(x, _)) if x == action)) {
                return;
            }
            let anchor = self.shown.menu.as_ref().unwrap().from;
            self.close_menu();
            self.set_field(None);
            let ok = match action {
                SettingsCommand::Quit => {
                    if self.save_before_quit() { self.quit(); return; }
                    false
                }
                SettingsCommand::Reload => self.reload_interface().is_ok(),
            };
            if !ok {
                self.open_menu(What::Menu(Menu::SettingsPrompt(action, true)), at.monitor, anchor.x, anchor.y);
            } else {
                self.say("Interface reloaded", "Your settings are unchanged.");
            }
            return;
        }
        let editing = self.shown.menu.as_ref().is_some_and(|p| matches!(&p.what, What::Menu(Menu::Branch(..) | Menu::Widgets(_))));
        if at.slot == Slot::Menu && !matches!(&a, Act::Adjust(_) | Act::Tree(_) | Act::UndoBar | Act::BarLock(false, _)) {
            self.close_menu();
        }
        match a {
            Act::Organize(cmd) => self.start_command(cmd),
            Act::None | Act::Slide(_) => {}
            Act::Tree(m) => self.switch_tree(m),
            Act::BarLock(lock, k) => {
                if !lock && !can_unlock(at.slot, self.shown.menu.as_ref().map(|p| &p.what), k) {
                    return;
                }
                self.set(|c| c.bar.locked = lock);
                if !lock {
                    self.switch_tree(Menu::EditBar(k));
                }
            }
            Act::UndoBar => {
                if !self.st.cfg.bar.locked {
                    if let Some(old) = self.st.bar_undo.pop_back() {
                        self.set(|c| old.apply(c));
                    }
                }
            }
            Act::Open(What::Menu(m)) => {
                if crate::views::menu::suppressed(&self.st, &m) { return; }
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.close(false);
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(What::QuickUpdate) => {
                // A menu row is not the anchor. Reuse an open Quick panel on this
                // display, otherwise resolve the status button on that display.
                let from = self.shown.panel.as_ref().and_then(|p| p.quick_origin(at.monitor));
                self.open(What::QuickUpdate, Some(at.monitor), from)
            }
            Act::Open(w) => {
                if at.slot == Slot::Settings && matches!(w, What::Settings(_)) && self.focus.is_some() {
                    self.settings_return = Some(Act::Open(w.clone()));
                }
                let from = if matches!(at.slot, Slot::Bar(_)) || matches!(w, What::Windows(_)) { Some(at.from) } else { self.shown.panel.as_ref().filter(|p| p.monitor == at.monitor).map(|p| p.from) };
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (matches!(at.slot, Slot::Bar(_)) || self.st.cfg.bar.floating_panels && panel_owner(&w).is_some() || matches!(w, What::Widget(smooth_core::config::Island::Apps)))
                        .then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close if at.slot == Slot::Settings => self.close_explicitly(),
            Act::Close => self.close(true),

            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::ImportPins => self.import_pins(),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                if self.st.can_pin(&id) {
                    let current = self.st.pins().to_vec();
                    self.set(|c| c.bar.pin_app(id, current));
                }
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| !p.eq_ignore_ascii_case(&id));
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id.clone());
                }
                self.set(|c| {
                    if !on {
                        c.look.folders.remove(&id);
                    }
                    c.bar.start_pins = Some(v);
                });
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::Steam(task, expected) => {
                self.close(false);
                let link = self.link.clone();
                util::thread("steam task", move || {
                    if !task.open(&expected) {
                        link.send(jobs::Msg::ActionFailed("Could not open Steam. Check the client installation."));
                    }
                });
            }
            Act::OpenDocument(doc) => {
                self.close(false);
                let link = self.link.clone();
                util::thread("open document", move || {
                    if !doc.open() {
                        link.send(jobs::Msg::ActionFailed("Could not open the document. Check access and the associated app."));
                    }
                });
            }
            Act::EndTask(id, target) => {
                if !self.valid_task(&id, &target, task_scope).is_some_and(|scope| scope.terminate()) {
                    self.say("Could not end app", "The window or process scope changed, or Windows denied access.");
                }
            }
            Act::RestartTask(id, target) => {
                let Some(scope) = self.valid_task(&id, &target, task_scope).filter(|scope| scope.request_close()) else {
                    self.say("Restart cancelled", "Could not verify or close the original windows.");
                    return;
                };
                let link = self.link.clone();
                util::thread("restart app", move || {
                    if !scope.exited() {
                        link.send(jobs::Msg::ActionFailed("App did not exit. Restart cancelled."));
                    } else if !apps::launch(&id, false) {
                        link.send(jobs::Msg::ActionFailed("App closed but could not reopen."));
                    }
                });
            }
            Act::EndProcess(pid, key) => {
                if !task_scope.is_some_and(|scope| {
                    self.st.tray.iter().any(|icon| icon.pin_key == key && scope.tray_matches(pid, icon.hwnd)) && scope.terminate()
                }) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            Act::ShowDesktop => self.show_desktop(),
            Act::CloseWindow(h) => {
                wins::close(h);
                self.st.wins.retain(|x| x.hwnd != h);
                self.st.switch.retain(|x| *x != h);
                self.switch_all.retain(|x| *x != h);
                self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                self.dirty |= topic::ALL;
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesClear => {
                self.to.notes(if self.st.cfg.alerts.banners {
                    notify::Cmd::RemoveShown(self.st.notes.iter().map(|n| n.id).collect())
                } else { notify::Cmd::Clear });
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::AgendaOffset(offset) => {
                self.agenda_wheel = 0;
                self.st.agenda_offset = offset;
                self.dirty |= topic::AGENDA;
            }
            Act::Day(d) => {
                self.agenda_wheel = 0;
                self.st.select_day(d);
                self.dirty |= topic::VIEW;
            }
            Act::ShiftMonth(delta) => {
                self.agenda_wheel = 0;
                self.st.shift_month(delta);
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.agenda_wheel = 0;
                self.st.agenda_offset = 0;
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                self.show_focus(None);
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Hibernate => util::session::hibernate(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                let _ = self.to.net.send(net::Cmd::WifiPower(self.st.net.wifi_adapter, on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::RefreshWifi => self.after(Tick::Rescan, 0),
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    if let Some(target) = self.st.net.network(&ssid, false) {
                        let _ = self.to.net.send(net::Cmd::Connect(target, None));
                    }
                }
            }
            Act::Disconnect(ssid) => {
                if let Some(target) = self.st.net.network(&ssid, true) {
                    let _ = self.to.net.send(net::Cmd::Disconnect(target));
                }
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::CollapseAudio => {
                if let Some(pane) = self.st.audio_pane { self.act(Act::AudioPane(pane), at); }
            }
            Act::AudioPane(pane) => {
                self.st.audio_index = 0;
                self.st.audio_pane = (self.st.audio_pane != Some(pane)).then_some(pane);
                self.audio_focus = self.focus.is_some().then_some(pane);
                let _ = self.to.audio.send(audio::Cmd::Watch(self.st.audio_pane == Some(AudioPane::Mixer)));
                self.dirty |= topic::SOUND;
            }
            Act::AudioStep(forward) => {
                let count = self.st.audio_count().max(1);
                let current = self.st.audio_index.min(count - 1);
                self.st.audio_index = (current + if forward { 1 } else { count - 1 }) % count;
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Tray(i) => {
                let Some(icon) = self.st.tray.get(i).filter(|icon| icon.available()) else { return };
                let key = crate::ui::TrayKey::from(icon);
                let again = self.tray_click.take().is_some_and(|(k, t)| k == key && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((key, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::WindowsTool(tool) => {
                self.expect();
                self.close(false);
                let link = self.link.clone();
                util::thread("Windows tool", move || {
                    if !tool.launch() {
                        link.send(jobs::Msg::ActionFailed(if matches!(tool, apps::WindowsTool::PowerShell(true)) {
                            "Administrator launch cancelled or unavailable."
                        } else {
                            "Windows could not open this tool."
                        }));
                    }
                });
            }
            Act::ListenRipple => {
                if self.st.cfg.alerts.banners && !self.quiet() && smooth_platform::desktop_alerts::status() == smooth_platform::desktop_alerts::Status::Ready {
                    self.st.banners.sound_failed = !smooth_platform::desktop_alerts::chime();
                    self.dirty |= topic::VIEW;
                }
            }
            Act::RetryAlerts => {
                if self.st.cfg.alerts.banners { self.reset_listener(true); }
            }
            Act::AlertAccess => {
                if self.st.cfg.alerts.banners {
                    if let Some(tx) = &self.to.notes {
                        smooth_platform::desktop_alerts::request(tx.clone());
                    }
                }
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Adjust(f) if editing => {
                if !self.st.cfg.bar.locked {
                    let old = BarLayout::capture(&self.st.cfg);
                    self.set(|c| f(c));
                    self.st.remember_layout(old);
                }
            }
            Act::Set(f) | Act::Adjust(f) => self.set(|c| f(c)),
            Act::NewFolder(id) => {
                use crate::organize::{Command, Item};
                let pins = crate::organize::Editor::model(&self.st);
                self.st.start.begin(pins, Some(Item::App(id)));
                self.start_command(Command::New(None));
            }
            Act::RefreshTray => {
                self.dirty |= topic::TRAY;
                let message = if tray::refresh() { "Asked apps to register their icons again" }
                    else { "Refresh unavailable. Try again in a few seconds." };
                self.say("Tray icons", message);
            }
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::Claude(to) => {
                let done = if to == Claude::Code { crate::install::claude_setup() } else { crate::install::claude_undo() };
                match &done {
                    Ok(()) if to == Claude::Code => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Ok(()) => {}
                    Err(e) => self.say(tr("That did not work"), e),
                }
                if done.is_ok() || to == Claude::Off {
                    self.set(|c| c.ai.claude = to != Claude::Off);
                }
                self.after(Tick::Limits, 0);
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::CheckUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit | Act::Reload => {
                if at.slot != Slot::Settings || !matches!(self.panel(), Some(What::Settings(_))) { return; }
                let action = if matches!(a, Act::Quit) { SettingsCommand::Quit } else { SettingsCommand::Reload };
                self.set_field(None);
                self.open_menu(What::Menu(Menu::SettingsPrompt(action, false)), at.monitor, at.from.x, at.from.y);
            }
            Act::MoveSettings => {
                self.shown.settings_positions.remove(&at.monitor);
                self.dirty |= topic::VIEW;
            }
            Act::ConfirmSettings(_) => unreachable!(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.sort_unstable();
                pids.dedup();
                for p in pids {
                    if p != 0 && wins::is_shell(p) {
                        wins::end(p);
                    }
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    fn valid_task(&mut self, id: &str, target: &[(isize, u32, isize)], scope: Option<wins::TaskScope>) -> Option<wins::TaskScope> {
        let scope = scope?;
        self.windows();
        // Compare both the original taskbar grouping and the expanded, displayed scope.
        (self.st.owns_scope(id, target) && self.st.process_windows(id) == scope.listed() && scope.targets() == target).then_some(scope)
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    pub(crate) fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        let link = self.link.clone();
        util::thread("launch", move || {
            if !apps::launch(&id, admin) {
                link.send(jobs::Msg::ActionFailed(if admin { "Administrator launch cancelled or unavailable." } else { "Windows could not launch this app." }));
            }
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            self.to.notes(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            if !t.available() || tray::owner_pid(&t) == 0 { return; }
            let point = |x: f32, y: f32| (screen.m.x + (x * screen.scale).round() as i32, screen.m.y + (y * screen.scale).round() as i32);
            let (x, y) = point(at.x, at.y);
            let ((left, top), (right, bottom)) = (point(at.from.x, at.from.y), point(at.from.right(), at.from.bottom()));
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y, RECT { left, top, right, bottom });
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::FolderName => self.save_start_name(&text),
            Field::Search | Field::Filter | Field::Clips => {}
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                // On another day's page a day has to be named only to mean a different one.
                let page = if f == Field::Agenda { self.st.day } else { today };
                let Some(e) = quickadd::parse(&text, today, page) else { return };
                let day = e.day;
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.agenda_wheel = 0;
                            self.st.select_day(day);
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    if let Some(target) = self.st.net.network(&ssid, false) {
                        let _ = self.to.net.send(net::Cmd::Connect(target, Some(self.st.draft(f).to_string())));
                    }
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Name | Field::Font | Field::Github => self.set_field(None),
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
