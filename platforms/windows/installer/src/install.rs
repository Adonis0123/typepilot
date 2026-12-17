use crate::{
    Choices, Launch, SetupOptions,
    ffi::*,
    files::{self, Batch},
    processes,
    registry::{self, Registration},
    shell, update,
};
use std::{
    env, fs, io,
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    ptr,
};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const CORE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload_core.zlib"));
const PANEL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload_panel.zlib"));
const ICON: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload_icon.ico"));
const NOTICES: &[u8] = include_bytes!("../../assets/ThirdPartyNotices.txt");
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub(crate) struct Paths {
    programs: PathBuf,
    pub(crate) data: PathBuf,
    start: PathBuf,
    desktop: PathBuf,
    pub(crate) hive: HKEY,
}

impl Paths {
    pub(crate) fn current() -> io::Result<Self> {
        let folder = |id: &Guid| {
            shell::known_folder_path(id)
                .ok_or_else(|| io::Error::other("无法读取 Windows 用户目录。请登录后重试。"))
        };
        let local = folder(&FOLDERID_LOCAL_APP_DATA)?;
        Ok(Self {
            programs: local.join("Programs"),
            data: local.join("TypePilot"),
            start: folder(&FOLDERID_PROGRAMS)?.join("TypePilot.lnk"),
            desktop: folder(&FOLDERID_DESKTOP)?.join("TypePilot.lnk"),
            hive: HKEY_CURRENT_USER,
        })
    }

    pub(crate) fn dir(&self) -> PathBuf {
        self.programs.join("TypePilot")
    }

    fn previous(&self) -> io::Result<Option<Choices>> {
        let dir = self.dir();
        files::check_directory(&dir)?;
        let installed = files::regular_file(&dir.join("typepilot.exe"))?
            || files::regular_file(&dir.join("uninstall.exe"))?
            || files::regular_file(&dir.join("typepilot-panel.exe"))?;
        if !installed {
            return Ok(None);
        }
        Ok(Some(Choices {
            desktop: files::regular_file(&self.desktop)?,
            autostart: registry::autostart(self.hive)?,
        }))
    }
}

pub fn current_install() -> io::Result<Option<Choices>> {
    Paths::current()?.previous()
}

fn unpack(data: &[u8]) -> io::Result<Vec<u8>> {
    let bytes = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, 128 * 1024 * 1024)
        .map_err(|_| io::Error::other("安装包无法解压。请重新获取完整的安装包。"))?;
    if bytes.len() <= 4096 || !bytes.starts_with(b"MZ") {
        return Err(io::Error::other("安装包不完整。请重新获取安装包。"));
    }
    Ok(bytes)
}

fn stage_programs(files: &mut Batch, dir: &Path) -> io::Result<u32> {
    let mut size = (ICON.len() + NOTICES.len()) as u64;
    for (name, data) in [("typepilot.exe", CORE), ("typepilot-panel.exe", PANEL)] {
        let bytes = unpack(data)?;
        files.executable(&dir.join(name), &bytes)?;
        size += bytes.len() as u64;
    }
    files.bytes(&dir.join("TypePilot.ico"), ICON)?;
    files.bytes(&dir.join("ThirdPartyNotices.txt"), NOTICES)?;
    let exe = env::current_exe()?;
    let len = fs::metadata(&exe)?.len();
    files.stage(&dir.join("uninstall.exe"), |tmp| {
        if fs::copy(&exe, tmp)? != len {
            return Err(io::Error::other("卸载程序复制不完整。请重新安装。"));
        }
        Ok(())
    })?;
    Ok((size + len).div_ceil(1024) as u32)
}

fn shortcut(batch: &mut Batch, path: &Path, dir: &Path, create: bool) -> io::Result<()> {
    if files::regular_file(path)? && !shell::points_to(path, &dir.join("typepilot.exe"))? {
        return if create {
            Err(io::Error::other(format!(
                "已有同名快捷方式。请先重命名 {} 再重试。",
                path.display()
            )))
        } else {
            Ok(())
        };
    }
    if create {
        batch.stage(path, |tmp| shell::create_shortcut(tmp, dir))
    } else {
        batch.remove(path)
    }
}

