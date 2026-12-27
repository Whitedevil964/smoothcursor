use std::sync::Mutex;

use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateRoundRectRgn, DeleteObject, DrawTextW, EndPaint, GetDC,
    GetMonitorInfoW, MonitorFromPoint, ReleaseDC, SelectObject, SetBkMode, SetTextColor,
    SetWindowRgn, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_CENTER,
    DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FW_BOLD, FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD,
    MONITORINFO, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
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

pub const UI_W: i32 = 920;
pub const UI_H: i32 = 620;

const BG_WINDOW: Rgba = Rgba::new(16, 19, 26, 255);
const BG_CARD: Rgba = Rgba::new(26, 31, 41, 255);
const BG_CARD_HOVER: Rgba = Rgba::new(36, 42, 54, 255);
const BG_STAGE: Rgba = Rgba::new(21, 25, 34, 255);
const BORDER_SUBTLE: Rgba = Rgba::new(255, 255, 255, 28);
const BORDER_HOVER: Rgba = Rgba::new(255, 255, 255, 52);
const ACCENT: Rgba = Rgba::new(108, 140, 255, 255);
const SAGE: Rgba = Rgba::new(79, 178, 134, 255);
const TRACK_OFF: Rgba = Rgba::new(56, 62, 74, 255);
const DANGER: Rgba = Rgba::new(224, 108, 117, 255);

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
    pb.cubic_to(r.x, r.y + rad * 0.45, r.x + rad * 0.45, r.y, r.x + rad, y_val(r.y));
    pb.close();
    pb.finish()
}

