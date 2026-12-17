//! Change only TypePilot-owned values. Keep the original type and bytes so
//! failure halfway through registration can restore the user's exact settings.
use crate::ffi::*;
use std::{
    env, io,
    path::{Path, PathBuf},
    ptr,
};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\TypePilot";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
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

fn command(dir: &Path) -> Value {
    Value::string(&format!(
        "\"{}\" --no-first-panel",
        dir.join("typepilot.exe").display()
    ))
}

fn run_value(root: HKEY) -> io::Result<Option<Value>> {
    match Key::open(root, RUN, false)? {
        Some(key) => key.read("TypePilot"),
        None => Ok(None),
    }
}

// Setup preserves the registered preference even when Windows has disabled it.
pub fn autostart(root: HKEY, dir: &Path) -> io::Result<bool> {
    Ok(run_value(root)? == Some(command(dir)))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Startup {
    Off,
    On,
    Blocked,
    Conflict,
    Unknown,
}

fn startup(root: HKEY, dir: &Path) -> io::Result<Startup> {
    let Some(value) = run_value(root)? else {
        return Ok(Startup::Off);
    };
    if value != command(dir) {
        return Ok(Startup::Conflict);
    }
    // StartupApproved is maintained by Windows. Only interpret known states.
    if let Some(key) = Key::open(root, APPROVED, false)?
        && let Some(v) = key.read("TypePilot")?
    {
        return Ok(match (v.kind, v.bytes.as_slice()) {
            (REG_BINARY, [2 | 6, 0, 0, 0, ..]) if v.bytes.len() == 12 => Startup::On,
            (REG_BINARY, [3 | 7, 0, 0, 0, ..]) if v.bytes.len() == 12 => Startup::Blocked,
            _ => Startup::Unknown,
        });
    }
    Ok(Startup::On)
}

pub struct Installation(PathBuf);

impl Installation {
    pub fn current() -> io::Result<Self> {
        // A shortcut may launch the panel through a short (8.3) path. Compare
        // the actual directories, then use setup's spelling for the Run value.
        let dir = crate::paths::local_app_data()?
            .join("Programs")
            .join("TypePilot");
        let mut current = env::current_exe()?;
        current.pop();
        if !dir.join("typepilot.exe").is_file()
            || current.canonicalize()? != dir.canonicalize()?
            || !matches_install(HKEY_CURRENT_USER, &dir, APP_VERSION)?
        {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(Self(dir))
    }

    pub fn startup(&self) -> io::Result<Startup> {
        startup(HKEY_CURRENT_USER, &self.0)
    }

    pub fn set_startup(&self, on: bool) -> io::Result<()> {
        if !matches!(self.startup()?, Startup::Off | Startup::On) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Registration::new(HKEY_CURRENT_USER).set_startup(&self.0, on)
    }

    pub fn updater_available(&self) -> bool {
        self.0.join("uninstall.exe").is_file()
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
        self.edit_owned(path, name, value, None)
    }

    fn edit_owned(
        &mut self,
        path: &'static str,
        name: &'static str,
        value: Option<Value>,
        expected: Option<&Value>,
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
        if let (Some(previous), Some(expected)) = (&old, expected)
            && previous != expected
        {
            return Err(io::Error::other("登录启动项已被其他程序占用。"));
        }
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

    fn set_startup(&mut self, dir: &Path, on: bool) -> io::Result<()> {
        let expected = command(dir);
        if on && expected.bytes.len() > (260 + 1) * 2 {
            return Err(io::Error::other("登录启动命令过长。"));
        }
        self.edit_owned(RUN, "TypePilot", on.then(|| command(dir)), Some(&expected))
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
            self.set_startup(dir, on)?;
        }
        Ok(())
    }

    pub fn uninstall(&mut self, dir: &Path) -> io::Result<()> {
        if autostart(self.root, dir)? {
            self.set_startup(dir, false)?;
        }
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
    fn startup_respects_windows_and_never_overwrites_a_different_command() {
        let sub = format!("Software\\TypePilotStartupTest-{}", std::process::id());
        let (root, created) = Key::create(HKEY_CURRENT_USER, &sub).unwrap();
        assert!(created);
        let mut reg = Registration::new(root.0);
        let dir = Path::new(r"C:\Test Folder\TypePilot");
        assert_eq!(startup(root.0, dir).unwrap(), Startup::Off);
        reg.set_startup(dir, true).unwrap();
        assert_eq!(startup(root.0, dir).unwrap(), Startup::On);
        assert!(
            run_value(root.0).unwrap()
                == Some(Value::string(
                    r#""C:\Test Folder\TypePilot\typepilot.exe" --no-first-panel"#
                ))
        );
        let (policy, _) = Key::create(root.0, APPROVED).unwrap();
        for (state, expected) in [
            (2, Startup::On),
            (3, Startup::Blocked),
            (6, Startup::On),
            (7, Startup::Blocked),
            (9, Startup::Unknown),
        ] {
            let mut bytes = vec![0; 12];
            bytes[0] = state;
            let value = Value {
                kind: REG_BINARY,
                bytes,
            };
            policy.set("TypePilot", Some(&value)).unwrap();
            assert_eq!(startup(root.0, dir).unwrap(), expected);
            reg.install(dir, 100, None).unwrap();
            assert!(autostart(root.0, dir).unwrap());
            assert!(policy.read("TypePilot").unwrap() == Some(value));
        }
        policy.set("TypePilot", Some(&Value::number(2))).unwrap();
        assert_eq!(startup(root.0, dir).unwrap(), Startup::Unknown);
        reg.set_startup(dir, false).unwrap();
        assert_eq!(startup(root.0, dir).unwrap(), Startup::Off);
        let foreign = Path::new(r"C:\Other");
        reg.set_startup(foreign, true).unwrap();
        assert_eq!(startup(root.0, dir).unwrap(), Startup::Conflict);
        for on in [true, false] {
            assert!(reg.set_startup(dir, on).is_err());
        }
        reg.uninstall(dir).unwrap();
        assert!(autostart(root.0, foreign).unwrap());
        drop(policy);
        drop(root);
        check(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, to_wide_null(&sub).as_ptr()) }).unwrap();
    }

    #[test]
    fn preserving_and_rolling_back_autostart_touches_only_the_test_hive() {
        let sub = format!("Software\\TypePilotSetupTest-{}", std::process::id());
        let (root, created) = Key::create(HKEY_CURRENT_USER, &sub).unwrap();
        assert!(created);
        let mut reg = Registration::new(root.0);
        let dir = Path::new(r"C:\Test\Apps\TypePilot");
        reg.install(dir, 100, Some(true)).unwrap();
        assert!(autostart(root.0, dir).unwrap());
        let mut patch = Registration::new(root.0);
        patch.install(dir, 150, None).unwrap();
        assert!(autostart(root.0, dir).unwrap());
        patch.install(dir, 150, Some(false)).unwrap();
        assert!(!autostart(root.0, dir).unwrap());
        patch.rollback().unwrap();
        assert!(autostart(root.0, dir).unwrap());
        let key = Key::open(root.0, UNINSTALL, false).unwrap().unwrap();
        assert!(key.read("EstimatedSize").unwrap() == Some(Value::number(100)));
        drop(key);
        reg.uninstall(dir).unwrap();
        assert!(Key::open(root.0, UNINSTALL, false).unwrap().is_none());
        assert!(!autostart(root.0, dir).unwrap());
        drop(root);
        check(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, to_wide_null(&sub).as_ptr()) }).unwrap();
    }
}
