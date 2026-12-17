#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix as os;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as os;

use crate::{RULES, Rules, State, supports_regions, valid_day, valid_id};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const MAX: u64 = 8 * 1024 * 1024;
const DEFAULT_ALLOW_MODES: bool = !cfg!(target_os = "macos");
static NEXT_TMP: AtomicU64 = AtomicU64::new(0);

pub fn directory() -> io::Result<PathBuf> {
    os::directory()
}

pub trait Document: Serialize + DeserializeOwned + Default {
    fn valid_with_modes(&self, allow_modes: bool) -> bool;
    fn valid(&self) -> bool {
        self.valid_with_modes(DEFAULT_ALLOW_MODES)
    }
}

impl Document for Rules {
    fn valid_with_modes(&self, allow_modes: bool) -> bool {
        (0.1..=60.).contains(&self.seconds)
            && self
                .fixed
                .as_ref()
                .is_none_or(|t| t.valid_for_platform(allow_modes))
            && self.apps.iter().all(|(id, r)| {
                valid_id(id)
                    && (supports_regions(id) || (r.address.is_none() && r.page.is_none()))
                    && [&r.target, &r.address, &r.page]
                        .into_iter()
                        .flatten()
                        .all(|t| t.valid_for_platform(allow_modes))
            })
    }
}

impl Document for State {
    fn valid_with_modes(&self, allow_modes: bool) -> bool {
        self.remembered
            .iter()
            .all(|(id, t)| valid_id(id) && t.valid_for_platform(allow_modes))
            && self.days.iter().all(|(day, apps)| {
                valid_day(day)
                    && apps
                        .iter()
                        .all(|(id, c)| valid_id(id) && c.corrections <= c.switches)
            })
    }
}

pub fn load<T: Document>(path: &Path) -> io::Result<T> {
    load_with_modes(path, DEFAULT_ALLOW_MODES)
}

pub fn load_with_modes<T: Document>(path: &Path, allow_modes: bool) -> io::Result<T> {
    let file = match os::open_read(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(e) => return Err(e),
    };
    let mut data = Vec::new();
    file.take(MAX + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX {
        return Err(io::Error::other("file too large"));
    }
    let value: T = serde_json::from_slice(&data)?;
    if !value.valid_with_modes(allow_modes) {
        return Err(io::Error::other("invalid fields"));
    }
    Ok(value)
}

pub fn lock(path: &Path) -> io::Result<File> {
    os::open_lock(path)
}

pub fn save<T: Document>(path: &Path, value: &T) -> io::Result<()> {
    save_with_modes(path, value, DEFAULT_ALLOW_MODES)
}

pub fn save_with_modes<T: Document>(path: &Path, value: &T, allow_modes: bool) -> io::Result<()> {
    if !value.valid_with_modes(allow_modes) {
        return Err(io::Error::other("invalid fields"));
    }
    let bytes = serde_json::to_vec_pretty(value)?;
    if bytes.len() as u64 > MAX {
        return Err(io::Error::other("file too large"));
    }
    let seq = NEXT_TMP.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("{}.{seq}.tmp", std::process::id()));
    let mut f = os::create_temp(&tmp)?;
    let write_result = (|| -> io::Result<()> {
        f.write_all(&bytes)?;
        f.sync_all()
    })();
    // Always release the temporary handle before renaming or unlinking so Windows
    // never rejects the replacement due to our own open handle.
    drop(f);
    let result = write_result.and_then(|()| os::replace_atomic(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Apply one edit to the latest version. A busy or damaged file stays untouched.
pub fn edit(dir: &Path, change: impl FnOnce(&mut Rules)) -> io::Result<Rules> {
    edit_with_modes(dir, DEFAULT_ALLOW_MODES, change)
}

pub fn edit_with_modes(
    dir: &Path,
    allow_modes: bool,
    change: impl FnOnce(&mut Rules),
) -> io::Result<Rules> {
    let _guard = lock(&dir.join("rules.lock"))?;
    let path = dir.join(RULES);
    let mut rules = load_with_modes(&path, allow_modes)?;
    change(&mut rules);
    save_with_modes(&path, &rules, allow_modes)?;
    Ok(rules)
}
