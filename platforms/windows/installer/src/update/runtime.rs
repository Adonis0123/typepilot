use super::{
    Action, dialog, due,
    http::Client,
    manifest::{MANIFEST, SETUP, Update, Version, invalid, latest},
};
use crate::{
    SetupOptions,
    files::{self, Batch},
    install::{self, APP_VERSION, Paths},
    registry,
};
use std::{
    env, fs,
    io::{self, Read},
    os::windows::fs::OpenOptionsExt,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const DEADLINE: Duration = Duration::from_secs(90);
const MARKER: &[u8] = b"TypePilot automatic updates v1\n";

pub(super) enum Download {
    Canceled,
    Empty,
    Current,
    Package(Update, Vec<u8>),
}

fn now() -> io::Result<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|t| t.as_secs())
        .map_err(io::Error::other)
}

fn read_small(path: &Path) -> io::Result<Option<String>> {
    if !files::regular_file(path)? {
        return Ok(None);
    }
    let mut text = String::new();
    fs::File::open(path)?.take(257).read_to_string(&mut text)?;
    if text.len() > 256 {
        return Err(invalid());
    }
    Ok(Some(text))
}

fn store(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut batch = Batch::default();
    batch.bytes(path, bytes)?;
    batch.apply()?;
    batch.commit();
    Ok(())
}

pub(crate) fn enabled(data: &Path) -> io::Result<bool> {
    let dir = data.join("updates");
    files::check_directory(data)?;
    files::check_directory(&dir)?;
    Ok(read_small(&dir.join("enabled"))?
        .as_deref()
        .map(str::as_bytes)
        == Some(MARKER))
}

fn download(current: Version) -> io::Result<Download> {
    let client = Client::open()?;
    let Some(candidate) = latest(&client.releases()?)? else {
        return Ok(Download::Empty);
    };
    if candidate <= current {
        return Ok(Download::Current);
    }
    let raw = client.asset(candidate, MANIFEST, 8192)?;
    let update = Update::verified(&raw, candidate, now()?)?;
    let bytes = client.asset(candidate, SETUP, update.size)?;
    update.check_payload(&bytes)?;
    Ok(Download::Package(update, bytes))
}

fn bounded_download(current: Version) -> io::Result<Download> {
    // DNS, proxy discovery and a slow trickle of data can exceed individual
    // WinHTTP timeouts. The worker has no side effects and dies with this process.
    let (tx, rx) = mpsc::channel();
    thread::Builder::new().spawn(move || {
        let _ = tx.send(download(current));
    })?;
    rx.recv_timeout(DEADLINE)
        .map_err(|_| io::ErrorKind::TimedOut)?
        .map_err(|e| {
            if e.kind() == io::ErrorKind::InvalidData {
                e
            } else {
                io::ErrorKind::NotConnected.into()
            }
        })
}

fn launch(dir: &Path, update: &Update, bytes: &[u8], automatic: bool) -> io::Result<()> {
    const FILE_SHARE_READ: u32 = 1;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    let exe = dir.join(SETUP);
    store(&exe, bytes)?;
    // Deny writes and deletion from the final hash check through CreateProcess.
    let file = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&exe)?;
    if !files::regular_file(&exe)?
        || file.metadata()?.len() != update.size as u64
        || now()? >= update.expires
    {
        return Err(invalid());
    }
    let mut disk = Vec::with_capacity(update.size);
    (&file)
        .take(update.size as u64 + 1)
        .read_to_end(&mut disk)?;
    update.check_payload(&disk)?;
    let flag = if automatic {
        "--apply-auto-update"
    } else {
        "--apply-update"
    };
    Command::new(&exe)
        .args([flag, APP_VERSION])
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

fn check(paths: &Paths, automatic: bool) -> io::Result<()> {
    let dir = paths.data.join("updates");
    files::check_directory(&paths.data)?;
    files::check_directory(&dir)?;
    if automatic && !enabled(&paths.data)? {
        return Ok(());
    }
    let _guard = files::lock(&dir).map_err(|e| {
        if e.raw_os_error() == Some(32) {
            io::Error::from(io::ErrorKind::AlreadyExists)
        } else {
            e
        }
    })?;
    let timestamp = dir.join("last-check");
    let time = now()?;
    if automatic {
        let last = read_small(&timestamp)?.and_then(|text| text.parse().ok());
        if !due(last, time) {
            return Ok(());
        }
        store(&timestamp, time.to_string().as_bytes())?;
    }
    let current = Version::parse(APP_VERSION).ok_or_else(invalid)?;
    let result = if automatic {
        bounded_download(current)?
    } else {
        dialog::progress(move || bounded_download(current))?
    };
    match result {
        Download::Canceled => {}
        Download::Empty if !automatic => dialog::notice(&format!(
            "当前版本 {current}。GitHub 暂无 Windows 社区预览版。"
        )),
        Download::Current if !automatic => {
            dialog::notice(&format!("已是最新的 Windows 社区预览版 {current}。"))
        }
        Download::Empty | Download::Current => {}
        Download::Package(update, bytes) => {
            let path = dir.join("verified");
            let checkpoint = update.checkpoint(read_small(&path)?.as_deref())?;
            store(&path, checkpoint.as_bytes())?;
            if automatic {
                if !enabled(&paths.data)? {
                    return Ok(());
                }
            } else if !dialog::ask(&format!(
                "安装 TypePilot {} 社区预览版？\n\n已验证更新签名。安装将重启 TypePilot，保留规则和登录启动选择。",
                update.version
            )) {
                return Ok(());
            }
            launch(&dir, &update, &bytes, automatic)?;
        }
    }
    Ok(())
}

fn execute(action: Action) -> io::Result<()> {
    if let Action::Install(upgrade) = action {
        let mut opts = SetupOptions::parse(SETUP, ["--silent", "--background"]);
        opts.upgrade = Some(upgrade);
        install::execute(&opts)?;
        if !upgrade.automatic {
            dialog::notice(&format!("TypePilot 已更新到 {APP_VERSION}。"));
        }
        return Ok(());
    }
    let paths = Paths::current()?;
    let dir = paths.dir();
    if !files::same_program(&env::current_exe()?, &dir.join("uninstall.exe"))
        || !registry::matches_install(paths.hive, &dir, APP_VERSION)?
    {
        return Err(io::ErrorKind::NotFound.into());
    }
    if let Action::SetEnabled(enable) = action {
        let folder = paths.data.join("updates");
        files::check_directory(&paths.data)?;
        files::check_directory(&folder)?;
        let path = folder.join("enabled");
        if enable {
            if !dialog::ask(
                "开启自动更新？\n\n启动或唤醒电脑时，每天最多检查一次 GitHub 更新。\n新版通过验签后会自动安装。TypePilot 将重启并保留设置。",
            ) {
                return Ok(());
            }
            store(&path, MARKER)?;
        } else if files::regular_file(&path)? {
            fs::remove_file(path)?;
        }
        return Ok(());
    }
    check(&paths, action == Action::Automatic)
}

pub(crate) fn run(action: Action) -> i32 {
    let silent = matches!(
        action,
        Action::Automatic
            | Action::Install(super::Upgrade {
                automatic: true,
                ..
            })
    );
    if let Err(e) = execute(action) {
        if !silent {
            dialog::failure(&e);
        }
        return 1;
    }
    0
}
