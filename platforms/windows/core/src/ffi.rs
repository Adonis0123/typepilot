#![allow(clippy::upper_case_acronyms)]

use std::ffi::c_void;

pub type BOOL = i32;
pub type DWORD = u32;
pub type WORD = u16;
pub type LONG = i32;
pub type HRESULT = i32;
pub type HANDLE = *mut c_void;
pub type HWND = isize;
pub type HMENU = isize;
pub type HICON = isize;
pub type HDC = isize;
pub type HBITMAP = isize;
pub type HGDIOBJ = isize;
pub type HINSTANCE = isize;
pub type HKEY = isize;
pub type HWINEVENTHOOK = isize;
pub type WinEventProc =
    unsafe extern "system" fn(HWINEVENTHOOK, DWORD, HWND, LONG, LONG, DWORD, DWORD);

pub const ERROR_ALREADY_EXISTS: DWORD = 183;
pub const COINIT_MULTITHREADED: DWORD = 0x0;
pub const CLSCTX_INPROC_SERVER: DWORD = 0x1;

pub const EVENT_OBJECT_FOCUS: DWORD = 0x8005;
pub const EVENT_SYSTEM_FOREGROUND: DWORD = 0x0003;
pub const EVENT_SYSTEM_DESKTOPSWITCH: DWORD = 0x0020;
pub const WINEVENT_OUTOFCONTEXT: DWORD = 0x0000;
pub const WINEVENT_SKIPOWNPROCESS: DWORD = 0x0002;

pub const WM_NULL: u32 = 0x0000;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_ENDSESSION: u32 = 0x0016;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_CONTEXTMENU: u32 = 0x007B;
pub const WM_APP: u32 = 0x8000;

pub const WM_APP_TRAY: u32 = WM_APP + 1;
pub const WM_APP_FOREGROUND: u32 = WM_APP + 2;
pub const WM_APP_DESKTOP_SWITCH: u32 = WM_APP + 3;
pub const WM_APP_RELOAD_FILES: u32 = WM_APP + 4;
pub const WM_APP_CHROME_AREA: u32 = WM_APP + 5;
pub const WM_APP_SAVE_DONE: u32 = WM_APP + 6;
pub const WM_APP_CHROME_FOCUS: u32 = WM_APP + 7;
pub const WM_POWERBROADCAST: u32 = 0x0218;
pub const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;

pub const WS_OVERLAPPED: DWORD = 0x0000_0000;
pub const SW_RESTORE: i32 = 9;
pub const IMAGE_ICON: u32 = 1;
pub const SM_CXSMICON: i32 = 49;
pub const SM_CYSMICON: i32 = 50;

pub const NIM_ADD: DWORD = 0x0000_0000;
pub const NIM_MODIFY: DWORD = 0x0000_0001;
pub const NIM_DELETE: DWORD = 0x0000_0002;
pub const NIF_MESSAGE: DWORD = 0x0000_0001;
pub const NIF_ICON: DWORD = 0x0000_0002;
pub const NIF_TIP: DWORD = 0x0000_0004;

pub const MF_STRING: u32 = 0x0000_0000;
pub const MF_GRAYED: u32 = 0x0000_0001;
pub const MF_DISABLED: u32 = 0x0000_0002;
pub const MF_CHECKED: u32 = 0x0000_0008;
pub const MF_POPUP: u32 = 0x0000_0010;
pub const MF_SEPARATOR: u32 = 0x0000_0800;

pub const TPM_RIGHTBUTTON: u32 = 0x0002;
pub const TPM_BOTTOMALIGN: u32 = 0x0020;
pub const TPM_NONOTIFY: u32 = 0x0080;
pub const TPM_RETURNCMD: u32 = 0x0100;

pub const HKEY_CURRENT_USER: HKEY = -2147483647isize;
pub const KEY_READ: DWORD = 0x20019;

pub const BI_RGB: DWORD = 0;
pub const DIB_RGB_COLORS: u32 = 0;

pub const UIA_EDIT_CONTROL_TYPE_ID: i32 = 50004;
pub const UIA_DOCUMENT_CONTROL_TYPE_ID: i32 = 50030;
pub const UIA_WINDOW_CONTROL_TYPE_ID: i32 = 50032;

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

pub const CLSID_CUI_AUTOMATION8: Guid = Guid {
    data1: 0xE22A_D333,
    data2: 0xB25F,
    data3: 0x460C,
    data4: [0x83, 0xD0, 0x05, 0x81, 0x10, 0x73, 0x95, 0xC9],
};
pub const IID_IUI_AUTOMATION2: Guid = Guid {
    data1: 0x3472_3AFF,
    data2: 0x0C9D,
    data3: 0x49D0,
    data4: [0x98, 0x96, 0x7A, 0xB5, 0x2D, 0xF8, 0xCD, 0x8A],
};

