//! Geometry shared by the off-screen renderer and the native compositor.
use crate::{state::State, ui::Ctx};
use smooth_compose::Painter;
use smooth_core::{
    color::{rgb, Color},
    config::{Edge, StartJoin},
    rect, Rect,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Join {
    pub area: Rect,
    pill: Rect,
    pub pivot: (f32, f32),
    pub lip: (f32, f32, f32),
    pub foot: (f32, f32, f32),
    pub color: Color,
    bend: f32,
}

pub fn tab_color(st: &State) -> Color {
    if st.cfg.look.glass == smooth_core::config::Glass::Solid {
        st.pal.solid
    } else if st.pal.dark {
        rgb(0x292e50)
    } else {
        rgb(0xe4e9fc)
    }
}

impl Join {
    pub fn new(st: &State, ctx: Ctx, dock: Rect, menu: Rect) -> Self {
        let bottom = st.cfg.bar.edge == Edge::Bottom;
        let x = dock.x + 5. + super::bar::slot(st) / 2.;
        let y = if bottom { menu.bottom() - 2. } else { menu.y + 2. };
        let end = dock.cy();
        let w = super::bar::halves(st, ctx, dock).map_or(dock.w, |pair| pair[0].w);
        let (width, flare, bend) = match st.cfg.look.start_join {
            StartJoin::Full => (w, 16., 0.35),
            StartJoin::Petals => (super::bar::slot(st) + 10., 13., 0.4),
            StartJoin::Swept => (super::bar::slot(st) + 10., 94., 0.12),
        };
        let a = dock.x;
        let b = a + width;
        // A left- or right-aligned dock can be outside the centred panel.
        // Keep the entire lip on the straight edge, even on a narrow monitor.
        let inset = 29_f32.min(menu.w * 0.15);
        let lo = menu.x + inset;
        let hi = menu.right() - inset;
        let min = width.min(hi - lo);
        let l = (a - 14.).clamp(lo, (hi - min).max(lo));
        let r = (b + flare).clamp((l + min).min(hi), hi);
        let left = a.min(l);
        let pill = rect(a, dock.y, width, dock.h);
        let area = rect(left, y.min(dock.y), b.max(r) - left, (end - y).abs() + dock.h / 2.);
        Self { area, pill, pivot: (x, end), lip: (l, r, y), foot: (a, b, end), bend, color: tab_color(st) }
    }

    /// Rasterise the same cubic sides as Painter::bridge at pixel centres.
    /// A bounding rectangle would also catch clicks beside the narrow neck.
    pub fn input_rows(&self, scale: f32, rows: &mut Vec<(i32, i32, i32, i32, i32)>) {
        let (l, r, y) = self.lip;
        let (a, b, end) = self.foot;
        for row in (y.min(end) * scale).round() as i32..(y.max(end) * scale).round() as i32 {
            let depth = ((row as f32 + 0.5) / scale - y) / (end - y);
            let (mut lo, mut hi) = (0., 1.);
            for _ in 0..16 {
                let t = (lo + hi) * 0.5;
                if t * t * (3. * (1. - t) * self.bend + t) < depth {
                    lo = t;
                } else {
                    hi = t;
                }
            }
            let weight = (1. - (lo + hi) * 0.5).powi(3);
            let x = |lip: f32, foot: f32| ((foot + weight * (lip - foot)) * scale).round() as i32;
            let (left, right) = (x(l, a), x(r, b));
            if let Some(last) = rows.last_mut() {
                if last.0 == left && last.2 == right && last.3 == row && last.4 == 0 {
                    last.3 += 1;
                    continue;
                }
            }
            rows.push((left, row, right, row + 1, 0));
        }
    }

    pub fn paint(&self, p: &Painter) {
        p.fill(self.pill, self.pill.h / 2., self.color);
        p.bridge(self.lip, self.foot, self.bend, self.color);
        if self.pill.w > 80. {
            let ink = if self.color.r < 0.5 { Color::WHITE } else { Color::BLACK };
            p.fill(rect(self.pivot.0 * 2. - self.pill.x - 5., self.pivot.1 - 11., 1., 22.), 0., ink.alpha(0.2));
        }
    }
}
