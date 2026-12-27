#![windows_subsystem = "windows"]

mod config;
mod persistence;
mod physics;
mod pixel_morph;
mod renderer;
mod safety;
mod settings_ui;
mod smart_snap;
mod tray;
mod updater;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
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
    VK_F, VK_LBUTTON, VK_O, VK_P, VK_Q, VK_RBUTTON, VK_S, VK_T,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateCursor, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorInfo, GetCursorPos,
    LoadCursorW, PeekMessageW, RegisterClassW, RegisterWindowMessageW, SetSystemCursor,
    SetWindowPos, ShowWindow, SystemParametersInfoW, TranslateMessage, UpdateLayeredWindow,
    CURSORINFO, HWND_TOPMOST,
    IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, IDC_WAIT, MSG, OCR_APPSTARTING, OCR_HAND,
    OCR_IBEAM, OCR_NORMAL, OCR_SIZENESW, OCR_SIZENS, OCR_SIZENWSE, OCR_SIZEWE, OCR_WAIT,
    PM_REMOVE, SPIF_SENDCHANGE, SPI_SETCURSORS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
    SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK,
    WM_LBUTTONUP, WM_QUIT, WM_RBUTTONUP, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use config::CursorState;
use physics::CursorPhysics;
use renderer::{Renderer, HALF, SURFACE_SIZE};
use settings_ui::{SettingsUi, UiAction};
use smart_snap::SmartSnap;
use tray::{TrayIcon, CMD_OPEN, CMD_QUIT, CMD_TOGGLE, WM_TRAYICON};

const HK_PAUSE: i32 = 1;
const HK_SHAPE: i32 = 2;
const HK_THEME: i32 = 3;
const HK_QUIT: i32 = 4;
const HK_PANEL: i32 = 5;
const HK_FIND: i32 = 6;

static TRAY_EVENTS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);
static TRAY_RECREATE: AtomicBool = AtomicBool::new(false);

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

struct CursorHandles {
    hand: usize,
    ibeam: usize,
    wait: usize,
    sizewe: usize,
    sizens: usize,
    sizenwse: usize,
    sizenesw: usize,
}

