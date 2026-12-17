//! Resolve installed paths through the shell even if a launcher overrides LOCALAPPDATA.
use crate::ffi::*;
use std::{ffi::OsString, io, os::windows::ffi::OsStringExt, path::PathBuf, ptr};

fn known_folder(folder: &Guid) -> io::Result<PathBuf> {
    let mut raw = ptr::null_mut();
    let hr = unsafe { SHGetKnownFolderPath(folder, 0, 0, &mut raw) };
    let path = if hr < 0 || raw.is_null() {
        Err(io::Error::other(
            "无法读取 Windows 用户目录。请登录后重试。",
        ))
    } else {
        // The shell owns the allocation until we release it, including on failure.
        unsafe {
            let mut len = 0;
            while *raw.add(len) != 0 {
                len += 1;
            }
            Ok(PathBuf::from(OsString::from_wide(
                std::slice::from_raw_parts(raw, len),
            )))
        }
    };
    unsafe { CoTaskMemFree(raw.cast()) };
    path
}

pub fn local_app_data() -> io::Result<PathBuf> {
    known_folder(&FOLDERID_LOCAL_APP_DATA)
}

pub fn start_menu_programs() -> io::Result<PathBuf> {
    known_folder(&FOLDERID_PROGRAMS)
}

pub fn desktop() -> io::Result<PathBuf> {
    known_folder(&FOLDERID_DESKTOP)
}
