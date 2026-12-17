#![allow(clippy::upper_case_acronyms, dead_code)]

use std::ffi::c_void;

pub type HWND = isize;
pub type HINSTANCE = isize;
pub type HICON = isize;
pub type HCURSOR = isize;
pub type HBRUSH = isize;
pub type HFONT = isize;
pub type HDC = isize;
pub type HGDIOBJ = isize;
pub type HMENU = isize;
pub type HKEY = isize;
pub type HANDLE = *mut c_void;
pub type HRESULT = i32;
pub type WndProc = unsafe extern "system" fn(HWND, u32, usize, isize) -> isize;

pub const HKEY_CURRENT_USER: HKEY = (0x8000_0001u32 as i32) as isize;
pub const KEY_READ: u32 = 0x20019;
pub const KEY_WRITE: u32 = 0x20006;
pub const KEY_ALL_ACCESS: u32 = 0xF003F;
pub const REG_OPTION_NON_VOLATILE: u32 = 0;
pub const REG_SZ: u32 = 1;
pub const REG_DWORD: u32 = 4;

pub const COINIT_APARTMENTTHREADED: u32 = 0x2;
pub const CLSCTX_INPROC_SERVER: u32 = 0x1;
pub const VT_LPWSTR: u16 = 31;

pub const SHCNE_ASSOCCHANGED: i32 = 0x0800_0000;
pub const SHCNF_IDLIST: u32 = 0x0000;

pub const EVENT_MODIFY_STATE: u32 = 0x0002;
pub const SYNCHRONIZE: u32 = 0x0010_0000;
pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
pub const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
pub const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;

pub const WM_DESTROY: u32 = 0x0002;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_SETFONT: u32 = 0x0030;
pub const WM_SETICON: u32 = 0x0080;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_CTLCOLORBTN: u32 = 0x0135;
pub const WM_CTLCOLORSTATIC: u32 = 0x0138;

pub const BM_GETCHECK: u32 = 0x00F0;
pub const BM_SETCHECK: u32 = 0x00F1;
pub const BST_UNCHECKED: usize = 0;
pub const BST_CHECKED: usize = 1;
pub const BN_CLICKED: u16 = 0;

pub const ICON_SMALL: usize = 0;
pub const ICON_BIG: usize = 1;
pub const IMAGE_ICON: u32 = 1;
pub const DI_NORMAL: u32 = 0x0003;
pub const SM_CXICON: i32 = 11;
pub const SM_CYICON: i32 = 12;
pub const SM_CXSMICON: i32 = 49;
pub const SM_CYSMICON: i32 = 50;
pub const IDC_ARROW_ID: usize = 32512;

pub const WS_OVERLAPPED: u32 = 0x0000_0000;
pub const WS_EX_COMPOSITED: u32 = 0x0200_0000;
pub const WS_CAPTION: u32 = 0x00C0_0000;
pub const WS_SYSMENU: u32 = 0x0008_0000;
pub const WS_MINIMIZEBOX: u32 = 0x0002_0000;
pub const WS_CLIPCHILDREN: u32 = 0x0200_0000;
pub const WS_CHILD: u32 = 0x4000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_TABSTOP: u32 = 0x0001_0000;

pub const BS_PUSHBUTTON: u32 = 0x0000_0000;
pub const BS_DEFPUSHBUTTON: u32 = 0x0000_0001;
pub const BS_AUTOCHECKBOX: u32 = 0x0000_0003;

pub const SW_SHOW: i32 = 5;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SPI_GETWORKAREA: u32 = 0x0030;

pub const TRANSPARENT: i32 = 1;
pub const DT_LEFT: u32 = 0x0000;
pub const DT_SINGLELINE: u32 = 0x0020;
pub const DT_VCENTER: u32 = 0x0004;
pub const DT_END_ELLIPSIS: u32 = 0x0000_8000;
pub const DT_NOPREFIX: u32 = 0x0000_0800;
pub const FW_NORMAL: i32 = 400;
pub const FW_SEMIBOLD: i32 = 600;
pub const DEFAULT_CHARSET: u32 = 1;
pub const CLEARTYPE_QUALITY: u32 = 5;

pub const MB_OK: u32 = 0x0000_0000;
pub const MB_ICONERROR: u32 = 0x0000_0010;
pub const IDCANCEL: usize = 2;

pub const ICC_STANDARD_CLASSES: u32 = 0x0000_4000;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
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

