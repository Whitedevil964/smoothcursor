use std::path::Path;
use std::process::Command;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::ProcessStatus::K32GetModuleBaseNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_BINARY, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::System::Threading::{
    OpenProcess, WaitForSingleObject, INFINITE, PROCESS_QUERY_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_VM_READ,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, SystemParametersInfoW,
    SPIF_SENDCHANGE, SPI_SETCURSORS,
};

use crate::config::AppSettings;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Returns lowercase executable name (e.g. "valorant-win64-shipping.exe") for the foreground window.
pub unsafe fn foreground_exe_name() -> Option<(HWND, String)> {
    let hwnd = GetForegroundWindow();
    if hwnd.0.is_null() {
        return None;
    }
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return None;
    }
    let proc = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid).ok()?;
    let mut buf = [0u16; 260];
    let len = K32GetModuleBaseNameW(proc, None, &mut buf);
    let _ = CloseHandle(proc);
    if len == 0 {
        return None;
    }
    let name = String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase();
    Some((hwnd, name))
}

unsafe fn is_window_fullscreen(hwnd: HWND) -> bool {
    let mut wr = RECT::default();
    if GetWindowRect(hwnd, &mut wr).is_err() {
        return false;
    }
    let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
        return false;
    }
    let mr = mi.rcMonitor;
    wr.left <= mr.left && wr.top <= mr.top && wr.right >= mr.right && wr.bottom >= mr.bottom
}

/// Returns true if Smooth Cursor should automatically pause right now (excluded app or fullscreen game).
pub unsafe fn should_auto_pause(cfg: &AppSettings, own_pid: u32) -> Option<String> {
    let (hwnd, exe) = foreground_exe_name()?;
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == own_pid {
        return None;
    }

    // Never auto-pause for Windows desktop/shell/explorer/Smooth shell
    if matches!(
        exe.as_str(),
        "explorer.exe" | "searchhost.exe" | "shellexperiencehost.exe" | "startmenuexperiencehost.exe" | "smooth.exe"
    ) {
        return None;
    }

    // Per-app exclusion list check
    if cfg.excluded_apps.iter().any(|a| exe == *a) {
        return Some(format!("Excluded: {}", exe));
    }

    // Fullscreen game / app check
    if cfg.game_auto_pause && is_window_fullscreen(hwnd) {
        return Some(format!("Fullscreen: {}", exe));
    }

    None
}

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_APPROVED_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const RUN_VALUE_NAME: &str = "SmoothCursor";

fn expected_run_command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\" --minimized", exe.display()))
}

unsafe fn query_run_command() -> Option<String> {
    let subkey = wide(RUN_SUBKEY);
    let val_name = wide(RUN_VALUE_NAME);
    let mut hkey = HKEY::default();
    if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_QUERY_VALUE, &mut hkey)
        .is_err()
    {
        return None;
    }
    let mut val_type = REG_VALUE_TYPE::default();
    let mut byte_len: u32 = 0;
    let first = RegQueryValueExW(
        hkey,
        PCWSTR(val_name.as_ptr()),
        None,
        Some(&mut val_type),
        None,
        Some(&mut byte_len),
    );
    if first.is_err() || val_type != REG_SZ || byte_len < 2 {
        let _ = RegCloseKey(hkey);
        return None;
    }
    let mut buf = vec![0u8; byte_len as usize];
    let second = RegQueryValueExW(
        hkey,
        PCWSTR(val_name.as_ptr()),
        None,
        Some(&mut val_type),
        Some(buf.as_mut_ptr()),
        Some(&mut byte_len),
    );
    let _ = RegCloseKey(hkey);
    if second.is_err() {
        return None;
    }
    let u16_slice: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&ch| ch != 0)
        .collect();
    Some(String::from_utf16_lossy(&u16_slice))
}

