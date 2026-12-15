use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;

use windows::Foundation::Numerics::{Matrix3x2, Vector2};
use windows::Foundation::Size;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionDrawingSurface, CompositionGraphicsDevice, CompositionStretch, Compositor, SpriteVisual,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_ROUNDED_RECT, D2D1CreateFactory, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory,
    IDWriteTextFormat, DWRITE_TEXT_METRICS,
};
use windows::Win32::Graphics::Dwm::{
    DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, DXGI_GPU_PREFERENCE_MINIMUM_POWER, IDXGIAdapter1,
    IDXGIDevice, IDXGIFactory6,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::{
    ICompositionDrawingSurfaceInterop, ICompositorDesktopInterop, ICompositorInterop,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetClientRect, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IsIconic, LoadCursorW,
    MINMAXINFO, PostMessageW, RegisterClassExW, SW_RESTORE, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_ACTIVATE,
    WM_APP, WM_CLOSE, WM_DPICHANGED, WM_GETMINMAXINFO, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_NCDESTROY, WM_SIZE, WNDCLASSEXW, WS_EX_NOREDIRECTIONBITMAP, WS_OVERLAPPEDWINDOW,
};
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, Result, w};

use crate::config::{self, ALL_PANELS, ConGOSConfig};
use crate::settings_pages::{
    self, ActionId, ChoiceKey, Control, DYN_THEMES, NAV, Row, SliderKey, ToggleKey,
};
use crate::updater::{REPO_URL, UpdateState};

pub const WM_APP_SYNC: u32 = WM_APP + 30;
pub const WM_APP_CHECK_UPDATE: u32 = WM_APP + 31;
pub const WM_APP_INSTALL_UPDATE: u32 = WM_APP + 32;
pub const WM_APP_OPEN_EXPLORER: u32 = WM_APP + 33;
pub const WM_APP_RESTART_MODULES: u32 = WM_APP + 34;

const CLASS: PCWSTR = w!("ConGOSSettings");
const START_W: f32 = 1040.0;
const START_H: f32 = 690.0;
const MIN_W: f32 = 780.0;
const MIN_H: f32 = 520.0;
const SIDEBAR_W: f32 = 248.0;
const SIDEBAR_TOP: f32 = 78.0;
const CONTENT_TOP: f32 = 78.0;
const PAD: f32 = 26.0;
const ROW_GAP: f32 = 8.0;
const WHEEL_STEP: f32 = 56.0;

thread_local! {
    static OPEN: Cell<isize> = const { Cell::new(0) };
}

#[derive(Clone)]
pub struct RenderDev {
    pub dwrite: IDWriteFactory,
    pub compositor: Compositor,
    pub graphics: CompositionGraphicsDevice,
    pub _d3d: windows::Win32::Graphics::Direct3D11::ID3D11Device,
    pub _d2d: ID2D1Device,
}

impl RenderDev {
    pub fn new() -> Result<Self> {
        use windows::Win32::Graphics::Direct3D::{
            D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
        };
        use windows::Win32::Graphics::Direct3D11::{
            D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
        };
        unsafe {
            let d3d = (|| -> Result<ID3D11Device> {
            let factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
            let adapter: IDXGIAdapter1 = factory.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_MINIMUM_POWER)?;
            let levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_0];
            let mut d3d = None;
            D3D11CreateDevice(
                &adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d),
                None,
                None,
            )?;
            d3d.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
            })().or_else(|e| -> Result<ID3D11Device> {
                use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
                use windows::Win32::Graphics::Dxgi::IDXGIAdapter;
                crate::startup_log(&format!("GPU failed: {e:?}. Trying WARP"));
                let mut software = None;
                D3D11CreateDevice(None::<&IDXGIAdapter>, D3D_DRIVER_TYPE_WARP,
                    Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None,
                    D3D11_SDK_VERSION, Some(&mut software), None, None)?;
                software.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
            })?;
            let d2d_factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dxgi: IDXGIDevice = d3d.cast()?;
            let d2d = d2d_factory.CreateDevice(&dxgi)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let compositor = Compositor::new()?;
            let interop: ICompositorInterop = compositor.cast()?;
            let graphics = interop.CreateGraphicsDevice(&d2d)?;
            Ok(Self { dwrite, compositor, graphics, _d3d: d3d, _d2d: d2d })
        }
    }

    fn surface(&self, w: f32, h: f32) -> Result<CompositionDrawingSurface> {
        self.graphics.CreateDrawingSurface(
            Size { Width: w.max(1.0), Height: h.max(1.0) },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )
    }
}

#[derive(Clone, Copy)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rect {
    fn has(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum FontFam {
    Text,
    Mono,
    Icon,
}

#[derive(Default)]
struct TextCache {
    formats: RefCell<HashMap<(u32, u16, FontFam, u8), IDWriteTextFormat>>,
}

impl TextCache {
    fn get(&self, dw: &IDWriteFactory, size: f32, weight: u16, fam: FontFam, align: u8) -> Option<IDWriteTextFormat> {
        let key = ((size * 10.0) as u32, weight, fam, align);
        if let Some(f) = self.formats.borrow().get(&key) {
            return Some(f.clone());
        }
        let family = match fam {
            FontFam::Text => w!("Segoe UI Variable Text"),
            FontFam::Mono => w!("Consolas"),
            FontFam::Icon => w!("Segoe Fluent Icons"),
        };
        unsafe {
            let f = dw
                .CreateTextFormat(
                    family,
                    None,
                    DWRITE_FONT_WEIGHT(weight as i32),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("vi-vn"),
                )
                .ok()?;
            let _ = f.SetTextAlignment(match align {
                1 => DWRITE_TEXT_ALIGNMENT_CENTER,
                2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_LEADING,
            });
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if let Ok(sign) = dw.CreateEllipsisTrimmingSign(&f) {
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                };
                let _ = f.SetTrimming(&trim, &sign);
            }
            self.formats.borrow_mut().insert(key, f.clone());
            Some(f)
        }
    }

    fn text_width(&self, dw: &IDWriteFactory, s: &str, size: f32, weight: u16) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let Some(f) = self.get(dw, size, weight, FontFam::Text, 0) else {
            return s.chars().count() as f32 * size * 0.55;
        };
        let wide: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let Ok(layout) = dw.CreateTextLayout(&wide, &f, 1000.0, size * 2.0) else {
                return s.chars().count() as f32 * size * 0.55;
            };
            let mut m = DWRITE_TEXT_METRICS::default();
            match layout.GetMetrics(&mut m) {
                Ok(()) => m.widthIncludingTrailingWhitespace,
                Err(_) => s.chars().count() as f32 * size * 0.55,
            }
        }
    }
}

