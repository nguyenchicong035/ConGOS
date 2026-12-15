use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
};

use crate::config::{ConGOSConfig, ShellMode};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct Supervisor {
    exe_dir: PathBuf,
    job: HANDLE,
    dynamic: Option<Child>,
    wacos_shell: Option<Child>,
    wacos_titlebars: Option<Child>,
}

impl Supervisor {
    pub fn new(exe_dir: PathBuf) -> Self {
        let job = unsafe {
            let h = CreateJobObjectW(None, None).unwrap_or_default();
            if !h.is_invalid() {
                let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let _ = SetInformationJobObject(
                    h,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const _,
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
            }
            h
        };
        Self {
            exe_dir,
            job,
            dynamic: None,
            wacos_shell: None,
            wacos_titlebars: None,
        }
    }

    pub fn reconcile(&mut self, cfg: &ConGOSConfig) {
        prune(&mut self.dynamic);
        prune(&mut self.wacos_shell);
        prune(&mut self.wacos_titlebars);

        let want_dynamic = cfg.dynamic.enabled;
        let want_wacos_shell = cfg.general.shell_mode == ShellMode::Wacos;
        let want_titlebars = cfg.general.shell_mode == ShellMode::Winrust && cfg.wacos.titlebars;

        if want_dynamic {
            if self.dynamic.is_none() {
                self.dynamic = self.spawn_module("pixelperch.exe", &[]);
            }
        } else {
            stop(&mut self.dynamic);
        }

        if want_wacos_shell {
            if self.wacos_shell.is_none() {
                self.wacos_shell = self.spawn_module("WacOSShell.exe", &[]);
            }
        } else {
            stop(&mut self.wacos_shell);
        }

        if want_titlebars {
            if self.wacos_titlebars.is_none() {
                self.wacos_titlebars = self.spawn_module("WacOSTitleBars.exe", &[]);
            }
        } else {
            stop(&mut self.wacos_titlebars);
        }
    }

    pub fn open_explorer(&self, path: Option<&str>, use_rustyfiles: bool) {
        if use_rustyfiles {
            let rf = self.exe_dir.join("rustyfiles.exe");
            if rf.is_file() {
                let mut cmd = Command::new(rf);
                if let Some(p) = path {
                    cmd.arg(p);
                }
                let _ = cmd.spawn();
                return;
            }
        }
        let mut cmd = Command::new("explorer.exe");
        if let Some(p) = path {
            cmd.arg(p);
        }
        let _ = cmd.spawn();
    }

    pub fn shutdown(&mut self) {
        stop(&mut self.dynamic);
        stop(&mut self.wacos_shell);
        stop(&mut self.wacos_titlebars);
    }

    fn spawn_module(&self, exe_name: &str, args: &[&str]) -> Option<Child> {
        let bin = self.exe_dir.join(exe_name);
        if !bin.is_file() {
            return None;
        }
        let child = Command::new(bin)
            .args(args)
            .current_dir(&self.exe_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .ok()?;
        if !self.job.is_invalid() {
            unsafe {
                let _ = AssignProcessToJobObject(self.job, HANDLE(child.as_raw_handle() as *mut _));
            }
        }
        Some(child)
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        self.shutdown();
        if !self.job.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.job);
            }
        }
    }
}

fn prune(slot: &mut Option<Child>) {
    if let Some(child) = slot {
        if let Ok(Some(_)) = child.try_wait() {
            *slot = None;
        }
    }
}

fn stop(slot: &mut Option<Child>) {
    if let Some(mut child) = slot.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}