/// Returns true if Windows Task Manager -> Startup Apps explicitly disabled SmoothCursor.
pub unsafe fn is_startup_disabled_by_windows() -> bool {
    let subkey = wide(STARTUP_APPROVED_SUBKEY);
    let val_name = wide(RUN_VALUE_NAME);
    let mut hkey = HKEY::default();
    if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_QUERY_VALUE, &mut hkey)
        .is_err()
    {
        return false;
    }
    let mut val_type = REG_VALUE_TYPE::default();
    let mut buf = [0u8; 16];
    let mut byte_len = buf.len() as u32;
    let res = RegQueryValueExW(
        hkey,
        PCWSTR(val_name.as_ptr()),
        None,
        Some(&mut val_type),
        Some(buf.as_mut_ptr()),
        Some(&mut byte_len),
    );
    let _ = RegCloseKey(hkey);
    res.is_ok() && val_type == REG_BINARY && byte_len >= 1 && (buf[0] & 0x01) == 1
}

/// Clears any stale StartupApproved\Run state (Task Manager disabled flag) for SmoothCursor.
unsafe fn clear_startup_approved() {
    let subkey = wide(STARTUP_APPROVED_SUBKEY);
    let val_name = wide(RUN_VALUE_NAME);
    let mut hkey = HKEY::default();
    if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_SET_VALUE, &mut hkey)
        .is_ok()
    {
        let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
        let _ = RegCloseKey(hkey);
    }
}

/// Returns true if the current executable is registered for auto-start and not disabled in Windows.
pub unsafe fn is_auto_start_enabled() -> bool {
    let Some(expected) = expected_run_command() else {
        return false;
    };
    let Some(actual) = query_run_command() else {
        return false;
    };
    actual.eq_ignore_ascii_case(&expected) && !is_startup_disabled_by_windows()
}

/// Syncs Windows auto-start state on app launch:
/// - If config says enabled and Windows Task Manager explicitly disabled it, returns false so UI matches.
/// - If config says enabled and the Run entry is missing or points to a stale path, repairs it.
pub unsafe fn sync_auto_start_on_boot(config_enabled: bool) -> bool {
    if !config_enabled {
        return false;
    }
    if query_run_command().is_some() && is_startup_disabled_by_windows() {
        return false;
    }
    if !is_auto_start_enabled() {
        return set_auto_start(true);
    }
    true
}

/// Sets or removes Windows HKCU Run entry for auto-start (no admin needed!).
/// Launches with `--minimized` so it starts cleanly in the System Tray on Windows sign-in.
pub unsafe fn set_auto_start(enabled: bool) -> bool {
    let subkey = wide(RUN_SUBKEY);
    let val_name = wide(RUN_VALUE_NAME);
    let mut hkey = HKEY::default();
    if RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), &mut hkey).is_err() {
        return false;
    }
    let ok = if enabled {
        let Some(cmd) = expected_run_command() else {
            let _ = RegCloseKey(hkey);
            return false;
        };
        let wcmd = wide(&cmd);
        let bytes = std::slice::from_raw_parts(wcmd.as_ptr() as *const u8, wcmd.len() * 2);
        let wrote = RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_SZ, Some(bytes)).is_ok();
        if wrote {
            clear_startup_approved();
        }
        wrote
    } else {
        let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
        clear_startup_approved();
        true
    };
    let _ = RegCloseKey(hkey);
    ok && (!enabled || query_run_command().is_some())
}

/// Opens the folder containing config.toml and themes/ in File Explorer.
pub fn open_config_folder(path: &Path) {
    let _ = Command::new("explorer.exe").arg(path).spawn();
}

/// Spawns a tiny 0%-CPU sibling watchdog that restores Windows cursors immediately
/// if the main process is ever killed (even via Task Manager End Task or crash!).
pub fn spawn_watchdog() {
    if let Ok(exe) = std::env::current_exe() {
        let pid = std::process::id();
        let _ = Command::new(exe)
            .args(["--watchdog", &pid.to_string()])
            .spawn();
    }
}

/// Watchdog entry point: sleeps silently on parent handle and restores native cursors on exit.
pub fn run_watchdog(parent_pid: u32) {
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, parent_pid) {
            let _ = WaitForSingleObject(handle, INFINITE);
            let _ = CloseHandle(handle);
        }
        let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE);
    }
}
