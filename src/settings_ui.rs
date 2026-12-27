use std::sync::Mutex;

use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder,
    Pixmap, Point as SkPoint, SpreadMode, Stroke, Transform,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateRoundRectRgn,
    DeleteDC, DeleteObject, DrawTextW, EndPaint, GetDC, GetMonitorInfoW, MonitorFromPoint,
    ReleaseDC, SelectObject, SetBkMode, SetTextColor, SetWindowRgn, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
    FW_BOLD, FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD, HBITMAP, HDC, HFONT, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetCursorPos, GetWindowRect, LoadCursorW, LoadImageW,
    RegisterClassW, SendMessageW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow, HICON, HTCAPTION, ICON_BIG,
    ICON_SMALL, IDC_ARROW, IMAGE_ICON, LR_DEFAULTCOLOR, LWA_ALPHA, SWP_NOSIZE, SWP_NOZORDER,
    SW_HIDE, SW_MINIMIZE, SW_SHOW, WM_CLOSE, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NCLBUTTONDOWN, WM_PAINT, WM_SETICON, WNDCLASSW, WS_EX_LAYERED, WS_POPUP,
};

use crate::config::{
    AppSettings, CursorShape, CursorState, ParticleStyle, Rgba, SnapMode, Theme, TrailStyle,
};
use crate::persistence::{self, CustomCursor};
use crate::physics::CursorPhysics;
use crate::pixel_morph;
use crate::safety;
use crate::updater::{self, UpdateStatus, APP_VERSION};

pub const UI_W: i32 = 960;
pub const UI_H: i32 = 640;
const STAGE_H: f32 = 392.0;

#[derive(Clone, Copy)]
struct StudioPalette {
    stage_bg: Rgba,
    deck_bg: Rgba,
    deck_ink: Rgba,
    deck_muted: Rgba,
    deck_subtle: Rgba,
    deck_border: Rgba,
    deck_track: Rgba,
    pill_bg: Rgba,
    pill_text: Rgba,
    switch_on: Rgba,
    switch_off: Rgba,
    switch_knob: Rgba,
    keycap_outer: Rgba,
    keycap_face: Rgba,
    keycap_bevel: Rgba,
    keycap_border: Rgba,
    keycap_text: Rgba,
}

const PALETTE_STUDIO_LIGHT: StudioPalette = StudioPalette {
    stage_bg: Rgba::new(12, 13, 16, 255),       // #0C0D10
    deck_bg: Rgba::new(244, 245, 242, 255),     // #F4F5F2
    deck_ink: Rgba::new(17, 18, 22, 255),       // #111216
    deck_muted: Rgba::new(17, 18, 22, 128),
    deck_subtle: Rgba::new(17, 18, 22, 16),
    deck_border: Rgba::new(17, 18, 22, 34),
    deck_track: Rgba::new(17, 18, 22, 38),
    pill_bg: Rgba::new(17, 18, 22, 255),
    pill_text: Rgba::new(255, 255, 255, 255),
    switch_on: Rgba::new(17, 18, 22, 255),
    switch_off: Rgba::new(17, 18, 22, 42),
    switch_knob: Rgba::new(255, 255, 255, 255),
    keycap_outer: Rgba::new(20, 22, 27, 255),   // #14161B
    keycap_face: Rgba::new(28, 31, 38, 255),    // #1C1F26
    keycap_bevel: Rgba::new(4, 5, 7, 255),      // #040507
    keycap_border: Rgba::new(255, 255, 255, 24),
    keycap_text: Rgba::new(244, 245, 242, 255),
};

const PALETTE_STUDIO_DARK: StudioPalette = StudioPalette {
    stage_bg: Rgba::new(9, 10, 13, 255),        // #090A0D
    deck_bg: Rgba::new(20, 22, 27, 255),        // #14161B
    deck_ink: Rgba::new(244, 245, 242, 255),    // #F4F5F2
    deck_muted: Rgba::new(244, 245, 242, 128),
    deck_subtle: Rgba::new(255, 255, 255, 16),
    deck_border: Rgba::new(255, 255, 255, 30),
    deck_track: Rgba::new(255, 255, 255, 38),
    pill_bg: Rgba::new(244, 245, 242, 255),
    pill_text: Rgba::new(17, 18, 22, 255),
    switch_on: Rgba::new(244, 245, 242, 255),
    switch_off: Rgba::new(255, 255, 255, 42),
    switch_knob: Rgba::new(17, 18, 22, 255),
    keycap_outer: Rgba::new(22, 24, 30, 255),
    keycap_face: Rgba::new(31, 34, 42, 255),
    keycap_bevel: Rgba::new(4, 5, 7, 255),
    keycap_border: Rgba::new(255, 255, 255, 28),
    keycap_text: Rgba::new(244, 245, 242, 255),
};

const MINT: Rgba = Rgba::new(61, 255, 168, 255);  // #3DFFA8
const GOLD: Rgba = Rgba::new(245, 196, 81, 255);  // #F5C451
const CORAL: Rgba = Rgba::new(255, 107, 107, 255); // #FF6B6B
const STAGE_WHITE: Rgba = Rgba::new(244, 245, 242, 255);
const STAGE_MUTED: Rgba = Rgba::new(244, 245, 242, 118);

const UI_ACCENTS: [Rgba; 3] = [MINT, GOLD, CORAL];

#[inline]
fn ui_accent(idx: usize) -> Rgba {
    UI_ACCENTS[idx.min(UI_ACCENTS.len() - 1)]
}

#[inline]
fn rgb_to_bgr(c: Rgba) -> u32 {
    ((c.b as u32) << 16) | ((c.g as u32) << 8) | (c.r as u32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Look,
    Feel,
    Tune,
    System,
}

impl Tab {
    const ALL: [Tab; 4] = [Self::Look, Self::Feel, Self::Tune, Self::System];
    fn label(self) -> &'static str {
        match self {
            Self::Look => "Look",
            Self::Feel => "Feel",
            Self::Tune => "Tune",
            Self::System => "System",
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct RectF {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl RectF {
    const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
    fn to_win_rect(self) -> RECT {
        RECT {
            left: self.x as i32,
            top: self.y as i32,
            right: (self.x + self.w) as i32,
            bottom: (self.y + self.h) as i32,
        }
    }
}

pub enum UiAction {
    None,
    Changed,
    ReloadAssets,
    Find,
    Hide,
    Quit,
}

static EVENTS: Mutex<Vec<(u32, i32, i32)>> = Mutex::new(Vec::new());
static CLOSE_FLAG: Mutex<bool> = Mutex::new(false);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn round_rect(r: RectF, rad: f32) -> Option<Path> {
    let rad = rad.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let mut pb = PathBuilder::new();
    pb.move_to(r.x + rad, r.y);
    pb.line_to(r.x + r.w - rad, r.y);
    pb.cubic_to(
        r.x + r.w - rad * 0.45,
        r.y,
        r.x + r.w,
        r.y + rad * 0.45,
        r.x + r.w,
        r.y + rad,
    );
    pb.line_to(r.x + r.w, r.y + r.h - rad);
    pb.cubic_to(
        r.x + r.w,
        r.y + r.h - rad * 0.45,
        r.x + r.w - rad * 0.45,
        r.y + r.h,
        r.x + r.w - rad,
        r.y + r.h,
    );
    pb.line_to(r.x + rad, r.y + r.h);
    pb.cubic_to(
        r.x + rad * 0.45,
        r.y + r.h,
        r.x,
        r.y + r.h - rad * 0.45,
        r.x,
        r.y + r.h - rad,
    );
    pb.line_to(r.x, r.y + rad);
    pb.cubic_to(
        r.x,
        r.y + rad * 0.45,
        r.x + rad * 0.45,
        r.y,
        r.x + rad,
        r.y,
    );
    pb.close();
    pb.finish()
}

fn fill_rr(pm: &mut Pixmap, r: RectF, rad: f32, c: Rgba) {
    if let Some(p) = round_rect(r, rad) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(c.r, c.g, c.b, c.a));
        paint.anti_alias = true;
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn stroke_rr(pm: &mut Pixmap, r: RectF, rad: f32, c: Rgba, w: f32) {
    if let Some(p) = round_rect(r, rad) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(c.r, c.g, c.b, c.a));
        paint.anti_alias = true;
        pm.stroke_path(
            &p,
            &paint,
            &Stroke {
                width: w,
                ..Stroke::default()
            },
            Transform::identity(),
            None,
        );
    }
}

fn fill_circle(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: Rgba) {
    if let Some(p) = PathBuilder::from_circle(cx, cy, r) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(c.r, c.g, c.b, c.a));
        paint.anti_alias = true;
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn stroke_circle(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: Rgba, w: f32) {
    if let Some(p) = PathBuilder::from_circle(cx, cy, r) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(c.r, c.g, c.b, c.a));
        paint.anti_alias = true;
        pm.stroke_path(
            &p,
            &paint,
            &Stroke {
                width: w,
                ..Stroke::default()
            },
            Transform::identity(),
            None,
        );
    }
}

fn draw_line(pm: &mut Pixmap, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgba, w: f32) {
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
    if let Some(p) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(c.r, c.g, c.b, c.a));
        paint.anti_alias = true;
        pm.stroke_path(
            &p,
            &paint,
            &Stroke {
                width: w,
                line_cap: LineCap::Round,
                ..Stroke::default()
            },
            Transform::identity(),
            None,
        );
    }
}

fn cubic_pt(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), t: f32) -> (f32, f32) {
    let mt = 1.0 - t;
    let mt2 = mt * mt;
    let t2 = t * t;
    (
        mt2 * mt * p0.0 + 3.0 * mt2 * t * p1.0 + 3.0 * mt * t2 * p2.0 + t2 * t * p3.0,
        mt2 * mt * p0.1 + 3.0 * mt2 * t * p1.1 + 3.0 * mt * t2 * p2.1 + t2 * t * p3.1,
    )
}

fn cubic_tan(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), t: f32) -> (f32, f32) {
    let mt = 1.0 - t;
    (
        3.0 * mt * mt * (p1.0 - p0.0)
            + 6.0 * mt * t * (p2.0 - p1.0)
            + 3.0 * t * t * (p3.0 - p2.0),
        3.0 * mt * mt * (p1.1 - p0.1)
            + 6.0 * mt * t * (p2.1 - p1.1)
            + 3.0 * t * t * (p3.1 - p2.1),
    )
}

