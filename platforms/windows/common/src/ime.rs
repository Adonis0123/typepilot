use crate::{
    WindowTarget,
    ffi::*,
    layout::{EnabledTip, IME_CMODE_NATIVE, conversion_mode, source_for},
};
use pilot::{Mode, Target, valid_id};
use std::{
    collections::{BTreeMap, BTreeSet},
    ptr,
};

pub fn is_cjk_lang(langid: u16) -> bool {
    matches!(langid & 0x03FF, 0x04 | 0x11 | 0x12)
}

pub fn locale_display_name(langid: u16) -> String {
    match langid {
        0x0409 => return "英语（美国）".to_owned(),
        0x0809 => return "英语（英国）".to_owned(),
        0x0804 => return "中文（简体）".to_owned(),
        0x0404 => return "中文（繁体）".to_owned(),
        0x0411 => return "日语".to_owned(),
        0x0412 => return "韩语".to_owned(),
        _ => {}
    }
    let lcid = u32::from(langid);
    let mut buf = [0u16; 128];
    let n = unsafe {
        GetLocaleInfoW(
            lcid,
            LOCALE_SLOCALIZEDDISPLAYNAME,
            buf.as_mut_ptr(),
            buf.len() as i32,
        )
    };
    if n > 1 {
        from_wide_slice(&buf)
    } else {
        format!("键盘布局 0x{langid:04X}")
    }
}

unsafe fn tsf_enum_profiles(mgr: *mut ComObject, out: *mut *mut ComObject) -> HRESULT {
    let f: unsafe extern "system" fn(*mut ComObject, DWORD, *mut *mut ComObject) -> HRESULT =
        unsafe { std::mem::transmute(*(*mgr).vtbl.add(6)) };
    unsafe { f(mgr, 0, out) }
}

unsafe fn tsf_enum_next(
    enumerator: *mut ComObject,
    count: u32,
    profile: *mut TfInputProcessorProfile,
    fetched: *mut u32,
) -> HRESULT {
    let f: unsafe extern "system" fn(
        *mut ComObject,
        u32,
        *mut TfInputProcessorProfile,
        *mut u32,
    ) -> HRESULT = unsafe { std::mem::transmute(*(*enumerator).vtbl.add(4)) };
    unsafe { f(enumerator, count, profile, fetched) }
}

unsafe fn tsf_get_active_profile(
    mgr: *mut ComObject,
    catid: *const Guid,
    profile: *mut TfInputProcessorProfile,
) -> HRESULT {
    let f: unsafe extern "system" fn(
        *mut ComObject,
        *const Guid,
        *mut TfInputProcessorProfile,
    ) -> HRESULT = unsafe { std::mem::transmute(*(*mgr).vtbl.add(10)) };
    unsafe { f(mgr, catid, profile) }
}

unsafe fn tsf_get_description(
    profiles: *mut ComObject,
    clsid: *const Guid,
    langid: WORD,
    guid_profile: *const Guid,
) -> Option<String> {
    if profiles.is_null() {
        return None;
    }
    let f: unsafe extern "system" fn(
        *mut ComObject,
        *const Guid,
        WORD,
        *const Guid,
        *mut *mut u16,
    ) -> HRESULT = unsafe { std::mem::transmute(*(*profiles).vtbl.add(12)) };
    let mut bstr: *mut u16 = ptr::null_mut();
    let hr = unsafe { f(profiles, clsid, langid, guid_profile, &mut bstr) };
    if hr < 0 || bstr.is_null() {
        return None;
    }
    let len = unsafe { SysStringLen(bstr) } as usize;
    let slice = unsafe { std::slice::from_raw_parts(bstr, len) };
    let text = String::from_utf16_lossy(slice).trim().to_owned();
    unsafe { SysFreeString(bstr) };
    (!text.is_empty()).then_some(text)
}

