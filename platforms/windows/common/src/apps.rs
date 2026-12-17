use crate::{
    CORE_MUTEX_NAME, PANEL_QUIT_EVENT_NAME,
    ffi::*,
    icon_png::{encode_rgba_png_data_uri, week_labels_for_date},
    ime::{exe_basename_lower, query_process_exe_path, unwrap_focus_hwnd, window_class_name},
};
use pilot::{RULES, STATE, valid_id};
use std::{
    collections::{BTreeMap, HashMap},
    env,
    ffi::c_void,
    os::windows::io::AsRawHandle,
    path::{Path, PathBuf},
    process::Command,
    ptr,
    sync::{Mutex, OnceLock, mpsc},
    thread,
    time::Duration,
};

#[derive(Clone)]
struct CachedAppMeta {
    name: String,
    icon: Option<String>,
}

fn app_meta_cache() -> &'static Mutex<HashMap<String, CachedAppMeta>> {
    static CACHE: OnceLock<Mutex<HashMap<String, CachedAppMeta>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn picked_paths_cache() -> &'static Mutex<HashMap<String, String>> {
    static PATHS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    PATHS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn is_core_running() -> bool {
    let wide = to_wide_null(CORE_MUTEX_NAME);
    let h = unsafe { OpenMutexW(SYNCHRONIZE, 0, wide.as_ptr()) };
    if h.is_null() {
        false
    } else {
        unsafe {
            CloseHandle(h);
        }
        true
    }
}

pub fn today_iso() -> String {
    let mut st = SystemTime::default();
    unsafe { GetLocalTime(&mut st) };
    format!("{:04}-{:02}-{:02}", st.year, st.month, st.day)
}

pub fn current_week_labels() -> Vec<(String, String)> {
    let mut st = SystemTime::default();
    unsafe { GetLocalTime(&mut st) };
    week_labels_for_date(i32::from(st.year), u32::from(st.month), u32::from(st.day))
}

fn builtin_friendly_name(app_id: &str) -> Option<&'static str> {
    match app_id {
        "chrome.exe" => Some("Google Chrome"),
        "msedge.exe" => Some("Microsoft Edge"),
        "notepad.exe" => Some("记事本"),
        "windowsterminal.exe" | "wt.exe" => Some("Windows Terminal"),
        "code.exe" => Some("Visual Studio Code"),
        "cursor.exe" => Some("Cursor"),
        "explorer.exe" => Some("文件资源管理器"),
        "orca.exe" => Some("Orca"),
        "wechat.exe" | "weixin.exe" => Some("微信"),
        "feishu.exe" | "lark.exe" => Some("飞书"),
        "obsidian.exe" => Some("Obsidian"),
        "slack.exe" => Some("Slack"),
        "discord.exe" => Some("Discord"),
        "cmd.exe" => Some("命令提示符"),
        "powershell.exe" | "pwsh.exe" => Some("PowerShell"),
        "calculatorapp.exe" | "calc.exe" => Some("计算器"),
        _ => None,
    }
}

fn is_excluded_system_exe(app_id: &str) -> bool {
    matches!(
        app_id,
        "typepilot.exe"
            | "typepilot-panel.exe"
            | "applicationframehost.exe"
            | "lockapp.exe"
            | "textinputhost.exe"
            | "searchhost.exe"
            | "startmenuexperiencehost.exe"
            | "shellexperiencehost.exe"
            | "cua-driver.exe"
    )
}