#[derive(Clone)]
enum HitAction {
    Nav(usize),
    Toggle(ToggleKey),
    Choice(ChoiceKey, &'static str),
    Slider { key: SliderKey, min: f32, max: f32, step: f32, track: Rect },
    SetDynTheme(&'static str),
    TogglePanel(&'static str),
    Action(ActionId),
}

struct DragSlider {
    key: SliderKey,
    min: f32,
    max: f32,
    step: f32,
    track: Rect,
}

struct SettingsWin {
    hwnd: HWND,
    host_hwnd: HWND,
    dev: RenderDev,
    _target: DesktopWindowTarget,
    content: SpriteVisual,
    surface: CompositionDrawingSurface,
    text: TextCache,
    nav_idx: usize,
    nav_scroll: f32,
    scroll: f32,
    cursor_x: f32,
    drag: Option<DragSlider>,
    cfg: ConGOSConfig,
    update: UpdateState,
    hits: Vec<(Rect, HitAction)>,
    scale: f32,
    size: (f32, f32),
}

pub fn open(dev: &RenderDev, host_hwnd: HWND, cfg: ConGOSConfig, update: UpdateState) {
    let cur = OPEN.with(|o| o.get());
    if cur != 0 {
        let h = HWND(cur as *mut _);
        unsafe {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            raise(h);
        }
        if let Some(w) = state(h) {
            w.cfg = cfg;
            w.update = update;
            w.redraw();
        }
        return;
    }
    if let Err(e) = create(dev, host_hwnd, cfg, update) {
        crate::startup_error("Mở cửa sổ cài đặt", &e);
    }
}

pub fn refresh_update(update: UpdateState) {
    let cur = OPEN.with(|o| o.get());
    if cur != 0 {
        if let Some(w) = state(HWND(cur as *mut _)) {
            w.update = update;
            w.redraw();
        }
    }
}

fn create(dev: &RenderDev, host_hwnd: HWND, cfg: ConGOSConfig, update: UpdateState) -> Result<()> {
    unsafe {
        let inst = GetModuleHandleW(None)?;
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: inst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP,
            CLASS,
            w!("ConGOS - Trung tâm Cài đặt Thống nhất"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            START_W as i32,
            START_H as i32,
            None,
            None,
            Some(inst.into()),
            None,
        )?;
        let scale = GetDpiForWindow(hwnd) as f32 / 96.0;
        let _ = SetWindowPos(hwnd, None, 0, 0, (START_W * scale) as i32, (START_H * scale) as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOMOVE);
        apply_acrylic(hwnd);

        let c = &dev.compositor;
        let interop: ICompositorDesktopInterop = c.cast()?;
        let target = interop.CreateDesktopWindowTarget(hwnd, false)?;
        let root = c.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2 { x: 1.0, y: 1.0 })?;
        target.SetRoot(&root)?;
        let content = c.CreateSpriteVisual()?;
        root.Children()?.InsertAtTop(&content)?;
        let surface = dev.surface(1.0, 1.0)?;

        let win = SettingsWin {
            hwnd,
            host_hwnd,
            dev: dev.clone(),
            _target: target,
            content,
            surface,
            text: TextCache::default(),
            nav_idx: 0,
            nav_scroll: 0.0,
            scroll: 0.0,
            cursor_x: SIDEBAR_W + 20.0,
            drag: None,
            cfg,
            update,
            hits: Vec::new(),
            scale,
            size: (START_W, START_H),
        };
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(Box::new(win)) as isize);
        OPEN.with(|o| o.set(hwnd.0 as isize));
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        raise(hwnd);
        if let Some(w) = state(hwnd) {
            w.layout();
        }
    }
    Ok(())
}

fn apply_acrylic(hwnd: HWND) {
    unsafe {
        let dark = BOOL(1);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&dark as *const BOOL).cast(), size_of::<BOOL>() as u32);
        let kind = DWMSBT_TRANSIENTWINDOW;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &kind as *const _ as *const _, size_of_val(&kind) as u32);
        let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &m);
    }
}

fn raise(h: HWND) {
    unsafe {
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        let _ = SetForegroundWindow(h);
    }
}

fn state(hwnd: HWND) -> Option<&'static mut SettingsWin> {
    let p = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut SettingsWin;
    unsafe { p.as_mut() }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCDESTROY {
        let p = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) } as *mut SettingsWin;
        if !p.is_null() {
            drop(unsafe { Box::from_raw(p) });
        }
        OPEN.with(|o| o.set(0));
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    if msg == WM_GETMINMAXINFO {
        let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
        let info = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
        info.ptMinTrackSize.x = (MIN_W * scale) as i32;
        info.ptMinTrackSize.y = (MIN_H * scale) as i32;
        return LRESULT(0);
    }
    match state(hwnd) {
        Some(w) => w.handle(msg, wparam, lparam).unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }),
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

impl SettingsWin {
    fn dip(&self, lparam: LPARAM) -> (f32, f32) {
        let x = (lparam.0 & 0xFFFF) as i16 as f32 / self.scale;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / self.scale;
        (x, y)
    }

