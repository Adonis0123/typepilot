//! Change only TypePilot-owned values. Keep the original type and bytes so
//! failure halfway through registration can restore the user's exact settings.
use crate::{ffi::*, install::APP_VERSION, to_wide_null};
use std::{io, path::Path, ptr};

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\TypePilot";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_ID: &str = r"Software\Classes\AppUserModelId\app.typepilot.panel";
const NOT_FOUND: i32 = 2;

fn check(status: i32) -> io::Result<()> {
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status))
    }
}

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

impl Key {
    fn open(root: HKEY, path: &str, write: bool) -> io::Result<Option<Self>> {
        let mut key = 0;
        let access = KEY_READ | if write { KEY_WRITE } else { 0 };
        let status =
            unsafe { RegOpenKeyExW(root, to_wide_null(path).as_ptr(), 0, access, &mut key) };
        if status == NOT_FOUND {
            return Ok(None);
        }
        check(status)?;
        Ok(Some(Self(key)))
    }

    fn create(root: HKEY, path: &str) -> io::Result<(Self, bool)> {
        let mut key = 0;
        let mut disposition = 0;
        check(unsafe {
            RegCreateKeyExW(
                root,
                to_wide_null(path).as_ptr(),
                0,
                ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_READ | KEY_WRITE,
                ptr::null(),
                &mut key,
                &mut disposition,
            )
        })?;
        Ok((Self(key), disposition == 1))
    }

    fn read(&self, name: &str) -> io::Result<Option<Value>> {
        let name = to_wide_null(name);
        let (mut kind, mut len) = (0, 0);
        let status = unsafe {
            RegQueryValueExW(
                self.0,
                name.as_ptr(),
                ptr::null_mut(),
                &mut kind,
                ptr::null_mut(),
                &mut len,
            )
        };
        if status == NOT_FOUND {
            return Ok(None);
        }
        check(status)?;
        if len > 65536 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut bytes = vec![0; len as usize];
        check(unsafe {
            RegQueryValueExW(
                self.0,
                name.as_ptr(),
                ptr::null_mut(),
                &mut kind,
                bytes.as_mut_ptr(),
                &mut len,
            )
        })?;
        bytes.truncate(len as usize);
        Ok(Some(Value { kind, bytes }))
    }

    fn set(&self, name: &str, value: Option<&Value>) -> io::Result<()> {
        let name = to_wide_null(name);
        match value {
            Some(v) => check(unsafe {
                RegSetValueExW(
                    self.0,
                    name.as_ptr(),
                    0,
                    v.kind,
                    v.bytes.as_ptr(),
                    v.bytes.len() as u32,
                )
            }),
            None => match unsafe { RegDeleteValueW(self.0, name.as_ptr()) } {
                NOT_FOUND => Ok(()),
                s => check(s),
            },
        }
    }
}

#[derive(PartialEq)]
struct Value {
    kind: u32,
    bytes: Vec<u8>,
}

impl Value {
    fn string(text: &str) -> Self {
        Self {
            kind: REG_SZ,
            bytes: to_wide_null(text)
                .into_iter()
                .flat_map(u16::to_le_bytes)
                .collect(),
        }
    }

    fn number(num: u32) -> Self {
        Self {
            kind: REG_DWORD,
            bytes: num.to_le_bytes().to_vec(),
        }
    }
}

pub fn matches_install(root: HKEY, dir: &Path, version: &str) -> io::Result<bool> {
    let Some(key) = Key::open(root, UNINSTALL, false)? else {
        return Ok(false);
    };
    Ok(key.read("DisplayVersion")? == Some(Value::string(version))
        && key.read("InstallLocation")? == Some(Value::string(&dir.to_string_lossy())))
}

pub fn autostart(root: HKEY) -> io::Result<bool> {
    match Key::open(root, RUN, false)? {
        Some(key) => Ok(key.read("TypePilot")?.is_some()),
        None => Ok(false),
    }
}

struct Edit {
    path: &'static str,
    name: &'static str,
    old: Option<Value>,
    created: bool,
}

fn remove_empty(root: HKEY, path: &str) -> io::Result<()> {
    let Some(key) = Key::open(root, path, false)? else {
        return Ok(());
    };
    let (mut children, mut values) = (0, 0);
    check(unsafe {
        RegQueryInfoKeyW(
            key.0,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut children,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut values,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
        )
    })?;
    if children == 0 && values == 0 {
        check(unsafe { RegDeleteKeyW(root, to_wide_null(path).as_ptr()) })?;
    }
    Ok(())
}

pub struct Registration {
    root: HKEY,
    edits: Vec<Edit>,
}