fn query_file_description(exe_path: &str) -> Option<String> {
    let wide = to_wide_null(exe_path);
    let mut dummy = 0u32;
    let size = unsafe { GetFileVersionInfoSizeW(wide.as_ptr(), &mut dummy) };
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    if unsafe { GetFileVersionInfoW(wide.as_ptr(), 0, size, data.as_mut_ptr().cast()) } == 0 {
        return None;
    }

    let trans_sub = to_wide_null("\\VarFileInfo\\Translation");
    let mut trans_ptr: *mut c_void = ptr::null_mut();
    let mut trans_len = 0u32;
    let mut candidates = Vec::with_capacity(4);
    if unsafe {
        VerQueryValueW(
            data.as_ptr().cast(),
            trans_sub.as_ptr(),
            &mut trans_ptr,
            &mut trans_len,
        )
    } != 0
        && !trans_ptr.is_null()
        && trans_len >= 4
    {
        let count = (trans_len as usize / 4).min(4);
        let pairs = unsafe { std::slice::from_raw_parts(trans_ptr.cast::<[u16; 2]>(), count) };
        for &[lang, cp] in pairs {
            candidates.push(format!("{lang:04x}{cp:04x}"));
        }
    }
    candidates.extend([
        "080404b0".to_owned(),
        "040904b0".to_owned(),
        "040904e4".to_owned(),
    ]);

    for key in candidates {
        for field in ["FileDescription", "ProductName"] {
            let query = to_wide_null(&format!("\\StringFileInfo\\{key}\\{field}"));
            let mut val_ptr: *mut c_void = ptr::null_mut();
            let mut val_len = 0u32;
            if unsafe {
                VerQueryValueW(
                    data.as_ptr().cast(),
                    query.as_ptr(),
                    &mut val_ptr,
                    &mut val_len,
                )
            } != 0
                && !val_ptr.is_null()
                && val_len > 1
            {
                let slice =
                    unsafe { std::slice::from_raw_parts(val_ptr.cast::<u16>(), val_len as usize) };
                let text = from_wide_slice(slice).trim().to_owned();
                if !text.is_empty() {
                    return Some(text);
                }
            }
        }
    }
    None
}

pub fn extract_exe_icon_data_uri(exe_path: &str) -> Option<String> {
    let wide = to_wide_null(exe_path);
    let mut large: HICON = 0;
    let mut small: HICON = 0;
    let count = unsafe { ExtractIconExW(wide.as_ptr(), 0, &mut large, &mut small, 1) };
    if count == 0 || (large == 0 && small == 0) {
        return None;
    }
    let chosen = if large != 0 { large } else { small };
    let uri = render_hicon_32_png(chosen);
    unsafe {
        if large != 0 {
            DestroyIcon(large);
        }
        if small != 0 {
            DestroyIcon(small);
        }
    }
    uri
}

fn render_hicon_32_png(hicon: HICON) -> Option<String> {
    const W: i32 = 32;
    const H: i32 = 32;
    let hdc = unsafe { CreateCompatibleDC(0) };
    if hdc == 0 {
        return None;
    }
    let bmi = BitmapInfo {
        header: BitmapInfoHeader {
            size: std::mem::size_of::<BitmapInfoHeader>() as DWORD,
            width: W,
            height: -H, // top-down DIB
            planes: 1,
            bit_count: 32,
            compression: BI_RGB,
            ..BitmapInfoHeader::default()
        },
        colors: [0],
    };
    let mut bits_ptr: *mut c_void = ptr::null_mut();
    let hbm =
        unsafe { CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, ptr::null_mut(), 0) };
    if hbm == 0 || bits_ptr.is_null() {
        unsafe {
            DeleteDC(hdc);
        }
        return None;
    }
    let old = unsafe { SelectObject(hdc, hbm) };
    let pixel_len = (W * H * 4) as usize;
    let bgra = unsafe { std::slice::from_raw_parts_mut(bits_ptr.cast::<u8>(), pixel_len) };
    bgra.fill(0);

    let drawn = unsafe { DrawIconEx(hdc, 0, 0, hicon, W, H, 0, 0, DI_NORMAL) } != 0;
    let mut rgba = vec![0u8; pixel_len];
    if drawn {
        let any_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);
        let mut mask_alpha = [255u8; (W * H) as usize];
        if !any_alpha {
            // Legacy GDI icons without per-pixel alpha keep transparency in `hbm_mask`.
            let mut info = IconInfo {
                f_icon: 0,
                x_hotspot: 0,
                y_hotspot: 0,
                hbm_mask: 0,
                hbm_color: 0,
            };
            if unsafe { GetIconInfo(hicon, &mut info) } != 0 {
                if info.hbm_mask != 0 {
                    let mut mask_bmi = bmi;
                    let mut mask_buf = vec![0u8; pixel_len];
                    let got = unsafe {
                        GetDIBits(
                            hdc,
                            info.hbm_mask,
                            0,
                            H as u32,
                            mask_buf.as_mut_ptr().cast(),
                            &mut mask_bmi,
                            DIB_RGB_COLORS,
                        )
                    };
                    if got > 0 {
                        for (i, px) in mask_buf.chunks_exact(4).enumerate() {
                            mask_alpha[i] = if px[0] == 0 { 255 } else { 0 };
                        }
                    }
                    unsafe {
                        DeleteObject(info.hbm_mask);
                    }
                }
                if info.hbm_color != 0 {
                    unsafe {
                        DeleteObject(info.hbm_color);
                    }
                }
            }
        }
        for (i, (src, dst)) in bgra
            .chunks_exact(4)
            .zip(rgba.chunks_exact_mut(4))
            .enumerate()
        {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = if any_alpha { src[3] } else { mask_alpha[i] };
        }
    }

    unsafe {
        SelectObject(hdc, old);
        DeleteObject(hbm);
        DeleteDC(hdc);
    }
    if !drawn {
        return None;
    }
    encode_rgba_png_data_uri(W as u32, H as u32, &rgba)
}

