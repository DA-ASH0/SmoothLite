//! Draws any view into a file, without touching the screen: `smooth --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Agents, Config, Island};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Note, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [light] [en|pl|ru|…] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb]`
/// With an accent the picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_language(args.iter().find(|a| smooth_core::i18n::find(a).is_some()).map_or("en", |a| a.as_str()));
        let gfx = Gfx::new()?;
        gfx.shared.set_locale(smooth_core::i18n::tag());
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        let name = args.first().map_or("bar", |s| s.as_str());
        if has("lite") {
            st.cfg.look.hide_pill = true;
            st.cfg.look.hide_home = true;
            st.cfg.look.transition = 1;
            st.cfg.look.style = smooth_core::config::MotionStyle::Calm;
            st.cfg.look.speed = smooth_core::config::MotionSpeed::Snappy;
            st.cfg.bar.order = vec![Island::Memory, Island::Cpu, Island::Network, Island::Apps, Island::Pill, Island::Ai, Island::Tray, Island::Status];
            st.cfg.bar.magnify = false;
        }
        st.cfg.look.start_mark = val("mark").and_then(|v| v.parse().ok()).unwrap_or_default();
        st.cfg.look.shared_strip = has("strip");
        if let Some(size) = val("icon").and_then(|v| v.parse::<f32>().ok()) {
            st.cfg.bar.icon_size = size.clamp(16., 32.);
        }
        use smooth_core::config::{Dock, Edge, StartJoin};
        if has("instant") {
            st.cfg.look.start_effect = smooth_core::config::StartEffect::Instant;
        }
        if has("small-bar") {
            st.cfg.look.compact_bar = true;
            st.cfg.bar.icon_size = 24.;
        }
        if has("top") {
            st.cfg.bar.edge = Edge::Top;
        }
        st.cfg.look.corner_badges = has("badges");
        st.cfg.look.dock = if has("quiet") {
            Dock::Quiet
        } else if has("balanced") {
            Dock::Balanced
        } else {
            Dock::Split
        };
        st.cfg.look.start_join = if has("petals") {
            StartJoin::Petals
        } else if has("swept") {
            StartJoin::Swept
        } else {
            StartJoin::Full
        };
        st.cfg.look.actions_first = has("actions");
        if has("browser") {
            let id = r"C:\Demo\Firefox.exe".to_string();
            st.tasks.truncate(3);
            st.taskbar_pins.truncate(3);
            st.active = 101;
            st.owner.insert(st.active, id.clone());
            st.wins.push(os::wins::Win { hwnd: st.active, pid: 101, monitor: 1, title: String::new(), exe: id.clone(), aumid: String::new(), minimized: false });
            st.names.insert(id.clone(), "Firefox".into());
            if has("pinned") { st.taskbar_pins.push(id.clone()); }
            st.tasks.push(Task { id, windows: vec![st.active], pinned: has("pinned") });
        }
        if has("empty-stats") {
            st.stats = Default::default();
            st.top.clear();
            st.cpu.clear();
            st.traffic.clear();
            st.accounts.clear();
            st.net.name.clear();
        }
        if has("many-drives") && !st.stats.disks.is_empty() {
            let disk = st.stats.disks[0].clone();
            st.stats.disks = ('C'..='L').map(|letter| os::stats::Disk { letter, ..disk.clone() }).collect();
        }
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && smooth_core::i18n::find(a).is_none() && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        if name == "tray-direct" && has("empty-tray") { st.tray.clear(); }
        if name == "tray-direct" && has("many-icons") && !st.tray.is_empty() {
            for i in st.tray.len()..47 {
                let mut icon = st.tray[0].clone();
                icon.hwnd = -(i as isize) - 1;
                let p = icon.image.as_ref().unwrap();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                st.tray.push(icon);
            }
        }
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            gfx.shared.cut();
            let (w, h, px) = paint(&gfx, &st, &list, scale, has("compact"), has("short"))?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                // Packaged apps in the synthetic catalogue may have no installed icon. Use their initials.
                let i = (!k.contains('!')).then(|| crate::icons::load(&k, None)).flatten().map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        if matches!(name, "menu-retry" | "menu-changed") {
            use crate::surface::{Cx, Surface};
            use smooth_compose::{parts::Lens, Backdrop, GlassStyle};
            let style = GlassStyle::new(&gfx, Backdrop::Solid, scale, 0.4)?;
            let lens = Lens::new(&gfx)?;
            let ctx = Ctx { apps: 0, monitor: 1, w: 800., h: if has("short") { 350. } else { 768. } };
            let motion = smooth_motion::Motion { reduced: true, ..Default::default() };
            let cx = Cx { gfx: &gfx, st: &st, motion, ctx, scale, lens: &lens };
            let what = &list[0];
            let r = layout::middle(ctx, views::size(&st, &gfx.shared, ctx, what));
            let mut s = Surface::new(&cx, &style, (ctx.w * scale, ctx.h * scale), what, r, (0.5, 0.5))?;
            let order = s.page.order();
            assert_eq!(order.len(), 2);
            let labels = if name == "menu-changed" { ["Back", "Retry"] } else { ["Retry", "Back"] };
            for (p, label) in order.into_iter().zip(labels) {
                let b = s.page.place(p).unwrap();
                assert_eq!(s.page.spot(p).unwrap().label, label);
                assert!(b.x >= 0. && b.y >= 0. && b.right() <= r.w && b.bottom() <= r.h);
                assert_eq!(s.page.hit(b.cx(), b.cy()), Some(p));
                s.page.focus(&cx, what, Some(p))?;
                assert!(s.page.focus_frame(p).is_some());
            }
        }
        if has("verify-start") {
            use crate::surface::{Cx, Surface};
            use smooth_compose::{parts::Lens, Backdrop, GlassStyle};
            let style = GlassStyle::new(&gfx, Backdrop::Solid, scale, 0.4)?;
            let lens = Lens::new(&gfx)?;
            let ctx = Ctx { apps: 10, monitor: 1, w: 1000., h: if has("short") { 350. } else { 800. } };
            let cx = Cx { gfx: &gfx, st: &st, motion: Default::default(), ctx, scale, lens: &lens };
            let r = layout::start(&st, ctx, rect(0., 0., 0., 0.), views::size(&st, &gfx.shared, ctx, &What::Start));
            let surface = Surface::new(&cx, &style, (ctx.w * scale, ctx.h * scale), &What::Start, r, (0.5, 0.5))?;
            let spots = &surface.page.out.spots;
            if matches!(name, "start-edit" | "start-compact" | "start-inside") {
                let mut page = surface.page;
                use crate::organize::Command;
                let controls: Vec<_> = page.order().into_iter().filter(|p| matches!(
                    page.spot(*p).unwrap().act, Act::Organize(Command::Undo | Command::Cancel | Command::Done)
                )).collect();
                assert_eq!(controls.len(), if name == "start-compact" { 3 } else { 2 });
                let mut right = 0.;
                for control in controls {
                    let b = page.place(control).unwrap();
                    assert!(b.x >= right && b.right() <= r.w);
                    right = b.right();
                    page.focus(&cx, &What::Start, Some(control))?;
                    assert!(page.focus_frame(control).is_some());
                }
                let target = crate::organize::Command::Tile(st.start.selected.clone().unwrap(), false);
                let p = page.order().into_iter().find(|p| matches!(&page.spot(*p).unwrap().act, Act::Organize(c) if *c == target)).unwrap();
                page.focus(&cx, &What::Start, Some(p))?;
                assert!(page.focus_frame(p).is_some());
                let b = page.place(p).unwrap();
                assert_eq!(page.hit(b.cx(), b.cy()), Some(p));
            } else if name == "search-last" {
                let (_, capacity) = surface.page.out.search_rows.unwrap();
                if has("short") { assert!(capacity < st.results.len()); }
                let mut page = surface.page;
                let rows: Vec<_> = page.order().into_iter().filter(|p| matches!(page.spot(*p).unwrap().role, crate::ui::Role::Radio(_))).collect();
                assert_eq!(rows.len(), capacity);
                assert!(matches!(page.spot(*rows.last().unwrap()).unwrap().role, crate::ui::Role::Radio(true)));
                let open = page.order().into_iter().find(|p| page.spot(*p).unwrap().label == "Open").unwrap();
                for p in rows.into_iter().chain([open]) {
                    let b = page.place(p).unwrap();
                    assert!(b.h >= 32. && b.bottom() <= r.h);
                    assert_eq!(page.hit(b.cx(), b.cy()), Some(p));
                    page.focus(&cx, &What::Start, Some(p))?;
                    assert!(page.focus_frame(p).is_some());
                }
            } else if name == "search" {
                assert!(spots.iter().any(|s| matches!(&s.act, Act::Organize(c) if c.edit_selected_result(&st).is_some())));
                assert!(spots.iter().filter(|s| matches!(&s.act, Act::Organize(c @ crate::organize::Command::SearchApp(i, _)) if *i == st.selected && c.live(&st))).count() == 2);
                assert!(spots.iter().any(|s| matches!(s.act, Act::Result(_))));
            } else {
                assert!(!st.start.error.is_empty());
                assert!(spots.iter().any(|s| s.label == st.start.error && s.role == crate::ui::Role::Text && matches!(s.act, Act::None)));
                if name == "start-invalid" {
                    assert!(spots.iter().any(|s| matches!(s.act, Act::Field(Field::FolderName)) && s.detail == st.start.error));
                }
            }
        }
        if matches!(name, "calendar-long" | "calendar-year") && has("verify-agenda") {
            use crate::surface::{Cx, Surface};
            use smooth_compose::{parts::Lens, Backdrop, GlassStyle};
            let style = GlassStyle::new(&gfx, Backdrop::Solid, scale, 0.4)?;
            let lens = Lens::new(&gfx)?;
            let ctx = Ctx { apps: 10, monitor: 1, w: 800., h: 350. };
            st.agenda_offset = 1;
            let cx = Cx { gfx: &gfx, st: &st, motion: Default::default(), ctx, scale, lens: &lens };
            let what = &list[0];
            let r = layout::middle(ctx, views::size(&st, &gfx.shared, ctx, what));
            let surface = Surface::new(&cx, &style, (ctx.w * scale, ctx.h * scale), what, r, (0.5, 0.5))?;
            let spots = &surface.page.out.spots;
            for expected in ["Outlined bank square", "outlined diamond", "Workshop, Annex, room 123"] {
                let s = spots.iter().find(|s| s.label.contains(expected)).unwrap();
                assert_eq!(s.role, crate::ui::Role::Text);
                assert!(matches!(s.act, Act::None));
                assert_eq!(s.tip.as_deref(), Some(s.label.as_str()));
                if name == "calendar-year" && expected.starts_with("Workshop") {
                    let (_, after) = s.label.split_once("2026").unwrap();
                    assert!(after.contains("2027"));
                    let (range, _) = s.label.split_once(", Workshop").unwrap();
                    assert!(gfx.shared.measure(range, 12.5, 400, None).0 <= 420.);
                }
            }
            assert!(!spots.iter().any(|s| matches!(s.act, Act::EventDelete(_))));
        }
        if name == "more-apps" && has("verify-overflow") {
            verify_overflow(&gfx, &st, scale)?;
        }
        if has("verify-network") {
            verify_network(&gfx, &mut st, scale)?;
        }
        if has("verify-audio") {
            verify_audio(&gfx, &mut st, scale)?;
        }
        if has("verify-settings") {
            verify_settings(&gfx, &st, scale)?;
        }
        if name == "tray-direct" && has("verify-tray") {
            use crate::surface::{Cx, Surface, px};
            use smooth_compose::{parts::Lens, Backdrop, GlassStyle};
            let style = GlassStyle::new(&gfx, Backdrop::Solid, scale, 0.4)?;
            let lens = Lens::new(&gfx)?;
            let what = &list[0];
            let motion = smooth_motion::Motion { reduced: true, ..Default::default() };
            for h in [768., 240.] {
                let ctx = Ctx { apps: 0, monitor: 1, w: 480., h };
                let cx = Cx { gfx: &gfx, st: &st, motion, ctx, scale, lens: &lens };
                let r = layout::middle(ctx, views::size(&st, &gfx.shared, ctx, what));
                let mut panel = Surface::new(&cx, &style, (ctx.w * scale, h * scale), what, r, (0.5, 0.5))?;
                let page = &mut panel.page;
                let order = page.order();
                assert_eq!(order.len(), st.tray.len() + 1);
                let refresh = order[0];
                assert!(matches!(page.spot(refresh).unwrap().act, Act::RefreshTray));
                page.focus(&cx, what, Some(refresh))?;
                assert!(page.focus_frame(refresh).is_some());
                for (i, p) in order.into_iter().skip(1).enumerate() {
                    let spot = page.spot(p).unwrap();
                    assert!(matches!((&spot.act, &spot.alt), (Act::Tray(a), Act::TrayMenu(b)) if *a == i && *b == i));
                    let frame = px(spot.r, scale);
                    page.focus(&cx, what, Some(p))?;
                    assert_eq!(page.focus_frame(p), Some(frame));
                    assert!(page.in_view(page.place(p).unwrap()));
                }
                assert_eq!(page.scroll_offset() > 0., h == 240. && !st.tray.is_empty());
                page.focus(&cx, what, Some(refresh))?;
                let button = page.place(refresh).unwrap();
                assert_eq!(page.hit(button.cx(), button.cy()), Some(refresh));
            }
        }
        if name == "start-dock" && has("verify-dock") {
            verify_dock(&gfx, &st, scale, has("compact"))?;
        }
        for s in gfx.shared.cut() {
            eprintln!("does not fit: {s}");
        }
        Ok(())
    }
}

