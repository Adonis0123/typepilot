use crate::ffi::*;
use pilot::{Mode, Rule, Target};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::c_void,
    ptr,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TrayVisual {
    Active,
    Paused,
    Warning,
}

pub enum MenuAction {
    OpenPanel,
    TogglePause,
    CheckUpdates,
    SetAutoUpdate(bool),
    SetAppRule { app_id: String, key: String },
    Quit,
}

const CMD_OPEN_PANEL: usize = 1;
const CMD_TOGGLE_PAUSE: usize = 2;
const CMD_QUIT: usize = 3;
const CMD_CHECK_UPDATES: usize = 4;
const CMD_AUTO_UPDATE: usize = 5;
const CMD_APP_FOLLOW: usize = 10;
const CMD_APP_IGNORE: usize = 11;
const CMD_APP_TARGET_BASE: usize = 100;

fn taskbar_uses_light_theme() -> bool {
    let subkey = to_wide_null("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let val_name = to_wide_null("SystemUsesLightTheme");
    let mut hkey: HKEY = 0;
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) } != 0
        || hkey == 0
    {
        return false;
    }
    let mut data = [0u8; 4];
    let mut len = 4u32;
    let mut reg_type = 0u32;
    let rc = unsafe {
        RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            ptr::null_mut(),
            &mut reg_type,
            data.as_mut_ptr(),
            &mut len,
        )
    };
    unsafe {
        RegCloseKey(hkey);
    }
    rc == 0 && len == 4 && u32::from_le_bytes(data) != 0
}

fn rounded_box_alpha(x: f32, y: f32, half: f32, radius: f32) -> f32 {
    let qx = x.abs() - (half - radius);
    let qy = y.abs() - (half - radius);
    let outside = (qx.max(0.0).hypot(qy.max(0.0))) + qx.min(qy).min(0.0) - radius;
    (0.5 - outside).clamp(0.0, 1.0)
}

