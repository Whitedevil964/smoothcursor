use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, POINT};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, LoadImageW, SetForegroundWindow,
    TrackPopupMenu, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_RETURNCMD, WM_APP,
};

pub const WM_TRAYICON: u32 = WM_APP + 42;
pub const CMD_OPEN: u32 = 1001;
pub const CMD_TOGGLE: u32 = 1002;
pub const CMD_QUIT: u32 = 1003;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct TrayIcon {
    hinstance: HINSTANCE,
    hwnd: HWND,
    added: bool,
}

impl TrayIcon {
    pub unsafe fn new(hinstance: HINSTANCE, hwnd: HWND) -> Self {
        let mut tray = Self {
            hinstance,
            hwnd,
            added: false,
        };
        tray.ensure_added();
        tray
    }

    pub unsafe fn ensure_added(&mut self) -> bool {
        let icon = LoadImageW(
            self.hinstance,
            PCWSTR(1 as *const u16),
            IMAGE_ICON,
            16,
            16,
            LR_DEFAULTCOLOR,
        )
        .ok()
        .map(|h| HICON(h.0))
        .unwrap_or_default();

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAYICON,
            hIcon: icon,
            ..Default::default()
        };

        let tip = wide("Smooth Cursor (Click to open)");
        let len = tip.len().min(nid.szTip.len());
        nid.szTip[..len].copy_from_slice(&tip[..len]);

        self.added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
        self.added
    }

    pub fn is_added(&self) -> bool {
        self.added
    }

    pub unsafe fn show_menu(&self, is_enabled: bool) -> Option<u32> {
        let menu = CreatePopupMenu().ok()?;
        let lbl_open = wide("Open Control Panel");
        let lbl_toggle = wide(if is_enabled { "Pause (Restore Cursor)" } else { "Resume Smooth Cursor" });
        let lbl_quit = wide("Quit & Restore Cursor");

        let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN as usize, PCWSTR(lbl_open.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE as usize, PCWSTR(lbl_toggle.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT as usize, PCWSTR(lbl_quit.as_ptr()));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(self.hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            self.hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        let id = cmd.0 as u32;
        if id == 0 {
            None
        } else {
            Some(id)
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.added {
            unsafe {
                let nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.hwnd,
                    uID: 1,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
        }
    }
}
