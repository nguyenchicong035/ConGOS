use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;
use windows::Foundation::Uri;
use windows::Storage::Streams::{DataReader, InputStreamOptions};
use windows::Web::Http::Filters::{
    HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCacheWriteBehavior, HttpCookieUsageBehavior,
};
use windows::Web::Http::{HttpClient, HttpCompletionOption};
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::Security::Cryptography::{
    BCRYPT_ALG_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptHash,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows::core::HSTRING;

use crate::config::data_dir;

pub const REPO_URL: &str = "https://github.com/nguyenchicong035/ConGOS";
const FEED: &str = match option_env!("CONGOS_FEED") {
    Some(f) => f,
    None => "https://github.com/nguyenchicong035/ConGOS/releases/latest/download/",
};
const MAX_PKG_BYTES: u32 = 250 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    Latest,
    Ready { version: String, zip_path: PathBuf },
    Error(String),
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    size: u64,
    sha256: String,
    #[serde(default = "default_asset")]
    asset: String,
}

fn default_asset() -> String {
    "ConGOS-Package.zip".into()
}

pub fn parse_version(s: &str) -> Option<[u32; 3]> {
    let clean = s.trim().trim_start_matches('v');
    let parts: Vec<u32> = clean.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

pub fn current_version() -> [u32; 3] {
    parse_version(env!("CARGO_PKG_VERSION")).unwrap_or([0, 1, 0])
}

fn sha256_hex(data: &[u8]) -> Option<String> {
    let mut out = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_ALG_HANDLE(BCRYPT_SHA256_ALG_HANDLE.0), None, data, &mut out) }
        .is_ok()
        .then(|| out.iter().map(|b| format!("{b:02x}")).collect())
}

fn http_client() -> windows::core::Result<HttpClient> {
    let filter = HttpBaseProtocolFilter::new()?;
    filter.SetAllowUI(false)?;
    filter.SetAutomaticDecompression(false)?;
    filter.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies)?;
    let cache = filter.CacheControl()?;
    cache.SetReadBehavior(HttpCacheReadBehavior::NoCache)?;
    cache.SetWriteBehavior(HttpCacheWriteBehavior::NoCache)?;
    let client = HttpClient::Create(&filter)?;
    client.DefaultRequestHeaders()?.UserAgent()?.TryParseAdd(&HSTRING::from("ConGOS"))?;
    Ok(client)
}

fn get_bytes(client: &HttpClient, url: &str, max: u32) -> Result<Vec<u8>, String> {
    let uri = Uri::CreateUri(&HSTRING::from(url)).map_err(|e| e.to_string())?;
    let resp = client
        .GetWithOptionAsync(&uri, HttpCompletionOption::ResponseHeadersRead)
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|e| e.to_string())?;
    if !resp.IsSuccessStatusCode().unwrap_or(false) {
        return Err(format!("HTTP status error for {url}"));
    }
    let stream = resp
        .Content()
        .map_err(|e| e.to_string())?
        .ReadAsInputStreamAsync()
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|e| e.to_string())?;
    let reader = DataReader::CreateDataReader(&stream).map_err(|e| e.to_string())?;
    reader.SetInputStreamOptions(InputStreamOptions::Partial).map_err(|e| e.to_string())?;

    let mut out = Vec::new();
    loop {
        let n = reader.LoadAsync(64 * 1024).map_err(|e| e.to_string())?.join().map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        let mut chunk = vec![0u8; n as usize];
        reader.ReadBytes(&mut chunk).map_err(|e| e.to_string())?;
        out.extend_from_slice(&chunk);
        if out.len() > max as usize {
            return Err("Package exceeds size limit".into());
        }
    }
    Ok(out)
}

pub fn check_blocking() -> UpdateState {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let Ok(client) = http_client() else {
        return UpdateState::Error("HTTP init failed".into());
    };
    let Ok(raw) = get_bytes(&client, &format!("{FEED}update.json"), 256 * 1024) else {
        return UpdateState::Error("Không kết nối được release của ConGOS".into());
    };
    let Ok(m) = serde_json::from_slice::<Manifest>(&raw) else {
        return UpdateState::Error("update.json không hợp lệ".into());
    };
    let Some(remote) = parse_version(&m.version) else {
        return UpdateState::Error("Phiên bản không hợp lệ".into());
    };
    if remote <= current_version() {
        return UpdateState::Latest;
    }
    let zip_url = format!("{FEED}{}", m.asset);
    let Ok(pkg) = get_bytes(&client, &zip_url, MAX_PKG_BYTES) else {
        return UpdateState::Error("Tải gói cập nhật thất bại".into());
    };
    if pkg.len() as u64 != m.size || sha256_hex(&pkg).as_deref() != Some(m.sha256.trim().to_ascii_lowercase().as_str()) {
        return UpdateState::Error("SHA-256 gói cập nhật không khớp".into());
    }
    let dir = data_dir().join("update");
    if std::fs::create_dir_all(&dir).is_err() {
        return UpdateState::Error("Không tạo được thư mục update".into());
    }
    let zip_path = dir.join(&m.asset);
    if std::fs::write(&zip_path, &pkg).is_err() {
        return UpdateState::Error("Không ghi được file cập nhật".into());
    }
    UpdateState::Ready { version: m.version, zip_path }
}

pub fn apply_staged_update(zip_path: &Path) -> Result<(), String> {
    let staging = data_dir().join("staging");
    if staging.exists() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let bytes = std::fs::read(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name().map(Path::to_path_buf) else { continue };
        let dst = staging.join(rel);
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
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let target_dir = exe.parent().ok_or("No install dir")?;
    let helper = staging.join("congos-updater.exe");
    let new_host = staging.join("congos.exe");
    let src_host = if new_host.is_file() { &new_host } else { &exe };
    std::fs::copy(src_host, &helper).map_err(|e| e.to_string())?;

    let pid = std::process::id().to_string();
    Command::new(helper)
        .args([
            "--apply-update",
            &staging.to_string_lossy(),
            &target_dir.to_string_lossy(),
            &pid,
        ])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn run_apply_update(staging: &Path, target_dir: &Path, pid: u32) -> i32 {
    unsafe {
        if let Ok(proc_h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let _ = WaitForSingleObject(proc_h, 15_000) == WAIT_OBJECT_0;
            let _ = CloseHandle(proc_h);
        }
    }
    if copy_dir_recursive(staging, target_dir).is_err() {
        return 1;
    }
    let host = target_dir.join("congos.exe");
    let _ = Command::new(host).spawn();
    0
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == "congos-updater.exe" {
            continue;
        }
        let s = entry.path();
        let d = dst.join(name);
        if s.is_dir() {
            copy_dir_recursive(&s, &d)?;
        } else {
            for _ in 0..20 {
                if std::fs::copy(&s, &d).is_ok() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
        }
    }
    Ok(())
}