fn collect_tsf_entries() -> (Vec<EnabledTip>, Vec<(u32, u16)>) {
    let Some(_com) = ComScope::init_sta() else {
        return (Vec::new(), Vec::new());
    };
    let mut mgr: *mut ComObject = ptr::null_mut();
    let hr = unsafe {
        CoCreateInstance(
            &CLSID_TF_INPUT_PROCESSOR_PROFILES,
            ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_ITF_INPUT_PROCESSOR_PROFILE_MGR,
            &mut mgr,
        )
    };
    if hr < 0 || mgr.is_null() {
        return (Vec::new(), Vec::new());
    }
    let mut profiles: *mut ComObject = ptr::null_mut();
    unsafe {
        let _ = com_query_interface(mgr, &IID_ITF_INPUT_PROCESSOR_PROFILES, &mut profiles);
    }

    let mut tips = Vec::new();
    let mut layouts = Vec::new();
    let mut enumerator: *mut ComObject = ptr::null_mut();
    if unsafe { tsf_enum_profiles(mgr, &mut enumerator) } >= 0 && !enumerator.is_null() {
        loop {
            let mut p = TfInputProcessorProfile::default();
            let mut fetched = 0u32;
            let next_hr = unsafe { tsf_enum_next(enumerator, 1, &mut p, &mut fetched) };
            if next_hr != 0 || fetched != 1 {
                break;
            }
            if (p.flags & TF_IPP_FLAG_ENABLED) == 0 {
                continue;
            }
            if p.profile_type == TF_PROFILETYPE_INPUTPROCESSOR {
                if p.catid != GUID_TFCAT_TIP_KEYBOARD || p.langid == 0 {
                    continue;
                }
                let id = format!(
                    "tsf:{:04X}:{}:{}",
                    p.langid,
                    p.clsid.format_upper(),
                    p.guid_profile.format_upper()
                );
                let desc =
                    unsafe { tsf_get_description(profiles, &p.clsid, p.langid, &p.guid_profile) }
                        .unwrap_or_else(|| locale_display_name(p.langid));
                tips.push(EnabledTip {
                    id,
                    langid: p.langid,
                    hkl_sub: p.hkl_substitute,
                    desc,
                });
            } else if p.profile_type == TF_PROFILETYPE_KEYBOARDLAYOUT && p.hkl != 0 {
                let hkl32 = ((p.hkl as usize) & 0xFFFF_FFFF) as u32;
                let lang = if p.langid != 0 {
                    p.langid
                } else {
                    (hkl32 & 0xFFFF) as u16
                };
                layouts.push((hkl32, lang));
            }
        }
        unsafe {
            com_release(enumerator);
        }
    }
    unsafe {
        com_release(profiles);
        com_release(mgr);
    }
    (tips, layouts)
}

pub fn list_input_sources() -> (BTreeMap<String, String>, BTreeSet<String>) {
    let mut sources = BTreeMap::new();
    let mut mode_sources = BTreeSet::new();
    let (tips, tsf_layouts) = collect_tsf_entries();

    for tip in &tips {
        sources.insert(tip.id.clone(), tip.desc.clone());

        if is_cjk_lang(tip.langid) {
            mode_sources.insert(tip.id.clone());
        }
    }
    for &(hkl32, lang) in &tsf_layouts {
        let id = format!("hkl:{hkl32:08X}");
        sources
            .entry(id)
            .or_insert_with(|| locale_display_name(lang));
    }

    let mut hkls = [0isize; 128];
    let n = unsafe { GetKeyboardLayoutList(hkls.len() as i32, hkls.as_mut_ptr()) };
    if n > 0 {
        for &hkl in &hkls[..n as usize] {
            if hkl == 0 {
                continue;
            }
            let hkl32 = ((hkl as usize) & 0xFFFF_FFFF) as u32;
            let lang = (hkl32 & 0xFFFF) as u16;
            let Some(id) = source_for(hkl, &tips, &tsf_layouts).filter(|id| id.starts_with("hkl:"))
            else {
                continue;
            };
            sources
                .entry(id)
                .or_insert_with(|| locale_display_name(lang));
        }
    }
    (sources, mode_sources)
}

pub fn window_class_name(hwnd: HWND) -> String {
    if hwnd == 0 {
        return String::new();
    }
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), (buf.len() - 1) as i32) };
    if n > 0 {
        String::from_utf16_lossy(&buf[..n as usize])
    } else {
        String::new()
    }
}

pub fn query_process_exe_path(pid: DWORD) -> Option<String> {
    if pid == 0 {
        return None;
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() - 1) as DWORD;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
    unsafe {
        CloseHandle(handle);
    }
    if ok != 0 && len > 0 {
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    } else {
        None
    }
}

