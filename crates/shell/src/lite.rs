//! Local additions for Smooth Lite. No account or network access.
use smooth_core::config::{Config, Island};
use smooth_platform::util;
use std::{
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU8, Ordering::Relaxed},
    time::{Duration, SystemTime},
};
pub fn config(dir: &Path) -> Config {
    let path = dir.join("config.toml");
    let first = !path.exists();
    let mut c = if !first {
        Config::load(&path)
    } else {
        let old = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Smooth/config.toml");
        let mut c = Config::load(&old);
        c.look.hide_pill = true;
        c.look.hide_home = true;
        c.look.transition = 1;
        c.bar.floating_panels = true;
        c.bar.magnify = false;
        c.alerts.codes = false;
        c.alerts.shots = false;
        c.alerts.in_pill = false;
        c.home.notifications = false;
        c.feeds.clipboard = false;
        c.general.alt_tab = false;
        c.general.media_keys = false;
        c.general.clips_key = false;
        c.general.win_key = false;
        c.bar.order.retain(|i| *i != Island::Disk);
        if !c.bar.order.contains(&Island::Tray) {
            let pos = c.bar.order.iter().position(|i| *i == Island::Status).unwrap_or(c.bar.order.len());
            c.bar.order.insert(pos, Island::Tray);
        }
        c
    };
    c.general.updates = false;
    c.look.codex_activity = false;
    let migrate = !c.look.preview03;
    if migrate {
        c.look.preview03 = true;
        c.look.auto_tray = true;
        c.look.tray_limit = 255;
        c.bar.floating_panels = true;
        if !c.bar.order.contains(&Island::Tray) {
            let j = c.bar.order.iter().position(|i| *i == Island::Status).unwrap_or(c.bar.order.len());
            c.bar.order.insert(j, Island::Tray);
        }
    }
    if first || !c.look.preview02 {
        c.look.preview02 = true;
        c.general.replace_taskbar = true;
    }
    let upgrade = !c.look.preview04;
    if upgrade {
        c.look.preview04 = true;
        // Move automatically collected icons to overflow. Keep deliberate pins.
        if c.look.auto_tray && c.look.tray_limit == 255 {
            c.look.auto_tray = false;
        }
    }
    if first || migrate || upgrade {
        let _ = c.save(&path);
    }
    c
}

