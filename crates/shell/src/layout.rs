//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

#[cfg(test)]
pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub fn strip(st: &State) -> f32 {
    bar::PILL_H.max(bar::height(st)) + MARGIN * 2.0 - 4.0
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let gap = st.cfg.look.gap.clamp(2, 18) as f32;
    let order = &st.cfg.bar.order;
    let mut visible: Vec<_> = order.iter().copied().filter(|i| *i != Island::Tray && (*i != Island::Pill || !st.cfg.look.hide_pill)).collect();
    if let Some(host) = visible.iter().copied().find(|i| bar::strip(st, *i)) {
        visible.retain(|i| *i == host || !bar::strip(st, *i));
    }
    if st.cfg.look.zones {
        visible.sort_by_key(|i| if *i == Island::ShowDesktop { 3 } else { st.cfg.look.zone(*i) });
    }
    let order = &visible;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // The apps take what the others leave.
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len();
    let step = bar::slot(st);
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + gap).sum();
        let (least, room) = (10.0 + step, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, step, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own. The rest stays in the middle.
    let corner = items.pop_if(|i| i.kind == Island::ShowDesktop).map(|i| Placed { kind: i.kind, x: (ctx.w - MARGIN - i.w).floor(), w: i.w });
    let mut placed = row(&items, ctx.w, gap);
    let corner = corner.filter(|c| {
        let room = placed.last().is_none_or(|p| p.x + p.w + gap <= c.x);
        if !room {
            items.push(Item { kind: c.kind, w: c.w });
            placed = row(&items, ctx.w, gap);
        }
        room
    });
    if st.cfg.look.zones {
        let mut widths = [0f32; 3];
        for p in &placed {
            widths[st.cfg.look.zone(p.kind) as usize] += p.w + gap;
        }
        let end = corner.as_ref().map_or(ctx.w - MARGIN, |c| c.x - gap);
        let left = MARGIN + widths[0];
        let right = end - widths[2];
        if left + widths[1] - gap <= right {
            let mut x = [MARGIN, ((ctx.w - widths[1] + gap) * 0.5).clamp(left, (right - widths[1] + gap).max(left)), right + gap];
            for p in &mut placed {
                let pos = &mut x[st.cfg.look.zone(p.kind) as usize];
                p.x = *pos;
                *pos += p.w + gap;
            }
        }
    }
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, gap, MARGIN);
    }
    // Like everything next to a panel, it leaves when there is no room for both.
    placed.extend(corner.filter(|c| placed.last().is_none_or(|p| p.x + p.w + gap <= c.x)));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let depth = bar::PILL_H.max(bar::height(st));
    let line = if bottom { ctx.h - MARGIN - depth / 2.0 } else { MARGIN + depth / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::height(st) };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => rest,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let button_depth = if from.h > 0. && from.y >= 0. && from.bottom() <= ctx.h {
        if st.cfg.bar.edge == Edge::Bottom {
            ctx.h - from.y
        } else {
            from.bottom()
        }
    } else {
        0.
    };
    let inset = (MARGIN + bar::pill_height(st).max(bar::height(st))).max(if button_depth < ctx.h * 0.25 { button_depth } else { 0. }) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A hover preview must leave the entire raised button reachable. Only move
/// panels whose horizontal span crosses the tab. Cap height on short displays.
pub fn clear_tab(st: &State, ctx: Ctx, mut r: Rect, tab: Option<Rect>) -> Rect {
    let Some(t) = tab.filter(|t| t.x < r.right() && r.x < t.right()) else { return r };
    if st.cfg.bar.edge == Edge::Bottom {
        let limit = t.y - 6.;
        r.h = r.h.min((limit - MARGIN).max(1.));
        r.y = r.y.min(limit - r.h).max(MARGIN);
    } else {
        r.y = r.y.max(t.bottom() + 6.);
        r.h = r.h.min((ctx.h - MARGIN - r.y).max(1.));
    }
    r
}