pub fn exe_basename_lower(full_path: &str) -> Option<String> {
    let base = full_path.rsplit(['\\', '/']).next()?.trim();
    if base.is_empty() {
        return None;
    }
    let lower = base.to_ascii_lowercase();
    valid_id(&lower).then_some(lower)
}

struct UwpUnwrapCtx {
    shell_pid: DWORD,
    best: HWND,
}

unsafe extern "system" fn find_uwp_child_proc(child: HWND, lparam: isize) -> BOOL {
    let ctx = unsafe { &mut *(lparam as *mut UwpUnwrapCtx) };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(child, &mut pid) };
    if pid != 0 && pid != ctx.shell_pid && unsafe { IsWindowVisible(child) } != 0 {
        ctx.best = child;
        if window_class_name(child) == "Windows.UI.Core.CoreWindow" {
            return 0;
        }
    }
    1
}

unsafe extern "system" fn find_notepad_richedit_proc(child: HWND, lparam: isize) -> BOOL {
    let out = unsafe { &mut *(lparam as *mut HWND) };
    if unsafe { IsWindowVisible(child) } != 0 && window_class_name(child) == "RichEditD2DPT" {
        *out = child;
        return 0;
    }
    1
}

pub fn unwrap_focus_hwnd(top_hwnd: HWND, top_pid: DWORD, top_class: &str) -> HWND {
    let top_tid = unsafe { GetWindowThreadProcessId(top_hwnd, ptr::null_mut()) };
    let is_fg = unsafe { GetForegroundWindow() } == top_hwnd;
    let mut g = GuiThreadInfo {
        cb_size: std::mem::size_of::<GuiThreadInfo>() as DWORD,
        ..GuiThreadInfo::default()
    };
    let mut candidate: HWND = 0;
    let gui_ok = if is_fg {
        unsafe { GetGUIThreadInfo(0, &mut g) != 0 }
    } else {
        unsafe { GetGUIThreadInfo(top_tid, &mut g) != 0 }
    };
    if gui_ok
        && g.hwnd_focus != 0
        && (g.hwnd_focus == top_hwnd
            || g.hwnd_active == top_hwnd
            || unsafe { IsChild(top_hwnd, g.hwnd_focus) != 0 })
    {
        candidate = g.hwnd_focus;
    }

    if top_class == "ApplicationFrameWindow" {
        let mut cand_pid = 0u32;
        if candidate != 0 {
            unsafe { GetWindowThreadProcessId(candidate, &mut cand_pid) };
        }
        if candidate == 0 || cand_pid == top_pid {
            let mut ctx = UwpUnwrapCtx {
                shell_pid: top_pid,
                best: 0,
            };
            unsafe {
                EnumChildWindows(
                    top_hwnd,
                    find_uwp_child_proc,
                    ptr::from_mut(&mut ctx) as isize,
                );
            }
            if ctx.best != 0 {
                candidate = ctx.best;
            }
        }
    } else if top_class == "Notepad"
        && (candidate == 0 || window_class_name(candidate) != "RichEditD2DPT")
    {
        // Win11 packaged Notepad runs its WinUI shell and XAML Islands on one UI thread
        // while `RichEditD2DPT` runs on a dedicated editor thread with its own Default IME.
        let mut richedit: HWND = 0;
        unsafe {
            EnumChildWindows(
                top_hwnd,
                find_notepad_richedit_proc,
                ptr::from_mut(&mut richedit) as isize,
            );
        }
        if richedit != 0 {
            candidate = richedit;
        }
    }

    if candidate != 0 { candidate } else { top_hwnd }
}

pub fn resolve_window_target(top_hwnd: isize) -> Option<WindowTarget> {
    if top_hwnd == 0 || unsafe { IsWindow(top_hwnd) } == 0 {
        return None;
    }
    let mut top_pid = 0u32;
    let top_tid = unsafe { GetWindowThreadProcessId(top_hwnd, &mut top_pid) };
    if top_tid == 0 || top_pid == 0 {
        return None;
    }
    let top_class = window_class_name(top_hwnd);
    let focus_hwnd = unwrap_focus_hwnd(top_hwnd, top_pid, &top_class);
    let mut focus_pid = 0u32;
    let focus_tid = unsafe { GetWindowThreadProcessId(focus_hwnd, &mut focus_pid) };
    if focus_tid == 0 || focus_pid == 0 {
        return None;
    }
    let exe_path = query_process_exe_path(focus_pid)?;
    let app_id = exe_basename_lower(&exe_path)?;
    Some(WindowTarget {
        top_hwnd,
        focus_hwnd,
        pid: focus_pid,
        tid: focus_tid,
        app_id,
        exe_path,
    })
}