fn launch(dir: &Path, background: bool, restoring: bool) -> io::Result<()> {
    let mut cmd = Command::new(dir.join("typepilot.exe"));
    let ready = if restoring {
        // Older releases did not support a startup acknowledgement.
        None
    } else {
        let pid = std::process::id();
        let name = crate::to_wide_null(&format!(r"Local\TypePilotSetupReady-{pid}"));
        let raw = unsafe { CreateEventW(ptr::null_mut(), 0, 0, name.as_ptr()) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let already_exists = io::Error::last_os_error().raw_os_error() == Some(183);
        let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
        if already_exists {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        cmd.arg(format!("--setup-ready={pid}"));
        Some(handle)
    };
    let mut child = cmd
        .arg(if background {
            "--no-first-panel"
        } else {
            "--open-panel"
        })
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    wait_for_startup(&mut child, ready.as_ref(), 4000)
}

fn wait_for_startup(
    child: &mut Child,
    ready: Option<&OwnedHandle>,
    timeout: u32,
) -> io::Result<()> {
    // WaitForInputIdle can succeed even if the new executable exits before
    // creating the hidden window. Process exit takes priority over readiness.
    let started = match ready {
        Some(event) => {
            let handles = [child.as_raw_handle(), event.as_raw_handle()];
            unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, timeout) == 1 }
        }
        None => unsafe { WaitForInputIdle(child.as_raw_handle(), timeout) == 0 },
    };
    if child.try_wait()?.is_some() {
        return Err(io::Error::other(
            "常驻程序已退出。请先退出其他版本的 TypePilot。",
        ));
    }
    if !started {
        if ready.is_some() {
            // An unready child may have no window to close. Release its image
            // before rollback, using only our own handle, never a restored copy.
            child.kill()?;
            if unsafe { WaitForSingleObject(child.as_raw_handle(), 2000) } != 0 {
                return Err(io::Error::other("新版仍在退出。请稍后重试。"));
            }
        }
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "启动超时。请稍后重试。",
        ));
    }
    Ok(())
}