// Exercise detached native controls with equal-length reorders, compact paging
// and removal. Never dispatch a device command or change the Windows mixer.
fn verify_audio(gfx: &Rc<Gfx>, st: &mut State, scale: f32) -> Result<()> {
    use crate::surface::{Cx, Surface, px};
    use smooth_compose::{parts::Lens, Backdrop, GlassStyle};
    let style = GlassStyle::new(gfx, Backdrop::Solid, scale, 0.4)?;
    let lens = Lens::new(gfx)?;
    let what = What::Quick(Quick::Main);
    let motion = smooth_motion::Motion { reduced: true, ..Default::default() };
    let original = st.sound.clone();
    for h in [768., 350.] {
        let ctx = Ctx { apps: 0, monitor: 1, w: 800., h };
        for pane in [AudioPane::Mixer, AudioPane::Outputs] {
            st.sound = original.clone();
            st.audio_pane = Some(pane);
            st.audio_index = 0;
            let old = match pane {
                AudioPane::Outputs => Act::Output(st.sound.devices[0].id.clone()),
                AudioPane::Mixer => Act::Slide(Slide::App(st.sound.sessions[0].exe.clone())),
            };
            let mut surface: Option<Surface> = None;
            for step in 0..3 {
                if step == 1 {
                    st.sound.devices.reverse();
                    st.sound.sessions.reverse();
                } else if step == 2 {
                    st.sound.devices.pop();
                    st.sound.sessions.pop();
                }
                if let Some(index) = crate::input::audio_row(st, &old) { st.audio_index = index; }
                let cx = Cx { gfx, st, motion, ctx, scale, lens: &lens };
                let r = layout::middle(ctx, views::size(st, &gfx.shared, ctx, &what));
                if let Some(s) = &mut surface {
                    s.update(&cx, &what, r, views::topic::SOUND, None)?;
                } else {
                    surface = Some(Surface::new(&cx, &style, (ctx.w * scale, h * scale), &what, r, (0.5, 0.5))?);
                }
                let page = &mut surface.as_mut().unwrap().page;
                let order = page.order();
                let mut ids = Vec::new();
                for &p in &order {
                    if let Some(id) = page.spot(p).unwrap().act.audio_control() {
                        assert!(!ids.contains(&id));
                        ids.push(id);
                    }
                }
                let target = crate::input::quick_target(&old, order.into_iter().map(|p| (p, &page.spot(p).unwrap().act))).unwrap();
                let expected = if step == 2 { Some(AudioControl::Pane(AudioPane::Outputs)) } else { old.audio_control() };
                assert_eq!(page.spot(target).unwrap().act.audio_control(), expected);
                page.focus(&cx, &what, Some(target))?;
                assert_eq!(page.focus_frame(target), Some(px(page.spot(target).unwrap().r, scale)));
                if matches!(target, crate::surface::Place::Body(_)) {
                    assert!(page.in_view(page.place(target).unwrap()));
                }
            }
        }
    }
    Ok(())
}

