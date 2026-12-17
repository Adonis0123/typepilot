//! One-shot commands served by the installed copy of the installer.
//! Dispatch them before interpreting the filename "uninstall.exe".
#[cfg(windows)]
mod dialog;
#[cfg(windows)]
mod http;
#[cfg_attr(not(windows), allow(dead_code))]
mod manifest;
#[cfg(windows)]
mod runtime;

pub(crate) use manifest::Version;
#[cfg(windows)]
pub(crate) use runtime::{enabled, run};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Upgrade {
    pub from: Version,
    pub automatic: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Check,
    Automatic,
    SetEnabled(bool),
    Install(Upgrade),
}

pub(crate) fn parse(args: &[String]) -> Result<Option<Action>, ()> {
    if !args
        .iter()
        .any(|s| s.starts_with("--") && s.contains("update"))
    {
        return Ok(None);
    }
    Ok(Some(match args {
        [flag] if flag == "--check-updates" => Action::Check,
        [flag] if flag == "--auto-update" => Action::Automatic,
        [flag] if flag == "--enable-updates" => Action::SetEnabled(true),
        [flag] if flag == "--disable-updates" => Action::SetEnabled(false),
        [flag, version] if matches!(flag.as_str(), "--apply-update" | "--apply-auto-update") => {
            Action::Install(Upgrade {
                from: Version::parse(version).ok_or(())?,
                automatic: flag == "--apply-auto-update",
            })
        }
        _ => return Err(()),
    }))
}

fn due(last: Option<u64>, now: u64) -> bool {
    last.is_none_or(|then| then > now || now - then >= 86400)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags(a: &[&str]) -> Result<Option<Action>, ()> {
        parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }
    #[test]
    fn update_commands_cannot_fall_through_to_uninstall() {
        assert_eq!(flags(&["--check-updates"]), Ok(Some(Action::Check)));
        assert_eq!(flags(&["--auto-update"]), Ok(Some(Action::Automatic)));
        assert_eq!(
            flags(&["--enable-updates"]),
            Ok(Some(Action::SetEnabled(true)))
        );
        assert_eq!(flags(&["--enable-updates", "--silent"]), Err(()));
        assert_eq!(flags(&["--silent", "--update"]), Err(()));
        assert_eq!(flags(&["--uninstall", "--check-updates"]), Err(()));
        assert_eq!(flags(&["--apply-update", "--uninstall"]), Err(()));
        assert_eq!(
            flags(&["--apply-auto-update", "0.1.0"]),
            Ok(Some(Action::Install(Upgrade {
                from: Version::parse("0.1.0").unwrap(),
                automatic: true
            })))
        );
        assert_eq!(flags(&["--uninstall", "--silent"]), Ok(None));
    }

    #[test]
    fn automatic_network_attempts_are_at_least_a_day_apart() {
        assert!(due(None, 1));
        assert!(!due(Some(12), 86411));
        assert!(due(Some(12), 86412));
        assert!(due(Some(12), 10));
    }
}
