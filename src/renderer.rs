use tiny_skia::{
    Color, FillRule, FilterQuality, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap,
    PixmapPaint, Stroke, Transform,
};

use crate::config::{AppSettings, CursorShape, CursorState, ParticleStyle, Rgba, Theme, TrailStyle};
use crate::physics::CursorPhysics;
use crate::pixel_morph;

pub const SURFACE_SIZE: u32 = 280;
pub const HALF: f32 = SURFACE_SIZE as f32 / 2.0;

fn to_color(c: Rgba) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, c.a)
}

fn build_classic_arrow() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, 0.0);
    pb.line_to(0.0, 23.5);
    pb.line_to(6.2, 17.9);
    pb.line_to(10.7, 27.3);
    pb.line_to(14.5, 25.5);
    pb.line_to(10.0, 16.3);
    pb.line_to(18.2, 15.7);
    pb.close();
    pb.finish()
}

fn build_soft_arrow() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, 2.0);
    pb.cubic_to(0.0, -0.4, 2.6, -1.4, 4.5, 0.2);
    pb.line_to(17.8, 11.8);
    pb.cubic_to(19.5, 13.3, 18.8, 16.1, 16.5, 16.4);
    pb.line_to(10.0, 17.2);
    pb.line_to(13.1, 23.4);
    pb.cubic_to(13.9, 25.0, 13.2, 26.8, 11.6, 27.5);
    pb.cubic_to(10.0, 28.2, 8.2, 27.6, 7.4, 26.0);
    pb.line_to(4.4, 19.8);
    pb.line_to(0.4, 23.4);
    pb.cubic_to(-1.2, 24.8, -3.5, 23.7, -3.5, 21.5);
    pb.close();
    pb.finish()
}

fn build_jet_arrow() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, 0.0);
    pb.line_to(22.0, 11.6);
    pb.line_to(11.4, 14.0);
    pb.line_to(8.4, 25.0);
    pb.close();
    pb.finish()
}

fn build_drop_shape() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, 0.0);
    pb.cubic_to(9.0, -0.5, 19.0, 3.5, 21.0, 11.0);
    pb.cubic_to(22.8, 17.5, 17.5, 23.0, 11.0, 21.5);
    pb.cubic_to(3.5, 19.8, -0.5, 9.0, 0.0, 0.0);
    pb.close();
    pb.finish()
}

fn build_pixel_arrow() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, 0.0);
    pb.line_to(4.0, 0.0);
    pb.line_to(4.0, 4.0);
    pb.line_to(8.0, 4.0);
    pb.line_to(8.0, 8.0);
    pb.line_to(12.0, 8.0);
    pb.line_to(12.0, 12.0);
    pb.line_to(16.0, 12.0);
    pb.line_to(16.0, 16.0);
    pb.line_to(10.0, 16.0);
    pb.line_to(10.0, 20.0);
    pb.line_to(12.0, 20.0);
    pb.line_to(12.0, 24.0);
    pb.line_to(8.0, 24.0);
    pb.line_to(8.0, 20.0);
    pb.line_to(6.0, 20.0);
    pb.line_to(6.0, 16.0);
    pb.line_to(4.0, 16.0);
    pb.line_to(4.0, 18.0);
    pb.line_to(0.0, 18.0);
    pb.close();
    pb.finish()
}

fn build_hand() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, -1.0);
    pb.cubic_to(1.4, -1.0, 2.5, 0.1, 2.5, 1.5);
    pb.line_to(2.5, 8.5);
    pb.line_to(3.8, 8.5);
    pb.cubic_to(4.9, 8.5, 5.8, 9.3, 6.0, 10.3);
    pb.cubic_to(7.1, 10.3, 8.0, 11.1, 8.2, 12.1);
    pb.cubic_to(9.3, 12.1, 10.2, 13.0, 10.2, 14.3);
    pb.line_to(10.2, 18.0);
    pb.cubic_to(10.2, 21.8, 7.2, 24.4, 3.2, 24.4);
    pb.cubic_to(-0.6, 24.4, -3.2, 21.9, -4.8, 18.4);
    pb.line_to(-6.9, 14.1);
    pb.cubic_to(-7.5, 12.9, -7.0, 11.4, -5.8, 10.8);
    pb.cubic_to(-4.6, 10.3, -3.2, 10.8, -2.6, 11.9);
    pb.line_to(-1.7, 13.6);
    pb.line_to(-1.7, 1.5);
    pb.cubic_to(-1.7, 0.1, -1.0, -1.0, 0.0, -1.0);
    pb.close();
    pb.finish()
}