fn render_tray_hicon(visual: TrayVisual, light_taskbar: bool) -> HICON {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64);
    if visual == TrayVisual::Active {
        let size_y = unsafe { GetSystemMetrics(SM_CYSMICON) }.clamp(16, 64);
        let embedded = unsafe {
            LoadImageW(
                GetModuleHandleW(ptr::null()),
                ptr::without_provenance::<u16>(1),
                IMAGE_ICON,
                size,
                size_y,
                0,
            )
        } as HICON;
        if embedded != 0 {
            return embedded;
        }
    }
    let hdc = unsafe { CreateCompatibleDC(0) };
    if hdc == 0 {
        return 0;
    }
    let bmi = BitmapInfo {
        header: BitmapInfoHeader {
            size: std::mem::size_of::<BitmapInfoHeader>() as DWORD,
            width: size,
            height: -size,
            planes: 1,
            bit_count: 32,
            compression: BI_RGB,
            ..BitmapInfoHeader::default()
        },
        colors: [0],
    };
    let mut bits_ptr: *mut c_void = ptr::null_mut();
    let hbm_color =
        unsafe { CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, ptr::null_mut(), 0) };
    if hbm_color == 0 || bits_ptr.is_null() {
        unsafe {
            DeleteDC(hdc);
        }
        return 0;
    }

    let (bg_rgb, fg_rgb): ((u8, u8, u8), (u8, u8, u8)) = match (visual, light_taskbar) {
        (TrayVisual::Active, true) => ((0xC9, 0x42, 0x1B), (0xFF, 0xFF, 0xFF)),
        (TrayVisual::Active, false) => ((0xE0, 0x52, 0x28), (0xFF, 0xFF, 0xFF)),
        (TrayVisual::Paused, true) => ((0x72, 0x72, 0x76), (0xFF, 0xFF, 0xFF)),
        (TrayVisual::Paused, false) => ((0x64, 0x64, 0x68), (0xF3, 0xF3, 0xF3)),
        (TrayVisual::Warning, _) => ((0xD9, 0x77, 0x06), (0xFF, 0xFF, 0xFF)),
    };

    let pixels = unsafe {
        std::slice::from_raw_parts_mut(bits_ptr.cast::<u8>(), (size * size * 4) as usize)
    };
    pixels.fill(0);

    let center = (size as f32 - 1.0) * 0.5;
    let half = (size as f32) * 0.44;
    let radius = (size as f32) * 0.22;
    let s = size as f32;

    for py in 0..size {
        for px_x in 0..size {
            let dx = px_x as f32 - center;
            let dy = py as f32 - center;
            let box_a = rounded_box_alpha(dx, dy, half, radius);
            if box_a <= 0.0 {
                continue;
            }
            let nx = (px_x as f32 + 0.5) / s;
            let ny = (py as f32 + 0.5) / s;
            let in_glyph = match visual {
                TrayVisual::Active => {
                    // Stylized "T" keycap glyph
                    let top_bar = (0.27..=0.73).contains(&nx) && (0.28..=0.40).contains(&ny);
                    let stem = (0.44..=0.56).contains(&nx) && (0.28..=0.74).contains(&ny);
                    top_bar || stem
                }
                TrayVisual::Paused => {
                    // Two pause bars "||"
                    let left_bar = (0.33..=0.44).contains(&nx) && (0.30..=0.70).contains(&ny);
                    let right_bar = (0.56..=0.67).contains(&nx) && (0.30..=0.70).contains(&ny);
                    left_bar || right_bar
                }
                TrayVisual::Warning => {
                    // Exclamation "!"
                    let bar = (0.44..=0.56).contains(&nx) && (0.26..=0.56).contains(&ny);
                    let dot = (0.44..=0.56).contains(&nx) && (0.64..=0.75).contains(&ny);
                    bar || dot
                }
            };
            let (r, g, b) = if in_glyph { fg_rgb } else { bg_rgb };
            let a = (box_a * 255.0).round() as u8;
            let idx = ((py * size + px_x) * 4) as usize;
            pixels[idx] = b;
            pixels[idx + 1] = g;
            pixels[idx + 2] = r;
            pixels[idx + 3] = a;
        }
    }

    let mask_stride = ((size + 15) / 16 * 2) as usize;
    let mask_bits = vec![0u8; mask_stride * (size as usize)];
    let hbm_mask = unsafe { CreateBitmap(size, size, 1, 1, mask_bits.as_ptr().cast()) };
    let info = IconInfo {
        f_icon: 1,
        x_hotspot: 0,
        y_hotspot: 0,
        hbm_mask,
        hbm_color,
    };
    let hicon = unsafe { CreateIconIndirect(&info) };
    unsafe {
        if hbm_mask != 0 {
            DeleteObject(hbm_mask);
        }
        DeleteObject(hbm_color);
        DeleteDC(hdc);
    }
    hicon
}

pub struct TrayController {
    hwnd: HWND,
    icon: HICON,
    visual: Option<TrayVisual>,
    light_theme: bool,
    tip: String,
    added: bool,
}