pub fn app_name(app_id_lower: &str, exe_path: &str) -> String {
    builtin_friendly_name(app_id_lower)
        .map(str::to_owned)
        .or_else(|| query_file_description(exe_path))
        .unwrap_or_else(|| {
            app_id_lower
                .strip_suffix(".exe")
                .unwrap_or(app_id_lower)
                .to_owned()
        })
}

fn metadata_for_exe(app_id_lower: &str, exe_path: &str) -> CachedAppMeta {
    let cache_key = exe_path.to_ascii_lowercase();
    if let Ok(guard) = app_meta_cache().lock()
        && let Some(hit) = guard.get(&cache_key)
    {
        return hit.clone();
    }
    let name = app_name(app_id_lower, exe_path);
    let icon = extract_exe_icon_data_uri(exe_path);
    let meta = CachedAppMeta { name, icon };
    if let Ok(mut guard) = app_meta_cache().lock() {
        guard.insert(cache_key, meta.clone());
    }
    meta
}

struct EnumAppsCtx {
    seen_paths: HashMap<String, String>,
}

unsafe extern "system" fn enum_running_windows_proc(hwnd: HWND, lparam: isize) -> BOOL {
    if unsafe { IsWindowVisible(hwnd) } == 0 {
        return 1;
    }
    let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    if (ex_style & WS_EX_TOOLWINDOW) != 0 {
        return 1;
    }
    let mut cloaked = 0u32;
    let _ = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            ptr::from_mut(&mut cloaked).cast(),
            std::mem::size_of::<u32>() as u32,
        )
    };
    if cloaked != 0 {
        return 1;
    }
    if unsafe { IsIconic(hwnd) } == 0 {
        let mut rc = Rect::default();
        if unsafe { GetWindowRect(hwnd, &mut rc) } != 0
            && (rc.right - rc.left <= 1 || rc.bottom - rc.top <= 1)
        {
            return 1;
        }
    }

    let mut top_pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut top_pid) };
    if top_pid == 0 {
        return 1;
    }
    let top_class = window_class_name(hwnd);
    let target_hwnd = if top_class == "ApplicationFrameWindow" {
        unwrap_focus_hwnd(hwnd, top_pid, &top_class)
    } else {
        hwnd
    };
    let mut pid = top_pid;
    if target_hwnd != hwnd {
        unsafe { GetWindowThreadProcessId(target_hwnd, &mut pid) };
    }
    let Some(exe_path) = query_process_exe_path(pid) else {
        return 1;
    };
    let Some(app_id) = exe_basename_lower(&exe_path) else {
        return 1;
    };
    if is_excluded_system_exe(&app_id) {
        return 1;
    }
    let ctx = unsafe { &mut *(lparam as *mut EnumAppsCtx) };
    ctx.seen_paths.entry(app_id).or_insert(exe_path);
    1
}

