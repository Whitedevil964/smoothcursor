#![windows_subsystem = "windows"]

mod config;
mod physics;
mod renderer;
mod settings_ui;
mod tray;
mod updater;

use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL,
    VK_LBUTTON, VK_O, VK_P, VK_Q, VK_RBUTTON, VK_S, VK_T,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateCursor, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorInfo, GetCursorPos,
    LoadCursorW, PeekMessageW, RegisterClassW, SetSystemCursor, SetWindowPos, ShowWindow,
    SystemParametersInfoW, TranslateMessage, UpdateLayeredWindow, CURSORINFO, HWND_TOPMOST,
    IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_SIZEWE, IDC_WAIT, MSG, OCR_APPSTARTING, OCR_HAND,
    OCR_IBEAM, OCR_NORMAL, OCR_SIZENESW, OCR_SIZENS, OCR_SIZENWSE, OCR_SIZEWE, OCR_WAIT,
    PM_REMOVE, SPIF_SENDCHANGE, SPI_SETCURSORS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
    SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK,
    WM_LBUTTONUP, WM_QUIT, WM_RBUTTONUP, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use config::{AppSettings, CursorState, THEMES};
use physics::CursorPhysics;
use renderer::{Renderer, HALF, SURFACE_SIZE};
use settings_ui::{SettingsUi, UiAction};
use tray::{TrayIcon, CMD_OPEN, CMD_QUIT, CMD_TOGGLE, WM_TRAYICON};

static TRAY_EVENTS: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

const HK_PAUSE: i32 = 1;
const HK_SHAPE: i32 = 2;
const HK_THEME: i32 = 3;
const HK_QUIT: i32 = 4;
const HK_PANEL: i32 = 5;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn restore_native_cursors() {
    let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE);
}

unsafe fn hide_native_cursors(hinstance: HINSTANCE) {
    let and_mask = [0xFFu8; 32 * 4];
    let xor_mask = [0x00u8; 32 * 4];
    let ids = [
        OCR_NORMAL,
        OCR_HAND,
        OCR_IBEAM,
        OCR_WAIT,
        OCR_APPSTARTING,
        OCR_SIZEWE,
        OCR_SIZENS,
        OCR_SIZENWSE,
        OCR_SIZENESW,
    ];
    for id in ids {
        if let Ok(blank) = CreateCursor(
            hinstance,
            0,
            0,
            32,
            32,
            and_mask.as_ptr() as *const _,
            xor_mask.as_ptr() as *const _,
        ) {
            let _ = SetSystemCursor(blank, id);
        }
    }
}

struct CursorGuard;
impl Drop for CursorGuard {
    fn drop(&mut self) {
        unsafe { restore_native_cursors() };
    }
}

unsafe extern "system" fn console_ctrl_handler(_ctrl_type: u32) -> windows::Win32::Foundation::BOOL {
    restore_native_cursors();
    windows::Win32::Foundation::BOOL(0)
}

