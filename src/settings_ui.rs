use std::sync::Mutex;

use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateRoundRectRgn,
    DeleteDC, DeleteObject, DrawTextW, EndPaint, GetDC, GetMonitorInfoW, MonitorFromPoint,
    ReleaseDC, SelectObject, SetBkMode, SetTextColor, SetWindowRgn, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FW_BOLD,
    FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD, HBITMAP, HDC, HFONT, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetCursorPos, LoadCursorW, LoadImageW, RegisterClassW,
    SendMessageW, SetLayeredWindowAttributes, ShowWindow, HICON, HTCAPTION, ICON_BIG, ICON_SMALL,
    IDC_ARROW, IMAGE_ICON, LR_DEFAULTCOLOR, LWA_ALPHA, SW_HIDE, SW_MINIMIZE, SW_SHOW, WM_CLOSE,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCLBUTTONDOWN, WM_PAINT, WM_SETICON, WNDCLASSW,
    WS_EX_LAYERED, WS_POPUP,
};

use crate::config::{AppSettings, CursorShape, ParticleStyle, Rgba, SnapMode, Theme, TrailStyle};
use crate::persistence::{self, CustomCursor};
use crate::safety;
use crate::updater::{self, UpdateStatus, APP_VERSION};

pub const UI_W: i32 = 960;
pub const UI_H: i32 = 640;

#[derive(Clone, Copy)]
struct UiPalette {
    bg_window: Rgba,
    bg_sidebar: Rgba,
    bg_card: Rgba,
    bg_card_hover: Rgba,
    bg_stage: Rgba,
    border: Rgba,
    track_off: Rgba,
    text_primary: Rgba,
    text_muted: Rgba,
    subtle_fill: Rgba,
}

const PALETTE_LIGHT: UiPalette = UiPalette {
    bg_window: Rgba::new(246, 247, 244, 255),
    bg_sidebar: Rgba::new(236, 239, 233, 255),
    bg_card: Rgba::new(255, 255, 255, 255),
    bg_card_hover: Rgba::new(242, 245, 240, 255),
    bg_stage: Rgba::new(229, 234, 226, 255),
    border: Rgba::new(30, 36, 33, 24),
    track_off: Rgba::new(209, 215, 206, 255),
    text_primary: Rgba::new(30, 36, 33, 255),
    text_muted: Rgba::new(100, 112, 104, 255),
    subtle_fill: Rgba::new(30, 36, 33, 14),
};

const PALETTE_DARK: UiPalette = UiPalette {
    bg_window: Rgba::new(17, 20, 25, 255),
    bg_sidebar: Rgba::new(22, 26, 34, 255),
    bg_card: Rgba::new(29, 34, 44, 255),
    bg_card_hover: Rgba::new(39, 45, 58, 255),
    bg_stage: Rgba::new(24, 28, 37, 255),
    border: Rgba::new(255, 255, 255, 24),
    track_off: Rgba::new(56, 63, 76, 255),
    text_primary: Rgba::new(242, 245, 248, 255),
    text_muted: Rgba::new(154, 163, 176, 255),
    subtle_fill: Rgba::new(255, 255, 255, 14),
};

const DANGER: Rgba = Rgba::new(217, 78, 90, 255);
const SAGE: Rgba = Rgba::new(30, 158, 107, 255);

const UI_ACCENTS: [Rgba; 3] = [
    Rgba::new(30, 158, 107, 255),  // Emerald Green
    Rgba::new(201, 138, 26, 255),  // Warm Gold
    Rgba::new(217, 78, 90, 255),   // Coral Red
];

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
    Hide,
    Quit,
}

static EVENTS: Mutex<Vec<(u32, i32, i32)>> = Mutex::new(Vec::new());
static CLOSE_FLAG: Mutex<bool> = Mutex::new(false);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn round_rect(r: RectF, rad: f32) -> Option<Path> {
    let rad = rad.min(r.w / 2.0).min(r.h / 2.0);
    let mut pb = PathBuilder::new();
    pb.move_to(r.x + rad, r.y);
    pb.line_to(r.x + r.w - rad, r.y);
    pb.cubic_to(r.x + r.w - rad * 0.45, r.y, r.x + r.w, r.y + rad * 0.45, r.x + r.w, r.y + rad);
    pb.line_to(r.x + r.w, r.y + r.h - rad);
    pb.cubic_to(r.x + r.w, r.y + r.h - rad * 0.45, r.x + r.w - rad * 0.45, r.y + r.h, r.x + r.w - rad, r.y + r.h);
    pb.line_to(r.x + rad, r.y + r.h);
    pb.cubic_to(r.x + rad * 0.45, r.y + r.h, r.x, r.y + r.h - rad * 0.45, r.x, r.y + r.h - rad);
    pb.line_to(r.x, r.y + rad);
    pb.cubic_to(r.x, r.y + rad * 0.45, r.x + rad * 0.45, r.y, r.x + rad, r.y);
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
        pm.stroke_path(&p, &paint, &Stroke { width: w, ..Stroke::default() }, Transform::identity(), None);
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
        pm.stroke_path(&p, &paint, &Stroke { width: w, ..Stroke::default() }, Transform::identity(), None);
    }
}

fn draw_nav_icon(pm: &mut Pixmap, tab: Tab, cx: f32, cy: f32, col: Rgba) {
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(col.r, col.g, col.b, col.a));
    paint.anti_alias = true;
    let st = Stroke { width: 1.7, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };

    match tab {
        Tab::Look => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - 5.0, cy - 7.0); pb.line_to(cx - 5.0, cy + 6.0);
            pb.line_to(cx - 1.5, cy + 2.8); pb.line_to(cx + 1.5, cy + 7.2);
            pb.line_to(cx + 3.5, cy + 6.0); pb.line_to(cx + 0.5, cy + 1.8);
            pb.line_to(cx + 5.5, cy + 1.5); pb.close();
            if let Some(p) = pb.finish() { pm.stroke_path(&p, &paint, &st, Transform::identity(), None); }
        }
        Tab::Feel => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - 7.0, cy + 2.0);
            pb.cubic_to(cx - 3.5, cy - 6.0, cx + 1.0, cy + 8.0, cx + 7.0, cy - 2.0);
            if let Some(p) = pb.finish() { pm.stroke_path(&p, &paint, &st, Transform::identity(), None); }
        }
        Tab::Tune => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - 6.5, cy - 4.0); pb.line_to(cx + 6.5, cy - 4.0);
            pb.move_to(cx - 6.5, cy); pb.line_to(cx + 6.5, cy);
            pb.move_to(cx - 6.5, cy + 4.0); pb.line_to(cx + 6.5, cy + 4.0);
            if let Some(p) = pb.finish() { pm.stroke_path(&p, &paint, &st, Transform::identity(), None); }
            fill_circle(pm, cx - 2.5, cy - 4.0, 2.1, col);
            fill_circle(pm, cx + 2.5, cy, 2.1, col);
            fill_circle(pm, cx - 1.0, cy + 4.0, 2.1, col);
        }
        Tab::System => {
            stroke_circle(pm, cx, cy, 5.5, col, 1.7);
            fill_circle(pm, cx, cy, 1.8, col);
        }
    }
}

