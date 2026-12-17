#![cfg_attr(not(test), windows_subsystem = "windows")]

#[cfg(windows)]
mod chrome;
#[cfg(windows)]
mod ffi;
#[cfg(windows)]
mod switching;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod uia;
#[cfg(any(windows, test))]
mod writer;

#[cfg(windows)]
mod resident {
    use crate::{
        chrome::ChromeRegionWatcher,
        ffi::*,
        switching::Switcher,
        tray::{MenuAction, TrayController, TrayMenuContext, TrayVisual, show_tray_popup},
        writer::Writer,
    };
    use pilot::{
        Area, Engine, RULES, Rules, STATE, State, Target, WINDOWS_CHROME, directory,
        edit_with_modes, load_with_modes, lock, save_with_modes,
    };
    use std::{
        cell::RefCell,
        collections::{BTreeMap, BTreeSet},
        env,
        fs::File,
        io,
        path::PathBuf,
        ptr,
        sync::atomic::{AtomicIsize, AtomicU32, AtomicU64, Ordering},
    };
    use win_common::{
        CORE_MUTEX_NAME, WindowTarget, app_name, exe_basename_lower, launch_sibling_exe,
        query_process_exe_path, reset_panel_quit_event, resolve_foreground_target,
        signal_panel_quit, updates::Request as UpdateRequest, watch_directory,
    };

    const HIDDEN_CLASS_NAME: &str = "TypePilotResidentHiddenWindow";
    const TIMER_SAVE_STATE: usize = 1;
    const SAVE_DEBOUNCE_MS: u32 = 500;

