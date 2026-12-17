//! A batch owns only its own staged files and backups. Nothing installed is
//! touched until all payloads and shortcuts are ready on their destination volumes.
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

#[cfg(windows)]
pub fn lock(programs: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    fs::create_dir_all(programs)?;
    fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(programs.join(".typepilot-setup.lock"))
}

// Shell links can expand a short (8.3) profile path even if the installer
// was launched using the short spelling. The program may be missing on repair.
#[cfg(windows)]
pub fn same_program(a: &Path, b: &Path) -> bool {
    if a.as_os_str().eq_ignore_ascii_case(b.as_os_str()) {
        return true;
    }
    let (Some(an), Some(bn), Some(ap), Some(bp)) =
        (a.file_name(), b.file_name(), a.parent(), b.parent())
    else {
        return false;
    };
    if !an.eq_ignore_ascii_case(bn)
        || !a.is_absolute()
        || !b.is_absolute()
        || a.components().next() != b.components().next()
    {
        return false;
    }
    match (ap.canonicalize(), bp.canonicalize()) {
        (Ok(x), Ok(y)) => x.as_os_str().eq_ignore_ascii_case(y.as_os_str()),
        _ => false,
    }
}

pub fn regular_file(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && !reparse(&meta) => Ok(true),
        Ok(_) => Err(io::Error::other(format!(
            "无法替换非普通文件 {}",
            path.display()
        ))),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err),
    }
}