fn draw_shape_glyph(
    pm: &mut Pixmap,
    shape: CursorShape,
    cx: f32,
    cy: f32,
    scale: f32,
    fill_c: Rgba,
    stroke_c: Rgba,
    accent_c: Rgba,
    angle_deg: f32,
) {
    let xf = Transform::identity()
        .pre_translate(cx, cy)
        .pre_rotate(angle_deg)
        .pre_scale(scale, scale)
        .pre_translate(-8.0, -11.0);

    let mut fill = Paint::default();
    fill.set_color(Color::from_rgba8(fill_c.r, fill_c.g, fill_c.b, fill_c.a));
    fill.anti_alias = true;
    let mut strk = Paint::default();
    strk.set_color(Color::from_rgba8(stroke_c.r, stroke_c.g, stroke_c.b, stroke_c.a));
    strk.anti_alias = true;
    let mut acc = Paint::default();
    acc.set_color(Color::from_rgba8(accent_c.r, accent_c.g, accent_c.b, accent_c.a));
    acc.anti_alias = true;
    let st = Stroke { width: 1.8, line_join: LineJoin::Round, line_cap: LineCap::Round, ..Stroke::default() };

    match shape {
        CursorShape::Ring => {
            let cxf = Transform::identity().pre_translate(cx, cy).pre_scale(scale, scale);
            if let Some(p) = PathBuilder::from_circle(0.0, 0.0, 10.5) {
                let mut rf = Paint::default(); rf.set_color(Color::from_rgba8(255, 255, 255, 16)); rf.anti_alias = true;
                pm.fill_path(&p, &rf, FillRule::Winding, cxf, None);
                pm.stroke_path(&p, &strk, &st, cxf, None);
            }
            if let Some(d) = PathBuilder::from_circle(0.0, 0.0, 2.8) { pm.fill_path(&d, &acc, FillRule::Winding, cxf, None); }
        }
        CursorShape::Cross => {
            let cxf = Transform::identity().pre_translate(cx, cy).pre_rotate(angle_deg).pre_scale(scale, scale);
            let mut pb = PathBuilder::new();
            pb.move_to(0.0, -11.0); pb.line_to(0.0, -4.5); pb.move_to(0.0, 4.5); pb.line_to(0.0, 11.0);
            pb.move_to(-11.0, 0.0); pb.line_to(-4.5, 0.0); pb.move_to(4.5, 0.0); pb.line_to(11.0, 0.0);
            if let Some(p) = pb.finish() { pm.stroke_path(&p, &strk, &Stroke { width: 2.2, line_cap: LineCap::Round, ..Stroke::default() }, cxf, None); }
            if let Some(d) = PathBuilder::from_circle(0.0, 0.0, 2.3) { pm.fill_path(&d, &acc, FillRule::Winding, cxf, None); }
        }
        _ => {
            let mut pb = PathBuilder::new();
            match shape {
                CursorShape::Classic | CursorShape::Hollow | CursorShape::Custom => {
                    pb.move_to(0.0, 0.0); pb.line_to(0.0, 22.0); pb.line_to(5.8, 16.8);
                    pb.line_to(10.0, 25.5); pb.line_to(13.6, 23.8); pb.line_to(9.4, 15.2);
                    pb.line_to(17.2, 14.6); pb.close();
                }
                CursorShape::Soft => {
                    pb.move_to(0.0, 2.0); pb.cubic_to(0.0, -0.4, 2.6, -1.4, 4.5, 0.2);
                    pb.line_to(17.0, 11.4); pb.cubic_to(18.6, 12.9, 18.0, 15.6, 15.8, 15.9);
                    pb.line_to(9.6, 16.6); pb.line_to(12.5, 22.6);
                    pb.cubic_to(13.2, 24.0, 12.6, 25.6, 11.0, 26.2);
                    pb.cubic_to(9.5, 26.8, 7.8, 26.2, 7.0, 24.8);
                    pb.line_to(4.2, 19.0); pb.line_to(0.4, 22.2);
                    pb.cubic_to(-1.1, 23.5, -3.2, 22.5, -3.2, 20.5); pb.close();
                }
                CursorShape::Jet => {
                    pb.move_to(0.0, 0.0); pb.line_to(20.5, 11.0); pb.line_to(10.8, 13.2); pb.line_to(8.0, 23.5); pb.close();
                }
                CursorShape::Drop => {
                    pb.move_to(0.0, 1.0); pb.cubic_to(8.5, 0.5, 18.0, 4.2, 19.8, 11.2);
                    pb.cubic_to(21.4, 17.5, 16.4, 22.5, 10.2, 21.0);
                    pb.cubic_to(3.2, 19.3, -0.4, 9.2, 0.0, 1.0); pb.close();
                }
                CursorShape::Pixel => {
                    pb.move_to(0.0, 0.0); pb.line_to(4.0, 0.0); pb.line_to(4.0, 4.0); pb.line_to(8.0, 4.0);
                    pb.line_to(8.0, 8.0); pb.line_to(12.0, 8.0); pb.line_to(12.0, 12.0); pb.line_to(16.0, 12.0);
                    pb.line_to(16.0, 16.0); pb.line_to(10.0, 16.0); pb.line_to(10.0, 20.0); pb.line_to(12.0, 20.0);
                    pb.line_to(12.0, 24.0); pb.line_to(8.0, 24.0); pb.line_to(8.0, 20.0); pb.line_to(6.0, 20.0);
                    pb.line_to(6.0, 16.0); pb.line_to(4.0, 16.0); pb.line_to(4.0, 18.0); pb.line_to(0.0, 18.0); pb.close();
                }
                _ => {}
            }
            if let Some(p) = pb.finish() {
                if shape == CursorShape::Hollow {
                    let mut hf = Paint::default(); hf.set_color(Color::from_rgba8(20, 24, 34, 48)); hf.anti_alias = true;
                    pm.fill_path(&p, &hf, FillRule::Winding, xf, None);
                    pm.stroke_path(&p, &acc, &st, xf, None);
                } else {
                    pm.fill_path(&p, &fill, FillRule::Winding, xf, None);
                    pm.stroke_path(&p, &strk, &st, xf, None);
                }
            }
        }
    }
}

const MIN_BTN: RectF = RectF::new(812.0, 18.0, 34.0, 32.0);
const HIDE_BTN: RectF = RectF::new(854.0, 18.0, 50.0, 32.0);
const CLOSE_BTN: RectF = RectF::new(912.0, 18.0, 34.0, 32.0);
const BURGER_BTN: RectF = RectF::new(14.0, 18.0, 36.0, 34.0);
const MODE_BTN: RectF = RectF::new(646.0, 18.0, 56.0, 32.0);

fn accent_dot_rect(i: usize) -> RectF {
    RectF::new(712.0 + i as f32 * 28.0, 22.0, 24.0, 24.0)
}

pub struct SettingsUi {
    pub hwnd: HWND,
    pub visible: bool,
    tab: Tab,
    sidebar_open: bool,
    sidebar_w: f32,
    hover_x: f32,
    hover_y: f32,
    dragging: Option<usize>, // 0=size, 1=response, 2=trail_len, 3=gravity, 4=momentum, 5=bounce, 6=snap_opacity
    anim_t: f32,
    update_status: UpdateStatus,
    update_rx: Option<std::sync::mpsc::Receiver<UpdateStatus>>,
    status_note: Option<String>,
    pixmap: Pixmap,
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    old_obj: HGDIOBJ,
    bits_ptr: *mut core::ffi::c_void,
    f_title: HFONT,
    f_sec: HFONT,
    f_btn: HFONT,
    f_sub: HFONT,
}