    fn handle(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_SIZE => self.layout(),
            WM_DPICHANGED => {
                self.scale = (wparam.0 & 0xFFFF) as f32 / 96.0;
                let r = unsafe { &*(lparam.0 as *const RECT) };
                unsafe {
                    let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                self.layout();
            }
            WM_ACTIVATE => {
                if self.drag.is_none() {
                    self.cfg = config::load();
                    self.redraw();
                }
                return None;
            }
            WM_LBUTTONDOWN => {
                let (x, y) = self.dip(lparam);
                self.cursor_x = x;
                self.on_down(x, y);
            }
            WM_MOUSEMOVE => {
                let (x, _) = self.dip(lparam);
                self.cursor_x = x;
                if self.drag.is_some() {
                    self.on_drag(x);
                }
            }
            WM_LBUTTONUP if self.drag.is_some() => self.on_drag_end(),
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32;
                if self.cursor_x < SIDEBAR_W {
                    self.nav_scroll -= delta / 120.0 * WHEEL_STEP;
                } else {
                    self.scroll -= delta / 120.0 * WHEEL_STEP;
                }
                self.redraw();
            }
            WM_CLOSE => unsafe {
                let _ = DestroyWindow(self.hwnd);
            },
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn layout(&mut self) {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        let pw = (r.right - r.left).max(1) as f32;
        let ph = (r.bottom - r.top).max(1) as f32;
        self.size = (pw / self.scale, ph / self.scale);
        if let Ok(s) = self.dev.surface(pw, ph) {
            self.surface = s;
            if let Ok(b) = self.dev.compositor.CreateSurfaceBrushWithSurface(&self.surface) {
                let _ = b.SetStretch(CompositionStretch::None);
                let _ = self.content.SetBrush(&b);
                let _ = self.content.SetSize(Vector2 { x: pw, y: ph });
            }
        }
        self.redraw();
    }

    fn save_and_sync(&self) {
        let _ = config::save(&self.cfg);
        unsafe {
            let _ = PostMessageW(Some(self.host_hwnd), WM_APP_SYNC, WPARAM(0), LPARAM(0));
        }
    }

    fn on_down(&mut self, x: f32, y: f32) {
        let Some((_, action)) = self.hits.iter().rev().find(|(r, _)| r.has(x, y)).cloned() else {
            return;
        };
        let mut changed = false;
        match action {
            HitAction::Nav(i) => {
                self.nav_idx = i.min(NAV.len().saturating_sub(1));
                self.scroll = 0.0;
            }
            HitAction::Toggle(k) => {
                settings_pages::toggle_key(&mut self.cfg, k);
                changed = true;
            }
            HitAction::Choice(k, v) => {
                settings_pages::set_choice(&mut self.cfg, k, v);
                changed = true;
            }
            HitAction::Slider { key, min, max, step, track } => {
                unsafe {
                    let _ = SetCapture(self.hwnd);
                }
                self.drag = Some(DragSlider { key, min, max, step, track });
                self.on_drag(x);
                return;
            }
            HitAction::SetDynTheme(name) => {
                self.cfg.dynamic.theme = name.to_string();
                changed = true;
            }
            HitAction::TogglePanel(name) => {
                settings_pages::toggle_panel(&mut self.cfg, name);
                changed = true;
            }
            HitAction::Action(act) => match act {
                ActionId::CheckOrInstallUpdate => unsafe {
                    let msg = if matches!(self.update, UpdateState::Ready { .. }) {
                        WM_APP_INSTALL_UPDATE
                    } else {
                        WM_APP_CHECK_UPDATE
                    };
                    let _ = PostMessageW(Some(self.host_hwnd), msg, WPARAM(0), LPARAM(0));
                },
                ActionId::OpenExplorer => unsafe {
                    let _ = PostMessageW(Some(self.host_hwnd), WM_APP_OPEN_EXPLORER, WPARAM(0), LPARAM(0));
                },
                ActionId::RestartModules => unsafe {
                    let _ = PostMessageW(Some(self.host_hwnd), WM_APP_RESTART_MODULES, WPARAM(0), LPARAM(0));
                },
                ActionId::OpenConGOSDir => shell_open(&config::data_dir().to_string_lossy()),
                ActionId::OpenPixelPerchDir => {
                    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("data"))) {
                        let _ = std::fs::create_dir_all(&dir);
                        shell_open(&dir.to_string_lossy());
                    }
                }
                ActionId::OpenWacosDir => open_opt_dir(config::wacos_dir()),
                ActionId::OpenRustyfilesDir => open_opt_dir(config::rustyfiles_dir()),
                ActionId::ResetDefaults => {
                    self.cfg = ConGOSConfig::default();
                    self.scroll = 0.0;
                    changed = true;
                }
            },
        }
        if changed {
            self.save_and_sync();
        }
        self.redraw();
    }

    fn on_drag(&mut self, x: f32) {
        let Some(ref d) = self.drag else { return };
        let frac = ((x - d.track.x) / d.track.w.max(1.0)).clamp(0.0, 1.0);
        let v = (((frac * (d.max - d.min)) / d.step).round() * d.step + d.min).clamp(d.min, d.max);
        settings_pages::set_slider(&mut self.cfg, d.key, v);
        self.redraw();
    }

    fn on_drag_end(&mut self) {
        unsafe {
            let _ = ReleaseCapture();
        }
        if self.drag.take().is_some() {
            self.save_and_sync();
            self.redraw();
        }
    }

    fn row_height(&self, row: &Row, cw: f32) -> f32 {
        match &row.control {
            Control::Section(_) => 34.0,
            Control::Toggle(_) => if row.desc.is_empty() { 54.0 } else { 64.0 },
            Control::Slider { .. } => if row.desc.is_empty() { 58.0 } else { 66.0 },
            Control::Choice(_, opts) => {
                let chip_widths: Vec<f32> = opts
                    .iter()
                    .map(|(_, l)| (self.text.text_width(&self.dev.dwrite, l, 11.5, 600) + 22.0).max(56.0))
                    .collect();
                let sum: f32 = chip_widths.iter().sum::<f32>() + (opts.len().saturating_sub(1) as f32) * 6.0;
                if opts.len() <= 3 && sum <= cw * 0.50 {
                    64.0
                } else {
                    let wrap_rows = count_wrap_rows(&chip_widths, cw - 28.0, 6.0);
                    let header_h = if row.desc.is_empty() { 42.0 } else { 58.0 };
                    header_h + wrap_rows as f32 * 34.0 + 8.0
                }
            }
            Control::DynPreviewAndThemes => {
                let in_row = ((cw - 28.0 + 10.0) / 118.0).floor().max(1.0) as usize;
                let theme_rows = DYN_THEMES.len().div_ceil(in_row);
                132.0 + 48.0 + theme_rows as f32 * 70.0
            }
            Control::DynPanels => {
                let panel_rows = ALL_PANELS.len().div_ceil(2);
                46.0 + panel_rows as f32 * 40.0 + 10.0
            }
            Control::UpdateCard => 72.0,
            Control::Action { .. } => 64.0,
        }
    }

    fn redraw(&mut self) {
        let mut hits = Vec::new();
        let (w, h) = self.size;
        let nav_idx = self.nav_idx.min(NAV.len().saturating_sub(1));
        let page = &NAV[nav_idx];
        let rows = settings_pages::build_rows(page.id);
        let cw = (w - SIDEBAR_W - PAD * 2.0).max(320.0);

        let nav_total = NAV.iter().map(|n| if n.group.is_some() { 26.0 + 38.0 } else { 38.0 }).sum::<f32>() + 18.0;
        let max_nav_scroll = (nav_total - (h - SIDEBAR_TOP)).max(0.0);
        self.nav_scroll = self.nav_scroll.clamp(0.0, max_nav_scroll);

        let total_h: f32 = rows.iter().map(|r| self.row_height(r, cw) + ROW_GAP).sum::<f32>() + 24.0;
        let view_h = (h - CONTENT_TOP).max(1.0);
        let max_scroll = (total_h - view_h).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max_scroll);

        let scale = self.scale;
        let dw = &self.dev.dwrite;

        unsafe {
            let Ok(interop) = self.surface.cast::<ICompositionDrawingSurfaceInterop>() else { return };
            let mut off = POINT::default();
            let Ok(ctx) = interop.BeginDraw::<ID2D1DeviceContext>(None, &mut off) else { return };
            ctx.SetDpi(96.0, 96.0);
            ctx.SetTransform(&Matrix3x2 { m11: scale, m12: 0.0, m21: 0.0, m22: scale, m31: off.x as f32, m32: off.y as f32 });
            ctx.Clear(Some(&D2D1_COLOR_F { r: 0.06, g: 0.06, b: 0.085, a: 0.78 }));
            let Ok(brush) = ctx.CreateSolidColorBrush(&rgba(0xFF, 0xFF, 0xFF, 0xFF), None) else {
                let _ = interop.EndDraw();
                return;
            };

            fill_rr(&ctx, &brush, Rect { x: 0.0, y: 0.0, w: SIDEBAR_W, h }, 0.0, rgba(0x10, 0x11, 0x16, 0xA8));
            fill_rr(&ctx, &brush, Rect { x: SIDEBAR_W - 1.0, y: 0.0, w: 1.0, h }, 0.0, rgba(0xFF, 0xFF, 0xFF, 0x14));
            fill_rr(&ctx, &brush, Rect { x: 20.0, y: 27.0, w: 34.0, h: 14.0 }, 7.0, rgba(0x04, 0x04, 0x06, 0xFF));
            fill_rr(&ctx, &brush, Rect { x: 43.0, y: 31.0, w: 6.0, h: 6.0 }, 3.0, rgba(0x2B, 0xE4, 0xEA, 0xFF));
            draw_txt(&ctx, dw, &self.text, &brush, "ConGOS", Rect { x: 64.0, y: 18.0, w: 165.0, h: 24.0 }, 18.0, 700, FontFam::Text, 0, rgba(0xFF, 0xFF, 0xFF, 0xFF));
            draw_txt(&ctx, dw, &self.text, &brush, concat!("v", env!("CARGO_PKG_VERSION"), " • CongDev"), Rect { x: 64.0, y: 42.0, w: 165.0, h: 16.0 }, 11.0, 400, FontFam::Text, 0, rgba(0x98, 0xA0, 0xB0, 0xFF));

            let nav_clip = Rect { x: 0.0, y: SIDEBAR_TOP, w: SIDEBAR_W - 1.0, h: h - SIDEBAR_TOP };
            ctx.PushAxisAlignedClip(&d2d_rect(nav_clip), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            let mut ny = SIDEBAR_TOP - self.nav_scroll;
            for (i, entry) in NAV.iter().enumerate() {
                if let Some(grp) = entry.group {
                    draw_txt(&ctx, dw, &self.text, &brush, grp, Rect { x: 20.0, y: ny + 4.0, w: SIDEBAR_W - 32.0, h: 18.0 }, 10.5, 700, FontFam::Text, 0, rgba(0x7E, 0x86, 0x98, 0xFF));
                    ny += 26.0;
                }
                let item = Rect { x: 12.0, y: ny, w: SIDEBAR_W - 24.0, h: 34.0 };
                let active = i == nav_idx;
                if active {
                    fill_rr(&ctx, &brush, item, 8.0, rgba(0x2B, 0xE4, 0xEA, 0x26));
                    fill_rr(&ctx, &brush, Rect { x: item.x, y: item.y + 8.0, w: 3.0, h: 18.0 }, 1.5, rgba(0x2B, 0xE4, 0xEA, 0xFF));
                }
                let mut ibuf = [0u8; 4];
                let istr = entry.icon.encode_utf8(&mut ibuf);
                draw_txt(&ctx, dw, &self.text, &brush, istr, Rect { x: item.x + 8.0, y: item.y, w: 24.0, h: item.h }, 13.0, 400, FontFam::Icon, 1, if active { rgba(0x2B, 0xE4, 0xEA, 0xFF) } else { rgba(0xA4, 0xAC, 0xBC, 0xFF) });
                draw_txt(&ctx, dw, &self.text, &brush, entry.title, Rect { x: item.x + 36.0, y: item.y, w: item.w - 42.0, h: item.h }, 13.0, if active { 600 } else { 400 }, FontFam::Text, 0, if active { rgba(0xFF, 0xFF, 0xFF, 0xFF) } else { rgba(0xD2, 0xD6, 0xE0, 0xFF) });
                if item.y + item.h > nav_clip.y && item.y < nav_clip.y + nav_clip.h {
                    hits.push((item, HitAction::Nav(i)));
                }
                ny += 38.0;
            }
            ctx.PopAxisAlignedClip();

            let cx = SIDEBAR_W + PAD;
            draw_txt(&ctx, dw, &self.text, &brush, page.title, Rect { x: cx, y: 16.0, w: cw, h: 28.0 }, 22.0, 700, FontFam::Text, 0, rgba(0xFF, 0xFF, 0xFF, 0xFF));
            draw_txt(&ctx, dw, &self.text, &brush, page.subtitle, Rect { x: cx, y: 45.0, w: cw, h: 18.0 }, 12.0, 400, FontFam::Text, 0, rgba(0x9C, 0xA3, 0xB4, 0xFF));
            fill_rr(&ctx, &brush, Rect { x: SIDEBAR_W, y: CONTENT_TOP - 1.0, w: w - SIDEBAR_W, h: 1.0 }, 0.0, rgba(0xFF, 0xFF, 0xFF, 0x12));

            let view = Rect { x: SIDEBAR_W, y: CONTENT_TOP, w: w - SIDEBAR_W, h: view_h };
            ctx.PushAxisAlignedClip(&d2d_rect(view), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            let mut y = CONTENT_TOP + 12.0 - self.scroll;
            for row in &rows {
                let rh = self.row_height(row, cw);
                let r = Rect { x: cx, y, w: cw, h: rh };
                if r.y + r.h > view.y - 20.0 && r.y < view.y + view.h + 20.0 {
                    self.draw_row(&ctx, &brush, r, row, &mut hits);
                }
                y += rh + ROW_GAP;
            }
            ctx.PopAxisAlignedClip();

            if max_scroll > 1.0 {
                let track_h = view_h - 16.0;
                let thumb_h = ((view_h / total_h) * track_h).clamp(28.0, track_h);
                let thumb_y = CONTENT_TOP + 8.0 + (self.scroll / max_scroll) * (track_h - thumb_h);
                fill_rr(&ctx, &brush, Rect { x: w - 8.0, y: thumb_y, w: 4.0, h: thumb_h }, 2.0, rgba(0xFF, 0xFF, 0xFF, 0x36));
            }

            hits.retain(|(r, h)| match h {
                HitAction::Nav(_) => r.y + r.h > nav_clip.y && r.y < nav_clip.y + nav_clip.h,
                _ => r.y + r.h > view.y && r.y < view.y + view.h,
            });

            let _ = interop.EndDraw();
        }
        self.hits = hits;
    }

    unsafe fn draw_row(&self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: Rect, row: &Row, hits: &mut Vec<(Rect, HitAction)>) {
        let dw = &self.dev.dwrite;
        unsafe {
            match &row.control {
                Control::Section(title) => {
                    draw_txt(ctx, dw, &self.text, brush, title, Rect { x: r.x + 2.0, y: r.y + 8.0, w: r.w - 4.0, h: 20.0 }, 12.0, 700, FontFam::Text, 0, rgba(0x2B, 0xE4, 0xEA, 0xE0));
                }
                Control::Toggle(k) => {
                    fill_rr(ctx, brush, r, 10.0, rgba(0xFF, 0xFF, 0xFF, 0x0E));
                    draw_label_desc(ctx, dw, &self.text, brush, r, row.title, row.desc, 80.0);
                    let on = settings_pages::get_toggle(&self.cfg, *k);
                    let pill = Rect { x: r.x + r.w - 58.0, y: r.y + (r.h - 24.0) / 2.0, w: 44.0, h: 24.0 };
                    fill_rr(ctx, brush, pill, 12.0, if on { rgba(0x2B, 0xE4, 0xEA, 0xFF) } else { rgba(0xFF, 0xFF, 0xFF, 0x26) });
                    let kx = if on { pill.x + 23.0 } else { pill.x + 3.0 };
                    fill_rr(ctx, brush, Rect { x: kx, y: pill.y + 3.0, w: 18.0, h: 18.0 }, 9.0, rgba(0x0D, 0x10, 0x14, 0xFF));
                    hits.push((pill, HitAction::Toggle(*k)));
                }
                Control::Slider { key, min, max, step, unit } => {
                    fill_rr(ctx, brush, r, 10.0, rgba(0xFF, 0xFF, 0xFF, 0x0E));
                    draw_label_desc(ctx, dw, &self.text, brush, r, row.title, row.desc, 290.0);
                    let val = settings_pages::get_slider(&self.cfg, *key);
                    let frac = ((val - *min) / (*max - *min).max(1.0)).clamp(0.0, 1.0);
                    let cy = r.y + r.h / 2.0;
                    let val_str = format!("{}{}", val.round() as i64, unit);
                    draw_txt(ctx, dw, &self.text, brush, &val_str, Rect { x: r.x + r.w - 284.0, y: cy - 10.0, w: 72.0, h: 20.0 }, 12.0, 600, FontFam::Mono, 2, rgba(0xC8, 0xD0, 0xDC, 0xFF));
                    let track = Rect { x: r.x + r.w - 204.0, y: cy - 10.0, w: 188.0, h: 20.0 };
                    fill_rr(ctx, brush, Rect { x: track.x, y: cy - 2.5, w: track.w, h: 5.0 }, 2.5, rgba(0xFF, 0xFF, 0xFF, 0x24));
                    let fill_w = (track.w * frac).max(5.0);
                    fill_rr(ctx, brush, Rect { x: track.x, y: cy - 2.5, w: fill_w, h: 5.0 }, 2.5, rgba(0x2B, 0xE4, 0xEA, 0xFF));
                    let knob_x = (track.x + track.w * frac - 7.5).clamp(track.x - 3.0, track.x + track.w - 12.0);
                    fill_rr(ctx, brush, Rect { x: knob_x, y: cy - 7.5, w: 15.0, h: 15.0 }, 7.5, rgba(0xFF, 0xFF, 0xFF, 0xFF));
                    hits.push((Rect { x: track.x - 8.0, y: track.y - 4.0, w: track.w + 16.0, h: 28.0 }, HitAction::Slider { key: *key, min: *min, max: *max, step: *step, track }));
                }
                Control::Choice(key, opts) => {
                    fill_rr(ctx, brush, r, 10.0, rgba(0xFF, 0xFF, 0xFF, 0x0E));
                    let cur = settings_pages::get_choice(&self.cfg, *key);
                    let chip_widths: Vec<f32> = opts
                        .iter()
                        .map(|(_, l)| (self.text.text_width(dw, l, 11.5, 600) + 22.0).max(56.0))
                        .collect();
                    let sum: f32 = chip_widths.iter().sum::<f32>() + (opts.len().saturating_sub(1) as f32) * 6.0;
                    let inline = opts.len() <= 3 && sum <= r.w * 0.50;
                    if inline {
                        draw_label_desc(ctx, dw, &self.text, brush, r, row.title, row.desc, sum + 26.0);
                        let mut cx = r.x + r.w - 14.0 - sum;
                        let cy = r.y + (r.h - 28.0) / 2.0;
                        for (idx, &(val, lbl)) in opts.iter().enumerate() {
                            let cw = chip_widths[idx];
                            let cr = Rect { x: cx, y: cy, w: cw, h: 28.0 };
                            let on = val == cur.as_str();
                            fill_rr(ctx, brush, cr, 7.0, if on { rgba(0x2B, 0xE4, 0xEA, 0xDD) } else { rgba(0xFF, 0xFF, 0xFF, 0x18) });
                            draw_txt(ctx, dw, &self.text, brush, lbl, cr, 11.5, 600, FontFam::Text, 1, if on { rgba(0x0B, 0x12, 0x16, 0xFF) } else { rgba(0xEC, 0xEF, 0xF5, 0xFF) });
                            hits.push((cr, HitAction::Choice(*key, val)));
                            cx += cw + 6.0;
                        }
                    } else {
                        draw_label_desc(ctx, dw, &self.text, brush, Rect { h: 52.0, ..r }, row.title, row.desc, 20.0);
                        let start_x = r.x + 14.0;
                        let max_x = r.x + r.w - 14.0;
                        let mut cx = start_x;
                        let mut cy = r.y + if row.desc.is_empty() { 40.0 } else { 56.0 };
                        for (idx, &(val, lbl)) in opts.iter().enumerate() {
                            let cw = chip_widths[idx];
                            if cx + cw > max_x && cx > start_x {
                                cx = start_x;
                                cy += 34.0;
                            }
                            let cr = Rect { x: cx, y: cy, w: cw, h: 28.0 };
                            let on = val == cur.as_str();
                            fill_rr(ctx, brush, cr, 7.0, if on { rgba(0x2B, 0xE4, 0xEA, 0xDD) } else { rgba(0xFF, 0xFF, 0xFF, 0x18) });
                            draw_txt(ctx, dw, &self.text, brush, lbl, cr, 11.5, 600, FontFam::Text, 1, if on { rgba(0x0B, 0x12, 0x16, 0xFF) } else { rgba(0xEC, 0xEF, 0xF5, 0xFF) });
                            hits.push((cr, HitAction::Choice(*key, val)));
                            cx += cw + 6.0;
                        }
                    }
                }
                Control::DynPreviewAndThemes => {
                    let prev = Rect { x: r.x, y: r.y, w: r.w, h: 122.0 };
                    fill_rr(ctx, brush, prev, 12.0, rgba(0xFF, 0xFF, 0xFF, 0x0C));
                    let sw = DYN_THEMES.iter().find(|t| t.id == self.cfg.dynamic.theme.as_str()).unwrap_or(&DYN_THEMES[0]);
                    let alpha = if self.cfg.dynamic.theme == "congos_glass" {
                        if self.cfg.dynamic.solid_when_closed { 0xFF } else { self.cfg.dynamic.glass_alpha.max(0x45) }
                    } else {
                        sw.fill.3
                    };
                    let fill = rgba(sw.fill.0, sw.fill.1, sw.fill.2, alpha);
                    let acc = rgba(sw.accent.0, sw.accent.1, sw.accent.2, 0xFF);
                    let fg = if sw.dark_text { rgba(0x1C, 0x1C, 0x1E, 0xFF) } else { rgba(0xFF, 0xFF, 0xFF, 0xFF) };

                    let cw_isl = (self.cfg.dynamic.collapsed_w as f32).min(prev.w * 0.42);
                    let ch_isl = (self.cfg.dynamic.collapsed_h as f32).clamp(24.0, 44.0);
                    let closed = Rect { x: prev.x + prev.w * 0.25 - cw_isl / 2.0, y: prev.y + (prev.h - ch_isl) / 2.0, w: cw_isl, h: ch_isl };
                    fill_rr(ctx, brush, closed, (self.cfg.dynamic.radius_collapsed as f32).min(ch_isl / 2.0), fill);
                    fill_rr(ctx, brush, Rect { x: closed.x + closed.w - 20.0, y: closed.y + ch_isl / 2.0 - 4.0, w: 8.0, h: 8.0 }, 4.0, acc);

                    let k = (prev.h - 24.0) / (self.cfg.dynamic.expanded_h as f32).max(160.0);
                    let ew = (self.cfg.dynamic.expanded_w as f32 * k).min(prev.w * 0.48);
                    let eh = prev.h - 24.0;
                    let open_r = Rect { x: prev.x + prev.w * 0.72 - ew / 2.0, y: prev.y + 12.0, w: ew, h: eh };
                    fill_rr(ctx, brush, open_r, (self.cfg.dynamic.radius_expanded as f32 * k).clamp(8.0, 28.0), fill);
                    draw_txt(ctx, dw, &self.text, brush, "Nhạc • Tác vụ • Bảng nhớ tạm", Rect { x: open_r.x + 8.0, y: open_r.y + 8.0, w: open_r.w - 16.0, h: 18.0 }, 11.0, 600, FontFam::Text, 1, fg);
                    fill_rr(ctx, brush, Rect { x: open_r.x + 16.0, y: open_r.y + open_r.h - 20.0, w: open_r.w - 32.0, h: 4.0 }, 2.0, rgba(0xFF, 0xFF, 0xFF, 0x26));
                    fill_rr(ctx, brush, Rect { x: open_r.x + 16.0, y: open_r.y + open_r.h - 20.0, w: (open_r.w - 32.0) * 0.45, h: 4.0 }, 2.0, acc);

                    let box_r = Rect { x: r.x, y: r.y + 132.0, w: r.w, h: r.h - 132.0 };
                    fill_rr(ctx, brush, box_r, 10.0, rgba(0xFF, 0xFF, 0xFF, 0x0E));
                    draw_txt(ctx, dw, &self.text, brush, "Bảng màu Dynamic Island", Rect { x: box_r.x + 14.0, y: box_r.y + 10.0, w: box_r.w - 28.0, h: 20.0 }, 13.5, 600, FontFam::Text, 0, rgba(0xFF, 0xFF, 0xFF, 0xFF));
                    let in_row = ((r.w - 28.0 + 10.0) / 118.0).floor().max(1.0) as usize;
                    for (i, t) in DYN_THEMES.iter().enumerate() {
                        let card_x = box_r.x + 14.0 + (i % in_row) as f32 * 118.0;
                        let card_y = box_r.y + 40.0 + (i / in_row) as f32 * 70.0;
                        let card = Rect { x: card_x, y: card_y, w: 108.0, h: 60.0 };
                        let active = self.cfg.dynamic.theme == t.id;
                        if active {
                            fill_rr(ctx, brush, Rect { x: card.x - 2.5, y: card.y - 2.5, w: card.w + 5.0, h: card.h + 5.0 }, 11.5, rgba(t.accent.0, t.accent.1, t.accent.2, 0xFF));
                        }
                        fill_rr(ctx, brush, card, 9.0, rgba(t.fill.0, t.fill.1, t.fill.2, t.fill.3));
                        let pill_col = if t.dark_text { rgba(0x1C, 0x1C, 0x1E, 0xD8) } else { rgba(0xFF, 0xFF, 0xFF, 0xDC) };
                        fill_rr(ctx, brush, Rect { x: card.x + 12.0, y: card.y + 13.0, w: 42.0, h: 9.0 }, 4.5, pill_col);
                        fill_rr(ctx, brush, Rect { x: card.x + card.w - 22.0, y: card.y + 13.0, w: 10.0, h: 10.0 }, 5.0, rgba(t.accent.0, t.accent.1, t.accent.2, 0xFF));
                        let label_col = if t.dark_text { rgba(0x14, 0x14, 0x18, 0xFF) } else { rgba(0xFF, 0xFF, 0xFF, 0xFF) };
                        draw_txt(ctx, dw, &self.text, brush, t.name, Rect { x: card.x + 10.0, y: card.y + 32.0, w: card.w - 20.0, h: 20.0 }, 11.5, 600, FontFam::Text, 0, label_col);
                        hits.push((card, HitAction::SetDynTheme(t.id)));
                    }
                }
                Control::DynPanels => {
                    fill_rr(ctx, brush, r, 10.0, rgba(0xFF, 0xFF, 0xFF, 0x0E));
                    draw_txt(ctx, dw, &self.text, brush, row.title, Rect { x: r.x + 14.0, y: r.y + 10.0, w: r.w - 28.0, h: 20.0 }, 13.5, 600, FontFam::Text, 0, rgba(0xFF, 0xFF, 0xFF, 0xFF));
                    let col_w = (r.w - 38.0) / 2.0;
                    for (i, &(key, label)) in ALL_PANELS.iter().enumerate() {
                        let col = i % 2;
                        let row_i = i / 2;
                        let cell = Rect {
                            x: r.x + 14.0 + col as f32 * (col_w + 10.0),
                            y: r.y + 42.0 + row_i as f32 * 40.0,
                            w: col_w,
                            h: 34.0,
                        };
                        fill_rr(ctx, brush, cell, 8.0, rgba(0xFF, 0xFF, 0xFF, 0x0A));
                        draw_txt(ctx, dw, &self.text, brush, label, Rect { x: cell.x + 12.0, y: cell.y, w: cell.w - 64.0, h: cell.h }, 12.5, 500, FontFam::Text, 0, rgba(0xEE, 0xF2, 0xF8, 0xFF));
                        let on = self.cfg.dynamic.panels.iter().any(|p| p.as_str() == key);
                        let pill = Rect { x: cell.x + cell.w - 48.0, y: cell.y + 6.0, w: 38.0, h: 22.0 };
                        fill_rr(ctx, brush, pill, 11.0, if on { rgba(0x2B, 0xE4, 0xEA, 0xFF) } else { rgba(0xFF, 0xFF, 0xFF, 0x24) });
                        let kx = if on { pill.x + 19.0 } else { pill.x + 3.0 };
                        fill_rr(ctx, brush, Rect { x: kx, y: pill.y + 3.0, w: 16.0, h: 16.0 }, 8.0, rgba(0x0D, 0x10, 0x14, 0xFF));
                        hits.push((pill, HitAction::TogglePanel(key)));
                    }
                }
                Control::UpdateCard => {
                    fill_rr(ctx, brush, r, 10.0, rgba(0xFF, 0xFF, 0xFF, 0x10));
                    let status_text: String = match &self.update {
                        UpdateState::Idle => format!("Sẵn sàng kiểm tra tại {REPO_URL}"),
                        UpdateState::Checking => "Đang kiểm tra bản phát hành mới trên GitHub...".into(),
                        UpdateState::Latest => "ConGOS đang ở phiên bản mới nhất".into(),
                        UpdateState::Ready { version, .. } => format!("Đã tải xong bản {version} — sẵn sàng cài đặt"),
                        UpdateState::Error(e) => e.clone(),
                    };
                    draw_txt(ctx, dw, &self.text, brush, row.title, Rect { x: r.x + 14.0, y: r.y + 11.0, w: r.w - 190.0, h: 20.0 }, 13.5, 600, FontFam::Text, 0, rgba(0xFF, 0xFF, 0xFF, 0xFF));
                    draw_txt(ctx, dw, &self.text, brush, &status_text, Rect { x: r.x + 14.0, y: r.y + 34.0, w: r.w - 190.0, h: 20.0 }, 11.5, 400, FontFam::Text, 0, rgba(0xB0, 0xB6, 0xC2, 0xFF));
                    let btn = Rect { x: r.x + r.w - 160.0, y: r.y + 20.0, w: 146.0, h: 32.0 };
                    let lbl = if matches!(self.update, UpdateState::Ready { .. }) { "Cài đặt ngay" } else { "Kiểm tra ngay" };
                    fill_rr(ctx, brush, btn, 8.0, rgba(0x2B, 0xE4, 0xEA, 0xDD));
                    draw_txt(ctx, dw, &self.text, brush, lbl, btn, 12.0, 600, FontFam::Text, 1, rgba(0x0B, 0x12, 0x16, 0xFF));
                    hits.push((btn, HitAction::Action(ActionId::CheckOrInstallUpdate)));
                }
                Control::Action { id, btn, primary } => {
                    fill_rr(ctx, brush, r, 10.0, rgba(0xFF, 0xFF, 0xFF, 0x0E));
                    draw_label_desc(ctx, dw, &self.text, brush, r, row.title, row.desc, 175.0);
                    let br = Rect { x: r.x + r.w - 154.0, y: r.y + (r.h - 32.0) / 2.0, w: 140.0, h: 32.0 };
                    fill_rr(ctx, brush, br, 8.0, if *primary { rgba(0x2B, 0xE4, 0xEA, 0xDD) } else { rgba(0xFF, 0xFF, 0xFF, 0x1A) });
                    draw_txt(ctx, dw, &self.text, brush, btn, br, 12.0, 600, FontFam::Text, 1, if *primary { rgba(0x0B, 0x12, 0x16, 0xFF) } else { rgba(0xFF, 0xFF, 0xFF, 0xFF) });
                    hits.push((br, HitAction::Action(*id)));
                }
            }
        }
    }
}

