//! Quit only the two binaries belonging to this installation. Holding the
//! process handle across the wait also protects against reuse of a process ID.
use crate::ffi::*;
use std::{
    io,
    mem::{size_of, zeroed},
    path::Path,
    ptr,
    time::{Duration, Instant},
};

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

struct Process {
    handle: Handle,
    pid: u32,
    core: bool,
}

fn process_in(dir: &Path, entry: &ProcessEntry32W) -> Option<Process> {
    let end = entry.sz_exe_file.iter().position(|&c| c == 0)?;
    let name = String::from_utf16_lossy(&entry.sz_exe_file[..end]).to_ascii_lowercase();
    if !matches!(name.as_str(), "typepilot.exe" | "typepilot-panel.exe") {
        return None;
    }
    let pid = entry.th32_process_id;
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, pid) };
    if h.is_null() {
        return None;
    }
    let handle = Handle(h);
    let mut buf = [0; 32768];
    let mut len = buf.len() as u32;
    if unsafe { QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) } == 0 {
        return None;
    }
    let full = String::from_utf16_lossy(&buf[..len as usize]);
    crate::files::same_program(Path::new(&full), &dir.join(&name)).then_some(Process {
        handle,
        pid,
        core: name == "typepilot.exe",
    })
}

unsafe extern "system" fn request_close(hwnd: HWND, data: isize) -> i32 {
    let processes = unsafe { &*(data as *const Vec<Process>) };
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    if let Some(p) = processes.iter().find(|p| p.pid == pid) {
        if p.core {
            let mut class = [0; 64];
            let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
            if len <= 0
                || String::from_utf16_lossy(&class[..len as usize])
                    != "TypePilotResidentHiddenWindow"
            {
                return 1;
            }
        } else if unsafe { IsWindowVisible(hwnd) } == 0 {
            return 1;
        }
        unsafe {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
    }
    1
}

pub fn stop(dir: &Path, automatic: bool) -> io::Result<bool> {
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap.is_null() || snap == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let snap = Handle(snap);
    let mut processes = Vec::new();
    let mut entry: ProcessEntry32W = unsafe { zeroed() };
    entry.dw_size = size_of::<ProcessEntry32W>() as u32;
    if unsafe { Process32FirstW(snap.0, &mut entry) } == 0 {
        return Err(io::Error::last_os_error());
    }
    loop {
        if let Some(process) = process_in(dir, &entry) {
            processes.push(process);
        }
        if unsafe { Process32NextW(snap.0, &mut entry) } == 0 {
            break;
        }
    }
    // A background update may neither dismiss an open editor nor restart
    // a resident the user quit during the download.
    if automatic && (processes.len() != 1 || !processes[0].core) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    if processes.is_empty() {
        return Ok(false);
    }
    unsafe {
        EnumWindows(request_close, ptr::from_ref(&processes) as isize);
    }
    let deadline = Instant::now() + Duration::from_secs(4);
    for process in &processes {
        let timeout = deadline
            .saturating_duration_since(Instant::now())
            .as_millis() as u32;
        if unsafe { WaitForSingleObject(process.handle.0, timeout) } != 0 {
            return Err(io::Error::other("TypePilot 仍在运行。请从托盘退出后重试。"));
        }
    }
    Ok(processes.iter().any(|p| p.core))
}