    static NOTIFY_HWND: AtomicIsize = AtomicIsize::new(0);
    static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);
    static LATEST_FG_SEQ: AtomicU64 = AtomicU64::new(0);

    thread_local! {
        static APP: RefCell<Option<ResidentApp>> = const { RefCell::new(None) };
    }

    struct TraySnapshot {
        paused: bool,
        automatic_updates: Option<bool>,
        rules_ok: bool,
        state_issue: bool,
        recent: Option<(String, String, Option<pilot::Rule>)>,
        sources: BTreeMap<String, String>,
        mode_sources: BTreeSet<String>,
    }

    struct ResidentApp {
        hwnd: HWND,
        dir: PathBuf,
        engine: Engine,
        switching: Switcher,
        rules_ok: bool,
        state_ok: bool,
        save_failed: bool,
        save_scheduled: bool,
        writer: Writer,
        window: Option<WindowTarget>,
        recent_external_app: Option<(String, String)>,
        chrome_uia: ChromeRegionWatcher,
        tray: TrayController,
        shutting_down: bool,
    }

    impl ResidentApp {
        fn automatic_updates(&self) -> Option<bool> {
            win_common::updates::configured().ok()
        }

        fn update_on_wake(&self) {
            if !self.shutting_down && self.automatic_updates() == Some(true) {
                // Only a startup or resume event may launch the helper.
                // The helper enforces the daily limit across restarts.
                let _ = UpdateRequest::Automatic.launch();
            }
        }

        fn request_update(&self, request: UpdateRequest) {
            if request.launch().is_none() {
                let _ = std::thread::Builder::new().spawn(|| unsafe {
                    MessageBoxW(
                        0,
                        to_wide_null("无法启动更新。请重新运行 TypePilot 安装包。").as_ptr(),
                        to_wide_null("TypePilot 更新").as_ptr(),
                        0x10,
                    );
                });
            }
        }

        fn schedule_foreground_reeval(&self) {
            if self.rules_ok && !self.engine.rules.paused {
                let seq = LATEST_FG_SEQ.fetch_add(1, Ordering::AcqRel) + 1;
                unsafe {
                    let _ = PostMessageW(self.hwnd, WM_APP_FOREGROUND, seq as usize, 0);
                }
            }
        }

        fn apply_rules(&mut self, rules: Rules, valid: bool) {
            self.rules_ok = valid;
            if self.engine.replace_rules(rules) {
                self.switching.cancel(&mut self.engine);
            }
            if !self.engine.rules.regions_for(WINDOWS_CHROME) {
                self.chrome_uia.leave_chrome();
            }
        }

        fn reload_files(&mut self) {
            let mut recovered_state = false;
            if !self.state_ok
                && let Ok(recovered) = load_with_modes::<State>(&self.dir.join(STATE), true)
            {
                self.engine.invalidate();
                self.switching.cancel(&mut self.engine);
                self.engine.state = recovered;
                self.engine.take_dirty();
                self.state_ok = true;
                self.save_failed = false;
                recovered_state = true;
            }

            let rules_res = load_with_modes::<Rules>(&self.dir.join(RULES), true);
            let ok = rules_res.is_ok();
            let rules = rules_res.unwrap_or_else(|_| Rules {
                paused: true,
                ..Rules::default()
            });
            let changed = self.rules_ok != ok || rules != self.engine.rules;
            if changed {
                self.apply_rules(rules, ok);
            }
            self.sync_tray();
            if changed || recovered_state {
                self.schedule_foreground_reeval();
            }
        }

        fn sync_tray(&mut self) {
            let (visual, tip) = if !self.rules_ok {
                (TrayVisual::Warning, "TypePilot（rules.json 无效，已暂停）")
            } else if !self.state_ok || self.save_failed {
                (TrayVisual::Warning, "TypePilot（统计文件无法保存）")
            } else if self.engine.rules.paused {
                (TrayVisual::Paused, "TypePilot（已暂停）")
            } else {
                (TrayVisual::Active, "TypePilot")
            };
            self.tray.sync(visual, tip);
        }

        fn schedule_state_save(&mut self) {
            if !self.state_ok || !self.engine.take_dirty() {
                return;
            }
            if !self.save_scheduled {
                let ok =
                    unsafe { SetTimer(self.hwnd, TIMER_SAVE_STATE, SAVE_DEBOUNCE_MS, ptr::null()) };
                if ok != 0 {
                    self.save_scheduled = true;
                } else {
                    self.flush_state_async();
                }
            }
        }

        fn flush_state_async(&mut self) {
            if self.save_scheduled {
                unsafe {
                    KillTimer(self.hwnd, TIMER_SAVE_STATE);
                }
                self.save_scheduled = false;
            }
            if !self.state_ok {
                return;
            }
            let _ = self.engine.take_dirty();
            if !self.writer.queue(self.engine.state.clone()) {
                self.save_failed = true;
                self.sync_tray();
            }
        }

        fn flush_state_sync(&mut self) {
            if self.save_scheduled {
                unsafe {
                    KillTimer(self.hwnd, TIMER_SAVE_STATE);
                }
                self.save_scheduled = false;
            }
            if !self.state_ok {
                return;
            }
            let _ = self.engine.take_dirty();
            self.save_failed = !self.writer.flush(self.engine.state.clone());
        }

        fn handle_desktop_switch(&mut self) {
            self.switching.cancel(&mut self.engine);
            self.chrome_uia.leave_chrome();
            self.window = None;
            self.engine.invalidate();
            self.flush_state_async();
        }

        fn handle_foreground_change(&mut self, seq: u64) {
            if seq != LATEST_FG_SEQ.load(Ordering::Acquire) || self.shutting_down {
                return;
            }
            let Some(target) = resolve_foreground_target() else {
                self.chrome_uia.leave_chrome();
                self.switching.cancel(&mut self.engine);
                self.engine.invalidate();
                self.window = None;
                return;
            };
            if matches!(
                target.app_id.as_str(),
                "lockapp.exe" | "logonui.exe" | "credentialuibroker.exe" | "consent.exe"
            ) {
                self.handle_desktop_switch();
                return;
            }
            if target.app_id == "typepilot.exe" || !target.is_current() {
                return;
            }
            let regions =
                target.app_id == WINDOWS_CHROME && self.engine.rules.regions_for(WINDOWS_CHROME);
            if !regions {
                self.chrome_uia.leave_chrome();
            }
            if let Some(previous) = self.window.take() {
                if previous.app_id != target.app_id
                    || (regions && previous.top_hwnd != target.top_hwnd)
                {
                    self.switching.leave(&mut self.engine, &previous);
                } else if previous != target {
                    self.switching.cancel(&mut self.engine);
                }
            }
            self.schedule_state_save();
            if target.app_id == "typepilot-panel.exe" {
                return;
            }
            if !matches!(
                target.app_id.as_str(),
                "explorer.exe" | "applicationframehost.exe" | "shellexperiencehost.exe"
            ) || self.recent_external_app.is_none()
            {
                self.recent_external_app = Some((target.app_id.clone(), target.exe_path.clone()));
            }
            if regions {
                self.chrome_uia.enter(&target, win_event_proc);
            } else if self.rules_ok && !self.engine.rules.paused {
                self.switching.enter(&mut self.engine, &target, Area::App);
            }
            self.window = Some(target);
            self.schedule_state_save();
        }

        fn handle_chrome_area_change(&mut self) {
            if self.shutting_down || !self.engine.rules.regions_for(WINDOWS_CHROME) {
                return;
            }
            let Some(area) = self.chrome_uia.take_area() else {
                return;
            };
            let Some(previous) = self.window.as_ref() else {
                return;
            };
            let Some(current) = resolve_foreground_target() else {
                return;
            };
            if current.app_id != WINDOWS_CHROME
                || current.pid != previous.pid
                || current.top_hwnd != previous.top_hwnd
            {
                return;
            }
            self.switching.enter(&mut self.engine, &current, area);
            self.window = Some(current);
            self.schedule_state_save();
        }

        fn open_panel(&self) {
            wake_or_launch_panel(true, false);
        }

        fn apply_tray_edit(&mut self, app_id: Option<&str>, key: &str) {
            if let Some(id) = app_id
                && (!pilot::valid_id(id)
                    || (!key.is_empty() && key != "-" && Target::from_key(key).is_none()))
            {
                return;
            }
            let res = edit_with_modes(&self.dir, true, |rules| match app_id {
                None => {
                    rules.paused = !rules.paused;
                }
                Some(id) => {
                    let mut rule = rules.apps.get(id).cloned().unwrap_or_default();
                    rule.ignored = key == "-";
                    if !rule.ignored {
                        rule.target = Target::from_key(key);
                    }
                    rules.set_app(id, rule);
                }
            });
            if let Ok(updated) = res {
                self.apply_rules(updated, true);
                self.sync_tray();
                self.schedule_foreground_reeval();
            }
        }

        fn prepare_tray_snapshot(&mut self) -> TraySnapshot {
            self.switching.refresh();
            let recent = self.recent_external_app.as_ref().map(|(id, path)| {
                let rule = self.engine.rules.apps.get(id).cloned();
                (id.clone(), app_name(id, path), rule)
            });
            TraySnapshot {
                paused: self.engine.rules.paused,
                automatic_updates: self.automatic_updates(),
                rules_ok: self.rules_ok,
                state_issue: !self.state_ok || self.save_failed,
                recent,
                sources: self.switching.sources.clone(),
                mode_sources: self.switching.modes.clone(),
            }
        }

        fn apply_menu_action(&mut self, action: MenuAction) -> bool {
            match action {
                MenuAction::OpenPanel => {
                    self.open_panel();
                    false
                }
                MenuAction::TogglePause => {
                    self.apply_tray_edit(None, "");
                    false
                }
                MenuAction::CheckUpdates => {
                    self.request_update(UpdateRequest::Check);
                    false
                }
                MenuAction::SetAutoUpdate(enabled) => {
                    self.request_update(UpdateRequest::SetEnabled(enabled));
                    false
                }
                MenuAction::SetAppRule { app_id, key } => {
                    self.apply_tray_edit(Some(&app_id), &key);
                    false
                }
                MenuAction::Quit => {
                    self.initiate_shutdown();
                    true
                }
            }
        }

        fn initiate_shutdown(&mut self) {
            if self.shutting_down {
                return;
            }
            self.shutting_down = true;
            self.switching.cancel(&mut self.engine);
            self.chrome_uia.shutdown();
            self.flush_state_sync();
            signal_panel_quit();
            self.tray.remove();
        }
    }

    unsafe extern "system" fn wake_panel_enum_proc(hwnd: HWND, lparam: isize) -> BOOL {
        if unsafe { IsWindowVisible(hwnd) } == 0 {
            return 1;
        }
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if let Some(path) = query_process_exe_path(pid)
            && exe_basename_lower(&path).as_deref() == Some("typepilot-panel.exe")
        {
            unsafe {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
                *(lparam as *mut bool) = true;
            }
            return 0;
        }
        1
    }

    fn wake_existing_panel_window() -> bool {
        let mut woke = false;
        unsafe {
            EnumWindows(wake_panel_enum_proc, ptr::from_mut(&mut woke) as isize);
        }
        woke
    }

    fn wake_or_launch_panel(allow_launch: bool, background: bool) -> bool {
        if !allow_launch {
            return false;
        }
        if !wake_existing_panel_window() {
            reset_panel_quit_event();
            let args: &[&str] = if background { &["--background"] } else { &[] };
            return launch_sibling_exe("typepilot-panel.exe", args);
        }
        true
    }

    unsafe extern "system" fn win_event_proc(
        hook: HWINEVENTHOOK,
        event: DWORD,
        hwnd: HWND,
        _id_object: LONG,
        _id_child: LONG,
        _event_thread: DWORD,
        _event_time: DWORD,
    ) {
        let target = NOTIFY_HWND.load(Ordering::Acquire);
        if target == 0 {
            return;
        }
        match event {
            EVENT_SYSTEM_FOREGROUND => {
                let seq = LATEST_FG_SEQ.fetch_add(1, Ordering::AcqRel) + 1;
                unsafe {
                    let _ = PostMessageW(target, WM_APP_FOREGROUND, seq as usize, 0);
                }
            }
            EVENT_OBJECT_FOCUS => unsafe {
                let _ = PostMessageW(target, WM_APP_CHROME_FOCUS, hook as usize, hwnd);
            },
            EVENT_SYSTEM_DESKTOPSWITCH => unsafe {
                let _ = PostMessageW(target, WM_APP_DESKTOP_SWITCH, 0, 0);
            },
            _ => {}
        }
    }

    unsafe extern "system" fn hidden_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        match msg {
            WM_APP_FOREGROUND => {
                APP.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut()
                        && let Some(app) = guard.as_mut()
                    {
                        app.handle_foreground_change(wparam as u64);
                    }
                });
                0
            }
            WM_APP_DESKTOP_SWITCH => {
                APP.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut()
                        && let Some(app) = guard.as_mut()
                    {
                        app.handle_desktop_switch();
                        // On unlock the foreground event can precede the desktop notification.
                        app.schedule_foreground_reeval();
                    }
                });
                0
            }
            WM_POWERBROADCAST if wparam == PBT_APMRESUMEAUTOMATIC => {
                APP.with(|cell| {
                    if let Ok(guard) = cell.try_borrow()
                        && let Some(app) = guard.as_ref()
                    {
                        app.update_on_wake();
                    }
                });
                1
            }
            WM_APP_RELOAD_FILES => {
                APP.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut()
                        && let Some(app) = guard.as_mut()
                    {
                        app.reload_files();
                    }
                });
                0
            }
            WM_APP_CHROME_FOCUS => {
                APP.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut()
                        && let Some(app) = guard.as_mut()
                    {
                        app.chrome_uia.focus(wparam as isize, lparam);
                    }
                });
                0
            }
            WM_APP_CHROME_AREA => {
                APP.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut()
                        && let Some(app) = guard.as_mut()
                    {
                        app.handle_chrome_area_change();
                    }
                });
                0
            }
            WM_APP_SAVE_DONE => {
                let ok = wparam != 0;
                APP.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut()
                        && let Some(app) = guard.as_mut()
                    {
                        let prev = app.save_failed;
                        app.save_failed = !ok;
                        if prev != app.save_failed {
                            app.sync_tray();
                        }
                    }
                });
                0
            }
            WM_TIMER if wparam == TIMER_SAVE_STATE => {
                APP.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut()
                        && let Some(app) = guard.as_mut()
                    {
                        app.flush_state_async();
                    }
                });
                0
            }
            WM_TIMER => {
                APP.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut()
                        && let Some(app) = guard.as_mut()
                    {
                        app.switching.confirm(&mut app.engine, wparam);
                        app.schedule_state_save();
                    }
                });
                0
            }
            WM_APP_TRAY => {
                let event = (lparam as u32) & 0xFFFF;
                if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                    let snapshot = APP.with(|cell| {
                        cell.try_borrow_mut()
                            .ok()
                            .and_then(|mut g| g.as_mut().map(ResidentApp::prepare_tray_snapshot))
                    });
                    if let Some(snap) = snapshot {
                        let recent_view = snap
                            .recent
                            .as_ref()
                            .map(|(id, name, rule)| (id.as_str(), name.as_str(), rule.as_ref()));
                        if let Some(action) = show_tray_popup(
                            hwnd,
                            TrayMenuContext {
                                paused: snap.paused,
                                automatic_updates: snap.automatic_updates,
                                rules_ok: snap.rules_ok,
                                state_issue: snap.state_issue,
                                recent_app: recent_view,
                                sources: &snap.sources,
                                mode_sources: &snap.mode_sources,
                            },
                        ) {
                            let should_destroy = APP.with(|cell| {
                                cell.try_borrow_mut()
                                    .ok()
                                    .and_then(|mut g| {
                                        g.as_mut().map(|app| app.apply_menu_action(action))
                                    })
                                    .unwrap_or(false)
                            });
                            if should_destroy {
                                unsafe {
                                    DestroyWindow(hwnd);
                                }
                            }
                        }
                    }
                } else if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                    let do_open =
                        APP.with(|cell| cell.try_borrow().ok().is_some_and(|g| g.is_some()));
                    if do_open {
                        APP.with(|cell| {
                            if let Ok(guard) = cell.try_borrow()
                                && let Some(app) = guard.as_ref()
                            {
                                app.open_panel();
                            }
                        });
                    }
                }
                0
            }
            WM_CLOSE => {
                APP.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut()
                        && let Some(app) = guard.as_mut()
                    {
                        app.initiate_shutdown();
                    }
                });
                unsafe {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_ENDSESSION => {
                if wparam != 0 {
                    APP.with(|cell| {
                        if let Ok(mut guard) = cell.try_borrow_mut()
                            && let Some(app) = guard.as_mut()
                        {
                            app.initiate_shutdown();
                        }
                    });
                }
                0
            }
            WM_DESTROY => {
                unsafe {
                    PostQuitMessage(0);
                }
                0
            }
            _ => {
                let tb_msg = TASKBAR_CREATED_MSG.load(Ordering::Relaxed);
                if tb_msg != 0 && msg == tb_msg {
                    APP.with(|cell| {
                        if let Ok(mut guard) = cell.try_borrow_mut()
                            && let Some(app) = guard.as_mut()
                        {
                            app.tray.readd();
                        }
                    });
                    return 0;
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
    }

    fn acknowledge_startup(pid: u32) -> bool {
        let name = to_wide_null(&format!(r"Local\TypePilotSetupReady-{pid}"));
        let event = unsafe { OpenEventW(0x0002, 0, name.as_ptr()) };
        if event.is_null() {
            return false;
        }
        let ready = unsafe { SetEvent(event) != 0 };
        unsafe { CloseHandle(event) };
        ready
    }

    pub fn run() -> io::Result<()> {
        let setup_pid =
            env::args().find_map(|arg| arg.strip_prefix("--setup-ready=")?.parse::<u32>().ok());
        let want_open_panel = env::args().any(|a| a == "--open-panel");
        let suppress_first_panel = env::args().any(|a| a == "--no-first-panel");
        let background_panel = env::args().any(|a| a == "--background");

        let mutex_name = to_wide_null(CORE_MUTEX_NAME);
        let mutex = unsafe { CreateMutexW(ptr::null_mut(), 0, mutex_name.as_ptr()) };
        if mutex.is_null() {
            return Ok(());
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            if setup_pid.is_none() {
                wake_or_launch_panel(!suppress_first_panel, background_panel);
            }
            unsafe {
                CloseHandle(mutex);
            }
            return Ok(());
        }

        let dir = directory()?;
        let Ok(_lock_guard) = lock(&dir.join("core.lock")) else {
            if setup_pid.is_none() {
                wake_or_launch_panel(!suppress_first_panel, background_panel);
            }
            unsafe {
                CloseHandle(mutex);
            }
            return Ok(());
        };

        reset_panel_quit_event();
        let first_run = !dir.join(RULES).exists() && !dir.join("started").exists();

        let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
        let class_w = to_wide_null(HIDDEN_CLASS_NAME);
        let wc = WndClassW {
            style: 0,
            wnd_proc: hidden_wnd_proc,
            cls_extra: 0,
            wnd_extra: 0,
            instance: hinstance,
            icon: 0,
            cursor: 0,
            background: 0,
            menu_name: ptr::null(),
            class_name: class_w.as_ptr(),
        };
        unsafe {
            RegisterClassW(&wc);
        }

        let title_w = to_wide_null("TypePilot Resident");
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_w.as_ptr(),
                title_w.as_ptr(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                0,
                0,
                hinstance,
                ptr::null_mut(),
            )
        };
        if hwnd == 0 {
            unsafe {
                CloseHandle(mutex);
            }
            return Err(io::Error::other("failed to create hidden resident window"));
        }
        NOTIFY_HWND.store(hwnd, Ordering::Release);

        let taskbar_msg =
            unsafe { RegisterWindowMessageW(to_wide_null("TaskbarCreated").as_ptr()) };
        TASKBAR_CREATED_MSG.store(taskbar_msg, Ordering::Relaxed);
        let state_load = load_with_modes::<State>(&dir.join(STATE), true);
        let state_ok = state_load.is_ok();
        let state_path = dir.join(STATE);
        let writer = Writer::spawn(
            move |state| save_with_modes(&state_path, state, true).is_ok(),
            move |ok| unsafe {
                let _ = PostMessageW(hwnd, WM_APP_SAVE_DONE, usize::from(ok), 0);
            },
        )?;

        let mut app = ResidentApp {
            hwnd,
            dir: dir.clone(),
            engine: Engine::new(Rules::default(), state_load.unwrap_or_default()),
            switching: Switcher::new(hwnd),
            rules_ok: false,
            state_ok,
            save_failed: false,
            save_scheduled: false,
            writer,
            window: None,
            recent_external_app: None,
            chrome_uia: ChromeRegionWatcher::new(hwnd),
            tray: TrayController::new(hwnd),
            shutting_down: false,
        };
        app.reload_files();
        // A background install may have no rules or first-panel marker even
        // after the user opted into updates via the tray.
        let open_panel = want_open_panel || (first_run && !suppress_first_panel);
        if !open_panel && setup_pid.is_none() {
            app.update_on_wake();
        }

        APP.with(|cell| {
            *cell.borrow_mut() = Some(app);
        });

        watch_directory(dir.clone(), move || unsafe {
            let _ = PostMessageW(hwnd, WM_APP_RELOAD_FILES, 0, 0);
        });

        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let fg_hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                0,
                win_event_proc,
                0,
                0,
                flags,
            )
        };
        let desk_hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_DESKTOPSWITCH,
                EVENT_SYSTEM_DESKTOPSWITCH,
                0,
                win_event_proc,
                0,
                0,
                flags,
            )
        };

        // Do not open a panel that could keep the new files locked during rollback.
        if setup_pid.is_none_or(|pid| fg_hook != 0 && desk_hook != 0 && acknowledge_startup(pid)) {
            if open_panel && wake_or_launch_panel(true, background_panel || !want_open_panel) {
                let _ = File::create_new(dir.join("started"));
            }
            let mut msg = Msg::default();
            while unsafe { GetMessageW(&mut msg, 0, 0, 0) } > 0 {
                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }

        NOTIFY_HWND.store(0, Ordering::Release);
        unsafe {
            if fg_hook != 0 {
                UnhookWinEvent(fg_hook);
            }
            if desk_hook != 0 {
                UnhookWinEvent(desk_hook);
            }
        }
        APP.with(|cell| {
            if let Some(mut app) = cell.borrow_mut().take() {
                app.initiate_shutdown();
            }
        });
        unsafe {
            CloseHandle(mutex);
        }
        Ok(())
    }
}

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    resident::run()
}

#[cfg(not(windows))]
fn main() {}
