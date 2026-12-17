use crate::{ffi::*, path_to_wide_null, to_wide_null};
use std::{
    ffi::{OsString, c_void},
    io,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr,
};
pub fn known_folder_path(folder_id: &Guid) -> Option<PathBuf> {
    let mut raw: *mut u16 = ptr::null_mut();
    let hr = unsafe { SHGetKnownFolderPath(folder_id, 0, 0, &mut raw) };
    if hr < 0 || raw.is_null() {
        return None;
    }
    let mut len = 0usize;
    unsafe {
        while *raw.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(raw, len);
        let os = OsString::from_wide(slice);
        CoTaskMemFree(raw.cast::<c_void>());
        Some(PathBuf::from(os))
    }
}

fn check(hr: HRESULT, operation: &str) -> io::Result<()> {
    if hr < 0 {
        Err(io::Error::other(format!(
            "快捷方式{operation}失败 (0x{hr:08X})"
        )))
    } else {
        Ok(())
    }
}

// Each returned COM interface owns one reference, including QueryInterface results.
struct Interface(*mut c_void);
impl Drop for Interface {
    fn drop(&mut self) {
        unsafe {
            let vtbl = &*(*self.0.cast::<IUnknown>()).vtbl;
            (vtbl.release)(self.0);
        }
    }
}

#[repr(C)]
struct IUnknown {
    vtbl: *const IUnknownVtbl,
}
#[repr(C)]
struct IUnknownVtbl {
    query: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

impl Interface {
    fn link() -> io::Result<Self> {
        let mut link = ptr::null_mut();
        check(
            unsafe {
                CoCreateInstance(
                    &CLSID_SHELL_LINK,
                    ptr::null_mut(),
                    CLSCTX_INPROC_SERVER,
                    &IID_ISHELL_LINK_W,
                    &mut link,
                )
            },
            "初始化",
        )?;
        if link.is_null() {
            return Err(io::Error::other("快捷方式初始化失败"));
        }
        Ok(Self(link))
    }

    fn query(&self, id: &Guid) -> io::Result<Self> {
        let mut object = ptr::null_mut();
        let vtbl = unsafe { &*(*self.0.cast::<IUnknown>()).vtbl };
        check(unsafe { (vtbl.query)(self.0, id, &mut object) }, "读取接口")?;
        if object.is_null() {
            return Err(io::Error::other("无法获取快捷方式接口"));
        }
        Ok(Self(object))
    }
}

pub fn points_to(path: &Path, target: &Path) -> io::Result<bool> {
    let link = Interface::link()?;
    let persist = link.query(&IID_IPERSIST_FILE)?;
    let mut buf = [0; 32768];
    unsafe {
        let pf = &*(*persist.0.cast::<IPersistFileObj>()).lp_vtbl;
        check(
            (pf.load)(persist.0, path_to_wide_null(path).as_ptr(), 0),
            "读取",
        )?;
        let sl = &*(*link.0.cast::<IShellLinkWObj>()).lp_vtbl;
        check(
            (sl.get_path)(
                link.0,
                buf.as_mut_ptr(),
                buf.len() as i32,
                ptr::null_mut(),
                0,
            ),
            "读取目标",
        )?;
    }
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    Ok(crate::files::same_program(
        Path::new(&OsString::from_wide(&buf[..end])),
        target,
    ))
}

pub fn create_shortcut(path: &Path, dir: &Path) -> io::Result<()> {
    let link = Interface::link()?;
    let persist = link.query(&IID_IPERSIST_FILE)?;
    let store = link.query(&IID_IPROPERTY_STORE)?;
    let aumid = to_wide_null("app.typepilot.panel");
    let value = PropVariant {
        vt: VT_LPWSTR,
        reserved1: 0,
        reserved2: 0,
        reserved3: 0,
        ptr_val: aumid.as_ptr(),
        pad: 0,
    };
    unsafe {
        let sl = &*(*link.0.cast::<IShellLinkWObj>()).lp_vtbl;
        check(
            (sl.set_path)(
                link.0,
                path_to_wide_null(&dir.join("typepilot.exe")).as_ptr(),
            ),
            "设置目标",
        )?;
        check(
            (sl.set_arguments)(link.0, to_wide_null("--open-panel").as_ptr()),
            "设置参数",
        )?;
        check(
            (sl.set_working_directory)(link.0, path_to_wide_null(dir).as_ptr()),
            "设置目录",
        )?;
        check(
            (sl.set_description)(link.0, to_wide_null("TypePilot").as_ptr()),
            "设置描述",
        )?;
        check(
            (sl.set_icon_location)(
                link.0,
                path_to_wide_null(&dir.join("TypePilot.ico")).as_ptr(),
                0,
            ),
            "设置图标",
        )?;
        let properties = &*(*store.0.cast::<IPropertyStoreObj>()).lp_vtbl;
        check(
            (properties.set_value)(store.0, &PKEY_APP_USER_MODEL_ID, &value),
            "设置应用标识",
        )?;
        check((properties.commit)(store.0), "保存应用标识")?;
        let pf = &*(*persist.0.cast::<IPersistFileObj>()).lp_vtbl;
        check(
            (pf.save)(persist.0, path_to_wide_null(path).as_ptr(), 1),
            "保存",
        )?;
    }
    Ok(())
}