pub const CLSID_SHELL_LINK: Guid = Guid {
    data1: 0x0002_1401,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

pub const IID_ISHELL_LINK_W: Guid = Guid {
    data1: 0x0002_14F9,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

pub const IID_IPERSIST_FILE: Guid = Guid {
    data1: 0x0000_010B,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

pub const IID_IPROPERTY_STORE: Guid = Guid {
    data1: 0x886D_8EEB,
    data2: 0x8CF2,
    data3: 0x4446,
    data4: [0x8D, 0x02, 0xCD, 0xBA, 0x1D, 0xBD, 0xCF, 0x99],
};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PropertyKey {
    pub fmtid: Guid,
    pub pid: u32,
}

pub const PKEY_APP_USER_MODEL_ID: PropertyKey = PropertyKey {
    fmtid: Guid {
        data1: 0x9F4C_2855,
        data2: 0x9F79,
        data3: 0x4B39,
        data4: [0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3],
    },
    pid: 5,
};

#[repr(C)]
pub struct PropVariant {
    pub vt: u16,
    pub reserved1: u16,
    pub reserved2: u16,
    pub reserved3: u16,
    pub ptr_val: *const u16,
    pub pad: u64,
}

#[repr(C)]
pub struct IShellLinkWVtbl {
    pub query_interface:
        unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> HRESULT,
    pub add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    pub release: unsafe extern "system" fn(*mut c_void) -> u32,
    pub get_path:
        unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut c_void, u32) -> HRESULT,
    pub get_id_list: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    pub set_id_list: unsafe extern "system" fn(*mut c_void, *const c_void) -> HRESULT,
    pub get_description: unsafe extern "system" fn(*mut c_void, *mut u16, i32) -> HRESULT,
    pub set_description: unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT,
    pub get_working_directory: unsafe extern "system" fn(*mut c_void, *mut u16, i32) -> HRESULT,
    pub set_working_directory: unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT,
    pub get_arguments: unsafe extern "system" fn(*mut c_void, *mut u16, i32) -> HRESULT,
    pub set_arguments: unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT,
    pub get_hotkey: unsafe extern "system" fn(*mut c_void, *mut u16) -> HRESULT,
    pub set_hotkey: unsafe extern "system" fn(*mut c_void, u16) -> HRESULT,
    pub get_show_cmd: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
    pub set_show_cmd: unsafe extern "system" fn(*mut c_void, i32) -> HRESULT,
    pub get_icon_location:
        unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut i32) -> HRESULT,
    pub set_icon_location: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> HRESULT,
    pub set_relative_path: unsafe extern "system" fn(*mut c_void, *const u16, u32) -> HRESULT,
    pub resolve: unsafe extern "system" fn(*mut c_void, HWND, u32) -> HRESULT,
    pub set_path: unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT,
}

#[repr(C)]
pub struct IShellLinkWObj {
    pub lp_vtbl: *const IShellLinkWVtbl,
}

#[repr(C)]
pub struct IPersistFileVtbl {
    pub query_interface:
        unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> HRESULT,
    pub add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    pub release: unsafe extern "system" fn(*mut c_void) -> u32,
    pub get_class_id: unsafe extern "system" fn(*mut c_void, *mut Guid) -> HRESULT,
    pub is_dirty: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    pub load: unsafe extern "system" fn(*mut c_void, *const u16, u32) -> HRESULT,
    pub save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> HRESULT,
    pub save_completed: unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT,
    pub get_cur_file: unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> HRESULT,
}

#[repr(C)]
pub struct IPersistFileObj {
    pub lp_vtbl: *const IPersistFileVtbl,
}

#[repr(C)]
pub struct IPropertyStoreVtbl {
    pub query_interface:
        unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> HRESULT,
    pub add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    pub release: unsafe extern "system" fn(*mut c_void) -> u32,
    pub get_count: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT,
    pub get_at: unsafe extern "system" fn(*mut c_void, u32, *mut PropertyKey) -> HRESULT,
    pub get_value:
        unsafe extern "system" fn(*mut c_void, *const PropertyKey, *mut PropVariant) -> HRESULT,
    pub set_value:
        unsafe extern "system" fn(*mut c_void, *const PropertyKey, *const PropVariant) -> HRESULT,
    pub commit: unsafe extern "system" fn(*mut c_void) -> HRESULT,
}

#[repr(C)]
pub struct IPropertyStoreObj {
    pub lp_vtbl: *const IPropertyStoreVtbl,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Msg {
    pub hwnd: HWND,
    pub message: u32,
    pub wparam: usize,
    pub lparam: isize,
    pub time: u32,
    pub pt: Point,
}

#[repr(C)]
pub struct WndClassExW {
    pub cb_size: u32,
    pub style: u32,
    pub lpfn_wnd_proc: WndProc,
    pub cb_cls_extra: i32,
    pub cb_wnd_extra: i32,
    pub h_instance: HINSTANCE,
    pub h_icon: HICON,
    pub h_cursor: HCURSOR,
    pub hbr_background: HBRUSH,
    pub lpsz_menu_name: *const u16,
    pub lpsz_class_name: *const u16,
    pub h_icon_sm: HICON,
}

#[repr(C)]
pub struct PaintStruct {
    pub hdc: HDC,
    pub f_erase: i32,
    pub rc_paint: Rect,
    pub f_restore: i32,
    pub f_inc_update: i32,
    pub rgb_reserved: [u8; 32],
}

#[repr(C)]
pub struct InitCommonControlsExStruct {
    pub dw_size: u32,
    pub dw_icc: u32,
}

#[repr(C)]
pub struct ProcessEntry32W {
    pub dw_size: u32,
    pub cnt_usage: u32,
    pub th32_process_id: u32,
    pub th32_default_heap_id: usize,
    pub th32_module_id: u32,
    pub cnt_threads: u32,
    pub th32_parent_process_id: u32,
    pub pc_pri_class_base: i32,
    pub dw_flags: u32,
    pub sz_exe_file: [u16; 260],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn GetTempPathW(n_buffer_length: u32, lp_buffer: *mut u16) -> u32;
    pub fn SetCurrentDirectoryW(lp_path_name: *const u16) -> i32;
    pub fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
    pub fn GetCurrentProcessId() -> u32;
    pub fn CreateEventW(
        attributes: *mut c_void,
        manual_reset: i32,
        initial_state: i32,
        name: *const u16,
    ) -> HANDLE;
    pub fn WaitForMultipleObjects(
        count: u32,
        handles: *const HANDLE,
        all: i32,
        timeout_ms: u32,
    ) -> u32;
    pub fn OpenEventW(dw_desired_access: u32, b_inherit_handle: i32, lp_name: *const u16)
    -> HANDLE;
    pub fn SetEvent(h_event: HANDLE) -> i32;
    pub fn OpenMutexW(dw_desired_access: u32, b_inherit_handle: i32, lp_name: *const u16)
    -> HANDLE;
    pub fn CloseHandle(h_object: HANDLE) -> i32;
    pub fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> HANDLE;
    pub fn Process32FirstW(h_snapshot: HANDLE, lppe: *mut ProcessEntry32W) -> i32;
    pub fn Process32NextW(h_snapshot: HANDLE, lppe: *mut ProcessEntry32W) -> i32;
    pub fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32)
    -> HANDLE;
    pub fn QueryFullProcessImageNameW(
        h_process: HANDLE,
        dw_flags: u32,
        lp_exe_name: *mut u16,
        lpdw_size: *mut u32,
    ) -> i32;
    pub fn WaitForSingleObject(h_handle: HANDLE, dw_milliseconds: u32) -> u32;
    pub fn MulDiv(n_number: i32, n_numerator: i32, n_denominator: i32) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    pub fn WaitForInputIdle(process: HANDLE, timeout: u32) -> u32;
    pub fn IsWindowVisible(hwnd: HWND) -> i32;
    pub fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut u32) -> u32;
    pub fn EnumWindows(callback: unsafe extern "system" fn(HWND, isize) -> i32, data: isize)
    -> i32;
    pub fn GetClassNameW(hwnd: HWND, name: *mut u16, size: i32) -> i32;
    pub fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> HWND;
    pub fn PostMessageW(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> i32;
    pub fn SendMessageW(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize;
    pub fn RegisterClassExW(lpwcx: *const WndClassExW) -> u16;
    pub fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        hwnd_parent: HWND,
        h_menu: HMENU,
        h_instance: HINSTANCE,
        lp_param: *mut c_void,
    ) -> HWND;
    pub fn DestroyWindow(hwnd: HWND) -> i32;
    pub fn DefWindowProcW(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize;
    pub fn ShowWindow(hwnd: HWND, n_cmd_show: i32) -> i32;
    pub fn UpdateWindow(hwnd: HWND) -> i32;
    pub fn SetWindowPos(
        hwnd: HWND,
        hwnd_insert_after: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        u_flags: u32,
    ) -> i32;
    pub fn SetWindowTextW(hwnd: HWND, lp_string: *const u16) -> i32;
    pub fn EnableWindow(hwnd: HWND, b_enable: i32) -> i32;
    pub fn SetFocus(hwnd: HWND) -> HWND;
    pub fn GetWindowRect(hwnd: HWND, lp_rect: *mut Rect) -> i32;
    pub fn GetClientRect(hwnd: HWND, lp_rect: *mut Rect) -> i32;
    pub fn InvalidateRect(hwnd: HWND, lp_rect: *const Rect, b_erase: i32) -> i32;
    pub fn BeginPaint(hwnd: HWND, lp_paint: *mut PaintStruct) -> HDC;
    pub fn EndPaint(hwnd: HWND, lp_paint: *const PaintStruct) -> i32;
    pub fn FillRect(hdc: HDC, lprc: *const Rect, hbr: HBRUSH) -> i32;
    pub fn DrawTextW(
        hdc: HDC,
        lpch_text: *const u16,
        cch_text: i32,
        lprc: *mut Rect,
        format: u32,
    ) -> i32;
    pub fn DrawIconEx(
        hdc: HDC,
        x_left: i32,
        y_top: i32,
        h_icon: HICON,
        cx_width: i32,
        cy_width: i32,
        istep_if_ani_cur: u32,
        hbr_flicker_free_draw: HBRUSH,
        di_flags: u32,
    ) -> i32;
    pub fn LoadImageW(
        h_inst: HINSTANCE,
        name: *const u16,
        typ: u32,
        cx: i32,
        cy: i32,
        fu_load: u32,
    ) -> isize;
    pub fn LoadCursorW(h_instance: HINSTANCE, lp_cursor_name: *const u16) -> HCURSOR;
    pub fn DestroyIcon(h_icon: HICON) -> i32;
    pub fn GetSystemMetrics(n_index: i32) -> i32;
    pub fn GetDpiForWindow(hwnd: HWND) -> u32;
    pub fn SystemParametersInfoW(
        ui_action: u32,
        ui_param: u32,
        pv_param: *mut c_void,
        f_win_ini: u32,
    ) -> i32;
    pub fn GetMessageW(
        lp_msg: *mut Msg,
        hwnd: HWND,
        w_msg_filter_min: u32,
        w_msg_filter_max: u32,
    ) -> i32;
    pub fn IsDialogMessageW(h_dlg: HWND, lp_msg: *mut Msg) -> i32;
    pub fn TranslateMessage(lp_msg: *const Msg) -> i32;
    pub fn DispatchMessageW(lp_msg: *const Msg) -> isize;
    pub fn PostQuitMessage(n_exit_code: i32);
    pub fn SetTimer(hwnd: HWND, n_id_event: usize, u_elapse: u32, lp_timer_func: usize) -> usize;
    pub fn KillTimer(hwnd: HWND, u_id_event: usize) -> i32;
    pub fn MessageBoxW(hwnd: HWND, lp_text: *const u16, lp_caption: *const u16, u_type: u32)
    -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: u32,
        b_underline: u32,
        b_strike_out: u32,
        i_char_set: u32,
        i_out_precision: u32,
        i_clip_precision: u32,
        i_quality: u32,
        i_pitch_and_family: u32,
        psz_face_name: *const u16,
    ) -> HFONT;
    pub fn CreateSolidBrush(color: u32) -> HBRUSH;
    pub fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    pub fn DeleteObject(ho: HGDIOBJ) -> i32;
    pub fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    pub fn SetBkColor(hdc: HDC, color: u32) -> u32;
    pub fn SetTextColor(hdc: HDC, color: u32) -> u32;
}

#[link(name = "comctl32")]
unsafe extern "system" {
    pub fn InitCommonControlsEx(picce: *const InitCommonControlsExStruct) -> i32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    pub fn SHGetKnownFolderPath(
        rfid: *const Guid,
        dw_flags: u32,
        h_token: isize,
        ppsz_path: *mut *mut u16,
    ) -> HRESULT;
    pub fn SHChangeNotify(
        w_event_id: i32,
        u_flags: u32,
        dw_item1: *const c_void,
        dw_item2: *const c_void,
    );
}

#[link(name = "ole32")]
unsafe extern "system" {
    pub fn CoInitializeEx(pv_reserved: *const c_void, dw_co_init: u32) -> HRESULT;
    pub fn CoUninitialize();
    pub fn CoCreateInstance(
        rclsid: *const Guid,
        p_unk_outer: *mut c_void,
        dw_cls_context: u32,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> HRESULT;
    pub fn CoTaskMemFree(pv: *const c_void);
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
    pub fn RegDeleteTreeW(h_key: HKEY, lp_sub_key: *const u16) -> i32;
    pub fn RegCloseKey(h_key: HKEY) -> i32;
}

#[inline]
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}
