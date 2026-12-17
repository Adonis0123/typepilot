use crate::{
    Choices, Launch, SetupOptions,
    ffi::*,
    install::{self, APP_VERSION, current_install},
    to_wide_null,
};
use std::{
    cell::RefCell,
    ffi::c_void,
    mem::{size_of, zeroed},
    ptr,
    sync::mpsc,
    thread,
};
const SETUP_WINDOW_CLASS: &str = "TypePilotSetupWindow";
const ID_CHK_DESKTOP: usize = 101;
const ID_CHK_AUTOSTART: usize = 102;
const ID_CHK_LAUNCH: usize = 103;
const ID_CHK_REMOVE_DATA: usize = 104;
const ID_BTN_ACTION: usize = 201;
const ID_BTN_CANCEL: usize = 2; // Matches IDCANCEL so ESC closes cleanly.
const TIMER_CLOSE_AFTER_SUCCESS: usize = 1;
const WM_SETUP_DONE: u32 = 0x8001;
struct GuiState {
    opts: SetupOptions,
    previous: Option<Choices>,
    result: Option<mpsc::Receiver<Result<(), String>>>,
    status_text: String,
    status_color: u32,
    dpi: i32,
    icon_brand: HICON,
    icon_big: HICON,
    icon_small: HICON,
    font_title: HFONT,
    font_body: HFONT,
    font_small: HFONT,
    brush_header: HBRUSH,
    brush_body: HBRUSH,
    brush_divider: HBRUSH,
    chk_desktop: HWND,
    chk_autostart: HWND,
    chk_launch: HWND,
    chk_remove_data: HWND,
    btn_action: HWND,
    btn_cancel: HWND,
    finished: bool,
    exit_code: i32,
}

thread_local! {
    static GUI: RefCell<Option<GuiState>> = const { RefCell::new(None) };
}

#[inline]
fn scale_px(px: i32, dpi: i32) -> i32 {
    unsafe { MulDiv(px, dpi, 96) }
}

fn make_font(pt_tenths: i32, weight: i32, dpi: i32) -> HFONT {
    let height = -unsafe { MulDiv(pt_tenths, dpi, 720) };
    let face = to_wide_null("Microsoft YaHei UI");
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            0,
            0,
            CLEARTYPE_QUALITY,
            0,
            face.as_ptr(),
        )
    }
}

fn load_embedded_icon(hinst: HINSTANCE, cx: i32, cy: i32) -> HICON {
    let res_id = ptr::without_provenance::<u16>(1);
    unsafe { LoadImageW(hinst, res_id, IMAGE_ICON, cx, cy, 0) }
}

fn draw_label(hdc: HDC, font: HFONT, color: u32, text: &str, mut rc: Rect) {
    if text.is_empty() {
        return;
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let old = SelectObject(hdc, font);
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, color);
        DrawTextW(
            hdc,
            wide.as_ptr(),
            wide.len() as i32,
            &mut rc,
            DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(hdc, old);
    }
}

fn is_checked(hwnd: HWND) -> bool {
    hwnd != 0 && unsafe { SendMessageW(hwnd, BM_GETCHECK, 0, 0) } == BST_CHECKED as isize
}

