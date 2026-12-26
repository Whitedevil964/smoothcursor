use std::path::Path;
use std::process::Command;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::ProcessStatus::K32GetModuleBaseNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
    REG_SZ,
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

/// Sets or removes Windows HKCU Run entry for auto-start (no admin needed!).
pub unsafe fn set_auto_start(enabled: bool) -> bool {
    let subkey = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let val_name = wide("SmoothCursor");
    let mut hkey = HKEY::default();
    if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_SET_VALUE, &mut hkey).is_err() {
        return false;
    }
    let ok = if enabled {
        let Ok(exe) = std::env::current_exe() else {
            let _ = RegCloseKey(hkey);
            return false;
        };
        let cmd = format!("\"{}\"", exe.display());
        let wcmd = wide(&cmd);
        let bytes = std::slice::from_raw_parts(wcmd.as_ptr() as *const u8, wcmd.len() * 2);
        RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_SZ, Some(bytes)).is_ok()
    } else {
        let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
        true
    };
    let _ = RegCloseKey(hkey);
    ok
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
