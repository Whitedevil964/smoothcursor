use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Transform};

use crate::config::{CursorState, Rgba};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelKind {
    Border,
    Fill,
    Accent,
}

#[derive(Clone, Copy, Debug)]
pub struct PixelCell {
    pub x: i8,
    pub y: i8,
    pub kind: PixelKind,
}

const fn p(x: i8, y: i8, kind: PixelKind) -> PixelCell {
    PixelCell { x, y, kind }
}

/// Generates crisp integer-grid pixel art for every cursor state.
/// Arrow tip sits at (0, 0); IBeam & Resize* sit centered on (0, 0) for symmetric build & stretch.
pub fn state_pixels(state: CursorState) -> Vec<PixelCell> {
    use PixelKind::{Accent as A, Border as B, Fill as F};
    match state {
        CursorState::Arrow => {
            // Classic sharp 12-row pixel arrow (tip at 0,0)
            let rows: &[&[u8]] = &[
                // 0=empty, 1=border, 2=fill, 3=accent
                &[3],
                &[1, 3],
                &[1, 2, 1],
                &[1, 2, 2, 1],
                &[1, 2, 2, 2, 1],
                &[1, 2, 2, 2, 2, 1],
                &[1, 2, 2, 2, 2, 2, 1],
                &[1, 2, 2, 1, 1, 1, 1, 1],
                &[1, 2, 1, 2, 1],
                &[1, 1, 0, 1, 2, 1],
                &[0, 0, 0, 1, 3, 1],
                &[0, 0, 0, 0, 1, 1],
            ];
            let mut out = Vec::with_capacity(60);
            for (y, row) in rows.iter().enumerate() {
                for (x, &v) in row.iter().enumerate() {
                    let kind = match v {
                        1 => B,
                        2 => F,
                        3 => A,
                        _ => continue,
                    };
                    out.push(p(x as i8, y as i8, kind));
                }
            }
            out
        }
        CursorState::IBeam => {
            // Upright pixelated I-beam with crisp serifs (centered at 0,0)
            let mut out = Vec::with_capacity(32);
            // Vertical core stem (y = -5..=5)
            for y in -5i8..=5 {
                let kind = if y == 0 || y == -3 || y == 3 { A } else { F };
                out.push(p(-1, y, B));
                out.push(p(0, y, kind));
                out.push(p(1, y, B));
            }
            // Top serif (y = -6)
            for x in -2i8..=2 {
                out.push(p(x, -6, if x.abs() == 2 { B } else { A }));
            }
            // Bottom serif (y = 6)
            for x in -2i8..=2 {
                out.push(p(x, 6, if x.abs() == 2 { B } else { A }));
            }
            out
        }
        CursorState::ResizeH => {
            // Crisp horizontal stretch double-headed arrow (◄─►, centered at 0,0)
            let mut out = Vec::with_capacity(42);
            for x in -6i8..=6 {
                let kind = if x.abs() >= 5 || x == 0 { A } else { F };
                out.push(p(x, 0, kind));
                out.push(p(x, -1, B));
                out.push(p(x, 1, B));
            }
            // Left head
            for &(x, y) in &[(-5, -1), (-4, -1), (-4, -2), (-5, 1), (-4, 1), (-4, 2)] {
                out.push(p(x, y, F));
            }
            out.push(p(-7, 0, B));
            out.push(p(-3, -3, B));
            out.push(p(-3, 3, B));
            // Right head
            for &(x, y) in &[(5, -1), (4, -1), (4, -2), (5, 1), (4, 1), (4, 2)] {
                out.push(p(x, y, F));
            }
            out.push(p(7, 0, B));
            out.push(p(3, -3, B));
            out.push(p(3, 3, B));
            out
        }
        CursorState::ResizeV => {
            // Crisp vertical stretch double-headed arrow (▲│▼, centered at 0,0)
            let mut out = Vec::with_capacity(42);
            for y in -6i8..=6 {
                let kind = if y.abs() >= 5 || y == 0 { A } else { F };
                out.push(p(0, y, kind));
                out.push(p(-1, y, B));
                out.push(p(1, y, B));
            }
            // Top head
            for &(x, y) in &[(-1, -5), (-1, -4), (-2, -4), (1, -5), (1, -4), (2, -4)] {
                out.push(p(x, y, F));
            }
            out.push(p(0, -7, B));
            out.push(p(-3, -3, B));
            out.push(p(3, -3, B));
            // Bottom head
            for &(x, y) in &[(-1, 5), (-1, 4), (-2, 4), (1, 5), (1, 4), (2, 4)] {
                out.push(p(x, y, F));
            }
            out.push(p(0, 7, B));
            out.push(p(-3, 3, B));
            out.push(p(3, 3, B));
            out
        }
        CursorState::ResizeNWSE => {
            // Diagonal stretch arrow (⤡)
            let mut out = Vec::with_capacity(38);
            for d in -5i8..=5 {
                let kind = if d.abs() >= 4 || d == 0 { A } else { F };
                out.push(p(d, d, kind));
                out.push(p(d + 1, d, B));
                out.push(p(d, d + 1, B));
            }
            // NW head
            for &(x, y) in &[(-5, -4), (-5, -3), (-4, -5), (-3, -5)] {
                out.push(p(x, y, F));
            }
            // SE head
            for &(x, y) in &[(5, 4), (5, 3), (4, 5), (3, 5)] {
                out.push(p(x, y, F));
            }
            out
        }
        CursorState::ResizeNESW => {
            // Diagonal stretch arrow (⤢)
            let mut out = Vec::with_capacity(38);
            for d in -5i8..=5 {
                let kind = if d.abs() >= 4 || d == 0 { A } else { F };
                out.push(p(d, -d, kind));
                out.push(p(d - 1, -d, B));
                out.push(p(d, -d - 1, B));
            }
            // NE head
            for &(x, y) in &[(5, -4), (5, -3), (4, -5), (3, -5)] {
                out.push(p(x, y, F));
            }
            // SW head
            for &(x, y) in &[(-5, 4), (-5, 3), (-4, 5), (-3, 5)] {
                out.push(p(x, y, F));
            }
            out
        }
        CursorState::Hand => {
            // Crisp pixelated pointing hand (tip at ~0,0)
            let rows: &[&[u8]] = &[
                &[0, 1, 3, 1],
                &[0, 1, 2, 1],
                &[0, 1, 2, 1, 1, 1],
                &[0, 1, 2, 1, 2, 1, 1],
                &[0, 1, 2, 2, 2, 2, 1, 1],
                &[1, 1, 2, 2, 2, 2, 2, 1],
                &[1, 2, 2, 2, 2, 2, 2, 1],
                &[0, 1, 2, 2, 2, 2, 2, 1],
                &[0, 0, 1, 2, 2, 2, 1],
                &[0, 0, 1, 1, 1, 1, 1],
            ];
            let mut out = Vec::with_capacity(56);
            for (y, row) in rows.iter().enumerate() {
                for (x, &v) in row.iter().enumerate() {
                    let kind = match v {
                        1 => B,
                        2 => F,
                        3 => A,
                        _ => continue,
                    };
                    out.push(p(x as i8 - 2, y as i8, kind));
                }
            }
            out
        }
        CursorState::Wait => {
            // Pixelated spinner ring (8 blocks around center)
            let ring: [(i8, i8); 12] = [
                (0, -4), (2, -4), (4, -2), (4, 0),
                (4, 2), (2, 4), (0, 4), (-2, 4),
                (-4, 2), (-4, 0), (-4, -2), (-2, -4),
            ];
            let mut out = Vec::with_capacity(24);
            for &(x, y) in &ring {
                out.push(p(x, y, B));
            }
            for &(x, y) in &[
                (0, -3), (2, -3), (3, -2), (3, 0),
                (3, 2), (2, 3), (0, 3), (-2, 3),
                (-3, 2), (-3, 0), (-3, -2), (-2, -3),
            ] {
                out.push(p(x, y, A));
            }
            out
        }
    }
}