unsafe fn query_state_handles() -> (usize, usize, usize, usize) {
    let h_hand = LoadCursorW(None, IDC_HAND).unwrap_or_default().0 as usize;
    let h_ibeam = LoadCursorW(None, IDC_IBEAM).unwrap_or_default().0 as usize;
    let h_wait = LoadCursorW(None, IDC_WAIT).unwrap_or_default().0 as usize;
    let h_sizewe = LoadCursorW(None, IDC_SIZEWE).unwrap_or_default().0 as usize;
    (h_hand, h_ibeam, h_wait, h_sizewe)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TRAYICON {
        let ev = (lparam.0 & 0xFFFF) as u32;
        if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK || ev == WM_RBUTTONUP {
            if let Ok(mut q) = TRAY_EVENTS.lock() {
                q.push(ev);
            }
        }
        return LRESULT(0);
    }
    if msg == WM_DESTROY || msg == 0x0011 /* WM_QUERYENDSESSION */ || msg == 0x0016 /* WM_ENDSESSION */ {
        restore_native_cursors();
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn detect_cursor_state(
    h_hand: usize,
    h_ibeam: usize,
    h_wait: usize,
    h_sizewe: usize,
) -> CursorState {
    let mut ci = CURSORINFO {
        cbSize: std::mem::size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    if GetCursorInfo(&mut ci).is_ok() {
        let h = ci.hCursor.0 as usize;
        if h == h_hand {
            return CursorState::Hand;
        }
        if h == h_ibeam {
            return CursorState::IBeam;
        }
        if h == h_wait {
            return CursorState::Wait;
        }
        if h == h_sizewe {
            return CursorState::ResizeH;
        }
    }
    CursorState::Arrow
}

unsafe fn sync_native_visibility(
    hinstance: HINSTANCE,
    want_hidden: bool,
    currently_hidden: &mut bool,
    handles: &mut (usize, usize, usize, usize),
) {
    if want_hidden && !*currently_hidden {
        hide_native_cursors(hinstance);
        *currently_hidden = true;
        *handles = query_state_handles();
    } else if !want_hidden && *currently_hidden {
        restore_native_cursors();
        *currently_hidden = false;
        *handles = query_state_handles();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut cfg = AppSettings::default();
    if args.iter().any(|a| a == "--show-native") {
        cfg.hide_native = false;
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = SetConsoleCtrlHandler(Some(console_ctrl_handler), true);
        let _cursor_guard = CursorGuard;

        let hinstance: HINSTANCE = GetModuleHandleW(None).unwrap().into();
        let class_name = wide("SmoothCursorOverlayClass");

        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let title = wide("Smooth Cursor");
        let ex_style = WS_EX_LAYERED
            | WS_EX_TRANSPARENT
            | WS_EX_TOPMOST
            | WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE;

        let hwnd = CreateWindowExW(
            ex_style,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            0,
            0,
            SURFACE_SIZE as i32,
            SURFACE_SIZE as i32,
            None,
            None,
            hinstance,
            None,
        )
        .expect("Failed to create overlay window");

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        // Sleek clean translucent Control Panel UI + System Tray Icon
        let mut ui = SettingsUi::new(hinstance);
        let tray = TrayIcon::new(hinstance, hwnd);

        // Register global hotkeys
        let mods: HOT_KEY_MODIFIERS = MOD_CONTROL | MOD_ALT;
        let _ = RegisterHotKey(hwnd, HK_PAUSE, mods, VK_P.0 as u32);
        let _ = RegisterHotKey(hwnd, HK_SHAPE, mods, VK_S.0 as u32);
        let _ = RegisterHotKey(hwnd, HK_THEME, mods, VK_T.0 as u32);
        let _ = RegisterHotKey(hwnd, HK_QUIT, mods, VK_Q.0 as u32);
        let _ = RegisterHotKey(hwnd, HK_PANEL, mods, VK_O.0 as u32);

        let mut native_hidden = false;
        let mut handles = query_state_handles();
        sync_native_visibility(
            hinstance,
            cfg.enabled && cfg.hide_native,
            &mut native_hidden,
            &mut handles,
        );

        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SURFACE_SIZE as i32,
                biHeight: -(SURFACE_SIZE as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let hbitmap = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
            .expect("Failed to create DIB section");
        let old_obj = SelectObject(mem_dc, hbitmap);

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let mut phys = CursorPhysics::new(pt.x as f32, pt.y as f32);
        let mut renderer = Renderer::new();

        ui.draw(&cfg, 0.016);

        let mut prev_l = false;
        let mut prev_r = false;
        let mut last = Instant::now();
        let mut last_zorder = Instant::now();
        let mut last_ui_draw = Instant::now();
        let mut ui_dirty = false;
        let mut running = true;
        let mut msg = MSG::default();

        while running {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    running = false;
                } else if msg.message == WM_HOTKEY {
                    match msg.wParam.0 as i32 {
                        HK_PAUSE => {
                            cfg.enabled = !cfg.enabled;
                            sync_native_visibility(
                                hinstance,
                                cfg.enabled && cfg.hide_native,
                                &mut native_hidden,
                                &mut handles,
                            );
                            let _ = ShowWindow(
                                hwnd,
                                if cfg.enabled { SW_SHOWNOACTIVATE } else { SW_HIDE },
                            );
                            ui_dirty = true;
                        }
                        HK_SHAPE => {
                            cfg.shape = cfg.shape.next();
                            ui_dirty = true;
                        }
                        HK_THEME => {
                            cfg.theme_idx = (cfg.theme_idx + 1) % THEMES.len();
                            ui_dirty = true;
                        }
                        HK_PANEL => {
                            let next_vis = !ui.visible;
                            ui.set_visible(next_vis);
                            if next_vis {
                                ui_dirty = true;
                            }
                        }
                        HK_QUIT => {
                            running = false;
                        }
                        _ => {}
                    }
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            // Handle System Tray clicks & context menu
            let t_events: Vec<u32> = match TRAY_EVENTS.lock() {
                Ok(mut q) => q.drain(..).collect(),
                Err(_) => Vec::new(),
            };
            for ev in t_events {
                if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                    ui.set_visible(true);
                    ui_dirty = true;
                } else if ev == WM_RBUTTONUP {
                    if let Some(cmd) = tray.show_menu(cfg.enabled) {
                        match cmd {
                            CMD_OPEN => {
                                ui.set_visible(true);
                                ui_dirty = true;
                            }
                            CMD_TOGGLE => {
                                cfg.enabled = !cfg.enabled;
                                sync_native_visibility(
                                    hinstance,
                                    cfg.enabled && cfg.hide_native,
                                    &mut native_hidden,
                                    &mut handles,
                                );
                                let _ = ShowWindow(
                                    hwnd,
                                    if cfg.enabled { SW_SHOWNOACTIVATE } else { SW_HIDE },
                                );
                                ui_dirty = true;
                            }
                            CMD_QUIT => {
                                running = false;
                            }
                            _ => {}
                        }
                    }
                }
            }

            // Process Settings UI clicks/hover/slider
            let (ui_action, hover_dirty) = ui.process_events(&mut cfg);
            if hover_dirty {
                ui_dirty = true;
            }
            match ui_action {
                UiAction::Changed => {
                    sync_native_visibility(
                        hinstance,
                        cfg.enabled && cfg.hide_native,
                        &mut native_hidden,
                        &mut handles,
                    );
                    let _ = ShowWindow(
                        hwnd,
                        if cfg.enabled { SW_SHOWNOACTIVATE } else { SW_HIDE },
                    );
                    ui_dirty = true;
                }
                UiAction::Hide => {
                    ui.set_visible(false);
                }
                UiAction::Quit => {
                    running = false;
                }
                UiAction::None => {}
            }

            let ui_elapsed = last_ui_draw.elapsed();
            if ui.visible && (ui_dirty || ui_elapsed >= Duration::from_millis(33)) {
                ui.draw(&cfg, ui_elapsed.as_secs_f32());
                ui_dirty = false;
                last_ui_draw = Instant::now();
            }

            let now = Instant::now();
            let dt = (now - last).as_secs_f32();
            last = now;

            if !cfg.enabled {
                std::thread::sleep(Duration::from_millis(24));
                continue;
            }

            let _ = GetCursorPos(&mut pt);
            let cur_l = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
            let cur_r = (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16 & 0x8000) != 0;

            if cur_l && !prev_l {
                phys.trigger_click(false, &cfg);
            } else if !cur_l && prev_l {
                phys.trigger_release();
            }
            if cur_r && !prev_r {
                phys.trigger_click(true, &cfg);
            } else if !cur_r && prev_r {
                phys.trigger_release();
            }
            prev_l = cur_l;
            prev_r = cur_r;

            let state = detect_cursor_state(handles.0, handles.1, handles.2, handles.3);
            phys.update(pt.x as f32, pt.y as f32, state, &cfg, dt);

            renderer.render(&phys, cfg.shape, state, THEMES[cfg.theme_idx]);

            let byte_len = renderer.bgra_buf.len();
            std::ptr::copy_nonoverlapping(renderer.bgra_buf.as_ptr(), bits_ptr as *mut u8, byte_len);

            let dst_pt = POINT {
                x: (phys.cur_x - HALF) as i32,
                y: (phys.cur_y - HALF) as i32,
            };
            let win_size = SIZE {
                cx: SURFACE_SIZE as i32,
                cy: SURFACE_SIZE as i32,
            };
            let src_pt = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                hwnd,
                screen_dc,
                Some(&dst_pt),
                Some(&win_size),
                mem_dc,
                Some(&src_pt),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );

            // Keep overlay strictly above Smooth taskbar, pill/oval, Start, Alt+Tab & toast notifications
            if last_zorder.elapsed() >= Duration::from_millis(8) {
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
                last_zorder = Instant::now();
            }

            let sleep_ms = if phys.is_animating() || state == CursorState::Wait {
                4
            } else {
                24
            };
            std::thread::sleep(Duration::from_millis(sleep_ms));
        }

        if native_hidden {
            restore_native_cursors();
        }
        let _ = UnregisterHotKey(hwnd, HK_PAUSE);
        let _ = UnregisterHotKey(hwnd, HK_SHAPE);
        let _ = UnregisterHotKey(hwnd, HK_THEME);
        let _ = UnregisterHotKey(hwnd, HK_QUIT);
        let _ = UnregisterHotKey(hwnd, HK_PANEL);
        SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(hbitmap);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
    }
}
