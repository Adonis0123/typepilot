use std::{
    env,
    fs::{self, File, OpenOptions},
    io,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

const FILE_SHARE_READ: u32 = 0x0000_0001;
const FILE_SHARE_WRITE: u32 = 0x0000_0002;
const FILE_SHARE_DELETE: u32 = 0x0000_0004;
const SHARE_ALL: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_SHARING_VIOLATION: i32 = 32;
const BACKOFF_MS: [u64; 6] = [5, 10, 20, 40, 80, 120];

fn is_sharing_conflict(err: &io::Error) -> bool {
    matches!(
        err.raw_os_error(),
        Some(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION)
    )
}

fn reject_irregular_path(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 || meta.is_dir() {
                return Err(io::Error::other("expected a regular non-reparse file"));
            }
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

fn ensure_regular_handle(file: &File, label: &'static str) -> io::Result<()> {
    let meta = file.metadata()?;
    if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 || !meta.is_file() {
        return Err(io::Error::other(label));
    }
    Ok(())
}

pub(super) fn directory() -> io::Result<PathBuf> {
    let base = env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .or_else(|| env::var_os("APPDATA").filter(|v| !v.is_empty()))
        .ok_or_else(|| io::Error::other("LOCALAPPDATA unavailable"))?;
    let path = PathBuf::from(base).join("TypePilot");
    fs::create_dir_all(&path)?;
    Ok(path)
}

pub(super) fn open_read(path: &Path) -> io::Result<File> {
    reject_irregular_path(path)?;
    let mut options = OpenOptions::new();
    options
        .read(true)
        .share_mode(SHARE_ALL)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    let mut attempt = 0;
    let file = loop {
        match options.open(path) {
            Ok(f) => break f,
            Err(e) if is_sharing_conflict(&e) && attempt < BACKOFF_MS.len() => {
                reject_irregular_path(path)?;
                thread::sleep(Duration::from_millis(BACKOFF_MS[attempt]));
                attempt += 1;
            }
            Err(e) => return Err(e),
        }
    };
    ensure_regular_handle(&file, "expected a regular file")?;
    Ok(file)
}

pub(super) fn open_lock(path: &Path) -> io::Result<File> {
    reject_irregular_path(path)?;
    let mut options = OpenOptions::new();
    options
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    let file = options.open(path)?;
    ensure_regular_handle(&file, "expected a regular lock file")?;
    file.try_lock()?;
    Ok(file)
}

pub(super) fn create_temp(path: &Path) -> io::Result<File> {
    reject_irregular_path(path)?;
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(SHARE_ALL)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    ensure_regular_handle(&file, "expected a regular temporary file")?;
    Ok(file)
}

pub(super) fn replace_atomic(tmp: &Path, dst: &Path) -> io::Result<()> {
    reject_irregular_path(dst)?;
    let mut attempt = 0;
    loop {
        match fs::rename(tmp, dst) {
            Ok(()) => return Ok(()),
            // Concurrent readers without FILE_SHARE_DELETE or Windows Defender's
            // WdFilter.sys briefly hold the target or staged file during close.
            Err(e) if is_sharing_conflict(&e) && attempt < BACKOFF_MS.len() => {
                reject_irregular_path(dst)?;
                thread::sleep(Duration::from_millis(BACKOFF_MS[attempt]));
                attempt += 1;
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn reparse_points_are_rejected_across_read_lock_temp_and_replace() {
        let dir = env::temp_dir().join(format!("pilot-win-reparse-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let target_dir = dir.join("outside");
        fs::create_dir_all(&target_dir).unwrap();
        let sentinel = target_dir.join("keep.txt");
        fs::write(&sentinel, b"untouched").unwrap();

        let junction = dir.join("reparse_entry");
        let status = Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&junction)
            .arg(&target_dir)
            .output()
            .unwrap();
        assert!(status.status.success());

        let staged = dir.join("staged.tmp");
        fs::write(&staged, b"{}").unwrap();

        for err in [
            open_read(&junction).unwrap_err(),
            open_lock(&junction).unwrap_err(),
            create_temp(&junction).unwrap_err(),
            replace_atomic(&staged, &junction).unwrap_err(),
        ] {
            assert_eq!(err.kind(), io::ErrorKind::Other);
        }

        let phantom = dir.join("phantom");
        let lock_junction = dir.join("core.lock");
        let lock_status = Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&lock_junction)
            .arg(&phantom)
            .output()
            .unwrap();
        assert!(lock_status.status.success());
        assert!(open_lock(&lock_junction).is_err());
        assert!(!phantom.exists());
        assert_eq!(fs::read(&sentinel).unwrap(), b"untouched");

        let _ = fs::remove_dir(&junction);
        let _ = fs::remove_dir(&lock_junction);
        fs::remove_dir_all(&dir).unwrap();
    }
}