pub fn resolve_foreground_target() -> Option<WindowTarget> {
    let top = unsafe { GetForegroundWindow() };
    resolve_window_target(top)
}

fn send_ime_control(focus_hwnd: HWND, command: usize, arg: isize) -> Option<usize> {
    let ime = unsafe { ImmGetDefaultIMEWnd(focus_hwnd) };
    if ime == 0 {
        return None;
    }
    let mut out = 0usize;
    let ok = unsafe {
        SendMessageTimeoutW(
            ime,
            WM_IME_CONTROL,
            command,
            arg,
            SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
            50,
            &mut out,
        )
    };
    (ok != 0).then_some(out)
}

fn active_foreground_tsf_source(expected_lang: u16) -> Option<String> {
    let _com = ComScope::init_sta()?;
    let mut mgr: *mut ComObject = ptr::null_mut();
    let hr = unsafe {
        CoCreateInstance(
            &CLSID_TF_INPUT_PROCESSOR_PROFILES,
            ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_ITF_INPUT_PROCESSOR_PROFILE_MGR,
            &mut mgr,
        )
    };
    if hr < 0 || mgr.is_null() {
        return None;
    }
    let mut p = TfInputProcessorProfile::default();
    let get_hr = unsafe { tsf_get_active_profile(mgr, &GUID_TFCAT_TIP_KEYBOARD, &mut p) };
    unsafe {
        com_release(mgr);
    }
    if get_hr < 0 {
        return None;
    }
    if p.profile_type == TF_PROFILETYPE_INPUTPROCESSOR
        && p.langid != 0
        && (expected_lang == 0 || p.langid == expected_lang)
    {
        return Some(format!(
            "tsf:{:04X}:{}:{}",
            p.langid,
            p.clsid.format_upper(),
            p.guid_profile.format_upper()
        ));
    }
    if p.profile_type == TF_PROFILETYPE_KEYBOARDLAYOUT && p.hkl != 0 {
        let hkl32 = ((p.hkl as usize) & 0xFFFF_FFFF) as u32;
        if expected_lang == 0 || (hkl32 & 0xFFFF) as u16 == expected_lang {
            return Some(format!("hkl:{hkl32:08X}"));
        }
    }
    None
}

fn resolve_source_for_thread(focus_hwnd: HWND, hkl: HKL) -> Option<String> {
    if hkl == 0 {
        return None;
    }
    let hkl32 = ((hkl as usize) & 0xFFFF_FFFF) as u32;
    let langid = (hkl32 & 0xFFFF) as u16;
    let fg = unsafe { GetForegroundWindow() };
    if fg != 0
        && (fg == focus_hwnd || unsafe { IsChild(fg, focus_hwnd) != 0 })
        && let Some(active) = active_foreground_tsf_source(langid)
    {
        return Some(active);
    }
    let (tips, layouts) = collect_tsf_entries();
    source_for(hkl, &tips, &layouts)
}

pub fn read_window_target(focus_hwnd: isize, mode_sources: &BTreeSet<String>) -> Option<Target> {
    if focus_hwnd == 0 || unsafe { IsWindow(focus_hwnd) } == 0 {
        return None;
    }
    let tid = unsafe { GetWindowThreadProcessId(focus_hwnd, ptr::null_mut()) };
    if tid == 0 {
        return None;
    }
    let hkl = unsafe { GetKeyboardLayout(tid) };
    let source = resolve_source_for_thread(focus_hwnd, hkl)?;
    if !valid_id(&source) {
        return None;
    }
    let langid = ((hkl as usize) & 0xFFFF) as u16;
    let uses_mode =
        mode_sources.contains(&source) || (source.starts_with("tsf:") && is_cjk_lang(langid));
    if !uses_mode {
        return Some(Target::new(source, None));
    }
    let open = send_ime_control(focus_hwnd, IMC_GETOPENSTATUS, 0)?;
    let conv = send_ime_control(focus_hwnd, IMC_GETCONVERSIONMODE, 0)?;
    let mode = if open != 0 && ((conv as isize) & IME_CMODE_NATIVE) != 0 {
        Mode::Native
    } else {
        Mode::Latin
    };
    Some(Target::new(source, Some(mode)))
}

