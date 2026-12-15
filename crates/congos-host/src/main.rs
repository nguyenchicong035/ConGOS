#![windows_subsystem = "windows"]

mod autostart;
mod config;
mod settings_pages;
mod settings_ui;
mod supervisor;
mod tray;
mod updater;

use std::path::PathBuf;
use std::process::Command;

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GWLP_USERDATA,
    GetMessageW, GetWindowLongPtrW, KillTimer, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SetTimer, SetWindowLongPtrW, TranslateMessage, WM_APP, WM_DESTROY,
    WM_LBUTTONUP, WM_NCDESTROY, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use config::{ConGOSConfig, ShellMode};
use settings_ui::{
    RenderDev, WM_APP_CHECK_UPDATE, WM_APP_INSTALL_UPDATE, WM_APP_OPEN_EXPLORER,
    WM_APP_RESTART_MODULES, WM_APP_SYNC,
};
use supervisor::Supervisor;
use tray::{Tray, TrayCommand, WM_APP_TRAY};
use updater::UpdateState;

const HOST_CLASS: PCWSTR = w!("ConGOSHostMessage");
const WM_APP_SHOW_SETTINGS: u32 = WM_APP + 1;
const WM_APP_UPDATE_RESULT: u32 = WM_APP + 2;
const TIMER_UPDATE_POLL: usize = 1;
const UPDATE_POLL_MS: u32 = 10 * 60 * 1000;

struct HostState {
    hwnd: HWND,
    exe_dir: PathBuf,
    dev: Option<RenderDev>,
    cfg: ConGOSConfig,
    sup: Supervisor,
    tray: Tray,
    update: UpdateState,
    taskbar_created: u32,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--apply-update") && args.len() >= 5 {
        let staging = PathBuf::from(&args[2]);
        let target = PathBuf::from(&args[3]);
        let pid = args[4].parse::<u32>().unwrap_or(0);
        std::process::exit(updater::run_apply_update(&staging, &target, pid));
    }
    if args.get(1).is_some_and(|a| a == "--explorer") {
        let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("."));
        let sup = Supervisor::new(exe_dir);
        sup.open_explorer(args.get(2).map(String::as_str), true);
        return;
    }

    std::panic::set_hook(Box::new(|info| startup_log(&info.to_string())));
    startup_log("Starting host");
    if let Err(e) = run() {
        startup_error("Khởi động ConGOS", &e);
        std::process::exit(1);
    }
}

fn startup_log(message: &str) {
    use std::io::Write;
    if let Some(base) = std::env::var_os("LOCALAPPDATA") {
        let dir = PathBuf::from(base).join("ConGOS");
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("startup.log")) {
            let _ = writeln!(f, "{:?} {message}", std::time::SystemTime::now());
        }
    }
}

fn startup_error(stage: &str, err: &windows::core::Error) {
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let msg = format!("{stage}: {err:?}");
    startup_log(&msg);
    let wide = windows::core::HSTRING::from(msg.as_str());
    unsafe { let _ = MessageBoxW(None, &wide, w!("ConGOS"), MB_OK | MB_ICONERROR); }
}

impl HostState {
    fn show_settings(&mut self) {
        if self.dev.is_none() {
            match RenderDev::new() {
                Ok(dev) => self.dev = Some(dev),
                Err(e) => return startup_error("Khởi tạo đồ họa", &e),
            }
        }
        if let Some(dev) = &self.dev {
            settings_ui::open(dev, self.hwnd, self.cfg.clone(), self.update.clone());
        }
    }
}

fn sync_all(cfg: &ConGOSConfig, exe_dir: &PathBuf) {
    let _ = autostart::apply(cfg.general.start_with_windows);
    let _ = config::sync_pixelperch(cfg, exe_dir);
    let _ = config::sync_wacos(cfg);
    let _ = config::sync_rustyfiles(cfg);
}

fn run() -> windows::core::Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let open_settings = std::env::args().any(|a| a == "--settings");
        let silent = std::env::args().any(|a| a == "--silent");
        let mutex = CreateMutexW(None, true, w!("Local\\ConGOS.SingleInstance"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if !silent {
                if let Ok(existing) = FindWindowW(HOST_CLASS, None) {
                    let _ = PostMessageW(Some(existing), WM_APP_SHOW_SETTINGS, WPARAM(0), LPARAM(0));
                }
            }
            let _ = CloseHandle(mutex);
            return Ok(());
        }

        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?;

        let inst = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(host_wndproc),
            hInstance: inst.into(),
            lpszClassName: HOST_CLASS,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            HOST_CLASS,
            w!("ConGOSHost"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(inst.into()),
            None,
        )?;

        let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("."));
        let dev = None;
        let cfg = config::load();
        sync_all(&cfg, &exe_dir);

        let mut sup = Supervisor::new(exe_dir.clone());
        sup.reconcile(&cfg);
        let tray = Tray::add(hwnd);
        let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));

        let state = Box::new(HostState {
            hwnd,
            exe_dir,
            dev,
            cfg: cfg.clone(),
            sup,
            tray,
            update: UpdateState::Idle,
            taskbar_created,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

        if cfg.general.auto_update {
            SetTimer(Some(hwnd), TIMER_UPDATE_POLL, UPDATE_POLL_MS, None);
            let _ = PostMessageW(Some(hwnd), WM_APP_CHECK_UPDATE, WPARAM(0), LPARAM(0));
        }
        if open_settings || !silent {
            let _ = PostMessageW(Some(hwnd), WM_APP_SHOW_SETTINGS, WPARAM(0), LPARAM(0));
        }

        let mut msg = Default::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = CloseHandle(mutex);
        Ok(())
    }
}