impl TrayController {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            icon: 0,
            visual: None,
            light_theme: taskbar_uses_light_theme(),
            tip: String::new(),
            added: false,
        }
    }

    pub fn sync(&mut self, visual: TrayVisual, tip: &str) {
        let light = taskbar_uses_light_theme();
        let need_icon = self.icon == 0 || self.visual != Some(visual) || self.light_theme != light;
        if !need_icon && self.added && self.tip == tip {
            return;
        }
        if need_icon {
            let new_icon = render_tray_hicon(visual, light);
            if new_icon != 0 {
                if self.icon != 0 {
                    unsafe {
                        DestroyIcon(self.icon);
                    }
                }
                self.icon = new_icon;
                self.visual = Some(visual);
                self.light_theme = light;
            }
        }
        self.tip = tip.to_owned();
        self.push_notify(if self.added { NIM_MODIFY } else { NIM_ADD });
    }

    pub fn readd(&mut self) {
        self.added = false;
        if let Some(v) = self.visual {
            let tip = self.tip.clone();
            self.sync(v, &tip);
        }
    }

    fn push_notify(&mut self, action: DWORD) {
        let mut nid = NotifyIconDataW {
            cb_size: std::mem::size_of::<NotifyIconDataW>() as DWORD,
            hwnd: self.hwnd,
            u_id: 1,
            u_flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            u_callback_message: WM_APP_TRAY,
            h_icon: self.icon,
            sz_tip: [0; 128],
            dw_state: 0,
            dw_state_mask: 0,
            sz_info: [0; 256],
            u_version: 0,
            sz_info_title: [0; 64],
            dw_info_flags: 0,
            guid_item: Guid::default(),
            h_balloon_icon: 0,
        };
        copy_wide_trunc(&mut nid.sz_tip, &self.tip);
        if unsafe { Shell_NotifyIconW(action, &mut nid) } != 0 {
            self.added = action != NIM_DELETE;
        } else if action == NIM_MODIFY && unsafe { Shell_NotifyIconW(NIM_ADD, &mut nid) } != 0 {
            self.added = true;
        }
    }

    pub fn remove(&mut self) {
        if self.added {
            let mut nid = NotifyIconDataW {
                cb_size: std::mem::size_of::<NotifyIconDataW>() as DWORD,
                hwnd: self.hwnd,
                u_id: 1,
                u_flags: 0,
                u_callback_message: 0,
                h_icon: 0,
                sz_tip: [0; 128],
                dw_state: 0,
                dw_state_mask: 0,
                sz_info: [0; 256],
                u_version: 0,
                sz_info_title: [0; 64],
                dw_info_flags: 0,
                guid_item: Guid::default(),
                h_balloon_icon: 0,
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &mut nid);
            }
            self.added = false;
        }
        if self.icon != 0 {
            unsafe {
                DestroyIcon(self.icon);
            }
            self.icon = 0;
        }
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        self.remove();
    }
}

fn build_target_choices(
    sources: &BTreeMap<String, String>,
    mode_sources: &BTreeSet<String>,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (id, name) in sources {
        if mode_sources.contains(id) {
            out.push((
                Target::new(id.clone(), Some(Mode::Native)).to_key(),
                format!("{name} · 中文"),
            ));
            out.push((
                Target::new(id.clone(), Some(Mode::Latin)).to_key(),
                format!("{name} · 英文"),
            ));
        } else {
            out.push((id.clone(), name.clone()));
        }
    }
    out
}

pub struct TrayMenuContext<'a> {
    pub paused: bool,
    pub automatic_updates: Option<bool>,
    pub rules_ok: bool,
    pub state_issue: bool,
    pub recent_app: Option<(&'a str, &'a str, Option<&'a Rule>)>,
    pub sources: &'a BTreeMap<String, String>,
    pub mode_sources: &'a BTreeSet<String>,
}

