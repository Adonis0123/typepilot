//! Shared by the tray, settings panel and the installed updater.
use crate::{
    apps::spawn_sibling,
    ffi::{WAIT_OBJECT_0, WaitForSingleObject},
};
use std::{
    fs,
    io::{self, Read},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::Path,
    process::Child,
};

pub const MARKER: &[u8] = b"TypePilot automatic updates v1\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Check,
    Automatic,
    SetEnabled(bool),
}

impl Request {
    pub fn launch(self) -> Option<Child> {
        let flag = match self {
            Self::Check => "--check-updates",
            Self::Automatic => "--auto-update",
            Self::SetEnabled(true) => "--enable-updates",
            Self::SetEnabled(false) => "--disable-updates",
        };
        spawn_sibling("uninstall.exe", &[flag])
    }

    // The helper owns its confirmation dialogs. A timeout must not kill it or
    // cause the panel to wait for the dialog while closing for an upgrade.
    pub fn run_interactive(self) -> io::Result<()> {
        const WAIT_TIMEOUT: u32 = 258;
        let mut child = self.launch().ok_or(io::ErrorKind::NotFound)?;
        let wait = unsafe { WaitForSingleObject(child.as_raw_handle(), 180_000) };
        match wait {
            WAIT_OBJECT_0 if child.try_wait()?.is_some_and(|exit| exit.success()) => Ok(()),
            WAIT_TIMEOUT => Err(io::ErrorKind::TimedOut.into()),
            _ => Err(io::Error::other("更新未完成")),
        }
    }
}

pub fn configured() -> io::Result<bool> {
    enabled(&crate::paths::local_app_data()?.join("TypePilot"))
}

pub fn enabled(data: &Path) -> io::Result<bool> {
    const REPARSE: u32 = 0x400;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    let dir = data.join("updates");
    for folder in [data, &dir] {
        match fs::symlink_metadata(folder) {
            Ok(m) if m.is_dir() && m.file_attributes() & REPARSE == 0 => {}
            Ok(_) => return Err(io::ErrorKind::PermissionDenied.into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e),
        }
    }
    let file = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(OPEN_REPARSE_POINT)
        .open(dir.join("enabled"))
    {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    let meta = file.metadata()?;
    if !meta.is_file() || meta.file_attributes() & REPARSE != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut bytes = Vec::new();
    file.take(MARKER.len() as u64 + 1).read_to_end(&mut bytes)?;
    if bytes != MARKER {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_marker_enables_updates() {
        let dir = std::env::temp_dir().join(format!("TypePilotUpdateTest-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        assert!(!enabled(&dir).unwrap());
        let updates = dir.join("updates");
        fs::create_dir(&updates).unwrap();
        assert!(!enabled(&dir).unwrap());
        let flag = updates.join("enabled");
        for content in [
            b"".as_slice(),
            &MARKER[..MARKER.len() - 1],
            &[MARKER, b"x"].concat(),
        ] {
            fs::write(&flag, content).unwrap();
            assert!(enabled(&dir).is_err());
        }
        fs::write(&flag, MARKER).unwrap();
        assert!(enabled(&dir).unwrap());
        fs::remove_file(flag).unwrap();
        fs::remove_dir(updates).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
