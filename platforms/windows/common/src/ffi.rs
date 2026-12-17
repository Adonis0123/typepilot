#![allow(clippy::upper_case_acronyms)]

use std::ffi::c_void;

pub type BOOL = i32;
pub type DWORD = u32;
pub type WORD = u16;
pub type LONG = i32;
pub type HRESULT = i32;
pub type HANDLE = *mut c_void;
pub type HWND = isize;
pub type HICON = isize;
pub type HDC = isize;
pub type HBITMAP = isize;
pub type HGDIOBJ = isize;
pub type HKEY = isize;
pub type HKL = isize;

pub const INVALID_HANDLE_VALUE: HANDLE = (-1isize) as HANDLE;
pub const COINIT_APARTMENTTHREADED: DWORD = 0x2;
pub const RPC_E_CHANGED_MODE: HRESULT = -2147417850i32; // 0x80010106
pub const CLSCTX_INPROC_SERVER: DWORD = 0x1;

pub const SYNCHRONIZE: DWORD = 0x0010_0000;
pub const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
pub const WAIT_OBJECT_0: DWORD = 0;
pub const INFINITE: DWORD = 0xFFFF_FFFF;

pub const FILE_LIST_DIRECTORY: DWORD = 0x0000_0001;
pub const FILE_SHARE_READ: DWORD = 0x0000_0001;
pub const FILE_SHARE_WRITE: DWORD = 0x0000_0002;
pub const FILE_SHARE_DELETE: DWORD = 0x0000_0004;
pub const OPEN_EXISTING: DWORD = 3;
pub const FILE_FLAG_BACKUP_SEMANTICS: DWORD = 0x0200_0000;
pub const FILE_NOTIFY_CHANGE_FILE_NAME: DWORD = 0x0000_0001;
pub const FILE_NOTIFY_CHANGE_SIZE: DWORD = 0x0000_0008;
pub const FILE_NOTIFY_CHANGE_LAST_WRITE: DWORD = 0x0000_0010;
pub const FILE_NOTIFY_CHANGE_CREATION: DWORD = 0x0000_0040;

pub const WM_INPUTLANGCHANGEREQUEST: u32 = 0x0050;
pub const WM_SETICON: u32 = 0x0080;
pub const WM_IME_CONTROL: u32 = 0x0283;
pub const ICON_SMALL: usize = 0;
pub const ICON_BIG: usize = 1;
pub const IMAGE_ICON: u32 = 1;
pub const LR_SHARED: u32 = 0x0000_8000;
pub const SM_CXICON: i32 = 11;
pub const SM_CYICON: i32 = 12;
pub const SM_CXSMICON: i32 = 49;
pub const SM_CYSMICON: i32 = 50;
pub const GCLP_HICON: i32 = -14;
pub const GCLP_HICONSM: i32 = -34;
pub const IMC_GETCONVERSIONMODE: usize = 0x0001;
pub const IMC_SETCONVERSIONMODE: usize = 0x0002;
pub const IMC_GETOPENSTATUS: usize = 0x0005;
pub const IMC_SETOPENSTATUS: usize = 0x0006;

pub const SMTO_BLOCK: u32 = 0x0001;
pub const SMTO_ABORTIFHUNG: u32 = 0x0002;
pub const SMTO_ERRORONEXIT: u32 = 0x0020;

pub const GWL_EXSTYLE: i32 = -20;
pub const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
pub const DWMWA_CLOAKED: DWORD = 14;
pub const SW_SHOWNORMAL: i32 = 1;

pub const TF_PROFILETYPE_INPUTPROCESSOR: DWORD = 1;
pub const TF_PROFILETYPE_KEYBOARDLAYOUT: DWORD = 2;
pub const TF_IPP_FLAG_ENABLED: DWORD = 0x0000_0002;

pub const LOCALE_SLOCALIZEDDISPLAYNAME: DWORD = 0x0000_0002;

pub const HKEY_CURRENT_USER: HKEY = -2147483647isize; // 0x80000001
pub const HKEY_LOCAL_MACHINE: HKEY = -2147483646isize; // 0x80000002
pub const KEY_READ: u32 = 0x20019;
pub const KEY_WRITE: u32 = 0x20006;
pub const REG_BINARY: u32 = 3;
pub const REG_OPTION_NON_VOLATILE: u32 = 0;
pub const REG_SZ: u32 = 1;
pub const REG_DWORD: u32 = 4;

pub const BI_RGB: DWORD = 0;
pub const DIB_RGB_COLORS: u32 = 0;
pub const DI_NORMAL: u32 = 0x0003;