/// Exercise focus, containment, successful reload and rollback on detached visuals.
fn verify_settings(gfx: &Rc<Gfx>, st: &State, scale: f32) -> Result<()> {
    use crate::surface::{Cx, Surface};
    use smooth_compose::{parts::Lens, Backdrop, GlassStyle};
    let style = GlassStyle::new(gfx, Backdrop::Solid, scale, 0.4)?;
    let lens = Lens::new(gfx)?;
    for (w, h) in [(1366., 768.), (800., 350.)] {
        let ctx = Ctx { apps: 0, monitor: 1, w, h };
        let motion = smooth_motion::Motion { reduced: true, ..Default::default() };
        let cx = Cx { gfx, st, motion, ctx, scale, lens: &lens };
        for page in [Page::General, Page::Look, Page::Bar, Page::Motion, Page::Widgets, Page::Tray, Page::About, Page::Search, Page::Alerts] {
            let what = What::Settings(page);
            let r = layout::middle(ctx, views::size(st, &gfx.shared, ctx, &what));
            let mut s = Surface::new(&cx, &style, (w * scale, h * scale), &what, r, (0.5, 0.5))?;
            let order = s.page.order();
            let find = |test: fn(&Act) -> bool| order.iter().copied().find(|p| test(&s.page.spot(*p).unwrap().act)).unwrap();
            let title = find(|a| matches!(a, Act::MoveSettings));
            let quit = find(|a| matches!(a, Act::Quit));
            let reload = find(|a| matches!(a, Act::Reload));
            assert_eq!(order.first(), Some(&title));
            let footer = order.iter().position(|p| *p == quit).unwrap();
            assert!(order[footer..].iter().all(|p| matches!(p, crate::surface::Place::Chrome(_))));
            assert_eq!(order[footer + 1], reload);
            assert!(s.page.place(quit).unwrap().right() < s.page.place(reload).unwrap().x);
            for p in [title, quit, reload] {
                let b = s.page.place(p).unwrap();
                assert!(b.x >= 0. && b.y >= 0. && b.right() <= r.w && b.bottom() <= r.h);
                assert_eq!(s.page.hit(b.cx(), b.cy()), Some(p));
                s.page.focus(&cx, &what, Some(p))?;
            }
            s.page.scroll(&cx, &what, 120.)?;
            let body = order.iter().find(|p| matches!(p, crate::surface::Place::Body(_))).copied();
            let before = body.and_then(|p| s.page.place(p));
            // No HWND or foreground operations. Paint Start beside the same
            // Settings surface and check that a refresh preserves the offset.
            let offset = s.page.scroll_offset();
            let start = What::Start;
            let other = layout::middle(ctx, views::size(st, &gfx.shared, ctx, &start));
            let _start = Surface::new(&cx, &style, (w * scale, h * scale), &start, other, (0.5, 0.5))?;
            s.update(&cx, &what, r, views::topic::VIEW, None)?;
            assert_eq!(s.page.scroll_offset(), offset);
            s.page.restore_scroll(&cx, &what, 0.)?;
            assert_eq!(s.page.scroll_offset(), 0.);
            s.page.restore_scroll(&cx, &what, offset)?;
            assert_eq!(body.and_then(|p| s.page.place(p)), before);
            let layers = (s.glass.content.Children()?.Count()?, s.glass.above.Children()?.Count()?);
            for commit in [false, true] {
                let pending = s.prepare_reload(&cx)?;
                pending.reveal()?;
                if commit { pending.commit(); } else { drop(pending); }
                assert_eq!((s.glass.content.Children()?.Count()?, s.glass.above.Children()?.Count()?), layers);
                assert_eq!(body.and_then(|p| s.page.place(p)), before);
                assert_eq!(s.page.order(), order);
                s.page.focus(&cx, &what, Some(reload))?;
            }
        }
    }
    Ok(())
}