unsafe extern "system" fn setup_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match msg {
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as HDC;
            GUI.with(|cell| {
                if let Ok(guard) = cell.try_borrow()
                    && let Some(st) = guard.as_ref()
                {
                    unsafe {
                        SetBkMode(hdc, TRANSPARENT);
                        SetBkColor(hdc, rgb(0xF7, 0xF6, 0xF3));
                        SetTextColor(hdc, rgb(0x18, 0x18, 0x1B));
                    }
                    return st.brush_body;
                }
                0
            })
        }
        WM_PAINT => {
            let mut ps: PaintStruct = unsafe { zeroed() };
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            let mut client = Rect::default();
            unsafe {
                GetClientRect(hwnd, &mut client);
            }
            GUI.with(|cell| {
                if let Ok(guard) = cell.try_borrow()
                    && let Some(st) = guard.as_ref()
                {
                    let d = st.dpi;
                    let header_h = scale_px(102, d);
                    let footer_top = client.bottom - scale_px(64, d);

                    let rc_header = Rect {
                        left: 0,
                        top: 0,
                        right: client.right,
                        bottom: header_h,
                    };
                    let rc_body = Rect {
                        left: 0,
                        top: header_h,
                        right: client.right,
                        bottom: client.bottom,
                    };
                    let rc_div1 = Rect {
                        left: 0,
                        top: header_h,
                        right: client.right,
                        bottom: header_h + 1.max(scale_px(1, d)),
                    };
                    let rc_div2 = Rect {
                        left: 0,
                        top: footer_top,
                        right: client.right,
                        bottom: footer_top + 1.max(scale_px(1, d)),
                    };
                    unsafe {
                        FillRect(hdc, &rc_header, st.brush_header);
                        FillRect(hdc, &rc_body, st.brush_body);
                        FillRect(hdc, &rc_div1, st.brush_divider);
                        FillRect(hdc, &rc_div2, st.brush_divider);
                    }

                    if st.icon_brand != 0 {
                        let icon_px = scale_px(56, d);
                        unsafe {
                            DrawIconEx(
                                hdc,
                                scale_px(24, d),
                                scale_px(23, d),
                                st.icon_brand,
                                icon_px,
                                icon_px,
                                0,
                                0,
                                DI_NORMAL,
                            );
                        }
                    }

                    let title = if st.opts.uninstall {
                        "卸载 TypePilot".to_owned()
                    } else if st.previous.is_some() {
                        format!("更新或修复 TypePilot {APP_VERSION}")
                    } else {
                        format!("安装 TypePilot {APP_VERSION}")
                    };
                    let subtitle = if st.opts.uninstall {
                        "移除程序和快捷方式，默认保留规则与统计。"
                    } else if st.previous.is_some() {
                        "保留规则和统计。安装时会暂时退出 TypePilot。"
                    } else {
                        "切回应用时，自动恢复你上次手动选择的输入法。"
                    };

                    draw_label(
                        hdc,
                        st.font_title,
                        rgb(0x18, 0x18, 0x1B),
                        &title,
                        Rect {
                            left: scale_px(94, d),
                            top: scale_px(22, d),
                            right: client.right - scale_px(20, d),
                            bottom: scale_px(54, d),
                        },
                    );
                    draw_label(
                        hdc,
                        st.font_body,
                        rgb(0x52, 0x52, 0x5B),
                        subtitle,
                        Rect {
                            left: scale_px(94, d),
                            top: scale_px(54, d),
                            right: client.right - scale_px(20, d),
                            bottom: scale_px(80, d),
                        },
                    );

                    let path_caption = if st.opts.uninstall {
                        r"程序位置   %LOCALAPPDATA%\Programs\TypePilot"
                    } else {
                        r"仅为当前用户安装   ·   %LOCALAPPDATA%\Programs\TypePilot"
                    };
                    draw_label(
                        hdc,
                        st.font_small,
                        rgb(0x52, 0x52, 0x5B),
                        path_caption,
                        Rect {
                            left: scale_px(24, d),
                            top: scale_px(114, d),
                            right: client.right - scale_px(24, d),
                            bottom: scale_px(138, d),
                        },
                    );

                    if !st.status_text.is_empty() {
                        draw_label(
                            hdc,
                            st.font_small,
                            st.status_color,
                            &st.status_text,
                            Rect {
                                left: scale_px(24, d),
                                top: footer_top + scale_px(16, d),
                                right: scale_px(248, d),
                                bottom: client.bottom - scale_px(14, d),
                            },
                        );
                    }
                }
            });
            unsafe {
                EndPaint(hwnd, &ps);
            }
            0
        }
        WM_SETUP_DONE => {
            let result = GUI.with(|cell| {
                let guard = cell.try_borrow().ok()?;
                guard.as_ref()?.result.as_ref()?.try_recv().ok()
            });
            if let Some(result) = result {
                finish(hwnd, result);
            }
            0
        }
        WM_COMMAND => {
            if busy() {
                return 0;
            }
            let id = wparam & 0xFFFF;
            let code = ((wparam >> 16) & 0xFFFF) as u16;
            if code == BN_CLICKED {
                if id == ID_BTN_CANCEL || id == IDCANCEL {
                    unsafe {
                        DestroyWindow(hwnd);
                    }
                    return 0;
                }
                if id == ID_BTN_ACTION {
                    let already_finished = GUI.with(|cell| {
                        cell.try_borrow()
                            .ok()
                            .and_then(|g| g.as_ref().map(|s| s.finished))
                            .unwrap_or(false)
                    });
                    if already_finished {
                        unsafe {
                            DestroyWindow(hwnd);
                        }
                        return 0;
                    }
                    handle_gui_execute(hwnd);
                    return 0;
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_TIMER => {
            if wparam == TIMER_CLOSE_AFTER_SUCCESS && !busy() {
                unsafe {
                    KillTimer(hwnd, TIMER_CLOSE_AFTER_SUCCESS);
                    DestroyWindow(hwnd);
                }
            }
            0
        }
        WM_CLOSE => {
            if busy() {
                return 0;
            }
            unsafe {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            let code = GUI.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|g| g.as_ref().map(|s| s.exit_code))
                    .unwrap_or(0)
            });
            unsafe {
                PostQuitMessage(code);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn busy() -> bool {
    GUI.with(|cell| {
        cell.try_borrow().map_or(true, |guard| {
            guard.as_ref().is_some_and(|st| st.result.is_some())
        })
    })
}

fn enable_controls(st: &GuiState, enabled: bool) {
    for handle in [
        st.chk_desktop,
        st.chk_autostart,
        st.chk_launch,
        st.chk_remove_data,
        st.btn_action,
        st.btn_cancel,
    ] {
        if handle != 0 {
            unsafe {
                EnableWindow(handle, i32::from(enabled));
            }
        }
    }
}

// Only the status line changes. Invalidating the header can display a blank
// title between the background fill and text drawing on high-DPI displays.
fn repaint_status(hwnd: HWND) {
    let mut rect = Rect::default();
    unsafe { GetClientRect(hwnd, &mut rect) };
    GUI.with(|cell| {
        if let Some(st) = cell.borrow().as_ref() {
            rect.top = rect.bottom - scale_px(60, st.dpi);
            rect.right = scale_px(250, st.dpi);
        }
    });
    unsafe {
        InvalidateRect(hwnd, &rect, 0);
        UpdateWindow(hwnd);
    }
}

fn handle_gui_execute(hwnd: HWND) {
    let (tx, rx) = mpsc::channel();
    let opts = GUI.with(|cell| {
        let mut guard = cell.try_borrow_mut().ok()?;
        let st = guard.as_mut()?;
        if st.result.is_some() || st.finished {
            return None;
        }
        let mut opts = st.opts.clone();
        if opts.uninstall {
            opts.remove_user_data = is_checked(st.chk_remove_data);
            st.status_text = "正在退出并卸载…".into();
        } else {
            let desktop = is_checked(st.chk_desktop);
            let autostart = is_checked(st.chk_autostart);
            let initial = opts.resolve(st.previous);
            if desktop != initial.desktop {
                opts.desktop_shortcut = Some(desktop);
            }
            if autostart != initial.autostart {
                opts.autostart = Some(autostart);
            }
            opts.launch = opts.launch.with_settings(is_checked(st.chk_launch));
            st.status_text = if st.previous.is_some() {
                "正在更新程序…"
            } else {
                "正在安装…"
            }
            .into();
        }
        st.status_color = rgb(0x52, 0x52, 0x5B);
        st.result = Some(rx);
        Some(opts)
    });
    let Some(opts) = opts else {
        return;
    };
    // EnableWindow can synchronously ask us for the control's background color.
    GUI.with(|cell| {
        if let Some(st) = cell.borrow().as_ref() {
            enable_controls(st, false);
            unsafe {
                SetWindowTextW(st.btn_action, to_wide_null("请稍候…").as_ptr());
            }
        }
    });
    repaint_status(hwnd);
    let job = thread::Builder::new()
        .name("tp-setup".into())
        .spawn(move || {
            let result =
                std::panic::catch_unwind(|| install::execute(&opts).map_err(|e| e.to_string()))
                    .unwrap_or_else(|_| Err("安装程序意外中断。请重试。".to_owned()));
            if tx.send(result).is_ok() {
                unsafe {
                    PostMessageW(hwnd, WM_SETUP_DONE, 0, 0);
                }
            }
        });
    if let Err(e) = job {
        finish(hwnd, Err(e.to_string()));
    }
}

fn finish(hwnd: HWND, result: Result<(), String>) {
    let action = GUI.with(|cell| {
        let mut guard = cell.borrow_mut();
        let st = guard.as_mut()?;
        st.result = None;
        st.finished = result.is_ok();
        st.exit_code = i32::from(result.is_err());
        if st.finished {
            st.status_color = rgb(0x15, 0x75, 0x38);
            st.status_text = if st.opts.uninstall {
                "已卸载 TypePilot"
            } else if st.previous.is_some() {
                "更新完成"
            } else {
                "安装完成"
            }
            .into();
        } else {
            st.status_color = rgb(0xB9, 0x1C, 0x1C);
            st.status_text = "未完成，请重试".into();
        }
        Some(st.btn_action)
    });
    let Some(action) = action else { return };
    // Button changes can reenter the parent for painting.
    let label = if result.is_ok() { "完成" } else { "重试" };
    unsafe {
        SetWindowTextW(action, to_wide_null(label).as_ptr());
        if result.is_ok() {
            EnableWindow(action, 1);
            SetTimer(hwnd, TIMER_CLOSE_AFTER_SUCCESS, 850, 0);
        }
    }
    repaint_status(hwnd);
    if let Err(message) = result {
        GUI.with(|cell| {
            if let Some(st) = cell.borrow().as_ref() {
                enable_controls(st, true);
            }
        });
        unsafe {
            MessageBoxW(
                hwnd,
                to_wide_null(&message).as_ptr(),
                to_wide_null("TypePilot").as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn create_child_button(
    parent: HWND,
    hinst: HINSTANCE,
    font: HFONT,
    style: u32,
    id: usize,
    text: &str,
    bounds: (i32, i32, i32, i32),
) -> HWND {
    let cls = to_wide_null("BUTTON");
    let txt = to_wide_null(text);
    let child = unsafe {
        CreateWindowExW(
            0,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | style,
            bounds.0,
            bounds.1,
            bounds.2,
            bounds.3,
            parent,
            id as HMENU,
            hinst,
            ptr::null_mut(),
        )
    };
    if child != 0 && font != 0 {
        unsafe {
            SendMessageW(child, WM_SETFONT, font as usize, 1);
        }
    }
    child
}

pub fn run_gui(opts: SetupOptions) -> i32 {
    let previous = match current_install() {
        Ok(prev) => prev,
        Err(e) => {
            let text = to_wide_null(&format!(
                "无法读取已有安装。请检查目录和访问权限后重试。\n{e}"
            ));
            unsafe {
                MessageBoxW(
                    0,
                    text.as_ptr(),
                    to_wide_null("TypePilot").as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
            }
            return 1;
        }
    };
    let choices = opts.resolve(previous);
    let icc = InitCommonControlsExStruct {
        dw_size: size_of::<InitCommonControlsExStruct>() as u32,
        dw_icc: ICC_STANDARD_CLASSES,
    };
    unsafe {
        let _ = InitCommonControlsEx(&icc);
    }

    let hinst = unsafe { GetModuleHandleW(ptr::null()) };
    let big_w = unsafe { GetSystemMetrics(SM_CXICON) }.max(32);
    let big_h = unsafe { GetSystemMetrics(SM_CYICON) }.max(32);
    let sm_w = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let sm_h = unsafe { GetSystemMetrics(SM_CYSMICON) }.max(16);

    let icon_big = load_embedded_icon(hinst, big_w, big_h);
    let icon_small = load_embedded_icon(hinst, sm_w, sm_h);
    let cursor = unsafe { LoadCursorW(0, ptr::without_provenance::<u16>(IDC_ARROW_ID)) };
    let brush_body = unsafe { CreateSolidBrush(rgb(0xF7, 0xF6, 0xF3)) };
    let brush_header = unsafe { CreateSolidBrush(rgb(0xFF, 0xFF, 0xFF)) };
    let brush_divider = unsafe { CreateSolidBrush(rgb(0xE4, 0xE2, 0xDC)) };

    let class_w = to_wide_null(SETUP_WINDOW_CLASS);
    let wcx = WndClassExW {
        cb_size: size_of::<WndClassExW>() as u32,
        style: 0,
        lpfn_wnd_proc: setup_wnd_proc,
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance: hinst,
        h_icon: icon_big,
        h_cursor: cursor,
        hbr_background: brush_body,
        lpsz_menu_name: ptr::null(),
        lpsz_class_name: class_w.as_ptr(),
        h_icon_sm: icon_small,
    };
    unsafe {
        RegisterClassExW(&wcx);
    }

    let win_title = if opts.uninstall {
        "卸载 TypePilot"
    } else {
        "TypePilot 安装程序"
    };
    let title_w = to_wide_null(win_title);
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;

    let hwnd = unsafe {
        CreateWindowExW(
            // Commit the background, text and child controls in the same frame.
            WS_EX_COMPOSITED,
            class_w.as_ptr(),
            title_w.as_ptr(),
            style,
            100,
            100,
            520,
            360,
            0,
            0,
            hinst,
            ptr::null_mut(),
        )
    };
    if hwnd == 0 {
        return 1;
    }

    if icon_big != 0 {
        unsafe {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG, icon_big);
        }
    }
    if icon_small != 0 {
        unsafe {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, icon_small);
        }
    }

    let dpi = (unsafe { GetDpiForWindow(hwnd) } as i32).clamp(96, 480);
    let client_w = scale_px(500, dpi);
    let client_h = scale_px(326, dpi);

    let mut wr = Rect::default();
    let mut cr = Rect::default();
    unsafe {
        GetWindowRect(hwnd, &mut wr);
        GetClientRect(hwnd, &mut cr);
    }
    let frame_w = (wr.right - wr.left) - (cr.right - cr.left);
    let frame_h = (wr.bottom - wr.top) - (cr.bottom - cr.top);
    let total_w = client_w + frame_w;
    let total_h = client_h + frame_h;

    let mut work = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            (&mut work as *mut Rect).cast::<c_void>(),
            0,
        );
    }
    let pos_x = work.left + ((work.right - work.left - total_w) / 2).max(0);
    let pos_y = work.top + ((work.bottom - work.top - total_h) / 2).max(0);
    unsafe {
        SetWindowPos(
            hwnd,
            0,
            pos_x,
            pos_y,
            total_w,
            total_h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }

    let brand_px = scale_px(56, dpi);
    let icon_brand = load_embedded_icon(hinst, brand_px, brand_px);
    let font_title = make_font(155, FW_SEMIBOLD, dpi);
    let font_body = make_font(100, FW_NORMAL, dpi);
    let font_small = make_font(92, FW_NORMAL, dpi);

    let (chk_desktop, chk_autostart, chk_launch, chk_remove_data) = if opts.uninstall {
        let chk = create_child_button(
            hwnd,
            hinst,
            font_body,
            BS_AUTOCHECKBOX,
            ID_CHK_REMOVE_DATA,
            "同时删除规则、自动记忆和统计（无法撤销）",
            (
                scale_px(24, dpi),
                scale_px(158, dpi),
                scale_px(452, dpi),
                scale_px(28, dpi),
            ),
        );
        if opts.remove_user_data {
            unsafe {
                SendMessageW(chk, BM_SETCHECK, BST_CHECKED, 0);
            }
        }
        (0, 0, 0, chk)
    } else {
        let c1 = create_child_button(
            hwnd,
            hinst,
            font_body,
            BS_AUTOCHECKBOX,
            ID_CHK_DESKTOP,
            "在桌面创建快捷方式",
            (
                scale_px(24, dpi),
                scale_px(148, dpi),
                scale_px(440, dpi),
                scale_px(26, dpi),
            ),
        );
        let c2 = create_child_button(
            hwnd,
            hinst,
            font_body,
            BS_AUTOCHECKBOX,
            ID_CHK_AUTOSTART,
            "登录 Windows 时自动在后台启动",
            (
                scale_px(24, dpi),
                scale_px(178, dpi),
                scale_px(440, dpi),
                scale_px(26, dpi),
            ),
        );
        let c3 = create_child_button(
            hwnd,
            hinst,
            font_body,
            BS_AUTOCHECKBOX,
            ID_CHK_LAUNCH,
            if opts.launch == Launch::None {
                "安装完成后启动 TypePilot 并打开设置"
            } else {
                "安装后打开设置（不勾选则仅在后台运行）"
            },
            (
                scale_px(24, dpi),
                scale_px(208, dpi),
                scale_px(440, dpi),
                scale_px(26, dpi),
            ),
        );
        unsafe {
            SendMessageW(
                c1,
                BM_SETCHECK,
                if choices.desktop {
                    BST_CHECKED
                } else {
                    BST_UNCHECKED
                },
                0,
            );
            SendMessageW(
                c2,
                BM_SETCHECK,
                if choices.autostart {
                    BST_CHECKED
                } else {
                    BST_UNCHECKED
                },
                0,
            );
            SendMessageW(
                c3,
                BM_SETCHECK,
                if opts.launch == Launch::Settings {
                    BST_CHECKED
                } else {
                    BST_UNCHECKED
                },
                0,
            );
        }
        (c1, c2, c3, 0)
    };

    let action_label = if opts.uninstall {
        "卸载"
    } else if previous.is_some() {
        "更新或修复"
    } else {
        "立即安装"
    };
    let btn_action = create_child_button(
        hwnd,
        hinst,
        font_body,
        BS_DEFPUSHBUTTON,
        ID_BTN_ACTION,
        action_label,
        (
            scale_px(262, dpi),
            client_h - scale_px(48, dpi),
            scale_px(110, dpi),
            scale_px(34, dpi),
        ),
    );
    let btn_cancel = create_child_button(
        hwnd,
        hinst,
        font_body,
        BS_PUSHBUTTON,
        ID_BTN_CANCEL,
        "取消",
        (
            scale_px(382, dpi),
            client_h - scale_px(48, dpi),
            scale_px(94, dpi),
            scale_px(34, dpi),
        ),
    );

    GUI.with(|cell| {
        *cell.borrow_mut() = Some(GuiState {
            opts,
            previous,
            result: None,
            status_text: String::new(),
            status_color: rgb(0x52, 0x52, 0x5B),
            dpi,
            icon_brand,
            icon_big,
            icon_small,
            font_title,
            font_body,
            font_small,
            brush_header,
            brush_body,
            brush_divider,
            chk_desktop,
            chk_autostart,
            chk_launch,
            chk_remove_data,
            btn_action,
            btn_cancel,
            finished: false,
            exit_code: 0,
        });
    });

    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        if btn_action != 0 {
            SetFocus(btn_action);
        }
    }

    let mut msg = Msg::default();
    while unsafe { GetMessageW(&mut msg, 0, 0, 0) } > 0 {
        unsafe {
            if IsDialogMessageW(hwnd, &mut msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    GUI.with(|cell| {
        if let Some(st) = cell.borrow_mut().take() {
            unsafe {
                for f in [st.font_title, st.font_body, st.font_small] {
                    if f != 0 {
                        DeleteObject(f);
                    }
                }
                for b in [st.brush_header, st.brush_body, st.brush_divider] {
                    if b != 0 {
                        DeleteObject(b);
                    }
                }
                for ic in [st.icon_brand, st.icon_big, st.icon_small] {
                    if ic != 0 {
                        DestroyIcon(ic);
                    }
                }
            }
            st.exit_code
        } else {
            0
        }
    })
}