pub fn list_running_apps() -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let mut ctx = EnumAppsCtx {
        seen_paths: HashMap::new(),
    };
    unsafe {
        EnumWindows(enum_running_windows_proc, ptr::from_mut(&mut ctx) as isize);
    }
    // kept in picked_paths_cache so future catalog queries know this exe's path even after exit
    if let Ok(mut paths) = picked_paths_cache().lock() {
        for (id, p) in &ctx.seen_paths {
            paths.entry(id.clone()).or_insert_with(|| p.clone());
        }
    }
    let mut apps = BTreeMap::new();
    let mut icons = BTreeMap::new();
    for (app_id, exe_path) in ctx.seen_paths {
        let meta = metadata_for_exe(&app_id, &exe_path);
        apps.insert(app_id.clone(), meta.name);
        if let Some(icon) = meta.icon {
            icons.insert(app_id, icon);
        }
    }
    (apps, icons)
}

fn query_app_paths_registry(exe_lower: &str) -> Option<String> {
    let subkey = to_wide_null(&format!(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{exe_lower}"
    ));
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let mut hkey: HKEY = 0;
        if unsafe { RegOpenKeyExW(root, subkey.as_ptr(), 0, KEY_READ, &mut hkey) } != 0 || hkey == 0
        {
            continue;
        }
        let mut buf = [0u16; 1024];
        let mut byte_len = (buf.len() * 2) as DWORD;
        let mut reg_type = 0u32;
        let rc = unsafe {
            RegQueryValueExW(
                hkey,
                ptr::null(),
                ptr::null_mut(),
                &mut reg_type,
                buf.as_mut_ptr().cast(),
                &mut byte_len,
            )
        };
        unsafe {
            RegCloseKey(hkey);
        }
        if rc == 0 && byte_len >= 4 {
            let raw = from_wide_slice(&buf).trim().trim_matches('"').to_owned();
            if !raw.is_empty() && Path::new(&raw).is_file() {
                return Some(raw);
            }
        }
    }
    None
}

fn locate_installed_exe(app_id_lower: &str) -> Option<String> {
    if let Ok(guard) = picked_paths_cache().lock()
        && let Some(p) = guard.get(app_id_lower)
        && Path::new(p).is_file()
    {
        return Some(p.clone());
    }
    if let Some(reg) = query_app_paths_registry(app_id_lower) {
        return Some(reg);
    }

    let mut candidates = Vec::<PathBuf>::new();
    if let Some(sys_root) = env::var_os("SystemRoot") {
        let root = PathBuf::from(&sys_root);
        candidates.push(root.join("System32").join(app_id_lower));
        candidates.push(root.join(app_id_lower));
    }
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(&local);
        match app_id_lower {
            "code.exe" => candidates.push(base.join("Programs\\Microsoft VS Code\\Code.exe")),
            "cursor.exe" => candidates.push(base.join("Programs\\cursor\\Cursor.exe")),
            "chrome.exe" => candidates.push(base.join("Google\\Chrome\\Application\\chrome.exe")),
            "orca.exe" => {
                candidates.push(base.join("Programs\\orca\\Orca.exe"));
                candidates.push(base.join("orca\\Orca.exe"));
            }
            "windowsterminal.exe" | "wt.exe" => {
                candidates.push(base.join("Microsoft\\WindowsApps\\wt.exe"));
            }
            _ => {}
        }
        candidates.push(base.join("Microsoft\\WindowsApps").join(app_id_lower));
    }
    for env_key in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(pf) = env::var_os(env_key) {
            let base = PathBuf::from(pf);
            match app_id_lower {
                "chrome.exe" => {
                    candidates.push(base.join("Google\\Chrome\\Application\\chrome.exe"))
                }
                "msedge.exe" => {
                    candidates.push(base.join("Microsoft\\Edge\\Application\\msedge.exe"))
                }
                "code.exe" => candidates.push(base.join("Microsoft VS Code\\Code.exe")),
                _ => {}
            }
        }
    }
    for cand in candidates {
        if cand.is_file() {
            return Some(cand.to_string_lossy().into_owned());
        }
    }
    None
}

// Rule keys are filenames. Never treat a key from disk as a path relative
// to a system directory or as a network location.
fn executable_key(id: &str) -> bool {
    valid_id(id)
        && id.len() > 4
        && !id.contains(['/', '\\', ':', '*', '?', '<', '>', '"', '|'])
        && id.to_ascii_lowercase().ends_with(".exe")
}