/// Computes deterministic build order rank for each cell so every state feels alive & intentional:
/// - IBeam builds straight outward from center stem → serifs last
/// - Resize* builds symmetrically outward from center axis (real pixelated stretching!)
/// - Arrow / Hand / Wait scan cleanly from tip / clockwise
fn build_order(cells: &mut [PixelCell], state: CursorState) {
    match state {
        CursorState::IBeam => {
            // Center vertical stem builds outward (|y| ascending), inner stem before border, serifs last
            cells.sort_by_key(|c| {
                let is_serif = c.y.abs() >= 6;
                let border_pen = if c.kind == PixelKind::Border { 1 } else { 0 };
                (is_serif, c.y.abs(), c.x.abs(), border_pen)
            });
        }
        CursorState::ResizeH => {
            // Symmetric horizontal stretch from center x=0 outward
            cells.sort_by_key(|c| (c.x.abs(), c.y.abs(), if c.kind == PixelKind::Border { 1 } else { 0 }));
        }
        CursorState::ResizeV => {
            // Symmetric vertical stretch from center y=0 outward
            cells.sort_by_key(|c| (c.y.abs(), c.x.abs(), if c.kind == PixelKind::Border { 1 } else { 0 }));
        }
        CursorState::ResizeNWSE | CursorState::ResizeNESW => {
            // Diagonal stretch outward from center (0,0)
            cells.sort_by_key(|c| (c.x.abs() + c.y.abs(), if c.kind == PixelKind::Border { 1 } else { 0 }));
        }
        CursorState::Arrow | CursorState::Hand => {
            // Diagonal tip-to-tail scan
            cells.sort_by_key(|c| (c.x as i32 + c.y as i32, c.y as i32, c.x as i32));
        }
        CursorState::Wait => {}
    }
}