extern "system" fn host_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCDESTROY {
        let p = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) } as *mut HostState;
        if !p.is_null() {
            drop(unsafe { Box::from_raw(p) });
        }
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    if msg == WM_DESTROY {
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    let p = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut HostState;
    if let Some(st) = unsafe { p.as_mut() } {
        match msg {
            WM_APP_TRAY => {
                let ev = (lparam.0 as u32) & 0xFFFF;
                if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP {
                    let ready = matches!(st.update, UpdateState::Ready { .. });
                    if let Some(cmd) = st.tray.show_menu(st.cfg.general.shell_mode, ready) {
                        st.run_tray(cmd);
                    }
                }
                return LRESULT(0);
            }
            WM_APP_SHOW_SETTINGS => {
                st.show_settings();
                return LRESULT(0);
            }
            WM_APP_SYNC => {
                st.cfg = config::load();
                sync_all(&st.cfg, &st.exe_dir);
                st.sup.reconcile(&st.cfg);
                unsafe {
                    if st.cfg.general.auto_update {
                        SetTimer(Some(st.hwnd), TIMER_UPDATE_POLL, UPDATE_POLL_MS, None);
                    } else {
                        let _ = KillTimer(Some(st.hwnd), TIMER_UPDATE_POLL);
                    }
                }
                return LRESULT(0);
            }
            WM_APP_RESTART_MODULES => {
                st.cfg = config::load();
                sync_all(&st.cfg, &st.exe_dir);
                st.sup.shutdown();
                st.sup.reconcile(&st.cfg);
                return LRESULT(0);
            }
            WM_APP_OPEN_EXPLORER => {
                st.sup.open_explorer(None, st.cfg.explorer.use_rustyfiles);
                return LRESULT(0);
            }
            WM_APP_CHECK_UPDATE => {
                st.trigger_update_check();
                return LRESULT(0);
            }
            WM_TIMER if wparam.0 == TIMER_UPDATE_POLL => {
                st.trigger_update_check();
                return LRESULT(0);
            }
            WM_APP_UPDATE_RESULT => {
                let res = unsafe { Box::from_raw(lparam.0 as *mut UpdateState) };
                st.update = *res;
                settings_ui::refresh_update(st.update.clone());
                return LRESULT(0);
            }
            WM_APP_INSTALL_UPDATE => {
                if let UpdateState::Ready { zip_path, .. } = &st.update {
                    if updater::apply_staged_update(zip_path).is_ok() {
                        st.sup.shutdown();
                        unsafe {
                            let _ = DestroyWindow(st.hwnd);
                        }
                    }
                }
                return LRESULT(0);
            }
            m if m == st.taskbar_created && m != 0 => {
                st.tray.readd();
                return LRESULT(0);
            }
            _ => {}
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

impl HostState {
    fn trigger_update_check(&mut self) {
        if matches!(self.update, UpdateState::Checking) {
            return;
        }
        self.update = UpdateState::Checking;
        settings_ui::refresh_update(self.update.clone());
        let hwnd_raw = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let res = Box::new(updater::check_blocking());
            let ptr = Box::into_raw(res);
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_UPDATE_RESULT, WPARAM(0), LPARAM(ptr as isize));
            }
        });
    }

    fn run_tray(&mut self, cmd: TrayCommand) {
        match cmd {
            TrayCommand::OpenSettings => self.show_settings(),
            TrayCommand::OpenExplorer => self.sup.open_explorer(None, self.cfg.explorer.use_rustyfiles),
            TrayCommand::ToggleShellMode => {
                self.cfg.general.shell_mode = match self.cfg.general.shell_mode {
                    ShellMode::Winrust => ShellMode::Wacos,
                    ShellMode::Wacos => ShellMode::Winrust,
                };
                let _ = config::save(&self.cfg);
                unsafe {
                    let _ = PostMessageW(Some(self.hwnd), WM_APP_SYNC, WPARAM(0), LPARAM(0));
                }
            }
            TrayCommand::CheckUpdate => self.trigger_update_check(),
            TrayCommand::InstallUpdate => unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_APP_INSTALL_UPDATE, WPARAM(0), LPARAM(0));
            },
            TrayCommand::Restart => {
                self.sup.shutdown();
                if let Ok(exe) = std::env::current_exe() {
                    let _ = Command::new(exe).spawn();
                }
                unsafe {
                    let _ = DestroyWindow(self.hwnd);
                }
            }
            TrayCommand::Quit => {
                self.sup.shutdown();
                unsafe {
                    let _ = DestroyWindow(self.hwnd);
                }
            }
        }
    }
}