#[cfg(test)]
#[test]
fn application_keys_cannot_escape_the_catalog() {
    assert!(executable_key("Notepad.EXE"));
    assert!(executable_key("应用程序.exe"));
    for id in [
        r"\\remote\test.exe",
        r"..\other.exe",
        "a/b.exe",
        "C:test.exe",
        "app.exe:stream",
        ".exe",
        "a.dll",
    ] {
        assert!(!executable_key(id), "{id}");
    }
}

pub fn resolve_app_catalog(ids: &[&str]) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let (mut apps, mut icons) = list_running_apps();
    for &raw_id in ids {
        if !executable_key(raw_id) {
            continue;
        }
        let lower = raw_id.to_ascii_lowercase();
        if is_excluded_system_exe(&lower) {
            continue;
        }
        if let Some(existing_name) = apps.get(&lower).cloned() {
            if raw_id != lower {
                apps.insert(raw_id.to_owned(), existing_name);
                if let Some(ic) = icons.get(&lower).cloned() {
                    icons.insert(raw_id.to_owned(), ic);
                }
            }
            continue;
        }
        if let Some(exe_path) = locate_installed_exe(&lower) {
            let meta = metadata_for_exe(&lower, &exe_path);
            apps.insert(raw_id.to_owned(), meta.name.clone());
            if raw_id != lower {
                apps.insert(lower.clone(), meta.name);
            }
            if let Some(ic) = meta.icon {
                icons.insert(raw_id.to_owned(), ic.clone());
                if raw_id != lower {
                    icons.insert(lower, ic);
                }
            }
        }
    }
    (apps, icons)
}

pub fn pick_exe_dialog(owner_hwnd: isize) -> Option<String> {
    let filter: Vec<u16> = "应用程序 (*.exe)\0*.exe\0\0".encode_utf16().collect();
    let title = to_wide_null("选择应用程序");
    let def_ext = to_wide_null("exe");
    let mut file_buf = vec![0u16; 1024];

    let mut ofn = OpenFileNameW {
        struct_size: std::mem::size_of::<OpenFileNameW>() as DWORD,
        hwnd_owner: owner_hwnd,
        h_instance: 0,
        filter: filter.as_ptr(),
        custom_filter: ptr::null_mut(),
        max_cust_filter: 0,
        filter_index: 1,
        file: file_buf.as_mut_ptr(),
        max_file: file_buf.len() as DWORD,
        file_title: ptr::null_mut(),
        max_file_title: 0,
        initial_dir: ptr::null(),
        title: title.as_ptr(),
        flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY,
        file_offset: 0,
        file_extension: 0,
        def_ext: def_ext.as_ptr(),
        cust_data: 0,
        lpfn_hook: ptr::null(),
        template_name: ptr::null(),
        pv_reserved: ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let chosen_path = from_wide_slice(&file_buf);
    let app_id = exe_basename_lower(&chosen_path)?;
    if matches!(app_id.as_str(), "typepilot.exe" | "typepilot-panel.exe") {
        return Some(String::new());
    }
    if let Ok(mut paths) = picked_paths_cache().lock() {
        paths.insert(app_id.clone(), chosen_path.clone());
    }
    let _ = metadata_for_exe(&app_id, &chosen_path);
    Some(app_id)
}

// A zero-byte notification means the OS discarded a whole batch. Refresh
// both files on overflow or on a truncated FILE_NOTIFY_INFORMATION chain.
fn notify_touches_store_files(mut bytes: &[u8]) -> bool {
    loop {
        let Some(header) = bytes.get(..12) else {
            return true;
        };
        let next = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
        let length = u32::from_le_bytes(header[8..].try_into().unwrap()) as usize;
        let Some(name) = bytes[12..].get(..length) else {
            return true;
        };
        if !length.is_multiple_of(2) {
            return true;
        }
        let units = name
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]));
        let name = String::from_utf16_lossy(&units.collect::<Vec<_>>());
        if name.eq_ignore_ascii_case(RULES) || name.eq_ignore_ascii_case(STATE) {
            return true;
        }
        if next == 0 {
            return false;
        }
        if next < 12 + length || next >= bytes.len() {
            return true;
        }
        bytes = &bytes[next..];
    }
}

