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

use crate::config::{AppSettings, CursorShape, Rgba, SnapMode, Theme};
use crate::persistence;
use crate::safety;
use crate::updater::{self, UpdateStatus, APP_VERSION};

pub const UI_W: i32 = 940;
pub const UI_H: i32 = 620;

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
    bg_window: Rgba::new(246, 247, 244, 255),     // #F6F7F4 Warm Porcelain Ivory
    bg_sidebar: Rgba::new(236, 239, 233, 255),    // #ECEFE9 Soft Pearl
    bg_card: Rgba::new(255, 255, 255, 255),       // #FFFFFF Crisp White
    bg_card_hover: Rgba::new(242, 245, 240, 255), // #F2F5F0 Soft Tint
    bg_stage: Rgba::new(229, 234, 226, 255),      // #E5EAE2 Calm Soft Stage
    border: Rgba::new(30, 36, 33, 24),
    track_off: Rgba::new(209, 215, 206, 255),
    text_primary: Rgba::new(30, 36, 33, 255),
    text_muted: Rgba::new(100, 112, 104, 255),
    subtle_fill: Rgba::new(30, 36, 33, 14),
};

const PALETTE_DARK: UiPalette = UiPalette {
    bg_window: Rgba::new(17, 20, 25, 255),        // #111419 Deep Obsidian Slate
    bg_sidebar: Rgba::new(22, 26, 34, 255),       // #161A22
    bg_card: Rgba::new(29, 34, 44, 255),          // #1D222C
    bg_card_hover: Rgba::new(39, 45, 58, 255),    // #272D3A
    bg_stage: Rgba::new(24, 28, 37, 255),         // #181C25
    border: Rgba::new(255, 255, 255, 24),
    track_off: Rgba::new(56, 63, 76, 255),
    text_primary: Rgba::new(242, 245, 248, 255),
    text_muted: Rgba::new(154, 163, 176, 255),
    subtle_fill: Rgba::new(255, 255, 255, 14),
};

const DANGER: Rgba = Rgba::new(217, 78, 90, 255); // #D94E5A Soft Coral Red
const SAGE: Rgba = Rgba::new(30, 158, 107, 255);  // #1E9E6B Fresh Emerald

const UI_ACCENTS: [Rgba; 3] = [
    Rgba::new(30, 158, 107, 255),  // 0: Emerald Green (#1E9E6B)
    Rgba::new(201, 138, 26, 255),  // 1: Warm Gold (#C98A1A)
    Rgba::new(217, 78, 90, 255),   // 2: Soft Coral Red (#D94E5A)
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
    System,
}