#[repr(C)]
struct LastInputInfo {
    size: u32,
    time: u32,
}

pub fn last_input_time() -> Option<u32> {
    let mut info = LastInputInfo {
        size: std::mem::size_of::<LastInputInfo>() as u32,
        time: 0,
    };
    (unsafe { GetLastInputInfo(&mut info) } != 0).then_some(info.time)
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Point {
    pub x: LONG,
    pub y: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Msg {
    pub hwnd: HWND,
    pub message: u32,
    pub wparam: usize,
    pub lparam: isize,
    pub time: DWORD,
    pub pt: Point,
}

#[repr(C)]
pub struct WndClassW {
    pub style: u32,
    pub wnd_proc: unsafe extern "system" fn(HWND, u32, usize, isize) -> isize,
    pub cls_extra: i32,
    pub wnd_extra: i32,
    pub instance: HINSTANCE,
    pub icon: HICON,
    pub cursor: isize,
    pub background: isize,
    pub menu_name: *const u16,
    pub class_name: *const u16,
}

#[repr(C)]
pub struct NotifyIconDataW {
    pub cb_size: DWORD,
    pub hwnd: HWND,
    pub u_id: u32,
    pub u_flags: u32,
    pub u_callback_message: u32,
    pub h_icon: HICON,
    pub sz_tip: [u16; 128],
    pub dw_state: DWORD,
    pub dw_state_mask: DWORD,
    pub sz_info: [u16; 256],
    pub u_version: u32,
    pub sz_info_title: [u16; 64],
    pub dw_info_flags: DWORD,
    pub guid_item: Guid,
    pub h_balloon_icon: HICON,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct BitmapInfoHeader {
    pub size: DWORD,
    pub width: LONG,
    pub height: LONG,
    pub planes: WORD,
    pub bit_count: WORD,
    pub compression: DWORD,
    pub size_image: DWORD,
    pub x_pels_per_meter: LONG,
    pub y_pels_per_meter: LONG,
    pub clr_used: DWORD,
    pub clr_important: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct BitmapInfo {
    pub header: BitmapInfoHeader,
    pub colors: [u32; 1],
}

#[repr(C)]
pub struct IconInfo {
    pub f_icon: BOOL,
    pub x_hotspot: DWORD,
    pub y_hotspot: DWORD,
    pub hbm_mask: HBITMAP,
    pub hbm_color: HBITMAP,
}

#[repr(C)]
pub struct SafeArrayBound {
    pub c_elements: u32,
    pub l_lbound: i32,
}

#[repr(C)]
pub struct SafeArray {
    pub c_dims: u16,
    pub f_features: u16,
    pub cb_elements: u32,
    pub c_locks: u32,
    pub pv_data: *mut c_void,
    pub rgsabound: [SafeArrayBound; 1],
}

#[repr(C)]
pub struct ComObject {
    pub vtbl: *const *const c_void,
}

pub unsafe fn com_release(obj: *mut ComObject) -> u32 {
    if obj.is_null() {
        return 0;
    }
    let f: unsafe extern "system" fn(*mut ComObject) -> u32 =
        unsafe { std::mem::transmute(*(*obj).vtbl.add(2)) };
    unsafe { f(obj) }
}

pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn copy_wide_trunc(dst: &mut [u16], text: &str) {
    dst.fill(0);
    let max = dst.len().saturating_sub(1);
    for (slot, ch) in dst[..max].iter_mut().zip(text.encode_utf16()) {
        *slot = ch;
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetModuleHandleW(module_name: *const u16) -> HINSTANCE;
    pub fn GetLastError() -> DWORD;
    pub fn OpenEventW(access: DWORD, inherit: BOOL, name: *const u16) -> HANDLE;
    pub fn SetEvent(event: HANDLE) -> BOOL;
    pub fn CreateMutexW(attrs: *mut c_void, initial_owner: BOOL, name: *const u16) -> HANDLE;
    pub fn CloseHandle(h: HANDLE) -> BOOL;
}

#[link(name = "user32")]
unsafe extern "system" {
    pub fn RegisterClassW(wc: *const WndClassW) -> u16;
    pub fn CreateWindowExW(
        ex_style: DWORD,
        class_name: *const u16,
        window_name: *const u16,
        style: DWORD,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: HWND,
        menu: HMENU,
        instance: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    pub fn DestroyWindow(hwnd: HWND) -> BOOL;
    pub fn DefWindowProcW(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize;
    pub fn GetMessageW(msg: *mut Msg, hwnd: HWND, min: u32, max: u32) -> BOOL;
    pub fn TranslateMessage(msg: *const Msg) -> BOOL;
    pub fn DispatchMessageW(msg: *const Msg) -> isize;
    pub fn PostMessageW(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> BOOL;
    pub fn PostQuitMessage(exit_code: i32);
    pub fn RegisterWindowMessageW(string: *const u16) -> u32;
    pub fn SetTimer(hwnd: HWND, id_event: usize, elapse: u32, timer_func: *const c_void) -> usize;
    pub fn KillTimer(hwnd: HWND, id_event: usize) -> BOOL;
    pub fn SetWinEventHook(
        event_min: DWORD,
        event_max: DWORD,
        hmod_win_event_proc: HINSTANCE,
        win_event_proc: WinEventProc,
        id_process: DWORD,
        id_thread: DWORD,
        dw_flags: DWORD,
    ) -> HWINEVENTHOOK;
    pub fn UnhookWinEvent(hook: HWINEVENTHOOK) -> BOOL;
    pub fn GetCursorPos(point: *mut Point) -> BOOL;
    fn GetLastInputInfo(info: *mut LastInputInfo) -> BOOL;
    pub fn IsChild(parent: HWND, child: HWND) -> BOOL;
    pub fn GetForegroundWindow() -> HWND;
    pub fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, flags: u32) -> i32;
    pub fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    pub fn ShowWindow(hwnd: HWND, cmd_show: i32) -> BOOL;
    pub fn IsWindowVisible(hwnd: HWND) -> BOOL;
    pub fn EnumWindows(cb: unsafe extern "system" fn(HWND, isize) -> BOOL, lparam: isize) -> BOOL;
    pub fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut DWORD) -> DWORD;
    pub fn CreatePopupMenu() -> HMENU;
    pub fn DestroyMenu(menu: HMENU) -> BOOL;
    pub fn AppendMenuW(menu: HMENU, flags: u32, id_new_item: usize, new_item: *const u16) -> BOOL;
    pub fn TrackPopupMenu(
        menu: HMENU,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: HWND,
        rect: *const c_void,
    ) -> BOOL;
    pub fn GetSystemMetrics(index: i32) -> i32;
    pub fn LoadImageW(
        hinst: HINSTANCE,
        name: *const u16,
        image_type: u32,
        cx: i32,
        cy: i32,
        fu_load: u32,
    ) -> HANDLE;
    pub fn CreateIconIndirect(icon_info: *const IconInfo) -> HICON;
    pub fn DestroyIcon(icon: HICON) -> BOOL;
}

#[link(name = "shell32")]
unsafe extern "system" {
    pub fn Shell_NotifyIconW(message: DWORD, data: *mut NotifyIconDataW) -> BOOL;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn CreateCompatibleDC(hdc: HDC) -> HDC;
    pub fn DeleteDC(hdc: HDC) -> BOOL;
    pub fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BitmapInfo,
        usage: u32,
        ppv_bits: *mut *mut c_void,
        hsection: HANDLE,
        offset: DWORD,
    ) -> HBITMAP;
    pub fn CreateBitmap(
        width: i32,
        height: i32,
        planes: u32,
        bit_count: u32,
        bits: *const c_void,
    ) -> HBITMAP;
    pub fn DeleteObject(ho: HGDIOBJ) -> BOOL;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    pub fn RegOpenKeyExW(
        hkey: HKEY,
        sub_key: *const u16,
        options: DWORD,
        sam_desired: DWORD,
        result: *mut HKEY,
    ) -> LONG;
    pub fn RegQueryValueExW(
        hkey: HKEY,
        value_name: *const u16,
        reserved: *mut DWORD,
        reg_type: *mut DWORD,
        data: *mut u8,
        cb_data: *mut DWORD,
    ) -> LONG;
    pub fn RegCloseKey(hkey: HKEY) -> LONG;
}

#[link(name = "ole32")]
unsafe extern "system" {
    pub fn CoInitializeEx(reserved: *mut c_void, coinit: DWORD) -> HRESULT;
    pub fn CoUninitialize();
    pub fn CoCreateInstance(
        rclsid: *const Guid,
        outer: *mut c_void,
        cls_context: DWORD,
        riid: *const Guid,
        ppv: *mut *mut ComObject,
    ) -> HRESULT;
}

#[link(name = "oleaut32")]
unsafe extern "system" {
    pub fn SysFreeString(bstr: *mut u16);
    pub fn SysStringLen(bstr: *mut u16) -> u32;
    pub fn SafeArrayDestroy(psa: *mut SafeArray) -> HRESULT;
}
