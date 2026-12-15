#![windows_subsystem = "windows"]

use std::io::Cursor;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    IPersistFile,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RegSetKeyValueW};
use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
    ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MessageBoxW, PostMessageW, WM_CLOSE,
};
use windows::core::{GUID, HSTRING, Interface, PCWSTR, w};

const PKG_BYTES: &[u8] = include_bytes!(env!("CONGOS_PKG_ZIP"));
const APPS_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\ConGOS");
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn main() {
    let silent = std::env::args().any(|a| a == "--silent");
    match install() {
        Ok(dir) => {
            if !silent {
                let msg = format!("Đã cài đặt ConGOS vào:\n{}\n\nConGOS đang chạy ở khay hệ thống.", dir.display());
                unsafe {
                    MessageBoxW(None, &HSTRING::from(msg), w!("ConGOS Setup"), MB_OK | MB_ICONINFORMATION);
                }
            }
        }
        Err(e) => {
            if !silent {
                let msg = format!("Cài đặt ConGOS thất bại:\n{e}");
                unsafe {
                    MessageBoxW(None, &HSTRING::from(msg), w!("ConGOS Setup"), MB_OK | MB_ICONERROR);
                }
            }
            std::process::exit(1);
        }
    }
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn install_dir() -> PathBuf {
    known_folder(&FOLDERID_LocalAppData)
        .unwrap_or_else(|| PathBuf::from(r"C:\"))
        .join("Programs")
        .join("ConGOS")
}

fn stop_running() {
    unsafe {
        if let Ok(h) = FindWindowW(w!("ConGOSHostMessage"), None) {
            let _ = PostMessageW(Some(h), WM_CLOSE, Default::default(), Default::default());
            std::thread::sleep(std::time::Duration::from_millis(600));
        }
    }
    for exe in ["congos.exe", "pixelperch.exe", "WacOSShell.exe", "WacOSTitleBars.exe"] {
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", exe])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    std::thread::sleep(std::time::Duration::from_millis(250));
}

fn install() -> Result<PathBuf, String> {
    if PKG_BYTES.is_empty() {
        return Err("Gói cài đặt ConGOS-Package.zip trống (cần build bằng scripts/build-congos.ps1)".into());
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let dir = install_dir();
    stop_running();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let mut archive = zip::ZipArchive::new(Cursor::new(PKG_BYTES)).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name() else { continue };
        let dst = dir.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&dst).map_err(|e| e.to_string())?;
        } else {
            if let Some(p) = dst.parent() {
                std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            let mut out = std::fs::File::create(&dst).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        }
    }

    let _ = create_shortcut(&dir);
    let _ = register_app(&dir, PKG_BYTES.len());

    let host = dir.join("congos.exe");
    Command::new(&host)
        .arg("--settings")
        .current_dir(&dir)
        .spawn()
        .map_err(|e| format!("Không khởi động được congos.exe: {e}"))?;

    Ok(dir)
}

fn create_shortcut(dir: &Path) -> windows::core::Result<()> {
    let Some(programs) = known_folder(&FOLDERID_Programs) else {
        return Ok(());
    };
    let lnk = programs.join("ConGOS.lnk");
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(dir.join("congos.exe").as_path()))?;
        link.SetArguments(w!("--settings"))?;
        link.SetWorkingDirectory(&HSTRING::from(dir))?;
        link.SetDescription(w!("ConGOS - Dynamic Island, macOS Shell & Explorer"))?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(lnk.as_path()), true)
    }
}

fn reg_sz(name: &str, text: &str) -> windows::core::Result<()> {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            APPS_KEY,
            &HSTRING::from(name),
            REG_SZ.0,
            Some(wide.as_ptr().cast()),
            size_of_val(&wide[..]) as u32,
        )
    }
    .ok()
}

fn reg_dword(name: &str, n: u32) -> windows::core::Result<()> {
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            APPS_KEY,
            &HSTRING::from(name),
            REG_DWORD.0,
            Some((&raw const n).cast()),
            4,
        )
    }
    .ok()
}

fn register_app(dir: &Path, size: usize) -> windows::core::Result<()> {
    let exe = dir.join("congos.exe");
    reg_sz("DisplayName", "ConGOS")?;
    reg_sz("DisplayVersion", env!("CARGO_PKG_VERSION"))?;
    reg_sz("Publisher", "CongDev (nguyenchicong035)")?;
    reg_sz("DisplayIcon", &exe.to_string_lossy())?;
    reg_sz("InstallLocation", &dir.to_string_lossy())?;
    reg_sz("URLInfoAbout", "https://github.com/nguyenchicong035/ConGOS")?;
    reg_dword("EstimatedSize", (size / 1024) as u32)?;
    reg_dword("NoModify", 1)?;
    reg_dword("NoRepair", 1)
}