impl WindowTarget {
    pub fn is_alive(&self) -> bool {
        let mut pid = 0;
        let tid = unsafe { GetWindowThreadProcessId(self.focus_hwnd, &mut pid) };
        tid != 0
            && tid == self.tid
            && pid == self.pid
            && (self.top_hwnd == self.focus_hwnd
                || unsafe { IsChild(self.top_hwnd, self.focus_hwnd) != 0 })
    }

    pub fn is_current(&self) -> bool {
        if unsafe { GetForegroundWindow() } != self.top_hwnd || !self.is_alive() {
            return false;
        }
        let mut owner = 0;
        unsafe { GetWindowThreadProcessId(self.top_hwnd, &mut owner) };
        let focus = unwrap_focus_hwnd(self.top_hwnd, owner, &window_class_name(self.top_hwnd));
        focus == self.focus_hwnd && unsafe { GetForegroundWindow() == self.top_hwnd }
    }

    pub fn read(&self, mode_sources: &BTreeSet<String>) -> Option<Target> {
        if !self.is_alive() {
            return None;
        }
        let t = read_window_target(self.focus_hwnd, mode_sources)?;
        self.is_alive().then_some(t)
    }

    // A session-wide TSF activation also affects unrelated applications.
    // Request only an unambiguous layout on the intended UI thread.
    pub fn request_source(&self, wanted: &str) -> bool {
        let mut hkls = [0isize; 128];
        let count = unsafe { GetKeyboardLayoutList(hkls.len() as i32, hkls.as_mut_ptr()) };
        if count <= 0 {
            return false;
        }
        let (tips, layouts) = collect_tsf_entries();
        let mut matches = hkls[..count as usize].iter().copied().filter(|h| {
            *h != 0
                && source_for(*h, &tips, &layouts).is_some_and(|id| id.eq_ignore_ascii_case(wanted))
        });
        let Some(layout) = matches.next() else {
            return false;
        };
        matches.next().is_none()
            && self.is_current()
            && unsafe { PostMessageW(self.focus_hwnd, WM_INPUTLANGCHANGEREQUEST, 0, layout) != 0 }
    }
}

fn readback_matches_mode(focus_hwnd: HWND, want_native: bool) -> bool {
    let Some(open) = send_ime_control(focus_hwnd, IMC_GETOPENSTATUS, 0) else {
        return false;
    };
    let Some(conv) = send_ime_control(focus_hwnd, IMC_GETCONVERSIONMODE, 0) else {
        return false;
    };
    let is_native = open != 0 && ((conv as isize) & IME_CMODE_NATIVE) != 0;
    is_native == want_native
}

impl WindowTarget {
    pub fn apply_mode(&self, target: &Target) -> bool {
        let focus_hwnd = self.focus_hwnd;
        let current_source = || {
            self.is_current()
                && resolve_source_for_thread(focus_hwnd, unsafe { GetKeyboardLayout(self.tid) })
                    .is_some_and(|id| id.eq_ignore_ascii_case(&target.source))
                && self.is_current()
        };
        if !current_source() {
            return false;
        }
        let Some(mode) = target.mode else {
            return true;
        };
        let want_native = mode == Mode::Native;
        if readback_matches_mode(focus_hwnd, want_native) {
            return true;
        }
        let set_open_mode = || {
            let Some(base) = send_ime_control(focus_hwnd, IMC_GETCONVERSIONMODE, 0) else {
                return false;
            };
            let mode = conversion_mode(&target.source, base as isize, want_native);
            self.is_current()
                && send_ime_control(focus_hwnd, IMC_SETOPENSTATUS, 1).is_some()
                && self.is_current()
                && send_ime_control(focus_hwnd, IMC_SETCONVERSIONMODE, mode).is_some()
                && self.is_current()
                && readback_matches_mode(focus_hwnd, want_native)
        };
        if set_open_mode() {
            return true;
        }

        // A late reply can arrive after a layout change. Never carry Pinyin's
        // symbol preference over to another profile on the second attempt.
        if !current_source() {
            return false;
        }
        if want_native {
            set_open_mode()
        } else {
            send_ime_control(focus_hwnd, IMC_SETOPENSTATUS, 0).is_some()
                && self.is_current()
                && readback_matches_mode(focus_hwnd, false)
        }
    }
}