/// Draws a large hero cursor silhouette anchored precisely at its tip `(tx, ty)`.
fn draw_hero_cursor(
    pm: &mut Pixmap,
    shape: CursorShape,
    tx: f32,
    ty: f32,
    scale: f32,
    angle_deg: f32,
    col: Rgba,
) {
    let xf = Transform::identity()
        .pre_translate(tx, ty)
        .pre_rotate(angle_deg)
        .pre_scale(scale, scale);

    let mut fill = Paint::default();
    fill.set_color(Color::from_rgba8(col.r, col.g, col.b, col.a));
    fill.anti_alias = true;

    match shape {
        CursorShape::Ring => {
            if let Some(p) = PathBuilder::from_circle(0.0, 0.0, 34.0) {
                pm.stroke_path(
                    &p,
                    &fill,
                    &Stroke {
                        width: 7.0,
                        ..Stroke::default()
                    },
                    xf,
                    None,
                );
            }
            if let Some(d) = PathBuilder::from_circle(0.0, 0.0, 8.0) {
                pm.fill_path(&d, &fill, FillRule::Winding, xf, None);
            }
        }
        CursorShape::Cross => {
            let mut pb = PathBuilder::new();
            pb.move_to(0.0, -38.0);
            pb.line_to(0.0, -14.0);
            pb.move_to(0.0, 14.0);
            pb.line_to(0.0, 38.0);
            pb.move_to(-38.0, 0.0);
            pb.line_to(-14.0, 0.0);
            pb.move_to(14.0, 0.0);
            pb.line_to(38.0, 0.0);
            if let Some(p) = pb.finish() {
                pm.stroke_path(
                    &p,
                    &fill,
                    &Stroke {
                        width: 6.0,
                        line_cap: LineCap::Round,
                        ..Stroke::default()
                    },
                    xf,
                    None,
                );
            }
            if let Some(d) = PathBuilder::from_circle(0.0, 0.0, 5.5) {
                pm.fill_path(&d, &fill, FillRule::Winding, xf, None);
            }
        }
        _ => {
            let mut pb = PathBuilder::new();
            match shape {
                CursorShape::Classic | CursorShape::Hollow | CursorShape::Custom => {
                    pb.move_to(0.0, 0.0);
                    pb.line_to(0.0, 88.0);
                    pb.line_to(22.5, 67.5);
                    pb.line_to(38.5, 96.0);
                    pb.line_to(51.0, 89.5);
                    pb.line_to(35.0, 61.0);
                    pb.line_to(64.0, 58.0);
                    pb.close();
                }
                CursorShape::Soft => {
                    pb.move_to(0.0, 6.0);
                    pb.cubic_to(0.0, -1.0, 8.0, -4.0, 14.0, 1.0);
                    pb.line_to(62.0, 42.0);
                    pb.cubic_to(68.0, 47.0, 65.0, 57.0, 57.0, 58.0);
                    pb.line_to(35.0, 61.0);
                    pb.line_to(48.0, 85.0);
                    pb.cubic_to(51.0, 90.0, 49.0, 96.0, 43.0, 98.0);
                    pb.cubic_to(37.0, 100.0, 31.0, 98.0, 28.0, 92.0);
                    pb.line_to(16.0, 69.0);
                    pb.line_to(3.0, 81.0);
                    pb.cubic_to(-2.0, 86.0, -8.0, 82.0, -8.0, 75.0);
                    pb.close();
                }
                CursorShape::Jet => {
                    pb.move_to(0.0, 0.0);
                    pb.line_to(74.0, 40.0);
                    pb.line_to(38.0, 49.0);
                    pb.line_to(29.0, 86.0);
                    pb.close();
                }
                CursorShape::Drop => {
                    pb.move_to(0.0, 2.0);
                    pb.cubic_to(30.0, 2.0, 64.0, 16.0, 70.0, 42.0);
                    pb.cubic_to(76.0, 65.0, 58.0, 84.0, 36.0, 78.0);
                    pb.cubic_to(12.0, 71.0, -1.0, 33.0, 0.0, 2.0);
                    pb.close();
                }
                CursorShape::Pixel | CursorShape::PixelMorph => {
                    let pts = [
                        (0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (20.0, 10.0),
                        (20.0, 20.0), (30.0, 20.0), (30.0, 30.0), (40.0, 30.0),
                        (40.0, 40.0), (50.0, 40.0), (50.0, 50.0), (60.0, 50.0),
                        (60.0, 60.0), (36.0, 60.0), (36.0, 70.0), (46.0, 70.0),
                        (46.0, 88.0), (36.0, 88.0), (36.0, 96.0), (26.0, 96.0),
                        (26.0, 78.0), (18.0, 78.0), (18.0, 68.0), (10.0, 68.0),
                        (10.0, 78.0), (0.0, 78.0),
                    ];
                    pb.move_to(pts[0].0, pts[0].1);
                    for &(px, py) in &pts[1..] {
                        pb.line_to(px, py);
                    }
                    pb.close();
                }
                _ => {}
            }
            if let Some(p) = pb.finish() {
                if shape == CursorShape::Hollow {
                    pm.stroke_path(
                        &p,
                        &fill,
                        &Stroke {
                            width: 5.5,
                            line_join: LineJoin::Round,
                            ..Stroke::default()
                        },
                        xf,
                        None,
                    );
                } else {
                    pm.fill_path(&p, &fill, FillRule::Winding, xf, None);
                }
            }
        }
    }
}

/// Draws a clean 44×44 shelf icon centered at `(cx, cy)` (matching Stitch's shared baseline shelf).
fn draw_shelf_icon(pm: &mut Pixmap, shape: CursorShape, cx: f32, cy: f32, col: Rgba) {
    let xf = Transform::identity().pre_translate(cx - 22.0, cy - 22.0);
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(col.r, col.g, col.b, col.a));
    paint.anti_alias = true;

    match shape {
        CursorShape::Classic => {
            let mut pb = PathBuilder::new();
            pb.move_to(10.0, 5.0);
            pb.line_to(10.0, 35.0);
            pb.line_to(18.2, 27.5);
            pb.line_to(23.8, 38.5);
            pb.line_to(28.5, 36.2);
            pb.line_to(22.9, 25.2);
            pb.line_to(33.5, 24.2);
            pb.close();
            if let Some(p) = pb.finish() {
                pm.fill_path(&p, &paint, FillRule::Winding, xf, None);
            }
        }
        CursorShape::Soft => {
            let mut pb = PathBuilder::new();
            pb.move_to(11.5, 7.5);
            pb.cubic_to(11.5, 5.4, 13.9, 4.2, 15.6, 5.5);
            pb.line_to(33.6, 19.6);
            pb.cubic_to(35.5, 21.1, 34.6, 24.1, 32.2, 24.4);
            pb.line_to(24.2, 25.4);
            pb.line_to(28.6, 33.9);
            pb.cubic_to(29.4, 35.4, 28.8, 37.2, 27.3, 38.0);
            pb.line_to(25.4, 39.0);
            pb.cubic_to(23.9, 39.8, 22.1, 39.2, 21.3, 37.7);
            pb.line_to(16.9, 29.2);
            pb.line_to(12.5, 33.3);
            pb.cubic_to(11.2, 34.5, 9.1, 33.6, 9.1, 31.8);
            pb.close();
            if let Some(p) = pb.finish() {
                pm.fill_path(&p, &paint, FillRule::Winding, xf, None);
            }
        }
        CursorShape::Jet => {
            let mut pb = PathBuilder::new();
            pb.move_to(22.0, 4.0);
            pb.line_to(38.0, 35.0);
            pb.line_to(27.0, 29.5);
            pb.line_to(22.0, 36.0);
            pb.line_to(17.0, 29.5);
            pb.line_to(6.0, 35.0);
            pb.close();
            if let Some(p) = pb.finish() {
                pm.fill_path(&p, &paint, FillRule::Winding, xf, None);
            }
        }
        CursorShape::Hollow => {
            let mut outer = PathBuilder::new();
            outer.move_to(8.5, 3.5);
            outer.line_to(8.5, 37.5);
            outer.line_to(17.5, 29.5);
            outer.line_to(23.5, 40.5);
            outer.line_to(30.5, 37.0);
            outer.line_to(24.5, 26.0);
            outer.line_to(36.0, 24.8);
            outer.close();
            if let Some(p) = outer.finish() {
                let mut halo = Paint::default();
                halo.set_color(Color::from_rgba8(col.r, col.g, col.b, (col.a as f32 * 0.24) as u8));
                halo.anti_alias = true;
                pm.stroke_path(
                    &p,
                    &halo,
                    &Stroke {
                        width: 1.4,
                        line_join: LineJoin::Round,
                        ..Stroke::default()
                    },
                    xf,
                    None,
                );
            }
            let mut inner = PathBuilder::new();
            inner.move_to(11.0, 7.5);
            inner.line_to(11.0, 33.5);
            inner.line_to(18.2, 26.8);
            inner.line_to(23.5, 36.8);
            inner.line_to(27.5, 34.8);
            inner.line_to(22.2, 24.8);
            inner.line_to(31.5, 23.8);
            inner.close();
            if let Some(p) = inner.finish() {
                pm.stroke_path(
                    &p,
                    &paint,
                    &Stroke {
                        width: 2.3,
                        line_join: LineJoin::Round,
                        ..Stroke::default()
                    },
                    xf,
                    None,
                );
            }
        }
        CursorShape::Drop => {
            let mut pb = PathBuilder::new();
            pb.move_to(14.0, 5.0);
            pb.cubic_to(14.0, 5.0, 33.0, 17.5, 33.0, 27.5);
            pb.cubic_to(33.0, 34.4, 27.5, 39.5, 21.0, 39.5);
            pb.cubic_to(14.5, 39.5, 10.0, 34.4, 10.0, 27.5);
            pb.cubic_to(10.0, 20.5, 14.0, 5.0, 14.0, 5.0);
            pb.close();
            if let Some(p) = pb.finish() {
                pm.fill_path(&p, &paint, FillRule::Winding, xf, None);
            }
        }
        CursorShape::Ring => {
            if let Some(p) = PathBuilder::from_circle(22.0, 22.0, 13.5) {
                pm.stroke_path(
                    &p,
                    &paint,
                    &Stroke {
                        width: 3.1,
                        ..Stroke::default()
                    },
                    xf,
                    None,
                );
            }
            if let Some(d) = PathBuilder::from_circle(22.0, 22.0, 3.2) {
                pm.fill_path(&d, &paint, FillRule::Winding, xf, None);
            }
        }
        CursorShape::Cross => {
            let mut pb = PathBuilder::new();
            pb.move_to(22.0, 5.0);
            pb.line_to(22.0, 14.5);
            pb.move_to(22.0, 29.5);
            pb.line_to(22.0, 39.0);
            pb.move_to(5.0, 22.0);
            pb.line_to(14.5, 22.0);
            pb.move_to(29.5, 22.0);
            pb.line_to(39.0, 22.0);
            if let Some(p) = pb.finish() {
                pm.stroke_path(
                    &p,
                    &paint,
                    &Stroke {
                        width: 2.6,
                        line_cap: LineCap::Round,
                        ..Stroke::default()
                    },
                    xf,
                    None,
                );
            }
            if let Some(d) = PathBuilder::from_circle(22.0, 22.0, 2.3) {
                pm.fill_path(&d, &paint, FillRule::Winding, xf, None);
            }
        }
        CursorShape::PixelMorph => {
            // Crisp pixel arrow silhouette + bright expanding pixel squares (morphing motif!)
            let pts = [
                (9.0, 6.0), (13.0, 6.0), (13.0, 10.0), (17.0, 10.0), (17.0, 14.0),
                (21.0, 14.0), (21.0, 18.0), (25.0, 18.0), (25.0, 22.0), (29.0, 22.0),
                (29.0, 26.0), (21.0, 26.0), (21.0, 30.0), (24.0, 30.0), (24.0, 37.0),
                (19.0, 37.0), (19.0, 31.0), (15.0, 31.0), (15.0, 27.0), (13.0, 27.0),
                (13.0, 31.0), (9.0, 31.0),
            ];
            let mut pb = PathBuilder::new();
            pb.move_to(pts[0].0, pts[0].1);
            for &(px, py) in &pts[1..] {
                pb.line_to(px, py);
            }
            pb.close();
            if let Some(p) = pb.finish() {
                pm.fill_path(&p, &paint, FillRule::Winding, xf, None);
            }
            // Detached pixel blocks showing pixel-by-pixel build/stretch
            for &(bx, by, bs) in &[(31.0, 10.0, 3.8), (34.0, 16.0, 3.2), (28.0, 32.0, 3.6), (34.0, 28.0, 2.8)] {
                if let Some(rect) = tiny_skia::Rect::from_xywh(bx, by, bs, bs) {
                    let bp = PathBuilder::from_rect(rect);
                    pm.fill_path(&bp, &paint, FillRule::Winding, xf, None);
                }
            }
        }
        CursorShape::Pixel | CursorShape::Custom => {
            let pts = [
                (10.0, 6.0), (13.0, 6.0), (13.0, 9.0), (16.0, 9.0), (16.0, 12.0),
                (19.0, 12.0), (19.0, 15.0), (22.0, 15.0), (22.0, 18.0), (25.0, 18.0),
                (25.0, 21.0), (28.0, 21.0), (28.0, 24.0), (31.0, 24.0), (31.0, 27.0),
                (23.0, 27.0), (23.0, 30.0), (26.0, 30.0), (26.0, 36.0), (23.0, 36.0),
                (23.0, 39.0), (20.0, 39.0), (20.0, 33.0), (17.0, 33.0), (17.0, 30.0),
                (14.0, 30.0), (14.0, 33.0), (10.0, 33.0),
            ];
            let mut pb = PathBuilder::new();
            pb.move_to(pts[0].0, pts[0].1);
            for &(px, py) in &pts[1..] {
                pb.line_to(px, py);
            }
            pb.close();
            if let Some(p) = pb.finish() {
                pm.fill_path(&p, &paint, FillRule::Winding, xf, None);
            }
        }
    }
}

/// Small sun/moon glyph in the top-right floating header.
fn draw_mode_glyph(pm: &mut Pixmap, cx: f32, cy: f32, dark_deck: bool, col: Rgba) {
    if dark_deck {
        // Moon crescent
        if let Some(p) = PathBuilder::from_circle(cx, cy, 5.2) {
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(col.r, col.g, col.b, col.a));
            paint.anti_alias = true;
            pm.stroke_path(
                &p,
                &paint,
                &Stroke {
                    width: 1.4,
                    ..Stroke::default()
                },
                Transform::identity(),
                None,
            );
        }
        fill_circle(pm, cx + 2.5, cy - 2.0, 3.0, Rgba::new(9, 10, 13, 255));
    } else {
        stroke_circle(pm, cx, cy, 3.2, col, 1.4);
        for i in 0..8 {
            let a = (i as f32) * std::f32::consts::FRAC_PI_4;
            let (s, c) = a.sin_cos();
            draw_line(
                pm,
                cx + c * 5.2,
                cy + s * 5.2,
                cx + c * 6.8,
                cy + s * 6.8,
                col,
                1.3,
            );
        }
    }
}

/// Small tray download-arrow icon matching Stitch top-right window controls.
fn draw_tray_glyph(pm: &mut Pixmap, cx: f32, cy: f32, col: Rgba) {
    draw_line(pm, cx, cy - 4.0, cx, cy + 1.5, col, 1.35);
    draw_line(pm, cx - 2.6, cy - 0.8, cx, cy + 1.8, col, 1.35);
    draw_line(pm, cx + 2.6, cy - 0.8, cx, cy + 1.8, col, 1.35);
    draw_line(pm, cx - 4.0, cy + 3.8, cx + 4.0, cy + 3.8, col, 1.35);
}

// Floating Stage header controls
const MODE_BTN: RectF = RectF::new(726.0, 16.0, 28.0, 28.0);
fn accent_dot_rect(i: usize) -> RectF {
    RectF::new(766.0 + i as f32 * 22.0, 18.0, 20.0, 24.0)
}
const MIN_BTN: RectF = RectF::new(840.0, 14.0, 32.0, 32.0);
const HIDE_BTN: RectF = RectF::new(876.0, 14.0, 32.0, 32.0);
const CLOSE_BTN: RectF = RectF::new(912.0, 14.0, 32.0, 32.0);

// Bottom-left Pause button on Stage + Compare switch & Preset selector above it
const COMPARE_SW: RectF = RectF::new(28.0, 314.0, 88.0, 24.0);
const PRESET_CAPSULE: RectF = RectF::new(128.0, 314.0, 198.0, 24.0);
fn preset_pill_rect(i: usize) -> RectF {
    let widths = [56.0, 74.0, 60.0];
    let mut x = PRESET_CAPSULE.x + 2.0;
    for j in 0..i {
        x += widths[j] + 2.0;
    }
    RectF::new(x, PRESET_CAPSULE.y + 2.0, widths[i], 20.0)
}
const PAUSE_BTN: RectF = RectF::new(98.0, 348.0, 26.0, 26.0);