unsafe extern "system" fn ui_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE => {
            if let Ok(mut f) = CLOSE_FLAG.lock() { *f = true; }
            return LRESULT(0);
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if msg == WM_LBUTTONDOWN && y <= 66 && x >= 60 && x <= 638 {
                let _ = ReleaseCapture();
                let _ = SendMessageW(hwnd, WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), LPARAM(0));
                return LRESULT(0);
            }
            if let Ok(mut q) = EVENTS.lock() { q.push((msg, x, y)); }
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
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if GetMonitorInfoW(hmon, &mut mi).as_bool() {
        let wa = mi.rcWork;
        return (wa.left + ((wa.right - wa.left) - UI_W) / 2, wa.top + ((wa.bottom - wa.top) - UI_H) / 2);
    }
    (220, 120)
}

impl SettingsUi {
    pub unsafe fn new(hinstance: HINSTANCE, start_visible: bool) -> Self {
        let class_name = wide("SmoothCursorV3Class");
        let icon_big = LoadImageW(hinstance, PCWSTR(1 as *const u16), IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR).ok().map(|h| HICON(h.0));
        let icon_small = LoadImageW(hinstance, PCWSTR(1 as *const u16), IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR).ok().map(|h| HICON(h.0));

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
            sx, sy, UI_W, UI_H,
            None, None, hinstance, None,
        ).expect("Failed to create Smooth Cursor UI");