unsafe fn query_state_handles() -> CursorHandles {
    CursorHandles {
        hand: LoadCursorW(None, IDC_HAND).unwrap_or_default().0 as usize,
        ibeam: LoadCursorW(None, IDC_IBEAM).unwrap_or_default().0 as usize,
        wait: LoadCursorW(None, IDC_WAIT).unwrap_or_default().0 as usize,
        sizewe: LoadCursorW(None, IDC_SIZEWE).unwrap_or_default().0 as usize,
        sizens: LoadCursorW(None, IDC_SIZENS).unwrap_or_default().0 as usize,
        sizenwse: LoadCursorW(None, IDC_SIZENWSE).unwrap_or_default().0 as usize,
        sizenesw: LoadCursorW(None, IDC_SIZENESW).unwrap_or_default().0 as usize,
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let tb_msg = TASKBAR_CREATED_MSG.load(Ordering::Relaxed);
    if tb_msg != 0 && msg == tb_msg {
        TRAY_RECREATE.store(true, Ordering::Relaxed);
        return LRESULT(0);
    }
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

unsafe fn detect_cursor_state(h: &CursorHandles) -> CursorState {
    let mut ci = CURSORINFO {
        cbSize: std::mem::size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    if GetCursorInfo(&mut ci).is_ok() {
        let cur = ci.hCursor.0 as usize;
        if cur == h.hand {
            return CursorState::Hand;
        }
        if cur == h.ibeam {
            return CursorState::IBeam;
        }
        if cur == h.wait {
            return CursorState::Wait;
        }
        if cur == h.sizewe {
            return CursorState::ResizeH;
        }
        if cur == h.sizens {
            return CursorState::ResizeV;
        }
        if cur == h.sizenwse {
            return CursorState::ResizeNWSE;
        }
        if cur == h.sizenesw {
            return CursorState::ResizeNESW;
        }
    }
    CursorState::Arrow
}

unsafe fn sync_native_visibility(
    hinstance: HINSTANCE,
    want_hidden: bool,
    currently_hidden: &mut bool,
    handles: &mut CursorHandles,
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

    // Crash-safe sibling watchdog mode: silently sleeps on parent PID and restores Windows cursor if hard-killed!
    if let Some(pos) = args.iter().position(|a| a == "--watchdog") {
        if let Some(pid_str) = args.get(pos + 1) {
            if let Ok(pid) = pid_str.parse::<u32>() {
                safety::run_watchdog(pid);
            }
        }
        return;
    }

    // Spawn watchdog immediately before hiding any system cursor
    safety::spawn_watchdog();

    // Load persisted config.toml + built-in & custom themes/ + custom PNG cursors/
    let mut cfg = persistence::load_settings();
    let mut themes = persistence::load_all_themes();
    let mut customs = persistence::load_custom_cursors();
    if cfg.theme_idx >= themes.len() {
        cfg.theme_idx = 0;
    }
    if cfg.custom_cursor_idx >= customs.len() {
        cfg.custom_cursor_idx = 0;
    }
    if args.iter().any(|a| a == "--show-native") {
        cfg.hide_native = false;
    }
    let start_minimized = args.iter().any(|a| a == "--minimized" || a == "--autostart");
    let own_pid = std::process::id();

    unsafe {
        let synced_auto = safety::sync_auto_start_on_boot(cfg.auto_start);
        if synced_auto != cfg.auto_start {
            cfg.auto_start = synced_auto;
            persistence::save_settings(&cfg);
        }

        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = SetConsoleCtrlHandler(Some(console_ctrl_handler), true);
        let _cursor_guard = CursorGuard;

        TASKBAR_CREATED_MSG.store(
            RegisterWindowMessageW(PCWSTR(wide("TaskbarCreated").as_ptr())),
            Ordering::Relaxed,
        );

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

        let ex_style = WS_EX_LAYERED
            | WS_EX_TRANSPARENT
            | WS_EX_TOPMOST
            | WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE;

        let hwnd = CreateWindowExW(
            ex_style,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(wide("Smooth Cursor").as_ptr()),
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

        let mut ui = SettingsUi::new(hinstance, !start_minimized);
        let mut tray = TrayIcon::new(hinstance, hwnd);
        let mut snap = SmartSnap::new(hinstance);
        let mut last_tray_retry = Instant::now();

        let mods: HOT_KEY_MODIFIERS = MOD_CONTROL | MOD_ALT;
        let _ = RegisterHotKey(hwnd, HK_PAUSE, mods, VK_P.0 as u32);
        let _ = RegisterHotKey(hwnd, HK_SHAPE, mods, VK_S.0 as u32);
        let _ = RegisterHotKey(hwnd, HK_THEME, mods, VK_T.0 as u32);
        let _ = RegisterHotKey(hwnd, HK_QUIT, mods, VK_Q.0 as u32);
        let _ = RegisterHotKey(hwnd, HK_PANEL, mods, VK_O.0 as u32);
        let _ = RegisterHotKey(hwnd, HK_FIND, mods, VK_F.0 as u32);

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
        let mut last_pt = pt;
        let mut phys = CursorPhysics::new(pt.x as f32, pt.y as f32);
        let mut renderer = Renderer::new();

        let mut auto_pause_reason: Option<String> = None;
        let mut last_safety_check = Instant::now();
        let mut last = Instant::now();
        let mut last_zorder = Instant::now();
        let mut last_ui_draw = Instant::now();
        let mut ui_dirty = false;
        let mut idle_since = Instant::now();
        let mut running = true;
        let mut msg = MSG::default();

        if ui.visible {
            ui.draw(&cfg, &themes, &customs, auto_pause_reason.as_deref(), 0.016);
        }

        let mut prev_l = false;
        let mut prev_r = false;

        while running {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    running = false;
                } else if msg.message == WM_HOTKEY {
                    match msg.wParam.0 as i32 {
                        HK_PAUSE => {
                            cfg.enabled = !cfg.enabled;
                            persistence::save_settings(&cfg);
                            ui_dirty = true;
                        }
                        HK_SHAPE => {
                            cfg.shape = cfg.shape.next();
                            persistence::save_settings(&cfg);
                            ui_dirty = true;
                        }
                        HK_THEME => {
                            cfg.theme_idx = (cfg.theme_idx + 1) % themes.len();
                            persistence::save_settings(&cfg);
                            ui_dirty = true;
                        }
                        HK_PANEL => {
                            let next_vis = !ui.visible;
                            ui.set_visible(next_vis);
                            if next_vis {
                                ui_dirty = true;
                            }
                        }
                        HK_FIND => {
                            phys.trigger_find();
                            idle_since = Instant::now();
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

            // Re-add System Tray icon if Explorer restarted or finished starting after login
            if TRAY_RECREATE.swap(false, Ordering::Relaxed)
                || (!tray.is_added() && last_tray_retry.elapsed() >= Duration::from_secs(2))
            {
                let _ = tray.ensure_added();
                last_tray_retry = Instant::now();
            }

            // System Tray events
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
                                persistence::save_settings(&cfg);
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

            // Settings UI events
            let (ui_action, hover_dirty) = ui.process_events(&mut cfg, &themes, &customs);
            if hover_dirty {
                ui_dirty = true;
            }
            match ui_action {
                UiAction::Changed => {
                    persistence::save_settings(&cfg);
                    ui_dirty = true;
                }
                UiAction::ReloadAssets => {
                    themes = persistence::load_all_themes();
                    customs = persistence::load_custom_cursors();
                    if cfg.theme_idx >= themes.len() { cfg.theme_idx = 0; }
                    if cfg.custom_cursor_idx >= customs.len() { cfg.custom_cursor_idx = 0; }
                    ui_dirty = true;
                }
                UiAction::Find => {
                    phys.trigger_find();
                    idle_since = Instant::now();
                }
                UiAction::Hide => ui.set_visible(false),
                UiAction::Quit => running = false,
                UiAction::None => {}
            }

            // Check Game / Fullscreen / Exclusion list every 450ms (~0% CPU)
            if last_safety_check.elapsed() >= Duration::from_millis(450) {
                let next_reason = if cfg.enabled {
                    safety::should_auto_pause(&cfg, own_pid)
                } else {
                    None
                };
                if next_reason != auto_pause_reason {
                    auto_pause_reason = next_reason;
                    ui_dirty = true;
                }
                last_safety_check = Instant::now();
            }

            let active = cfg.enabled && auto_pause_reason.is_none();
            let stage_preview = ui.is_stage_preview_active();
            sync_native_visibility(
                hinstance,
                active && cfg.hide_native,
                &mut native_hidden,
                &mut handles,
            );
            let _ = ShowWindow(
                hwnd,
                if active && !stage_preview {
                    SW_SHOWNOACTIVATE
                } else {
                    SW_HIDE
                },
            );

            let ui_elapsed = last_ui_draw.elapsed();
            if ui.visible && (ui_dirty || ui_elapsed >= Duration::from_millis(16)) {
                ui.draw(&cfg, &themes, &customs, auto_pause_reason.as_deref(), ui_elapsed.as_secs_f32());
                ui_dirty = false;
                last_ui_draw = Instant::now();
            }

            let now = Instant::now();
            let dt = (now - last).as_secs_f32().clamp(0.001, 0.033);
            last = now;

            if !active {
                let _ = snap.update(false, cfg.snap_mode, cfg.snap_opacity, &themes[cfg.theme_idx], 0.0, 0.0, dt);
                std::thread::sleep(Duration::from_millis(45));
                continue;
            }

            let _ = GetCursorPos(&mut pt);
            let cur_l = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
            let cur_r = (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16 & 0x8000) != 0;

            let moved = pt.x != last_pt.x || pt.y != last_pt.y;
            let clicked = (cur_l && !prev_l) || (cur_r && !prev_r) || (!cur_l && prev_l) || (!cur_r && prev_r);
            last_pt = pt;

            if moved || clicked {
                idle_since = Instant::now();
            }

            if cur_l && !prev_l {
                phys.trigger_click(false, &cfg);
            } else if !cur_l && prev_l {
                phys.trigger_release(&cfg);
            }
            if cur_r && !prev_r {
                phys.trigger_click(true, &cfg);
            } else if !cur_r && prev_r {
                phys.trigger_release(&cfg);
            }
            prev_l = cur_l;
            prev_r = cur_r;

            let state = detect_cursor_state(&handles);
            phys.update(pt.x as f32, pt.y as f32, state, &cfg, dt);

            let th = &themes[cfg.theme_idx];
            let lens_active = snap.update(
                cfg.smart_snap && !stage_preview,
                cfg.snap_mode,
                cfg.snap_opacity,
                th,
                phys.cur_x,
                phys.cur_y,
                dt,
            );
            let target_dim = if lens_active { 0.25 } else { 1.0 };
            phys.lens_dim += (target_dim - phys.lens_dim) * (1.0 - (-18.0 * dt).exp());

            // True Idle Sleep: skip redraw completely when resting & breathing is OFF (~0.0% CPU!)
            let deep_idle = idle_since.elapsed() > Duration::from_millis(280)
                && !phys.is_animating()
                && !cfg.idle_breath
                && state != CursorState::Wait;

            if !deep_idle && !stage_preview {
                let custom_pm = customs.get(cfg.custom_cursor_idx).map(|c| &c.pixmap);
                renderer.render(&phys, &cfg, state, th, custom_pm);
                std::ptr::copy_nonoverlapping(renderer.bgra_buf.as_ptr(), bits_ptr as *mut u8, renderer.bgra_buf.len());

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
            }

            // ALWAYS keep main cursor strictly above SmartSnap, multi-tab hover popups, taskbars & notifications
            if moved || clicked || last_zorder.elapsed() >= Duration::from_millis(8) {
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

            let sleep_ms = if deep_idle {
                24
            } else if phys.is_animating() || state == CursorState::Wait || moved {
                4
            } else {
                16 // silky 60fps live-wallpaper float & gravity settle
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
        let _ = UnregisterHotKey(hwnd, HK_FIND);
        SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(hbitmap);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
    }
}