impl Registration {
    pub fn new(root: HKEY) -> Self {
        Self {
            root,
            edits: Vec::new(),
        }
    }

    fn edit(
        &mut self,
        path: &'static str,
        name: &'static str,
        value: Option<Value>,
    ) -> io::Result<()> {
        let (key, created) = if value.is_some() {
            Key::create(self.root, path)?
        } else {
            let Some(key) = Key::open(self.root, path, true)? else {
                return Ok(());
            };
            (key, false)
        };
        let old = key.read(name)?;
        if old != value {
            self.edits.push(Edit {
                path,
                name,
                old,
                created,
            });
            key.set(name, value.as_ref())?;
        }
        Ok(())
    }

    pub fn install(&mut self, dir: &Path, size_kb: u32, autostart: Option<bool>) -> io::Result<()> {
        let icon = dir.join("TypePilot.ico");
        let uninstall = format!("\"{}\" --uninstall", dir.join("uninstall.exe").display());
        for (name, value) in [
            ("DisplayName", Value::string("TypePilot")),
            ("DisplayVersion", Value::string(APP_VERSION)),
            ("Publisher", Value::string("TypePilot")),
            (
                "DisplayIcon",
                Value::string(&format!("{},0", icon.display())),
            ),
            ("InstallLocation", Value::string(&dir.to_string_lossy())),
            ("UninstallString", Value::string(&uninstall)),
            (
                "QuietUninstallString",
                Value::string(&format!("{uninstall} --silent")),
            ),
            ("NoModify", Value::number(1)),
            ("NoRepair", Value::number(1)),
            ("EstimatedSize", Value::number(size_kb)),
        ] {
            self.edit(UNINSTALL, name, Some(value))?;
        }
        self.edit(APP_ID, "DisplayName", Some(Value::string("TypePilot")))?;
        self.edit(
            APP_ID,
            "IconUri",
            Some(Value::string(&icon.to_string_lossy())),
        )?;
        if let Some(on) = autostart {
            let command = format!(
                "\"{}\" --no-first-panel",
                dir.join("typepilot.exe").display()
            );
            self.edit(RUN, "TypePilot", on.then(|| Value::string(&command)))?;
        }
        Ok(())
    }

    pub fn uninstall(&mut self) -> io::Result<()> {
        self.edit(RUN, "TypePilot", None)?;
        for name in ["DisplayName", "IconUri"] {
            self.edit(APP_ID, name, None)?;
        }
        for name in [
            "DisplayName",
            "DisplayVersion",
            "Publisher",
            "DisplayIcon",
            "InstallLocation",
            "UninstallString",
            "QuietUninstallString",
            "NoModify",
            "NoRepair",
            "EstimatedSize",
        ] {
            self.edit(UNINSTALL, name, None)?;
        }
        remove_empty(self.root, APP_ID)?;
        remove_empty(self.root, UNINSTALL)
    }

    pub fn rollback(&mut self) -> io::Result<()> {
        let mut error = None;
        while let Some(edit) = self.edits.pop() {
            let restore = || {
                let (key, _) = Key::create(self.root, edit.path)?;
                key.set(edit.name, edit.old.as_ref())?;
                drop(key);
                if edit.created {
                    remove_empty(self.root, edit.path)?;
                }
                Ok(())
            };
            if let Err(e) = restore() {
                error = Some(e);
            }
        }
        error.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserving_and_rolling_back_autostart_touches_only_the_test_hive() {
        let sub = format!("Software\\TypePilotSetupTest-{}", std::process::id());
        let (root, created) = Key::create(HKEY_CURRENT_USER, &sub).unwrap();
        assert!(created);
        let mut reg = Registration::new(root.0);
        let dir = Path::new(r"C:\Test\Apps\TypePilot");
        reg.install(dir, 100, Some(true)).unwrap();
        assert!(autostart(root.0).unwrap());
        let mut patch = Registration::new(root.0);
        patch.install(dir, 150, None).unwrap();
        assert!(autostart(root.0).unwrap());
        patch.install(dir, 150, Some(false)).unwrap();
        assert!(!autostart(root.0).unwrap());
        patch.rollback().unwrap();
        assert!(autostart(root.0).unwrap());
        let key = Key::open(root.0, UNINSTALL, false).unwrap().unwrap();
        assert!(key.read("EstimatedSize").unwrap() == Some(Value::number(100)));
        drop(key);
        reg.uninstall().unwrap();
        assert!(Key::open(root.0, UNINSTALL, false).unwrap().is_none());
        assert!(!autostart(root.0).unwrap());
        drop(root);
        check(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, to_wide_null(&sub).as_ptr()) }).unwrap();
    }
}
