use std::cell::Cell;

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
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_ROUNDED_RECT, D2D1CreateFactory,
    ID2D1Device, ID2D1DeviceContext, ID2D1Factory1, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory,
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
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetClientRect, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IsIconic, LoadCursorW,
    MINMAXINFO, PostMessageW, RegisterClassExW, SW_RESTORE, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    WM_ACTIVATE, WM_APP, WM_CLOSE, WM_DPICHANGED, WM_GETMINMAXINFO, WM_LBUTTONDOWN, WM_NCDESTROY,
    WM_SIZE, WNDCLASSEXW, WS_EX_NOREDIRECTIONBITMAP, WS_OVERLAPPEDWINDOW,
};
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, Result, w};

use crate::config::{self, ConGOSConfig, DynamicShape, FollowMode, ShellMode, WacosTheme};
use crate::updater::{REPO_URL, UpdateState};

pub const WM_APP_SYNC: u32 = WM_APP + 30;
pub const WM_APP_CHECK_UPDATE: u32 = WM_APP + 31;
pub const WM_APP_INSTALL_UPDATE: u32 = WM_APP + 32;
pub const WM_APP_OPEN_EXPLORER: u32 = WM_APP + 33;

const CLASS: PCWSTR = w!("ConGOSSettings");
const START_W: f32 = 880.0;
const START_H: f32 = 600.0;
const MIN_W: f32 = 720.0;
const MIN_H: f32 = 480.0;
const SIDEBAR_W: f32 = 220.0;

thread_local! {
    static OPEN: Cell<isize> = const { Cell::new(0) };
}

#[derive(Clone)]
pub struct RenderDev {
    pub dwrite: IDWriteFactory,
    pub compositor: Compositor,
    pub graphics: CompositionGraphicsDevice,
    pub _d3d: ID3D11Device,
    pub _d2d: ID2D1Device,
}