// Windows can hold a running image open until after the last window closes.
// Wait for this PID and delete only its private backup, never a later reinstall.
fn clean_running_image(path: &Path) -> io::Result<()> {
    let root = env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
    Command::new(PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile","-NonInteractive","-Command",
            r#"Wait-Process -Id ([int]$env:TP_SETUP_PID) -Timeout 20 -ErrorAction SilentlyContinue
            $dir = [IO.Path]::GetDirectoryName($env:TP_SETUP_BACKUP)
            [IO.File]::Delete($env:TP_SETUP_BACKUP)
            [IO.Directory]::Delete($dir)
            $app = [IO.Path]::GetDirectoryName($dir)
            if ([IO.Directory]::Exists($app) -and [IO.Directory]::GetFileSystemEntries($app).Count -eq 0) { [IO.Directory]::Delete($app) }"#])
        .env("TP_SETUP_BACKUP",path)
        .env("TP_SETUP_PID",std::process::id().to_string())
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn().map(|_|())
}

fn apply(paths: &Paths, opts: &SetupOptions) -> io::Result<()> {
    let _lock = files::lock(&paths.programs).map_err(|e| {
        if e.raw_os_error() == Some(32) {
            io::Error::other("另一个安装或卸载任务正在运行。请等它结束后重试。")
        } else {
            e
        }
    })?;
    let dir = paths.dir();
    files::check_directory(&dir)?;
    let automatic = opts.upgrade.is_some_and(|u| u.automatic);
    if let Some(upgrade) = opts.upgrade {
        // The user may have removed or replaced TypePilot while we downloaded it.
        let current = update::Version::parse(APP_VERSION).ok_or(io::ErrorKind::InvalidData)?;
        if upgrade.from >= current
            || !registry::matches_install(paths.hive, &dir, &upgrade.from.to_string())?
            || !files::regular_file(&dir.join("typepilot.exe"))?
            || !files::regular_file(&dir.join("uninstall.exe"))?
            || (automatic && !update::enabled(&paths.data)?)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    let mut batch = Batch::default();
    let mut reg = Registration::new(paths.hive);
    let size = if opts.uninstall {
        for name in [
            "typepilot.exe",
            "typepilot-panel.exe",
            "TypePilot.ico",
            "ThirdPartyNotices.txt",
            "uninstall.exe",
        ] {
            batch.remove(&dir.join(name))?;
        }
        0
    } else {
        stage_programs(&mut batch, &dir)?
    };
    let choices = opts.resolve(paths.previous()?);
    shortcut(&mut batch, &paths.start, &dir, !opts.uninstall)?;
    shortcut(
        &mut batch,
        &paths.desktop,
        &dir,
        !opts.uninstall && choices.desktop,
    )?;

    let was_running = processes::stop(&dir, automatic)?;
    let result = (|| {
        // The old core may have written its final snapshot while exiting.
        if opts.uninstall && opts.remove_user_data {
            files::check_directory(&paths.data)?;
            for name in [
                "rules.json",
                "state.json",
                "started",
                "rules.lock",
                "core.lock",
            ] {
                batch.remove(&paths.data.join(name))?;
            }
            let updates = paths.data.join("updates");
            files::check_directory(&updates)?;
            for name in [
                "enabled",
                "verified",
                "last-check",
                "TypePilot-win-Setup.exe",
            ] {
                batch.remove(&updates.join(name))?;
            }
        }
        batch.apply()?;
        if opts.uninstall {
            reg.uninstall()?;
            let exe = env::current_exe()?;
            let uninstaller = dir.join("uninstall.exe");
            if files::same_program(&exe, &uninstaller)
                && let Some(backup) = batch.backup(&uninstaller)
            {
                clean_running_image(&backup)?;
            }
        } else {
            reg.install(&dir, size, opts.autostart)?;
            if opts.launch != Launch::None {
                launch(&dir, opts.launch == Launch::Background, false)?;
            }
        }
        Ok::<_, io::Error>(())
    })();
    if let Err(reason) = result {
        let registry_result = reg.rollback();
        let file_result = batch.rollback();
        if let Err(e) = file_result.and(registry_result) {
            return Err(io::Error::other(format!("{reason}\n还原未完成。{e}")));
        }
        if was_running && let Err(e) = launch(&dir, true, true) {
            return Err(io::Error::other(format!(
                "{reason}\n旧版已还原，请手动启动 TypePilot。{e}"
            )));
        }
        return Err(reason);
    }
    batch.commit();
    if opts.uninstall {
        let _ = fs::remove_dir(&dir);
        if opts.remove_user_data {
            let _ = fs::remove_dir(paths.data.join("updates"));
            let _ = fs::remove_dir(&paths.data);
        }
    }
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, ptr::null(), ptr::null());
    }
    Ok(())
}

pub fn execute(opts: &SetupOptions) -> io::Result<()> {
    let paths = Paths::current()?;
    let hr = unsafe { CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED) };
    if hr < 0 {
        return Err(io::Error::other("Windows 快捷方式服务不可用。请重试。"));
    }
    let result = apply(&paths, opts);
    unsafe {
        CoUninitialize();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_timeout_releases_the_unready_child_before_rollback() {
        const STALL: &str = "TYPEPILOT_TEST_STALLED_CHILD";
        if env::var_os(STALL).is_some() {
            std::thread::sleep(std::time::Duration::from_secs(10));
            return;
        }
        let raw = unsafe { CreateEventW(ptr::null_mut(), 0, 0, ptr::null()) };
        assert!(!raw.is_null());
        let event = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut child = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "install::tests::startup_timeout_releases_the_unready_child_before_rollback",
            ])
            .env(STALL, "1")
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let err = wait_for_startup(&mut child, Some(&event), 250).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        assert!(child.try_wait().unwrap().is_some());
    }

    #[test]
    fn rejects_truncated_compressed_data_and_non_executables() {
        let mut exe = vec![0; 8192];
        exe[..2].copy_from_slice(b"MZ");
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(&exe, 6);
        assert_eq!(unpack(&packed).unwrap(), exe);
        assert!(unpack(&packed[..packed.len() / 2]).is_err());
        assert!(unpack(&miniz_oxide::deflate::compress_to_vec_zlib(&[1; 8192], 6)).is_err());
    }
}