// Centered segmented tab pill straddling y = 392
const TAB_PILL_RECT: RectF = RectF::new(330.0, 372.0, 300.0, 40.0);
fn tab_rect(i: usize) -> RectF {
    let widths = [68.0, 64.0, 68.0, 84.0];
    let mut x = TAB_PILL_RECT.x + 4.0;
    for j in 0..i {
        x += widths[j] + 2.6;
    }
    RectF::new(x, TAB_PILL_RECT.y + 4.0, widths[i], 32.0)
}

// Stage interactive area (excludes header, bottom Compare/Preset row & status bar)
const STAGE_INTERACT: RectF = RectF::new(16.0, 56.0, 928.0, 248.0);

// System Stage: 6 physical keycaps
fn keycap_rect(i: usize) -> RectF {
    let widths = [160.0, 88.0, 88.0, 88.0, 88.0, 88.0];
    let gap = 16.0;
    let total: f32 = widths.iter().sum::<f32>() + gap * 5.0; // 680
    let mut x = (UI_W as f32 - total) / 2.0; // 140
    for j in 0..i {
        x += widths[j] + gap;
    }
    RectF::new(x, 140.0, widths[i], 82.0)
}

// Look Deck (9 silhouettes evenly spaced across a single baseline row)
fn shelf_rect(i: usize) -> RectF {
    let pad = 32.0;
    let cw = (UI_W as f32 - pad * 2.0) / 9.0;
    RectF::new(pad + i as f32 * cw, 434.0, cw, 92.0)
}
fn theme_swatch_rect(i: usize) -> RectF {
    RectF::new(40.0 + i as f32 * 20.0, 568.0, 24.0, 24.0)
}
const RULER_HIT: RectF = RectF::new(358.0, 560.0, 200.0, 36.0);
const RULER_TRACK: RectF = RectF::new(362.0, 568.0, 192.0, 22.0);
fn look_link_rect(i: usize) -> RectF {
    match i {
        0 => RectF::new(700.0, 564.0, 86.0, 30.0), // Custom PNG
        1 => RectF::new(790.0, 564.0, 80.0, 30.0), // Open folder
        _ => RectF::new(874.0, 564.0, 52.0, 30.0), // Reload
    }
}

// Feel Deck: 4 pill rows on left + 6 switches on right
fn feel_pill_rect(group: usize, idx: usize) -> RectF {
    let y = 444.0 + group as f32 * 40.0;
    let x0 = 132.0;
    let widths: &[f32] = match group {
        0 => &[74.0, 96.0, 68.0],             // Natural | Gentle lean | Glider
        1 => &[76.0, 72.0, 60.0, 72.0],       // Contrail | Ribbon | Dots | Ghosts
        2 => &[72.0, 64.0, 78.0, 66.0],       // Sparks | Stars | Confetti | Rings
        _ => &[54.0, 64.0, 92.0],             // Off | Halo | Focus lens
    };
    let mut x = x0;
    for j in 0..idx {
        x += widths[j] + 8.0;
    }
    RectF::new(x, y, widths[idx], 28.0)
}
fn feel_switch_rect(i: usize) -> RectF {
    RectF::new(708.0, 434.0 + i as f32 * 30.0, 212.0, 24.0)
}

// Tune Deck: 6 vertical faders
fn fader_col_cx(i: usize) -> f32 {
    let pad = 40.0;
    let cw = (UI_W as f32 - pad * 2.0) / 6.0;
    pad + cw * (i as f32 + 0.5)
}
fn fader_hit_rect(i: usize) -> RectF {
    let cx = fader_col_cx(i);
    RectF::new(cx - 32.0, 468.0, 64.0, 114.0)
}

// System Deck: 3 switches on left + 4 pill action buttons on right
fn sys_switch_rect(i: usize) -> RectF {
    RectF::new(40.0, 456.0 + i as f32 * 38.0, 250.0, 28.0)
}
fn sys_btn_rect(i: usize) -> RectF {
    let widths = [142.0, 112.0, 126.0, 134.0];
    let gap = 10.0;
    let total: f32 = widths.iter().sum::<f32>() + gap * 3.0; // 544
    let mut x = UI_W as f32 - 40.0 - total;
    for j in 0..i {
        x += widths[j] + gap;
    }
    RectF::new(x, 492.0, widths[i], 38.0)
}

pub struct SettingsUi {
    pub hwnd: HWND,
    pub visible: bool,
    tab: Tab,
    compare_on: bool,
    active_preset: Option<usize>, // 0=Subtle, 1=Cinematic, 2=Playful
    hover_x: f32,
    hover_y: f32,
    hovering_stage: bool,
    live_phys: CursorPhysics,
    live_click_pt: (f32, f32),
    preview_morph_idx: usize,
    keycap_flash: Option<(usize, f32)>,
    dragging: Option<usize>, // 0=size ruler, 1..=6=vertical faders
    anim_t: f32,
    update_status: UpdateStatus,
    update_rx: Option<std::sync::mpsc::Receiver<UpdateStatus>>,
    status_note: Option<String>,
    pixmap: Pixmap,
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    old_obj: HGDIOBJ,
    bits_ptr: *mut core::ffi::c_void,
    f_brand: HFONT,
    f_readout: HFONT,
    f_fader: HFONT,
    f_key_lg: HFONT,
    f_key_sm: HFONT,
    f_tab: HFONT,
    f_bold_sm: HFONT,
    f_btn: HFONT,
    f_sub: HFONT,
    f_tiny: HFONT,
}

unsafe extern "system" fn ui_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE => {
            if let Ok(mut f) = CLOSE_FLAG.lock() {
                *f = true;
            }
            return LRESULT(0);
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if msg == WM_LBUTTONDOWN && y <= 54 && x <= 718 {
                let _ = ReleaseCapture();
                let _ = SendMessageW(hwnd, WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), LPARAM(0));
                return LRESULT(0);
            }
            if let Ok(mut q) = EVENTS.lock() {
                q.push((msg, x, y));
            }
            return LRESULT(0);
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn centered_position() -> (i32, i32) {
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(hmon, &mut mi).as_bool() {
        let wa = mi.rcWork;
        return (
            wa.left + ((wa.right - wa.left) - UI_W) / 2,
            wa.top + ((wa.bottom - wa.top) - UI_H) / 2,
        );
    }
    (220, 120)
}

impl SettingsUi {
    pub unsafe fn new(hinstance: HINSTANCE, start_visible: bool) -> Self {
        let class_name = wide("SmoothCursorV4StudioClass");
        let icon_big = LoadImageW(hinstance, PCWSTR(1 as *const u16), IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR)
            .ok()
            .map(|h| HICON(h.0));
        let icon_small = LoadImageW(hinstance, PCWSTR(1 as *const u16), IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR)
            .ok()
            .map(|h| HICON(h.0));

        let wc = WNDCLASSW {
            lpfnWndProc: Some(ui_wnd_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: icon_big.unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let (sx, sy) = centered_position();
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(wide("Smooth Cursor").as_ptr()),
            WS_POPUP,
            sx,
            sy,
            UI_W,
            UI_H,
            None,
            None,
            hinstance,
            None,
        )
        .expect("Failed to create Smooth Cursor UI");

        if let Some(ico) = icon_big {
            let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(ico.0 as isize));
        }
        if let Some(ico) = icon_small {
            let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(ico.0 as isize));
        }
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        let rgn = CreateRoundRectRgn(0, 0, UI_W + 1, UI_H + 1, 28, 28);
        let _ = SetWindowRgn(hwnd, rgn, true);
        let _ = ShowWindow(hwnd, if start_visible { SW_SHOW } else { SW_HIDE });

