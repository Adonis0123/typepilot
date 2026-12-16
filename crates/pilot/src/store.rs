use crate::{CHROME, RULES, Rules, State, Target};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const MAX: u64 = 8 * 1024 * 1024;
pub fn directory() -> io::Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or_else(|| io::Error::other("HOME unavailable"))?;
    let path = PathBuf::from(home).join("Library/Application Support/TypePilot");
    fs::create_dir_all(&path)?;
    Ok(path)
}
fn valid(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= 512 && !id.chars().any(char::is_control)
}
fn target(t: &Target) -> bool {
    valid(&t.source) && (!cfg!(target_os = "macos") || t.mode.is_none())
}
pub trait Document: Serialize + DeserializeOwned + Default {
    fn valid(&self) -> bool;
}
impl Document for Rules {
    fn valid(&self) -> bool {
        (0.1..=60.).contains(&self.seconds)
            && self.fixed.as_ref().is_none_or(target)
            && self.apps.iter().all(|(id, r)| {
                valid(id)
                    && (id == CHROME || (r.address.is_none() && r.page.is_none()))
                    && [&r.target, &r.address, &r.page]
                        .into_iter()
                        .flatten()
                        .all(target)
            })
    }
}
impl Document for State {
    fn valid(&self) -> bool {
        self.remembered.iter().all(|(id, t)| valid(id) && target(t))
            && self.days.iter().all(|(day, apps)| {
                day.len() == 10
                    && day.bytes().enumerate().all(|(i, c)| {
                        if i == 4 || i == 7 {
                            c == b'-'
                        } else {
                            c.is_ascii_digit()
                        }
                    })
                    && apps
                        .iter()
                        .all(|(id, c)| valid(id) && c.corrections <= c.switches)
            })
    }
}
pub fn load<T: Document>(path: &Path) -> io::Result<T> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // Opening a FIFO on a UI event thread must not wait for a writer.
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    }
    let file = match options.open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(e) => return Err(e),
    };
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("expected a regular file"));
    }
    let mut data = Vec::new();
    file.take(MAX + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX {
        return Err(io::Error::other("file too large"));
    }
    let value: T = serde_json::from_slice(&data)?;
    if !value.valid() {
        return Err(io::Error::other("invalid fields"));
    }
    Ok(value)
}
pub fn lock(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("expected a regular lock file"));
    }
    file.try_lock()?;
    Ok(file)
}
pub fn save<T: Document>(path: &Path, value: &T) -> io::Result<()> {
    if !value.valid() {
        return Err(io::Error::other("invalid fields"));
    }
    let bytes = serde_json::to_vec_pretty(value)?;
    if bytes.len() as u64 > MAX {
        return Err(io::Error::other("file too large"));
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.open(&tmp)?;
    let result = (|| {
        f.write_all(&bytes)?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

/// Apply one edit to the latest version. A busy or damaged file stays untouched.
pub fn edit(dir: &Path, change: impl FnOnce(&mut Rules)) -> io::Result<Rules> {
    let _guard = lock(&dir.join("rules.lock"))?;
    let path = dir.join(RULES);
    let mut rules = load(&path)?;
    change(&mut rules);
    save(&path, &rules)?;
    Ok(rules)
}