pub fn show_tray_popup(hwnd: HWND, ctx: TrayMenuContext<'_>) -> Option<MenuAction> {
    let menu = unsafe { CreatePopupMenu() };
    if menu == 0 {
        return None;
    }

    let choices = build_target_choices(ctx.sources, ctx.mode_sources);

    unsafe {
        if !ctx.rules_ok {
            let w = to_wide_null("rules.json 无效，自动切换已暂停");
            AppendMenuW(menu, MF_STRING | MF_GRAYED | MF_DISABLED, 0, w.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        } else if ctx.state_issue {
            let w = to_wide_null("state.json 无法保存，统计暂不可用");
            AppendMenuW(menu, MF_STRING | MF_GRAYED | MF_DISABLED, 0, w.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        }

        let open_text = to_wide_null("打开 TypePilot…");
        AppendMenuW(menu, MF_STRING, CMD_OPEN_PANEL, open_text.as_ptr());

        let pause_label = if ctx.paused {
            "恢复自动切换"
        } else {
            "暂停自动切换"
        };
        let pause_text = to_wide_null(pause_label);
        let pause_flags = if ctx.rules_ok {
            MF_STRING
        } else {
            MF_STRING | MF_GRAYED | MF_DISABLED
        };
        AppendMenuW(menu, pause_flags, CMD_TOGGLE_PAUSE, pause_text.as_ptr());

        if ctx.rules_ok
            && let Some((_app_id, app_name, current_rule)) = ctx.recent_app
        {
            let sub_menu = CreatePopupMenu();
            if sub_menu != 0 {
                let is_ignored = current_rule.is_some_and(|r| r.ignored);
                let cur_key = if is_ignored {
                    Some("-".to_owned())
                } else {
                    current_rule
                        .and_then(|r| r.target.as_ref())
                        .map(Target::to_key)
                };

                let follow_flags = if cur_key.is_none() {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                };
                let follow_w = to_wide_null("跟随全局");
                AppendMenuW(sub_menu, follow_flags, CMD_APP_FOLLOW, follow_w.as_ptr());

                if !choices.is_empty() {
                    AppendMenuW(sub_menu, MF_SEPARATOR, 0, ptr::null());
                    for (idx, (key, label)) in choices.iter().enumerate() {
                        if idx >= 200 {
                            break;
                        }
                        let flags = if cur_key.as_deref() == Some(key.as_str()) {
                            MF_STRING | MF_CHECKED
                        } else {
                            MF_STRING
                        };
                        let item_w = to_wide_null(label);
                        AppendMenuW(sub_menu, flags, CMD_APP_TARGET_BASE + idx, item_w.as_ptr());
                    }
                }

                AppendMenuW(sub_menu, MF_SEPARATOR, 0, ptr::null());
                let ign_flags = if is_ignored {
                    MF_STRING | MF_CHECKED
                } else {
                    MF_STRING
                };
                let ign_w = to_wide_null("忽略此应用");
                AppendMenuW(sub_menu, ign_flags, CMD_APP_IGNORE, ign_w.as_ptr());

                AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                let title_w = to_wide_null(&format!("为 {app_name} 设置"));
                AppendMenuW(menu, MF_POPUP, sub_menu as usize, title_w.as_ptr());
            }
        }

        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        let check = to_wide_null("检查更新…");
        AppendMenuW(menu, MF_STRING, CMD_CHECK_UPDATES, check.as_ptr());
        let (label, flags) = match ctx.automatic_updates {
            Some(true) => ("自动更新", MF_CHECKED),
            Some(false) => ("自动更新", 0),
            None => (
                "无法读取自动更新状态，请在设置中重试",
                MF_GRAYED | MF_DISABLED,
            ),
        };
        let auto = to_wide_null(label);
        AppendMenuW(menu, MF_STRING | flags, CMD_AUTO_UPDATE, auto.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        let quit_w = to_wide_null("退出 TypePilot");
        AppendMenuW(menu, MF_STRING, CMD_QUIT, quit_w.as_ptr());
    }

    let mut pt = Point::default();
    unsafe {
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
    }
    let chosen = unsafe {
        TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_NONOTIFY | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            hwnd,
            ptr::null(),
        )
    } as usize;
    unsafe {
        PostMessageW(hwnd, WM_NULL, 0, 0);
        // Destroying `menu` destroys attached popup submenus recursively.
        DestroyMenu(menu);
    }

    match chosen {
        CMD_OPEN_PANEL => Some(MenuAction::OpenPanel),
        CMD_TOGGLE_PAUSE => Some(MenuAction::TogglePause),
        CMD_CHECK_UPDATES => Some(MenuAction::CheckUpdates),
        CMD_AUTO_UPDATE => ctx
            .automatic_updates
            .map(|enabled| MenuAction::SetAutoUpdate(!enabled)),
        CMD_QUIT => Some(MenuAction::Quit),
        CMD_APP_FOLLOW => ctx.recent_app.map(|(id, _, _)| MenuAction::SetAppRule {
            app_id: id.to_owned(),
            key: String::new(),
        }),
        CMD_APP_IGNORE => ctx.recent_app.map(|(id, _, _)| MenuAction::SetAppRule {
            app_id: id.to_owned(),
            key: "-".to_owned(),
        }),
        cmd if cmd >= CMD_APP_TARGET_BASE => {
            let idx = cmd - CMD_APP_TARGET_BASE;
            let (key, _) = choices.get(idx)?;
            let (id, _, _) = ctx.recent_app?;
            Some(MenuAction::SetAppRule {
                app_id: id.to_owned(),
                key: key.clone(),
            })
        }
        _ => None,
    }
}
