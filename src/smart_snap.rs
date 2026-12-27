use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
    HDC, HGDIOBJ,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, UIA_ButtonControlTypeId, UIA_CheckBoxControlTypeId,
    UIA_EditControlTypeId, UIA_HyperlinkControlTypeId, UIA_ListItemControlTypeId,
    UIA_MenuItemControlTypeId, UIA_RadioButtonControlTypeId, UIA_TabItemControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetCursorPos, SetWindowPos, ShowWindow, UpdateLayeredWindow,
    HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SW_HIDE,
    SW_SHOWNOACTIVATE, ULW_ALPHA, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::config::{Rgba, SnapMode, Theme};

#[derive(Clone, Copy, Debug)]
pub struct SnapTarget {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn round_rect(x: f32, y: f32, w: f32, h: f32, rad: f32) -> Option<Path> {
    let rad = rad.min(w / 2.0).min(h / 2.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x + rad, y);
    pb.line_to(x + w - rad, y);
    pb.cubic_to(x + w - rad * 0.45, y, x + w, y + rad * 0.45, x + w, y + rad);
    pb.line_to(x + w, y + h - rad);
    pb.cubic_to(x + w, y + h - rad * 0.45, x + w - rad * 0.45, y + h, x + w - rad, y + h);
    pb.line_to(x + rad, y + h);
    pb.cubic_to(x + rad * 0.45, y + h, x, y + h - rad * 0.45, x, y + h - rad);
    pb.line_to(x, y + rad);
    pb.cubic_to(x, y + rad * 0.45, x + rad * 0.45, y, x + rad, y);
    pb.close();
    pb.finish()
}

const MAX_W: i32 = 520;
const MAX_H: i32 = 160;

pub struct SmartSnap {
    hwnd: HWND,
    screen_dc: HDC,
    mem_dc: HDC,
    hbitmap: windows::Win32::Graphics::Gdi::HBITMAP,
    old_obj: HGDIOBJ,
    bits_ptr: *mut core::ffi::c_void,
    target: Arc<Mutex<Option<SnapTarget>>>,
    stop: Arc<AtomicBool>,
    enabled_flag: Arc<AtomicBool>,
    cur_x: f32,
    cur_y: f32,
    cur_w: f32,
    cur_h: f32,
    alpha: f32,
    visible: bool,
    pixmap: Pixmap,
    bgra_buf: Vec<u8>,
}

unsafe extern "system" fn snap_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

impl SmartSnap {
    pub unsafe fn new(hinstance: HINSTANCE) -> Self {
        let class_name = wide("SmoothCursorSmartSnapClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(snap_wnd_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        let _ = windows::Win32::UI::WindowsAndMessaging::RegisterClassW(&wc);

        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(
            ex,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(wide("SmartSnap").as_ptr()),
            WS_POPUP,
            0,
            0,
            MAX_W,
            MAX_H,
            None,
            None,
            hinstance,
            None,
        )
        .expect("Failed to create SmartSnap overlay");

        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: MAX_W,
                biHeight: -MAX_H,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let hbitmap = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
            .expect("Failed to create SmartSnap DIB");
        let old_obj = SelectObject(mem_dc, hbitmap);

        let target = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let enabled_flag = Arc::new(AtomicBool::new(false));

        // Background non-blocking UI Automation worker (~14 Hz max)
        let t_clone = Arc::clone(&target);
        let s_clone = Arc::clone(&stop);
        let e_clone = Arc::clone(&enabled_flag);
        std::thread::spawn(move || {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let uia: Option<IUIAutomation> = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();
            let mut last_pt = POINT { x: -1, y: -1 };
            let mut last_poll = Instant::now();

            while !s_clone.load(Ordering::Relaxed) {
                if !e_clone.load(Ordering::Relaxed) {
                    if let Ok(mut g) = t_clone.lock() {
                        *g = None;
                    }
                    std::thread::sleep(Duration::from_millis(80));
                    continue;
                }

                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                if (pt.x != last_pt.x || pt.y != last_pt.y) && last_poll.elapsed() >= Duration::from_millis(55) {
                    last_pt = pt;
                    last_poll = Instant::now();
                    let found = uia.as_ref().and_then(|u| {
                        let el = u.ElementFromPoint(pt).ok()?;
                        let ctype = el.CurrentControlType().ok()?;
                        #[allow(non_upper_case_globals)]
                        let interactive = matches!(
                            ctype,
                            UIA_ButtonControlTypeId
                                | UIA_HyperlinkControlTypeId
                                | UIA_ListItemControlTypeId
                                | UIA_TabItemControlTypeId
                                | UIA_MenuItemControlTypeId
                                | UIA_CheckBoxControlTypeId
                                | UIA_RadioButtonControlTypeId
                                | UIA_EditControlTypeId
                        );
                        if !interactive {
                            return None;
                        }
                        let r = el.CurrentBoundingRectangle().ok()?;
                        let w = r.right - r.left;
                        let h = r.bottom - r.top;
                        if w < 16 || h < 14 || w > MAX_W - 20 || h > MAX_H - 20 {
                            return None;
                        }
                        Some(SnapTarget {
                            left: r.left as f32,
                            top: r.top as f32,
                            right: r.right as f32,
                            bottom: r.bottom as f32,
                        })
                    });
                    if let Ok(mut g) = t_clone.lock() {
                        *g = found;
                    }
                }
                std::thread::sleep(Duration::from_millis(24));
            }
            CoUninitialize();
        });

        Self {
            hwnd,
            screen_dc,
            mem_dc,
            hbitmap,
            old_obj,
            bits_ptr,
            target,
            stop,
            enabled_flag,
            cur_x: 0.0,
            cur_y: 0.0,
            cur_w: 40.0,
            cur_h: 40.0,
            alpha: 0.0,
            visible: false,
            pixmap: Pixmap::new(MAX_W as u32, MAX_H as u32).unwrap(),
            bgra_buf: vec![0u8; (MAX_W * MAX_H * 4) as usize],
        }
    }

    pub unsafe fn update(
        &mut self,
        active: bool,
        mode: SnapMode,
        snap_opacity: f32,
        theme: &Theme,
        cursor_x: f32,
        cursor_y: f32,
        dt: f32,
    ) -> bool {
        self.enabled_flag.store(active, Ordering::Relaxed);
        let tgt = if active {
            self.target.lock().ok().and_then(|g| *g)
        } else {
            None
        };

        let goal_alpha = if tgt.is_some() { 1.0 } else { 0.0 };
        let ak = 1.0 - (-18.0 * dt).exp();
        self.alpha += (goal_alpha - self.alpha) * ak;

        if let Some(t) = tgt {
            let pad = 5.0;
            let tw = (t.right - t.left) + pad * 2.0;
            let th = (t.bottom - t.top) + pad * 2.0;
            // Subtle cursor-tracking parallax for Focus Lens
            let cx = (t.left + t.right) * 0.5;
            let cy = (t.top + t.bottom) * 0.5;
            let px = ((cursor_x - cx) / tw.max(1.0)) * 4.0;
            let py = ((cursor_y - cy) / th.max(1.0)) * 4.0;
            let tx = t.left - pad + px;
            let ty = t.top - pad + py;

            if self.alpha < 0.05 {
                self.cur_x = tx;
                self.cur_y = ty;
                self.cur_w = tw;
                self.cur_h = th;
            } else {
                let k = 1.0 - (-20.0 * dt).exp();
                self.cur_x += (tx - self.cur_x) * k;
                self.cur_y += (ty - self.cur_y) * k;
                self.cur_w += (tw - self.cur_w) * k;
                self.cur_h += (th - self.cur_h) * k;
            }
        }

        if self.alpha < 0.02 {
            if self.visible {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
                self.visible = false;
            }
            return false;
        }

        if !self.visible {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            self.visible = true;
        }

        let ox = ((MAX_W as f32) - self.cur_w) * 0.5;
        let oy = ((MAX_H as f32) - self.cur_h) * 0.5;
        let win_x = (self.cur_x - ox) as i32;
        let win_y = (self.cur_y - oy) as i32;

        self.pixmap.fill(Color::TRANSPARENT);
        if let Some(p) = round_rect(ox, oy, self.cur_w.min(MAX_W as f32 - 8.0), self.cur_h.min(MAX_H as f32 - 8.0), 12.0) {
            let op = snap_opacity.clamp(0.15, 1.0);
            // Clean luminous glass tint (never muddy dark!)
            let fill_alpha = match mode {
                SnapMode::Halo => 0.14 * self.alpha * op,
                SnapMode::FocusLens => 0.22 * self.alpha * op,
            };
            let stroke_alpha = match mode {
                SnapMode::Halo => 0.90 * self.alpha * op,
                SnapMode::FocusLens => 0.60 * self.alpha * op,
            };
            let tint = if mode == SnapMode::FocusLens {
                Rgba::new(235, 242, 255, 255)
            } else {
                theme.accent
            };
            let mut fp = Paint::default();
            fp.set_color(Color::from_rgba8(tint.r, tint.g, tint.b, (fill_alpha * 255.0) as u8));
            fp.anti_alias = true;
            self.pixmap.fill_path(&p, &fp, FillRule::Winding, Transform::identity(), None);

            let stroke_col = if mode == SnapMode::FocusLens {
                Rgba::new(255, 255, 255, 255).with_alpha(stroke_alpha)
            } else {
                theme.accent.with_alpha(stroke_alpha)
            };
            let mut sp = Paint::default();
            sp.set_color(Color::from_rgba8(stroke_col.r, stroke_col.g, stroke_col.b, stroke_col.a));
            sp.anti_alias = true;
            let st = Stroke {
                width: if mode == SnapMode::Halo { 1.8 } else { 1.3 },
                ..Stroke::default()
            };
            self.pixmap.stroke_path(&p, &sp, &st, Transform::identity(), None);
        }

        for (s, d) in self.pixmap.data().chunks_exact(4).zip(self.bgra_buf.chunks_exact_mut(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        std::ptr::copy_nonoverlapping(self.bgra_buf.as_ptr(), self.bits_ptr as *mut u8, self.bgra_buf.len());

        let dst = POINT { x: win_x, y: win_y };
        let sz = SIZE { cx: MAX_W, cy: MAX_H };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = UpdateLayeredWindow(
            self.hwnd,
            self.screen_dc,
            Some(&dst),
            Some(&sz),
            self.mem_dc,
            Some(&src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);

        // Return true if Focus Lens is currently active on a target (main cursor can softly dim!)
        mode == SnapMode::FocusLens && tgt.is_some()
    }
}

impl Drop for SmartSnap {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        unsafe {
            SelectObject(self.mem_dc, self.old_obj);
            let _ = DeleteObject(self.hbitmap);
            let _ = DeleteDC(self.mem_dc);
            let _ = ReleaseDC(None, self.screen_dc);
        }
    }
}