/// The raised tray button can be deeper than a quarter of a short screen.
pub fn background(st: &State, ctx: Ctx, button: Rect, size: (f32, f32)) -> Rect {
    above(st, ctx, button, size, 10.)
}

/// Centre the panel on this monitor, independently of the button used as its animation origin.
pub fn start(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let mut r = popover(st, ctx, from, size);
    r.x = (ctx.w - r.w) * 0.5;
    r
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - MARGIN - bar::PILL_H.max(bar::height(st));
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(ctx.h - bottom - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let depth = strip(st);
    if if bottom { y > ctx.h - depth } else { y < depth } {
        return above(st, ctx, rect(x, if bottom { ctx.h - depth } else { depth }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// Keep confirmation away from the invoking button, even on a double click.
pub fn settings_prompt(work: Rect, button: Rect, size: (f32, f32)) -> Rect {
    let w = size.0.min(work.w);
    let h = size.1.min(work.h);
    let x = button.x.clamp(work.x, (work.right() - w).max(work.x));
    let y = (button.y - h - 6.).clamp(work.y, (work.bottom() - h).max(work.y));
    rect(x, y, w, h)
}

pub fn settings(ctx: Ctx, size: (f32, f32), work: Rect, position: Option<(f32, f32)>) -> Rect {
    let w = size.0.min(work.w).max(1.);
    let h = size.1.min(work.h).max(1.);
    let center = middle(ctx, (w, h));
    let (x, y) = position.unwrap_or((center.x, center.y));
    rect(x.clamp(work.x, (work.right() - w).max(work.x)), y.clamp(work.y, (work.bottom() - h).max(work.y)), w, h)
}

pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    #[test]
    fn background_tab_clears_the_app_and_popup_on_both_edges() {
        let sh = shared();
        for (w, h) in [(380., 270.), (480., 300.), (1366., 768.)] {
            let (mut ctx, mut st) = screen(w, h);
            st.cfg.bar.order = vec![Island::Apps];
            st.tasks = (0..12).map(|id| smooth_core::tasks::Task { id: id.to_string(), pinned: true, windows: vec![] }).collect();
            for top in [true, false] {
                st.cfg.bar.edge = if top { Edge::Top } else { Edge::Bottom };
                for compact in [true, false] {
                    st.cfg.look.compact_bar = compact;
                    let dock = islands(&st, &sh, &mut ctx, None).into_iter().find(|p| p.0 == Island::Apps).unwrap().1;
                    assert!(ctx.apps > 0);
                    let step = bar::slot(&st);
                    let app = rect(5. + ctx.apps as f32 * step, 0., step, dock.h);
                    let tab = bar::tray_button(app, dock.h, top).offset(dock.x, dock.y);
                    assert_eq!(tab.cx(), app.cx() + dock.x);
                    assert!(tab.x >= dock.x && tab.right() <= dock.right());
                    for magnify in [false, true] {
                        st.cfg.bar.magnify = magnify;
                        let anchor = app.offset(dock.x, dock.y);
                        let size = (256., 196.);
                        for r in [popover(&st, ctx, anchor, size), above(&st, ctx, anchor, size, 10.)] {
                            let preview = clear_tab(&st, ctx, r, Some(tab));
                            assert!(preview.y >= MARGIN && preview.bottom() <= h - MARGIN);
                            assert!(if top { preview.y > tab.bottom() } else { preview.bottom() < tab.y });
                            assert_eq!(clear_tab(&st, ctx, r, None), r);
                            assert_eq!(clear_tab(&st, ctx, r, Some(tab.offset(w, 0.))), r);
                        }
                    }
                    let popup = background(&st, ctx, tab, (348., 160.));
                    assert!(popup.x >= MARGIN && popup.right() <= w - MARGIN);
                    assert!(popup.y >= MARGIN && popup.bottom() <= h - MARGIN);
                    if top {
                        assert!(dock.bottom() <= tab.y && tab.bottom() < popup.y);
                    } else {
                        assert!(popup.bottom() < tab.y && tab.bottom() <= dock.y);
                    }
                }
            }
        }
    }

    #[test]
    fn settings_fit_the_work_area_after_scale_or_monitor_changes() {
        for (w, h) in [(1920., 1080.), (800., 350.), (1280. / 1.5, 720. / 1.5)] {
            let (ctx, _) = screen(w, h);
            for top in [0., 62.] {
                let work = rect(18., top, w - 24., h - 62.);
                for pos in [None, Some((-2500., 300.)), Some((3840., 2140.))] {
                    let r = settings(ctx, (932., 646.), work, pos);
                    assert!(r.x >= work.x && r.y >= work.y);
                    assert!(r.right() <= work.right() + 0.01 && r.bottom() <= work.bottom() + 0.01);
                    assert!(r.w >= 740. && r.h >= 260.);
                    let button = rect(r.x + 12., r.bottom() - 42., 148., 34.);
                    let prompt = settings_prompt(work, button, (375., 129.));
                    assert!(prompt.bottom() < button.y && prompt.y >= work.y && prompt.right() <= work.right() + 0.01);
                }
            }
        }
    }

    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn split_dock_keeps_pins_stable_and_joins_the_correct_display() {
        use smooth_core::{
            config::{Dock, StartJoin},
            tasks::Task,
        };
        let sh = shared();
        let (mut ctx, mut st) = screen(1366., 768.);
        st.cfg.bar.order = vec![Island::Apps];
        st.tasks = (0..12).map(|id| Task { id: id.to_string(), pinned: id % 4 == 1, windows: vec![id + 1] }).collect();
        st.tasks[1].windows.clear();
        let ids = |st: &State| st.tasks_on(ctx.monitor).into_iter().map(|t| t.id).collect::<Vec<_>>();
        let before = ids(&st);
        assert_eq!(&before[..3], ["1", "5", "9"]);
        st.tasks[1].windows.push(42);
        assert_eq!(ids(&st), before);
        assert_eq!(before.len(), st.tasks.len());
        for width in [380., 800., 1366., 1920.] {
            ctx.w = width;
            for compact in [true, false] {
                st.cfg.look.compact_bar = compact;
                for edge in [Edge::Bottom, Edge::Top] {
                    st.cfg.bar.edge = edge;
                    let bar = islands(&st, &sh, &mut ctx, None)[0].1;
                    assert_eq!(bar::divider(&st, &st.tasks_on(ctx.monitor)[..ctx.apps]), Some(3));
                    assert_eq!(bar.w, 10. + bar::slot(&st) * (1 + ctx.apps + usize::from(ctx.apps < st.tasks.len())) as f32);
                    assert_eq!(bar.h, if compact { 40. } else { 50. });
                    assert_eq!(strip(&st), if compact { 58. } else { 62. });
                    assert!(strip(&st) >= MARGIN + bar::PILL_H);
                    assert!(bar.x >= MARGIN && bar.right() <= width - MARGIN);
                    assert_eq!(ctx.apps < 12, width == 380.);
                    let menu = start(&st, ctx, bar, (640., 680.));
                    assert_eq!(menu.cx(), width / 2.);
                    for &join in StartJoin::ALL {
                        st.cfg.look.start_join = join;
                        let tab = crate::views::dock::Join::new(&st, ctx, bar, menu);
                        assert_eq!(tab.pivot, (bar.x + 5. + bar::slot(&st) / 2., bar.cy()));
                        assert!(tab.lip.0 >= menu.x && tab.lip.1 <= menu.right());
                        assert_eq!(tab.foot.1 == bar.right(), join == StartJoin::Full);
                        assert_eq!(tab.lip.2 < tab.foot.2, edge == Edge::Bottom);
                        for k in [1., 1.25, 1.5, 2.] {
                            let mut rows = vec![];
                            tab.input_rows(k, &mut rows);
                            assert!(!rows.is_empty());
                            assert!(rows.windows(2).all(|pair| pair[0].3 == pair[1].1));
                            let foot = if edge == Edge::Bottom { rows.last() } else { rows.first() }.unwrap();
                            // The last raster row samples the curve half a pixel before its endpoint.
                            for (actual, end) in [(foot.0, tab.foot.0), (foot.2, tab.foot.1)] {
                                assert!((actual - (end * k).round() as i32).abs() <= 1);
                            }
                            assert!(rows.iter().all(|&(l, t, r, b, _)| l < r && t < b));
                        }
                    }
                }
            }
        }
        let sorted = st.tasks_on(ctx.monitor);
        for one_group in [&sorted[..0], &sorted[..3], &sorted[3..]] {
            assert_eq!(bar::divider(&st, one_group), None);
        }
        for dock in [Dock::Quiet, Dock::Balanced] {
            st.cfg.look.dock = dock;
            assert!(bar::divider(&st, &sorted).is_none());
            assert_eq!(st.tasks_on(ctx.monitor), st.tasks);
        }
    }

    #[test]
    fn shared_strip_preserves_order_and_unlock_restores_individual_widgets() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920., 1080.);
        let order = vec![Island::Network, Island::Cpu, Island::Apps, Island::Pill, Island::Memory, Island::Ai, Island::Disk, Island::Status];
        st.cfg.bar.order = order.clone();
        let metrics = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).into_iter().map(|(i, _)| i).filter(|i| bar::metric(*i)).collect::<Vec<_>>();
        let separate = metrics(&st, &mut ctx);
        assert_eq!(separate.len(), 5);
        st.cfg.look.shared_strip = true;
        assert_eq!(metrics(&st, &mut ctx), [Island::Network]);
        st.cfg.bar.locked = false;
        assert_eq!(metrics(&st, &mut ctx), separate);
        assert_eq!(st.cfg.bar.order, order);
    }

    #[test]
    fn legacy_tray_preferences_do_not_reserve_dock_space() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920., 1080.);
        st.cfg.look.hide_pill = true;
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("mail");
        st.cfg.look.auto_tray = true;
        st.cfg.look.tray_limit = 255;
        st.cfg.look.notify_pins.push("mail".into());
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "mail".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray = vec![icon; 30];
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        assert!(original.iter().all(|(i, _)| !matches!(i, Island::Tray | Island::Pill)));
        assert!(original.iter().any(|(i, _)| *i == Island::Apps));
    }
    #[test]
    fn full_height_panels_leave_the_bar_clear() {
        let (ctx, mut st) = screen(1280., 720.);
        st.cfg.look.hide_pill = true;
        for x in [8., 610., 1210.] {
            for edge in [Edge::Top, Edge::Bottom] {
                st.cfg.bar.edge = edge;
                let r = popover(&st, ctx, rect(x, if edge == Edge::Top { 8. } else { 668. }, 42., 44.), (600., 900.));
                assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN);
                if edge == Edge::Top {
                    assert!(r.y >= 62.)
                } else {
                    assert!(r.bottom() <= 658.)
                }
            }
        }
    }
    #[test]
    fn zones_fit() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920., 1080.);
        st.cfg.look.zones = true;
        st.cfg.look.hide_pill = true;
        st.cfg.bar.order = vec![Island::Status, Island::Pill, Island::Apps, Island::Memory];
        for width in [1920., 1280., 880., 720.] {
            ctx.w = width;
            let v = islands(&st, &sh, &mut ctx, None);
            assert_eq!(v[0].0, Island::Memory);
            assert_eq!(v[0].1.x, MARGIN);
            assert_eq!(v.last().unwrap().1.right(), width - MARGIN);
            assert!(v.windows(2).all(|p| p[0].1.right() <= p[1].1.x));
        }
    }
    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let menu = start(&st, ctx, *from, size);
                        assert_eq!(menu.cx(), w / 2.);
                        let r = popover(&st, ctx, *from, size);
                        assert_eq!((menu.y, menu.h), (r.y, r.h));
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::H - 10.0);
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Anywhere else, and without room to stand apart, it is one of the row.
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