        let screen_dc = GetDC(hwnd);
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: UI_W,
                biHeight: -UI_H,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mem_bmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0).unwrap();
        let old_obj = SelectObject(mem_dc, mem_bmp);
        let _ = ReleaseDC(hwnd, screen_dc);

        let face = wide("Segoe UI");
        let mk = |h: i32, w: i32| {
            CreateFontW(h, 0, 0, 0, w, 0, 0, 0, 0, 0, 0, 0, 0, PCWSTR(face.as_ptr()))
        };

        Self {
            hwnd,
            visible: start_visible,
            tab: Tab::Look,
            compare_on: true,
            active_preset: Some(1),
            hover_x: -100.0,
            hover_y: -100.0,
            hovering_stage: false,
            live_phys: CursorPhysics::new(610.0, 132.0),
            live_click_pt: (610.0, 132.0),
            preview_morph_idx: 0,
            keycap_flash: None,
            dragging: None,
            anim_t: 0.0,
            update_status: UpdateStatus::Idle,
            update_rx: None,
            status_note: None,
            pixmap: Pixmap::new(UI_W as u32, UI_H as u32).unwrap(),
            mem_dc,
            mem_bmp,
            old_obj,
            bits_ptr,
            f_brand: mk(-14, FW_SEMIBOLD.0 as i32),
            f_readout: mk(-24, FW_SEMIBOLD.0 as i32),
            f_fader: mk(-18, FW_SEMIBOLD.0 as i32),
            f_key_lg: mk(-22, FW_SEMIBOLD.0 as i32),
            f_key_sm: mk(-16, FW_SEMIBOLD.0 as i32),
            f_tab: mk(-13, FW_SEMIBOLD.0 as i32),
            f_bold_sm: mk(-12, FW_BOLD.0 as i32),
            f_btn: mk(-13, FW_MEDIUM.0 as i32),
            f_sub: mk(-12, FW_MEDIUM.0 as i32),
            f_tiny: mk(-11, FW_NORMAL.0 as i32),
        }
    }

    pub unsafe fn is_stage_preview_active(&mut self) -> bool {
        if !self.visible || self.tab == Tab::System {
            self.hovering_stage = false;
            return false;
        }
        if self.hovering_stage {
            let mut pt = POINT::default();
            let mut wr = RECT::default();
            if GetCursorPos(&mut pt).is_ok() && GetWindowRect(self.hwnd, &mut wr).is_ok() {
                let lx = (pt.x - wr.left) as f32;
                let ly = (pt.y - wr.top) as f32;
                if !STAGE_INTERACT.contains(lx, ly) || TAB_PILL_RECT.contains(lx, ly) {
                    self.hovering_stage = false;
                }
            }
        }
        self.hovering_stage
    }

    pub unsafe fn set_visible(&mut self, show: bool) {
        self.visible = show;
        if show {
            let (sx, sy) = centered_position();
            let _ = SetWindowPos(
                self.hwnd,
                HWND::default(),
                sx,
                sy,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER,
            );
        }
        let _ = ShowWindow(self.hwnd, if show { SW_SHOW } else { SW_HIDE });
    }

    fn apply_preset(cfg: &mut AppSettings, idx: usize) {
        match idx {
            0 => {
                // Subtle
                cfg.lean = true;
                cfg.glider_rotate = false;
                cfg.response_speed = 0.90;
                cfg.trail_length = 0.25;
                cfg.glider_gravity = 1.25;
                cfg.glider_momentum = 0.65;
                cfg.click_bounce = 0.65;
                cfg.motion_blur = true;
                cfg.trail_style = TrailStyle::Contrail;
                cfg.ripples = true;
                cfg.sparks = false;
                cfg.idle_breath = false;
            }
            1 => {
                // Cinematic
                cfg.lean = false;
                cfg.glider_rotate = true;
                cfg.response_speed = 1.00;
                cfg.trail_length = 0.60;
                cfg.glider_gravity = 1.00;
                cfg.glider_momentum = 1.00;
                cfg.click_bounce = 1.00;
                cfg.motion_blur = true;
                cfg.trail_style = TrailStyle::Ribbon;
                cfg.ripples = true;
                cfg.sparks = true;
                cfg.particle_style = ParticleStyle::Sparks;
                cfg.idle_breath = true;
            }
            _ => {
                // Playful
                cfg.lean = false;
                cfg.glider_rotate = true;
                cfg.response_speed = 1.35;
                cfg.trail_length = 0.85;
                cfg.glider_gravity = 0.65;
                cfg.glider_momentum = 1.60;
                cfg.click_bounce = 1.55;
                cfg.motion_blur = true;
                cfg.trail_style = TrailStyle::Dots;
                cfg.ripples = true;
                cfg.sparks = true;
                cfg.particle_style = ParticleStyle::Confetti;
                cfg.idle_breath = true;
            }
        }
    }

    fn apply_slider(cfg: &mut AppSettings, idx: usize, frac: f32) {
        let f = frac.clamp(0.0, 1.0);
        match idx {
            0 => cfg.size_scale = 0.8 + f * 1.1,
            1 => cfg.response_speed = 0.3 + f * 1.7,
            2 => cfg.trail_length = 0.15 + f * 0.85,
            3 => cfg.glider_gravity = f * 2.0,
            4 => cfg.glider_momentum = 0.2 + f * 1.8,
            5 => cfg.click_bounce = 0.2 + f * 1.8,
            6 => cfg.snap_opacity = 0.15 + f * 0.85,
            _ => {}
        }
    }

    fn fader_frac(cfg: &AppSettings, idx: usize) -> f32 {
        match idx {
            0 => (cfg.response_speed - 0.3) / 1.7,
            1 => (cfg.trail_length - 0.15) / 0.85,
            2 => cfg.glider_gravity / 2.0,
            3 => (cfg.glider_momentum - 0.2) / 1.8,
            4 => (cfg.click_bounce - 0.2) / 1.8,
            _ => (cfg.snap_opacity - 0.15) / 0.85,
        }
        .clamp(0.0, 1.0)
    }

    pub unsafe fn process_events(
        &mut self,
        cfg: &mut AppSettings,
        themes: &[Theme],
        customs: &[CustomCursor],
    ) -> (UiAction, bool) {
        if let Ok(mut f) = CLOSE_FLAG.lock() {
            if *f {
                *f = false;
                return (UiAction::Quit, true);
            }
        }
        let batch: Vec<(u32, i32, i32)> = match EVENTS.lock() {
            Ok(mut q) => q.drain(..).collect(),
            Err(_) => Vec::new(),
        };
        let mut action = UiAction::None;
        let mut dirty = false;

        if let Some(rx) = &self.update_rx {
            if let Ok(st) = rx.try_recv() {
                self.update_status = st;
                self.status_note = None;
                self.update_rx = None;
                dirty = true;
            }
        }

        for (msg, ix, iy) in batch {
            let x = ix as f32;
            let y = iy as f32;
            match msg {
                WM_MOUSEMOVE => {
                    self.hover_x = x;
                    self.hover_y = y;
                    let on_stage = self.tab != Tab::System
                        && STAGE_INTERACT.contains(x, y)
                        && !TAB_PILL_RECT.contains(x, y);
                    if on_stage && !self.hovering_stage {
                        self.live_phys = CursorPhysics::new(x, y);
                        self.live_click_pt = (x, y);
                    }
                    self.hovering_stage = on_stage;
                    dirty = true;

                    if let Some(idx) = self.dragging {
                        if idx == 0 {
                            Self::apply_slider(cfg, 0, (x - RULER_TRACK.x) / RULER_TRACK.w);
                        } else {
                            let fr = fader_hit_rect(idx - 1);
                            let frac = 1.0 - (y - (fr.y + 6.0)) / (fr.h - 12.0);
                            Self::apply_slider(cfg, idx, frac);
                        }
                        action = UiAction::Changed;
                    }
                }
                WM_LBUTTONUP => {
                    self.dragging = None;
                    if self.hovering_stage {
                        self.live_phys.trigger_release(cfg);
                    }
                }
                WM_LBUTTONDOWN => {
                    dirty = true;

                    // Header floating controls
                    if MODE_BTN.contains(x, y) {
                        cfg.ui_dark = !cfg.ui_dark;
                        action = UiAction::Changed;
                        continue;
                    }
                    let mut hit_accent = false;
                    for i in 0..3 {
                        if accent_dot_rect(i).contains(x, y) {
                            cfg.ui_accent = i;
                            action = UiAction::Changed;
                            hit_accent = true;
                        }
                    }
                    if hit_accent {
                        continue;
                    }
                    if MIN_BTN.contains(x, y) {
                        let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
                        continue;
                    }
                    if HIDE_BTN.contains(x, y) {
                        return (UiAction::Hide, true);
                    }
                    if CLOSE_BTN.contains(x, y) {
                        return (UiAction::Quit, true);
                    }

                    // Bottom-left Compare switch + Motion Preset selector on Stage
                    if COMPARE_SW.contains(x, y) {
                        self.compare_on = !self.compare_on;
                        if self.compare_on {
                            self.tab = Tab::Look;
                        }
                        self.hovering_stage = false;
                        continue;
                    }
                    let mut hit_preset = false;
                    for i in 0..3 {
                        if preset_pill_rect(i).contains(x, y) {
                            Self::apply_preset(cfg, i);
                            self.active_preset = Some(i);
                            action = UiAction::Changed;
                            hit_preset = true;
                        }
                    }
                    if hit_preset {
                        continue;
                    }

                    // Bottom-left Pause button on Stage
                    if PAUSE_BTN.contains(x, y) {
                        cfg.enabled = !cfg.enabled;
                        action = UiAction::Changed;
                        continue;
                    }

                    // Centered segmented tab switch straddling the seam
                    let mut hit_tab = false;
                    for (i, t) in Tab::ALL.iter().enumerate() {
                        if tab_rect(i).contains(x, y) {
                            self.tab = *t;
                            self.hovering_stage = false;
                            self.dragging = None;
                            hit_tab = true;
                        }
                    }
                    if hit_tab {
                        continue;
                    }

                    // Interactive click ripple/particles on Stage (uses real CursorPhysics!)
                    if self.tab != Tab::System && STAGE_INTERACT.contains(x, y) {
                        self.live_click_pt = (x, y);
                        if cfg.shape == CursorShape::PixelMorph {
                            self.preview_morph_idx = (self.preview_morph_idx + 1) % 4;
                        }
                        self.live_phys.trigger_click(false, cfg);
                        continue;
                    }

                    match self.tab {
                        Tab::Look => {
                            for (i, s) in CursorShape::ALL.iter().enumerate() {
                                if shelf_rect(i).contains(x, y) {
                                    cfg.shape = *s;
                                    if *s == CursorShape::PixelMorph {
                                        self.compare_on = false;
                                    }
                                    action = UiAction::Changed;
                                }
                            }
                            let max_sw = themes.len().min(5);
                            for i in 0..max_sw {
                                if theme_swatch_rect(i).contains(x, y) {
                                    if i == 4 && themes.len() > 5 && cfg.theme_idx >= 4 {
                                        cfg.theme_idx = (cfg.theme_idx + 1) % themes.len();
                                    } else {
                                        cfg.theme_idx = i;
                                    }
                                    action = UiAction::Changed;
                                }
                            }
                            if RULER_HIT.contains(x, y) {
                                self.dragging = Some(0);
                                Self::apply_slider(cfg, 0, (x - RULER_TRACK.x) / RULER_TRACK.w);
                                action = UiAction::Changed;
                            }
                            if look_link_rect(0).contains(x, y) && !customs.is_empty() {
                                if cfg.shape == CursorShape::Custom {
                                    cfg.custom_cursor_idx = (cfg.custom_cursor_idx + 1) % customs.len();
                                } else {
                                    cfg.shape = CursorShape::Custom;
                                }
                                action = UiAction::Changed;
                            } else if look_link_rect(1).contains(x, y) {
                                safety::open_config_folder(&persistence::cursors_dir());
                            } else if look_link_rect(2).contains(x, y) {
                                return (UiAction::ReloadAssets, true);
                            }
                        }
                        Tab::Feel => {
                            // Row 0: Movement
                            for i in 0..3 {
                                if feel_pill_rect(0, i).contains(x, y) {
                                    cfg.glider_rotate = i == 2;
                                    cfg.lean = i == 1;
                                    self.active_preset = None;
                                    action = UiAction::Changed;
                                }
                            }
                            // Row 1: Trail
                            for (i, ts) in TrailStyle::ALL.iter().enumerate() {
                                if feel_pill_rect(1, i).contains(x, y) {
                                    cfg.trail_style = *ts;
                                    self.active_preset = None;
                                    action = UiAction::Changed;
                                }
                            }
                            // Row 2: Particles
                            for (i, ps) in ParticleStyle::ALL.iter().enumerate() {
                                if feel_pill_rect(2, i).contains(x, y) {
                                    cfg.particle_style = *ps;
                                    self.active_preset = None;
                                    action = UiAction::Changed;
                                }
                            }
                            // Row 3: Snap (Off | Halo | Focus lens)
                            for i in 0..3 {
                                if feel_pill_rect(3, i).contains(x, y) {
                                    match i {
                                        0 => cfg.smart_snap = false,
                                        1 => {
                                            cfg.smart_snap = true;
                                            cfg.snap_mode = SnapMode::Halo;
                                        }
                                        _ => {
                                            cfg.smart_snap = true;
                                            cfg.snap_mode = SnapMode::FocusLens;
                                        }
                                    }
                                    action = UiAction::Changed;
                                }
                            }
                            // Right 6 switches
                            for i in 0..6 {
                                if feel_switch_rect(i).contains(x, y) {
                                    match i {
                                        0 => cfg.motion_blur = !cfg.motion_blur,
                                        1 => cfg.ripples = !cfg.ripples,
                                        2 => cfg.sparks = !cfg.sparks,
                                        3 => cfg.idle_breath = !cfg.idle_breath,
                                        4 => cfg.smart_snap = !cfg.smart_snap,
                                        _ => cfg.find_on_shake = !cfg.find_on_shake,
                                    }
                                    action = UiAction::Changed;
                                }
                            }
                        }
                        Tab::Tune => {
                            for i in 0..6 {
                                let fr = fader_hit_rect(i);
                                if fr.contains(x, y) {
                                    self.dragging = Some(i + 1);
                                    self.active_preset = None;
                                    let frac = 1.0 - (y - (fr.y + 6.0)) / (fr.h - 12.0);
                                    Self::apply_slider(cfg, i + 1, frac);
                                    action = UiAction::Changed;
                                }
                            }
                        }
                        Tab::System => {
                            // Physical shortcut keycaps on Stage
                            for i in 0..6 {
                                if keycap_rect(i).contains(x, y) {
                                    self.keycap_flash = Some((i, 0.22));
                                    match i {
                                        0 => return (UiAction::Hide, true),
                                        1 => return (UiAction::Find, true),
                                        2 => {
                                            cfg.enabled = !cfg.enabled;
                                            action = UiAction::Changed;
                                        }
                                        3 => {
                                            cfg.shape = cfg.shape.next();
                                            action = UiAction::Changed;
                                        }
                                        4 if !themes.is_empty() => {
                                            cfg.theme_idx = (cfg.theme_idx + 1) % themes.len();
                                            action = UiAction::Changed;
                                        }
                                        5 => return (UiAction::Quit, true),
                                        _ => {}
                                    }
                                }
                            }
                            // 3 switches on left
                            if sys_switch_rect(0).contains(x, y) {
                                cfg.hide_native = !cfg.hide_native;
                                action = UiAction::Changed;
                            } else if sys_switch_rect(1).contains(x, y) {
                                cfg.game_auto_pause = !cfg.game_auto_pause;
                                action = UiAction::Changed;
                            } else if sys_switch_rect(2).contains(x, y) {
                                let want = !cfg.auto_start;
                                if safety::set_auto_start(want) {
                                    cfg.auto_start = want;
                                    self.status_note = Some(if want {
                                        "Auto-start ON · launches quietly in System Tray".into()
                                    } else {
                                        "Auto-start OFF · removed from Windows Startup".into()
                                    });
                                    action = UiAction::Changed;
                                } else {
                                    cfg.auto_start = safety::is_auto_start_enabled();
                                    self.status_note =
                                        Some("Could not update Windows Startup registry key".into());
                                }
                            }
                            // 4 pill action buttons on right
                            if sys_btn_rect(0).contains(x, y) {
                                self.status_note = None;
                                match self.update_status.clone() {
                                    UpdateStatus::Available { url, .. } if !url.is_empty() => {
                                        if updater::download_and_install(&url).is_ok() {
                                            return (UiAction::Quit, true);
                                        }
                                        self.update_status =
                                            UpdateStatus::Error("Download failed".into());
                                    }
                                    UpdateStatus::Checking => {}
                                    _ => {
                                        self.update_status = UpdateStatus::Checking;
                                        let (tx, rx) = std::sync::mpsc::channel();
                                        self.update_rx = Some(rx);
                                        std::thread::spawn(move || {
                                            let _ = tx.send(updater::check_latest_release());
                                        });
                                    }
                                }
                                dirty = true;
                            } else if sys_btn_rect(1).contains(x, y) {
                                safety::open_config_folder(&persistence::app_dir());
                            } else if sys_btn_rect(2).contains(x, y) {
                                *cfg = AppSettings::default();
                                let _ = safety::set_auto_start(false);
                                self.active_preset = None;
                                self.status_note =
                                    Some("Defaults restored (auto-start turned OFF)".into());
                                action = UiAction::Changed;
                            } else if sys_btn_rect(3).contains(x, y) {
                                return (UiAction::Quit, true);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        (action, dirty)
    }

    fn update_stage_animations(&mut self, cfg: &AppSettings, dt: f32) {
        self.anim_t += dt;
        if let Some((_, ref mut rem)) = self.keycap_flash {
            *rem -= dt;
            if *rem <= 0.0 {
                self.keycap_flash = None;
            }
        }

        if self.hovering_stage && self.tab != Tab::System {
            let state = if !cfg.enabled {
                CursorState::Wait
            } else if cfg.shape == CursorShape::PixelMorph {
                match self.preview_morph_idx {
                    1 => CursorState::ResizeH,
                    2 => CursorState::IBeam,
                    3 => CursorState::ResizeV,
                    _ => CursorState::Arrow,
                }
            } else {
                CursorState::Arrow
            };
            self.live_phys.update(self.hover_x, self.hover_y, state, cfg, dt);
        }
    }

    pub unsafe fn draw(
        &mut self,
        cfg: &AppSettings,
        themes: &[Theme],
        customs: &[CustomCursor],
        auto_pause_reason: Option<&str>,
        dt: f32,
    ) {
        if !self.visible {
            return;
        }
        self.update_stage_animations(cfg, dt.min(0.05));

        let pal = if cfg.ui_dark {
            PALETTE_STUDIO_DARK
        } else {
            PALETTE_STUDIO_LIGHT
        };
        let accent = ui_accent(cfg.ui_accent);
        let th = &themes[cfg.theme_idx.min(themes.len().saturating_sub(1))];

        // ZONE 1: Stage (#0C0D10)
        fill_rr(&mut self.pixmap, RectF::new(0.0, 0.0, UI_W as f32, STAGE_H), 0.0, pal.stage_bg);
        // ZONE 2: Deck (#F4F5F2 light / #14161B dark)
        fill_rr(
            &mut self.pixmap,
            RectF::new(0.0, STAGE_H, UI_W as f32, UI_H as f32 - STAGE_H),
            0.0,
            pal.deck_bg,
        );

        // Stage Hero Visual
        if self.hovering_stage && self.tab != Tab::System {
            let psc = (self.live_phys.scale / 1.2).clamp(0.55, 1.55);

            // Live trail matching user's exact Trail Style & Length!
            if cfg.motion_blur && self.live_phys.trail.len() > 1 {
                match cfg.trail_style {
                    TrailStyle::Dots => {
                        for (idx, tp) in self.live_phys.trail.iter().enumerate() {
                            if idx % 2 != 0 {
                                continue;
                            }
                            let a = tp.life.clamp(0.0, 1.0);
                            fill_circle(
                                &mut self.pixmap,
                                tp.world_x,
                                tp.world_y,
                                1.5 + a * 3.5,
                                accent.with_alpha(a * 0.85),
                            );
                        }
                    }
                    TrailStyle::Ribbon => {
                        let pts: Vec<_> = self.live_phys.trail.iter().collect();
                        for w in pts.windows(2) {
                            let a = w[1].life.clamp(0.0, 1.0);
                            draw_line(
                                &mut self.pixmap,
                                w[0].world_x,
                                w[0].world_y,
                                w[1].world_x,
                                w[1].world_y,
                                accent.with_alpha(a * 0.34),
                                2.0 + a * 12.0,
                            );
                            draw_line(
                                &mut self.pixmap,
                                w[0].world_x,
                                w[0].world_y,
                                w[1].world_x,
                                w[1].world_y,
                                accent.with_alpha(a * 0.9),
                                1.0 + a * 2.2,
                            );
                        }
                    }
                    TrailStyle::Contrail => {
                        let pts: Vec<_> = self.live_phys.trail.iter().collect();
                        for w in pts.windows(2) {
                            let a = w[1].life.clamp(0.0, 1.0);
                            draw_line(
                                &mut self.pixmap,
                                w[0].world_x,
                                w[0].world_y,
                                w[1].world_x,
                                w[1].world_y,
                                accent.with_alpha(a * 0.85),
                                1.2 + a * 2.6,
                            );
                        }
                    }
                    TrailStyle::Ghosts => {}
                }
            }

            // Live motion-blur ghosts matching exact lean/glider angle!
            if cfg.motion_blur {
                for g in &self.live_phys.ghosts {
                    let a = (g.life * 0.55).clamp(0.0, 0.42);
                    if a > 0.02 {
                        draw_hero_cursor(
                            &mut self.pixmap,
                            cfg.shape,
                            g.world_x,
                            g.world_y,
                            (g.scale / 1.2).clamp(0.55, 1.55),
                            g.angle_deg,
                            STAGE_WHITE.with_alpha(a),
                        );
                    }
                }
            }

            // Live click ripples
            for rp in &self.live_phys.ripples {
                let a = rp.life.clamp(0.0, 1.0);
                stroke_circle(
                    &mut self.pixmap,
                    self.live_click_pt.0,
                    self.live_click_pt.1,
                    rp.r,
                    accent.with_alpha(a * 0.85),
                    1.6,
                );
            }

            // Live click particles (Sparks / Stars / Confetti)
            for sp in &self.live_phys.sparks {
                let a = sp.life.clamp(0.0, 1.0);
                let px = self.live_click_pt.0 + sp.ox;
                let py = self.live_click_pt.1 + sp.oy;
                let col = if sp.is_secondary { STAGE_WHITE } else { accent }.with_alpha(a);
                match cfg.particle_style {
                    ParticleStyle::Stars => {
                        let r = 3.2 * a + 1.2;
                        draw_line(&mut self.pixmap, px - r, py, px + r, py, col, 1.5);
                        draw_line(&mut self.pixmap, px, py - r, px, py + r, col, 1.5);
                    }
                    ParticleStyle::Confetti => {
                        fill_rr(&mut self.pixmap, RectF::new(px - 2.6, py - 1.6, 5.2, 3.2), 1.0, col);
                    }
                    _ => {
                        fill_circle(&mut self.pixmap, px, py, 2.2 * a + 0.8, col);
                    }
                }
            }

            // Live hero cursor driven by REAL CursorPhysics (or Pixel Morph animated grid!)
            let draw_x = self.live_phys.cur_x + self.live_phys.float_x;
            let draw_y = self.live_phys.cur_y + self.live_phys.float_y;
            if cfg.shape == CursorShape::PixelMorph {
                let xf = Transform::identity()
                    .pre_translate(draw_x, draw_y)
                    .pre_rotate(self.live_phys.lean_deg);
                pixel_morph::render_pixel_morph(
                    &mut self.pixmap,
                    self.live_phys.prev_state,
                    self.live_phys.active_state,
                    self.live_phys.morph_t,
                    self.anim_t,
                    4.2 * (cfg.size_scale / 1.15).clamp(0.75, 1.45),
                    STAGE_WHITE,
                    Rgba::new(20, 24, 32, 255),
                    accent,
                    1.0,
                    xf,
                );
            } else {
                draw_hero_cursor(
                    &mut self.pixmap,
                    cfg.shape,
                    draw_x,
                    draw_y,
                    psc,
                    self.live_phys.lean_deg,
                    STAGE_WHITE,
                );
            }
        } else {
            match self.tab {
                Tab::Look if cfg.shape == CursorShape::PixelMorph && !self.compare_on => {
                    self.draw_stage_pixel_morph(cfg, accent)
                }
                Tab::Look if self.compare_on => self.draw_stage_compare(cfg, accent),
                Tab::Look => self.draw_stage_look(cfg, accent),
                Tab::Feel => self.draw_stage_feel(cfg, accent),
                Tab::Tune => self.draw_stage_tune(cfg, accent),
                Tab::System => self.draw_stage_system(pal, accent),
            }
        }

        // Top-left Split-Wing Logo
        {
            let lx = 28.0;
            let ly = 20.0;
            let mut lw = PathBuilder::new();
            lw.move_to(lx + 2.5, ly + 4.5);
            lw.line_to(lx + 9.5, ly + 10.0);
            lw.line_to(lx + 4.5, ly + 15.5);
            lw.close();
            if let Some(p) = lw.finish() {
                let mut fp = Paint::default();
                fp.set_color(Color::from_rgba8(STAGE_WHITE.r, STAGE_WHITE.g, STAGE_WHITE.b, 255));
                fp.anti_alias = true;
                self.pixmap.fill_path(&p, &fp, FillRule::Winding, Transform::identity(), None);
            }
            let mut rw = PathBuilder::new();
            rw.move_to(lx + 10.5, ly + 3.5);
            rw.line_to(lx + 17.5, ly + 10.0);
            rw.line_to(lx + 10.5, ly + 16.5);
            rw.line_to(lx + 12.5, ly + 10.0);
            rw.close();
            if let Some(p) = rw.finish() {
                let mut fp = Paint::default();
                fp.set_color(Color::from_rgba8(accent.r, accent.g, accent.b, 255));
                fp.anti_alias = true;
                self.pixmap.fill_path(&p, &fp, FillRule::Winding, Transform::identity(), None);
            }
        }

        // Top-right floating controls
        let mhov = MODE_BTN.contains(self.hover_x, self.hover_y);
        if mhov {
            fill_rr(&mut self.pixmap, MODE_BTN, 14.0, Rgba::new(255, 255, 255, 22));
        }
        draw_mode_glyph(
            &mut self.pixmap,
            MODE_BTN.x + 14.0,
            MODE_BTN.y + 14.0,
            cfg.ui_dark,
            if mhov { STAGE_WHITE } else { Rgba::new(244, 245, 242, 180) },
        );
        for i in 0..3 {
            let dr = accent_dot_rect(i);
            let col = ui_accent(i);
            let cx = dr.x + dr.w / 2.0;
            let cy = dr.y + dr.h / 2.0;
            if cfg.ui_accent == i {
                stroke_circle(&mut self.pixmap, cx, cy, 8.0, Rgba::new(255, 255, 255, 85), 1.6);
            }
            fill_circle(
                &mut self.pixmap,
                cx,
                cy,
                5.2,
                if cfg.ui_accent == i { col } else { col.with_alpha(0.76) },
            );
        }
        for (btn, kind) in [(MIN_BTN, 0), (HIDE_BTN, 1), (CLOSE_BTN, 2)] {
            let hov = btn.contains(self.hover_x, self.hover_y);
            if hov {
                fill_rr(
                    &mut self.pixmap,
                    btn,
                    7.0,
                    if kind == 2 {
                        CORAL.with_alpha(0.88)
                    } else {
                        Rgba::new(255, 255, 255, 26)
                    },
                );
            }
            let ic = if hov { STAGE_WHITE } else { Rgba::new(244, 245, 242, 175) };
            let cx = btn.x + btn.w / 2.0;
            let cy = btn.y + btn.h / 2.0;
            match kind {
                0 => draw_line(&mut self.pixmap, cx - 4.5, cy, cx + 4.5, cy, ic, 1.4),
                1 => draw_tray_glyph(&mut self.pixmap, cx, cy, ic),
                _ => {
                    draw_line(&mut self.pixmap, cx - 4.0, cy - 4.0, cx + 4.0, cy + 4.0, ic, 1.4);
                    draw_line(&mut self.pixmap, cx + 4.0, cy - 4.0, cx - 4.0, cy + 4.0, ic, 1.4);
                }
            }
        }

        // Bottom-left Compare switch + Motion Preset selector (above Running)
        let cmp_track = RectF::new(COMPARE_SW.x + 56.0, COMPARE_SW.y + 4.0, 28.0, 16.0);
        fill_rr(
            &mut self.pixmap,
            cmp_track,
            8.0,
            if self.compare_on {
                accent
            } else {
                Rgba::new(255, 255, 255, 38)
            },
        );
        fill_circle(
            &mut self.pixmap,
            if self.compare_on {
                cmp_track.x + 20.0
            } else {
                cmp_track.x + 8.0
            },
            cmp_track.y + 8.0,
            6.0,
            if self.compare_on {
                Rgba::new(12, 13, 16, 255)
            } else {
                STAGE_WHITE
            },
        );

        fill_rr(&mut self.pixmap, PRESET_CAPSULE, 12.0, Rgba::new(255, 255, 255, 16));
        stroke_rr(&mut self.pixmap, PRESET_CAPSULE, 12.0, Rgba::new(255, 255, 255, 22), 1.0);
        for i in 0..3 {
            let pr = preset_pill_rect(i);
            if self.active_preset == Some(i) {
                fill_rr(&mut self.pixmap, pr, 10.0, STAGE_WHITE);
            } else if pr.contains(self.hover_x, self.hover_y) {
                fill_rr(&mut self.pixmap, pr, 10.0, Rgba::new(255, 255, 255, 22));
            }
        }

        // Bottom-left Stage Status dot + Pause/Play circle
        let active = cfg.enabled && auto_pause_reason.is_none();
        fill_circle(
            &mut self.pixmap,
            32.0,
            361.0,
            4.0,
            if active { accent } else { accent.with_alpha(0.35) },
        );
        let phov = PAUSE_BTN.contains(self.hover_x, self.hover_y);
        fill_circle(
            &mut self.pixmap,
            PAUSE_BTN.x + 13.0,
            PAUSE_BTN.y + 13.0,
            13.0,
            Rgba::new(255, 255, 255, if phov { 48 } else { 26 }),
        );
        if cfg.enabled {
            fill_rr(&mut self.pixmap, RectF::new(PAUSE_BTN.x + 9.2, PAUSE_BTN.y + 8.5, 2.4, 9.0), 1.0, STAGE_WHITE);
            fill_rr(&mut self.pixmap, RectF::new(PAUSE_BTN.x + 14.4, PAUSE_BTN.y + 8.5, 2.4, 9.0), 1.0, STAGE_WHITE);
        } else {
            let mut pb = PathBuilder::new();
            pb.move_to(PAUSE_BTN.x + 10.5, PAUSE_BTN.y + 8.0);
            pb.line_to(PAUSE_BTN.x + 18.0, PAUSE_BTN.y + 13.0);
            pb.line_to(PAUSE_BTN.x + 10.5, PAUSE_BTN.y + 18.0);
            pb.close();
            if let Some(p) = pb.finish() {
                let mut fp = Paint::default();
                fp.set_color(Color::from_rgba8(STAGE_WHITE.r, STAGE_WHITE.g, STAGE_WHITE.b, 255));
                fp.anti_alias = true;
                self.pixmap.fill_path(&p, &fp, FillRule::Winding, Transform::identity(), None);
            }
        }

        // Centered Segmented Mode Switch straddling the seam (y = 392)
        // Soft layered shadow below pill
        fill_rr(
            &mut self.pixmap,
            RectF::new(TAB_PILL_RECT.x - 1.0, TAB_PILL_RECT.y + 6.0, TAB_PILL_RECT.w + 2.0, TAB_PILL_RECT.h + 2.0),
            21.0,
            Rgba::new(0, 0, 0, 42),
        );
        fill_rr(&mut self.pixmap, TAB_PILL_RECT, 20.0, pal.deck_bg);
        stroke_rr(&mut self.pixmap, TAB_PILL_RECT, 20.0, pal.deck_border, 1.0);
        for (i, t) in Tab::ALL.iter().enumerate() {
            let tr = tab_rect(i);
            if self.tab == *t {
                fill_rr(&mut self.pixmap, tr, 16.0, pal.pill_bg);
            } else if tr.contains(self.hover_x, self.hover_y) {
                fill_rr(&mut self.pixmap, tr, 16.0, pal.deck_subtle);
            }
        }

        // ZONE 2: Deck controls
        match self.tab {
            Tab::Look => self.draw_deck_look(cfg, themes, pal, accent),
            Tab::Feel => self.draw_deck_feel(cfg, pal),
            Tab::Tune => self.draw_deck_tune(cfg, pal, accent),
            Tab::System => self.draw_deck_system(cfg, pal),
        }

        // Subtle outer border for rounded window edge
        stroke_rr(
            &mut self.pixmap,
            RectF::new(0.5, 0.5, UI_W as f32 - 1.0, UI_H as f32 - 1.0),
            14.0,
            Rgba::new(255, 255, 255, 22),
            1.0,
        );

        // Atomic offscreen double-buffer blit (0% flicker!)
        let out_slice =
            std::slice::from_raw_parts_mut(self.bits_ptr as *mut u8, (UI_W * UI_H * 4) as usize);
        for (s, d) in self.pixmap.data().chunks_exact(4).zip(out_slice.chunks_exact_mut(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = 255;
        }

        let mdc = self.mem_dc;
        let _ = SetBkMode(mdc, TRANSPARENT);
        let txt = |font: HFONT, color: u32, text: &str, rect: RectF, flags| {
            let old = SelectObject(mdc, font);
            let _ = SetTextColor(mdc, COLORREF(color));
            let mut wr = rect.to_win_rect();
            let mut w = wide(text);
            let n = w.len() - 1;
            let _ = DrawTextW(mdc, &mut w[..n], &mut wr, flags | DT_NOPREFIX);
            SelectObject(mdc, old);
        };

        let c_st_pri = rgb_to_bgr(STAGE_WHITE);
        let c_st_mut = rgb_to_bgr(STAGE_MUTED);
        let c_key_txt = rgb_to_bgr(pal.keycap_text);
        let c_dk_pri = rgb_to_bgr(pal.deck_ink);
        let c_dk_mut = rgb_to_bgr(pal.deck_muted);
        let c_pill_txt = rgb_to_bgr(pal.pill_text);
        let c_btn_dark = rgb_to_bgr(Rgba::new(17, 18, 22, 255));

        // Header text
        txt(self.f_brand, c_st_pri, "Smooth Cursor", RectF::new(56.0, 18.0, 120.0, 24.0), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        txt(self.f_sub, c_st_mut, APP_VERSION, RectF::new(160.0, 19.0, 60.0, 22.0), DT_LEFT | DT_VCENTER | DT_SINGLELINE);

        // Compare switch & Preset labels on Stage
        let cmp_hov = COMPARE_SW.contains(self.hover_x, self.hover_y);
        txt(
            self.f_tiny,
            if cmp_hov || self.compare_on {
                c_st_pri
            } else {
                rgb_to_bgr(Rgba::new(244, 245, 242, 166))
            },
            "Compare",
            RectF::new(COMPARE_SW.x, COMPARE_SW.y, 54.0, 24.0),
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        for (i, lbl) in ["Subtle", "Cinematic", "Playful"].iter().enumerate() {
            let pr = preset_pill_rect(i);
            let sel = self.active_preset == Some(i);
            txt(
                self.f_tiny,
                if sel {
                    rgb_to_bgr(Rgba::new(12, 13, 16, 255))
                } else {
                    rgb_to_bgr(Rgba::new(244, 245, 242, 145))
                },
                lbl,
                pr,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // Compare Mode diagram labels (Windows vs Smooth Cursor)
        if !self.hovering_stage && self.tab == Tab::Look && cfg.shape == CursorShape::PixelMorph && !self.compare_on {
            let phase = (self.anim_t / 1.55) as usize % 4;
            let lbls = ["Arrow", "Stretch H (Resize)", "Text I-Beam (Shrink)", "Stretch V (Resize)"];
            for (i, lbl) in lbls.iter().enumerate() {
                txt(
                    self.f_tiny,
                    if i == phase { rgb_to_bgr(accent) } else { rgb_to_bgr(STAGE_MUTED) },
                    lbl,
                    RectF::new(220.0 + i as f32 * 136.0, 276.0, 128.0, 20.0),
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
        } else if !self.hovering_stage && self.tab == Tab::Look && self.compare_on {
            txt(
                self.f_tiny,
                rgb_to_bgr(Rgba::new(142, 148, 160, 255)),
                "Windows",
                RectF::new(370.0, 214.0, 80.0, 20.0),
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            txt(
                self.f_bold_sm,
                rgb_to_bgr(accent),
                "Smooth Cursor",
                RectF::new(690.0, 244.0, 104.0, 20.0),
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // Stage bottom status & hint
        let status_lbl = if !cfg.enabled {
            "Paused"
        } else if auto_pause_reason.is_some() {
            "Auto-paused"
        } else {
            "Running"
        };
        txt(self.f_sub, c_st_pri, status_lbl, RectF::new(43.0, 349.0, 60.0, 24.0), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        if self.tab != Tab::System {
            txt(self.f_sub, c_st_mut, "Move here to try it", RectF::new(760.0, 349.0, 172.0, 24.0), DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        }

        // System Stage Keycap labels
        if self.tab == Tab::System {
            let caps = [
                ("Ctrl+Alt+O", "Panel", true),
                ("F", "Find", false),
                ("P", "Pause", false),
                ("S", "Next shape", false),
                ("T", "Next theme", false),
                ("Q", "Quit", false),
            ];
            for (i, (key, lbl, small_key)) in caps.iter().enumerate() {
                let r = keycap_rect(i);
                let dy = if self.keycap_flash.map(|(k, _)| k) == Some(i) { 2.0 } else { 0.0 };
                txt(
                    if *small_key { self.f_key_sm } else { self.f_key_lg },
                    c_key_txt,
                    key,
                    RectF::new(r.x, r.y + dy, r.w, r.h - 4.0),
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                txt(
                    self.f_sub,
                    c_st_mut,
                    lbl,
                    RectF::new(r.x - 8.0, r.y + r.h + 10.0, r.w + 16.0, 20.0),
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
        }

        // Mode switch labels
        for (i, t) in Tab::ALL.iter().enumerate() {
            let tr = tab_rect(i);
            let active = self.tab == *t;
            txt(
                self.f_tab,
                if active { c_pill_txt } else { c_dk_mut },
                t.label(),
                tr,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // Deck text
        match self.tab {
            Tab::Look => {
                for (i, s) in CursorShape::ALL.iter().enumerate() {
                    let r = shelf_rect(i);
                    let active = cfg.shape == *s;
                    txt(
                        if active { self.f_bold_sm } else { self.f_tiny },
                        if active { c_dk_pri } else { c_dk_mut },
                        s.name(),
                        RectF::new(r.x - 4.0, r.y + 72.0, r.w + 8.0, 20.0),
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                }
                let max_sw = themes.len().min(5);
                let name_x = 40.0 + (max_sw as f32) * 20.0 + 18.0;
                txt(self.f_btn, c_dk_pri, &th.name, RectF::new(name_x, 568.0, 176.0, 24.0), DT_LEFT | DT_VCENTER | DT_SINGLELINE);

                txt(self.f_tiny, c_dk_mut, "0.80x", RectF::new(318.0, 572.0, 40.0, 18.0), DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
                txt(self.f_tiny, c_dk_mut, "1.90x", RectF::new(558.0, 572.0, 40.0, 18.0), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                txt(self.f_readout, c_dk_pri, &format!("{:.2}x", cfg.size_scale), RectF::new(604.0, 561.0, 80.0, 34.0), DT_RIGHT | DT_VCENTER | DT_SINGLELINE);

                let link_lbl = if cfg.shape == CursorShape::Custom && !customs.is_empty() {
                    customs[cfg.custom_cursor_idx % customs.len()].name.as_str()
                } else {
                    "Custom PNG"
                };
                for (i, lbl) in [link_lbl, "Open folder", "Reload"].iter().enumerate() {
                    let lr = look_link_rect(i);
                    let active = i == 0 && cfg.shape == CursorShape::Custom;
                    txt(
                        self.f_sub,
                        if active || lr.contains(self.hover_x, self.hover_y) { c_dk_pri } else { c_dk_mut },
                        lbl,
                        lr,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                }
            }
            Tab::Feel => {
                let row_labels = ["Movement", "Trail", "Particles", "Snap"];
                for (g, lbl) in row_labels.iter().enumerate() {
                    let y = 444.0 + g as f32 * 40.0;
                    txt(self.f_sub, c_dk_mut, lbl, RectF::new(40.0, y, 82.0, 28.0), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                }
                let trail_lbls = [
                    TrailStyle::Contrail.label(),
                    TrailStyle::Ribbon.label(),
                    TrailStyle::Dots.label(),
                    TrailStyle::Ghosts.label(),
                ];
                let part_lbls = [
                    ParticleStyle::Sparks.label(),
                    ParticleStyle::Stars.label(),
                    ParticleStyle::Confetti.label(),
                    ParticleStyle::Rings.label(),
                ];
                let groups: [(&[&str], usize); 4] = [
                    (&["Natural", "Gentle lean", "Glider"], if cfg.glider_rotate { 2 } else if cfg.lean { 1 } else { 0 }),
                    (&trail_lbls, TrailStyle::ALL.iter().position(|x| *x == cfg.trail_style).unwrap_or(0)),
                    (&part_lbls, ParticleStyle::ALL.iter().position(|x| *x == cfg.particle_style).unwrap_or(0)),
                    (&["Off", "Halo", "Focus lens"], if !cfg.smart_snap { 0 } else if cfg.snap_mode == SnapMode::FocusLens { 2 } else { 1 }),
                ];
                for (g, (labels, active_idx)) in groups.iter().enumerate() {
                    for (i, lbl) in labels.iter().enumerate() {
                        let r = feel_pill_rect(g, i);
                        txt(
                            self.f_sub,
                            if i == *active_idx { c_pill_txt } else { c_dk_mut },
                            lbl,
                            r,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                        );
                    }
                }
                let sw_labels = [
                    ("Motion trail", cfg.motion_blur),
                    ("Click ripples", cfg.ripples),
                    ("Click particles", cfg.sparks),
                    ("Idle breathing", cfg.idle_breath),
                    ("Smart snap", cfg.smart_snap),
                    ("Shake to find", cfg.find_on_shake),
                ];
                for (i, (lbl, on)) in sw_labels.iter().enumerate() {
                    let r = feel_switch_rect(i);
                    txt(
                        self.f_sub,
                        if *on { c_dk_pri } else { c_dk_mut },
                        lbl,
                        RectF::new(r.x, r.y, r.w - 40.0, r.h),
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                }
            }
            Tab::Tune => {
                let specs = [
                    ("Response", format!("{:.2}x", cfg.response_speed)),
                    ("Trail length", format!("{}%", (cfg.trail_length * 100.0).round() as u32)),
                    ("Gravity", format!("{:.2}x", cfg.glider_gravity)),
                    ("Momentum", format!("{:.2}x", cfg.glider_momentum)),
                    ("Click bounce", format!("{:.2}x", cfg.click_bounce)),
                    ("Snap glow", format!("{}%", (cfg.snap_opacity * 100.0).round() as u32)),
                ];
                for (i, (lbl, val)) in specs.iter().enumerate() {
                    let cx = fader_col_cx(i);
                    txt(self.f_fader, c_dk_pri, val, RectF::new(cx - 56.0, 434.0, 112.0, 26.0), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                    txt(self.f_sub, c_dk_mut, lbl, RectF::new(cx - 56.0, 588.0, 112.0, 22.0), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }
            }
            Tab::System => {
                let sw_labels = [
                    ("Hide Windows cursor", cfg.hide_native),
                    ("Pause in fullscreen games", cfg.game_auto_pause),
                    ("Start with Windows", cfg.auto_start),
                ];
                for (i, (lbl, on)) in sw_labels.iter().enumerate() {
                    let r = sys_switch_rect(i);
                    txt(
                        self.f_btn,
                        if *on { c_dk_pri } else { c_dk_mut },
                        lbl,
                        RectF::new(r.x, r.y, r.w - 40.0, r.h),
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                }
                let u_lbl = match &self.update_status {
                    UpdateStatus::Idle => "Check for updates",
                    UpdateStatus::Checking => "Checking...",
                    UpdateStatus::UpToDate => "Up to date!",
                    UpdateStatus::Available { .. } => "Install update",
                    UpdateStatus::Error(_) => "Retry check",
                };
                txt(self.f_sub, c_dk_pri, u_lbl, sys_btn_rect(0), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                txt(self.f_sub, c_dk_pri, "Open config", sys_btn_rect(1), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                txt(self.f_sub, c_btn_dark, "Reset defaults", sys_btn_rect(2), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                txt(self.f_sub, c_btn_dark, "Quit and restore", sys_btn_rect(3), DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                let footer = match auto_pause_reason {
                    Some(reason) => format!("Auto-paused: {}", reason),
                    None => match &self.status_note {
                        Some(note) => note.clone(),
                        None => match &self.update_status {
                            UpdateStatus::Idle => format!(
                                "{} custom cursors, {} themes, {} excluded apps",
                                customs.len(),
                                themes.len(),
                                cfg.excluded_apps.len()
                            ),
                            UpdateStatus::Checking => "Checking GitHub Releases...".into(),
                            UpdateStatus::UpToDate => format!("v{} is the latest version on GitHub.", APP_VERSION),
                            UpdateStatus::Available { tag, .. } => format!("New update available: {} — click Install update!", tag),
                            UpdateStatus::Error(e) => e.clone(),
                        },
                    },
                };
                txt(self.f_sub, c_dk_mut, &footer, RectF::new(40.0, 594.0, 880.0, 22.0), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            }
        }

        let hdc = GetDC(self.hwnd);
        let _ = BitBlt(hdc, 0, 0, UI_W, UI_H, mdc, 0, 0, SRCCOPY);
        let _ = ReleaseDC(self.hwnd, hdc);
    }

    /// Dedicated Pixel Morph demo showcase on the Stage cycling Arrow -> ResizeH -> IBeam -> ResizeV.
    fn draw_stage_pixel_morph(&mut self, cfg: &AppSettings, accent: Rgba) {
        let cycle = [
            CursorState::Arrow,
            CursorState::ResizeH,
            CursorState::IBeam,
            CursorState::ResizeV,
        ];
        let seg_dur = 1.55;
        let idx = ((self.anim_t / seg_dur) as usize) % 4;
        let prev = cycle[(idx + 3) % 4];
        let next = cycle[idx];
        let local_t = ((self.anim_t % seg_dur) / 0.58).clamp(0.0, 1.0);

        // Subtle pixel grid backdrop
        for gx in 0..17 {
            for gy in 0..7 {
                fill_circle(
                    &mut self.pixmap,
                    224.0 + gx as f32 * 32.0,
                    82.0 + gy as f32 * 30.0,
                    1.0,
                    STAGE_WHITE.with_alpha(0.08),
                );
            }
        }
        // Highlighted center frame
        let card = RectF::new(380.0, 96.0, 200.0, 158.0);
        stroke_rr(&mut self.pixmap, card, 14.0, accent.with_alpha(0.28), 1.2);

        let ox = if next == CursorState::Arrow && local_t > 0.5 { 456.0 } else { 480.0 };
        let oy = if next == CursorState::Arrow && local_t > 0.5 { 130.0 } else { 174.0 };
        let xf = Transform::identity().pre_translate(ox, oy);
        let px = 6.8 * (cfg.size_scale / 1.15).clamp(0.75, 1.3);
        pixel_morph::render_pixel_morph(
            &mut self.pixmap,
            prev,
            next,
            local_t,
            self.anim_t,
            px,
            STAGE_WHITE,
            Rgba::new(18, 22, 30, 255),
            accent,
            1.0,
            xf,
        );
    }

    fn draw_stage_compare(&mut self, cfg: &AppSettings, accent: Rgba) {
        // Left: thin jagged grey raw Windows path
        let raw_pts: [(f32, f32); 16] = [
            (142.0, 268.0), (166.0, 268.0), (172.0, 252.0), (198.0, 256.0),
            (204.0, 236.0), (230.0, 238.0), (236.0, 218.0), (260.0, 222.0),
            (268.0, 198.0), (292.0, 202.0), (298.0, 180.0), (326.0, 184.0),
            (334.0, 162.0), (362.0, 165.0), (372.0, 146.0), (392.0, 148.0),
        ];
        let mut jpb = PathBuilder::new();
        jpb.move_to(raw_pts[0].0, raw_pts[0].1);
        for &(px, py) in &raw_pts[1..] {
            jpb.line_to(px, py);
        }
        if let Some(jp) = jpb.finish() {
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(122, 127, 138, 199));
            paint.anti_alias = true;
            self.pixmap.stroke_path(
                &jp,
                &paint,
                &Stroke {
                    width: 1.5,
                    line_join: LineJoin::Miter,
                    line_cap: LineCap::Square,
                    ..Stroke::default()
                },
                Transform::identity(),
                None,
            );
        }
        for &(dx, dy) in &[raw_pts[2], raw_pts[6], raw_pts[10], raw_pts[13]] {
            fill_circle(&mut self.pixmap, dx, dy, 1.5, Rgba::new(122, 127, 138, 140));
        }

        // Plain upright white Windows cursor with crisp dark border at (392, 148)
        let wxf = Transform::identity().pre_translate(392.0, 148.0).pre_scale(0.56, 0.56);
        let mut wpb = PathBuilder::new();
        wpb.move_to(0.0, 0.0);
        wpb.line_to(0.0, 84.0);
        wpb.line_to(21.0, 64.5);
        wpb.line_to(36.0, 92.0);
        wpb.line_to(48.0, 85.5);
        wpb.line_to(33.0, 58.0);
        wpb.line_to(60.0, 55.0);
        wpb.close();
        if let Some(wp) = wpb.finish() {
            let mut wf = Paint::default();
            wf.set_color(Color::from_rgba8(255, 255, 255, 255));
            wf.anti_alias = true;
            self.pixmap.fill_path(&wp, &wf, FillRule::Winding, wxf, None);
            let mut ws = Paint::default();
            ws.set_color(Color::from_rgba8(12, 13, 16, 255));
            ws.anti_alias = true;
            self.pixmap.stroke_path(
                &wp,
                &ws,
                &Stroke {
                    width: 2.4,
                    line_join: LineJoin::Miter,
                    ..Stroke::default()
                },
                wxf,
                None,
            );
        }

        // Right: smooth accent Bezier curve + 7 velocity-spaced ghost cursors
        let p0 = (455.0, 276.0);
        let p1 = (545.0, 294.0);
        let p2 = (575.0, 134.0);
        let p3 = (738.0, 134.0);

        let mut pb = PathBuilder::new();
        pb.move_to(p0.0, p0.1);
        pb.cubic_to(p1.0, p1.1, p2.0, p2.1, p3.0, p3.1);
        if let Some(curve) = pb.finish() {
            let mut gp = Paint::default();
            gp.set_color(Color::from_rgba8(accent.r, accent.g, accent.b, 46));
            gp.anti_alias = true;
            self.pixmap.stroke_path(
                &curve,
                &gp,
                &Stroke {
                    width: 7.0,
                    line_cap: LineCap::Round,
                    ..Stroke::default()
                },
                Transform::identity(),
                None,
            );
            if let Some(main_grad) = LinearGradient::new(
                SkPoint::from_xy(p0.0, p0.1),
                SkPoint::from_xy(p3.0, p3.1),
                vec![
                    GradientStop::new(0.0, Color::from_rgba8(accent.r, accent.g, accent.b, 0)),
                    GradientStop::new(0.35, Color::from_rgba8(accent.r, accent.g, accent.b, 56)),
                    GradientStop::new(0.78, Color::from_rgba8(accent.r, accent.g, accent.b, 185)),
                    GradientStop::new(1.0, Color::from_rgba8(accent.r, accent.g, accent.b, 255)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                let mut mp = Paint::default();
                mp.shader = main_grad;
                mp.anti_alias = true;
                self.pixmap.stroke_path(
                    &curve,
                    &mp,
                    &Stroke {
                        width: 2.3,
                        line_cap: LineCap::Round,
                        ..Stroke::default()
                    },
                    Transform::identity(),
                    None,
                );
            }
        }

        let ghosts = [
            (0.06, 0.06),
            (0.13, 0.10),
            (0.22, 0.15),
            (0.37, 0.22),
            (0.57, 0.31),
            (0.75, 0.42),
            (0.89, 0.55),
        ];
        let hero_sc = (cfg.size_scale / 1.2).clamp(0.65, 1.55);
        for (t, op) in ghosts {
            let (gx, gy) = cubic_pt(p0, p1, p2, p3, t);
            let (dx, dy) = cubic_tan(p0, p1, p2, p3, t);
            let ang = dy.atan2(dx).to_degrees() + 46.0;
            draw_hero_cursor(&mut self.pixmap, cfg.shape, gx, gy, hero_sc, ang, STAGE_WHITE.with_alpha(op));
        }

        let pulse = (self.anim_t * 1.4).sin() * 0.5 + 0.5;
        stroke_circle(&mut self.pixmap, p3.0, p3.1, 20.0 + pulse * 4.5, accent.with_alpha(0.62 - pulse * 0.16), 1.3);
        fill_circle(&mut self.pixmap, p3.0, p3.1, 3.0, accent);

        let (edx, edy) = cubic_tan(p0, p1, p2, p3, 1.0);
        let eang = edy.atan2(edx).to_degrees() + 46.0;
        draw_hero_cursor(&mut self.pixmap, cfg.shape, p3.0, p3.1, hero_sc, eang, STAGE_WHITE);
    }

    fn draw_stage_look(&mut self, cfg: &AppSettings, accent: Rgba) {
        let p0 = (165.0, 292.0);
        let p1 = (310.0, 318.0);
        let p2 = (350.0, 132.0);
        let p3 = (610.0, 132.0);

        let mut pb = PathBuilder::new();
        pb.move_to(p0.0, p0.1);
        pb.cubic_to(p1.0, p1.1, p2.0, p2.1, p3.0, p3.1);
        if let Some(curve) = pb.finish() {
            if let Some(soft_grad) = LinearGradient::new(
                SkPoint::from_xy(p0.0, p0.1),
                SkPoint::from_xy(p3.0, p3.1),
                vec![
                    GradientStop::new(0.0, Color::from_rgba8(accent.r, accent.g, accent.b, 0)),
                    GradientStop::new(0.55, Color::from_rgba8(accent.r, accent.g, accent.b, 16)),
                    GradientStop::new(1.0, Color::from_rgba8(accent.r, accent.g, accent.b, 56)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                let mut sp = Paint::default();
                sp.shader = soft_grad;
                sp.anti_alias = true;
                self.pixmap.stroke_path(
                    &curve,
                    &sp,
                    &Stroke {
                        width: 7.0,
                        line_cap: LineCap::Round,
                        ..Stroke::default()
                    },
                    Transform::identity(),
                    None,
                );
            }
            if let Some(main_grad) = LinearGradient::new(
                SkPoint::from_xy(p0.0, p0.1),
                SkPoint::from_xy(p3.0, p3.1),
                vec![
                    GradientStop::new(0.0, Color::from_rgba8(accent.r, accent.g, accent.b, 0)),
                    GradientStop::new(0.35, Color::from_rgba8(accent.r, accent.g, accent.b, 56)),
                    GradientStop::new(0.78, Color::from_rgba8(accent.r, accent.g, accent.b, 185)),
                    GradientStop::new(1.0, Color::from_rgba8(accent.r, accent.g, accent.b, 255)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                let mut mp = Paint::default();
                mp.shader = main_grad;
                mp.anti_alias = true;
                self.pixmap.stroke_path(
                    &curve,
                    &mp,
                    &Stroke {
                        width: 2.3,
                        line_cap: LineCap::Round,
                        ..Stroke::default()
                    },
                    Transform::identity(),
                    None,
                );
            }
        }

        // 7 velocity-spaced fading ghosts along the Bezier curve
        let ghosts = [
            (0.06, 0.06),
            (0.13, 0.10),
            (0.22, 0.15),
            (0.37, 0.22),
            (0.57, 0.31),
            (0.75, 0.42),
            (0.89, 0.55),
        ];
        let hero_sc = (cfg.size_scale / 1.2).clamp(0.65, 1.55);
        for (t, op) in ghosts {
            let (gx, gy) = cubic_pt(p0, p1, p2, p3, t);
            let (dx, dy) = cubic_tan(p0, p1, p2, p3, t);
            let ang = dy.atan2(dx).to_degrees() + 46.0;
            draw_hero_cursor(&mut self.pixmap, cfg.shape, gx, gy, hero_sc, ang, STAGE_WHITE.with_alpha(op));
        }

        // Subtle breathing click ripple at hero tip
        let pulse = (self.anim_t * 1.4).sin() * 0.5 + 0.5;
        stroke_circle(&mut self.pixmap, p3.0, p3.1, 22.0 + pulse * 5.0, accent.with_alpha(0.58 - pulse * 0.16), 1.3);
        fill_circle(&mut self.pixmap, p3.0, p3.1, 3.0, accent);

        let (edx, edy) = cubic_tan(p0, p1, p2, p3, 1.0);
        let eang = edy.atan2(edx).to_degrees() + 46.0;
        draw_hero_cursor(&mut self.pixmap, cfg.shape, p3.0, p3.1, hero_sc, eang, STAGE_WHITE);
    }

    fn draw_stage_feel(&mut self, cfg: &AppSettings, accent: Rgba) {
        let px = 585.0;
        let py = 118.0;

        // Faint dashed swing arc beneath hanging cursor
        for i in 0..16 {
            let a = (20.0 + i as f32 * 8.8).to_radians();
            let (c, s) = (a.cos(), a.sin());
            fill_circle(&mut self.pixmap, px + c * 92.0 - 4.0, py + s * 92.0 + 18.0, 1.0, accent.with_alpha(0.24));
        }

        // Tapered sweeping ribbon trail
        let mut rpb = PathBuilder::new();
        rpb.move_to(155.0, 295.0);
        rpb.cubic_to(285.0, 305.0, 360.0, 155.0, px, py);
        rpb.cubic_to(375.0, 182.0, 295.0, 316.0, 155.0, 295.0);
        rpb.close();
        if let Some(ribbon) = rpb.finish() {
            if let Some(grad) = LinearGradient::new(
                SkPoint::from_xy(155.0, 295.0),
                SkPoint::from_xy(px, py),
                vec![
                    GradientStop::new(0.0, Color::from_rgba8(accent.r, accent.g, accent.b, 0)),
                    GradientStop::new(0.45, Color::from_rgba8(accent.r, accent.g, accent.b, 42)),
                    GradientStop::new(1.0, Color::from_rgba8(accent.r, accent.g, accent.b, 128)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                let mut rp = Paint::default();
                rp.shader = grad;
                rp.anti_alias = true;
                self.pixmap.fill_path(&ribbon, &rp, FillRule::Winding, Transform::identity(), None);
            }
        }
        let mut et = PathBuilder::new();
        et.move_to(155.0, 295.0);
        et.cubic_to(285.0, 305.0, 360.0, 155.0, px, py);
        if let Some(p) = et.finish() {
            if let Some(grad) = LinearGradient::new(
                SkPoint::from_xy(155.0, 295.0),
                SkPoint::from_xy(px, py),
                vec![
                    GradientStop::new(0.0, Color::from_rgba8(accent.r, accent.g, accent.b, 0)),
                    GradientStop::new(0.45, Color::from_rgba8(accent.r, accent.g, accent.b, 105)),
                    GradientStop::new(1.0, Color::from_rgba8(accent.r, accent.g, accent.b, 255)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                let mut ep = Paint::default();
                ep.shader = grad;
                ep.anti_alias = true;
                self.pixmap.stroke_path(
                    &p,
                    &ep,
                    &Stroke {
                        width: 2.0,
                        line_cap: LineCap::Round,
                        ..Stroke::default()
                    },
                    Transform::identity(),
                    None,
                );
            }
        }

        // Pendulum pivot + gentle swinging cursor
        let swing_amp = if cfg.glider_rotate {
            16.0 * cfg.glider_momentum.clamp(0.4, 1.8)
        } else if cfg.lean {
            6.0
        } else {
            0.0
        };
        let swing = (self.anim_t * (1.2 + cfg.glider_gravity * 0.65)).sin() * swing_amp - 10.0;
        stroke_circle(&mut self.pixmap, px, py, 14.0, accent.with_alpha(0.48), 1.3);
        fill_circle(&mut self.pixmap, px, py, 3.0, accent);
        draw_hero_cursor(&mut self.pixmap, cfg.shape, px, py, (cfg.size_scale / 1.2).clamp(0.7, 1.4), swing, STAGE_WHITE);
    }

    fn draw_stage_tune(&mut self, cfg: &AppSettings, accent: Rgba) {
        let ox = 480.0;
        let oy = 54.0;
        let rad = 222.0;

        // Subtle dotted plumb line
        for i in 0..22 {
            fill_circle(&mut self.pixmap, ox, oy + 10.0 + i as f32 * 9.5, 1.0, STAGE_WHITE.with_alpha(0.12));
        }
        fill_circle(&mut self.pixmap, ox, oy, 2.8, STAGE_WHITE.with_alpha(0.32));

        // Dotted swing arc curve
        for i in 0..42 {
            let frac = i as f32 / 41.0;
            let a = (32.0 + frac * 116.0).to_radians();
            let ax = ox + a.cos() * rad;
            let ay = oy + a.sin() * rad;
            fill_circle(&mut self.pixmap, ax, ay, 1.35, accent.with_alpha(0.78));
        }

        // Faint ghosts on left & center
        draw_hero_cursor(&mut self.pixmap, cfg.shape, 322.0, 232.0, 0.92, -32.0, STAGE_WHITE.with_alpha(0.16));
        draw_hero_cursor(&mut self.pixmap, cfg.shape, 480.0, 276.0, 0.92, -12.0, STAGE_WHITE.with_alpha(0.28));

        // Active cursor riding the dotted arc based on physics sliders
        let speed = 0.8 + cfg.response_speed * 0.5 + cfg.glider_gravity * 0.35;
        let swing_t = (self.anim_t * speed).sin() * (0.45 * cfg.glider_momentum.clamp(0.3, 1.3));
        let ang = (90.0 - swing_t * 68.0).to_radians();
        let ax = ox + ang.cos() * rad;
        let ay = oy + ang.sin() * rad;
        stroke_circle(&mut self.pixmap, ax, ay, 16.0, accent.with_alpha(0.52), 1.3);
        fill_circle(&mut self.pixmap, ax, ay, 3.2, accent);
        draw_hero_cursor(&mut self.pixmap, cfg.shape, ax, ay, 0.94, swing_t * 44.0, STAGE_WHITE);
    }

    fn draw_stage_system(&mut self, pal: StudioPalette, accent: Rgba) {
        for i in 0..6 {
            let r = keycap_rect(i);
            let hov = r.contains(self.hover_x, self.hover_y);
            let pressed = self.keycap_flash.map(|(k, _)| k) == Some(i);
            let dy = if pressed { 2.0 } else { 0.0 };

            // Deep shadow + bottom bevel
            fill_rr(
                &mut self.pixmap,
                RectF::new(r.x, r.y + 8.0, r.w, r.h + 2.0),
                12.0,
                Rgba::new(0, 0, 0, 120),
            );
            fill_rr(
                &mut self.pixmap,
                RectF::new(r.x, r.y + dy, r.w, r.h),
                12.0,
                pal.keycap_bevel,
            );
            fill_rr(
                &mut self.pixmap,
                RectF::new(r.x, r.y + dy, r.w, r.h - if pressed { 3.0 } else { 5.0 }),
                12.0,
                pal.keycap_outer,
            );
            stroke_rr(
                &mut self.pixmap,
                RectF::new(r.x + 0.5, r.y + dy + 0.5, r.w - 1.0, r.h - if pressed { 4.0 } else { 6.0 }),
                12.0,
                if hov { accent.with_alpha(0.45) } else { pal.keycap_border },
                1.0,
            );
            let inner = RectF::new(r.x + 5.0, r.y + dy + 5.0, r.w - 10.0, r.h - if pressed { 12.0 } else { 14.0 });
            fill_rr(&mut self.pixmap, inner, 8.0, pal.keycap_face);
            stroke_rr(&mut self.pixmap, inner, 8.0, Rgba::new(255, 255, 255, 16), 1.0);
            if i == 0 {
                fill_circle(&mut self.pixmap, inner.x + 11.0, inner.y + 11.0, 3.0, accent);
            }
        }
    }

    fn draw_deck_look(
        &mut self,
        cfg: &AppSettings,
        themes: &[Theme],
        pal: StudioPalette,
        accent: Rgba,
    ) {
        // 9 large 44px silhouettes on a shared baseline (NO boxes!)
        for (i, s) in CursorShape::ALL.iter().enumerate() {
            let r = shelf_rect(i);
            let active = cfg.shape == *s;
            let hov = r.contains(self.hover_x, self.hover_y);
            let lift = if active { -8.0 } else if hov { -3.0 } else { 0.0 };
            let col = if active || hov {
                pal.deck_ink
            } else {
                pal.deck_ink.with_alpha(0.75)
            };
            draw_shelf_icon(&mut self.pixmap, *s, r.x + r.w / 2.0, r.y + 32.0 + lift, col);
            if active {
                fill_rr(
                    &mut self.pixmap,
                    RectF::new(r.x + r.w / 2.0 - 14.0, r.y + 62.0 + lift, 28.0, 2.8),
                    1.4,
                    accent,
                );
            }
        }

        // Left: 5 overlapping two-tone diagonal circle theme swatches
        let max_sw = themes.len().min(5);
        for i in (0..max_sw).rev() {
            let sr = theme_swatch_rect(i);
            let cx = sr.x + 12.0;
            let cy = sr.y + 12.0;
            let active = cfg.theme_idx == i || (i == 4 && cfg.theme_idx >= 4);
            if active {
                fill_circle(&mut self.pixmap, cx, cy, 14.5, pal.deck_ink);
                fill_circle(&mut self.pixmap, cx, cy, 12.8, pal.deck_bg);
            } else {
                fill_circle(&mut self.pixmap, cx, cy, 13.5, pal.deck_bg);
            }
            // Base dark/fill circle
            fill_circle(&mut self.pixmap, cx, cy, 11.2, themes[i].fill);
            // Bottom-right exact diagonal accent half inside r = 11.2
            let mut half = PathBuilder::new();
            let rad = 11.2f32;
            for step in 0..=24 {
                let a = (-45.0 + step as f32 * (180.0 / 24.0)).to_radians();
                let px = cx + a.cos() * rad;
                let py = cy + a.sin() * rad;
                if step == 0 {
                    half.move_to(px, py);
                } else {
                    half.line_to(px, py);
                }
            }
            half.close();
            if let Some(p) = half.finish() {
                let mut ap = Paint::default();
                ap.set_color(Color::from_rgba8(
                    themes[i].accent.r,
                    themes[i].accent.g,
                    themes[i].accent.b,
                    255,
                ));
                ap.anti_alias = true;
                self.pixmap.fill_path(&p, &ap, FillRule::Winding, Transform::identity(), None);
            }
        }

        // Middle: Pointer size horizontal ruler (0.80x – 1.90x) with 23 major/minor ticks
        for i in 0..=22 {
            let tx = RULER_TRACK.x + (i as f32 / 22.0) * RULER_TRACK.w;
            let major = i % 2 == 0;
            let h = if major { 13.0 } else { 7.0 };
            let col = if major {
                pal.deck_ink.with_alpha(0.48)
            } else {
                pal.deck_ink.with_alpha(0.22)
            };
            draw_line(&mut self.pixmap, tx, RULER_TRACK.y + 22.0 - h, tx, RULER_TRACK.y + 22.0, col, 1.0);
        }
        let frac = ((cfg.size_scale - 0.8) / 1.1).clamp(0.0, 1.0);
        let nx = RULER_TRACK.x + frac * RULER_TRACK.w;
        fill_rr(&mut self.pixmap, RectF::new(nx - 1.3, RULER_TRACK.y + 2.0, 2.6, 20.0), 1.3, pal.deck_ink);
        fill_circle(&mut self.pixmap, nx, RULER_TRACK.y + 1.0, 4.2, pal.deck_ink);
        fill_circle(&mut self.pixmap, nx, RULER_TRACK.y + 1.0, 2.6, accent);
    }

    fn draw_deck_feel(&mut self, cfg: &AppSettings, pal: StudioPalette) {
        let active_idxs = [
            if cfg.glider_rotate { 2 } else if cfg.lean { 1 } else { 0 },
            TrailStyle::ALL.iter().position(|x| *x == cfg.trail_style).unwrap_or(0),
            ParticleStyle::ALL.iter().position(|x| *x == cfg.particle_style).unwrap_or(0),
            if !cfg.smart_snap { 0 } else if cfg.snap_mode == SnapMode::FocusLens { 2 } else { 1 },
        ];
        let counts = [3, 4, 4, 3];
        for g in 0..4 {
            for i in 0..counts[g] {
                let r = feel_pill_rect(g, i);
                if i == active_idxs[g] {
                    fill_rr(&mut self.pixmap, r, 14.0, pal.pill_bg);
                } else if r.contains(self.hover_x, self.hover_y) {
                    fill_rr(&mut self.pixmap, r, 14.0, pal.deck_subtle);
                }
            }
        }
        let vals = [
            cfg.motion_blur,
            cfg.ripples,
            cfg.sparks,
            cfg.idle_breath,
            cfg.smart_snap,
            cfg.find_on_shake,
        ];
        for (i, on) in vals.iter().enumerate() {
            let r = feel_switch_rect(i);
            let tr = RectF::new(r.x + r.w - 28.0, r.y + 4.0, 28.0, 16.0);
            fill_rr(&mut self.pixmap, tr, 8.0, if *on { pal.switch_on } else { pal.switch_off });
            fill_circle(
                &mut self.pixmap,
                if *on { tr.x + 20.0 } else { tr.x + 8.0 },
                tr.y + 8.0,
                6.0,
                pal.switch_knob,
            );
        }
    }

    fn draw_deck_tune(&mut self, cfg: &AppSettings, pal: StudioPalette, accent: Rgba) {
        for i in 0..6 {
            let cx = fader_col_cx(i);
            let fr = fader_hit_rect(i);
            let top = fr.y + 6.0;
            let h = fr.h - 12.0; // ~102px
            let ratio = Self::fader_frac(cfg, i);

            // Fine left & right tick marks
            for t in 0..=10 {
                let ty = top + (t as f32 / 10.0) * h;
                let major = t == 0 || t == 5 || t == 10;
                let len = if major { 10.0 } else { 6.0 };
                let col = if major {
                    pal.deck_ink.with_alpha(0.38)
                } else {
                    pal.deck_ink.with_alpha(0.18)
                };
                draw_line(&mut self.pixmap, cx - 10.0 - len, ty, cx - 10.0, ty, col, 1.0);
                draw_line(&mut self.pixmap, cx + 10.0, ty, cx + 10.0 + len, ty, col, 1.0);
            }

            // Vertical fader slot + filled bar
            fill_rr(&mut self.pixmap, RectF::new(cx - 1.3, top, 2.6, h), 1.3, pal.deck_track);
            let fh = h * ratio;
            fill_rr(&mut self.pixmap, RectF::new(cx - 1.3, top + h - fh, 2.6, fh), 1.3, pal.deck_ink);

            // Hardware tactile fader cap with thin accent LED strip
            let cap_y = top + h - fh;
            let cap = RectF::new(cx - 12.0, cap_y - 5.0, 24.0, 10.0);
            fill_rr(&mut self.pixmap, cap, 2.5, pal.deck_ink);
            fill_rr(&mut self.pixmap, RectF::new(cx - 7.0, cap_y - 0.8, 14.0, 1.6), 0.8, accent);
        }
    }

    fn draw_deck_system(&mut self, cfg: &AppSettings, pal: StudioPalette) {
        let vals = [cfg.hide_native, cfg.game_auto_pause, cfg.auto_start];
        for (i, on) in vals.iter().enumerate() {
            let r = sys_switch_rect(i);
            let tr = RectF::new(r.x + r.w - 30.0, r.y + 6.0, 30.0, 16.0);
            fill_rr(&mut self.pixmap, tr, 8.0, if *on { pal.switch_on } else { pal.switch_off });
            fill_circle(
                &mut self.pixmap,
                if *on { tr.x + 22.0 } else { tr.x + 8.0 },
                tr.y + 8.0,
                6.0,
                pal.switch_knob,
            );
        }

        // Right 4 pill action buttons: Check for updates, Open config, Reset defaults (gold), Quit and restore (coral)
        for i in 0..4 {
            let br = sys_btn_rect(i);
            let hov = br.contains(self.hover_x, self.hover_y);
            match i {
                0 | 1 => {
                    fill_rr(
                        &mut self.pixmap,
                        br,
                        19.0,
                        if hov { pal.deck_subtle } else { pal.deck_bg },
                    );
                    stroke_rr(&mut self.pixmap, br, 19.0, pal.deck_border, 1.1);
                }
                2 => fill_rr(&mut self.pixmap, br, 19.0, if hov { GOLD.with_alpha(0.88) } else { GOLD }),
                _ => fill_rr(&mut self.pixmap, br, 19.0, if hov { CORAL.with_alpha(0.88) } else { CORAL }),
            }
        }
    }
}

impl Drop for SettingsUi {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.f_brand);
            let _ = DeleteObject(self.f_readout);
            let _ = DeleteObject(self.f_fader);
            let _ = DeleteObject(self.f_key_lg);
            let _ = DeleteObject(self.f_key_sm);
            let _ = DeleteObject(self.f_tab);
            let _ = DeleteObject(self.f_bold_sm);
            let _ = DeleteObject(self.f_btn);
            let _ = DeleteObject(self.f_sub);
            let _ = DeleteObject(self.f_tiny);
            SelectObject(self.mem_dc, self.old_obj);
            let _ = DeleteObject(self.mem_bmp);
            let _ = DeleteDC(self.mem_dc);
        }
    }
}
