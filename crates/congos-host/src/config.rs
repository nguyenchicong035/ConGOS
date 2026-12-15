use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, FOLDERID_RoamingAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, PostMessageW, RegisterWindowMessageW};
use windows::core::{GUID, w};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ShellMode {
    #[default]
    Winrust,
    Wacos,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FollowMode {
    #[default]
    Primary,
    Follow,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DynamicShape {
    #[default]
    Hanging,
    Floating,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WacosTheme {
    #[default]
    Golden,
    Tahoe,
    Sequoia,
    Leopard,
}

impl WacosTheme {
    pub fn liquid_glass_value(self) -> &'static str {
        match self {
            WacosTheme::Sequoia => "0",
            WacosTheme::Tahoe => "1",
            WacosTheme::Golden => "2",
            WacosTheme::Leopard => "3",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralCfg {
    pub start_with_windows: bool,
    pub auto_update: bool,
    pub shell_mode: ShellMode,
    pub language: String,
}

impl Default for GeneralCfg {
    fn default() -> Self {
        Self {
            start_with_windows: true,
            auto_update: true,
            shell_mode: ShellMode::Winrust,
            language: "vi".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DynamicCfg {
    pub enabled: bool,
    pub follow: FollowMode,
    pub shape: DynamicShape,
    pub glass_alpha: u8,
    pub solid_when_closed: bool,
    pub hide_in_fullscreen: bool,
    pub winrust_dock: bool,
}

impl Default for DynamicCfg {
    fn default() -> Self {
        Self {
            enabled: true,
            follow: FollowMode::Primary,
            shape: DynamicShape::Hanging,
            glass_alpha: 0x80,
            solid_when_closed: false,
            hide_in_fullscreen: true,
            winrust_dock: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WacosCfg {
    pub theme: WacosTheme,
    pub titlebars: bool,
    pub animate_windows: bool,
    pub menubar_bottom: bool,
}

impl Default for WacosCfg {
    fn default() -> Self {
        Self {
            theme: WacosTheme::Golden,
            titlebars: false,
            animate_windows: true,
            menubar_bottom: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExplorerCfg {
    pub use_rustyfiles: bool,
}

impl Default for ExplorerCfg {
    fn default() -> Self {
        Self { use_rustyfiles: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ConGOSConfig {
    pub general: GeneralCfg,
    pub dynamic: DynamicCfg,
    pub wacos: WacosCfg,
    pub explorer: ExplorerCfg,
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

pub fn data_dir() -> PathBuf {
    let base = known_folder(&FOLDERID_LocalAppData).unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("ConGOS");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.toml")
}

pub fn load() -> ConGOSConfig {
    let path = config_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        let cfg = ConGOSConfig::default();
        let _ = save(&cfg);
        return cfg;
    };
    toml::from_str(&text).unwrap_or_default()
}

pub fn save(cfg: &ConGOSConfig) -> Result<(), String> {
    let path = config_path();
    let text = toml::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    atomic_write(&path, text.as_bytes())
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Writes PixelPerch's `data/config.toml` next to `pixelperch.exe` so the Dynamic
/// Island stays primary-screen-locked, uses translucent glass without the
/// HostBackdropBrush black fallback, and disables its own dock/updater.
pub fn sync_pixelperch(cfg: &ConGOSConfig, exe_dir: &Path) -> Result<(), String> {
    let follow = match cfg.dynamic.follow {
        FollowMode::Primary => "primary",
        FollowMode::Follow => "follow",
    };
    let shape = match cfg.dynamic.shape {
        DynamicShape::Hanging => "hanging",
        DynamicShape::Floating => "floating",
    };
    // Only run PixelPerch's WinRust dock in Low-RAM WinRust mode; in WacOS mode
    // WacOSShell owns the Dock.
    let dock_enabled = cfg.general.shell_mode == ShellMode::Winrust && cfg.dynamic.winrust_dock;
    let tint = format!("#1C1C1E{:02X}", cfg.dynamic.glass_alpha);
    let body = format!(
        "# Managed by ConGOS\n\
        theme = \"congos_glass\"\n\n\
        [general]\n\
        start_with_windows = false\n\
        updates = false\n\
        follow = \"{follow}\"\n\n\
        [island]\n\
        shape = \"{shape}\"\n\
        hide_in_fullscreen = {}\n\n\
        [taskbar]\n\
        enabled = {dock_enabled}\n\n\
        [themes.congos_glass]\n\
        backdrop = \"solid\"\n\
        tint = \"{tint}\"\n",
        cfg.dynamic.hide_in_fullscreen
    );
    let path = exe_dir.join("data").join("config.toml");
    atomic_write(&path, body.as_bytes())
}

/// Updates `%APPDATA%\Shell\ajustes.txt` used by WacOSShell while disabling
/// WacOS's C++ Dynamic Island (`ilha_dinamica=0`) so PixelPerch owns the notch.
pub fn sync_wacos(cfg: &ConGOSConfig) -> Result<(), String> {
    let Some(roaming) = known_folder(&FOLDERID_RoamingAppData) else {
        return Ok(());
    };
    let path = roaming.join("Shell").join("ajustes.txt");
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    if let Ok(existing) = std::fs::read_to_string(&path) {
        for line in existing.lines() {
            let line = line.trim_end();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.to_string(), v.to_string());
            }
        }
    }
    map.insert("ilha_dinamica".into(), "0".into());
    map.insert("liquid_glass".into(), cfg.wacos.theme.liquid_glass_value().into());
    map.insert("animar_janelas".into(), if cfg.wacos.animate_windows { "1" } else { "0" }.into());
    map.insert("barra_embaixo".into(), if cfg.wacos.menubar_bottom { "1" } else { "0" }.into());
    map.insert("idioma".into(), cfg.general.language.clone());
    map.insert("atualizacao_auto".into(), "0".into());

    let mut out = String::new();
    for (k, v) in &map {
        out.push_str(k);
        out.push('=');
        out.push_str(v);
        out.push('\n');
    }
    atomic_write(&path, out.as_bytes())?;

    unsafe {
        let msg = RegisterWindowMessageW(w!("ShellAjustesMudaram"));
        if msg != 0 {
            let _ = PostMessageW(Some(HWND_BROADCAST), msg, WPARAM(0), LPARAM(0));
        }
    }
    let _ = HWND(std::ptr::null_mut());
    Ok(())
}
