#![cfg_attr(not(test), windows_subsystem = "windows")]

#[cfg(windows)]
mod ffi;
#[cfg(any(windows, test))]
mod files;
#[cfg(windows)]
mod gui;
#[cfg(windows)]
mod install;
#[cfg(windows)]
mod processes;
#[cfg(windows)]
use win_common::registry;
#[cfg(windows)]
mod shell;
#[cfg(any(windows, test))]
mod update;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Choices {
    desktop: bool,
    autostart: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            desktop: true,
            autostart: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Launch {
    Settings,
    Background,
    None,
}

impl Launch {
    #[cfg(any(windows, test))]
    fn with_settings(self, open: bool) -> Self {
        match (self, open) {
            (_, true) => Self::Settings,
            (Self::None, false) => Self::None,
            (_, false) => Self::Background,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SetupOptions {
    uninstall: bool,
    silent: bool,
    desktop_shortcut: Option<bool>,
    autostart: Option<bool>,
    launch: Launch,
    remove_user_data: bool,
    #[cfg(any(windows, test))]
    upgrade: Option<update::Upgrade>,
}

impl SetupOptions {
    fn parse(exe_filename: &str, args: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        let name = exe_filename.rsplit(['\\', '/']).next().unwrap_or_default();
        let mut opts = Self {
            uninstall: name.eq_ignore_ascii_case("uninstall.exe"),
            silent: false,
            desktop_shortcut: None,
            autostart: None,
            launch: Launch::Settings,
            remove_user_data: false,
            #[cfg(any(windows, test))]
            upgrade: None,
        };

        for raw in args {
            match raw.as_ref() {
                "--silent" | "/S" | "/s" | "--quiet" | "/quiet" => opts.silent = true,
                "--uninstall" | "/uninstall" | "/U" | "/u" => opts.uninstall = true,
                "--desktop-shortcut" => opts.desktop_shortcut = Some(true),
                "--no-desktop-shortcut" => opts.desktop_shortcut = Some(false),
                "--autostart" => opts.autostart = Some(true),
                "--no-autostart" => opts.autostart = Some(false),
                "--no-launch" => opts.launch = Launch::None,
                "--background" if opts.launch != Launch::None => opts.launch = Launch::Background,
                "--remove-data" => opts.remove_user_data = true,
                _ => {}
            }
        }
        opts
    }

    fn resolve(&self, previous: Option<Choices>) -> Choices {
        let defaults = previous.unwrap_or_default();
        Choices {
            desktop: self.desktop_shortcut.unwrap_or(defaults.desktop),
            autostart: self.autostart.unwrap_or(defaults.autostart),
        }
    }
}

#[cfg(windows)]
fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn path_to_wide_null(path: &std::path::Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(windows)]
fn main() {
    use std::env;
    let _ = env::set_current_dir(env::temp_dir());
    let exe = env::current_exe().unwrap_or_default();
    let args = env::args().skip(1).collect::<Vec<_>>();
    match update::parse(&args) {
        Ok(Some(action)) => std::process::exit(update::run(action)),
        Err(()) => std::process::exit(2),
        Ok(None) => {}
    }
    let opts = SetupOptions::parse(&exe.to_string_lossy(), args);
    let code = if opts.silent {
        i32::from(install::execute(&opts).is_err())
    } else {
        gui::run_gui(opts)
    };
    std::process::exit(code);
}

#[cfg(not(windows))]
fn main() {
    let _ = SetupOptions::parse("TypePilot-win-Setup.exe", std::env::args().skip(1)).resolve(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_for_setup_exe_enable_desktop_shortcut_and_launch() {
        let opts = SetupOptions::parse("TypePilot-win-Setup.exe", Vec::<&str>::new());
        assert!(!opts.uninstall);
        assert!(!opts.silent);
        assert!(opts.resolve(None).desktop);
        assert!(!opts.resolve(None).autostart);
        assert_eq!(opts.launch, Launch::Settings);
        assert!(!opts.remove_user_data);
    }

    #[test]
    fn uninstall_stem_is_detected_automatically() {
        let opts = SetupOptions::parse("D:\\Apps\\TypePilot\\uninstall.exe", ["/S"]);
        assert!(opts.uninstall && opts.silent);
        assert!(!SetupOptions::parse("Uninstall-guide.exe", ["/S"]).uninstall);
    }

    #[test]
    fn silent_background_install_flags_parse_cleanly() {
        let opts = SetupOptions::parse(
            "TypePilot-win-Setup.exe",
            [
                "--silent",
                "--background",
                "--no-desktop-shortcut",
                "--autostart",
            ],
        );
        assert!(opts.silent);
        assert_eq!(opts.launch, Launch::Background);
        assert_eq!(
            opts.resolve(None),
            Choices {
                desktop: false,
                autostart: true
            }
        );
    }

    #[test]
    fn hiding_settings_keeps_the_core_running_unless_launch_was_explicitly_disabled() {
        let default = SetupOptions::parse("setup.exe", Vec::<&str>::new());
        assert_eq!(default.launch.with_settings(false), Launch::Background);
        assert_eq!(Launch::Background.with_settings(true), Launch::Settings);
        for flags in [
            ["--no-launch", "--background"],
            ["--background", "--no-launch"],
        ] {
            let off = SetupOptions::parse("setup.exe", flags).launch;
            assert_eq!(off, Launch::None);
            assert_eq!(off.with_settings(false), Launch::None);
            assert_eq!(off.with_settings(true), Launch::Settings);
        }
    }

    #[test]
    fn reinstall_preserves_both_preferences_unless_explicitly_overridden() {
        for desktop in [false, true] {
            for autostart in [false, true] {
                let previous = Choices { desktop, autostart };
                for args in [vec![], vec!["/S"]] {
                    let opts = SetupOptions::parse("setup.exe", args);
                    assert_eq!(opts.resolve(Some(previous)), previous);
                }
                let opt = SetupOptions::parse("setup.exe", ["--no-autostart"]);
                assert_eq!(
                    opt.resolve(Some(previous)),
                    Choices {
                        desktop,
                        autostart: false
                    }
                );
                let opt = SetupOptions::parse("setup.exe", ["--desktop-shortcut"]);
                assert_eq!(
                    opt.resolve(Some(previous)),
                    Choices {
                        desktop: true,
                        autostart
                    }
                );
            }
        }
    }
}