fn count_wrap_rows(widths: &[f32], max_w: f32, gap: f32) -> usize {
    let mut rows = 1;
    let mut cur = 0.0;
    for &w in widths {
        if cur > 0.0 && cur + gap + w > max_w {
            rows += 1;
            cur = w;
        } else {
            cur = if cur > 0.0 { cur + gap + w } else { w };
        }
    }
    rows
}

unsafe fn draw_label_desc(
    ctx: &ID2D1DeviceContext,
    dw: &IDWriteFactory,
    cache: &TextCache,
    brush: &ID2D1SolidColorBrush,
    r: Rect,
    title: &str,
    desc: &str,
    right_pad: f32,
) {
    unsafe {
        let tw = (r.w - right_pad - 20.0).max(120.0);
        if desc.is_empty() {
            draw_txt(ctx, dw, cache, brush, title, Rect { x: r.x + 14.0, y: r.y, w: tw, h: r.h }, 13.5, 600, FontFam::Text, 0, rgba(0xFF, 0xFF, 0xFF, 0xFF));
        } else {
            draw_txt(ctx, dw, cache, brush, title, Rect { x: r.x + 14.0, y: r.y + 9.0, w: tw, h: 22.0 }, 13.5, 600, FontFam::Text, 0, rgba(0xFF, 0xFF, 0xFF, 0xFF));
            draw_txt(ctx, dw, cache, brush, desc, Rect { x: r.x + 14.0, y: r.y + 32.0, w: tw, h: 18.0 }, 11.5, 400, FontFam::Text, 0, rgba(0xA6, 0xAD, 0xBC, 0xFF));
        }
    }
}