// Never infer activity just because a client process exists. Ignore message bodies.
fn markers(bytes: &[u8], mut status: u8) -> u8 {
    for line in bytes.split(|&v| v == b'\n') {
        let Ok(start) = std::str::from_utf8(&line[..line.len().min(160)]) else { continue };
        if !start.starts_with("{\"timestamp\":") {
            continue;
        }
        let Some((_, tail)) = start.split_once("\"type\":\"event_msg\",\"payload\":{\"type\":\"") else { continue };
        match tail.split('"').next().unwrap_or("") {
            "task_started" => status = 1,
            "task_complete" | "turn_aborted" | "task_failed" => status = 2,
            _ => {}
        }
    }
    status
}
static ACTIVE: AtomicU8 = AtomicU8::new(0);
static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WORKER: std::sync::Once = std::sync::Once::new();
pub fn activity(enabled: bool) -> u8 {
    ENABLED.store(enabled, Relaxed);
    if !enabled {
        return 0;
    }
    WORKER.call_once(|| {
        std::thread::spawn(|| {
            let mut cache = std::collections::HashMap::<PathBuf, (u64, SystemTime, u8)>::new();
            loop {
                if ENABLED.load(Relaxed) {
                    let mut status = 0;
                    let root = std::env::var_os("CODEX_HOME").map(PathBuf::from).or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".codex")));
                    if let Some(root) = root {
                        let mut files = vec![];
                        for days in [-1, 0, 1] {
                            let d = smooth_core::date::Date::of(util::local_now() + 86400 * days);
                            let folder = root.join(format!("sessions/{:04}/{:02}/{:02}", d.y, d.m, d.d));
                            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                                let path = entry.path();
                                if !path.file_name().unwrap_or_default().to_string_lossy().starts_with("rollout-") || path.extension().is_none_or(|x| x != "jsonl") {
                                    continue;
                                }
                                let Ok(m) = entry.metadata() else { continue };
                                if !m.is_file() || m.is_symlink() {
                                    continue;
                                }
                                let Ok(t) = m.modified() else { continue };
                                if t.elapsed().unwrap_or_default().as_secs() < 86400 {
                                    files.push((t, path, m.len()));
                                }
                            }
                        }
                        files.sort_by(|a, b| b.0.cmp(&a.0));
                        files.truncate(12);
                        cache.retain(|p, _| files.iter().any(|(_, f, _)| f == p));
                        for (t, path, len) in files {
                            let (prev, stamp, old) = cache.get(&path).copied().unwrap_or((0, SystemTime::UNIX_EPOCH, 0));
                            let mut result = old;
                            if stamp != t || len != prev {
                                let Ok(mut f) = std::fs::File::open(&path) else { continue };
                                let begin = len.saturating_sub(512 * 1024).max(if prev < len { prev.saturating_sub(512) } else { 0 });
                                if f.seek(SeekFrom::Start(begin)).is_err() {
                                    continue;
                                }
                                let mut bytes = Vec::new();
                                if f.take(512 * 1024).read_to_end(&mut bytes).is_err() {
                                    continue;
                                }
                                result = markers(&bytes, if begin > prev || len < prev { 0 } else { old });
                                cache.insert(path, (len, t, result));
                            }
                            if result == 1 && t.elapsed().unwrap_or_default().as_secs() < 300 {
                                status = 1;
                                break;
                            }
                            if status == 0 {
                                status = if result == 2 { 2 } else { 3 };
                            }
                        }
                    }
                    ACTIVE.store(status, Relaxed);
                } else {
                    cache.clear();
                    ACTIVE.store(0, Relaxed);
                }
                std::thread::sleep(Duration::from_secs(3));
            }
        });
    });
    ACTIVE.load(Relaxed)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pins_merge_once() {
        let mut c = Config::default();
        c.bar.start_pins = Some(vec!["Local".into(), "B".into()]);
        let sample = vec!["A".into(), "B".into(), "A".into()];
        merge(&mut c, sample.clone());
        merge(&mut c, sample);
        merge(&mut c, vec![]);
        assert_eq!(c.bar.start_pins.unwrap(), vec!["A", "B", "Local"]);
    }
    #[test]
    fn migrate_once() {
        let dir = std::env::temp_dir().join(format!("lite-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let mut c = Config::default();
        c.general.replace_taskbar = false;
        c.look.zones = true;
        c.look.align.insert(Island::Cpu, 2);
        c.look.finish.entry(Island::Cpu).or_default().radius = 10;
        c.save(&path).unwrap();
        let mut c = config(&dir);
        assert!(c.general.replace_taskbar && c.look.preview02);
        assert_eq!(c.look.zone(Island::Cpu), 2);
        assert_eq!(c.look.finish[&Island::Cpu].radius, 10);
        c.general.replace_taskbar = false;
        c.save(&path).unwrap();
        assert!(!config(&dir).general.replace_taskbar);
        std::fs::remove_file(path).unwrap();
        let _ = std::fs::remove_dir(dir);
    }
    #[test]
    fn events() {
        let event = |k: &str| format!("{{\"timestamp\":\"t\",\"type\":\"event_msg\",\"payload\":{{\"type\":\"{k}\"}}}}");
        assert_eq!(markers(event("task_started").as_bytes(), 0), 1);
        assert_eq!(markers(event("turn_aborted").as_bytes(), 1), 2);
        assert_eq!(markers(event("task_complete").as_bytes(), 1), 2);
        assert_eq!(markers(event("token_count").as_bytes(), 0), 0);
    }
}

pub fn merge(c: &mut Config, ids: Vec<String>) {
    let mut list = Vec::new();
    for id in ids.into_iter().filter(|s| !s.trim().is_empty() && s.len() < 1024).take(512) {
        if !list.contains(&id) {
            list.push(id);
        }
    }
    if list.is_empty() {
        return;
    }
    for id in c.bar.start_pins.iter().flatten() {
        if !list.contains(id) {
            list.push(id.clone())
        }
    }
    c.bar.start_pins = Some(list);
}

pub fn import(link: &crate::jobs::Link) {
    use std::os::windows::process::CommandExt;
    let link = link.clone();
    util::thread("start-layout", move || {
        let ps = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let ids = std::process::Command::new(ps)
            .creation_flags(0x08000000)
            .args(["-NonInteractive", "-NoProfile", "-Command", include_str!("pins.ps1")])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| serde_json::from_slice::<Vec<String>>(&o.stdout).ok())
            .unwrap_or_default();
        link.send(crate::jobs::Msg::StartLayout(ids));
    });
}
