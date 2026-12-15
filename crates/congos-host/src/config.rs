use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use toml::Value;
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

pub const ALL_PANELS: &[(&str, &str)] = &[
    ("music", "Nhạc"),
    ("search", "Tìm kiếm"),
    ("ai", "Trợ lý AI"),
    ("calendar", "Lịch"),
    ("notes", "Ghi chú"),
    ("widgets", "Tiện ích"),
    ("wallpapers", "Hình nền"),
    ("tools", "Công cụ"),
    ("shelf", "Kệ tệp tạm"),
    ("taskmgr", "Trình tác vụ"),
    ("screentime", "Thời gian dùng"),
    ("clipboard", "Bảng nhớ tạm"),
    ("notifications", "Thông báo"),
    ("controls", "Điều khiển"),
];

pub fn default_panels() -> Vec<String> {
    ALL_PANELS.iter().map(|(k, _)| (*k).to_string()).collect()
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
    pub theme: String,
    pub shape: DynamicShape,
    pub glass_alpha: u8,
    pub solid_when_closed: bool,
    pub hide_in_fullscreen: bool,
    pub dodge: String,
    pub idle: String,
    pub collapsed_w: u16,
    pub collapsed_h: u16,
    pub expanded_w: u16,
    pub expanded_h: u16,
    pub radius_collapsed: u16,
    pub radius_expanded: u16,
    pub top_offset: u16,
    pub hover_delay_ms: u16,
    pub collapse_delay_ms: u16,
    pub popup_duration_ms: u16,
    pub popup_volume: bool,
    pub popup_mic: bool,
    pub popup_caps_lock: bool,
    pub popup_brightness: bool,
    pub popup_bluetooth: bool,
    pub popup_notifications: bool,

    // WinRust Dock (PixelPerch taskbar)
    pub winrust_dock: bool,
    pub dock_shape: String,
    pub dock_edge: String,
    pub dock_autohide: bool,
    pub dock_hide: String,
    pub dock_monitors: String,
    pub dock_apps: String,
    pub dock_badges: bool,
    pub dock_search: bool,
    pub dock_mic: bool,
    pub dock_clock: bool,
    pub dock_desktop: bool,
    pub dock_zoom: bool,
    pub dock_speed: String,
    pub dock_height: u16,
    pub dock_icons: u16,
    pub dock_gap: u16,

    // Tabs & Panels
    pub panels: Vec<String>,
    pub search_key: String,
    pub screenshot_key: String,
    pub screenshot_copy: bool,
    pub preview_space: bool,
    pub wallpapers_daily: bool,
    pub weather_units: String,
    pub taskmgr_rows: u16,
    pub taskmgr_sort: String,
    pub music_lyrics: bool,
    pub music_tint: bool,
    pub calendar_notes: bool,
    pub clipboard_enabled: bool,
    pub clipboard_paste_on_click: bool,
    pub clipboard_capture_private: bool,
    pub clipboard_max_items: u16,
    pub notifications_enabled: bool,
}