unsafe fn fill_rr(ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: Rect, rad: f32, c: D2D1_COLOR_F) {
    unsafe {
        brush.SetColor(&c);
        let rr = D2D1_ROUNDED_RECT { rect: d2d_rect(r), radiusX: rad, radiusY: rad };
        ctx.FillRoundedRectangle(&rr, brush);
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_txt(
    ctx: &ID2D1DeviceContext,
    dw: &IDWriteFactory,
    cache: &TextCache,
    brush: &ID2D1SolidColorBrush,
    s: &str,
    r: Rect,
    size: f32,
    weight: u16,
    fam: FontFam,
    align: u8,
    c: D2D1_COLOR_F,
) {
    let Some(fmt) = cache.get(dw, size, weight, fam, align) else {
        return;
    };
    unsafe {
        brush.SetColor(&c);
        let wide = HSTRING::from(s);
        ctx.DrawText(&wide, &fmt, &d2d_rect(r), brush, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
    }
}

fn d2d_rect(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h }
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: a as f32 / 255.0 }
}

fn open_opt_dir(dir: Option<PathBuf>) {
    if let Some(d) = dir {
        let _ = std::fs::create_dir_all(&d);
        shell_open(&d.to_string_lossy());
    }
}

fn shell_open(path: &str) {
    unsafe {
        let _ = ShellExecuteW(None, w!("open"), &HSTRING::from(path), None, None, SW_SHOWNORMAL);
    }
}