fn circle_path(cx: f32, cy: f32, r: f32) -> Option<Path> {
    PathBuilder::from_circle(cx, cy, r)
}

pub struct Renderer {
    pub pixmap: Pixmap,
    pub bgra_buf: Vec<u8>,
}

impl Renderer {
    pub fn new() -> Self {
        let size = (SURFACE_SIZE * SURFACE_SIZE * 4) as usize;
        Self {
            pixmap: Pixmap::new(SURFACE_SIZE, SURFACE_SIZE).expect("alloc pixmap"),
            bgra_buf: vec![0u8; size],
        }
    }

    pub fn render(
        &mut self,
        phys: &CursorPhysics,
        cfg: &AppSettings,
        state: CursorState,
        theme: &Theme,
        custom_pixmap: Option<&Pixmap>,
    ) {
        let shape = cfg.shape;
        self.pixmap.fill(Color::TRANSPARENT);

        // Find My Cursor expanding radar rings
        if phys.find_pulse > 0.01 {
            if let Some(rp1) = circle_path(HALF, HALF, phys.find_radius.max(2.0)) {
                let mut p = Paint::default();
                p.set_color(to_color(theme.accent.with_alpha(phys.find_pulse * 0.85)));
                p.anti_alias = true;
                self.pixmap.stroke_path(&rp1, &p, &Stroke { width: 3.4, ..Stroke::default() }, Transform::identity(), None);
            }
            if let Some(rp2) = circle_path(HALF, HALF, (phys.find_radius * 0.65).max(2.0)) {
                let mut p = Paint::default();
                p.set_color(to_color(theme.accent2.with_alpha(phys.find_pulse * 0.72)));
                p.anti_alias = true;
                self.pixmap.stroke_path(&rp2, &p, &Stroke { width: 2.2, ..Stroke::default() }, Transform::identity(), None);
            }
        }

        // Soft feathered radial glow behind cursor tip (NO hard sticker circle!)
        let px = HALF + phys.float_x;
        let py = HALF + phys.float_y;
        if let Some(grad) = tiny_skia::RadialGradient::new(
            tiny_skia::Point::from_xy(px, py),
            tiny_skia::Point::from_xy(px, py),
            34.0,
            vec![
                tiny_skia::GradientStop::new(0.0, to_color(theme.accent.with_alpha(0.16 * phys.lens_dim))),
                tiny_skia::GradientStop::new(0.5, to_color(theme.accent.with_alpha(0.05 * phys.lens_dim))),
                tiny_skia::GradientStop::new(1.0, Color::TRANSPARENT),
            ],
            tiny_skia::SpreadMode::Pad,
            Transform::identity(),
        ) {
            if let Some(glow_path) = circle_path(px, py, 34.0) {
                let mut paint = Paint::default();
                paint.shader = grad;
                paint.anti_alias = true;
                self.pixmap.fill_path(&glow_path, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }

        // Click ripples
        for rp in &phys.ripples {
            if let Some(path) = circle_path(HALF, HALF, rp.r.max(1.0)) {
                let col = if rp.is_secondary {
                    theme.accent2
                } else {
                    theme.accent
                };
                let mut paint = Paint::default();
                paint.set_color(to_color(col.with_alpha(rp.life * 0.72)));
                paint.anti_alias = true;
                let stroke = Stroke {
                    width: 2.2,
                    ..Stroke::default()
                };
                self.pixmap
                    .stroke_path(&path, &paint, &stroke, Transform::identity(), None);
            }
        }

        // Click particles (Sparks / Stars / Confetti / Rings)
        for (idx, s) in phys.sparks.iter().enumerate() {
            let col = if s.is_secondary { theme.accent2 } else { theme.accent };
            let mut paint = Paint::default();
            paint.set_color(to_color(col.with_alpha(s.life)));
            paint.anti_alias = true;
            let cx = HALF + s.ox;
            let cy = HALF + s.oy;
            match cfg.particle_style {
                ParticleStyle::Stars => {
                    let r = (5.2 * s.life).max(1.2);
                    let ri = r * 0.32;
                    let mut pb = PathBuilder::new();
                    pb.move_to(cx, cy - r);
                    pb.line_to(cx + ri, cy - ri);
                    pb.line_to(cx + r, cy);
                    pb.line_to(cx + ri, cy + ri);
                    pb.line_to(cx, cy + r);
                    pb.line_to(cx - ri, cy + ri);
                    pb.line_to(cx - r, cy);
                    pb.line_to(cx - ri, cy - ri);
                    pb.close();
                    if let Some(p) = pb.finish() {
                        self.pixmap.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
                    }
                }
                ParticleStyle::Confetti => {
                    let sz = (4.6 * s.life).max(1.5);
                    if let Some(rect) = tiny_skia::Rect::from_xywh(cx - sz / 2.0, cy - sz / 2.0, sz, sz * 0.72) {
                        let p = PathBuilder::from_rect(rect);
                        let spin = Transform::identity().pre_rotate_at((idx as f32 * 45.0) + phys.time * 240.0, cx, cy);
                        self.pixmap.fill_path(&p, &paint, FillRule::Winding, spin, None);
                    }
                }
                _ => {
                    if let Some(path) = circle_path(cx, cy, (2.6 * s.life).max(0.6)) {
                        self.pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
                    }
                }
            }
        }

        // Motion trail styles (Contrail / Ribbon / Dots / Ghosts)
        if phys.trail.len() > 1 && !matches!(cfg.trail_style, TrailStyle::Ghosts) {
            let len = phys.trail.len() as f32;
            match cfg.trail_style {
                TrailStyle::Dots => {
                    for i in (0..phys.trail.len()).step_by(2) {
                        let p = phys.trail[i];
                        let k = (i + 1) as f32 / len;
                        let alpha = (p.life * k * 0.65).clamp(0.0, 1.0);
                        if alpha <= 0.02 { continue; }
                        if let Some(dot) = circle_path(
                            HALF + (p.world_x - phys.cur_x),
                            HALF + (p.world_y - phys.cur_y),
                            (k * 5.2).max(1.0),
                        ) {
                            let mut dp = Paint::default();
                            dp.set_color(to_color(if i % 4 == 0 { theme.accent2 } else { theme.accent }.with_alpha(alpha)));
                            dp.anti_alias = true;
                            self.pixmap.fill_path(&dot, &dp, FillRule::Winding, Transform::identity(), None);
                        }
                    }
                }
                TrailStyle::Ribbon => {
                    for i in 1..phys.trail.len() {
                        let p0 = phys.trail[i - 1];
                        let p1 = phys.trail[i];
                        let k = i as f32 / len;
                        let alpha = (p1.life * k * 0.72).clamp(0.0, 1.0);
                        if alpha <= 0.01 { continue; }
                        let mut pb = PathBuilder::new();
                        pb.move_to(HALF + (p0.world_x - phys.cur_x), HALF + (p0.world_y - phys.cur_y));
                        pb.line_to(HALF + (p1.world_x - phys.cur_x), HALF + (p1.world_y - phys.cur_y));
                        if let Some(seg) = pb.finish() {
                            let mut rp = Paint::default();
                            rp.set_color(to_color(theme.accent.with_alpha(alpha)));
                            rp.anti_alias = true;
                            self.pixmap.stroke_path(&seg, &rp, &Stroke { width: (k * 8.0).max(1.2), line_cap: LineCap::Round, ..Stroke::default() }, Transform::identity(), None);
                        }
                    }
                }
                _ => {
                    // Contrail (airplane vapor cloud ribbon)
                    for i in 1..phys.trail.len() {
                        let p0 = phys.trail[i - 1];
                        let p1 = phys.trail[i];
                        let k = i as f32 / len;
                        let alpha = (p1.life * k * 0.44).clamp(0.0, 1.0);
                        if alpha <= 0.01 { continue; }
                        let mut pb = PathBuilder::new();
                        pb.move_to(HALF + (p0.world_x - phys.cur_x), HALF + (p0.world_y - phys.cur_y));
                        pb.line_to(HALF + (p1.world_x - phys.cur_x), HALF + (p1.world_y - phys.cur_y));
                        if let Some(seg) = pb.finish() {
                            let mut glow_paint = Paint::default();
                            glow_paint.set_color(to_color(theme.accent.with_alpha(alpha * 0.48)));
                            glow_paint.anti_alias = true;
                            self.pixmap.stroke_path(&seg, &glow_paint, &Stroke { width: (k * 11.0).max(1.5), line_cap: LineCap::Round, ..Stroke::default() }, Transform::identity(), None);

                            let mut core_paint = Paint::default();
                            core_paint.set_color(to_color(theme.stroke.with_alpha(alpha * 0.74)));
                            core_paint.anti_alias = true;
                            self.pixmap.stroke_path(&seg, &core_paint, &Stroke { width: (k * 3.8).max(0.8), line_cap: LineCap::Round, ..Stroke::default() }, Transform::identity(), None);
                        }
                    }
                }
            }
        }

        // Motion-blur ghost afterimages
        for g in &phys.ghosts {
            let dx = g.world_x - phys.cur_x;
            let dy = g.world_y - phys.cur_y;
            let xf = Transform::identity()
                .pre_translate(HALF + dx, HALF + dy)
                .pre_rotate(g.angle_deg)
                .pre_scale(g.scale, g.scale);
            let mut paint = Paint::default();
            paint.set_color(to_color(theme.accent.with_alpha(g.life * 0.34)));
            paint.anti_alias = true;
            self.draw_silhouette(shape, g.state, &paint, xf);
        }

        // Main pointer transform (origin at tip = HALF, HALF + silky live-wallpaper idle float)
        let shadow_y = if phys.is_down { 2.5 } else { 6.0 };
        let main_xf = Transform::identity()
            .pre_translate(px, py)
            .pre_rotate(phys.lean_deg)
            .pre_scale(phys.scale * phys.stretch_x, phys.scale * phys.stretch_y);

        // Soft drop shadow
        let dim = phys.lens_dim.clamp(0.18, 1.0);
        let shadow_xf = Transform::identity()
            .pre_translate(px, py + shadow_y)
            .pre_rotate(phys.lean_deg)
            .pre_scale(phys.scale * phys.stretch_x, phys.scale * phys.stretch_y);
        let mut shadow_paint = Paint::default();
        shadow_paint.set_color(Color::from_rgba8(0, 0, 0, (95.0 * dim) as u8));
        shadow_paint.anti_alias = true;
        if shape != CursorShape::PixelMorph {
            self.draw_silhouette(shape, state, &shadow_paint, shadow_xf);
        }

        // Draw active state pointer (or Pixel Morph animated grid / user's custom PNG cursor!)
        if shape == CursorShape::PixelMorph {
            pixel_morph::render_pixel_morph(
                &mut self.pixmap,
                phys.prev_state,
                state,
                phys.morph_t,
                phys.time,
                2.55,
                theme.stroke,
                theme.fill,
                theme.accent,
                dim,
                main_xf,
            );
        } else if shape == CursorShape::Custom && state == CursorState::Arrow {
            if let Some(custom_pm) = custom_pixmap {
                let target_size = 32.0;
                let sc = target_size / (custom_pm.width().max(custom_pm.height()).max(1) as f32);
                let img_xf = main_xf.pre_scale(sc, sc);
                let pp = PixmapPaint {
                    opacity: dim,
                    quality: FilterQuality::Bilinear,
                    ..PixmapPaint::default()
                };
                self.pixmap.draw_pixmap(0, 0, custom_pm.as_ref(), &pp, img_xf, None);
            } else {
                self.draw_pointer(CursorShape::Classic, state, theme, dim, phys.time, main_xf);
            }
        } else {
            self.draw_pointer(shape, state, theme, dim, phys.time, main_xf);
        }

        // Convert RGBA premultiplied -> BGRA premultiplied for Windows UpdateLayeredWindow
        let src = self.pixmap.data();
        for (s, d) in src.chunks_exact(4).zip(self.bgra_buf.chunks_exact_mut(4)) {
            d[0] = s[2]; // B
            d[1] = s[1]; // G
            d[2] = s[0]; // R
            d[3] = s[3]; // A
        }
    }

    fn draw_silhouette(&mut self, shape: CursorShape, state: CursorState, paint: &Paint, xf: Transform) {
        if state == CursorState::Hand {
            if let Some(p) = build_hand() {
                self.pixmap.fill_path(&p, paint, FillRule::Winding, xf, None);
            }
            return;
        }
        match shape {
            CursorShape::Ring => {
                if let Some(p) = circle_path(0.0, 0.0, 10.5) {
                    let stroke = Stroke { width: 2.0, ..Stroke::default() };
                    self.pixmap.stroke_path(&p, paint, &stroke, xf, None);
                }
            }
            CursorShape::Cross => {
                if let Some(p) = circle_path(0.0, 0.0, 3.0) {
                    self.pixmap.fill_path(&p, paint, FillRule::Winding, xf, None);
                }
            }
            _ => {
                if let Some(p) = shape_path(shape) {
                    self.pixmap.fill_path(&p, paint, FillRule::Winding, xf, None);
                }
            }
        }
    }

    fn draw_pointer(&mut self, shape: CursorShape, state: CursorState, theme: &Theme, dim: f32, time: f32, xf: Transform) {
        let mut fill = Paint::default();
        fill.set_color(to_color(theme.fill.with_alpha(dim)));
        fill.anti_alias = true;

        let mut stroke_paint = Paint::default();
        stroke_paint.set_color(to_color(theme.stroke.with_alpha(dim)));
        stroke_paint.anti_alias = true;

        let mut accent_paint = Paint::default();
        accent_paint.set_color(to_color(theme.accent.with_alpha(dim)));
        accent_paint.anti_alias = true;

        let stroke = Stroke {
            width: 1.9,
            line_join: LineJoin::Round,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };

        match state {
            CursorState::Hand => {
                if let Some(p) = build_hand() {
                    self.pixmap.fill_path(&p, &fill, FillRule::Winding, xf, None);
                    self.pixmap.stroke_path(&p, &stroke_paint, &stroke, xf, None);
                }
            }
            CursorState::IBeam => {
                let mut pb = PathBuilder::new();
                pb.move_to(0.0, -11.0);
                pb.line_to(0.0, 11.0);
                if let Some(p) = pb.finish() {
                    let s = Stroke { width: 3.2, line_cap: LineCap::Round, ..Stroke::default() };
                    self.pixmap.stroke_path(&p, &accent_paint, &s, xf, None);
                }
            }
            CursorState::Wait => {
                if let Some(bg) = circle_path(0.0, 0.0, 11.0) {
                    let mut p = Paint::default();
                    p.set_color(Color::from_rgba8(15, 23, 42, 190));
                    p.anti_alias = true;
                    self.pixmap.fill_path(&bg, &p, FillRule::Winding, xf, None);
                }
                let deg = (time * 360.0) % 360.0;
                let spin_xf = xf.pre_rotate(deg);
                let mut pb = PathBuilder::new();
                pb.move_to(0.0, -11.0);
                pb.cubic_to(6.0, -11.0, 11.0, -6.0, 11.0, 0.0);
                if let Some(arc) = pb.finish() {
                    let s = Stroke { width: 3.2, line_cap: LineCap::Round, ..Stroke::default() };
                    self.pixmap.stroke_path(&arc, &accent_paint, &s, spin_xf, None);
                }
            }
            CursorState::ResizeH
            | CursorState::ResizeV
            | CursorState::ResizeNWSE
            | CursorState::ResizeNESW => {
                let rot = match state {
                    CursorState::ResizeV => 90.0,
                    CursorState::ResizeNWSE => 45.0,
                    CursorState::ResizeNESW => -45.0,
                    _ => 0.0,
                };
                let rxf = xf.pre_rotate(rot);
                let mut pb = PathBuilder::new();
                pb.move_to(-12.0, 0.0);
                pb.line_to(12.0, 0.0);
                pb.move_to(-7.0, -5.0);
                pb.line_to(-12.0, 0.0);
                pb.line_to(-7.0, 5.0);
                pb.move_to(7.0, -5.0);
                pb.line_to(12.0, 0.0);
                pb.line_to(7.0, 5.0);
                if let Some(p) = pb.finish() {
                    let s = Stroke { width: 2.6, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
                    self.pixmap.stroke_path(&p, &stroke_paint, &s, rxf, None);
                    self.pixmap.stroke_path(&p, &accent_paint, &Stroke { width: 1.5, ..s }, rxf, None);
                }
            }
            CursorState::Arrow => match shape {
                CursorShape::Ring => {
                    if let Some(ring) = circle_path(0.0, 0.0, 11.0) {
                        let mut rf = Paint::default();
                        rf.set_color(Color::from_rgba8(255, 255, 255, 22));
                        rf.anti_alias = true;
                        self.pixmap.fill_path(&ring, &rf, FillRule::Winding, xf, None);
                        self.pixmap.stroke_path(&ring, &stroke_paint, &stroke, xf, None);
                    }
                    if let Some(dot) = circle_path(0.0, 0.0, 2.8) {
                        self.pixmap.fill_path(&dot, &accent_paint, FillRule::Winding, xf, None);
                    }
                }
                CursorShape::Cross => {
                    let mut pb = PathBuilder::new();
                    pb.move_to(0.0, -12.0);
                    pb.line_to(0.0, -5.0);
                    pb.move_to(0.0, 5.0);
                    pb.line_to(0.0, 12.0);
                    pb.move_to(-12.0, 0.0);
                    pb.line_to(-5.0, 0.0);
                    pb.move_to(5.0, 0.0);
                    pb.line_to(12.0, 0.0);
                    if let Some(p) = pb.finish() {
                        let s = Stroke { width: 2.4, line_cap: LineCap::Round, ..Stroke::default() };
                        self.pixmap.stroke_path(&p, &stroke_paint, &s, xf, None);
                    }
                    if let Some(dot) = circle_path(0.0, 0.0, 2.4) {
                        self.pixmap.fill_path(&dot, &accent_paint, FillRule::Winding, xf, None);
                    }
                }
                CursorShape::Hollow => {
                    if let Some(p) = shape_path(shape) {
                        let mut hf = Paint::default();
                        hf.set_color(Color::from_rgba8(15, 23, 42, 48));
                        hf.anti_alias = true;
                        self.pixmap.fill_path(&p, &hf, FillRule::Winding, xf, None);
                        self.pixmap.stroke_path(&p, &accent_paint, &stroke, xf, None);
                    }
                }
                _ => {
                    if let Some(p) = shape_path(shape) {
                        self.pixmap.fill_path(&p, &fill, FillRule::Winding, xf, None);
                        self.pixmap.stroke_path(&p, &stroke_paint, &stroke, xf, None);
                    }
                }
            },
        }
    }
}

fn shape_path(shape: CursorShape) -> Option<Path> {
    match shape {
        CursorShape::Classic | CursorShape::Hollow => build_classic_arrow(),
        CursorShape::Soft => build_soft_arrow(),
        CursorShape::Jet => build_jet_arrow(),
        CursorShape::Drop => build_drop_shape(),
        CursorShape::Pixel | CursorShape::PixelMorph => build_pixel_arrow(),
        CursorShape::Ring | CursorShape::Cross | CursorShape::Custom => build_classic_arrow(),
    }
}