impl RenderDev {
    pub fn new() -> Result<Self> {
        unsafe {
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
            let d3d: ID3D11Device = d3d.unwrap();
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

#[derive(Clone)]
enum HitAction {
    Tab(usize),
    SetShellMode(ShellMode),
    ToggleAutostart,
    ToggleAutoUpdate,
    ToggleDynamicEnabled,
    SetFollow(FollowMode),
    SetDynamicShape(DynamicShape),
    SetGlassAlpha(u8),
    ToggleWinrustDock,
    ToggleFullscreenHide,
    SetWacosTheme(WacosTheme),
    ToggleTitlebars,
    ToggleAnimate,
    ToggleMenubarBottom,
    ToggleUseRustyfiles,
    OpenExplorer,
    CheckUpdate,
    InstallUpdate,
}

struct SettingsWin {
    hwnd: HWND,
    host_hwnd: HWND,
    dev: RenderDev,
    _target: DesktopWindowTarget,
    content: SpriteVisual,
    surface: CompositionDrawingSurface,
    tab: usize,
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
    let _ = create(dev, host_hwnd, cfg, update);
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
            w!("ConGOS - Cài đặt thống nhất"),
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
            tab: 0,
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
                self.cfg = config::load();
                self.redraw();
                return None;
            }
            WM_LBUTTONDOWN => {
                let x = (lparam.0 & 0xFFFF) as i16 as f32 / self.scale;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / self.scale;
                self.on_click(x, y);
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

    fn on_click(&mut self, x: f32, y: f32) {
        let Some((_, action)) = self.hits.iter().rev().find(|(r, _)| r.has(x, y)).cloned() else {
            return;
        };
        let mut save_and_sync = false;
        match action {
            HitAction::Tab(t) => self.tab = t,
            HitAction::SetShellMode(m) => {
                self.cfg.general.shell_mode = m;
                save_and_sync = true;
            }
            HitAction::ToggleAutostart => {
                self.cfg.general.start_with_windows = !self.cfg.general.start_with_windows;
                save_and_sync = true;
            }
            HitAction::ToggleAutoUpdate => {
                self.cfg.general.auto_update = !self.cfg.general.auto_update;
                save_and_sync = true;
            }
            HitAction::ToggleDynamicEnabled => {
                self.cfg.dynamic.enabled = !self.cfg.dynamic.enabled;
                save_and_sync = true;
            }
            HitAction::SetFollow(f) => {
                self.cfg.dynamic.follow = f;
                save_and_sync = true;
            }
            HitAction::SetDynamicShape(s) => {
                self.cfg.dynamic.shape = s;
                save_and_sync = true;
            }
            HitAction::SetGlassAlpha(a) => {
                self.cfg.dynamic.glass_alpha = a;
                save_and_sync = true;
            }
            HitAction::ToggleWinrustDock => {
                self.cfg.dynamic.winrust_dock = !self.cfg.dynamic.winrust_dock;
                save_and_sync = true;
            }
            HitAction::ToggleFullscreenHide => {
                self.cfg.dynamic.hide_in_fullscreen = !self.cfg.dynamic.hide_in_fullscreen;
                save_and_sync = true;
            }
            HitAction::SetWacosTheme(t) => {
                self.cfg.wacos.theme = t;
                save_and_sync = true;
            }
            HitAction::ToggleTitlebars => {
                self.cfg.wacos.titlebars = !self.cfg.wacos.titlebars;
                save_and_sync = true;
            }
            HitAction::ToggleAnimate => {
                self.cfg.wacos.animate_windows = !self.cfg.wacos.animate_windows;
                save_and_sync = true;
            }
            HitAction::ToggleMenubarBottom => {
                self.cfg.wacos.menubar_bottom = !self.cfg.wacos.menubar_bottom;
                save_and_sync = true;
            }
            HitAction::ToggleUseRustyfiles => {
                self.cfg.explorer.use_rustyfiles = !self.cfg.explorer.use_rustyfiles;
                save_and_sync = true;
            }
            HitAction::OpenExplorer => unsafe {
                let _ = PostMessageW(Some(self.host_hwnd), WM_APP_OPEN_EXPLORER, WPARAM(0), LPARAM(0));
            },
            HitAction::CheckUpdate => unsafe {
                let _ = PostMessageW(Some(self.host_hwnd), WM_APP_CHECK_UPDATE, WPARAM(0), LPARAM(0));
            },
            HitAction::InstallUpdate => unsafe {
                let _ = PostMessageW(Some(self.host_hwnd), WM_APP_INSTALL_UPDATE, WPARAM(0), LPARAM(0));
            },
        }
        if save_and_sync {
            let _ = config::save(&self.cfg);
            unsafe {
                let _ = PostMessageW(Some(self.host_hwnd), WM_APP_SYNC, WPARAM(0), LPARAM(0));
            }
        }
        self.redraw();
    }

    fn redraw(&mut self) {
        let mut hits = Vec::new();
        let (w, h) = self.size;
        let tab = self.tab;
        let cfg = &self.cfg;
        let update = &self.update;
        let scale = self.scale;
        let dwrite = &self.dev.dwrite;

        unsafe {
            let Ok(interop) = self.surface.cast::<ICompositionDrawingSurfaceInterop>() else { return };
            let mut off = POINT::default();
            let Ok(ctx) = interop.BeginDraw::<ID2D1DeviceContext>(None, &mut off) else { return };
            ctx.SetDpi(96.0, 96.0);
            ctx.SetTransform(&Matrix3x2 { m11: scale, m12: 0.0, m21: 0.0, m22: scale, m31: off.x as f32, m32: off.y as f32 });
            ctx.Clear(Some(&D2D1_COLOR_F { r: 0.06, g: 0.06, b: 0.08, a: 0.72 }));
            let Ok(brush) = ctx.CreateSolidColorBrush(&rgba(0xFF, 0xFF, 0xFF, 0xFF), None) else {
                let _ = interop.EndDraw();
                return;
            };

            fill_rr(&ctx, &brush, Rect { x: 0.0, y: 0.0, w: SIDEBAR_W, h }, 0.0, rgba(0x12, 0x12, 0x16, 0x99));
            draw_text(&ctx, dwrite, &brush, "ConGOS", Rect { x: 20.0, y: 18.0, w: 180.0, h: 28.0 }, 20.0, 700, false, rgba(0xFF, 0xFF, 0xFF, 0xFF));
            draw_text(&ctx, dwrite, &brush, concat!("v", env!("CARGO_PKG_VERSION"), " • CongDev"), Rect { x: 20.0, y: 46.0, w: 180.0, h: 18.0 }, 11.5, 400, false, rgba(0xA0, 0xA4, 0xB0, 0xFF));

            let tabs = ["Tổng quan", "Dynamic Island", "Giao diện macOS", "File Explorer"];
            for (i, title) in tabs.iter().enumerate() {
                let r = Rect { x: 12.0, y: 84.0 + i as f32 * 42.0, w: SIDEBAR_W - 24.0, h: 36.0 };
                if i == tab {
                    fill_rr(&ctx, &brush, r, 8.0, rgba(0x2B, 0xE4, 0xEA, 0x33));
                }
                draw_text(&ctx, dwrite, &brush, title, Rect { x: r.x + 12.0, y: r.y, w: r.w - 24.0, h: r.h }, 13.5, if i == tab { 600 } else { 400 }, false, rgba(0xFF, 0xFF, 0xFF, 0xFF));
                hits.push((r, HitAction::Tab(i)));
            }

            let cx = SIDEBAR_W + 24.0;
            let cw = (w - cx - 24.0).max(320.0);
            let mut y = 24.0;

            match tab {
                0 => {
                    draw_text(&ctx, dwrite, &brush, "Tổng quan ConGOS", Rect { x: cx, y, w: cw, h: 30.0 }, 22.0, 700, false, rgba(0xFF, 0xFF, 0xFF, 0xFF));
                    y += 44.0;
                    draw_choice_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Chế độ chạy & Tối ưu RAM", "WinRust Nhẹ (~35MB RAM) hoặc Giao diện Liquid Glass đầy đủ", &[
                        ("WinRust Nhẹ", cfg.general.shell_mode == ShellMode::Winrust, HitAction::SetShellMode(ShellMode::Winrust)),
                        ("macOS Shell", cfg.general.shell_mode == ShellMode::Wacos, HitAction::SetShellMode(ShellMode::Wacos)),
                    ]);
                    draw_toggle_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Khởi động cùng Windows", "Tự mở ConGOS khi đăng nhập", cfg.general.start_with_windows, HitAction::ToggleAutostart);
                    draw_toggle_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Tự động kiểm tra cập nhật", REPO_URL, cfg.general.auto_update, HitAction::ToggleAutoUpdate);

                    let status_text: String = match update {
                        UpdateState::Idle => "Sẵn sàng kiểm tra từ github.com/nguyenchicong035/ConGOS".into(),
                        UpdateState::Checking => "Đang kiểm tra bản phát hành mới...".into(),
                        UpdateState::Latest => "Đang dùng phiên bản mới nhất".into(),
                        UpdateState::Ready { version, .. } => format!("Đã tải xong bản {version} — sẵn sàng cài đặt"),
                        UpdateState::Error(e) => e.clone(),
                    };
                    let card = Rect { x: cx, y, w: cw, h: 66.0 };
                    fill_rr(&ctx, &brush, card, 10.0, rgba(0xFF, 0xFF, 0xFF, 0x10));
                    draw_text(&ctx, dwrite, &brush, "Cập nhật ConGOS", Rect { x: cx + 14.0, y: y + 10.0, w: cw - 190.0, h: 20.0 }, 13.5, 600, false, rgba(0xFF, 0xFF, 0xFF, 0xFF));
                    draw_text(&ctx, dwrite, &brush, &status_text, Rect { x: cx + 14.0, y: y + 32.0, w: cw - 190.0, h: 20.0 }, 11.5, 400, false, rgba(0xB0, 0xB5, 0xC0, 0xFF));
                    let btn = Rect { x: cx + cw - 160.0, y: y + 17.0, w: 146.0, h: 32.0 };
                    let (btn_lbl, act) = if matches!(update, UpdateState::Ready { .. }) {
                        ("Cài đặt ngay", HitAction::InstallUpdate)
                    } else {
                        ("Kiểm tra ngay", HitAction::CheckUpdate)
                    };
                    fill_rr(&ctx, &brush, btn, 8.0, rgba(0x2B, 0xE4, 0xEA, 0xDD));
                    draw_text(&ctx, dwrite, &brush, btn_lbl, btn, 12.5, 600, true, rgba(0x0B, 0x12, 0x16, 0xFF));
                    hits.push((btn, act));

                    y += 82.0;
                    draw_text(&ctx, dwrite, &brush, "Tác giả: CongDev (nguyenchicong035) • Dịch vụ mạng xã hội Nguyễn Chí Công", Rect { x: cx, y, w: cw, h: 20.0 }, 11.5, 400, false, rgba(0x88, 0x8E, 0x9B, 0xFF));
                }
                1 => {
                    draw_text(&ctx, dwrite, &brush, "Dynamic Island (ConGOS WinRust)", Rect { x: cx, y, w: cw, h: 30.0 }, 22.0, 700, false, rgba(0xFF, 0xFF, 0xFF, 0xFF));
                    y += 44.0;
                    draw_toggle_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Bật Dynamic Island", "Hiển thị thanh dynamic siêu nhẹ ở mép trên", cfg.dynamic.enabled, HitAction::ToggleDynamicEnabled);
                    draw_choice_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Màn hình hiển thị", "Giữ cố định màn chính để không lag khi kéo chuột qua màn phụ", &[
                        ("Màn chính", cfg.dynamic.follow == FollowMode::Primary, HitAction::SetFollow(FollowMode::Primary)),
                        ("Theo chuột", cfg.dynamic.follow == FollowMode::Follow, HitAction::SetFollow(FollowMode::Follow)),
                    ]);
                    draw_choice_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Hình dáng", "Gắn mép trên (Notch) hoặc nổi (Floating)", &[
                        ("Gắn mép", cfg.dynamic.shape == DynamicShape::Hanging, HitAction::SetDynamicShape(DynamicShape::Hanging)),
                        ("Nổi", cfg.dynamic.shape == DynamicShape::Floating, HitAction::SetDynamicShape(DynamicShape::Floating)),
                    ]);
                    draw_choice_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Độ trong suốt nền kính", "Dùng ColorBrush trực tiếp — không bao giờ bị fallback đen", &[
                        ("Trong 25%", cfg.dynamic.glass_alpha <= 0x45, HitAction::SetGlassAlpha(0x40)),
                        ("Kính 50%", cfg.dynamic.glass_alpha > 0x45 && cfg.dynamic.glass_alpha <= 0x90, HitAction::SetGlassAlpha(0x80)),
                        ("Đậm 75%", cfg.dynamic.glass_alpha > 0x90, HitAction::SetGlassAlpha(0xC0)),
                    ]);
                    draw_toggle_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Thanh Dock WinRust (khi ở chế độ Nhẹ)", "Tự động tắt khi chuyển sang macOS Shell để tránh đè Dock", cfg.dynamic.winrust_dock, HitAction::ToggleWinrustDock);
                    draw_toggle_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Ẩn khi toàn màn hình", "Tự ẩn khi chơi game hoặc xem video fullscreen", cfg.dynamic.hide_in_fullscreen, HitAction::ToggleFullscreenHide);
                }
                2 => {
                    draw_text(&ctx, dwrite, &brush, "Giao diện macOS (ConGOS Shell)", Rect { x: cx, y, w: cw, h: 30.0 }, 22.0, 700, false, rgba(0xFF, 0xFF, 0xFF, 0xFF));
                    y += 44.0;
                    draw_choice_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Chủ đề Liquid Glass", "Áp dụng cho Menu Bar, Dock, Control Center của ConGOS", &[
                        ("Golden", cfg.wacos.theme == WacosTheme::Golden, HitAction::SetWacosTheme(WacosTheme::Golden)),
                        ("Tahoe", cfg.wacos.theme == WacosTheme::Tahoe, HitAction::SetWacosTheme(WacosTheme::Tahoe)),
                        ("Sequoia", cfg.wacos.theme == WacosTheme::Sequoia, HitAction::SetWacosTheme(WacosTheme::Sequoia)),
                        ("Leopard", cfg.wacos.theme == WacosTheme::Leopard, HitAction::SetWacosTheme(WacosTheme::Leopard)),
                    ]);
                    draw_toggle_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Thanh tiêu đề nút macOS ở chế độ Nhẹ", "Chạy riêng nút đèn giao thông (~5MB RAM) không cần mở full Shell", cfg.wacos.titlebars, HitAction::ToggleTitlebars);
                    draw_toggle_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Hiệu ứng mở/đóng cửa sổ", "Hoạt ảnh phóng thu kiểu macOS", cfg.wacos.animate_windows, HitAction::ToggleAnimate);
                    draw_toggle_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Đặt Menu Bar xuống cạnh Dock", "Đưa thanh menu xuống dưới cùng màn hình", cfg.wacos.menubar_bottom, HitAction::ToggleMenubarBottom);
                }
                _ => {
                    draw_text(&ctx, dwrite, &brush, "File Explorer (ConGOS)", Rect { x: cx, y, w: cw, h: 30.0 }, 22.0, 700, false, rgba(0xFF, 0xFF, 0xFF, 0xFF));
                    y += 44.0;
                    draw_toggle_row(&ctx, dwrite, &brush, &mut hits, cx, &mut y, cw, "Dùng ConGOS Explorer làm trình quản lý tệp", "Thay thế Explorer mặc định khi mở thư mục từ ConGOS", cfg.explorer.use_rustyfiles, HitAction::ToggleUseRustyfiles);
                    let card = Rect { x: cx, y, w: cw, h: 66.0 };
                    fill_rr(&ctx, &brush, card, 10.0, rgba(0xFF, 0xFF, 0xFF, 0x10));
                    draw_text(&ctx, dwrite, &brush, "Khởi chạy File Explorer", Rect { x: cx + 14.0, y: y + 10.0, w: cw - 190.0, h: 20.0 }, 13.5, 600, false, rgba(0xFF, 0xFF, 0xFF, 0xFF));
                    draw_text(&ctx, dwrite, &brush, "Mở cửa sổ ConGOS Explorer ngay (chỉ tốn RAM khi đang mở)", Rect { x: cx + 14.0, y: y + 32.0, w: cw - 190.0, h: 20.0 }, 11.5, 400, false, rgba(0xB0, 0xB5, 0xC0, 0xFF));
                    let btn = Rect { x: cx + cw - 160.0, y: y + 17.0, w: 146.0, h: 32.0 };
                    fill_rr(&ctx, &brush, btn, 8.0, rgba(0x2B, 0xE4, 0xEA, 0xDD));
                    draw_text(&ctx, dwrite, &brush, "Mở Explorer", btn, 12.5, 600, true, rgba(0x0B, 0x12, 0x16, 0xFF));
                    hits.push((btn, HitAction::OpenExplorer));
                }
            }

            let _ = interop.EndDraw();
        }
        self.hits = hits;
    }
}

