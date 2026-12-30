//! Opt-in desktop delivery. Only documented WinRT data, never the shell database.
use crate::{
    notify::{Cmd, Event, Note},
    Post,
};
use std::collections::HashSet;
use std::sync::{
    mpsc::{channel, RecvTimeoutError, Sender},
    OnceLock,
};
use std::time::Duration;
use windows::Win32::{Media::Audio::*, System::RemoteDesktop::*};
use windows::{
    core::*,
    Foundation::TypedEventHandler,
    UI::Notifications::{Management::*, *},
};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Status {
    #[default]
    Checking,
    Ready,
    Partial,
    Quiet,
    Denied,
    Unavailable,
}

// Treat a disconnected, locked or unidentifiable session as private, including at startup.
pub fn unlocked() -> bool {
    unsafe {
        let mut buf = PWSTR::null();
        let mut bytes = 0;
        if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut buf, &mut bytes).is_err() || buf.is_null() {
            return false;
        }
        let ok = bytes as usize >= size_of::<WTSINFOEXW>() && {
            let info = &*buf.0.cast::<WTSINFOEXW>();
            info.Level == 1 && info.Data.WTSInfoExLevel1.SessionState == WTSActive && info.Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_UNLOCK as i32
        };
        WTSFreeMemory(buf.0.cast());
        ok
    }
}

pub fn status() -> Status {
    if !unlocked() {
        return Status::Unavailable;
    }
    match UserNotificationListener::Current().and_then(|l| l.GetAccessStatus()) {
        Ok(UserNotificationListenerAccessStatus::Allowed) => (),
        Ok(_) => return Status::Denied,
        Err(_) => return Status::Unavailable,
    }
    match ToastNotificationManager::GetDefault().and_then(|m| m.NotificationMode()) {
        Ok(ToastNotificationMode::Unrestricted) => Status::Ready,
        Ok(_) => Status::Quiet,
        Err(_) => Status::Unavailable,
    }
}