fn fill_cell(pm: &mut Pixmap, x: f32, y: f32, sz: f32, col: Rgba, xf: Transform) {
    if col.a == 0 || sz <= 0.1 {
        return;
    }
    let half = sz * 0.5;
    if let Some(rect) = Rect::from_xywh(x - half, y - half, sz, sz) {
        let path = PathBuilder::from_rect(rect);
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(col.r, col.g, col.b, col.a));
        paint.anti_alias = false; // razor-sharp crisp pixels!
        pm.fill_path(&path, &paint, FillRule::Winding, xf, None);
    }
}

fn color_for(kind: PixelKind, fill_c: Rgba, border_c: Rgba, accent_c: Rgba) -> Rgba {
    match kind {
        PixelKind::Border => border_c,
        PixelKind::Fill => fill_c,
        PixelKind::Accent => accent_c,
    }
}

/// Renders the animated pixel-by-pixel morph between `prev_state` and `next_state`.
#[allow(clippy::too_many_arguments)]
pub fn render_pixel_morph(
    pm: &mut Pixmap,
    prev_state: CursorState,
    next_state: CursorState,
    morph_t: f32,
    time: f32,
    px_size: f32,
    fill_c: Rgba,
    border_c: Rgba,
    accent_c: Rgba,
    dim: f32,
    xf: Transform,
) {
    let t = morph_t.clamp(0.0, 1.0);
    let draw_gap = px_size * 1.02;

    // Subtle alive pixel stretch pulse during steady Resize* states
    let stretch_extra = match next_state {
        CursorState::ResizeH | CursorState::ResizeV | CursorState::ResizeNWSE | CursorState::ResizeNESW => {
            ((time * 4.2).sin() * 0.5 + 0.5) * 0.55
        }
        _ => 0.0,
    };

    // Phase A: Collapse / shrink `prev_state` pixels toward the target axis (0.0 -> 0.52)
    if t < 0.52 && prev_state != next_state {
        let mut old_cells = state_pixels(prev_state);
        build_order(&mut old_cells, prev_state);
        let n = old_cells.len().max(1) as f32;
        for (idx, c) in old_cells.iter().enumerate() {
            let start = (idx as f32 / n) * 0.24;
            let k = ((t - start) / 0.28).clamp(0.0, 1.0);
            if k >= 1.0 {
                continue;
            }
            let ease = k * k;
            let (mut gx, mut gy) = (c.x as f32, c.y as f32);
            // Physically squeeze/shrink into the next state's silhouette axis!
            match next_state {
                CursorState::IBeam => gx *= 1.0 - ease * 0.94,      // shrink straight into vertical line!
                CursorState::ResizeH => gy *= 1.0 - ease * 0.88,    // flatten into horizontal stretch bar!
                CursorState::ResizeV => gx *= 1.0 - ease * 0.88,    // squeeze into vertical stretch bar!
                CursorState::ResizeNWSE => {
                    let avg = (gx + gy) * 0.5;
                    gx += (avg - gx) * ease * 0.85;
                    gy += (avg - gy) * ease * 0.85;
                }
                CursorState::ResizeNESW => {
                    let avg = (gx - gy) * 0.5;
                    gx += (avg - gx) * ease * 0.85;
                    gy += (-avg - gy) * ease * 0.85;
                }
                _ => {
                    gx *= 1.0 - ease * 0.45;
                    gy *= 1.0 - ease * 0.45;
                }
            }
            let sz = px_size * (1.0 - ease * 0.65);
            let alpha = (1.0 - ease) * dim;
            let col = if ease > 0.35 {
                accent_c.with_alpha(alpha)
            } else {
                color_for(c.kind, fill_c, border_c, accent_c).with_alpha(alpha)
            };
            fill_cell(pm, gx * draw_gap, gy * draw_gap, sz, col, xf);
        }
    }

    // Phase B: Build `next_state` pixel-by-pixel with crisp snap-pop & accent flash!
    let mut new_cells = state_pixels(next_state);
    build_order(&mut new_cells, next_state);
    let n = new_cells.len().max(1) as f32;

    // Wait-state spinning highlight index
    let wait_phase = ((time * 12.0) as usize) % 12;

    for (idx, c) in new_cells.iter().enumerate() {
        let mut gx = c.x as f32;
        let mut gy = c.y as f32;

        // Subtle animated arrowhead stretch nudge in steady resize mode
        if t >= 0.99 && stretch_extra > 0.0 {
            match next_state {
                CursorState::ResizeH if c.x.abs() >= 4 => gx += gx.signum() * stretch_extra,
                CursorState::ResizeV if c.y.abs() >= 4 => gy += gy.signum() * stretch_extra,
                CursorState::ResizeNWSE if c.x.abs() + c.y.abs() >= 7 => {
                    gx += gx.signum() * stretch_extra * 0.7;
                    gy += gy.signum() * stretch_extra * 0.7;
                }
                CursorState::ResizeNESW if c.x.abs() + c.y.abs() >= 7 => {
                    gx += gx.signum() * stretch_extra * 0.7;
                    gy += gy.signum() * stretch_extra * 0.7;
                }
                _ => {}
            }
        }

        let (sz, alpha, flash) = if t >= 0.999 {
            (px_size, dim, false)
        } else {
            let start = 0.08 + (idx as f32 / n) * 0.62;
            if t < start {
                continue;
            }
            let u = ((t - start) / 0.26).clamp(0.0, 1.0);
            // Overshoot pop-in (0.35 -> 1.24 -> 1.0)
            let pop = if u < 0.55 {
                0.35 + (u / 0.55) * 0.89
            } else {
                1.24 - ((u - 0.55) / 0.45) * 0.24
            };
            (px_size * pop, dim * (0.45 + 0.55 * u), u < 0.68)
        };

        let mut base = color_for(c.kind, fill_c, border_c, accent_c);

        // Live blinking pixel accent on upright I-beam stem!
        if next_state == CursorState::IBeam && c.x == 0 && t >= 0.99 {
            let blink = (time * 5.0).sin() > -0.15;
            if blink && c.y.abs() <= 4 {
                base = accent_c;
            }
        } else if next_state == CursorState::Wait && c.kind == PixelKind::Accent {
            let ring_idx = idx / 2;
            let dist = (ring_idx + 12 - wait_phase) % 12;
            let trail_a = (1.0 - dist as f32 / 10.0).max(0.18);
            base = accent_c.with_alpha(trail_a);
        }

        let col = if flash {
            accent_c.with_alpha(alpha)
        } else {
            base.with_alpha((base.a as f32 / 255.0) * alpha)
        };

        fill_cell(pm, gx * draw_gap, gy * draw_gap, sz, col, xf);
    }
}
