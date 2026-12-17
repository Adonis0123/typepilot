//! Only the short-lived updater displays UI. Canceling drops the result
//! receiver. The network thread can never start or replace a program.
use super::runtime::Download;
use crate::to_wide_null;
use std::{io, ptr, sync::mpsc, thread, time::Duration};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{Controls::*, WindowsAndMessaging::*},
};

fn message(text: &str, style: u32) -> i32 {
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            to_wide_null(text).as_ptr(),
            to_wide_null("TypePilot 更新").as_ptr(),
            style,
        )
    }
}

pub fn ask(text: &str) -> bool {
    message(text, MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION) == IDYES
}
pub fn notice(text: &str) {
    message(text, MB_ICONINFORMATION);
}
pub fn failure(err: &io::Error) {
    let text = match err.kind() {
        io::ErrorKind::InvalidData => "更新文件未通过验证。请保留当前版本，稍后重试。",
        io::ErrorKind::TimedOut => "连接 GitHub 超时。请检查网络连接后重试。",
        io::ErrorKind::AlreadyExists => "另一个更新任务正在运行，请稍后再试。",
        io::ErrorKind::NotConnected => "无法从 GitHub 获取更新。请检查网络连接后重试。",
        _ => "无法完成更新。请检查安装目录权限，或下载新的安装包。",
    };
    message(text, MB_ICONERROR);
}

unsafe extern "system" fn created(hwnd: HWND, msg: u32, _: usize, _: isize, data: isize) -> i32 {
    if msg == TDN_CREATED as u32 {
        // TaskDialogIndirect runs the callback synchronously on this thread.
        let ready = unsafe { &*(data as *const mpsc::Sender<usize>) };
        let _ = ready.send(hwnd as usize);
        unsafe {
            PostMessageW(hwnd, TDM_SET_PROGRESS_BAR_MARQUEE as u32, 1, 0);
        }
    }
    0
}

pub fn progress(
    work: impl FnOnce() -> io::Result<Download> + Send + 'static,
) -> io::Result<Download> {
    let (ready, start) = mpsc::channel::<usize>();
    let (send, result) = mpsc::channel();
    thread::Builder::new().spawn(move || {
        let Ok(hwnd) = start.recv_timeout(Duration::from_secs(10)) else {
            return;
        };
        let hwnd = hwnd as HWND;
        if send.send(work()).is_ok() {
            let mut pid = 0;
            unsafe {
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid == std::process::id() {
                    PostMessageW(hwnd, TDM_CLICK_BUTTON as u32, IDCANCEL as usize, 0);
                }
            }
        }
    })?;
    let title = to_wide_null("TypePilot 更新");
    let heading = to_wide_null("正在检查 Windows 社区预览版…");
    let body = to_wide_null("从 GitHub 下载并验签。安装前会请你确认。");
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_SHOW_MARQUEE_PROGRESS_BAR | TDF_ALLOW_DIALOG_CANCELLATION,
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        pszWindowTitle: title.as_ptr(),
        pszMainInstruction: heading.as_ptr(),
        pszContent: body.as_ptr(),
        pfCallback: Some(created),
        lpCallbackData: ptr::from_ref(&ready) as isize,
        ..Default::default()
    };
    if unsafe { TaskDialogIndirect(&config, ptr::null_mut(), ptr::null_mut(), ptr::null_mut()) } < 0
    {
        return Err(io::Error::last_os_error());
    }
    result.try_recv().unwrap_or(Ok(Download::Canceled))
}