/// Keep the same tooltip owner while the status surface is repainted.
fn verify_network(gfx: &Rc<Gfx>, st: &mut State, scale: f32) -> Result<()> {
    use crate::overlay::Tooltip;
    use crate::surface::{Cx, Surface};
    use os::net::{Access, Route};
    use smooth_compose::{parts::Lens, Backdrop, GlassStyle};
    let style = GlassStyle::new(gfx, Backdrop::Solid, scale, 0.4)?;
    let lens = Lens::new(gfx)?;
    let ctx = Ctx { apps: 0, monitor: 1, w: 800., h: 350. };
    let motion = smooth_motion::Motion { reduced: true, ..Default::default() };
    let what = What::Island(Island::Status);
    let r = layout::middle(ctx, views::size(st, &gfx.shared, ctx, &what));
    let cx = Cx { gfx, st, motion, ctx, scale, lens: &lens };
    let mut bar = Surface::new(&cx, &style, (ctx.w * scale, ctx.h * scale), &what, r, (0.5, 0.5))?;
    let owner = Tooltip::Status { monitor: ctx.monitor };
    assert!(owner.resolve(2, Some(&bar)).is_none());
    assert!(owner.resolve(ctx.monitor, None).is_none());
    let original = st.net.clone();
    let mut previous = owner.resolve(ctx.monitor, Some(&bar)).unwrap();
    let bounds = |st: &State, tip: &crate::overlay::Panel| {
        layout::above(st, ctx, tip.from, views::size(st, &gfx.shared, ctx, &tip.what), 9.)
    };
    let mut popup = Surface::new(&cx, &style, (ctx.w * scale, ctx.h * scale), &previous.what, bounds(st, &previous), (0.5, 1.))?;
    for access in [Access::Local, Access::Offline, Access::Unknown, Access::Internet(Route::Ethernet)] {
        st.net.access = access;
        st.net.ethernet = matches!(access, Access::Local | Access::Internet(Route::Ethernet));
        st.net.wireless = false;
        let cx = Cx { gfx, st, motion, ctx, scale, lens: &lens };
        bar.update(&cx, &what, r, views::topic::NET, None)?;
        let tip = owner.resolve(ctx.monitor, Some(&bar)).unwrap();
        assert_eq!(tip.from, previous.from);
        assert_eq!(tip.what, What::Tip(views::bar::status_detail(st)));
        if access != Access::Local { assert_ne!(tip.what, previous.what); }
        popup.update(&cx, &tip.what, bounds(st, &tip), views::topic::NET, None)?;
        assert_eq!(popup.what, tip.what);
        previous = tip;
    }
    st.net = original;
    Ok(())
}

// Exercise the real scroll surface without a desktop window or input hooks.
fn verify_overflow(gfx: &Rc<Gfx>, st: &State, scale: f32) -> Result<()> {
    use crate::surface::{Cx, Surface};
    use smooth_compose::{parts::Lens, Backdrop, GlassStyle};
    let style = GlassStyle::new(gfx, Backdrop::Solid, scale, 0.4)?;
    let lens = Lens::new(gfx)?;
    let what = What::Widget(Island::Apps);
    for (w, h) in [(800., 350.), (340., 210.)] {
        let ctx = Ctx { apps: 10, monitor: 1, w, h };
        let motion = smooth_motion::Motion { reduced: true, ..Default::default() };
        let cx = Cx { gfx, st, motion, ctx, scale, lens: &lens };
        let r = layout::middle(ctx, views::size(st, &gfx.shared, ctx, &what));
        let mut surface = Surface::new(&cx, &style, (w * scale, h * scale), &what, r, (0.5, 0.5))?;
        let page = &mut surface.page;
        let order = page.order();
        assert_eq!(order.len(), st.tasks_on(ctx.monitor).len() - ctx.apps);
        assert!(page.scroll(&cx, &what, 92.)? && page.scroll_offset() > 0.);
        for &p in order.iter().chain(order.iter().rev()) {
            page.focus(&cx, &what, Some(p))?;
            let tile = page.place(p).unwrap();
            assert!(tile.y >= 12. && tile.bottom() <= r.h - 12.);
            assert_eq!(page.hit(tile.cx(), tile.cy()), Some(p));
            assert!(page.focus_frame(p).is_some());
        }
        assert_eq!(page.scroll_offset(), 0.);
    }
    Ok(())
}