        if let Some(ico) = icon_big { let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(ico.0 as isize)); }
        if let Some(ico) = icon_small { let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(ico.0 as isize)); }
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 246, LWA_ALPHA);
        let rgn = CreateRoundRectRgn(0, 0, UI_W + 1, UI_H + 1, 20, 20);
        let _ = SetWindowRgn(hwnd, rgn, true);
        let _ = ShowWindow(hwnd, if start_visible { SW_SHOW } else { SW_HIDE });

        let screen_dc = GetDC(hwnd);
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: UI_W, biHeight: -UI_H, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mem_bmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0).unwrap();
        let old_obj = SelectObject(mem_dc, mem_bmp);
        let _ = ReleaseDC(hwnd, screen_dc);

        let face = wide("Segoe UI");
        Self {
            hwnd,
            visible: start_visible,
            tab: Tab::Look,
            sidebar_open: true,
            sidebar_w: 196.0,
            hover_x: -100.0,
            hover_y: -100.0,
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
            f_title: CreateFontW(-19, 0, 0, 0, FW_BOLD.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, PCWSTR(face.as_ptr())),
            f_sec: CreateFontW(-14, 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, PCWSTR(face.as_ptr())),
            f_btn: CreateFontW(-13, 0, 0, 0, FW_MEDIUM.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, PCWSTR(face.as_ptr())),
            f_sub: CreateFontW(-12, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, PCWSTR(face.as_ptr())),
        }
    }

    pub unsafe fn set_visible(&mut self, show: bool) {
        self.visible = show;
        if show {
            let (sx, sy) = centered_position();
            let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                self.hwnd, HWND::default(), sx, sy, 0, 0,
                windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE | windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
            );
        }
        let _ = ShowWindow(self.hwnd, if show { SW_SHOW } else { SW_HIDE });
    }

    fn cx(&self) -> f32 { self.sidebar_w + 24.0 }
    fn cw(&self) -> f32 { (UI_W as f32) - self.cx() - 24.0 }
    fn nav_rect(&self, i: usize) -> RectF { RectF::new(10.0, 92.0 + i as f32 * 48.0, (self.sidebar_w - 20.0).max(44.0), 40.0) }
    fn power_rect(&self) -> RectF { RectF::new(10.0, UI_H as f32 - 60.0, (self.sidebar_w - 20.0).max(44.0), 40.0) }

    fn shape_rect(&self, i: usize) -> RectF {
        let gap = 10.0;
        let cw = (self.cw() - gap * 3.0) / 4.0;
        RectF::new(self.cx() + (i % 4) as f32 * (cw + gap), 112.0 + (i / 4) as f32 * 104.0, cw, 94.0)
    }
    fn custom_btn_rect(&self, i: usize) -> RectF {
        let gap = 10.0;
        let bw = (self.cw() - gap * 2.0) / 3.0;
        RectF::new(self.cx() + i as f32 * (bw + gap), 328.0, bw, 38.0)
    }
    fn theme_rect(&self, i: usize) -> RectF {
        let gap = 10.0;
        let cw = (self.cw() - gap * 3.0) / 4.0;
        RectF::new(self.cx() + i as f32 * (cw + gap), 406.0, cw, 44.0)
    }
    fn size_slider_hit(&self) -> RectF { RectF::new(self.cx() + 20.0, 506.0, self.cw() - 40.0, 28.0) }

    fn preset_rect(&self, i: usize) -> RectF {
        let gap = 8.0;
        let cw = (self.cw() - 12.0 - gap * 2.0) / 3.0;
        RectF::new(self.cx() + 6.0 + i as f32 * (cw + gap), 116.0, cw, 36.0)
    }
    fn trail_style_rect(&self, i: usize) -> RectF {
        let gap = 8.0;
        let cw = (self.cw() - 12.0 - gap * 3.0) / 4.0;
        RectF::new(self.cx() + 6.0 + i as f32 * (cw + gap), 192.0, cw, 34.0)
    }
    fn particle_style_rect(&self, i: usize) -> RectF {
        let gap = 8.0;
        let cw = (self.cw() - 12.0 - gap * 3.0) / 4.0;
        RectF::new(self.cx() + 6.0 + i as f32 * (cw + gap), 266.0, cw, 34.0)
    }
    fn snap_mode_rect(&self, i: usize) -> RectF {
        let gap = 8.0;
        let cw = (self.cw() - 12.0 - gap * 2.0) / 3.0;
        RectF::new(self.cx() + 6.0 + i as f32 * (cw + gap), 340.0, cw, 34.0)
    }
    fn feel_grid_rect(&self, i: usize) -> RectF {
        let gap = 10.0;
        let cw = (self.cw() - gap) / 2.0;
        RectF::new(self.cx() + (i % 2) as f32 * (cw + gap), 398.0 + (i / 2) as f32 * 66.0, cw, 56.0)
    }
    fn tune_slider_rect(&self, i: usize) -> RectF {
        RectF::new(self.cx() + 20.0, 146.0 + i as f32 * 76.0, self.cw() - 40.0, 26.0)
    }
    fn sys_row_rect(&self, i: usize) -> RectF {
        RectF::new(self.cx(), 114.0 + i as f32 * 78.0, self.cw(), 68.0)
    }
    fn sys_btn_rect(&self, i: usize) -> RectF {
        let gap = 10.0;
        let bw = (self.cw() - gap * 3.0) / 4.0;
        RectF::new(self.cx() + i as f32 * (bw + gap), 372.0, bw, 44.0)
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

    pub unsafe fn process_events(
        &mut self,
        cfg: &mut AppSettings,
        themes: &[Theme],
        customs: &[CustomCursor],
    ) -> (UiAction, bool) {
        if let Ok(mut f) = CLOSE_FLAG.lock() {
            if *f { *f = false; return (UiAction::Quit, true); }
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
                    dirty = true;
                    if let Some(idx) = self.dragging {
                        let sl = if idx == 0 { self.size_slider_hit() } else { self.tune_slider_rect(idx - 1) };
                        Self::apply_slider(cfg, idx, (x - sl.x) / sl.w);
                        action = UiAction::Changed;
                    }
                }
                WM_LBUTTONUP => self.dragging = None,
                WM_LBUTTONDOWN => {
                    dirty = true;
                    if BURGER_BTN.contains(x, y) { self.sidebar_open = !self.sidebar_open; }
                    else if MODE_BTN.contains(x, y) { cfg.ui_dark = !cfg.ui_dark; action = UiAction::Changed; }
                    else if accent_dot_rect(0).contains(x, y) { cfg.ui_accent = 0; action = UiAction::Changed; }
                    else if accent_dot_rect(1).contains(x, y) { cfg.ui_accent = 1; action = UiAction::Changed; }
                    else if accent_dot_rect(2).contains(x, y) { cfg.ui_accent = 2; action = UiAction::Changed; }
                    else if MIN_BTN.contains(x, y) { let _ = ShowWindow(self.hwnd, SW_MINIMIZE); }
                    else if HIDE_BTN.contains(x, y) { return (UiAction::Hide, true); }
                    else if CLOSE_BTN.contains(x, y) { return (UiAction::Quit, true); }
                    else if self.power_rect().contains(x, y) { cfg.enabled = !cfg.enabled; action = UiAction::Changed; }
                    else {
                        for (i, t) in Tab::ALL.iter().enumerate() {
                            if self.nav_rect(i).contains(x, y) { self.tab = *t; }
                        }
                        match self.tab {
                            Tab::Look => {
                                for (i, s) in CursorShape::ALL.iter().enumerate() {
                                    if self.shape_rect(i).contains(x, y) { cfg.shape = *s; action = UiAction::Changed; }
                                }
                                if self.custom_btn_rect(0).contains(x, y) && !customs.is_empty() {
                                    if cfg.shape == CursorShape::Custom {
                                        cfg.custom_cursor_idx = (cfg.custom_cursor_idx + 1) % customs.len();
                                    } else {
                                        cfg.shape = CursorShape::Custom;
                                    }
                                    action = UiAction::Changed;
                                } else if self.custom_btn_rect(1).contains(x, y) {
                                    safety::open_config_folder(&persistence::cursors_dir());
                                } else if self.custom_btn_rect(2).contains(x, y) {
                                    return (UiAction::ReloadAssets, true);
                                }
                                for i in 0..4 {
                                    if self.theme_rect(i).contains(x, y) && !themes.is_empty() {
                                        if i == 3 && themes.len() > 4 && cfg.theme_idx >= 3 {
                                            cfg.theme_idx = (cfg.theme_idx + 1) % themes.len();
                                        } else {
                                            cfg.theme_idx = i.min(themes.len() - 1);
                                        }
                                        action = UiAction::Changed;
                                    }
                                }
                                let sl = self.size_slider_hit();
                                if sl.contains(x, y) {
                                    self.dragging = Some(0);
                                    Self::apply_slider(cfg, 0, (x - sl.x) / sl.w);
                                    action = UiAction::Changed;
                                }
                            }
                            Tab::Feel => {
                                if self.preset_rect(0).contains(x, y) { cfg.glider_rotate = false; cfg.lean = false; action = UiAction::Changed; }
                                else if self.preset_rect(1).contains(x, y) { cfg.glider_rotate = false; cfg.lean = true; action = UiAction::Changed; }
                                else if self.preset_rect(2).contains(x, y) { cfg.glider_rotate = true; cfg.lean = false; action = UiAction::Changed; }

                                for (i, ts) in TrailStyle::ALL.iter().enumerate() {
                                    if self.trail_style_rect(i).contains(x, y) { cfg.trail_style = *ts; action = UiAction::Changed; }
                                }
                                for (i, ps) in ParticleStyle::ALL.iter().enumerate() {
                                    if self.particle_style_rect(i).contains(x, y) { cfg.particle_style = *ps; action = UiAction::Changed; }
                                }
                                if self.snap_mode_rect(0).contains(x, y) { cfg.smart_snap = false; action = UiAction::Changed; }
                                else if self.snap_mode_rect(1).contains(x, y) { cfg.smart_snap = true; cfg.snap_mode = SnapMode::Halo; action = UiAction::Changed; }
                                else if self.snap_mode_rect(2).contains(x, y) { cfg.smart_snap = true; cfg.snap_mode = SnapMode::FocusLens; action = UiAction::Changed; }

                                for i in 0..6 {
                                    if self.feel_grid_rect(i).contains(x, y) {
                                        match i {
                                            0 => cfg.motion_blur = !cfg.motion_blur,
                                            1 => cfg.ripples = !cfg.ripples,
                                            2 => cfg.sparks = !cfg.sparks,
                                            3 => cfg.idle_breath = !cfg.idle_breath,
                                            4 => cfg.smart_snap = !cfg.smart_snap,
                                            5 => cfg.find_on_shake = !cfg.find_on_shake,
                                            _ => {}
                                        }
                                        action = UiAction::Changed;
                                    }
                                }
                            }
                            Tab::Tune => {
                                for i in 0..6 {
                                    let sl = self.tune_slider_rect(i);
                                    if sl.contains(x, y) {
                                        self.dragging = Some(i + 1);
                                        Self::apply_slider(cfg, i + 1, (x - sl.x) / sl.w);
                                        action = UiAction::Changed;
                                    }
                                }
                            }
                            Tab::System => {
                                if self.sys_row_rect(0).contains(x, y) { cfg.hide_native = !cfg.hide_native; action = UiAction::Changed; }
                                else if self.sys_row_rect(1).contains(x, y) { cfg.game_auto_pause = !cfg.game_auto_pause; action = UiAction::Changed; }
                                else if self.sys_row_rect(2).contains(x, y) {
                                    let want = !cfg.auto_start;
                                    if safety::set_auto_start(want) {
                                        cfg.auto_start = want;
                                        self.status_note = Some(if want {
                                            "Auto-start ON: launches quietly in System Tray on Windows login".into()
                                        } else {
                                            "Auto-start OFF: removed from Windows Startup".into()
                                        });
                                        action = UiAction::Changed;
                                    } else {
                                        cfg.auto_start = safety::is_auto_start_enabled();
                                        self.status_note = Some("Could not update Windows Startup registry key!".into());
                                    }
                                } else if self.sys_btn_rect(0).contains(x, y) { return (UiAction::Quit, true); }
                                else if self.sys_btn_rect(2).contains(x, y) { safety::open_config_folder(&persistence::app_dir()); }
                                else if self.sys_btn_rect(3).contains(x, y) {
                                    *cfg = AppSettings::default();
                                    let _ = safety::set_auto_start(false);
                                    self.status_note = Some("Defaults restored (auto-start turned OFF)".into());
                                    action = UiAction::Changed;
                                } else if self.sys_btn_rect(1).contains(x, y) {
                                    self.status_note = None;
                                    match self.update_status.clone() {
                                        UpdateStatus::Available { url, .. } if !url.is_empty() => {
                                            if updater::download_and_install(&url).is_ok() { return (UiAction::Quit, true); }
                                            self.update_status = UpdateStatus::Error("Download failed".into());
                                        }
                                        UpdateStatus::Checking => {}
                                        _ => {
                                            self.update_status = UpdateStatus::Checking;
                                            let (tx, rx) = std::sync::mpsc::channel();
                                            self.update_rx = Some(rx);
                                            std::thread::spawn(move || { let _ = tx.send(updater::check_latest_release()); });
                                        }
                                    }
                                    dirty = true;
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        (action, dirty)
    }

    pub unsafe fn draw(
        &mut self,
        cfg: &AppSettings,
        themes: &[Theme],
        customs: &[CustomCursor],
        auto_pause_reason: Option<&str>,
        dt: f32,
    ) {
        if !self.visible { return; }
        self.anim_t += dt;

        let target_w = if self.sidebar_open { 196.0 } else { 64.0 };
        self.sidebar_w += (target_w - self.sidebar_w) * (1.0 - (-16.0 * dt.min(0.05)).exp());
        let expanded = self.sidebar_w > 125.0;

        let pal = if cfg.ui_dark { PALETTE_DARK } else { PALETTE_LIGHT };
        let accent = ui_accent(cfg.ui_accent);
        let th = &themes[cfg.theme_idx.min(themes.len().saturating_sub(1))];
        let cx_base = self.cx();
        let cw_base = self.cw();

        self.pixmap.fill(Color::from_rgba8(pal.bg_window.r, pal.bg_window.g, pal.bg_window.b, 255));
        fill_rr(&mut self.pixmap, RectF::new(0.0, 0.0, self.sidebar_w, UI_H as f32), 0.0, pal.bg_sidebar);
        fill_rr(&mut self.pixmap, RectF::new(self.sidebar_w, 0.0, 1.0, UI_H as f32), 0.0, pal.border);
        stroke_rr(&mut self.pixmap, RectF::new(0.5, 0.5, UI_W as f32 - 1.0, UI_H as f32 - 1.0), 10.0, pal.border, 1.0);

        // Burger Button
        let bhov = BURGER_BTN.contains(self.hover_x, self.hover_y);
        fill_rr(&mut self.pixmap, BURGER_BTN, 9.0, if bhov { pal.bg_card } else { pal.subtle_fill });
        let mut bp = Paint::default(); bp.set_color(Color::from_rgba8(pal.text_primary.r, pal.text_primary.g, pal.text_primary.b, 255)); bp.anti_alias = true;
        let mut bpb = PathBuilder::new();
        for row in 0..3 {
            let ly = BURGER_BTN.y + 11.0 + row as f32 * 6.0;
            bpb.move_to(BURGER_BTN.x + 10.0, ly); bpb.line_to(BURGER_BTN.x + 26.0, ly);
        }
        if let Some(p) = bpb.finish() { self.pixmap.stroke_path(&p, &bp, &Stroke { width: 1.9, line_cap: LineCap::Round, ..Stroke::default() }, Transform::identity(), None); }

        fill_rr(&mut self.pixmap, RectF::new(self.sidebar_w + 1.0, 68.0, UI_W as f32 - self.sidebar_w - 1.0, 1.0), 0.0, pal.border);

        // Light / Dark Mode toggle + 3 Accent Swatches
        let mhov = MODE_BTN.contains(self.hover_x, self.hover_y);
        fill_rr(&mut self.pixmap, MODE_BTN, 9.0, if mhov { pal.bg_card_hover } else { pal.bg_card });
        stroke_rr(&mut self.pixmap, MODE_BTN, 9.0, pal.border, 1.0);
        for i in 0..3 {
            let dr = accent_dot_rect(i);
            let col = ui_accent(i);
            if cfg.ui_accent == i { stroke_circle(&mut self.pixmap, dr.x + 12.0, dr.y + 12.0, 10.5, col, 1.8); }
            fill_circle(&mut self.pixmap, dr.x + 12.0, dr.y + 12.0, 7.0, col);
        }
        for (btn, is_close) in [(MIN_BTN, false), (HIDE_BTN, false), (CLOSE_BTN, true)] {
            let hov = btn.contains(self.hover_x, self.hover_y);
            fill_rr(&mut self.pixmap, btn, 8.0, if hov && is_close { DANGER } else if hov { pal.bg_card_hover } else { pal.subtle_fill });
        }

        // Logo
        let lx = self.sidebar_w + 24.0;
        fill_rr(&mut self.pixmap, RectF::new(lx, 17.0, 34.0, 34.0), 10.0, accent);
        let mut up = PathBuilder::new(); up.move_to(lx + 10.0, 25.0); up.line_to(lx + 26.0, 34.0); up.line_to(lx + 17.0, 36.0); up.close();
        if let Some(p) = up.finish() { let mut fp = Paint::default(); fp.set_color(Color::from_rgba8(255, 255, 255, 255)); fp.anti_alias = true; self.pixmap.fill_path(&p, &fp, FillRule::Winding, Transform::identity(), None); }
        let mut lo = PathBuilder::new(); lo.move_to(lx + 10.0, 25.0); lo.line_to(lx + 17.0, 36.0); lo.line_to(lx + 14.0, 44.0); lo.close();
        if let Some(p) = lo.finish() { let mut fp = Paint::default(); fp.set_color(Color::from_rgba8(255, 255, 255, 190)); fp.anti_alias = true; self.pixmap.fill_path(&p, &fp, FillRule::Winding, Transform::identity(), None); }

        // Sidebar nav
        for (i, t) in Tab::ALL.iter().enumerate() {
            let r = self.nav_rect(i);
            let active = self.tab == *t;
            if active {
                fill_rr(&mut self.pixmap, r, 10.0, accent.with_alpha(0.15));
                stroke_rr(&mut self.pixmap, r, 10.0, accent.with_alpha(0.55), 1.2);
                fill_rr(&mut self.pixmap, RectF::new(r.x, r.y + 9.0, 3.5, r.h - 18.0), 2.0, accent);
            } else if r.contains(self.hover_x, self.hover_y) {
                fill_rr(&mut self.pixmap, r, 10.0, pal.subtle_fill);
            }
            draw_nav_icon(&mut self.pixmap, *t, r.x + 22.0, r.y + r.h / 2.0, if active { accent } else { pal.text_muted });
        }

        // Sidebar Live Preview
        if expanded {
            let pv = RectF::new(12.0, 304.0, (self.sidebar_w - 24.0).max(40.0), 178.0);
            fill_rr(&mut self.pixmap, pv, 14.0, pal.bg_stage);
            stroke_rr(&mut self.pixmap, pv, 14.0, pal.border, 1.0);
            let sway_x = (self.anim_t * 1.1).sin() * 18.0;
            let sway_y = (self.anim_t * 2.2).sin() * 6.0;
            let angle = if cfg.glider_rotate { (self.anim_t * 1.1).cos() * 38.0 } else if cfg.lean { (self.anim_t * 1.1).cos() * 12.0 } else { 0.0 };
            let cx = pv.x + pv.w / 2.0 + sway_x;
            let cy = pv.y + 84.0 + sway_y;
            stroke_circle(&mut self.pixmap, cx, cy, 20.0 + ((self.anim_t * 1.6).sin() * 0.5 + 0.5) * 10.0, accent.with_alpha(0.32), 1.3);
            let pstroke = if cfg.ui_dark { Rgba::new(248, 250, 252, 255) } else { Rgba::new(30, 36, 33, 255) };
            draw_shape_glyph(&mut self.pixmap, cfg.shape, cx, cy, cfg.size_scale * 1.35, th.fill, pstroke, accent, angle);
        }

        let pr = self.power_rect();
        let st_col = if !cfg.enabled || auto_pause_reason.is_some() { pal.text_muted } else { accent };
        fill_rr(&mut self.pixmap, pr, 11.0, st_col.with_alpha(if pr.contains(self.hover_x, self.hover_y) { 0.22 } else { 0.14 }));
        stroke_rr(&mut self.pixmap, pr, 11.0, st_col.with_alpha(0.55), 1.2);
        fill_circle(&mut self.pixmap, pr.x + 22.0, pr.y + pr.h / 2.0, 5.0, st_col);

        match self.tab {
            Tab::Look => {
                let gf = if cfg.ui_dark { Rgba::new(242, 245, 248, 255) } else { Rgba::new(30, 36, 33, 255) };
                let gs = if cfg.ui_dark { Rgba::new(20, 24, 32, 255) } else { Rgba::new(255, 255, 255, 255) };
                for (i, s) in CursorShape::ALL.iter().enumerate() {
                    let r = self.shape_rect(i);
                    let active = cfg.shape == *s;
                    fill_rr(&mut self.pixmap, r, 13.0, if active { accent.with_alpha(0.14) } else if r.contains(self.hover_x, self.hover_y) { pal.bg_card_hover } else { pal.bg_card });
                    stroke_rr(&mut self.pixmap, r, 13.0, if active { accent } else { pal.border }, if active { 1.7 } else { 1.0 });
                    draw_shape_glyph(&mut self.pixmap, *s, r.x + r.w / 2.0, r.y + 38.0, 1.22, gf, gs, accent, 0.0);
                }
                for (i, col) in [accent, SAGE, pal.text_muted].iter().enumerate() {
                    let b = self.custom_btn_rect(i);
                    let active = i == 0 && cfg.shape == CursorShape::Custom;
                    fill_rr(&mut self.pixmap, b, 10.0, if active { col.with_alpha(0.22) } else if b.contains(self.hover_x, self.hover_y) { pal.bg_card_hover } else { pal.bg_card });
                    stroke_rr(&mut self.pixmap, b, 10.0, if active { *col } else { pal.border }, if active { 1.5 } else { 1.0 });
                }
                for i in 0..4 {
                    let r = self.theme_rect(i);
                    let t_idx = if i == 3 && cfg.theme_idx >= 3 { cfg.theme_idx } else { i.min(themes.len() - 1) };
                    let active = cfg.theme_idx == t_idx;
                    fill_rr(&mut self.pixmap, r, 11.0, if active { accent.with_alpha(0.14) } else if r.contains(self.hover_x, self.hover_y) { pal.bg_card_hover } else { pal.bg_card });
                    stroke_rr(&mut self.pixmap, r, 11.0, if active { accent } else { pal.border }, if active { 1.6 } else { 1.0 });
                    fill_circle(&mut self.pixmap, r.x + 18.0, r.y + r.h / 2.0, 6.2, themes[t_idx].accent);
                }
                fill_rr(&mut self.pixmap, RectF::new(cx_base, 470.0, cw_base, 82.0), 14.0, pal.bg_card);
                stroke_rr(&mut self.pixmap, RectF::new(cx_base, 470.0, cw_base, 82.0), 14.0, pal.border, 1.0);
                let sl = self.size_slider_hit();
                fill_rr(&mut self.pixmap, RectF::new(sl.x, sl.y + 11.0, sl.w, 6.0), 3.0, pal.track_off);
                let frac = ((cfg.size_scale - 0.8) / 1.1).clamp(0.0, 1.0);
                fill_rr(&mut self.pixmap, RectF::new(sl.x, sl.y + 11.0, sl.w * frac, 6.0), 3.0, accent);
                fill_circle(&mut self.pixmap, sl.x + sl.w * frac, sl.y + 14.0, 9.5, accent);
                fill_circle(&mut self.pixmap, sl.x + sl.w * frac, sl.y + 14.0, 4.2, Rgba::new(255, 255, 255, 255));
            }
            Tab::Feel => {
                for (bar_y, count, active_idx, rect_fn) in [
                    (110.0, 3, if cfg.glider_rotate { 2 } else if cfg.lean { 1 } else { 0 }, 0),
                    (186.0, 4, TrailStyle::ALL.iter().position(|x| *x == cfg.trail_style).unwrap_or(0), 1),
                    (260.0, 4, ParticleStyle::ALL.iter().position(|x| *x == cfg.particle_style).unwrap_or(0), 2),
                    (334.0, 3, if !cfg.smart_snap { 0 } else if cfg.snap_mode == SnapMode::FocusLens { 2 } else { 1 }, 3),
                ] {
                    fill_rr(&mut self.pixmap, RectF::new(cx_base, bar_y, cw_base, 46.0), 12.0, pal.bg_card);
                    stroke_rr(&mut self.pixmap, RectF::new(cx_base, bar_y, cw_base, 46.0), 12.0, pal.border, 1.0);
                    for i in 0..count {
                        let r = match rect_fn {
                            0 => self.preset_rect(i),
                            1 => self.trail_style_rect(i),
                            2 => self.particle_style_rect(i),
                            _ => self.snap_mode_rect(i),
                        };
                        if i == active_idx { fill_rr(&mut self.pixmap, r, 9.0, accent.with_alpha(0.16)); stroke_rr(&mut self.pixmap, r, 9.0, accent, 1.3); }
                        else if r.contains(self.hover_x, self.hover_y) { fill_rr(&mut self.pixmap, r, 9.0, pal.bg_card_hover); }
                    }
                }
                let vals = [cfg.motion_blur, cfg.ripples, cfg.sparks, cfg.idle_breath, cfg.smart_snap, cfg.find_on_shake];
                for (i, on) in vals.iter().enumerate() {
                    let r = self.feel_grid_rect(i);
                    fill_rr(&mut self.pixmap, r, 12.0, if r.contains(self.hover_x, self.hover_y) { pal.bg_card_hover } else { pal.bg_card });
                    stroke_rr(&mut self.pixmap, r, 12.0, if *on { accent.with_alpha(0.45) } else { pal.border }, 1.0);
                    let pill = RectF::new(r.x + r.w - 54.0, r.y + 16.0, 40.0, 24.0);
                    fill_rr(&mut self.pixmap, pill, 12.0, if *on { accent } else { pal.track_off });
                    fill_circle(&mut self.pixmap, if *on { pill.x + 28.0 } else { pill.x + 12.0 }, pill.y + 12.0, 8.2, Rgba::new(255, 255, 255, 255));
                }
            }
            Tab::Tune => {
                let fracs = [
                    (cfg.response_speed - 0.3) / 1.7,
                    (cfg.trail_length - 0.15) / 0.85,
                    cfg.glider_gravity / 2.0,
                    (cfg.glider_momentum - 0.2) / 1.8,
                    (cfg.click_bounce - 0.2) / 1.8,
                    (cfg.snap_opacity - 0.15) / 0.85,
                ];
                for (i, f) in fracs.iter().enumerate() {
                    let sl = self.tune_slider_rect(i);
                    fill_rr(&mut self.pixmap, RectF::new(cx_base, sl.y - 34.0, cw_base, 66.0), 13.0, pal.bg_card);
                    stroke_rr(&mut self.pixmap, RectF::new(cx_base, sl.y - 34.0, cw_base, 66.0), 13.0, pal.border, 1.0);
                    let fc = f.clamp(0.0, 1.0);
                    fill_rr(&mut self.pixmap, RectF::new(sl.x, sl.y + 10.0, sl.w, 6.0), 3.0, pal.track_off);
                    fill_rr(&mut self.pixmap, RectF::new(sl.x, sl.y + 10.0, sl.w * fc, 6.0), 3.0, accent);
                    fill_circle(&mut self.pixmap, sl.x + sl.w * fc, sl.y + 13.0, 9.5, accent);
                    fill_circle(&mut self.pixmap, sl.x + sl.w * fc, sl.y + 13.0, 4.2, Rgba::new(255, 255, 255, 255));
                }
            }
            Tab::System => {
                let vals = [cfg.hide_native, cfg.game_auto_pause, cfg.auto_start];
                for (i, on) in vals.iter().enumerate() {
                    let r = self.sys_row_rect(i);
                    fill_rr(&mut self.pixmap, r, 14.0, if r.contains(self.hover_x, self.hover_y) { pal.bg_card_hover } else { pal.bg_card });
                    stroke_rr(&mut self.pixmap, r, 14.0, pal.border, 1.0);
                    let pill = RectF::new(r.x + r.w - 64.0, r.y + 20.0, 46.0, 28.0);
                    fill_rr(&mut self.pixmap, pill, 14.0, if *on { accent } else { pal.track_off });
                    fill_circle(&mut self.pixmap, if *on { pill.x + 32.0 } else { pill.x + 14.0 }, pill.y + 14.0, 10.0, Rgba::new(255, 255, 255, 255));
                }
                for (i, col) in [DANGER, accent, SAGE, Rgba::new(201, 138, 26, 255)].iter().enumerate() {
                    let b = self.sys_btn_rect(i);
                    fill_rr(&mut self.pixmap, b, 12.0, col.with_alpha(if b.contains(self.hover_x, self.hover_y) { 0.22 } else { 0.12 }));
                    stroke_rr(&mut self.pixmap, b, 12.0, col.with_alpha(0.65), 1.3);
                }
                fill_rr(&mut self.pixmap, RectF::new(cx_base, 438.0, cw_base, 130.0), 14.0, pal.bg_card);
                stroke_rr(&mut self.pixmap, RectF::new(cx_base, 438.0, cw_base, 130.0), 14.0, pal.border, 1.0);
            }
        }

        // Atomic offscreen double-buffer blit (0% flicker!)
        let out_slice = std::slice::from_raw_parts_mut(self.bits_ptr as *mut u8, (UI_W * UI_H * 4) as usize);
        for (s, d) in self.pixmap.data().chunks_exact(4).zip(out_slice.chunks_exact_mut(4)) {
            d[0] = s[2]; d[1] = s[1]; d[2] = s[0]; d[3] = 255;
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

        let c_pri = rgb_to_bgr(pal.text_primary);
        let c_mut = rgb_to_bgr(pal.text_muted);
        let c_acc = rgb_to_bgr(accent);
        let c_sage = rgb_to_bgr(SAGE);
        let c_danger = rgb_to_bgr(DANGER);
        let c_close_txt = if CLOSE_BTN.contains(self.hover_x, self.hover_y) { 0x00FFFFFFu32 } else { c_pri };

        txt(self.f_title, c_pri, "Smooth Cursor", RectF::new(lx + 46.0, 14.0, 260.0, 24.0), DT_LEFT | DT_SINGLELINE);
        let sub_hdr = format!("v{}  ·  {}  ·  Full Customization Studio", APP_VERSION, if cfg.ui_dark { "Dark" } else { "Light" });
        txt(self.f_sub, c_mut, &sub_hdr, RectF::new(lx + 46.0, 38.0, 360.0, 18.0), DT_LEFT | DT_SINGLELINE);
        txt(self.f_sub, c_pri, if cfg.ui_dark { "Light" } else { "Dark" }, MODE_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        txt(self.f_btn, c_pri, "—", MIN_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        txt(self.f_sub, c_pri, "Hide", HIDE_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        txt(self.f_btn, c_close_txt, "×", CLOSE_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        if expanded {
            for (i, t) in Tab::ALL.iter().enumerate() {
                let r = self.nav_rect(i);
                txt(self.f_sec, if self.tab == *t { c_pri } else { c_mut }, t.label(), RectF::new(r.x + 44.0, r.y, r.w - 50.0, r.h), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            }
            let st_lbl = if !cfg.enabled { "Paused" } else if auto_pause_reason.is_some() { "Auto-Paused" } else { "Running" };
            txt(self.f_btn, c_pri, st_lbl, RectF::new(pr.x + 34.0, pr.y, pr.w - 40.0, pr.h), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            txt(self.f_sub, c_mut, "Live Preview", RectF::new(12.0, 316.0, self.sidebar_w - 24.0, 18.0), DT_CENTER | DT_SINGLELINE);
            txt(self.f_btn, c_pri, cfg.shape.name(), RectF::new(12.0, 434.0, self.sidebar_w - 24.0, 20.0), DT_CENTER | DT_SINGLELINE);
            txt(self.f_sub, c_mut, &format!("{:.2}x", cfg.size_scale), RectF::new(12.0, 454.0, self.sidebar_w - 24.0, 16.0), DT_CENTER | DT_SINGLELINE);
        }

        match self.tab {
            Tab::Look => {
                txt(self.f_sec, c_pri, "Cursor Shape", RectF::new(cx_base, 86.0, 240.0, 20.0), DT_LEFT | DT_SINGLELINE);
                let labels = ["Classic", "Rounded", "Stealth Jet", "Hollow", "Fluid Drop", "Zen Ring", "Crosshair", "Pixel"];
                for (i, lbl) in labels.iter().enumerate() {
                    let r = self.shape_rect(i);
                    txt(self.f_sub, if cfg.shape == CursorShape::ALL[i] { c_pri } else { c_mut }, lbl, RectF::new(r.x, r.y + 66.0, r.w, 20.0), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }
                let c_lbl = if customs.is_empty() { "No Custom PNG".to_string() } else { format!("Custom: {}", customs[cfg.custom_cursor_idx % customs.len()].name) };
                txt(self.f_sub, if cfg.shape == CursorShape::Custom { c_pri } else { c_mut }, &c_lbl, self.custom_btn_rect(0), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                txt(self.f_sub, c_sage, "Open cursors/", self.custom_btn_rect(1), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                txt(self.f_sub, c_pri, "Reload Assets", self.custom_btn_rect(2), DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                txt(self.f_sec, c_pri, &format!("Color Theme ({} loaded · themes/*.toml)", themes.len()), RectF::new(cx_base, 380.0, cw_base, 20.0), DT_LEFT | DT_SINGLELINE);
                for i in 0..4 {
                    let r = self.theme_rect(i);
                    let t_idx = if i == 3 && cfg.theme_idx >= 3 { cfg.theme_idx } else { i.min(themes.len() - 1) };
                    let short = themes[t_idx].name.split_whitespace().next().unwrap_or("Theme");
                    let lbl = if i == 3 && themes.len() > 4 { format!("{} »", short) } else { short.to_string() };
                    txt(self.f_btn, if cfg.theme_idx == t_idx { c_pri } else { c_mut }, &lbl, RectF::new(r.x + 32.0, r.y, r.w - 38.0, r.h), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                }
                txt(self.f_sec, c_pri, "Pointer Size", RectF::new(cx_base + 20.0, 486.0, 200.0, 20.0), DT_LEFT | DT_SINGLELINE);
                txt(self.f_sec, c_acc, &format!("{:.2}x", cfg.size_scale), RectF::new(cx_base + cw_base - 96.0, 486.0, 76.0, 20.0), DT_CENTER | DT_SINGLELINE);
            }
            Tab::Feel => {
                txt(self.f_sec, c_pri, "Movement Style", RectF::new(cx_base, 86.0, 240.0, 20.0), DT_LEFT | DT_SINGLELINE);
                for (i, lbl) in ["Natural (No Tilt)", "Gentle Lean", "Glider (Gravity)"].iter().enumerate() {
                    let active = (i == 0 && !cfg.lean && !cfg.glider_rotate) || (i == 1 && cfg.lean && !cfg.glider_rotate) || (i == 2 && cfg.glider_rotate);
                    txt(self.f_btn, if active { c_pri } else { c_mut }, lbl, self.preset_rect(i), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }
                txt(self.f_sec, c_pri, "Motion Trail Style", RectF::new(cx_base, 162.0, 240.0, 20.0), DT_LEFT | DT_SINGLELINE);
                for (i, ts) in TrailStyle::ALL.iter().enumerate() {
                    txt(self.f_btn, if cfg.trail_style == *ts { c_pri } else { c_mut }, ts.label(), self.trail_style_rect(i), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }
                txt(self.f_sec, c_pri, "Click Particle Style", RectF::new(cx_base, 236.0, 240.0, 20.0), DT_LEFT | DT_SINGLELINE);
                for (i, ps) in ParticleStyle::ALL.iter().enumerate() {
                    txt(self.f_btn, if cfg.particle_style == *ps { c_pri } else { c_mut }, ps.label(), self.particle_style_rect(i), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }
                txt(self.f_sec, c_pri, "Smart Snap Style", RectF::new(cx_base, 310.0, 240.0, 20.0), DT_LEFT | DT_SINGLELINE);
                for (i, lbl) in ["Off", "Snap Halo (0ms Tip)", "Focus Lens (Spotlight)"].iter().enumerate() {
                    let active = (i == 0 && !cfg.smart_snap)
                        || (i == 1 && cfg.smart_snap && cfg.snap_mode == SnapMode::Halo)
                        || (i == 2 && cfg.smart_snap && cfg.snap_mode == SnapMode::FocusLens);
                    txt(self.f_btn, if active { c_pri } else { c_mut }, lbl, self.snap_mode_rect(i), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }
                let items = [
                    ("Motion Trail", "Enable trailing line/dots"),
                    ("Click Ripples", "Expanding pulse rings"),
                    ("Click Particles", "Sparks, stars or confetti"),
                    ("Idle Float & Breath", "Live wallpaper sway"),
                    ("Smart Snap", "Highlight buttons & rows"),
                    ("Shake to Find", "Radar pulse on shake"),
                ];
                for (i, (title, desc)) in items.iter().enumerate() {
                    let r = self.feel_grid_rect(i);
                    txt(self.f_sec, c_pri, title, RectF::new(r.x + 14.0, r.y + 9.0, r.w - 72.0, 18.0), DT_LEFT | DT_SINGLELINE);
                    txt(self.f_sub, c_mut, desc, RectF::new(r.x + 14.0, r.y + 29.0, r.w - 72.0, 16.0), DT_LEFT | DT_SINGLELINE);
                }
            }
            Tab::Tune => {
                txt(self.f_sec, c_pri, "Full Physics & Effects Tuning (Auto-Saved)", RectF::new(cx_base, 86.0, 380.0, 20.0), DT_LEFT | DT_SINGLELINE);
                let sliders = [
                    ("Hover / Response Speed", format!("{:.2}x", cfg.response_speed)),
                    ("Motion Trail Length", format!("{}%", (cfg.trail_length * 100.0).round() as u32)),
                    ("Glider Gravity (0 = Zero-G!)", format!("{:.2}x", cfg.glider_gravity)),
                    ("Glider Swing / Momentum", format!("{:.2}x", cfg.glider_momentum)),
                    ("Click Bounce Strength", format!("{:.2}x", cfg.click_bounce)),
                    ("Smart Snap Glow & Opacity", format!("{}%", (cfg.snap_opacity * 100.0).round() as u32)),
                ];
                for (i, (title, val)) in sliders.iter().enumerate() {
                    let sl = self.tune_slider_rect(i);
                    txt(self.f_sec, c_pri, title, RectF::new(sl.x, sl.y - 24.0, 320.0, 18.0), DT_LEFT | DT_SINGLELINE);
                    txt(self.f_sec, c_acc, val, RectF::new(sl.x + sl.w - 76.0, sl.y - 24.0, 76.0, 18.0), DT_CENTER | DT_SINGLELINE);
                }
            }
            Tab::System => {
                txt(self.f_sec, c_pri, "Safety, Games & Persistence", RectF::new(cx_base, 86.0, 320.0, 20.0), DT_LEFT | DT_SINGLELINE);
                let rows = [
                    ("Hide Default Windows Cursor", "Watchdog-protected: always restores even on hard-kill"),
                    ("Game & Fullscreen Auto-Pause", "Automatically pauses in fullscreen games & excluded apps"),
                    ("Start with Windows", "Launch quietly in System Tray when you sign in (HKCU Run)"),
                ];
                for (i, (title, desc)) in rows.iter().enumerate() {
                    let r = self.sys_row_rect(i);
                    txt(self.f_sec, c_pri, title, RectF::new(r.x + 18.0, r.y + 13.0, r.w - 92.0, 20.0), DT_LEFT | DT_SINGLELINE);
                    txt(self.f_sub, c_mut, desc, RectF::new(r.x + 18.0, r.y + 35.0, r.w - 92.0, 18.0), DT_LEFT | DT_SINGLELINE);
                }
                txt(self.f_btn, c_danger, "Quit & Restore", self.sys_btn_rect(0), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                let u_lbl = match &self.update_status {
                    UpdateStatus::Idle => "Check Updates",
                    UpdateStatus::Checking => "Checking...",
                    UpdateStatus::UpToDate => "Up to Date!",
                    UpdateStatus::Available { .. } => "Install Update",
                    UpdateStatus::Error(_) => "Retry Check",
                };
                txt(self.f_btn, c_pri, u_lbl, self.sys_btn_rect(1), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                txt(self.f_btn, c_sage, "Open Config", self.sys_btn_rect(2), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                txt(self.f_btn, rgb_to_bgr(Rgba::new(201, 138, 26, 255)), "Reset Defaults", self.sys_btn_rect(3), DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                let st_line = match auto_pause_reason {
                    Some(reason) => format!("Status: Auto-Paused ({})", reason),
                    None => match &self.status_note {
                        Some(note) => note.clone(),
                        None => match &self.update_status {
                            UpdateStatus::Idle => format!("{} custom cursors  ·  {} themes  ·  {} excluded apps", customs.len(), themes.len(), cfg.excluded_apps.len()),
                            UpdateStatus::Checking => "Checking GitHub Releases...".to_string(),
                            UpdateStatus::UpToDate => format!("v{} is the latest version on GitHub.", APP_VERSION),
                            UpdateStatus::Available { tag, .. } => format!("New update: {} — click Install Update!", tag),
                            UpdateStatus::Error(e) => e.clone(),
                        },
                    },
                };
                txt(self.f_sec, c_pri, "Live Status & Shortcuts", RectF::new(cx_base + 20.0, 456.0, 260.0, 20.0), DT_LEFT | DT_SINGLELINE);
                txt(self.f_sub, c_mut, &st_line, RectF::new(cx_base + 20.0, 484.0, cw_base - 40.0, 18.0), DT_LEFT | DT_SINGLELINE);
                txt(self.f_sub, c_mut, "Ctrl+Alt+O Panel · Ctrl+Alt+F Find · Ctrl+Alt+P Pause · Ctrl+Alt+Q Quit", RectF::new(cx_base + 20.0, 510.0, cw_base - 40.0, 18.0), DT_LEFT | DT_SINGLELINE);
                txt(self.f_sub, c_mut, "Close (×) exits & restores cursor · Hide minimizes to System Tray", RectF::new(cx_base + 20.0, 534.0, cw_base - 40.0, 18.0), DT_LEFT | DT_SINGLELINE);
            }
        }

        let hdc = GetDC(self.hwnd);
        let _ = BitBlt(hdc, 0, 0, UI_W, UI_H, mdc, 0, 0, SRCCOPY);
        let _ = ReleaseDC(self.hwnd, hdc);
    }
}

impl Drop for SettingsUi {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.f_title);
            let _ = DeleteObject(self.f_sec);
            let _ = DeleteObject(self.f_btn);
            let _ = DeleteObject(self.f_sub);
            SelectObject(self.mem_dc, self.old_obj);
            let _ = DeleteObject(self.mem_bmp);
            let _ = DeleteDC(self.mem_dc);
        }
    }
}