impl Default for DynamicCfg {
    fn default() -> Self {
        Self {
            enabled: true,
            follow: FollowMode::Primary,
            theme: "congos_glass".into(),
            shape: DynamicShape::Hanging,
            glass_alpha: 0x80,
            solid_when_closed: false,
            hide_in_fullscreen: true,
            dodge: "slim".into(),
            idle: "clock".into(),
            collapsed_w: 200,
            collapsed_h: 34,
            expanded_w: 560,
            expanded_h: 260,
            radius_collapsed: 17,
            radius_expanded: 28,
            top_offset: 8,
            hover_delay_ms: 250,
            collapse_delay_ms: 350,
            popup_duration_ms: 1500,
            popup_volume: true,
            popup_mic: true,
            popup_caps_lock: true,
            popup_brightness: true,
            popup_bluetooth: true,
            popup_notifications: true,
            winrust_dock: true,
            dock_shape: "notch".into(),
            dock_edge: "auto".into(),
            dock_autohide: true,
            dock_hide: "maximized".into(),
            dock_monitors: "all".into(),
            dock_apps: "all".into(),
            dock_badges: true,
            dock_search: true,
            dock_mic: true,
            dock_clock: false,
            dock_desktop: false,
            dock_zoom: true,
            dock_speed: "normal".into(),
            dock_height: 48,
            dock_icons: 100,
            dock_gap: 8,
            panels: default_panels(),
            search_key: "alt+space".into(),
            screenshot_key: "ctrl+printscreen".into(),
            screenshot_copy: true,
            preview_space: true,
            wallpapers_daily: false,
            weather_units: "auto".into(),
            taskmgr_rows: 8,
            taskmgr_sort: "cpu".into(),
            music_lyrics: false,
            music_tint: false,
            calendar_notes: true,
            clipboard_enabled: true,
            clipboard_paste_on_click: true,
            clipboard_capture_private: false,
            clipboard_max_items: 200,
            notifications_enabled: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WacosCfg {
    // Theme & Glass
    pub theme: WacosTheme,
    pub liquid_estilo: String,
    pub vidro_real: bool,
    pub liquid_refracao: u8,
    pub vidro_tinta: u8,
    pub aparencia_auto: bool,
    pub destaque: String,
    pub cor_pastas: i8,
    pub tingir_janelas: bool,
    pub reduzir_transparencia: bool,
    pub reduzir_movimento: bool,
    pub modo_leve: String,
    pub titlebars: bool,
    pub janelas_mac: bool,
    pub barra_mac_propria: bool,
    pub animate_windows: bool,

    // Menu Bar & Control Center
    pub menubar_off: bool,
    pub menubar_autohide: bool,
    pub menubar_bottom: bool,
    pub menubar_all_monitors: bool,
    pub menubar_fullscreen: bool,
    pub menubar_height: String,
    pub menubar_logo: String,
    pub menubar_glass: bool,
    pub menu_glass: bool,
    pub clock_24h: String,
    pub clock_seconds: bool,
    pub menubar_privacy: bool,
    pub menubar_cpu: bool,
    pub menubar_gpu: bool,
    pub menubar_ram: bool,
    pub menubar_disk: bool,
    pub menubar_wifi: bool,
    pub menubar_bluetooth: bool,
    pub menubar_sound: bool,
    pub menubar_spotlight: bool,
    pub menubar_siri: bool,

    // Dock & Desktop & Hot Corners & Shortcuts
    pub dock_size: u16,
    pub dock_magnify: bool,
    pub dock_magnify_size: u16,
    pub dock_position: String,
    pub dock_autohide: String,
    pub dock_color: String,
    pub dock_opacity: u16,
    pub dock_radius: u16,
    pub dock_spacing: u16,
    pub dock_margin: u16,
    pub dock_labels: bool,
    pub dock_indicators: bool,
    pub dock_genie: bool,
    pub dock_bounce: bool,
    pub dock_minimize_to_icon: bool,
    pub dock_launchpad: bool,
    pub dock_finder: bool,
    pub dock_downloads: bool,
    pub stage_manager: bool,
    pub desktop_icons: bool,
    pub desktop_grid: bool,
    pub desktop_stacks: bool,
    pub desktop_icon_size: u16,
    pub click_shows_desktop: String,
    pub corner_tl: String,
    pub corner_tr: String,
    pub corner_bl: String,
    pub corner_br: String,
    pub mac_shortcuts: bool,
    pub mac_switcher: bool,
    pub win_snap: bool,
    pub spotlight_key: String,
}

impl Default for WacosCfg {
    fn default() -> Self {
        Self {
            theme: WacosTheme::Golden,
            liquid_estilo: "nitido".into(),
            vidro_real: true,
            liquid_refracao: 100,
            vidro_tinta: 50,
            aparencia_auto: true,
            destaque: "azul".into(),
            cor_pastas: -1,
            tingir_janelas: false,
            reduzir_transparencia: false,
            reduzir_movimento: false,
            modo_leve: "auto".into(),
            titlebars: false,
            janelas_mac: true,
            barra_mac_propria: false,
            animate_windows: true,
            menubar_off: false,
            menubar_autohide: false,
            menubar_bottom: false,
            menubar_all_monitors: true,
            menubar_fullscreen: false,
            menubar_height: "padrao".into(),
            menubar_logo: "apple".into(),
            menubar_glass: true,
            menu_glass: true,
            clock_24h: "auto".into(),
            clock_seconds: false,
            menubar_privacy: true,
            menubar_cpu: false,
            menubar_gpu: false,
            menubar_ram: false,
            menubar_disk: false,
            menubar_wifi: true,
            menubar_bluetooth: true,
            menubar_sound: true,
            menubar_spotlight: true,
            menubar_siri: true,
            dock_size: 56,
            dock_magnify: true,
            dock_magnify_size: 86,
            dock_position: "baixo".into(),
            dock_autohide: "0".into(),
            dock_color: "auto".into(),
            dock_opacity: 80,
            dock_radius: 22,
            dock_spacing: 6,
            dock_margin: 6,
            dock_labels: true,
            dock_indicators: true,
            dock_genie: true,
            dock_bounce: true,
            dock_minimize_to_icon: true,
            dock_launchpad: true,
            dock_finder: true,
            dock_downloads: true,
            stage_manager: false,
            desktop_icons: true,
            desktop_grid: true,
            desktop_stacks: false,
            desktop_icon_size: 48,
            click_shows_desktop: "1".into(),
            corner_tl: "nada".into(),
            corner_tr: "nada".into(),
            corner_bl: "nada".into(),
            corner_br: "nada".into(),
            mac_shortcuts: true,
            mac_switcher: true,
            win_snap: true,
            spotlight_key: "win".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExplorerCfg {
    pub use_rustyfiles: bool,
    pub theme: String,
    pub backdrop: String,
    pub menu_material: String,
    pub explorer_look: bool,
    pub compact_window: bool,
    pub compact_items: bool,
    pub alternating_rows: bool,
    pub solid_cleartype: bool,
    pub text_percent: u16,
    pub animations: String,
    pub folder_animations: String,
    pub icon_theme: String,
    pub show_toolbar: bool,
    pub show_statusbar: bool,
    pub bookmarks_bar: bool,
    pub renderer: String,
    pub run_in_background: bool,
    pub startup: String,

    // View & Files & Behaviour
    pub default_view: String,
    pub sync_layout: bool,
    pub folders_first: bool,
    pub show_hidden: bool,
    pub show_extensions: bool,
    pub show_system_files: bool,
    pub show_dot_files: bool,
    pub show_thumbnails: bool,
    pub preview_open: bool,
    pub directlook_enabled: bool,
    pub dual_pane_new_tabs: bool,
    pub single_click: String,
    pub delete_to_bin: bool,
    pub confirm_delete: String,
    pub fast_file_ops: bool,
    pub sidebar_compact: bool,
    pub sidebar_tree: bool,
    pub quick_search: bool,
    pub web_search: String,
    pub catch_explorer_windows: bool,
    pub decimal_sizes: bool,
    pub open_folders_in_new_tab: bool,
}

impl Default for ExplorerCfg {
    fn default() -> Self {
        Self {
            use_rustyfiles: true,
            theme: "system".into(),
            backdrop: "mica".into(),
            menu_material: "automatic".into(),
            explorer_look: false,
            compact_window: false,
            compact_items: false,
            alternating_rows: false,
            solid_cleartype: false,
            text_percent: 100,
            animations: "system".into(),
            folder_animations: "off".into(),
            icon_theme: "windows".into(),
            show_toolbar: true,
            show_statusbar: true,
            bookmarks_bar: false,
            renderer: "auto".into(),
            run_in_background: true,
            startup: "continue".into(),
            default_view: "adaptive".into(),
            sync_layout: false,
            folders_first: true,
            show_hidden: false,
            show_extensions: true,
            show_system_files: false,
            show_dot_files: true,
            show_thumbnails: true,
            preview_open: false,
            directlook_enabled: true,
            dual_pane_new_tabs: false,
            single_click: "never".into(),
            delete_to_bin: true,
            confirm_delete: "permanentonly".into(),
            fast_file_ops: true,
            sidebar_compact: false,
            sidebar_tree: false,
            quick_search: true,
            web_search: "google".into(),
            catch_explorer_windows: false,
            decimal_sizes: false,
            open_folders_in_new_tab: false,
        }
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

pub fn wacos_dir() -> Option<PathBuf> {
    known_folder(&FOLDERID_RoamingAppData).map(|r| r.join("Shell"))
}

pub fn rustyfiles_dir() -> Option<PathBuf> {
    known_folder(&FOLDERID_RoamingAppData).map(|r| r.join("rustyfiles"))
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

fn table_at<'a>(root: &'a mut toml::Table, key: &str) -> &'a mut toml::Table {
    if !matches!(root.get(key), Some(Value::Table(_))) {
        root.insert(key.into(), Value::Table(toml::Table::new()));
    }
    match root.get_mut(key) {
        Some(Value::Table(t)) => t,
        _ => unreachable!(),
    }
}

/// Non-destructively updates `<exe_dir>\data\config.toml` for PixelPerch,
/// preserving user feeds, pinned taskbar apps, and muted notifications while
/// ensuring only valid PixelPerch keys are written (`deny_unknown_fields`).
pub fn sync_pixelperch(cfg: &ConGOSConfig, exe_dir: &Path) -> Result<(), String> {
    let path = exe_dir.join("data").join("config.toml");
    let mut root: toml::Table = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| toml::from_str::<toml::Table>(s.trim_start_matches('\u{FEFF}')).ok())
        .unwrap_or_default();

    let d = &cfg.dynamic;
    let panels: Vec<Value> = if d.panels.is_empty() {
        vec![Value::String("music".into())]
    } else {
        d.panels.iter().cloned().map(Value::String).collect()
    };
    root.insert("theme".into(), Value::String(d.theme.clone()));
    root.insert("panels".into(), Value::Array(panels));
    root.insert("panels_version".into(), Value::Integer(1));

    {
        let gen = table_at(&mut root, "general");
        gen.insert("start_with_windows".into(), Value::Boolean(false));
        gen.insert("updates".into(), Value::Boolean(false));
        gen.insert(
            "follow".into(),
            Value::String(match d.follow {
                FollowMode::Primary => "primary",
                FollowMode::Follow => "follow",
            }.into()),
        );
    }

    {
        let isl = table_at(&mut root, "island");
        isl.insert(
            "shape".into(),
            Value::String(match d.shape {
                DynamicShape::Hanging => "hanging",
                DynamicShape::Floating => "floating",
            }.into()),
        );
        isl.insert("collapsed_w".into(), Value::Float(f64::from(d.collapsed_w)));
        isl.insert("collapsed_h".into(), Value::Float(f64::from(d.collapsed_h)));
        isl.insert("expanded_w".into(), Value::Float(f64::from(d.expanded_w)));
        isl.insert("expanded_h".into(), Value::Float(f64::from(d.expanded_h)));
        isl.insert("radius_collapsed".into(), Value::Float(f64::from(d.radius_collapsed)));
        isl.insert("radius_expanded".into(), Value::Float(f64::from(d.radius_expanded)));
        isl.insert("top_offset".into(), Value::Float(f64::from(d.top_offset)));
        isl.insert("hover_delay_ms".into(), Value::Integer(i64::from(d.hover_delay_ms)));
        isl.insert("collapse_delay_ms".into(), Value::Integer(i64::from(d.collapse_delay_ms)));
        isl.insert("hide_in_fullscreen".into(), Value::Boolean(d.hide_in_fullscreen));
        isl.insert("dodge".into(), Value::String(d.dodge.clone()));
        isl.insert("idle".into(), Value::String(d.idle.clone()));
    }

    {
        let pop = table_at(&mut root, "popups");
        pop.insert("volume".into(), Value::Boolean(d.popup_volume));
        pop.insert("mic".into(), Value::Boolean(d.popup_mic));
        pop.insert("caps_lock".into(), Value::Boolean(d.popup_caps_lock));
        pop.insert("brightness".into(), Value::Boolean(d.popup_brightness));
        pop.insert("bluetooth".into(), Value::Boolean(d.popup_bluetooth));
        pop.insert("notifications".into(), Value::Boolean(d.popup_notifications));
        pop.insert("duration_ms".into(), Value::Integer(i64::from(d.popup_duration_ms)));
    }

    {
        // Only run PixelPerch's WinRust dock in WinRust mode; in WacOS mode WacOSShell owns the Dock.
        let dock_enabled = cfg.general.shell_mode == ShellMode::Winrust && d.winrust_dock;
        let tb = table_at(&mut root, "taskbar");
        tb.insert("enabled".into(), Value::Boolean(dock_enabled));
        tb.insert("shape".into(), Value::String(d.dock_shape.clone()));
        tb.insert("edge".into(), Value::String(d.dock_edge.clone()));
        tb.insert("autohide".into(), Value::Boolean(d.dock_autohide));
        tb.insert("hide".into(), Value::String(d.dock_hide.clone()));
        tb.insert("monitors".into(), Value::String(d.dock_monitors.clone()));
        tb.insert("apps".into(), Value::String(d.dock_apps.clone()));
        tb.insert("badges".into(), Value::Boolean(d.dock_badges));
        tb.insert("search".into(), Value::Boolean(d.dock_search));
        tb.insert("mic".into(), Value::Boolean(d.dock_mic));
        tb.insert("clock".into(), Value::Boolean(d.dock_clock));
        tb.insert("desktop".into(), Value::Boolean(d.dock_desktop));
        tb.insert("zoom".into(), Value::Boolean(d.dock_zoom));
        tb.insert("speed".into(), Value::String(d.dock_speed.clone()));
        tb.insert("height".into(), Value::Float(f64::from(d.dock_height)));
        tb.insert("icons".into(), Value::Float(f64::from(d.dock_icons)));
        tb.insert("gap".into(), Value::Float(f64::from(d.dock_gap)));
    }

    {
        let m = table_at(&mut root, "music");
        m.insert("lyrics".into(), Value::Boolean(d.music_lyrics));
        m.insert("tint".into(), Value::Boolean(d.music_tint));
    }
    {
        let cal = table_at(&mut root, "calendar");
        cal.insert("notes".into(), Value::Boolean(d.calendar_notes));
    }
    {
        let clip = table_at(&mut root, "clipboard");
        clip.insert("enabled".into(), Value::Boolean(d.clipboard_enabled));
        clip.insert("paste_on_click".into(), Value::Boolean(d.clipboard_paste_on_click));
        clip.insert("capture_private".into(), Value::Boolean(d.clipboard_capture_private));
        clip.insert("max_items".into(), Value::Integer(i64::from(d.clipboard_max_items)));
    }
    {
        let notif = table_at(&mut root, "notifications");
        notif.insert("enabled".into(), Value::Boolean(d.notifications_enabled));
    }
    {
        let s = table_at(&mut root, "search");
        s.insert("key".into(), Value::String(d.search_key.clone()));
    }
    {
        let sh = table_at(&mut root, "screenshots");
        sh.insert("key".into(), Value::String(d.screenshot_key.clone()));
        sh.insert("copy".into(), Value::Boolean(d.screenshot_copy));
    }
    {
        let pv = table_at(&mut root, "preview");
        pv.insert("enabled".into(), Value::Boolean(d.preview_space));
    }
    {
        let wp = table_at(&mut root, "wallpapers");
        wp.insert("daily".into(), Value::Boolean(d.wallpapers_daily));
    }
    {
        let w = table_at(&mut root, "widgets");
        w.insert("units".into(), Value::String(d.weather_units.clone()));
    }
    {
        let tm = table_at(&mut root, "taskmgr");
        tm.insert("rows".into(), Value::Integer(i64::from(d.taskmgr_rows)));
        tm.insert("sort".into(), Value::String(d.taskmgr_sort.clone()));
    }
    {
        let themes = table_at(&mut root, "themes");
        let glass = table_at(themes, "congos_glass");
        let alpha = if d.solid_when_closed { 0xFF } else { d.glass_alpha };
        glass.insert("backdrop".into(), Value::String("solid".into()));
        glass.insert("tint".into(), Value::String(format!("#1C1C1E{alpha:02X}")));
    }

    let text = toml::to_string_pretty(&root).map_err(|e| e.to_string())?;
    let body = format!("# Managed by ConGOS\n{text}");
    atomic_write(&path, body.as_bytes())
}

fn b01(v: bool) -> String {
    if v { "1".into() } else { "0".into() }
}

/// Non-destructively updates `%APPDATA%\Shell\ajustes.txt` used by WacOSShell
/// while keeping `ilha_dinamica=0` and `atualizacao_auto=0` managed by ConGOS.
pub fn sync_wacos(cfg: &ConGOSConfig) -> Result<(), String> {
    let Some(dir) = wacos_dir() else {
        return Ok(());
    };
    let path = dir.join("ajustes.txt");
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

    let w = &cfg.wacos;
    map.insert("ilha_dinamica".into(), "0".into());
    map.insert("atualizacao_auto".into(), "0".into());
    map.insert("idioma".into(), cfg.general.language.clone());

    // Appearance & Glass
    map.insert("liquid_glass".into(), w.theme.liquid_glass_value().into());
    map.insert("liquid_estilo".into(), w.liquid_estilo.clone());
    map.insert("vidro_real".into(), b01(w.vidro_real));
    map.insert("liquid_refracao".into(), format!("{:.2}", f32::from(w.liquid_refracao.min(100)) / 100.0));
    map.insert("vidro_tinta".into(), format!("{:.2}", f32::from(w.vidro_tinta.min(100)) / 100.0));
    map.insert("aparencia_auto".into(), b01(w.aparencia_auto));
    map.insert("destaque".into(), w.destaque.clone());
    map.insert("cor_pastas".into(), w.cor_pastas.to_string());
    map.insert("tingir_janelas".into(), b01(w.tingir_janelas));
    map.insert("reduzir_transparencia".into(), b01(w.reduzir_transparencia));
    map.insert("reduzir_movimento".into(), b01(w.reduzir_movimento));
    map.insert("modo_leve".into(), w.modo_leve.clone());
    map.insert("janelas_mac".into(), b01(w.janelas_mac));
    map.insert("barra_mac_propria".into(), b01(w.barra_mac_propria));
    map.insert("animar_janelas".into(), b01(w.animate_windows));

    // Menu Bar & Control Center
    map.insert("barra_desligada".into(), b01(w.menubar_off));
    map.insert("barra_ocultar".into(), b01(w.menubar_autohide));
    map.insert("barra_embaixo".into(), b01(w.menubar_bottom));
    map.insert("barra_todos_monitores".into(), b01(w.menubar_all_monitors));
    map.insert("barra_tela_cheia".into(), b01(w.menubar_fullscreen));
    map.insert("barra_altura".into(), w.menubar_height.clone());
    map.insert("logo_barra".into(), w.menubar_logo.clone());
    map.insert("barra_vidro".into(), b01(w.menubar_glass));
    map.insert("menu_vidro".into(), b01(w.menu_glass));
    map.insert("relogio_formato".into(), w.clock_24h.clone());
    map.insert("relogio_segundos".into(), b01(w.clock_seconds));
    map.insert("barra_privacidade".into(), b01(w.menubar_privacy));
    map.insert("barra_cpu".into(), b01(w.menubar_cpu));
    map.insert("barra_gpu".into(), b01(w.menubar_gpu));
    map.insert("barra_memoria".into(), b01(w.menubar_ram));
    map.insert("barra_disco".into(), b01(w.menubar_disk));
    map.insert("barra_wifi".into(), b01(w.menubar_wifi));
    map.insert("barra_bluetooth".into(), b01(w.menubar_bluetooth));
    map.insert("barra_som".into(), b01(w.menubar_sound));
    map.insert("barra_spotlight".into(), b01(w.menubar_spotlight));
    map.insert("barra_siri".into(), b01(w.menubar_siri));

    // Dock, Desktop, Hot Corners, Shortcuts
    map.insert("tamanho".into(), w.dock_size.to_string());
    map.insert("ampliacao".into(), b01(w.dock_magnify));
    map.insert("ampliacao_tamanho".into(), w.dock_magnify_size.to_string());
    map.insert("dock_posicao".into(), w.dock_position.clone());
    map.insert("ocultar".into(), w.dock_autohide.clone());
    map.insert("dock_cor".into(), w.dock_color.clone());
    map.insert("dock_opacidade".into(), w.dock_opacity.to_string());
    map.insert("dock_raio".into(), w.dock_radius.to_string());
    map.insert("dock_espaco".into(), w.dock_spacing.to_string());
    map.insert("dock_margem".into(), w.dock_margin.to_string());
    map.insert("dock_rotulos".into(), b01(w.dock_labels));
    map.insert("indicadores".into(), b01(w.dock_indicators));
    map.insert("genio".into(), b01(w.dock_genie));
    map.insert("animar_abertura".into(), b01(w.dock_bounce));
    map.insert("dock_minimizar_no_icone".into(), b01(w.dock_minimize_to_icon));
    map.insert("dock_launchpad".into(), b01(w.dock_launchpad));
    map.insert("dock_finder".into(), b01(w.dock_finder));
    map.insert("dock_downloads".into(), b01(w.dock_downloads));
    map.insert("organizador".into(), b01(w.stage_manager));
    map.insert("mesa_icones".into(), b01(w.desktop_icons));
    map.insert("mesa_grade".into(), b01(w.desktop_grid));
    map.insert("mesa_pilhas".into(), b01(w.desktop_stacks));
    map.insert("mesa_icone_tamanho".into(), w.desktop_icon_size.to_string());
    map.insert("clique_mostra_mesa".into(), w.click_shows_desktop.clone());
    map.insert("canto_se".into(), w.corner_tl.clone());
    map.insert("canto_sd".into(), w.corner_tr.clone());
    map.insert("canto_ie".into(), w.corner_bl.clone());
    map.insert("canto_id".into(), w.corner_br.clone());
    map.insert("atalhos_mac".into(), b01(w.mac_shortcuts));
    map.insert("seletor_mac".into(), b01(w.mac_switcher));
    map.insert("encaixe_windows".into(), b01(w.win_snap));
    map.insert("atalho_spotlight".into(), w.spotlight_key.clone());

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

/// Non-destructively updates `%APPDATA%\rustyfiles\settings.toml`, preserving
/// session tabs, folder pins, aliases, open rules, and custom keys.
pub fn sync_rustyfiles(cfg: &ConGOSConfig) -> Result<(), String> {
    let Some(dir) = rustyfiles_dir() else {
        return Ok(());
    };
    let path = dir.join("settings.toml");
    let mut root: toml::Table = if path.is_file() {
        let raw = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        toml::from_str::<toml::Table>(raw.trim_start_matches('\u{FEFF}')).map_err(|e| e.to_string())?
    } else {
        toml::Table::new()
    };

    let e = &cfg.explorer;
    root.insert("theme".into(), Value::String(e.theme.clone()));
    root.insert("backdrop".into(), Value::String(e.backdrop.clone()));
    root.insert("menu_material".into(), Value::String(e.menu_material.clone()));
    root.insert("windows_file_explorer_theme".into(), Value::Boolean(e.explorer_look));
    root.insert("compact_window".into(), Value::Boolean(e.compact_window));
    root.insert("compact_items".into(), Value::Boolean(e.compact_items));
    root.insert("alternating_rows".into(), Value::Boolean(e.alternating_rows));
    root.insert("solid_cleartype".into(), Value::Boolean(e.solid_cleartype));
    root.insert("text_percent".into(), Value::Integer(i64::from(e.text_percent)));
    root.insert("animations".into(), Value::String(e.animations.clone()));
    root.insert("folder_animations".into(), Value::String(e.folder_animations.clone()));
    root.insert("icon_theme".into(), Value::String(e.icon_theme.clone()));
    root.insert("show_toolbar".into(), Value::Boolean(e.show_toolbar));
    root.insert("show_statusbar".into(), Value::Boolean(e.show_statusbar));
    root.insert("bookmarks_bar".into(), Value::Boolean(e.bookmarks_bar));
    root.insert("renderer".into(), Value::String(e.renderer.clone()));
    root.insert("run_in_background".into(), Value::Boolean(e.run_in_background));
    root.insert("startup".into(), Value::String(e.startup.clone()));

    root.insert("default_view".into(), Value::String(e.default_view.clone()));
    root.insert("sync_layout".into(), Value::Boolean(e.sync_layout));
    root.insert("folders_first".into(), Value::Boolean(e.folders_first));
    root.insert("show_hidden".into(), Value::Boolean(e.show_hidden));
    root.insert("show_extensions".into(), Value::Boolean(e.show_extensions));
    root.insert("show_system_files".into(), Value::Boolean(e.show_system_files));
    root.insert("show_dot_files".into(), Value::Boolean(e.show_dot_files));
    root.insert("show_thumbnails".into(), Value::Boolean(e.show_thumbnails));
    root.insert("preview_open".into(), Value::Boolean(e.preview_open));
    root.insert("directlook_enabled".into(), Value::Boolean(e.directlook_enabled));
    root.insert("dual_pane_new_tabs".into(), Value::Boolean(e.dual_pane_new_tabs));
    root.insert("single_click".into(), Value::String(e.single_click.clone()));
    root.insert("delete_to_bin".into(), Value::Boolean(e.delete_to_bin));
    root.insert("confirm_delete".into(), Value::String(e.confirm_delete.clone()));
    root.insert("fast_file_ops".into(), Value::Boolean(e.fast_file_ops));
    root.insert("sidebar_compact".into(), Value::Boolean(e.sidebar_compact));
    root.insert("sidebar_tree".into(), Value::Boolean(e.sidebar_tree));
    root.insert("quick_search".into(), Value::Boolean(e.quick_search));
    root.insert("web_search".into(), Value::String(e.web_search.clone()));
    root.insert("catch_explorer_windows".into(), Value::Boolean(e.catch_explorer_windows));
    root.insert("decimal_sizes".into(), Value::Boolean(e.decimal_sizes));
    root.insert("open_folders_in_new_tab".into(), Value::Boolean(e.open_folders_in_new_tab));
    root.insert("adaptive_offered".into(), Value::Boolean(true));
    root.insert("background_offered".into(), Value::Boolean(true));

    let text = toml::to_string_pretty(&root).map_err(|err| err.to_string())?;
    atomic_write(&path, text.as_bytes())
}