/// Exercise the real composition tree with no window, input hooks or desktop target.
fn verify_dock(gfx: &Rc<Gfx>, st: &State, scale: f32, compact: bool) -> Result<()> {
    use crate::surface::{Cx, Place, Surface};
    use smooth_compose::{parts::Lens, Backdrop, GlassStyle};
    let (w, h) = if compact { (800., 450.) } else { (1366., 768.) };
    let mut ctx = Ctx { apps: 0, monitor: 1, w, h };
    let dock = layout::islands(st, &gfx.shared, &mut ctx, None).into_iter().find(|p| p.0 == Island::Apps).unwrap().1;
    let menu = layout::start(st, ctx, dock, views::size(st, &gfx.shared, ctx, &What::Start));
    let style = GlassStyle::new(gfx, Backdrop::Solid, scale, 0.4)?;
    let lens = Lens::new(gfx)?;
    let size = (w * scale, h * scale);
    let edge = (0.5, if st.cfg.bar.edge == smooth_core::config::Edge::Bottom { 1. } else { 0. });
    for reduced in [false, true] {
        let motion = smooth_motion::Motion { reduced, ..Default::default() };
        let start = crate::surface::start_motion(motion, st.cfg.look.start_effect);
        let cx = Cx { gfx, st, motion, ctx, scale, lens: &lens };
        let what = What::Island(Island::Apps);
        let mut bar = Surface::new(&cx, &style, size, &what, dock, edge)?;
        let icons: Vec<_> = bar.page.out.sprites.iter().filter(|s| s.magnify).collect();
        assert!(icons.len() > 1);
        assert!(matches!(icons[0].draw, Drawn::Mark(_)));
        assert!(icons.iter().all(|s| s.r.h == st.cfg.bar.icon_size && s.r.cy() == icons[0].r.cy()));
        let tab = bar.tray_button().unwrap();
        let (x, y) = bar.local(tab.cx(), tab.cy()).unwrap();
        let place = bar.page.hit(x, y).unwrap();
        assert!(matches!(bar.page.spot(place).unwrap().act, Act::Toggle(What::Quick(Quick::Background))));
        assert!(bar.page.order().contains(&place));
        assert_eq!(tab.cx(), dock.x + bar.page.out.spots.iter().rev().find(|s| matches!(s.act, Act::App(_))).unwrap().r.cx());
        bar.page.focus(&cx, &what, Some(place))?;
        assert_eq!(bar.page.focus_frame(place), Some(crate::surface::px(bar.page.spot(place).unwrap().r, scale)));
        assert!(bar.page.out.spots.iter().filter(|s| matches!(s.act, Act::App(_))).all(|s| s.r.bottom() <= y - tab.h / 2. || s.r.y >= y + tab.h / 2.));
        bar.page.hover(&cx, Some(Place::Chrome(0)))?;
        bar.page.hover(&cx, Some(Place::Chrome(1)))?;
        bar.page.focus(&cx, &what, Some(Place::Chrome(0)))?;
        let panel = Surface::new(&cx, &style, size, &What::Start, menu, edge)?;
        let origin = views::dock::Join::new(st, ctx, dock, menu).pivot;
        panel.glass.outline(false)?;
        panel.glass.open_tab((origin.0 * scale, origin.1 * scale), start.start_open(), Duration::ZERO)?;
        bar.start_tab(&cx, Some(menu), Duration::ZERO)?;
        assert!(bar.tray_button().is_none());
        let open_layers = bar.page.layer_count()?;
        for _ in 0..3 {
            bar.page.turn(&cx, false)?;
            bar.start_tab(&cx, None, Duration::ZERO)?;
            assert!(bar.page.join().is_none());
            assert_eq!(bar.tray_button(), Some(tab));
            if reduced || st.cfg.look.start_effect == smooth_core::config::StartEffect::Instant {
                assert_eq!(bar.page.layer_count()?, open_layers - 1);
            }
            bar.start_tab(&cx, Some(menu), Duration::ZERO)?;
            bar.page.turn(&cx, true)?;
            assert_eq!(bar.page.layer_count()?, open_layers);
        }
        bar.start_tab(&cx, None, Duration::ZERO)?;
        // An outside press can arrive midway through a normal closing animation.
        let instant = Cx { motion: smooth_motion::Motion { reduced: true, ..motion }, ..cx };
        bar.start_tab(&instant, None, Duration::ZERO)?;
        assert_eq!(bar.page.layer_count()?, open_layers - 1);
        bar.start_tab(&cx, Some(menu), Duration::ZERO)?;
        bar.start_tab(&instant, None, Duration::ZERO)?;
        assert!(bar.page.join().is_none());
        assert_eq!(bar.page.layer_count()?, open_layers - 1);
        panel.glass.close_tab(start.start_close())?;
        let panels = gfx.compositor.CreateContainerVisual()?;
        panels.Children()?.InsertAtTop(&panel.glass.root)?;
        let mut leaving = vec![(panel, None)];
        crate::overlay::remove_closing_start(&panels, &mut leaving)?;
        assert!(leaving.is_empty());
        assert_eq!(panels.Children()?.Count()?, 0);
        bar.redo(&cx, &style)?;
    }
    Ok(())
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "banner-quick" | "banner-calendar" | "banner-private" | "banner-wifi" => {
                st.cfg.alerts.banners = true;
                st.cfg.alerts.banner_text = name != "banner-private";
                st.month = true;
                let panel = match name {
                    "banner-calendar" => Quick::Calendar,
                    "banner-wifi" => Quick::Wifi,
                    _ => Quick::Main,
                };
                return Some(vec![What::Quick(panel), What::Banner(1, 0, false)]);
            }
            "alerts-on" | "alerts-partial" | "alerts-denied" | "alerts-unavailable" | "alerts-quiet" => {
                use os::desktop_alerts::Status;
                st.cfg.alerts.banners = true;
                st.listener = match name {
                    "alerts-partial" => Status::Partial,
                    "alerts-denied" => Status::Denied,
                    "alerts-unavailable" => Status::Unavailable,
                    "alerts-quiet" => Status::Quiet,
                    _ => Status::Ready,
                };
                What::Settings(Page::Alerts)
            }
            "bar" => return Some(vec![]),
        "home" => What::Home,
        "month" => {
            st.month = true;
            st.tab = Tab::Todo;
            What::Home
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start-folder" | "start-edit" | "start-move" | "start-name" | "start-compact" | "start-grid" | "start-inside" | "start-insert" | "start-invalid" | "start-conflict" => {
            use crate::organize::{Item, Mark, Page as OrganizerPage, Pins};
            let ids: Vec<_> = st.apps.iter().map(|a| a.id.clone()).collect();
            st.cfg.bar.start_pins = Some(ids.clone());
            for i in [2, 4, 6, 7] {
                st.cfg.look.folders.insert(ids[i].clone(), "Tools".into());
            }
            if matches!(name, "start-compact" | "start-inside" | "start-invalid" | "start-conflict") {
                st.cfg.look.start_width = 420;
                st.cfg.look.start_height = 360;
            }
            if name != "start-grid" && name != "start-folder" {
                let item = if name == "start-inside" { Item::App(ids[2].clone()) } else { Item::Folder("Tools".into()) };
                st.start.begin(Pins::read(st), Some(item.clone()));
                if name == "start-compact" {
                    let mut reordered = Pins::read(st);
                    reordered.ids.swap(0, 2);
                    st.start.apply(reordered, item);
                }
            }
            match name {
                "start-inside" | "start-folder" => st.start.inside = Some("Tools".into()),
                "start-move" => st.start.page = OrganizerPage::Positions(None),
                "start-insert" => st.start.mark = Some(Mark::Edge(Item::App(ids[0].clone()), false)),
                "start-conflict" => st.start.error = crate::organize::SAVE_ERROR,
                "start-name" | "start-invalid" => {
                    if name == "start-invalid" { st.start.error = crate::organize::NAME_ERROR; }
                    st.start.page = OrganizerPage::Name(None);
                    st.field = Some(Field::FolderName);
                    st.drafts.insert(Field::FolderName, TextBox::new(if name == "start-invalid" { "" } else { "Tools" }));
                }
                _ => {}
            }
            What::Start
        }
        "start" | "start-dock" => {
            if let Some(id) = crate::views::start::pinned(st).last() {
                st.cfg.look.folders.insert(id.clone(), "Tools".into());
            }
            What::Start
        }
        "search-hidden-pin" | "search-revealed-pin" => {
            let id = "Notes".to_string();
            st.taskbar_pins.push(id.clone());
            st.cfg.bar.hidden_apps.push(id.clone());
            st.drafts.insert(Field::Search, TextBox::new("notes"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "notes");
            st.selected = 0;
            if name == "search-revealed-pin" {
                let was = st.cfg.bar.clone();
                st.cfg.bar.pin_app(id, st.taskbar_pins.clone());
                crate::search::refresh_pin_actions(st, &was);
            }
            What::Start
        }
        "search-last" => {
            st.drafts.insert(Field::Search, TextBox::new("e"));
            st.field = Some(Field::Search);
            st.results = st.apps.iter().take(7).map(|a| crate::search::app_hit(st, &a.id, 0)).collect();
            st.selected = st.results.len() - 1;
            What::Start
        }
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "code" => What::Code,
        "update-offline" | "update-missing" | "update-checking" => {
            st.update = Update::default();
            st.update.stage = match name {
                "update-offline" => Stage::Failed("Could not reach GitHub. Check your connection and try again.".into()),
                "update-checking" => Stage::Looking,
                _ => Stage::Rest,
            };
            What::Update
        }
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(crate::update::MISMATCH.into()),
                _ => {}
            }
            What::Update
        }
        "github-empty" => {
            st.cfg.feeds.github.clear();
            What::Widget(Island::Github)
        }
        "clips-disabled" | "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name == "clips-disabled" { st.cfg.feeds.clipboard = false; }
            if name.ends_with("empty") || name == "clips-disabled" {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        "windows" => What::Windows("Notes".into()),
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "settings-edit" => {
            st.cfg.bar.locked = false;
            What::Settings(Page::General)
        }
        "settings-quit" => What::Menu(Menu::SettingsPrompt(SettingsCommand::Quit, false)),
        "settings-reload" => What::Menu(Menu::SettingsPrompt(SettingsCommand::Reload, false)),
        "settings-retry" => What::Menu(Menu::SettingsPrompt(SettingsCommand::Reload, true)),
        "settings-save-error" => What::Menu(Menu::SettingsPrompt(SettingsCommand::Quit, true)),
        "settings-pages" => What::Menu(Menu::SettingsPages(Page::Tray)),
        "settings-background" => What::Settings(Page::Tray),
        "quick-unplugged" | "quick-unknown" | "quick-offline" | "quick-wired" | "quick-both"
        | "quick-radio-unknown" | "quick-radio-off" | "quick-local" | "quick-no-signal" | "quick-other" | "quick-both-wired"
        | "status-wired" | "status-both" | "status-unknown" | "status-offline" | "status-local"
        | "status-other" | "status-no-signal" | "tip-local" | "tip-offline" | "tip-unknown" | "tip-both" => {
            use os::net::{Access, Route};
            let (_, case) = name.split_once('-').unwrap();
            st.net.ethernet = matches!(case, "wired" | "both" | "local" | "both-wired" | "radio-unknown" | "radio-off");
            st.net.ethernet_present = st.net.ethernet || case == "unplugged";
            st.net.wifi_present = case != "wired";
            st.net.wifi = (st.net.wifi_present && case != "radio-unknown").then_some(case != "radio-off");
            st.net.wireless = matches!(case, "both" | "unplugged" | "no-signal" | "both-wired");
            st.net.access = match case {
                "offline" => Access::Offline,
                "unknown" => Access::Unknown,
                "local" => Access::Local,
                "other" => Access::Internet(Route::Other),
                "wired" | "both-wired" | "radio-unknown" | "radio-off" => Access::Internet(Route::Ethernet),
                _ => Access::Internet(Route::Wifi),
            };
            if case != "both" && case != "unplugged" && case != "both-wired" {
                st.net.bars = None;
                st.net.wifi_name.clear();
            }
            st.net.name.clear();
            if name.starts_with("tip-") { What::Tip(views::bar::status_detail(st)) }
            else if name.starts_with("status-") { What::Island(Island::Status) }
            else { What::Quick(Quick::Main) }
        }
        "quick-hidden" => {
            st.cfg.look.wide.clear();
            What::Quick(Quick::Main)
        }
        "quick-display" => {
            st.cfg.look.hide_brightness = false;
            What::Quick(Quick::Main)
        }
        "quick-desktop" => {
            st.battery = None;
            st.sound.devices.clear();
            st.sound.device.clear();
            st.in_use.microphone.push("Studio.exe".into());
            st.net.name = "Studio network with a very long name".into();
            What::Quick(Quick::Main)
        }
        "more-apps" => {
            st.tasks = (1..=43).map(|i| Task { id: format!("App {i}"), pinned: true, windows: vec![] }).collect();
            What::Widget(Island::Apps)
        }
        "calendar-long" | "calendar-year" => {
            st.month = true;
            st.day = if name == "calendar-year" { Date::new(2026, 12, 31) } else { Date::new(2027, 1, 14) };
            if name == "calendar-year" { st.agenda_offset = 1; }
            st.now = st.day.at(480);
            st.own.clear();
            st.events = vec![
                Event { title: "Exhibition".into(), place: "Gallery".into(), start: st.day.at(0), end: st.day.add(1).at(0), all_day: true },
                Event { title: "Workshop".into(), place: "Annex, room 123".into(), start: st.day.at(600), end: st.day.add(1).at(660), all_day: false },
            ];
            What::Quick(Quick::Calendar)
        }
        "calendar-jan" | "calendar-feb" | "calendar-may" | "calendar-region" | "calendar-confirmed" | "calendar-scroll" | "calendar-week" | "calendar-gap" => {
            st.month = name != "calendar-week";
            st.cfg.general.week_starts_monday = name != "calendar-region";
            st.now = Date::new(2027, 1, 14).at(720);
            st.day = match name {
                "calendar-feb" => Date::new(2027, 2, 8),
                "calendar-may" => Date::new(2027, 5, 6),
                "calendar-region" => Date::new(2027, 9, 27),
                "calendar-confirmed" => Date::new(2026, 5, 27),
                "calendar-gap" => Date::new(2029, 1, 1),
                "calendar-scroll" => {
                    st.agenda_offset = 3;
                    Date::new(2026, 5, 14)
                }
                _ => Date::new(2027, 1, 1),
            };
            What::Quick(Quick::Calendar)
        }
        "lite-clock" => {
            st.month = true;
            What::Quick(Quick::Calendar)
        }
        "lite-controls" => {
            st.cfg.look.auto_tray = true;
            What::Settings(Page::Desktop)
        }
        "lite-mixer" => {
            st.audio_pane = Some(AudioPane::Mixer);
            What::Quick(Quick::Main)
        }
        "tray-direct" | "lite-tray" | "tray-many" | "tray-dual" | "tray-focus" | "tray-mixer" | "tray-output" | "lite-bar" | "tray-quick" | "tray-pins" | "tray-bar" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", "Explorer"),
                (r"C:\Windows\System32\notepad.exe", "Notepad"),
                (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
                (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
            ] {
                let Some(p) = crate::icons::load(id, None) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.hwnd = -(i as isize) - 1;
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    st.cfg.bar.toggle_tray_pin(id);
                }
            }
            if matches!(name, "tray-direct" | "lite-tray" | "tray-many" | "tray-dual" | "tray-focus" | "tray-mixer" | "tray-output") && !st.tray.is_empty() {
                st.cfg.bar.tray_pins.clear();
                st.cfg.look.auto_tray = false;
                let count = st.tray.len();
                st.net.access = os::net::Access::Internet(os::net::Route::Ethernet);
                st.net.ethernet = true;
                st.net.ethernet_present = true;
                st.net.wireless = false;
                st.cfg.look.hide_background = true;
                st.battery = None;
                if name == "tray-mixer" { st.audio_pane = Some(AudioPane::Mixer); }
                if name == "tray-output" { st.audio_pane = Some(AudioPane::Outputs); }
                if name == "tray-focus" { st.focused_tray = Some(2); }
                if name == "tray-dual" {
                    st.audio_pane = Some(AudioPane::Mixer);
                    st.sound.sessions = st.sound.sessions.iter().cycle().take(16).cloned().collect();
                }
                let total = if matches!(name, "tray-many" | "tray-dual") { 47 } else { 24 };
                for n in count..total {
                    let mut t = st.tray[n % count].clone();
                    t.hwnd = -(n as isize) - 1;
                    t.pin_key = format!("example{n}");
                    let p = t.image.as_ref().unwrap();
                    st.icons.borrow_mut().insert(format!("tray:{n}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                    st.tray.push(t);
                }
            }
            match name {
                "tray-direct" => return Some(vec![What::Quick(Quick::Background), What::Island(Island::Apps)]),
                "lite-bar" => {
                    st.cfg.bar.order = vec![Island::Memory, Island::Cpu, Island::Network, Island::Apps, Island::Ai, Island::Tray, Island::Status];
                    st.cfg.look.codex_activity = false;
                    st.activity = 1;
                    st.accounts.clear();
                    st.tasks.retain(|t| t.id == "Microsoft.Windows.Explorer");
                    for id in [r"C:\Windows\System32\notepad.exe", r"C:\Windows\System32\Taskmgr.exe", r"C:\Windows\System32\mstsc.exe"] {
                        st.tasks.push(Task { id: id.into(), windows: vec![], pinned: true })
                    }
                    return Some(vec![]);
                }
                "tray-bar" => {
                    st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github | Island::Ai));
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                _ => What::Quick(Quick::Main),
            }
        }
        "wifi" | "wifi-refreshing" | "wifi-failed" | "wifi-password-failed" => {
            if name.ends_with("-failed") { st.wifi_ask = None; }
            if name == "wifi-password-failed" {
                st.net.networks[2].known = true;
                st.net.failed = st.net.network("Library", false).map(|target| (target, true));
            } else if name == "wifi-failed" {
                st.net.failed = st.net.network("Harbour Guest", false).map(|target| (target, false));
            }
            st.net.scanning = name == "wifi-refreshing";
            What::Quick(Quick::Wifi)
        }
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "mixer-long" => {
            st.audio_pane = Some(AudioPane::Mixer);
            st.sound.sessions = st.sound.sessions.iter().cycle().take(16).cloned().collect();
            What::Quick(Quick::Main)
        }
        "mixer" | "mixer-empty" => {
            st.audio_pane = Some(AudioPane::Mixer);
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "sound" => {
            st.audio_pane = Some(AudioPane::Outputs);
            What::Quick(Quick::Main)
        }
        "weather" => What::Weather,
        "menu-hidden-pin" | "menu-revealed-pin" => {
            st.taskbar_pins.push("Notes".into());
            st.cfg.bar.hidden_apps.push("Notes".into());
            if name == "menu-revealed-pin" {
                st.cfg.bar.pin_app("Notes".into(), st.taskbar_pins.clone());
            }
            What::Menu(Menu::StartApp("Notes".into()))
        }
        "menu-browser" => What::Menu(Menu::App(r"C:\Demo\Firefox.exe".into())),
        "menu-steam" | "menu-steam-start" | "menu-steam-edit" | "menu-actions-edit" | "menu-taskbar-edit" => {
            st.apps[6].name = "Steam".into();
            st.apps[6].target = r"C:\Demo\Steam.exe".into();
            st.apps[6].steam_client = true;
            st.cfg.bar.locked = !name.ends_with("-edit");
            What::Menu(match name {
                "menu-steam-start" => Menu::StartApp("Notes".into()),
                "menu-taskbar-edit" => Menu::AppEdits(Box::new(Menu::AppActions(Box::new(Menu::App("Notes".into()))))),
                "menu-actions-edit" => Menu::AppActions(Box::new(Menu::App("Notes".into()))),
                _ => Menu::App("Notes".into()),
            })
        }
        "menu-excel" | "menu-files" | "menu-more-files" | "menu-duplicates" | "menu-legacy" | "menu-loading" | "menu-ready" => {
            let id = "Notes".to_string();
            st.apps[6].name = "Excel".into();
            st.apps[6].target = r"C:\Office\Excel.exe".into();
            st.cfg.search.app_files.insert(id.clone(), vec![r"C:\Demo\Monthly budget.xlsx".into()]);
            use smooth_platform::apps::Destination;
            st.destinations = vec![Destination::local(r"C:\Demo\Revenue plan.xlsx").unwrap(),
                Destination::cloud("https://sample.sharepoint.com/Demo/Forecast.xlsx").unwrap()];
            for label in ["Inventory", "Orders", "Expenses", "Revenue", "Planning", "Staffing", "Accounts", "Equipment", "Supplies"] {
                st.destinations.push(Destination::local(&format!(r"C:\Demo\{label}.xlsx")).unwrap());
            }
            for (i, doc) in st.destinations.iter_mut().enumerate() {
                use smooth_platform::apps::Origin;
                *doc = doc.clone().from_list(if i == 2 { Origin::Both } else if i < 3 { Origin::Recent } else { Origin::Frequent });
            }
            match name {
                "menu-loading" => {
                    st.destinations.clear();
                    st.loading_files = true;
                }
                "menu-ready" => st.defer_destinations = true,
                "menu-duplicates" | "menu-legacy" => {
                    st.destinations = vec![
                        Destination::local(r"C:\Demo\Sales\Plan.xlsx").unwrap(),
                        Destination::local(r"C:\Demo\Finance\Plan.xlsx").unwrap(),
                        Destination::cloud("https://sample.sharepoint.com/One/Plan.xlsx").unwrap(),
                        Destination::cloud("https://sample.sharepoint.com/Two/Plan.xlsx").unwrap(),
                    ];
                    if name == "menu-legacy" {
                        st.cfg.search.app_files.get_mut(&id).unwrap().push("unsupported".into());
                    }
                }
                _ => {}
            }
            let root = Menu::App(id);
            What::Menu(match name {
                "menu-excel" | "menu-legacy" | "menu-loading" | "menu-ready" => root,
                _ => Menu::AppFiles(Box::new(root), usize::from(name == "menu-more-files")),
            })
        }
        "menu-powershell" => What::Menu(Menu::StartApp(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe".into())),
        "menu-retry" | "menu-changed" => {
            use smooth_platform::wins::ScopeError;
            let request = Menu::Process("Notes".into(), Box::new(Menu::App("Notes".into())), vec![(1, 42, 1)]);
            let reason = if name == "menu-retry" { ScopeError::Desktop } else { ScopeError::Changed };
            What::Menu(Menu::ProcessUnavailable(Box::new(request), reason))
        }
        "menu-process" | "menu-end" => {
            let scope = if name == "menu-end" { vec![(1, 42, 1), (2, 43, 1)] } else { vec![(1, 42, 1), (2, 42, 2), (3, 42, 2)] };
            What::Menu(Menu::Process("Notes".into(), Box::new(Menu::App("Notes".into())), scope))
        }
        "menu-explorer" => What::Menu(Menu::ConfirmExplorer(Island::Apps)),
        "menu" => What::Menu(Menu::App("Notes".into())),
        "windows-tools" => What::Menu(Menu::WindowsTools),
        "management" => What::Menu(Menu::Management),
        "system-tools" | "system-tools-edit" => {
            st.cfg.bar.locked = name == "system-tools";
            What::Menu(Menu::SystemTools)
        }
        "menu-tray-locked" => What::Menu(Menu::Tray(Some(42), "Notes".into())),
        "menu-quick" | "menu-quick-edit" => {
            st.cfg.bar.locked = name == "menu-quick";
            What::Menu(Menu::QuickSettings)
        }
        "locked-bar" => What::Menu(Menu::SystemTools),
        "edit-bar" | "edit-style" | "edit-behaviour" | "edit-features" | "edit-system" => {
            st.cfg.bar.locked = false;
            What::Menu(match name {
                "edit-style" => Menu::Branch(Island::Network, Section::Appearance),
                "edit-behaviour" => Menu::Branch(Island::Apps, Section::Functionality),
                "edit-features" => Menu::Branch(Island::Apps, Section::Features),
                "edit-system" => Menu::Branch(Island::Apps, Section::System),
                _ => Menu::EditBar(Island::Apps),
            })
        }
        "layout-start" => What::Menu(Menu::Layout),
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-language" => What::Menu(Menu::Language),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }].into_iter().chain((name == "start-dock").then_some(What::Island(Island::Apps))).collect())
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st.pal, &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("Check for published versions in About and updates. You choose when to update and restart."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1, own.2 + 1) } else { own };
    let release = Release { version, notes, url: String::new(), api: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

fn glass(p: &mut Painter, st: &State, r: Rect, radius: f32) {
    for i in (1..=14).rev() {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(if st.pal.dark { 0.018 } else { 0.007 }));
    }
    p.fill_gradient(r, radius, &[(0.0, st.pal.tint.0), (1.0, st.pal.tint.1)], false);
    p.stroke(r, radius, 1.0, st.pal.rim);
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx);
        views::draw(&mut ui, w);
        out = ui.out;
        // The static painter has no live focus layer. Mirror the detached
        // menu's initial recovery frame, checked separately above.
        if let What::Menu(m @ Menu::ProcessUnavailable(..)) = w {
            let focus = views::menu::FileFocus::transition(m, m).unwrap();
            if let Some(s) = out.spots.iter().find(|s| focus.matches(&s.act)) {
                p.stroke(s.r.inset(1., 1.), s.glow.unwrap_or(10.), 2., st.pal.text);
            }
        }
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &st.pal, &s.draw, s.r);
        }
        if let Some((r, c)) = out.wave {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            p.inner(rect(r.x, r.y, r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.out;
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
            if views::persistent_scrollbar(w) && h > r.h {
                p.fill(rect(r.right() - 4., r.y, 3., (r.h * r.h / h).max(24.)), 1.5, st.pal.faint);
            }
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32, compact: bool, short: bool) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    if compact || short { ctx.w = 800.; ctx.h = if short { 350. } else { 450. }; }
    let direct = matches!(list, [What::Quick(Quick::Background), What::Island(Island::Apps)]);
    let dock = matches!(list, [What::Start, What::Island(Island::Apps)]);
    let banner = matches!(list, [What::Quick(_), What::Banner(..)]);
    let (w, h) = match list.first() {
        Some(x) if banner => {
            let (w, h) = views::size(st, sh, ctx, x);
            (w.max(crate::banners::WIDTH) + 80., h + if short { 138. } else if matches!(x, What::Quick(Quick::Wifi)) { 320. } else { 212. })
        }
        _ if direct => {
            ctx.w = if compact || short { 480. } else { 1100. };
            ctx.h = if short { 300. } else { 370. };
            (ctx.w, ctx.h)
        }
        _ if dock => {
            if !compact {
                ctx.w = 1366.;
                ctx.h = 768.;
            }
            (ctx.w, ctx.h)
        }
        None => (1920.0, 130.0),
        Some(x) => {
            let mut s = views::size(st, sh, ctx, x);
            if *x == What::Start && (compact || short) {
                let r = layout::start(st, ctx, rect(0., 0., 0., 0.), s);
                s = (r.w, r.h);
            }
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first() {
            _ if list.is_empty() || dock || direct => {
                let all = layout::islands(st, sh, &mut ctx, None);
                let start = dock.then(|| layout::start(st, ctx, rect(0., 0., 0., 0.), views::size(st, sh, ctx, &What::Start)));
                for (i, r) in all {
                    let r = r.offset(0.0, if st.cfg.bar.edge == smooth_core::config::Edge::Top { 0. } else { h - ctx.h });
                    let what = What::Island(i);
                    if i == Island::Apps {
                        let pal = crate::surface::finish(st, &what);
                        let radius = crate::surface::corners(st, &what, r.h);
                        p.fill_gradient(r, radius, &[(0., pal.tint.0), (1., pal.tint.1)], false);
                        if start.is_none() { p.stroke(r, radius, 1., pal.rim); }
                        if let Some(menu) = start {
                            views::dock::Join::new(st, ctx, r, menu).paint(p);
                        }
                    } else {
                        glass(p, st, r, views::radius(&what, r.h));
                    }
                    let out = view(p, st, ctx, &what, r);
                    if i == Island::Apps && !dock {
                        let mut button = None;
                        p.inner(r, |p| {
                            let mut ui = Ui::new(p, st, ctx);
                            ui.out = out;
                            views::bar::tray_tab(&mut ui);
                            button = ui.out.spots.last().filter(|s| matches!(s.act, Act::Toggle(What::Quick(Quick::Background))))
                                .map(|s| s.r.offset(r.x, r.y));
                        });
                        if direct {
                            let popup = layout::background(st, ctx, button.unwrap(), views::size(st, sh, ctx, &list[0]));
                            glass(p, st, popup, views::radius(&list[0], popup.h));
                            view(p, st, ctx, &list[0], popup);
                        }
                    }
                }
                if let Some(r) = start {
                    let pal = crate::surface::finish(st, &What::Start);
                    p.fill_gradient(r, views::radius(&What::Start, r.h), &[(0., pal.tint.0), (1., pal.tint.1)], false);
                    view(p, st, ctx, &What::Start, r);
                }
            }
            Some(x) if banner => {
                let (pw, ph) = views::size(st, sh, ctx, x);
                let r = rect(w - 40. - pw, h - 40. - ph, pw, ph);
                glass(p, st, r, views::radius(x, ph));
                view(p, st, ctx, x, r);
                let slots = crate::banners::slots(rect(28., 0., w - 56., h), [r], st.notes.len());
                for (i, b) in slots.iter().enumerate() {
                    let what = What::Banner(st.notes[i].id, if i == 0 { st.notes.len() - slots.len() } else { 0 }, b.h < crate::banners::HEIGHT);
                    glass(p, st, *b, views::radius(&what, b.h));
                    view(p, st, ctx, &what, *b);
                }
            }
            None => unreachable!(),
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, st, r, views::radius(x, r.h));
                view(p, st, ctx, x, r);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Disk, Island::ShowDesktop];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, language: "en", accent: None });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    // Give each sample app its own fictional process, shared by its windows only.
    for (index, t) in st.tasks.iter().enumerate() {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1001 + index as u32, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        sources: 2,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery };
    st.net = os::net::Net {
        access: os::net::Access::Internet(os::net::Route::Wifi),
        name: "Lighthouse".into(),
        wireless: true,
        ethernet: false,
        ethernet_present: false,
        links_known: true,
        wifi_name: "Lighthouse".into(),
        bars: Some(3),
        wifi: Some(true),
        wifi_present: true,
        wifi_adapter: Some(windows::core::GUID::from_u128(1)),
        scanning: false,
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: None,
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
    };
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    st.stats = os::stats::Stats { cpu: 0.41, mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953, 0.23), disk('D', "Games", 120, 1862, 0.04)], down: 1.4e6, up: 9.2e4 };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    if let Some(last) = st.cpu.back_mut() {
        *last = st.stats.cpu;
    }
    if let Some(last) = st.traffic.back_mut() {
        *last = (st.stats.down as f32, st.stats.up as f32);
    }
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20 })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        link: None,
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30) }];
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { t3: Some(2), claude: true, ..Default::default() };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("Plan.pdf".into(), r"C:\Demo\Plan.pdf".into()), ("Notes.txt".into(), r"C:\Demo\Notes.txt".into())];
    // Keep sample renders independent of the desktop and personal wallpaper folders.
    st.wallpapers = wall.into_iter().map(str::to_owned).collect();
    st.towns = vec![];
    st
}
