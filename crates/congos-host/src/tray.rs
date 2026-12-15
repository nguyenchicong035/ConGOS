use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, IDI_APPLICATION, LoadIconW,
    MF_SEPARATOR, MF_STRING, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP,
};
use windows::core::HSTRING;

use crate::config::ShellMode;

pub const WM_APP_TRAY: u32 = WM_APP + 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrayCommand {
    OpenSettings,
    OpenExplorer,
    ToggleShellMode,
    CheckUpdate,
    InstallUpdate,
    Restart,
    Quit,
}

const ID_SETTINGS: u32 = 1;
const ID_EXPLORER: u32 = 2;
const ID_MODE: u32 = 3;
const ID_CHECK_UPDATE: u32 = 4;
const ID_INSTALL_UPDATE: u32 = 5;
const ID_RESTART: u32 = 6;
const ID_QUIT: u32 = 7;

pub struct Tray {
    hwnd: HWND,
}

impl Tray {
    pub fn add(hwnd: HWND) -> Self {
        let tray = Self { hwnd };
        tray.readd();
        tray
    }

    pub fn readd(&self) {
        unsafe {
            let mut nid = self.data();
            nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            nid.uCallbackMessage = WM_APP_TRAY;
            nid.hIcon = LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
            let tip: Vec<u16> = "ConGOS".encode_utf16().collect();
            let n = tip.len().min(nid.szTip.len().saturating_sub(1));
            nid.szTip[..n].copy_from_slice(&tip[..n]);
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            ..Default::default()
        }
    }

    pub fn show_menu(&self, mode: ShellMode, update_ready: bool) -> Option<TrayCommand> {
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            if update_ready {
                let _ = AppendMenuW(menu, MF_STRING, ID_INSTALL_UPDATE as usize, &HSTRING::from("Cài bản cập nhật ConGOS mới"));
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            }
            let _ = AppendMenuW(menu, MF_STRING, ID_SETTINGS as usize, &HSTRING::from("Cài đặt ConGOS"));
            let _ = AppendMenuW(menu, MF_STRING, ID_EXPLORER as usize, &HSTRING::from("Mở File Explorer (ConGOS)"));
            let mode_label = match mode {
                ShellMode::Winrust => "Chuyển sang Giao diện macOS Liquid Glass",
                ShellMode::Wacos => "Chuyển sang WinRust Tiết kiệm RAM",
            };
            let _ = AppendMenuW(menu, MF_STRING, ID_MODE as usize, &HSTRING::from(mode_label));
            let _ = AppendMenuW(menu, MF_STRING, ID_CHECK_UPDATE as usize, &HSTRING::from("Kiểm tra cập nhật (ConGOS)"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, ID_RESTART as usize, &HSTRING::from("Khởi động lại"));
            let _ = AppendMenuW(menu, MF_STRING, ID_QUIT as usize, &HSTRING::from("Thoát ConGOS"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                None,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            match cmd.0 as u32 {
                ID_SETTINGS => Some(TrayCommand::OpenSettings),
                ID_EXPLORER => Some(TrayCommand::OpenExplorer),
                ID_MODE => Some(TrayCommand::ToggleShellMode),
                ID_CHECK_UPDATE => Some(TrayCommand::CheckUpdate),
                ID_INSTALL_UPDATE => Some(TrayCommand::InstallUpdate),
                ID_RESTART => Some(TrayCommand::Restart),
                ID_QUIT => Some(TrayCommand::Quit),
                _ => None,
            }
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
        }
    }
}