#[cfg(test)]
#[test]
fn store_watcher_handles_batches_overflow_and_unaligned_buffers() {
    fn record(name: &str, last: bool) -> Vec<u8> {
        let mut buf = vec![0u8; 12];
        buf.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
        let len = buf.len() as u32;
        buf[8..12].copy_from_slice(&(len - 12).to_le_bytes());
        if !last {
            buf[..4].copy_from_slice(&len.to_le_bytes());
        }
        buf
    }
    assert!(notify_touches_store_files(&[]));
    assert!(notify_touches_store_files(&[0; 11]));
    assert!(!notify_touches_store_files(&record("temp", true)));
    let mut events = vec![0];
    events.extend(record("tmp1", false));
    events.extend(record("RULES.JSON", true));
    assert!(notify_touches_store_files(&events[1..]));
    assert!(notify_touches_store_files(&record("state.json", true)));
    events.truncate(21);
    assert!(notify_touches_store_files(&events[1..]));
}

pub fn watch_directory(dir: PathBuf, on_change: impl Fn() + Send + 'static) {
    let _ = std::fs::create_dir_all(&dir);
    let (tx, rx) = mpsc::sync_channel::<()>(1);

    let _ = thread::Builder::new()
        .name("tp-dir-debounce".into())
        .spawn(move || {
            while rx.recv().is_ok() {
                let stop = std::time::Instant::now() + Duration::from_millis(240);
                while let Some(remaining) = stop.checked_duration_since(std::time::Instant::now()) {
                    if rx
                        .recv_timeout(remaining.min(Duration::from_millis(60)))
                        .is_err()
                    {
                        break;
                    }
                }
                on_change();
            }
        });

    let _ = thread::Builder::new()
        .name("tp-dir-watch".into())
        .spawn(move || {
            let wide = to_wide_null(&dir.to_string_lossy());
            let handle = unsafe {
                CreateFileW(
                    wide.as_ptr(),
                    FILE_LIST_DIRECTORY,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    ptr::null_mut(),
                    OPEN_EXISTING,
                    FILE_FLAG_BACKUP_SEMANTICS,
                    ptr::null_mut(),
                )
            };
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                return;
            }
            let mut aligned = vec![0u64; 1024]; // 8 KiB 8-byte aligned buffer
            loop {
                let mut returned = 0u32;
                let ok = unsafe {
                    ReadDirectoryChangesW(
                        handle,
                        aligned.as_mut_ptr().cast(),
                        (aligned.len() * 8) as DWORD,
                        0,
                        FILE_NOTIFY_CHANGE_FILE_NAME
                            | FILE_NOTIFY_CHANGE_LAST_WRITE
                            | FILE_NOTIFY_CHANGE_SIZE
                            | FILE_NOTIFY_CHANGE_CREATION,
                        &mut returned,
                        ptr::null_mut(),
                        ptr::null_mut(),
                    )
                };
                if ok == 0 {
                    break;
                }
                let bytes = unsafe {
                    std::slice::from_raw_parts(
                        aligned.as_ptr().cast::<u8>(),
                        (returned as usize).min(aligned.len() * 8),
                    )
                };
                if notify_touches_store_files(bytes)
                    && matches!(tx.try_send(()), Err(mpsc::TrySendError::Disconnected(())))
                {
                    break;
                }
            }
            unsafe {
                CloseHandle(handle);
            }
        });
}

pub fn wait_for_panel_quit(on_quit: impl FnOnce() + Send + 'static) {
    let _ = thread::Builder::new()
        .name("tp-panel-quit-wait".into())
        .spawn(move || {
            let wide = to_wide_null(PANEL_QUIT_EVENT_NAME);
            let ev = unsafe { CreateEventW(ptr::null_mut(), 1, 0, wide.as_ptr()) };
            if ev.is_null() {
                return;
            }
            let rc = unsafe { WaitForSingleObject(ev, INFINITE) };
            unsafe {
                CloseHandle(ev);
            }
            if rc == WAIT_OBJECT_0 {
                on_quit();
            }
        });
}

pub fn reset_panel_quit_event() {
    let wide = to_wide_null(PANEL_QUIT_EVENT_NAME);
    let ev = unsafe { OpenEventW(0x0002, 0, wide.as_ptr()) }; // EVENT_MODIFY_STATE = 0x0002
    if !ev.is_null() {
        unsafe {
            ResetEvent(ev);
            CloseHandle(ev);
        }
    }
}