unsafe fn fill_rr(ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: Rect, rad: f32, c: D2D1_COLOR_F) {
    unsafe {
        brush.SetColor(&c);
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h },
            radiusX: rad,
            radiusY: rad,
        };
        ctx.FillRoundedRectangle(&rr, brush);
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_text(
    ctx: &ID2D1DeviceContext,
    dw: &IDWriteFactory,
    brush: &ID2D1SolidColorBrush,
    s: &str,
    r: Rect,
    size: f32,
    weight: u16,
    center: bool,
    c: D2D1_COLOR_F,
) {
    unsafe {
        let Ok(fmt) = dw.CreateTextFormat(
            w!("Segoe UI Variable Text"),
            None,
            DWRITE_FONT_WEIGHT(weight as i32),
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("vi-vn"),
        ) else {
            return;
        };
        let _ = fmt.SetTextAlignment(if center { DWRITE_TEXT_ALIGNMENT_CENTER } else { DWRITE_TEXT_ALIGNMENT_LEADING });
        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        brush.SetColor(&c);
        let wide = HSTRING::from(s);
        ctx.DrawText(
            &wide,
            &fmt,
            &D2D_RECT_F { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h },
            brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}

unsafe fn draw_toggle_row(
    ctx: &ID2D1DeviceContext,
    dw: &IDWriteFactory,
    brush: &ID2D1SolidColorBrush,
    hits: &mut Vec<(Rect, HitAction)>,
    x: f32,
    y: &mut f32,
    w: f32,
    title: &str,
    desc: &str,
    on: bool,
    act: HitAction,
) {
    unsafe {
        let card = Rect { x, y: *y, w, h: 62.0 };
        fill_rr(ctx, brush, card, 10.0, rgba(0xFF, 0xFF, 0xFF, 0x10));
        draw_text(ctx, dw, brush, title, Rect { x: x + 14.0, y: *y + 8.0, w: w - 90.0, h: 22.0 }, 13.5, 600, false, rgba(0xFF, 0xFF, 0xFF, 0xFF));
        draw_text(ctx, dw, brush, desc, Rect { x: x + 14.0, y: *y + 32.0, w: w - 90.0, h: 18.0 }, 11.5, 400, false, rgba(0xB0, 0xB5, 0xC0, 0xFF));

        let pill = Rect { x: x + w - 58.0, y: *y + 19.0, w: 44.0, h: 24.0 };
        fill_rr(ctx, brush, pill, 12.0, if on { rgba(0x2B, 0xE4, 0xEA, 0xFF) } else { rgba(0xFF, 0xFF, 0xFF, 0x26) });
        let knob_x = if on { pill.x + 22.0 } else { pill.x + 3.0 };
        fill_rr(ctx, brush, Rect { x: knob_x, y: pill.y + 3.0, w: 18.0, h: 18.0 }, 9.0, rgba(0x10, 0x12, 0x16, 0xFF));
        hits.push((pill, act));
        *y += 70.0;
    }
}

unsafe fn draw_choice_row(
    ctx: &ID2D1DeviceContext,
    dw: &IDWriteFactory,
    brush: &ID2D1SolidColorBrush,
    hits: &mut Vec<(Rect, HitAction)>,
    x: f32,
    y: &mut f32,
    w: f32,
    title: &str,
    desc: &str,
    opts: &[(&str, bool, HitAction)],
) {
    unsafe {
        let card = Rect { x, y: *y, w, h: 66.0 };
        fill_rr(ctx, brush, card, 10.0, rgba(0xFF, 0xFF, 0xFF, 0x10));
        let chip_w = 88.0;
        let total_chips = opts.len() as f32 * (chip_w + 6.0);
        draw_text(ctx, dw, brush, title, Rect { x: x + 14.0, y: *y + 10.0, w: (w - total_chips - 24.0).max(120.0), h: 22.0 }, 13.5, 600, false, rgba(0xFF, 0xFF, 0xFF, 0xFF));
        draw_text(ctx, dw, brush, desc, Rect { x: x + 14.0, y: *y + 34.0, w: (w - total_chips - 24.0).max(120.0), h: 18.0 }, 11.5, 400, false, rgba(0xB0, 0xB5, 0xC0, 0xFF));

        let mut cx = x + w - 14.0 - total_chips + 6.0;
        for (lbl, active, act) in opts {
            let r = Rect { x: cx, y: *y + 18.0, w: chip_w, h: 30.0 };
            fill_rr(ctx, brush, r, 7.0, if *active { rgba(0x2B, 0xE4, 0xEA, 0xDD) } else { rgba(0xFF, 0xFF, 0xFF, 0x18) });
            draw_text(ctx, dw, brush, lbl, r, 11.5, 600, true, if *active { rgba(0x0B, 0x12, 0x16, 0xFF) } else { rgba(0xFF, 0xFF, 0xFF, 0xFF) });
            hits.push((r, act.clone()));
            cx += chip_w + 6.0;
        }
        *y += 74.0;
    }
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: a as f32 / 255.0 }
}