// Use indexed access to the generic binding. Do not iterate every binding, parse
// launch commands, load sender-supplied image URLs or write text to disk.
fn read(n: &UserNotification) -> Result<Note> {
    let info = n.AppInfo().ok();
    let binding = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
    let texts = binding.GetTextElements()?;
    let mut lines = vec![];
    for i in 0..texts.Size()?.min(4) {
        let text = texts.GetAt(i)?.Text()?.to_string();
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if !text.is_empty() {
            lines.push(text.chars().take(512).collect::<String>());
        }
    }
    let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
    Ok(Note {
        id: n.Id()?,
        app: info.as_ref().and_then(|a| a.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default(),
        aumid: info.and_then(|a| a.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default(),
        title,
        body: lines.join(" "),
        at: n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
        face: None,
        link: None,
    })
}

#[derive(Default)]
struct Snapshot {
    recent: std::collections::HashMap<u32, i64>,
    baseline: i64,
    last: Vec<Note>,
    state: Status,
}

impl Snapshot {
    fn unreadable(&mut self, id: u32, now: i64) {
        // A failed baseline item is history. An item first seen while delivering
        // may become readable on the next change within the freshness window.
        if !matches!(self.state, Status::Ready | Status::Partial) {
            self.recent.insert(id, now + 30);
        }
    }

    fn update(&mut self, state: Status, mut notes: Vec<Note>, now: i64) -> Option<Event> {
        let delivering = |s| matches!(s, Status::Ready | Status::Partial);
        let ready = delivering(state) && delivering(self.state);
        if !ready {
            self.baseline = now;
        }
        self.recent.retain(|_, expires| *expires > now);
        let new = notes.iter().filter(|n| ready && !n.aumid.is_empty() && n.at >= self.baseline && (0..=5).contains(&(now - n.at)) && !self.recent.contains_key(&n.id)).map(|n| n.id).collect();
        for n in &notes {
            self.recent.insert(n.id, now + 30);
        }
        notes.sort_by_key(|n| std::cmp::Reverse(n.at));
        if self.last == notes && state == self.state {
            return None;
        }
        self.state = state;
        self.last = notes.clone();
        Some(Event::Desktop(state, notes, new))
    }
}

/// Called only from the explicit consent action on the UI thread.
pub fn request(tx: Sender<Cmd>) {
    if let Ok(op) = UserNotificationListener::Current().and_then(|l| l.RequestAccessAsync()) {
        crate::util::thread("notification access", move || {
            let _ = op.join();
            let _ = tx.send(Cmd::Look);
        });
    } else {
        let _ = tx.send(Cmd::Look);
    }
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let wake = tx.clone();
    crate::util::thread("desktop alerts", move || {
        let Ok(l) = UserNotificationListener::Current() else {
            return post(Event::Desktop(Status::Unavailable, vec![], vec![]));
        };
        let trigger = wake.clone();
        let token = l
            .NotificationChanged(&TypedEventHandler::new(move |_, _| {
                let _ = trigger.send(Cmd::Look);
                Ok(())
            }))
            .ok();
        let mode = ToastNotificationManager::GetDefault().ok();
        let changed = mode.as_ref().and_then(|m| {
            m.NotificationModeChanged(&TypedEventHandler::new(move |_, _| {
                let _ = wake.send(Cmd::Look);
                Ok(())
            }))
            .ok()
        });
        let mut snap = Snapshot::default();
        let mut gone = HashSet::new();
        let mut cmd = Cmd::Look;
        loop {
            if matches!(cmd, Cmd::Stop) {
                break;
            }
            if matches!(cmd, Cmd::Resync) {
                // UI saw a restriction between callbacks. Force a silent first snapshot
                // even if the worker never observed the intervening state.
                snap = Snapshot::default();
            }
            let mut state = status();
            let mut notes = Vec::new();
            let mut incomplete = false;
            if matches!(state, Status::Ready | Status::Quiet) {
                match cmd {
                    Cmd::Remove(id) => {
                        let _ = l.RemoveNotification(id);
                        gone.insert(id);
                    }
                    Cmd::RemoveShown(ids) => {
                        // Home captured the IDs at click time. A newer arrival must survive.
                        for id in ids {
                            let _ = l.RemoveNotification(id);
                            gone.insert(id);
                        }
                    }
                    _ => {}
                }
                let result = (|| -> Result<()> {
                    let list = l.GetNotificationsAsync(NotificationKinds::Toast)?.join()?;
                    let mut present = HashSet::new();
                    for i in 0..list.Size()? {
                        let item = list.GetAt(i)?;
                        let id = item.Id()?;
                        present.insert(id);
                        if gone.contains(&id) {
                            continue;
                        }
                        match read(&item) {
                            Ok(n) if !n.title.is_empty() || !n.body.is_empty() => {
                                incomplete |= n.aumid.is_empty();
                                notes.push(n);
                            }
                            _ => {
                                incomplete = true;
                                snap.unreadable(id, crate::util::now());
                            }
                        }
                    }
                    gone.retain(|id| present.contains(id));
                    Ok(())
                })();
                state = if result.is_err() { Status::Unavailable } else { status() };
                if !matches!(state, Status::Ready | Status::Quiet) {
                    notes.clear();
                }
            }
            if incomplete && state == Status::Ready {
                state = Status::Partial;
            }
            if let Some(e) = snap.update(state, notes, crate::util::now()) {
                post(e);
            }
            // Unpackaged hosts can reject the foreground event. In that case
            // use the existing listener cadence, only while opted in and allowed.
            let delay = match state {
                Status::Ready | Status::Partial | Status::Quiet if token.is_none() => 1500,
                // A missed callback must be reconciled inside the five-second freshness window.
                Status::Ready | Status::Partial | Status::Quiet => 4000,
                _ => 15000,
            };
            cmd = match rx.recv_timeout(Duration::from_millis(delay)) {
                Ok(c) => c,
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => Cmd::Look,
            };
        }
        if let Some(t) = token {
            let _ = l.RemoveNotificationChanged(t);
        }
        if let (Some(m), Some(t)) = (mode, changed) {
            let _ = m.RemoveNotificationModeChanged(t);
        }
    });
    tx
}

fn ripple() -> Vec<u8> {
    const RATE: u32 = 44100;
    let frames = RATE * 11 / 10;
    let mut data = b"RIFF".to_vec();
    data.extend((36 + frames * 2).to_le_bytes());
    data.extend(b"WAVEfmt ");
    for word in [16u32, 0x10001, RATE, RATE * 2, 0x100002] {
        data.extend(word.to_le_bytes());
    }
    data.extend(b"data");
    data.extend((frames * 2).to_le_bytes());
    for i in 0..frames {
        let mut v = 0.;
        for (start, hz, gain) in [(0., 659.255, 0.14), (0.122, 987.767, 0.102), (0.14, 493.884, 0.036)] {
            let t = i as f64 / RATE as f64 - start;
            if t < 0. {
                continue;
            }
            let x = std::f64::consts::TAU * hz * t;
            v += gain * (1. - (-t * 210.).exp()) * (-t * 6.6).exp() * (x.sin() + 0.16 * (x * 2.002).sin() * (-t * 7.).exp() + 0.07 * (x * 3.01).sin() * (-t * 15.).exp());
        }
        data.extend(((v * ((frames - i) as f64 / 3000.).min(1.) * 32767.).round() as i16).to_le_bytes());
    }
    data
}

pub fn chime() -> bool {
    // SND_MEMORY requires the waveform to stay alive until playback finishes.
    static SOUND: OnceLock<Vec<u8>> = OnceLock::new();
    let data = SOUND.get_or_init(ripple);
    unsafe { PlaySoundW(PCWSTR(data.as_ptr().cast()), None, SND_ASYNC | SND_MEMORY | SND_NODEFAULT | SND_NOSTOP).as_bool() }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn note(id: u32, at: i64) -> Note {
        Note { id, at, app: "Mail".into(), aumid: "demo".into(), title: "Synthetic".into(), body: "Sample".into(), face: None, link: None }
    }
    fn arrivals(s: &mut Snapshot, state: Status, ids: &[(u32, i64)], now: i64) -> Vec<u32> {
        match s.update(state, ids.iter().map(|(i, t)| note(*i, *t)).collect(), now) {
            Some(Event::Desktop(_, _, new)) => new,
            _ => vec![],
        }
    }
    #[test]
    fn history_and_late_data_never_ring() {
        let mut s = Snapshot::default();
        assert!(arrivals(&mut s, Status::Ready, &[(1, 100)], 100).is_empty());
        assert_eq!(arrivals(&mut s, Status::Ready, &[(1, 100), (2, 99), (3, 101)], 101), vec![3]);
        assert!(arrivals(&mut s, Status::Ready, &[(4, 101), (5, 110)], 109).is_empty());
    }
    #[test]
    fn recovery_seeds_even_if_the_snapshot_looks_fresh() {
        for state in [Status::Denied, Status::Unavailable, Status::Quiet] {
            let mut s = Snapshot::default();
            arrivals(&mut s, Status::Ready, &[], 100);
            assert!(arrivals(&mut s, state, &[(1, 101)], 101).is_empty());
            assert!(arrivals(&mut s, Status::Ready, &[(1, 101), (2, 102)], 102).is_empty());
            assert_eq!(arrivals(&mut s, Status::Partial, &[(3, 103)], 103), vec![3]);
        }
    }
    #[test]
    fn unchanged_and_reappearing_ids_do_not_repeat() {
        let mut s = Snapshot::default();
        arrivals(&mut s, Status::Ready, &[], 100);
        assert_eq!(arrivals(&mut s, Status::Ready, &[(2, 101)], 101), vec![2]);
        assert!(arrivals(&mut s, Status::Ready, &[(2, 102)], 102).is_empty());
        arrivals(&mut s, Status::Ready, &[], 103);
        assert!(arrivals(&mut s, Status::Ready, &[(2, 101)], 104).is_empty());
        assert_eq!(arrivals(&mut s, Status::Ready, &[(2, 140)], 140), vec![2]);
    }
    #[test]
    fn transient_read_errors_retry_only_for_new_identified_items() {
        let mut s = Snapshot::default();
        s.unreadable(1, 100);
        arrivals(&mut s, Status::Partial, &[], 100);
        s.unreadable(2, 101);
        assert_eq!(arrivals(&mut s, Status::Ready, &[(1, 100), (2, 101)], 102), vec![2]);
        let mut unknown = note(3, 103);
        unknown.aumid.clear();
        assert!(matches!(s.update(Status::Partial,vec![unknown],103),Some(Event::Desktop(Status::Partial,_,new)) if new.is_empty()));
    }

    #[test]
    fn ripple_is_a_bounded_mono_wave_without_device_access() {
        let bytes = ripple();
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        assert_eq!(bytes.len(), 44 + 48510 * 2);
        let peak = bytes[44..].chunks_exact(2).map(|p| i16::from_le_bytes([p[0], p[1]]).unsigned_abs()).max().unwrap();
        assert!((4000..6000).contains(&peak));
    }
}