fn reparse(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

#[cfg(windows)]
pub fn check_directory(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !reparse(&meta) => Ok(()),
        Ok(_) => Err(io::Error::other(format!(
            "无法使用目录链接 {}",
            path.display()
        ))),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

struct Change {
    target: PathBuf,
    dir: PathBuf,
    staged: Option<PathBuf>,
    saved: bool,
    replaced: bool,
}

impl Change {
    fn new(target: &Path) -> io::Result<Self> {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let parent = target.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(parent)?;
        regular_file(target)?;
        let dir = loop {
            let n = ID.fetch_add(1, Ordering::Relaxed);
            let dir = parent.join(format!(".tp-{}-{n}", std::process::id()));
            match fs::create_dir(&dir) {
                Ok(()) => break dir,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        };
        Ok(Self {
            target: target.to_owned(),
            dir,
            staged: None,
            saved: false,
            replaced: false,
        })
    }

    fn apply(&mut self) -> io::Result<()> {
        if regular_file(&self.target)? {
            let backup = self.dir.join("original");
            if self.staged.is_some() {
                // Keep the live name intact until the atomic replace, even on a
                // redirected desktop that might not support NTFS hard links.
                if fs::hard_link(&self.target, &backup).is_err() {
                    let mut src = File::open(&self.target)?;
                    let mut dst = File::create_new(&backup)?;
                    io::copy(&mut src, &mut dst)?;
                    dst.sync_all()?;
                }
            } else {
                rename(&self.target, &backup)?;
            }
            self.saved = true;
        }
        if let Some(staged) = &self.staged {
            regular_file(staged)?
                .then_some(())
                .ok_or(io::ErrorKind::NotFound)?;
            rename(staged, &self.target)?;
        }
        self.replaced = true;
        Ok(())
    }

    fn undo(&mut self) -> io::Result<()> {
        if self.replaced {
            if self.saved {
                rename(&self.dir.join("original"), &self.target)?;
            } else if self.staged.is_some() {
                fs::remove_file(&self.target)?;
            }
            self.replaced = false;
        }
        Ok(())
    }
}

fn rename(from: &Path, to: &Path) -> io::Result<()> {
    // A concurrent scanner may temporarily omit FILE_SHARE_DELETE.
    #[cfg(windows)]
    for ms in [10, 30, 80, 160] {
        match fs::rename(from, to) {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) => {
                std::thread::sleep(std::time::Duration::from_millis(ms));
            }
            other => return other,
        }
    }
    fs::rename(from, to)
}

#[derive(Default)]
pub struct Batch {
    changes: Vec<Change>,
    committed: bool,
}

impl Batch {
    pub fn stage(
        &mut self,
        target: &Path,
        write: impl FnOnce(&Path) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut change = Change::new(target)?;
        let tmp = change
            .dir
            .join(target.file_name().ok_or(io::ErrorKind::InvalidInput)?);
        change.staged = Some(tmp.clone());
        self.changes.push(change);
        write(&tmp)?;
        if !regular_file(&tmp)? {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(())
    }

    pub fn bytes(&mut self, target: &Path, bytes: &[u8]) -> io::Result<()> {
        self.stage(target, |path| write_new(path, bytes))
    }

    #[cfg(windows)]
    pub fn executable(&mut self, target: &Path, bytes: &[u8]) -> io::Result<()> {
        use windows_sys::Win32::{
            Storage::FileSystem::GetBinaryTypeW, System::WindowsProgramming::SCS_64BIT_BINARY,
        };
        self.stage(target, |path| {
            write_new(path, bytes)?;
            let mut kind = 0;
            // A DOS header alone can trigger a blocking system dialog during
            // CreateProcess. Ask the loader before the old resident exits.
            if unsafe { GetBinaryTypeW(crate::path_to_wide_null(path).as_ptr(), &mut kind) } == 0
                || kind != SCS_64BIT_BINARY
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            Ok(())
        })
    }

    pub fn remove(&mut self, target: &Path) -> io::Result<()> {
        if regular_file(target)? {
            self.changes.push(Change::new(target)?);
        }
        Ok(())
    }

    pub fn apply(&mut self) -> io::Result<()> {
        for change in &mut self.changes {
            if let Err(e) = change.apply() {
                return Err(io::Error::other(format!(
                    "无法更新 {}。请关闭占用该文件的程序后重试。\n{e}",
                    change.target.display()
                )));
            }
        }
        Ok(())
    }

    pub fn rollback(&mut self) -> io::Result<()> {
        let mut failure = None;
        for change in self.changes.iter_mut().rev() {
            if let Err(e) = change.undo() {
                failure = Some(io::Error::other(format!(
                    "未能还原 {}。请保留备份目录 {}。\n{e}",
                    change.target.display(),
                    change.dir.display()
                )));
            }
        }
        failure.map_or(Ok(()), Err)
    }

    #[cfg(windows)]
    pub fn backup(&self, target: &Path) -> Option<PathBuf> {
        self.changes
            .iter()
            .find(|v| v.target == target && v.saved)
            .map(|v| v.dir.join("original"))
    }

    pub fn commit(mut self) {
        self.committed = true;
    }
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

impl Drop for Batch {
    fn drop(&mut self) {
        if !self.committed {
            let _ = self.rollback();
        }
        for change in &self.changes {
            if let Some(staged) = &change.staged {
                let _ = fs::remove_file(staged);
            }
            // Never discard the only backup if restoration itself failed.
            if self.committed || !change.replaced {
                let _ = fs::remove_file(change.dir.join("original"));
            }
            let _ = fs::remove_dir(&change.dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tp-{}-{name}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        dir
    }

    #[cfg(windows)]
    #[test]
    fn invalid_executable_never_replaces_the_installed_program() {
        let dir = fixture("binary");
        let exe = dir.join("typepilot.exe");
        let mut invalid = vec![0; 8192];
        invalid[..2].copy_from_slice(b"MZ");
        fs::write(&exe, b"installed").unwrap();
        assert!(Batch::default().executable(&exe, &invalid).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"installed");
        fs::remove_file(exe).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn failed_second_replace_restores_the_first_and_cleans_staging() {
        let dir = fixture("rollback");
        let core = dir.join("typepilot.exe");
        let panel = dir.join("typepilot-panel.exe");
        fs::write(&core, b"old").unwrap();
        fs::write(&panel, b"old panel").unwrap();
        {
            let mut files = Batch::default();
            files.bytes(&core, b"new").unwrap();
            files.bytes(&panel, b"new panel").unwrap();
            assert_eq!(fs::read(&core).unwrap(), b"old");
            fs::remove_file(files.changes[1].staged.as_ref().unwrap()).unwrap();
            assert!(files.apply().is_err());
            assert_eq!(fs::read(&core).unwrap(), b"new");
            files.rollback().unwrap();
        }
        assert_eq!(fs::read(&core).unwrap(), b"old");
        assert_eq!(fs::read(&panel).unwrap(), b"old panel");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn late_failure_undoes_additions_and_removals_but_commit_keeps_them() {
        let dir = fixture("links");
        let start = dir.join("Start.lnk");
        let desktop = dir.join("Desktop.lnk");
        fs::write(&desktop, b"desktop").unwrap();
        for commit in [false, true] {
            let mut files = Batch::default();
            files.bytes(&start, b"new").unwrap();
            files.remove(&desktop).unwrap();
            files.apply().unwrap();
            if commit {
                files.commit()
            } else {
                drop(files)
            }
            assert_eq!(start.exists(), commit);
            assert_eq!(desktop.exists(), !commit);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn refusing_a_directory_never_touches_its_contents() {
        let dir = fixture("directory");
        let file = dir.join("other");
        fs::write(&file, b"other").unwrap();
        let mut files = Batch::default();
        assert!(files.bytes(&dir, b"new").is_err());
        assert!(files.remove(&dir).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"other");
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn simultaneous_installs_cannot_share_a_lock() {
        let dir = fixture("concurrent");
        let first = lock(&dir).unwrap();
        assert!(lock(&dir).is_err());
        drop(first);
        drop(lock(&dir).unwrap());
        fs::remove_dir(dir).unwrap();
    }
}