impl Tab {
    const ALL: [Tab; 3] = [Self::Look, Self::Feel, Self::System];
    fn label(self) -> &'static str {
        match self {
            Self::Look => "Look",
            Self::Feel => "Feel",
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
            // Sleek pointer icon
            let mut pb = PathBuilder::new();
            pb.move_to(cx - 5.0, cy - 7.0);
            pb.line_to(cx - 5.0, cy + 6.0);
            pb.line_to(cx - 1.5, cy + 2.8);
            pb.line_to(cx + 1.5, cy + 7.2);
            pb.line_to(cx + 3.5, cy + 6.0);
            pb.line_to(cx + 0.5, cy + 1.8);
            pb.line_to(cx + 5.5, cy + 1.5);
            pb.close();
            if let Some(p) = pb.finish() {
                pm.stroke_path(&p, &paint, &st, Transform::identity(), None);
            }
        }
        Tab::Feel => {
            // Smooth wave icon
            let mut pb = PathBuilder::new();
            pb.move_to(cx - 7.0, cy + 2.0);
            pb.cubic_to(cx - 3.5, cy - 6.0, cx + 1.0, cy + 8.0, cx + 7.0, cy - 2.0);
            if let Some(p) = pb.finish() {
                pm.stroke_path(&p, &paint, &st, Transform::identity(), None);
            }
        }
        Tab::System => {
            // Sliders icon
            let mut pb = PathBuilder::new();
            pb.move_to(cx - 6.5, cy - 3.5); pb.line_to(cx + 6.5, cy - 3.5);
            pb.move_to(cx - 6.5, cy + 3.5); pb.line_to(cx + 6.5, cy + 3.5);
            if let Some(p) = pb.finish() {
                pm.stroke_path(&p, &paint, &st, Transform::identity(), None);
            }
            fill_circle(pm, cx - 2.0, cy - 3.5, 2.5, col);
            fill_circle(pm, cx + 2.5, cy + 3.5, 2.5, col);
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
                let mut rf = Paint::default();
                rf.set_color(Color::from_rgba8(255, 255, 255, 16));
                rf.anti_alias = true;
                pm.fill_path(&p, &rf, FillRule::Winding, cxf, None);
                pm.stroke_path(&p, &strk, &st, cxf, None);
            }
            if let Some(d) = PathBuilder::from_circle(0.0, 0.0, 2.8) {
                pm.fill_path(&d, &acc, FillRule::Winding, cxf, None);
            }
        }
        CursorShape::Cross => {
            let cxf = Transform::identity().pre_translate(cx, cy).pre_rotate(angle_deg).pre_scale(scale, scale);
            let mut pb = PathBuilder::new();
            pb.move_to(0.0, -11.0); pb.line_to(0.0, -4.5);
            pb.move_to(0.0, 4.5); pb.line_to(0.0, 11.0);
            pb.move_to(-11.0, 0.0); pb.line_to(-4.5, 0.0);
            pb.move_to(4.5, 0.0); pb.line_to(11.0, 0.0);
            if let Some(p) = pb.finish() {
                pm.stroke_path(&p, &strk, &Stroke { width: 2.2, line_cap: LineCap::Round, ..Stroke::default() }, cxf, None);
            }
            if let Some(d) = PathBuilder::from_circle(0.0, 0.0, 2.3) {
                pm.fill_path(&d, &acc, FillRule::Winding, cxf, None);
            }
        }
        _ => {
            let mut pb = PathBuilder::new();
            match shape {
                CursorShape::Classic | CursorShape::Hollow => {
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
                    let mut hf = Paint::default();
                    hf.set_color(Color::from_rgba8(20, 24, 34, 48));
                    hf.anti_alias = true;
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

const MIN_BTN: RectF = RectF::new(792.0, 18.0, 34.0, 32.0);
const HIDE_BTN: RectF = RectF::new(834.0, 18.0, 50.0, 32.0);
const CLOSE_BTN: RectF = RectF::new(892.0, 18.0, 34.0, 32.0);
const BURGER_BTN: RectF = RectF::new(14.0, 18.0, 36.0, 34.0);

const MODE_BTN: RectF = RectF::new(626.0, 18.0, 56.0, 32.0);
fn accent_dot_rect(i: usize) -> RectF {
    RectF::new(692.0 + i as f32 * 28.0, 22.0, 24.0, 24.0)
}

pub struct SettingsUi {
    pub hwnd: HWND,
    pub visible: bool,
    tab: Tab,
    sidebar_open: bool,
    sidebar_w: f32,
    hover_x: f32,
    hover_y: f32,
    dragging_slider: bool,
    dragging_snap_slider: bool,
    anim_t: f32,
    update_status: UpdateStatus,
    update_rx: Option<std::sync::mpsc::Receiver<UpdateStatus>>,
    pixmap: Pixmap,
    // Offscreen double-buffer GDI objects (100% ZERO flicker!)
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
            if msg == WM_LBUTTONDOWN && y <= 66 && x >= 60 && x <= 618 {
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
    pub unsafe fn new(hinstance: HINSTANCE) -> Self {
        let class_name = wide("SmoothCursorDrawerClass");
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
        // Solid warm-bright frosted glass (96% opacity — super crisp & airy!)
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 245, LWA_ALPHA);
        let rgn = CreateRoundRectRgn(0, 0, UI_W + 1, UI_H + 1, 20, 20);
        let _ = SetWindowRgn(hwnd, rgn, true);
        let _ = ShowWindow(hwnd, SW_SHOW);

        // Offscreen double-buffer DIB section (eliminates 100% of text flickering!)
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
        let mem_bmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
            .expect("Failed to create UI double buffer");
        let old_obj = SelectObject(mem_dc, mem_bmp);
        let _ = ReleaseDC(hwnd, screen_dc);

        let face = wide("Segoe UI");
        let f_title = CreateFontW(-19, 0, 0, 0, FW_BOLD.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, PCWSTR(face.as_ptr()));
        let f_sec = CreateFontW(-14, 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, PCWSTR(face.as_ptr()));
        let f_btn = CreateFontW(-13, 0, 0, 0, FW_MEDIUM.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, PCWSTR(face.as_ptr()));
        let f_sub = CreateFontW(-12, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, PCWSTR(face.as_ptr()));

        Self {
            hwnd,
            visible: true,
            tab: Tab::Look,
            sidebar_open: true,
            sidebar_w: 196.0,
            hover_x: -100.0,
            hover_y: -100.0,
            dragging_slider: false,
            dragging_snap_slider: false,
            anim_t: 0.0,
            update_status: UpdateStatus::Idle,
            update_rx: None,
            pixmap: Pixmap::new(UI_W as u32, UI_H as u32).unwrap(),
            mem_dc,
            mem_bmp,
            old_obj,
            bits_ptr,
            f_title,
            f_sec,
            f_btn,
            f_sub,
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

    fn nav_rect(&self, i: usize) -> RectF {
        RectF::new(10.0, 96.0 + i as f32 * 52.0, (self.sidebar_w - 20.0).max(44.0), 42.0)
    }

    fn power_rect(&self) -> RectF {
        RectF::new(10.0, UI_H as f32 - 62.0, (self.sidebar_w - 20.0).max(44.0), 42.0)
    }

    fn content_x(&self) -> f32 {
        self.sidebar_w + 24.0
    }

    fn content_w(&self) -> f32 {
        (UI_W as f32) - self.content_x() - 24.0
    }

    fn shape_rect(&self, i: usize) -> RectF {
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        let gap = 12.0;
        let cw = (self.content_w() - gap * 3.0) / 4.0;
        RectF::new(self.content_x() + col * (cw + gap), 116.0 + row * 116.0, cw, 104.0)
    }

    fn theme_rect(&self, i: usize) -> RectF {
        let gap = 12.0;
        let cw = (self.content_w() - gap * 3.0) / 4.0;
        RectF::new(self.content_x() + i as f32 * (cw + gap), 382.0, cw, 46.0)
    }

    fn size_slider_hit(&self) -> RectF {
        RectF::new(self.content_x() + 20.0, 488.0, self.content_w() - 40.0, 28.0)
    }

    fn preset_rect(&self, i: usize) -> RectF {
        let gap = 8.0;
        let cw = (self.content_w() - 12.0 - gap * 2.0) / 3.0;
        RectF::new(self.content_x() + 6.0 + i as f32 * (cw + gap), 120.0, cw, 38.0)
    }

    fn snap_mode_rect(&self, i: usize) -> RectF {
        let gap = 8.0;
        let cw = (self.content_w() - 12.0 - gap) / 2.0;
        RectF::new(self.content_x() + 6.0 + i as f32 * (cw + gap), 204.0, cw, 36.0)
    }

    fn feel_grid_rect(&self, i: usize) -> RectF {
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        let gap = 12.0;
        let cw = (self.content_w() - gap) / 2.0;
        RectF::new(self.content_x() + col * (cw + gap), 266.0 + row * 72.0, cw, 62.0)
    }

    fn snap_slider_hit(&self) -> RectF {
        RectF::new(self.content_x() + 20.0, 520.0, self.content_w() - 40.0, 28.0)
    }

    fn sys_row_rect(&self, i: usize) -> RectF {
        RectF::new(self.content_x(), 116.0 + i as f32 * 80.0, self.content_w(), 68.0)
    }

    fn sys_btn_rect(&self, i: usize) -> RectF {
        let gap = 12.0;
        let bw = (self.content_w() - gap * 2.0) / 3.0;
        RectF::new(self.content_x() + i as f32 * (bw + gap), 380.0, bw, 44.0)
    }

    pub unsafe fn process_events(&mut self, cfg: &mut AppSettings, themes: &[Theme]) -> (UiAction, bool) {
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
                    if self.dragging_slider && self.tab == Tab::Look {
                        let sl = self.size_slider_hit();
                        let frac = ((x - sl.x) / sl.w).clamp(0.0, 1.0);
                        cfg.size_scale = 0.8 + frac * 1.1;
                        action = UiAction::Changed;
                    } else if self.dragging_snap_slider && self.tab == Tab::Feel {
                        let sl = self.snap_slider_hit();
                        let frac = ((x - sl.x) / sl.w).clamp(0.0, 1.0);
                        cfg.snap_opacity = 0.15 + frac * 0.85;
                        action = UiAction::Changed;
                    }
                }
                WM_LBUTTONUP => {
                    self.dragging_slider = false;
                    self.dragging_snap_slider = false;
                }
                WM_LBUTTONDOWN => {
                    dirty = true;
                    if BURGER_BTN.contains(x, y) {
                        self.sidebar_open = !self.sidebar_open;
                    } else if MODE_BTN.contains(x, y) {
                        cfg.ui_dark = !cfg.ui_dark;
                        action = UiAction::Changed;
                    } else if accent_dot_rect(0).contains(x, y) {
                        cfg.ui_accent = 0; // Emerald Green
                        action = UiAction::Changed;
                    } else if accent_dot_rect(1).contains(x, y) {
                        cfg.ui_accent = 1; // Warm Gold
                        action = UiAction::Changed;
                    } else if accent_dot_rect(2).contains(x, y) {
                        cfg.ui_accent = 2; // Soft Coral Red
                        action = UiAction::Changed;
                    } else if MIN_BTN.contains(x, y) {
                        let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
                    } else if HIDE_BTN.contains(x, y) {
                        return (UiAction::Hide, true);
                    } else if CLOSE_BTN.contains(x, y) {
                        return (UiAction::Quit, true);
                    } else if self.power_rect().contains(x, y) {
                        cfg.enabled = !cfg.enabled;
                        action = UiAction::Changed;
                    } else {
                        for (i, t) in Tab::ALL.iter().enumerate() {
                            if self.nav_rect(i).contains(x, y) { self.tab = *t; }
                        }
                        match self.tab {
                            Tab::Look => {
                                for (i, s) in CursorShape::ALL.iter().enumerate() {
                                    if self.shape_rect(i).contains(x, y) {
                                        cfg.shape = *s;
                                        action = UiAction::Changed;
                                    }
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
                                if self.size_slider_hit().contains(x, y) {
                                    self.dragging_slider = true;
                                    let sl = self.size_slider_hit();
                                    let frac = ((x - sl.x) / sl.w).clamp(0.0, 1.0);
                                    cfg.size_scale = 0.8 + frac * 1.1;
                                    action = UiAction::Changed;
                                }
                            }
                            Tab::Feel => {
                                if self.preset_rect(0).contains(x, y) { cfg.glider_rotate = false; cfg.lean = false; action = UiAction::Changed; }
                                else if self.preset_rect(1).contains(x, y) { cfg.glider_rotate = false; cfg.lean = true; action = UiAction::Changed; }
                                else if self.preset_rect(2).contains(x, y) { cfg.glider_rotate = true; cfg.lean = false; action = UiAction::Changed; }

                                if self.snap_mode_rect(0).contains(x, y) { cfg.snap_mode = SnapMode::Halo; action = UiAction::Changed; }
                                else if self.snap_mode_rect(1).contains(x, y) { cfg.snap_mode = SnapMode::FocusLens; action = UiAction::Changed; }
                                if self.snap_slider_hit().contains(x, y) {
                                    self.dragging_snap_slider = true;
                                    let sl = self.snap_slider_hit();
                                    let frac = ((x - sl.x) / sl.w).clamp(0.0, 1.0);
                                    cfg.snap_opacity = 0.15 + frac * 0.85;
                                    action = UiAction::Changed;
                                }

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
                            Tab::System => {
                                if self.sys_row_rect(0).contains(x, y) { cfg.hide_native = !cfg.hide_native; action = UiAction::Changed; }
                                else if self.sys_row_rect(1).contains(x, y) { cfg.game_auto_pause = !cfg.game_auto_pause; action = UiAction::Changed; }
                                else if self.sys_row_rect(2).contains(x, y) {
                                    cfg.auto_start = !cfg.auto_start;
                                    let _ = safety::set_auto_start(cfg.auto_start);
                                    action = UiAction::Changed;
                                } else if self.sys_btn_rect(0).contains(x, y) {
                                    return (UiAction::Quit, true);
                                } else if self.sys_btn_rect(2).contains(x, y) {
                                    safety::open_config_folder(&persistence::app_dir());
                                } else if self.sys_btn_rect(1).contains(x, y) {
                                    match self.update_status.clone() {
                                        UpdateStatus::Available { url, .. } if !url.is_empty() => {
                                            if updater::download_and_install(&url).is_ok() {
                                                return (UiAction::Quit, true);
                                            }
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

    pub unsafe fn draw(&mut self, cfg: &AppSettings, themes: &[Theme], auto_pause_reason: Option<&str>, dt: f32) {
        if !self.visible { return; }
        self.anim_t += dt;

        // Smooth animated slide for left navigation drawer
        let target_w = if self.sidebar_open { 196.0 } else { 64.0 };
        self.sidebar_w += (target_w - self.sidebar_w) * (1.0 - (-16.0 * dt.min(0.05)).exp());
        let expanded = self.sidebar_w > 125.0;

        let pal = if cfg.ui_dark { PALETTE_DARK } else { PALETTE_LIGHT };
        let accent = ui_accent(cfg.ui_accent);
        let th = &themes[cfg.theme_idx.min(themes.len().saturating_sub(1))];
        let cx_base = self.content_x();
        let cw_base = self.content_w();

        self.pixmap.fill(Color::from_rgba8(pal.bg_window.r, pal.bg_window.g, pal.bg_window.b, 255));

        // Left Slide-Out Sidebar Background
        fill_rr(&mut self.pixmap, RectF::new(0.0, 0.0, self.sidebar_w, UI_H as f32), 0.0, pal.bg_sidebar);
        fill_rr(&mut self.pixmap, RectF::new(self.sidebar_w, 0.0, 1.0, UI_H as f32), 0.0, pal.border);

        // Outer hairline border
        stroke_rr(&mut self.pixmap, RectF::new(0.5, 0.5, UI_W as f32 - 1.0, UI_H as f32 - 1.0), 10.0, pal.border, 1.0);

        // Hamburger Menu Button (slides sidebar open / closed!)
        let bhov = BURGER_BTN.contains(self.hover_x, self.hover_y);
        fill_rr(&mut self.pixmap, BURGER_BTN, 9.0, if bhov { pal.bg_card } else { pal.subtle_fill });
        let mut bp = Paint::default();
        bp.set_color(Color::from_rgba8(pal.text_primary.r, pal.text_primary.g, pal.text_primary.b, 255));
        bp.anti_alias = true;
        let mut bpb = PathBuilder::new();
        for row in 0..3 {
            let ly = BURGER_BTN.y + 11.0 + row as f32 * 6.0;
            bpb.move_to(BURGER_BTN.x + 10.0, ly);
            bpb.line_to(BURGER_BTN.x + 26.0, ly);
        }
        if let Some(p) = bpb.finish() {
            self.pixmap.stroke_path(&p, &bp, &Stroke { width: 1.9, line_cap: LineCap::Round, ..Stroke::default() }, Transform::identity(), None);
        }

        // Top Bar Divider
        fill_rr(&mut self.pixmap, RectF::new(self.sidebar_w + 1.0, 68.0, UI_W as f32 - self.sidebar_w - 1.0, 1.0), 0.0, pal.border);

        // 1-Click Light / Dark Mode Toggle Pill
        let mhov = MODE_BTN.contains(self.hover_x, self.hover_y);
        fill_rr(&mut self.pixmap, MODE_BTN, 9.0, if mhov { pal.bg_card_hover } else { pal.bg_card });
        stroke_rr(&mut self.pixmap, MODE_BTN, 9.0, pal.border, 1.0);

        // 1-Click Bright UI Accent Swatches (Emerald Green / Warm Gold / Coral Red!)
        for i in 0..3 {
            let dr = accent_dot_rect(i);
            let col = ui_accent(i);
            let cx = dr.x + dr.w / 2.0;
            let cy = dr.y + dr.h / 2.0;
            if cfg.ui_accent == i {
                stroke_circle(&mut self.pixmap, cx, cy, 10.5, col, 1.8);
            }
            fill_circle(&mut self.pixmap, cx, cy, 7.0, col);
        }

        // Window Controls (Top-Right)
        for (btn, is_close) in [(MIN_BTN, false), (HIDE_BTN, false), (CLOSE_BTN, true)] {
            let hov = btn.contains(self.hover_x, self.hover_y);
            fill_rr(&mut self.pixmap, btn, 8.0, if hov && is_close { DANGER } else if hov { pal.bg_card_hover } else { pal.subtle_fill });
        }

        // Fusion App Icon in Top Header
        let lx = self.sidebar_w + 24.0;
        fill_rr(&mut self.pixmap, RectF::new(lx, 17.0, 34.0, 34.0), 10.0, accent);
        let mut up = PathBuilder::new(); up.move_to(lx + 10.0, 25.0); up.line_to(lx + 26.0, 34.0); up.line_to(lx + 17.0, 36.0); up.close();
        if let Some(p) = up.finish() { let mut fp = Paint::default(); fp.set_color(Color::from_rgba8(255, 255, 255, 255)); fp.anti_alias = true; self.pixmap.fill_path(&p, &fp, FillRule::Winding, Transform::identity(), None); }
        let mut lo = PathBuilder::new(); lo.move_to(lx + 10.0, 25.0); lo.line_to(lx + 17.0, 36.0); lo.line_to(lx + 14.0, 44.0); lo.close();
        if let Some(p) = lo.finish() { let mut fp = Paint::default(); fp.set_color(Color::from_rgba8(255, 255, 255, 190)); fp.anti_alias = true; self.pixmap.fill_path(&p, &fp, FillRule::Winding, Transform::identity(), None); }

        // Sidebar Navigation Items
        for (i, t) in Tab::ALL.iter().enumerate() {
            let r = self.nav_rect(i);
            let active = self.tab == *t;
            let hov = r.contains(self.hover_x, self.hover_y);
            if active {
                fill_rr(&mut self.pixmap, r, 10.0, accent.with_alpha(0.15));
                stroke_rr(&mut self.pixmap, r, 10.0, accent.with_alpha(0.55), 1.2);
                fill_rr(&mut self.pixmap, RectF::new(r.x, r.y + 10.0, 3.5, r.h - 20.0), 2.0, accent);
            } else if hov {
                fill_rr(&mut self.pixmap, r, 10.0, pal.subtle_fill);
            }
            let ic = if active { accent } else { pal.text_muted };
            draw_nav_icon(&mut self.pixmap, *t, r.x + 22.0, r.y + r.h / 2.0, ic);
        }

        // Sidebar Power Pill (bottom)
        let pr = self.power_rect();
        let st_col = if !cfg.enabled || auto_pause_reason.is_some() { pal.text_muted } else { accent };
        let p_hov = pr.contains(self.hover_x, self.hover_y);
        fill_rr(&mut self.pixmap, pr, 11.0, st_col.with_alpha(if p_hov { 0.22 } else { 0.14 }));
        stroke_rr(&mut self.pixmap, pr, 11.0, st_col.with_alpha(0.55), 1.2);
        fill_circle(&mut self.pixmap, pr.x + 22.0, pr.y + pr.h / 2.0, 5.0, st_col);

        // Mini Live Preview strip inside expanded sidebar
        if expanded {
            let pv = RectF::new(12.0, 274.0, (self.sidebar_w - 24.0).max(40.0), 178.0);
            fill_rr(&mut self.pixmap, pv, 14.0, pal.bg_stage);
            stroke_rr(&mut self.pixmap, pv, 14.0, pal.border, 1.0);
            let sway_x = (self.anim_t * 1.1).sin() * 18.0;
            let sway_y = (self.anim_t * 2.2).sin() * 6.0;
            let angle = if cfg.glider_rotate { (self.anim_t * 1.1).cos() * 38.0 } else if cfg.lean { (self.anim_t * 1.1).cos() * 12.0 } else { 0.0 };
            let cx = pv.x + pv.w / 2.0 + sway_x;
            let cy = pv.y + 84.0 + sway_y;
            stroke_circle(&mut self.pixmap, cx, cy, 20.0 + ((self.anim_t * 1.6).sin() * 0.5 + 0.5) * 10.0, accent.with_alpha(0.32), 1.3);
            let preview_stroke = if cfg.ui_dark { Rgba::new(248, 250, 252, 255) } else { Rgba::new(30, 36, 33, 255) };
            draw_shape_glyph(&mut self.pixmap, cfg.shape, cx, cy, cfg.size_scale * 1.35, th.fill, preview_stroke, accent, angle);
        }

        // Main Content Panels
        match self.tab {
            Tab::Look => {
                for (i, s) in CursorShape::ALL.iter().enumerate() {
                    let r = self.shape_rect(i);
                    let active = cfg.shape == *s;
                    let hov = r.contains(self.hover_x, self.hover_y);
                    fill_rr(&mut self.pixmap, r, 14.0, if active { accent.with_alpha(0.14) } else if hov { pal.bg_card_hover } else { pal.bg_card });
                    stroke_rr(&mut self.pixmap, r, 14.0, if active { accent } else { pal.border }, if active { 1.7 } else { 1.0 });
                    let gf = if cfg.ui_dark { Rgba::new(242, 245, 248, 255) } else { Rgba::new(30, 36, 33, 255) };
                    let gs = if cfg.ui_dark { Rgba::new(20, 24, 32, 255) } else { Rgba::new(255, 255, 255, 255) };
                    draw_shape_glyph(&mut self.pixmap, *s, r.x + r.w / 2.0, r.y + 42.0, 1.32, gf, gs, accent, 0.0);
                }
                for i in 0..4 {
                    let r = self.theme_rect(i);
                    let t_idx = if i == 3 && cfg.theme_idx >= 3 { cfg.theme_idx } else { i.min(themes.len() - 1) };
                    let t = &themes[t_idx];
                    let active = cfg.theme_idx == t_idx;
                    let hov = r.contains(self.hover_x, self.hover_y);
                    fill_rr(&mut self.pixmap, r, 12.0, if active { accent.with_alpha(0.14) } else if hov { pal.bg_card_hover } else { pal.bg_card });
                    stroke_rr(&mut self.pixmap, r, 12.0, if active { accent } else { pal.border }, if active { 1.6 } else { 1.0 });
                    fill_circle(&mut self.pixmap, r.x + 19.0, r.y + r.h / 2.0, 6.5, t.accent);
                }
                let sc = RectF::new(cx_base, 452.0, cw_base, 84.0);
                fill_rr(&mut self.pixmap, sc, 14.0, pal.bg_card);
                stroke_rr(&mut self.pixmap, sc, 14.0, pal.border, 1.0);
                let sl = self.size_slider_hit();
                fill_rr(&mut self.pixmap, RectF::new(sl.x, sl.y + 11.0, sl.w, 6.0), 3.0, pal.track_off);
                let frac = ((cfg.size_scale - 0.8) / 1.1).clamp(0.0, 1.0);
                fill_rr(&mut self.pixmap, RectF::new(sl.x, sl.y + 11.0, sl.w * frac, 6.0), 3.0, accent);
                fill_circle(&mut self.pixmap, sl.x + sl.w * frac, sl.y + 14.0, 10.0, accent);
                fill_circle(&mut self.pixmap, sl.x + sl.w * frac, sl.y + 14.0, 4.5, Rgba::new(255, 255, 255, 255));
            }
            Tab::Feel => {
                fill_rr(&mut self.pixmap, RectF::new(cx_base, 114.0, cw_base, 50.0), 13.0, pal.bg_card);
                stroke_rr(&mut self.pixmap, RectF::new(cx_base, 114.0, cw_base, 50.0), 13.0, pal.border, 1.0);
                let ap = if cfg.glider_rotate { 2 } else if cfg.lean { 1 } else { 0 };
                for i in 0..3 {
                    let r = self.preset_rect(i);
                    if i == ap { fill_rr(&mut self.pixmap, r, 9.0, accent.with_alpha(0.16)); stroke_rr(&mut self.pixmap, r, 9.0, accent, 1.4); }
                    else if r.contains(self.hover_x, self.hover_y) { fill_rr(&mut self.pixmap, r, 9.0, pal.bg_card_hover); }
                }

                fill_rr(&mut self.pixmap, RectF::new(cx_base, 198.0, cw_base, 48.0), 13.0, pal.bg_card);
                stroke_rr(&mut self.pixmap, RectF::new(cx_base, 198.0, cw_base, 48.0), 13.0, pal.border, 1.0);
                let sm = if cfg.snap_mode == SnapMode::FocusLens { 1 } else { 0 };
                for i in 0..2 {
                    let r = self.snap_mode_rect(i);
                    if i == sm { fill_rr(&mut self.pixmap, r, 9.0, accent.with_alpha(0.16)); stroke_rr(&mut self.pixmap, r, 9.0, accent, 1.4); }
                    else if r.contains(self.hover_x, self.hover_y) { fill_rr(&mut self.pixmap, r, 9.0, pal.bg_card_hover); }
                }

                let vals = [cfg.motion_blur, cfg.ripples, cfg.sparks, cfg.idle_breath, cfg.smart_snap, cfg.find_on_shake];
                for (i, on) in vals.iter().enumerate() {
                    let r = self.feel_grid_rect(i);
                    let hov = r.contains(self.hover_x, self.hover_y);
                    fill_rr(&mut self.pixmap, r, 12.0, if hov { pal.bg_card_hover } else { pal.bg_card });
                    stroke_rr(&mut self.pixmap, r, 12.0, if *on { accent.with_alpha(0.45) } else { pal.border }, 1.1);
                    let pill = RectF::new(r.x + r.w - 56.0, r.y + 19.0, 42.0, 24.0);
                    fill_rr(&mut self.pixmap, pill, 12.0, if *on { accent } else { pal.track_off });
                    fill_circle(&mut self.pixmap, if *on { pill.x + 29.0 } else { pill.x + 13.0 }, pill.y + 12.0, 8.5, Rgba::new(255, 255, 255, 255));
                }

                let sc = RectF::new(cx_base, 492.0, cw_base, 72.0);
                fill_rr(&mut self.pixmap, sc, 13.0, pal.bg_card);
                stroke_rr(&mut self.pixmap, sc, 13.0, pal.border, 1.0);
                let sl = self.snap_slider_hit();
                fill_rr(&mut self.pixmap, RectF::new(sl.x, sl.y + 11.0, sl.w, 6.0), 3.0, pal.track_off);
                let sfrac = ((cfg.snap_opacity - 0.15) / 0.85).clamp(0.0, 1.0);
                fill_rr(&mut self.pixmap, RectF::new(sl.x, sl.y + 11.0, sl.w * sfrac, 6.0), 3.0, accent);
                fill_circle(&mut self.pixmap, sl.x + sl.w * sfrac, sl.y + 14.0, 9.5, accent);
                fill_circle(&mut self.pixmap, sl.x + sl.w * sfrac, sl.y + 14.0, 4.2, Rgba::new(255, 255, 255, 255));
            }
            Tab::System => {
                let vals = [cfg.hide_native, cfg.game_auto_pause, cfg.auto_start];
                for (i, on) in vals.iter().enumerate() {
                    let r = self.sys_row_rect(i);
                    let hov = r.contains(self.hover_x, self.hover_y);
                    fill_rr(&mut self.pixmap, r, 14.0, if hov { pal.bg_card_hover } else { pal.bg_card });
                    stroke_rr(&mut self.pixmap, r, 14.0, pal.border, 1.0);
                    let pill = RectF::new(r.x + r.w - 64.0, r.y + 20.0, 46.0, 28.0);
                    fill_rr(&mut self.pixmap, pill, 14.0, if *on { accent } else { pal.track_off });
                    fill_circle(&mut self.pixmap, if *on { pill.x + 32.0 } else { pill.x + 14.0 }, pill.y + 14.0, 10.0, Rgba::new(255, 255, 255, 255));
                }
                for (i, col) in [DANGER, accent, SAGE].iter().enumerate() {
                    let b = self.sys_btn_rect(i);
                    let hov = b.contains(self.hover_x, self.hover_y);
                    fill_rr(&mut self.pixmap, b, 12.0, col.with_alpha(if hov { 0.22 } else { 0.12 }));
                    stroke_rr(&mut self.pixmap, b, 12.0, col.with_alpha(0.65), 1.3);
                }
                fill_rr(&mut self.pixmap, RectF::new(cx_base, 444.0, cw_base, 120.0), 14.0, pal.bg_card);
                stroke_rr(&mut self.pixmap, RectF::new(cx_base, 444.0, cw_base, 120.0), 14.0, pal.border, 1.0);
            }
        }

        // 1) Copy tiny-skia RGBA -> OFFSCREEN DIB BGRA buffer (invisible to screen!)
        let out_slice = std::slice::from_raw_parts_mut(self.bits_ptr as *mut u8, (UI_W * UI_H * 4) as usize);
        for (s, d) in self.pixmap.data().chunks_exact(4).zip(out_slice.chunks_exact_mut(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = 255;
        }

        // 2) Draw ALL crisp Segoe UI text directly onto OFFSCREEN mem_dc (ZERO flicker!)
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

        let c_white = rgb_to_bgr(pal.text_primary);
        let c_muted = rgb_to_bgr(pal.text_muted);
        let c_acc = rgb_to_bgr(accent);
        let c_sage = rgb_to_bgr(SAGE);
        let c_danger = rgb_to_bgr(DANGER);
        let c_close_txt = if CLOSE_BTN.contains(self.hover_x, self.hover_y) { 0x00FFFFFFu32 } else { c_white };

        // Header Text
        txt(self.f_title, c_white, "Smooth Cursor", RectF::new(lx + 46.0, 14.0, 260.0, 24.0), DT_LEFT | DT_SINGLELINE);
        let mode_lbl = if cfg.ui_dark { "Dark" } else { "Light" };
        let sub_hdr = format!("v{}  ·  {}  ·  Green / Gold / Coral", APP_VERSION, mode_lbl);
        txt(self.f_sub, c_muted, &sub_hdr, RectF::new(lx + 46.0, 38.0, 360.0, 18.0), DT_LEFT | DT_SINGLELINE);
        txt(self.f_sub, c_white, if cfg.ui_dark { "Light" } else { "Dark" }, MODE_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        txt(self.f_btn, c_white, "—", MIN_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        txt(self.f_sub, c_white, "Hide", HIDE_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        txt(self.f_btn, c_close_txt, "×", CLOSE_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        // Sidebar Labels (shown cleanly when drawer is expanded)
        if expanded {
            for (i, t) in Tab::ALL.iter().enumerate() {
                let r = self.nav_rect(i);
                let col = if self.tab == *t { c_white } else { c_muted };
                txt(self.f_sec, col, t.label(), RectF::new(r.x + 44.0, r.y, r.w - 50.0, r.h), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            }
            let st_lbl = if !cfg.enabled { "Paused" } else if auto_pause_reason.is_some() { "Auto-Paused" } else { "Running" };
            txt(self.f_btn, c_white, st_lbl, RectF::new(pr.x + 34.0, pr.y, pr.w - 40.0, pr.h), DT_LEFT | DT_VCENTER | DT_SINGLELINE);

            // Live Preview Labels inside Sidebar
            txt(self.f_sub, c_muted, "Live Preview", RectF::new(12.0, 286.0, self.sidebar_w - 24.0, 18.0), DT_CENTER | DT_SINGLELINE);
            txt(self.f_btn, c_white, cfg.shape.name(), RectF::new(12.0, 404.0, self.sidebar_w - 24.0, 20.0), DT_CENTER | DT_SINGLELINE);
            let pinfo = format!("{:.2}x", cfg.size_scale);
            txt(self.f_sub, c_muted, &pinfo, RectF::new(12.0, 424.0, self.sidebar_w - 24.0, 16.0), DT_CENTER | DT_SINGLELINE);
        }

        // Main Content Text
        match self.tab {
            Tab::Look => {
                txt(self.f_sec, c_white, "Cursor Shape", RectF::new(cx_base, 88.0, 240.0, 20.0), DT_LEFT | DT_SINGLELINE);
                let labels = ["Classic", "Rounded", "Stealth Jet", "Hollow", "Fluid Drop", "Zen Ring", "Crosshair", "Pixel"];
                for (i, lbl) in labels.iter().enumerate() {
                    let r = self.shape_rect(i);
                    txt(self.f_sub, if cfg.shape == CursorShape::ALL[i] { c_white } else { c_muted }, lbl, RectF::new(r.x, r.y + 74.0, r.w, 22.0), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }
                let th_hdr = format!("Color Theme ({} loaded · drop custom .toml in themes/)", themes.len());
                txt(self.f_sec, c_white, &th_hdr, RectF::new(cx_base, 354.0, cw_base, 20.0), DT_LEFT | DT_SINGLELINE);
                for i in 0..4 {
                    let r = self.theme_rect(i);
                    let t_idx = if i == 3 && cfg.theme_idx >= 3 { cfg.theme_idx } else { i.min(themes.len() - 1) };
                    let short = themes[t_idx].name.split_whitespace().next().unwrap_or("Theme");
                    let lbl = if i == 3 && themes.len() > 4 { format!("{} »", short) } else { short.to_string() };
                    txt(self.f_btn, if cfg.theme_idx == t_idx { c_white } else { c_muted }, &lbl, RectF::new(r.x + 32.0, r.y, r.w - 38.0, r.h), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                }
                txt(self.f_sec, c_white, "Pointer Size", RectF::new(cx_base + 20.0, 468.0, 200.0, 20.0), DT_LEFT | DT_SINGLELINE);
                let sz = format!("{:.2}x", cfg.size_scale);
                txt(self.f_sec, c_acc, &sz, RectF::new(cx_base + cw_base - 96.0, 468.0, 76.0, 20.0), DT_CENTER | DT_SINGLELINE);
            }
            Tab::Feel => {
                txt(self.f_sec, c_white, "Movement Style", RectF::new(cx_base, 88.0, 260.0, 20.0), DT_LEFT | DT_SINGLELINE);
                let presets = ["Natural (No Tilt)", "Gentle Lean", "Glider (Gravity)"];
                for (i, lbl) in presets.iter().enumerate() {
                    let active = (i == 0 && !cfg.lean && !cfg.glider_rotate) || (i == 1 && cfg.lean && !cfg.glider_rotate) || (i == 2 && cfg.glider_rotate);
                    txt(self.f_btn, if active { c_white } else { c_muted }, lbl, self.preset_rect(i), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }
                txt(self.f_sec, c_white, "Smart Snap Style", RectF::new(cx_base, 174.0, 260.0, 20.0), DT_LEFT | DT_SINGLELINE);
                let modes = ["Snap Halo (Outline + 0ms Tip)", "Focus Lens (Spotlight Pill)"];
                for (i, lbl) in modes.iter().enumerate() {
                    let active = (i == 0 && cfg.snap_mode == SnapMode::Halo) || (i == 1 && cfg.snap_mode == SnapMode::FocusLens);
                    txt(self.f_btn, if active { c_white } else { c_muted }, lbl, self.snap_mode_rect(i), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }
                let items = [
                    ("Motion Trail", "Contrail vapor ribbon"),
                    ("Click Ripples", "Expanding click rings"),
                    ("Click Sparks", "Light burst on click"),
                    ("Idle Float & Breath", "Live wallpaper sway"),
                    ("Smart Snap", "Highlight buttons & rows"),
                    ("Shake to Find", "Radar pulse on shake"),
                ];
                for (i, (title, desc)) in items.iter().enumerate() {
                    let r = self.feel_grid_rect(i);
                    txt(self.f_sec, c_white, title, RectF::new(r.x + 16.0, r.y + 11.0, r.w - 78.0, 19.0), DT_LEFT | DT_SINGLELINE);
                    txt(self.f_sub, c_muted, desc, RectF::new(r.x + 16.0, r.y + 32.0, r.w - 78.0, 17.0), DT_LEFT | DT_SINGLELINE);
                }
                txt(self.f_sec, c_white, "Smart Snap Glow & Opacity", RectF::new(cx_base + 20.0, 504.0, 260.0, 18.0), DT_LEFT | DT_SINGLELINE);
                let spct = format!("{}%", (cfg.snap_opacity * 100.0).round() as u32);
                txt(self.f_sec, c_sage, &spct, RectF::new(cx_base + cw_base - 92.0, 504.0, 72.0, 18.0), DT_CENTER | DT_SINGLELINE);
            }
            Tab::System => {
                txt(self.f_sec, c_white, "Safety, Games & Persistence", RectF::new(cx_base, 88.0, 320.0, 20.0), DT_LEFT | DT_SINGLELINE);
                let rows = [
                    ("Hide Default Windows Cursor", "Watchdog-protected: always restores even on hard-kill"),
                    ("Game & Fullscreen Auto-Pause", "Automatically pauses in fullscreen games & excluded apps"),
                    ("Start with Windows", "Launch Smooth Cursor automatically when you sign in"),
                ];
                for (i, (title, desc)) in rows.iter().enumerate() {
                    let r = self.sys_row_rect(i);
                    txt(self.f_sec, c_white, title, RectF::new(r.x + 18.0, r.y + 13.0, r.w - 92.0, 20.0), DT_LEFT | DT_SINGLELINE);
                    txt(self.f_sub, c_muted, desc, RectF::new(r.x + 18.0, r.y + 35.0, r.w - 92.0, 18.0), DT_LEFT | DT_SINGLELINE);
                }

                txt(self.f_btn, c_danger, "Quit & Restore", self.sys_btn_rect(0), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                let u_lbl = match &self.update_status {
                    UpdateStatus::Idle => "Check Updates",
                    UpdateStatus::Checking => "Checking...",
                    UpdateStatus::UpToDate => "Up to Date!",
                    UpdateStatus::Available { .. } => "Install Update",
                    UpdateStatus::Error(_) => "Retry Check",
                };
                txt(self.f_btn, c_white, u_lbl, self.sys_btn_rect(1), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                txt(self.f_btn, c_sage, "Open Config", self.sys_btn_rect(2), DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                let st_line = match auto_pause_reason {
                    Some(reason) => format!("Status: Auto-Paused ({})", reason),
                    None => match &self.update_status {
                        UpdateStatus::Idle => format!("Auto-saved to config.toml  ·  {} excluded apps  ·  {} themes", cfg.excluded_apps.len(), themes.len()),
                        UpdateStatus::Checking => "Checking GitHub Releases for newer versions...".to_string(),
                        UpdateStatus::UpToDate => format!("v{} is the latest version on GitHub.", APP_VERSION),
                        UpdateStatus::Available { tag, .. } => format!("New release available: {} — click Install Update!", tag),
                        UpdateStatus::Error(e) => e.clone(),
                    },
                };
                txt(self.f_sec, c_white, "Live Status & Shortcuts", RectF::new(cx_base + 20.0, 460.0, 260.0, 20.0), DT_LEFT | DT_SINGLELINE);
                txt(self.f_sub, c_muted, &st_line, RectF::new(cx_base + 20.0, 488.0, cw_base - 40.0, 18.0), DT_LEFT | DT_SINGLELINE);
                txt(self.f_sub, c_muted, "Ctrl+Alt+O  Panel  ·  Ctrl+Alt+F  Find  ·  Ctrl+Alt+P  Pause  ·  Ctrl+Alt+Q  Quit", RectF::new(cx_base + 20.0, 514.0, cw_base - 40.0, 18.0), DT_LEFT | DT_SINGLELINE);
                txt(self.f_sub, c_muted, "Close (×) exits & restores cursor · Hide minimizes to System Tray", RectF::new(cx_base + 20.0, 536.0, cw_base - 40.0, 18.0), DT_LEFT | DT_SINGLELINE);
            }
        }

        // 3) Single atomic BitBlt from offscreen buffer -> screen DC (100% ZERO flicker!)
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