pub const OFN_HIDEREADONLY: DWORD = 0x0000_0004;
pub const OFN_NOCHANGEDIR: DWORD = 0x0000_0008;
pub const OFN_PATHMUSTEXIST: DWORD = 0x0000_0800;
pub const OFN_FILEMUSTEXIST: DWORD = 0x0000_1000;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub fn format_upper(&self) -> String {
        format!(
            "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        )
    }
}

pub const FOLDERID_LOCAL_APP_DATA: Guid = Guid {
    data1: 0xF1B3_2785,
    data2: 0x6FBA,
    data3: 0x4FCF,
    data4: [0x9D, 0x55, 0x7B, 0x8E, 0x7F, 0x15, 0x70, 0x91],
};

pub const FOLDERID_DESKTOP: Guid = Guid {
    data1: 0xB4BF_CC3A,
    data2: 0xDB2C,
    data3: 0x424C,
    data4: [0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41],
};

pub const FOLDERID_PROGRAMS: Guid = Guid {
    data1: 0xA77F_5D77,
    data2: 0x2E2B,
    data3: 0x44C3,
    data4: [0xA6, 0xA2, 0xAB, 0xA6, 0x01, 0x05, 0x4A, 0x51],
};

pub const CLSID_TF_INPUT_PROCESSOR_PROFILES: Guid = Guid {
    data1: 0x33C5_3A50,
    data2: 0xF456,
    data3: 0x4884,
    data4: [0xB0, 0x49, 0x85, 0xFD, 0x64, 0x3E, 0xCF, 0xED],
};
pub const IID_ITF_INPUT_PROCESSOR_PROFILE_MGR: Guid = Guid {
    data1: 0x71C6_E74C,
    data2: 0x0F28,
    data3: 0x11D8,
    data4: [0xA8, 0x2A, 0x00, 0x06, 0x5B, 0x84, 0x43, 0x5C],
};
pub const IID_ITF_INPUT_PROCESSOR_PROFILES: Guid = Guid {
    data1: 0x1F02_B6C5,
    data2: 0x7842,
    data3: 0x4EE6,
    data4: [0x8A, 0x0B, 0x9A, 0x24, 0x18, 0x3A, 0x95, 0xCA],
};
pub const GUID_TFCAT_TIP_KEYBOARD: Guid = Guid {
    data1: 0x3474_5C63,
    data2: 0xB2F0,
    data3: 0x4784,
    data4: [0x8B, 0x67, 0x5E, 0x12, 0xC8, 0x70, 0x1A, 0x31],
};

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TfInputProcessorProfile {
    pub profile_type: DWORD,
    pub langid: WORD,
    pub clsid: Guid,
    pub guid_profile: Guid,
    pub catid: Guid,
    pub hkl_substitute: HKL,
    pub caps: DWORD,
    pub hkl: HKL,
    pub flags: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct GuiThreadInfo {
    pub cb_size: DWORD,
    pub flags: DWORD,
    pub hwnd_active: HWND,
    pub hwnd_focus: HWND,
    pub hwnd_capture: HWND,
    pub hwnd_menu_owner: HWND,
    pub hwnd_move_size: HWND,
    pub hwnd_caret: HWND,
    pub rc_caret: Rect,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SystemTime {
    pub year: WORD,
    pub month: WORD,
    pub day_of_week: WORD,
    pub day: WORD,
    pub hour: WORD,
    pub minute: WORD,
    pub second: WORD,
    pub milliseconds: WORD,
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
#[derive(Clone, Copy)]
pub struct IconInfo {
    pub f_icon: BOOL,
    pub x_hotspot: DWORD,
    pub y_hotspot: DWORD,
    pub hbm_mask: HBITMAP,
    pub hbm_color: HBITMAP,
}

#[repr(C)]
pub struct OpenFileNameW {
    pub struct_size: DWORD,
    pub hwnd_owner: HWND,
    pub h_instance: isize,
    pub filter: *const u16,
    pub custom_filter: *mut u16,
    pub max_cust_filter: DWORD,
    pub filter_index: DWORD,
    pub file: *mut u16,
    pub max_file: DWORD,
    pub file_title: *mut u16,
    pub max_file_title: DWORD,
    pub initial_dir: *const u16,
    pub title: *const u16,
    pub flags: DWORD,
    pub file_offset: WORD,
    pub file_extension: WORD,
    pub def_ext: *const u16,
    pub cust_data: isize,
    pub lpfn_hook: *const c_void,
    pub template_name: *const u16,
    pub pv_reserved: *mut c_void,
    pub dw_reserved: DWORD,
    pub flags_ex: DWORD,
}

#[repr(C)]
pub struct ComObject {
    pub vtbl: *const *const c_void,
}

pub unsafe fn com_query_interface(
    obj: *mut ComObject,
    iid: &Guid,
    out: *mut *mut ComObject,
) -> HRESULT {
    let f: unsafe extern "system" fn(*mut ComObject, *const Guid, *mut *mut ComObject) -> HRESULT =
        unsafe { std::mem::transmute(*(*obj).vtbl.add(0)) };
    unsafe { f(obj, iid, out) }
}

pub unsafe fn com_release(obj: *mut ComObject) -> u32 {
    if obj.is_null() {
        return 0;
    }
    let f: unsafe extern "system" fn(*mut ComObject) -> u32 =
        unsafe { std::mem::transmute(*(*obj).vtbl.add(2)) };
    unsafe { f(obj) }
}

pub struct ComScope {
    should_uninit: bool,
}

impl ComScope {
    pub fn init_sta() -> Option<Self> {
        let hr = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED) };
        if hr >= 0 {
            Some(Self {
                should_uninit: true,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            Some(Self {
                should_uninit: false,
            })
        } else {
            None
        }
    }
}

impl Drop for ComScope {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe { CoUninitialize() };
        }
    }
}

pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide_slice(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn CloseHandle(h: HANDLE) -> BOOL;
    pub fn GetCurrentProcessId() -> DWORD;
    pub fn GetModuleHandleW(module_name: *const u16) -> isize;
    pub fn OpenMutexW(desired_access: DWORD, inherit: BOOL, name: *const u16) -> HANDLE;
    pub fn CreateEventW(
        attrs: *mut c_void,
        manual_reset: BOOL,
        initial_state: BOOL,
        name: *const u16,
    ) -> HANDLE;
    pub fn OpenEventW(desired_access: DWORD, inherit: BOOL, name: *const u16) -> HANDLE;
    pub fn SetEvent(event: HANDLE) -> BOOL;
    pub fn ResetEvent(event: HANDLE) -> BOOL;
    pub fn WaitForSingleObject(handle: HANDLE, ms: DWORD) -> DWORD;
    pub fn OpenProcess(access: DWORD, inherit: BOOL, pid: DWORD) -> HANDLE;
    pub fn QueryFullProcessImageNameW(
        proc: HANDLE,
        flags: DWORD,
        exe_name: *mut u16,
        size: *mut DWORD,
    ) -> BOOL;
    pub fn GetLocalTime(st: *mut SystemTime);
    pub fn GetLocaleInfoW(locale: DWORD, lctype: DWORD, data: *mut u16, cch: i32) -> i32;
    pub fn CreateFileW(
        name: *const u16,
        access: DWORD,
        share: DWORD,
        sec: *mut c_void,
        disp: DWORD,
        flags: DWORD,
        template: HANDLE,
    ) -> HANDLE;
    pub fn ReadDirectoryChangesW(
        dir: HANDLE,
        buffer: *mut c_void,
        buffer_len: DWORD,
        watch_subtree: BOOL,
        notify_filter: DWORD,
        bytes_returned: *mut DWORD,
        overlapped: *mut c_void,
        completion: *mut c_void,
    ) -> BOOL;
}

#[link(name = "user32")]
unsafe extern "system" {
    pub fn GetForegroundWindow() -> HWND;
    pub fn IsWindow(hwnd: HWND) -> BOOL;
    pub fn WaitForInputIdle(process: HANDLE, ms: DWORD) -> DWORD;
    pub fn IsWindowVisible(hwnd: HWND) -> BOOL;
    pub fn IsIconic(hwnd: HWND) -> BOOL;
    pub fn IsChild(parent: HWND, child: HWND) -> BOOL;
    pub fn GetWindowRect(hwnd: HWND, rect: *mut Rect) -> BOOL;
    pub fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
    pub fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut DWORD) -> DWORD;
    pub fn GetClassNameW(hwnd: HWND, class_name: *mut u16, max_count: i32) -> i32;
    pub fn GetGUIThreadInfo(id_thread: DWORD, pgui: *mut GuiThreadInfo) -> BOOL;
    pub fn EnumWindows(cb: unsafe extern "system" fn(HWND, isize) -> BOOL, lparam: isize) -> BOOL;
    pub fn EnumChildWindows(
        parent: HWND,
        cb: unsafe extern "system" fn(HWND, isize) -> BOOL,
        lparam: isize,
    ) -> BOOL;
    pub fn GetKeyboardLayout(id_thread: DWORD) -> HKL;
    pub fn GetKeyboardLayoutList(nbuff: i32, list: *mut HKL) -> i32;
    pub fn PostMessageW(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> BOOL;
    pub fn SendMessageW(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize;
    pub fn GetSystemMetrics(index: i32) -> i32;
    pub fn LoadImageW(
        hinst: isize,
        name: *const u16,
        image_type: u32,
        cx: i32,
        cy: i32,
        fu_load: u32,
    ) -> HANDLE;
    pub fn SetClassLongPtrW(hwnd: HWND, index: i32, new_long: isize) -> usize;
    pub fn SendMessageTimeoutW(
        hwnd: HWND,
        msg: u32,
        wparam: usize,
        lparam: isize,
        flags: u32,
        timeout: u32,
        result: *mut usize,
    ) -> isize;
    pub fn DrawIconEx(
        hdc: HDC,
        x_left: i32,
        y_top: i32,
        hicon: HICON,
        cx_width: i32,
        cy_width: i32,
        step_if_ani: u32,
        flicker_free_draw: isize,
        flags: u32,
    ) -> BOOL;
    pub fn DestroyIcon(hicon: HICON) -> BOOL;
    pub fn GetIconInfo(hicon: HICON, info: *mut IconInfo) -> BOOL;
}

#[link(name = "imm32")]
unsafe extern "system" {
    pub fn ImmGetDefaultIMEWnd(hwnd: HWND) -> HWND;
}

#[link(name = "ole32")]
unsafe extern "system" {
    pub fn CoInitializeEx(reserved: *mut c_void, coinit: DWORD) -> HRESULT;
    pub fn CoTaskMemFree(pv: *const c_void);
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
    pub fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    pub fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    pub fn GetDIBits(
        hdc: HDC,
        hbm: HBITMAP,
        start: u32,
        c_lines: u32,
        lpv_bits: *mut c_void,
        lpbmi: *mut BitmapInfo,
        usage: u32,
    ) -> i32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    pub fn SHGetKnownFolderPath(
        rfid: *const Guid,
        dw_flags: u32,
        h_token: isize,
        ppsz_path: *mut *mut u16,
    ) -> HRESULT;
    pub fn ExtractIconExW(
        file: *const u16,
        icon_index: i32,
        icon_large: *mut HICON,
        icon_small: *mut HICON,
        icons: u32,
    ) -> u32;
    pub fn ShellExecuteW(
        hwnd: HWND,
        operation: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show_cmd: i32,
    ) -> isize;
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    pub fn DwmGetWindowAttribute(
        hwnd: HWND,
        attribute: DWORD,
        pv_attribute: *mut c_void,
        cb_attribute: DWORD,
    ) -> HRESULT;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    pub fn RegCreateKeyExW(
        h_key: HKEY,
        lp_sub_key: *const u16,
        reserved: u32,
        lp_class: *const u16,
        dw_options: u32,
        sam_desired: u32,
        lp_security_attributes: *const c_void,
        phk_result: *mut HKEY,
        lpdw_disposition: *mut u32,
    ) -> i32;
    pub fn RegOpenKeyExW(
        h_key: HKEY,
        lp_sub_key: *const u16,
        ul_options: u32,
        sam_desired: u32,
        phk_result: *mut HKEY,
    ) -> i32;
    pub fn RegQueryInfoKeyW(
        key: HKEY,
        class: *mut u16,
        class_size: *mut u32,
        reserved: *mut u32,
        subkeys: *mut u32,
        max_subkey: *mut u32,
        max_class: *mut u32,
        values: *mut u32,
        max_value_name: *mut u32,
        max_value: *mut u32,
        security_size: *mut u32,
        last_write: *mut c_void,
    ) -> i32;
    pub fn RegQueryValueExW(
        key: HKEY,
        name: *const u16,
        reserved: *mut u32,
        kind: *mut u32,
        data: *mut u8,
        size: *mut u32,
    ) -> i32;
    pub fn RegDeleteKeyW(key: HKEY, subkey: *const u16) -> i32;
    pub fn RegSetValueExW(
        h_key: HKEY,
        lp_value_name: *const u16,
        reserved: u32,
        dw_type: u32,
        lp_data: *const u8,
        cb_data: u32,
    ) -> i32;
    pub fn RegDeleteValueW(h_key: HKEY, lp_value_name: *const u16) -> i32;
    #[cfg(test)]
    pub fn RegDeleteTreeW(h_key: HKEY, lp_sub_key: *const u16) -> i32;
    pub fn RegCloseKey(h_key: HKEY) -> i32;
}

#[link(name = "comdlg32")]
unsafe extern "system" {
    pub fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> BOOL;
}

#[link(name = "version")]
unsafe extern "system" {
    pub fn GetFileVersionInfoSizeW(filename: *const u16, handle: *mut DWORD) -> DWORD;
    pub fn GetFileVersionInfoW(
        filename: *const u16,
        handle: DWORD,
        len: DWORD,
        data: *mut c_void,
    ) -> BOOL;
    pub fn VerQueryValueW(
        block: *const c_void,
        sub_block: *const u16,
        buffer: *mut *mut c_void,
        len: *mut u32,
    ) -> BOOL;
}