pub fn signal_panel_quit() {
    let wide = to_wide_null(PANEL_QUIT_EVENT_NAME);
    let ev = unsafe { CreateEventW(ptr::null_mut(), 1, 0, wide.as_ptr()) };
    if !ev.is_null() {
        unsafe {
            SetEvent(ev);
            CloseHandle(ev);
        }
    }
}

pub(crate) fn spawn_sibling(exe_name: &str, args: &[&str]) -> Option<std::process::Child> {
    let target = env::current_exe().ok()?.parent()?.join(exe_name);
    Command::new(target)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()
}

pub fn launch_sibling_exe(exe_name: &str, args: &[&str]) -> bool {
    spawn_sibling(exe_name, args).is_some()
}

pub fn start_core() -> bool {
    if is_core_running() {
        return true;
    }
    let Some(child) = spawn_sibling("typepilot.exe", &["--no-first-panel"]) else {
        return false;
    };
    unsafe { WaitForInputIdle(child.as_raw_handle(), 1500) };
    is_core_running()
}

pub fn open_typing_settings() {
    open_uri("ms-settings:typing");
}

pub fn open_startup_settings() -> bool {
    open_uri("ms-settings:startupapps")
}

pub fn open_releases() -> bool {
    open_uri("https://github.com/Adonis0123/typepilot/releases")
}

fn open_uri(target: &str) -> bool {
    let op = to_wide_null("open");
    let uri = to_wide_null(target);
    unsafe {
        ShellExecuteW(
            0,
            op.as_ptr(),
            uri.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        ) > 32
    }
}

/// Load embedded PE `RT_GROUP_ICON` resource ID `1` from the current executable and bind both
/// `ICON_BIG` and `ICON_SMALL` (plus window class defaults) so the Windows 11 taskbar, titlebar,
/// and Alt+Tab switcher immediately display TypePilot's brand icon.
pub fn apply_app_window_icon(hwnd: isize) {
    if hwnd == 0 || unsafe { IsWindow(hwnd) } == 0 {
        return;
    }
    unsafe {
        let hmod = GetModuleHandleW(ptr::null());
        let res_id = ptr::without_provenance::<u16>(1);
        let big_w = GetSystemMetrics(SM_CXICON).max(32);
        let big_h = GetSystemMetrics(SM_CYICON).max(32);
        let sm_w = GetSystemMetrics(SM_CXSMICON).max(16);
        let sm_h = GetSystemMetrics(SM_CYSMICON).max(16);

        let hbig = LoadImageW(hmod, res_id, IMAGE_ICON, big_w, big_h, LR_SHARED) as isize;
        let hsmall = LoadImageW(hmod, res_id, IMAGE_ICON, sm_w, sm_h, LR_SHARED) as isize;

        if hbig != 0 {
            let _ = SendMessageW(hwnd, WM_SETICON, ICON_BIG, hbig);
            let _ = SetClassLongPtrW(hwnd, GCLP_HICON, hbig);
        }
        if hsmall != 0 {
            let _ = SendMessageW(hwnd, WM_SETICON, ICON_SMALL, hsmall);
            let _ = SetClassLongPtrW(hwnd, GCLP_HICONSM, hsmall);
        }
    }
}

struct OwnWindowIconCtx {
    self_pid: DWORD,
    applied: usize,
}

unsafe extern "system" fn apply_own_window_icon_proc(hwnd: HWND, lparam: isize) -> BOOL {
    if unsafe { IsWindowVisible(hwnd) } == 0 {
        return 1;
    }
    let ctx = unsafe { &mut *(lparam as *mut OwnWindowIconCtx) };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == ctx.self_pid {
        apply_app_window_icon(hwnd);
        ctx.applied += 1;
    }
    1
}

/// Apply the embedded brand icon to every visible top-level window owned by the current process.
pub fn apply_app_icon_to_process_windows() -> usize {
    let mut ctx = OwnWindowIconCtx {
        self_pid: unsafe { GetCurrentProcessId() },
        applied: 0,
    };
    unsafe {
        EnumWindows(apply_own_window_icon_proc, ptr::from_mut(&mut ctx) as isize);
    }
    ctx.applied
}