#[inline]
fn y_val(v: f32) -> f32 {
    v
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

// Layout (920 x 620)
const HEADER_DRAG: RectF = RectF::new(0.0, 0.0, 620.0, 74.0);
const POWER_BTN: RectF = RectF::new(636.0, 21.0, 118.0, 34.0);
const MIN_BTN: RectF = RectF::new(774.0, 22.0, 34.0, 32.0);
const HIDE_BTN: RectF = RectF::new(816.0, 22.0, 48.0, 32.0);
const CLOSE_BTN: RectF = RectF::new(872.0, 22.0, 34.0, 32.0);

const PREVIEW_CARD: RectF = RectF::new(28.0, 96.0, 286.0, 322.0);
const SHORTCUT_CARD: RectF = RectF::new(28.0, 434.0, 286.0, 158.0);
const TAB_BAR: RectF = RectF::new(336.0, 96.0, 556.0, 46.0);

fn tab_rect(i: usize) -> RectF {
    RectF::new(342.0 + i as f32 * 182.0, 102.0, 178.0, 34.0)
}
fn shape_rect(i: usize) -> RectF {
    let col = (i % 4) as f32;
    let row = (i / 4) as f32;
    RectF::new(336.0 + col * 142.0, 186.0 + row * 114.0, 130.0, 102.0)
}
fn theme_rect(i: usize) -> RectF {
    RectF::new(336.0 + i as f32 * 142.0, 444.0, 130.0, 46.0)
}
const SLIDER_HIT: RectF = RectF::new(356.0, 536.0, 516.0, 32.0);

fn preset_rect(i: usize) -> RectF {
    RectF::new(342.0 + i as f32 * 182.0, 188.0, 178.0, 38.0)
}
fn snap_mode_rect(i: usize) -> RectF {
    RectF::new(342.0 + i as f32 * 276.0, 268.0, 268.0, 36.0)
}
fn feel_grid_rect(i: usize) -> RectF {
    let col = (i % 2) as f32;
    let row = (i / 2) as f32;
    RectF::new(336.0 + col * 284.0, 326.0 + row * 68.0, 272.0, 58.0)
}
const SNAP_SLIDER_HIT: RectF = RectF::new(356.0, 558.0, 516.0, 24.0);

fn sys_row_rect(i: usize) -> RectF {
    RectF::new(336.0, 180.0 + i as f32 * 76.0, 556.0, 66.0)
}
const SYS_QUIT_BTN: RectF = RectF::new(336.0, 426.0, 178.0, 44.0);
const SYS_UPDATE_BTN: RectF = RectF::new(525.0, 426.0, 178.0, 44.0);
const SYS_FOLDER_BTN: RectF = RectF::new(714.0, 426.0, 178.0, 44.0);

pub struct SettingsUi {
    pub hwnd: HWND,
    pub visible: bool,
    tab: Tab,
    hover_x: f32,
    hover_y: f32,
    dragging_slider: bool,
    dragging_snap_slider: bool,
    anim_t: f32,
    update_status: UpdateStatus,
    update_rx: Option<std::sync::mpsc::Receiver<UpdateStatus>>,
    pixmap: Pixmap,
    bgra_buf: Vec<u8>,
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
            if msg == WM_LBUTTONDOWN && HEADER_DRAG.contains(x as f32, y as f32) {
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
        let class_name = wide("SmoothCursorCleanClass");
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
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 222, LWA_ALPHA);
        let rgn = CreateRoundRectRgn(0, 0, UI_W + 1, UI_H + 1, 20, 20);
        let _ = SetWindowRgn(hwnd, rgn, true);
        let _ = ShowWindow(hwnd, SW_SHOW);

        Self {
            hwnd,
            visible: true,
            tab: Tab::Look,
            hover_x: -100.0,
            hover_y: -100.0,
            dragging_slider: false,
            dragging_snap_slider: false,
            anim_t: 0.0,
            update_status: UpdateStatus::Idle,
            update_rx: None,
            pixmap: Pixmap::new(UI_W as u32, UI_H as u32).unwrap(),
            bgra_buf: vec![0u8; (UI_W * UI_H * 4) as usize],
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
                        let frac = ((x - SLIDER_HIT.x) / SLIDER_HIT.w).clamp(0.0, 1.0);
                        cfg.size_scale = 0.8 + frac * 1.1;
                        action = UiAction::Changed;
                    } else if self.dragging_snap_slider && self.tab == Tab::Feel {
                        let frac = ((x - SNAP_SLIDER_HIT.x) / SNAP_SLIDER_HIT.w).clamp(0.0, 1.0);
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
                    if POWER_BTN.contains(x, y) {
                        cfg.enabled = !cfg.enabled;
                        action = UiAction::Changed;
                    } else if MIN_BTN.contains(x, y) {
                        let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
                    } else if HIDE_BTN.contains(x, y) {
                        return (UiAction::Hide, true);
                    } else if CLOSE_BTN.contains(x, y) {
                        return (UiAction::Quit, true);
                    } else {
                        for (i, t) in Tab::ALL.iter().enumerate() {
                            if tab_rect(i).contains(x, y) { self.tab = *t; }
                        }
                        match self.tab {
                            Tab::Look => {
                                for (i, s) in CursorShape::ALL.iter().enumerate() {
                                    if shape_rect(i).contains(x, y) {
                                        cfg.shape = *s;
                                        action = UiAction::Changed;
                                    }
                                }
                                for i in 0..4 {
                                    if theme_rect(i).contains(x, y) && !themes.is_empty() {
                                        if i == 3 && themes.len() > 4 && cfg.theme_idx >= 3 {
                                            cfg.theme_idx = (cfg.theme_idx + 1) % themes.len();
                                        } else {
                                            cfg.theme_idx = i.min(themes.len() - 1);
                                        }
                                        action = UiAction::Changed;
                                    }
                                }
                                if SLIDER_HIT.contains(x, y) {
                                    self.dragging_slider = true;
                                    let frac = ((x - SLIDER_HIT.x) / SLIDER_HIT.w).clamp(0.0, 1.0);
                                    cfg.size_scale = 0.8 + frac * 1.1;
                                    action = UiAction::Changed;
                                }
                            }
                            Tab::Feel => {
                                if preset_rect(0).contains(x, y) { cfg.glider_rotate = false; cfg.lean = false; action = UiAction::Changed; }
                                else if preset_rect(1).contains(x, y) { cfg.glider_rotate = false; cfg.lean = true; action = UiAction::Changed; }
                                else if preset_rect(2).contains(x, y) { cfg.glider_rotate = true; cfg.lean = false; action = UiAction::Changed; }

                                if snap_mode_rect(0).contains(x, y) { cfg.snap_mode = SnapMode::Halo; action = UiAction::Changed; }
                                else if snap_mode_rect(1).contains(x, y) { cfg.snap_mode = SnapMode::FocusLens; action = UiAction::Changed; }
                                if SNAP_SLIDER_HIT.contains(x, y) {
                                    self.dragging_snap_slider = true;
                                    let frac = ((x - SNAP_SLIDER_HIT.x) / SNAP_SLIDER_HIT.w).clamp(0.0, 1.0);
                                    cfg.snap_opacity = 0.15 + frac * 0.85;
                                    action = UiAction::Changed;
                                }

                                for i in 0..6 {
                                    if feel_grid_rect(i).contains(x, y) {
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
                                if sys_row_rect(0).contains(x, y) { cfg.hide_native = !cfg.hide_native; action = UiAction::Changed; }
                                else if sys_row_rect(1).contains(x, y) { cfg.game_auto_pause = !cfg.game_auto_pause; action = UiAction::Changed; }
                                else if sys_row_rect(2).contains(x, y) {
                                    cfg.auto_start = !cfg.auto_start;
                                    let _ = safety::set_auto_start(cfg.auto_start);
                                    action = UiAction::Changed;
                                } else if SYS_QUIT_BTN.contains(x, y) {
                                    return (UiAction::Quit, true);
                                } else if SYS_FOLDER_BTN.contains(x, y) {
                                    safety::open_config_folder(&persistence::app_dir());
                                } else if SYS_UPDATE_BTN.contains(x, y) {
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
        let th = &themes[cfg.theme_idx.min(themes.len().saturating_sub(1))];

        self.pixmap.fill(Color::from_rgba8(BG_WINDOW.r, BG_WINDOW.g, BG_WINDOW.b, 255));
        stroke_rr(&mut self.pixmap, RectF::new(0.5, 0.5, UI_W as f32 - 1.0, UI_H as f32 - 1.0), 10.0, BORDER_SUBTLE, 1.0);
        fill_rr(&mut self.pixmap, RectF::new(28.0, 74.0, UI_W as f32 - 56.0, 1.0), 0.0, BORDER_SUBTLE);

        // Exact Smooth Cursor Fusion Logo Mark
        fill_rr(&mut self.pixmap, RectF::new(26.0, 18.0, 38.0, 38.0), 11.0, Rgba::new(28, 34, 48, 255));
        stroke_rr(&mut self.pixmap, RectF::new(26.0, 18.0, 38.0, 38.0), 11.0, ACCENT.with_alpha(0.65), 1.3);
        stroke_circle(&mut self.pixmap, 37.0, 27.0, 5.2, ACCENT.with_alpha(0.45), 1.1);
        let mut apb = PathBuilder::new();
        apb.move_to(33.0, 47.0); apb.cubic_to(38.0, 45.0, 43.0, 40.0, 46.0, 33.0);
        if let Some(ap) = apb.finish() {
            let mut p = Paint::default(); p.set_color(Color::from_rgba8(147, 180, 255, 190)); p.anti_alias = true;
            self.pixmap.stroke_path(&ap, &p, &Stroke { width: 1.9, line_cap: LineCap::Round, ..Stroke::default() }, Transform::identity(), None);
        }
        let mut up = PathBuilder::new(); up.move_to(36.0, 26.0); up.line_to(55.0, 37.0); up.line_to(45.0, 39.0); up.close();
        if let Some(p) = up.finish() { let mut fp = Paint::default(); fp.set_color(Color::from_rgba8(245, 247, 252, 255)); fp.anti_alias = true; self.pixmap.fill_path(&p, &fp, FillRule::Winding, Transform::identity(), None); }
        let mut lo = PathBuilder::new(); lo.move_to(36.0, 26.0); lo.line_to(45.0, 39.0); lo.line_to(41.5, 49.0); lo.close();
        if let Some(p) = lo.finish() { let mut fp = Paint::default(); fp.set_color(Color::from_rgba8(108, 140, 255, 255)); fp.anti_alias = true; self.pixmap.fill_path(&p, &fp, FillRule::Winding, Transform::identity(), None); }
        fill_circle(&mut self.pixmap, 54.0, 27.5, 1.8, Rgba::new(139, 166, 255, 255));

        // Status pill
        let st_col = if !cfg.enabled || auto_pause_reason.is_some() { Rgba::new(148, 163, 184, 255) } else { SAGE };
        let p_hov = POWER_BTN.contains(self.hover_x, self.hover_y);
        fill_rr(&mut self.pixmap, POWER_BTN, 17.0, st_col.with_alpha(if p_hov { 0.24 } else { 0.16 }));
        stroke_rr(&mut self.pixmap, POWER_BTN, 17.0, st_col.with_alpha(0.65), 1.2);
        fill_circle(&mut self.pixmap, POWER_BTN.x + 20.0, POWER_BTN.y + 17.0, 4.5, st_col);

        for (btn, is_close) in [(MIN_BTN, false), (HIDE_BTN, false), (CLOSE_BTN, true)] {
            let hov = btn.contains(self.hover_x, self.hover_y);
            fill_rr(&mut self.pixmap, btn, 8.0, if hov && is_close { DANGER.with_alpha(0.85) } else if hov { Rgba::new(255, 255, 255, 22) } else { Rgba::new(255, 255, 255, 8) });
        }

        // Left Preview Stage
        fill_rr(&mut self.pixmap, PREVIEW_CARD, 16.0, BG_STAGE);
        stroke_rr(&mut self.pixmap, PREVIEW_CARD, 16.0, BORDER_SUBTLE, 1.0);
        for gx in 0..9 {
            for gy in 0..7 {
                fill_circle(&mut self.pixmap, PREVIEW_CARD.x + 31.0 + gx as f32 * 28.0, PREVIEW_CARD.y + 62.0 + gy as f32 * 28.0, 1.15, Rgba::new(255, 255, 255, 20));
            }
        }
        let sway_x = (self.anim_t * 1.1).sin() * 28.0;
        let sway_y = (self.anim_t * 2.2).sin() * 9.0;
        let angle = if cfg.glider_rotate { (self.anim_t * 1.1).cos() * 42.0 } else if cfg.lean { (self.anim_t * 1.1).cos() * 12.0 } else { 0.0 };
        let cx = PREVIEW_CARD.x + PREVIEW_CARD.w / 2.0 + sway_x;
        let cy = PREVIEW_CARD.y + 158.0 + sway_y;
        stroke_circle(&mut self.pixmap, cx, cy, 28.0 + ((self.anim_t * 1.6).sin() * 0.5 + 0.5) * 14.0, ACCENT.with_alpha(0.22), 1.4);
        if cfg.motion_blur {
            draw_shape_glyph(&mut self.pixmap, cfg.shape, cx - sway_x * 0.16, cy - sway_y * 0.16, cfg.size_scale * 1.5, th.accent.with_alpha(0.22), th.accent.with_alpha(0.0), th.accent.with_alpha(0.22), angle * 0.85);
        }
        draw_shape_glyph(&mut self.pixmap, cfg.shape, cx, cy, cfg.size_scale * 1.65, th.fill, th.stroke, th.accent, angle);

        fill_rr(&mut self.pixmap, SHORTCUT_CARD, 16.0, BG_CARD);
        stroke_rr(&mut self.pixmap, SHORTCUT_CARD, 16.0, BORDER_SUBTLE, 1.0);

        fill_rr(&mut self.pixmap, TAB_BAR, 12.0, BG_CARD);
        stroke_rr(&mut self.pixmap, TAB_BAR, 12.0, BORDER_SUBTLE, 1.0);
        for (i, t) in Tab::ALL.iter().enumerate() {
            let r = tab_rect(i);
            let active = self.tab == *t;
            let hov = r.contains(self.hover_x, self.hover_y);
            if active { fill_rr(&mut self.pixmap, r, 9.0, Rgba::new(44, 50, 63, 255)); stroke_rr(&mut self.pixmap, r, 9.0, BORDER_HOVER, 1.0); }
            else if hov { fill_rr(&mut self.pixmap, r, 9.0, Rgba::new(255, 255, 255, 10)); }
        }

        match self.tab {
            Tab::Look => {
                for (i, s) in CursorShape::ALL.iter().enumerate() {
                    let r = shape_rect(i);
                    let active = cfg.shape == *s;
                    let hov = r.contains(self.hover_x, self.hover_y);
                    fill_rr(&mut self.pixmap, r, 14.0, if active { ACCENT.with_alpha(0.14) } else if hov { BG_CARD_HOVER } else { BG_CARD });
                    stroke_rr(&mut self.pixmap, r, 14.0, if active { ACCENT } else { BORDER_SUBTLE }, if active { 1.6 } else { 1.0 });
                    draw_shape_glyph(&mut self.pixmap, *s, r.x + r.w / 2.0, r.y + 42.0, 1.32, th.fill, th.stroke, th.accent, 0.0);
                }
                for i in 0..4 {
                    let r = theme_rect(i);
                    let t_idx = if i == 3 && cfg.theme_idx >= 3 { cfg.theme_idx } else { i.min(themes.len() - 1) };
                    let t = &themes[t_idx];
                    let active = cfg.theme_idx == t_idx;
                    let hov = r.contains(self.hover_x, self.hover_y);
                    fill_rr(&mut self.pixmap, r, 12.0, if active { ACCENT.with_alpha(0.14) } else if hov { BG_CARD_HOVER } else { BG_CARD });
                    stroke_rr(&mut self.pixmap, r, 12.0, if active { ACCENT } else { BORDER_SUBTLE }, if active { 1.5 } else { 1.0 });
                    fill_circle(&mut self.pixmap, r.x + 19.0, r.y + r.h / 2.0, 6.5, t.accent);
                }
                let sc = RectF::new(336.0, 508.0, 556.0, 84.0);
                fill_rr(&mut self.pixmap, sc, 14.0, BG_CARD);
                stroke_rr(&mut self.pixmap, sc, 14.0, BORDER_SUBTLE, 1.0);
                fill_rr(&mut self.pixmap, RectF::new(SLIDER_HIT.x, 549.0, SLIDER_HIT.w, 6.0), 3.0, TRACK_OFF);
                let frac = ((cfg.size_scale - 0.8) / 1.1).clamp(0.0, 1.0);
                fill_rr(&mut self.pixmap, RectF::new(SLIDER_HIT.x, 549.0, SLIDER_HIT.w * frac, 6.0), 3.0, ACCENT);
                fill_circle(&mut self.pixmap, SLIDER_HIT.x + SLIDER_HIT.w * frac, 552.0, 9.5, Rgba::new(242, 244, 248, 255));
            }
            Tab::Feel => {
                fill_rr(&mut self.pixmap, RectF::new(336.0, 182.0, 556.0, 50.0), 13.0, BG_CARD);
                stroke_rr(&mut self.pixmap, RectF::new(336.0, 182.0, 556.0, 50.0), 13.0, BORDER_SUBTLE, 1.0);
                let ap = if cfg.glider_rotate { 2 } else if cfg.lean { 1 } else { 0 };
                for i in 0..3 {
                    let r = preset_rect(i);
                    if i == ap { fill_rr(&mut self.pixmap, r, 9.0, ACCENT.with_alpha(0.22)); stroke_rr(&mut self.pixmap, r, 9.0, ACCENT, 1.3); }
                    else if r.contains(self.hover_x, self.hover_y) { fill_rr(&mut self.pixmap, r, 9.0, Rgba::new(255, 255, 255, 10)); }
                }

                // Smart Snap Mode selector
                fill_rr(&mut self.pixmap, RectF::new(336.0, 262.0, 556.0, 48.0), 13.0, BG_CARD);
                stroke_rr(&mut self.pixmap, RectF::new(336.0, 262.0, 556.0, 48.0), 13.0, BORDER_SUBTLE, 1.0);
                let sm = if cfg.snap_mode == SnapMode::FocusLens { 1 } else { 0 };
                for i in 0..2 {
                    let r = snap_mode_rect(i);
                    if i == sm { fill_rr(&mut self.pixmap, r, 9.0, SAGE.with_alpha(0.22)); stroke_rr(&mut self.pixmap, r, 9.0, SAGE, 1.3); }
                    else if r.contains(self.hover_x, self.hover_y) { fill_rr(&mut self.pixmap, r, 9.0, Rgba::new(255, 255, 255, 10)); }
                }

                let vals = [cfg.motion_blur, cfg.ripples, cfg.sparks, cfg.idle_breath, cfg.smart_snap, cfg.find_on_shake];
                for (i, on) in vals.iter().enumerate() {
                    let r = feel_grid_rect(i);
                    let hov = r.contains(self.hover_x, self.hover_y);
                    fill_rr(&mut self.pixmap, r, 12.0, if hov { BG_CARD_HOVER } else { BG_CARD });
                    stroke_rr(&mut self.pixmap, r, 12.0, if *on { ACCENT.with_alpha(0.35) } else { BORDER_SUBTLE }, 1.0);
                    let pill = RectF::new(r.x + r.w - 56.0, r.y + 17.0, 42.0, 24.0);
                    fill_rr(&mut self.pixmap, pill, 12.0, if *on { ACCENT } else { TRACK_OFF });
                    fill_circle(&mut self.pixmap, if *on { pill.x + 29.0 } else { pill.x + 13.0 }, pill.y + 12.0, 8.5, Rgba::new(248, 250, 252, 255));
                }

                // Smart Snap Brightness / Glow Slider Card
                let sc = RectF::new(336.0, 534.0, 556.0, 58.0);
                fill_rr(&mut self.pixmap, sc, 13.0, BG_CARD);
                stroke_rr(&mut self.pixmap, sc, 13.0, BORDER_SUBTLE, 1.0);
                fill_rr(&mut self.pixmap, RectF::new(SNAP_SLIDER_HIT.x, 569.0, SNAP_SLIDER_HIT.w, 5.5), 3.0, TRACK_OFF);
                let sfrac = ((cfg.snap_opacity - 0.15) / 0.85).clamp(0.0, 1.0);
                fill_rr(&mut self.pixmap, RectF::new(SNAP_SLIDER_HIT.x, 569.0, SNAP_SLIDER_HIT.w * sfrac, 5.5), 3.0, SAGE);
                fill_circle(&mut self.pixmap, SNAP_SLIDER_HIT.x + SNAP_SLIDER_HIT.w * sfrac, 571.5, 8.5, Rgba::new(248, 250, 252, 255));
            }
            Tab::System => {
                let vals = [cfg.hide_native, cfg.game_auto_pause, cfg.auto_start];
                for (i, on) in vals.iter().enumerate() {
                    let r = sys_row_rect(i);
                    let hov = r.contains(self.hover_x, self.hover_y);
                    fill_rr(&mut self.pixmap, r, 14.0, if hov { BG_CARD_HOVER } else { BG_CARD });
                    stroke_rr(&mut self.pixmap, r, 14.0, BORDER_SUBTLE, 1.0);
                    let pill = RectF::new(r.x + r.w - 64.0, r.y + 19.0, 46.0, 28.0);
                    fill_rr(&mut self.pixmap, pill, 14.0, if *on { SAGE } else { TRACK_OFF });
                    fill_circle(&mut self.pixmap, if *on { pill.x + 32.0 } else { pill.x + 14.0 }, pill.y + 14.0, 10.0, Rgba::new(248, 250, 252, 255));
                }
                for (btn, col) in [(SYS_QUIT_BTN, DANGER), (SYS_UPDATE_BTN, ACCENT), (SYS_FOLDER_BTN, SAGE)] {
                    let hov = btn.contains(self.hover_x, self.hover_y);
                    fill_rr(&mut self.pixmap, btn, 12.0, col.with_alpha(if hov { 0.28 } else { 0.16 }));
                    stroke_rr(&mut self.pixmap, btn, 12.0, col.with_alpha(0.65), 1.2);
                }
                fill_rr(&mut self.pixmap, RectF::new(336.0, 490.0, 556.0, 96.0), 14.0, BG_CARD);
                stroke_rr(&mut self.pixmap, RectF::new(336.0, 490.0, 556.0, 96.0), 14.0, BORDER_SUBTLE, 1.0);
            }
        }

        for (s, d) in self.pixmap.data().chunks_exact(4).zip(self.bgra_buf.chunks_exact_mut(4)) {
            d[0] = s[2]; d[1] = s[1]; d[2] = s[0]; d[3] = 255;
        }
        let hdc = GetDC(self.hwnd);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: UI_W, biHeight: -UI_H, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        StretchDIBits(hdc, 0, 0, UI_W, UI_H, 0, 0, UI_W, UI_H, Some(self.bgra_buf.as_ptr() as *const _), &bmi, DIB_RGB_COLORS, SRCCOPY);

        let _ = SetBkMode(hdc, TRANSPARENT);
        let face = wide("Segoe UI");
        let f_title = CreateFontW(-19, 0, 0, 0, FW_BOLD.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, PCWSTR(face.as_ptr()));
        let f_sec = CreateFontW(-14, 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, PCWSTR(face.as_ptr()));
        let f_btn = CreateFontW(-13, 0, 0, 0, FW_MEDIUM.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, PCWSTR(face.as_ptr()));
        let f_sub = CreateFontW(-12, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, 0, 0, 0, 0, 0, PCWSTR(face.as_ptr()));

        let txt = |font, color: u32, text: &str, rect: RectF, flags| {
            let old = SelectObject(hdc, font);
            let _ = SetTextColor(hdc, COLORREF(color));
            let mut wr = rect.to_win_rect();
            let mut w = wide(text);
            let n = w.len() - 1;
            let _ = DrawTextW(hdc, &mut w[..n], &mut wr, flags | DT_NOPREFIX);
            SelectObject(hdc, old);
        };

        let c_white = 0x00F8F4F2u32;
        let c_muted = 0x00B2A39Au32;
        let c_acc = ((ACCENT.b as u32) << 16) | ((ACCENT.g as u32) << 8) | (ACCENT.r as u32);
        let c_sage = ((SAGE.b as u32) << 16) | ((SAGE.g as u32) << 8) | (SAGE.r as u32);
        let c_danger = ((DANGER.b as u32) << 16) | ((DANGER.g as u32) << 8) | (DANGER.r as u32);

        txt(f_title, c_white, "Smooth Cursor", RectF::new(76.0, 17.0, 260.0, 24.0), DT_LEFT | DT_SINGLELINE);
        let sub_hdr = format!("v{}  ·  Zero-latency engine with Smart Snap & Watchdog", APP_VERSION);
        txt(f_sub, c_muted, &sub_hdr, RectF::new(76.0, 41.0, 420.0, 18.0), DT_LEFT | DT_SINGLELINE);

        let st_lbl = if !cfg.enabled { "Paused" } else if auto_pause_reason.is_some() { "Auto-Paused" } else { "Running" };
        txt(f_btn, c_white, st_lbl, RectF::new(POWER_BTN.x + 26.0, POWER_BTN.y, POWER_BTN.w - 30.0, POWER_BTN.h), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        txt(f_btn, c_white, "—", MIN_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        txt(f_sub, c_white, "Hide", HIDE_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        txt(f_btn, c_white, "×", CLOSE_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        txt(f_sub, c_muted, "Live Preview", RectF::new(PREVIEW_CARD.x, PREVIEW_CARD.y + 18.0, PREVIEW_CARD.w, 18.0), DT_CENTER | DT_SINGLELINE);
        txt(f_sec, c_white, cfg.shape.name(), RectF::new(PREVIEW_CARD.x, PREVIEW_CARD.y + 260.0, PREVIEW_CARD.w, 22.0), DT_CENTER | DT_SINGLELINE);
        let info = format!("{}  ·  {:.2}x", th.name, cfg.size_scale);
        txt(f_sub, c_muted, &info, RectF::new(PREVIEW_CARD.x, PREVIEW_CARD.y + 284.0, PREVIEW_CARD.w, 18.0), DT_CENTER | DT_SINGLELINE);

        txt(f_sec, c_white, "Quick Shortcuts", RectF::new(SHORTCUT_CARD.x + 18.0, SHORTCUT_CARD.y + 14.0, 200.0, 20.0), DT_LEFT | DT_SINGLELINE);
        txt(f_sub, c_muted, "Ctrl+Alt+O    Show / hide window", RectF::new(SHORTCUT_CARD.x + 18.0, SHORTCUT_CARD.y + 44.0, 250.0, 18.0), DT_LEFT | DT_SINGLELINE);
        txt(f_sub, c_muted, "Ctrl+Alt+F    Find my cursor pulse", RectF::new(SHORTCUT_CARD.x + 18.0, SHORTCUT_CARD.y + 68.0, 250.0, 18.0), DT_LEFT | DT_SINGLELINE);
        txt(f_sub, c_muted, "Ctrl+Alt+P    Pause / resume", RectF::new(SHORTCUT_CARD.x + 18.0, SHORTCUT_CARD.y + 92.0, 250.0, 18.0), DT_LEFT | DT_SINGLELINE);
        txt(f_sub, c_muted, "Ctrl+Alt+Q    Quit & restore cursor", RectF::new(SHORTCUT_CARD.x + 18.0, SHORTCUT_CARD.y + 116.0, 250.0, 18.0), DT_LEFT | DT_SINGLELINE);

        for (i, t) in Tab::ALL.iter().enumerate() {
            txt(f_sec, if self.tab == *t { c_white } else { c_muted }, t.label(), tab_rect(i), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }

        match self.tab {
            Tab::Look => {
                txt(f_sec, c_white, "Cursor Shape", RectF::new(336.0, 158.0, 200.0, 20.0), DT_LEFT | DT_SINGLELINE);
                let labels = ["Classic", "Rounded", "Stealth Jet", "Hollow", "Fluid Drop", "Zen Ring", "Crosshair", "Pixel"];
                for (i, lbl) in labels.iter().enumerate() {
                    let r = shape_rect(i);
                    txt(f_sub, if cfg.shape == CursorShape::ALL[i] { c_white } else { c_muted }, lbl, RectF::new(r.x, r.y + 72.0, r.w, 22.0), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }
                let th_hdr = format!("Color Theme ({} loaded · custom TOML in themes/)", themes.len());
                txt(f_sec, c_white, &th_hdr, RectF::new(336.0, 416.0, 500.0, 20.0), DT_LEFT | DT_SINGLELINE);
                for i in 0..4 {
                    let r = theme_rect(i);
                    let t_idx = if i == 3 && cfg.theme_idx >= 3 { cfg.theme_idx } else { i.min(themes.len() - 1) };
                    let short = themes[t_idx].name.split_whitespace().next().unwrap_or("Theme");
                    let lbl = if i == 3 && themes.len() > 4 { format!("{} »", short) } else { short.to_string() };
                    txt(f_btn, if cfg.theme_idx == t_idx { c_white } else { c_muted }, &lbl, RectF::new(r.x + 32.0, r.y, r.w - 38.0, r.h), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                }
                txt(f_sec, c_white, "Pointer Size", RectF::new(356.0, 520.0, 180.0, 20.0), DT_LEFT | DT_SINGLELINE);
                let sz = format!("{:.2}x", cfg.size_scale);
                txt(f_sec, c_acc, &sz, RectF::new(776.0, 520.0, 96.0, 20.0), DT_CENTER | DT_SINGLELINE);
            }
            Tab::Feel => {
                txt(f_sec, c_white, "Movement Style", RectF::new(336.0, 156.0, 260.0, 20.0), DT_LEFT | DT_SINGLELINE);
                let presets = ["Natural (No Tilt)", "Gentle Lean", "Glider (Rotate)"];
                for (i, lbl) in presets.iter().enumerate() {
                    let active = (i == 0 && !cfg.lean && !cfg.glider_rotate) || (i == 1 && cfg.lean && !cfg.glider_rotate) || (i == 2 && cfg.glider_rotate);
                    txt(f_btn, if active { c_white } else { c_muted }, lbl, preset_rect(i), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }
                txt(f_sec, c_white, "Smart Snap Style", RectF::new(336.0, 238.0, 260.0, 20.0), DT_LEFT | DT_SINGLELINE);
                let modes = ["Snap Halo (Outline + 0ms Tip)", "Focus Lens (Spotlight Pill)"];
                for (i, lbl) in modes.iter().enumerate() {
                    let active = (i == 0 && cfg.snap_mode == SnapMode::Halo) || (i == 1 && cfg.snap_mode == SnapMode::FocusLens);
                    txt(f_btn, if active { c_white } else { c_muted }, lbl, snap_mode_rect(i), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }
                let items = [
                    ("Motion Trail", "Contrail vapor ribbon"),
                    ("Click Ripples", "Expanding click rings"),
                    ("Click Sparks", "Light burst on click"),
                    ("Gentle Breathing", "Alive pulse while resting"),
                    ("Smart Snap", "Snap highlight on buttons"),
                    ("Shake to Find", "Radar pulse on fast shake"),
                ];
                for (i, (title, desc)) in items.iter().enumerate() {
                    let r = feel_grid_rect(i);
                    txt(f_sec, c_white, title, RectF::new(r.x + 16.0, r.y + 10.0, 192.0, 19.0), DT_LEFT | DT_SINGLELINE);
                    txt(f_sub, c_muted, desc, RectF::new(r.x + 16.0, r.y + 30.0, 196.0, 17.0), DT_LEFT | DT_SINGLELINE);
                }
                txt(f_sec, c_white, "Smart Snap Glow & Opacity", RectF::new(356.0, 542.0, 240.0, 18.0), DT_LEFT | DT_SINGLELINE);
                let spct = format!("{}%", (cfg.snap_opacity * 100.0).round() as u32);
                txt(f_sec, c_sage, &spct, RectF::new(800.0, 542.0, 72.0, 18.0), DT_CENTER | DT_SINGLELINE);
            }
            Tab::System => {
                txt(f_sec, c_white, "Safety, Games & Persistence", RectF::new(336.0, 152.0, 320.0, 20.0), DT_LEFT | DT_SINGLELINE);
                let rows = [
                    ("Hide Default Windows Cursor", "Watchdog-protected: always restores even on hard-kill"),
                    ("Game & Fullscreen Auto-Pause", "Automatically pauses in fullscreen games & excluded apps"),
                    ("Start with Windows", "Launch Smooth Cursor automatically when you sign in"),
                ];
                for (i, (title, desc)) in rows.iter().enumerate() {
                    let r = sys_row_rect(i);
                    txt(f_sec, c_white, title, RectF::new(r.x + 18.0, r.y + 12.0, 440.0, 20.0), DT_LEFT | DT_SINGLELINE);
                    txt(f_sub, c_muted, desc, RectF::new(r.x + 18.0, r.y + 34.0, 440.0, 18.0), DT_LEFT | DT_SINGLELINE);
                }

                txt(f_btn, c_danger, "Quit & Restore", SYS_QUIT_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                let u_lbl = match &self.update_status {
                    UpdateStatus::Idle => "Check Updates",
                    UpdateStatus::Checking => "Checking...",
                    UpdateStatus::UpToDate => "Up to Date!",
                    UpdateStatus::Available { .. } => "Install Update",
                    UpdateStatus::Error(_) => "Retry Check",
                };
                txt(f_btn, c_white, u_lbl, SYS_UPDATE_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                txt(f_btn, c_sage, "Open Config", SYS_FOLDER_BTN, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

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
                txt(f_sec, c_white, "Live Status", RectF::new(356.0, 506.0, 200.0, 20.0), DT_LEFT | DT_SINGLELINE);
                txt(f_sub, c_muted, &st_line, RectF::new(356.0, 534.0, 516.0, 18.0), DT_LEFT | DT_SINGLELINE);
                txt(f_sub, c_muted, "Close (×) exits & restores cursor · Hide minimizes to System Tray", RectF::new(356.0, 558.0, 516.0, 18.0), DT_LEFT | DT_SINGLELINE);
            }
        }

        let _ = DeleteObject(f_title);
        let _ = DeleteObject(f_sec);
        let _ = DeleteObject(f_btn);
        let _ = DeleteObject(f_sub);
        let _ = ReleaseDC(self.hwnd, hdc);
    }
}
