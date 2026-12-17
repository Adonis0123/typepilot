//! Pure panel state, sorting, validation, and command application without UI or async dependencies.
use crate::{
    MACOS_CHROME, Mode, RULES, Rules, STATE, State, Target, WINDOWS_CHROME, edit_with_modes,
    load_with_modes, supports_regions, valid_id,
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Catalog {
    pub sources: BTreeMap<String, String>,
    #[serde(default)]
    pub mode_sources: BTreeSet<String>,
    pub apps: BTreeMap<String, String>,
    pub icons: BTreeMap<String, String>,
    pub week: Vec<(String, String)>,
    pub running: bool,
}

#[derive(Debug, Default, Deserialize, PartialEq)]
pub struct AppChoices {
    pub apps: BTreeMap<String, String>,
    pub icons: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    App,
    Address,
    Page,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Start,
    Refresh,
    Pause,
    Global(String),
    Add(String),
    Seconds(String),
    Permission,
    Set(String, Slot, String),
}

#[derive(Clone, Copy, Debug)]
pub struct PanelProfile {
    pub picks: &'static [&'static str],
    pub region_app: &'static str,
    pub source_aliases: &'static [(&'static str, &'static str)],
    pub preferred_sources: &'static [&'static str],
    pub allow_modes: bool,
}

pub const MACOS_PANEL_PROFILE: PanelProfile = PanelProfile {
    picks: &[
        MACOS_CHROME,
        "com.apple.Terminal",
        "com.microsoft.VSCode",
        "com.apple.TextEdit",
    ],
    region_app: MACOS_CHROME,
    source_aliases: &[("com.apple.inputmethod.SCIM.ITABC", "简体拼音")],
    preferred_sources: &[
        "com.apple.keylayout.ABC",
        "com.apple.inputmethod.SCIM.ITABC",
    ],
    allow_modes: false,
};

pub const WINDOWS_PANEL_PROFILE: PanelProfile = PanelProfile {
    picks: &[
        WINDOWS_CHROME,
        "windowsterminal.exe",
        "code.exe",
        "notepad.exe",
    ],
    region_app: WINDOWS_CHROME,
    source_aliases: &[],
    preferred_sources: &[],
    allow_modes: true,
};

pub trait PanelBackend {
    fn catalog(&self, app_ids: &[&str]) -> Option<Catalog>;
    fn pick_application(&self) -> Option<String>;
    fn open_permission_settings(&self);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PanelModel {
    pub catalog: Catalog,
    pub rules: Rules,
    pub state: State,
    pub state_unavailable: bool,
    pub pending_app: Option<String>,
    pub issue: Option<&'static str>,
}

impl PanelModel {
    pub fn app(&self, id: &str) -> String {
        self.catalog
            .apps
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.to_string())
    }

    pub fn missing(&self, t: &Target) -> bool {
        !self.catalog.sources.contains_key(&t.source)
            || (t.mode.is_some() && !self.catalog.mode_sources.contains(&t.source))
    }

    pub fn name(&self, t: &Target) -> String {
        let Some(base) = self.catalog.sources.get(&t.source) else {
            return format!("已移除 · {}", t.source);
        };
        match t.mode {
            None => base.clone(),
            Some(_) if !self.catalog.mode_sources.contains(&t.source) => {
                format!("已移除 · {base}")
            }
            Some(Mode::Native) => format!("{base} · 中文"),
            Some(Mode::Latin) => format!("{base} · 英文"),
        }
    }

    pub fn target_options(&self, profile: &PanelProfile) -> Vec<(String, String)> {
        let mut sources: Vec<_> = self.catalog.sources.iter().collect();
        sources.sort_by_key(|(k, _)| {
            profile
                .preferred_sources
                .iter()
                .position(|p| p == &k.as_str())
                .unwrap_or(profile.preferred_sources.len())
        });
        let mut out = Vec::with_capacity(sources.len());
        for (key, name) in sources {
            if profile.allow_modes && self.catalog.mode_sources.contains(key) {
                out.push((
                    Target::new(key.clone(), Some(Mode::Native)).to_key(),
                    format!("{name} · 中文"),
                ));
                out.push((
                    Target::new(key.clone(), Some(Mode::Latin)).to_key(),
                    format!("{name} · 英文"),
                ));
            } else {
                out.push((key.clone(), name.clone()));
            }
        }
        out
    }

    /// Returns `(ordered_app_ids, explicit_section_count)`.
    pub fn ordered_apps(&self, profile: &PanelProfile) -> (Vec<String>, usize) {
        let mut ids: Vec<_> = self
            .rules
            .apps
            .keys()
            .filter(|id| !profile.picks.contains(&id.as_str()))
            .cloned()
            .collect();
        ids.sort_by_cached_key(|id| (self.app(id), id.clone()));
        ids.extend(
            profile
                .picks
                .iter()
                .filter(|id| {
                    self.catalog.apps.contains_key(**id) || self.rules.apps.contains_key(**id)
                })
                .map(|s| (*s).to_owned()),
        );
        if let Some(id) = &self.pending_app {
            ids.retain(|v| v != id);
            ids.insert(0, id.clone());
        }
        let explicit = ids.len();
        if self.rules.fixed.is_none() {
            let mut memories: Vec<_> = self
                .state
                .remembered
                .keys()
                .filter(|id| !ids.iter().any(|existing| existing == *id))
                .cloned()
                .collect();
            memories.sort_by_cached_key(|id| (self.app(id), id.clone()));
            ids.extend(memories);
        }
        (ids, explicit)
    }

    pub fn format_estimate(secs: f64) -> String {
        if secs < 60. {
            format!("{secs:.1} 秒")
        } else if secs < 3600. {
            format!("{:.1} 分钟", secs / 60.)
        } else {
            format!("{:.1} 小时", secs / 3600.)
        }
    }

    pub fn read_in(
        dir: &Path,
        profile: &PanelProfile,
        backend: &impl PanelBackend,
        pending_app: Option<String>,
    ) -> Result<Self, &'static str> {
        let rules: Rules = load_with_modes(&dir.join(RULES), profile.allow_modes)
            .map_err(|_| "rules.json 无效，自动切换已暂停。请修复文件后重试")?;
        let state: Result<State, _> = load_with_modes(&dir.join(STATE), profile.allow_modes);
        let issue = state
            .is_err()
            .then_some("state.json 无法读取，统计和记忆暂不可用");
        let state = state.unwrap_or_default();
        let ids: Vec<_> = pending_app
            .iter()
            .map(String::as_str)
            .chain(profile.picks.iter().copied())
            .chain(
                rules
                    .apps
                    .keys()
                    .chain(state.remembered.keys())
                    .map(String::as_str),
            )
            .collect();
        let mut catalog = backend.catalog(&ids).ok_or("无法获取应用和输入源")?;
        for &(id, alias) in profile.source_aliases {
            if let Some(name) = catalog.sources.get_mut(id) {
                *name = alias.into();
            }
        }
        Ok(Self {
            catalog,
            rules,
            state,
            pending_app,
            state_unavailable: issue.is_some(),
            issue,
        })
    }

    pub fn apply_in(
        dir: io::Result<PathBuf>,
        profile: &PanelProfile,
        backend: &impl PanelBackend,
        cmd: Command,
    ) -> Self {
        let pending = match &cmd {
            Command::Add(v) if v.is_empty() => backend.pick_application(),
            Command::Add(v) => Some(v.clone()),
            _ => None,
        };
        let invalid_app = pending.as_deref().is_some_and(|v| !valid_id(v));
        let Ok(dir) = dir else {
            return Self {
                issue: Some("无法打开数据目录，请检查访问权限"),
                ..Self::default()
            };
        };
        let mut model = match Self::read_in(&dir, profile, backend, pending.filter(|v| valid_id(v)))
        {
            Ok(m) => m,
            Err(e) => {
                return Self {
                    issue: Some(e),
                    ..Self::default()
                };
            }
        };
        if invalid_app {
            model.issue = Some("无法识别这个应用，请选择其他应用");
            return model;
        }
        if let Command::Set(ref id, slot, _) = cmd {
            if !valid_id(id) {
                model.issue = Some("无法识别这个应用，请选择其他应用");
                return model;
            }
            if slot != Slot::App && !supports_regions(id) {
                model.issue = Some("这个应用不支持区域规则");
                return model;
            }
        }
        let allow_ignore = matches!(cmd, Command::Set(_, Slot::App, _));
        let mut resolved_target = None;
        if let Command::Global(ref value) | Command::Set(_, _, ref value) = cmd
            && !value.is_empty()
            && !(allow_ignore && value == "-")
        {
            let Some(t) = Target::from_key(value)
                .filter(|t| t.valid_for_platform(profile.allow_modes) && !model.missing(t))
            else {
                model.issue = Some("输入源已移除，请重新选择");
                return model;
            };
            resolved_target = Some(t);
        }
        let allow = profile.allow_modes;
        let result = match cmd {
            Command::Start | Command::Refresh | Command::Add(..) => return model,
            Command::Permission => {
                backend.open_permission_settings();
                return model;
            }
            Command::Pause => edit_with_modes(&dir, allow, |r| r.paused = !r.paused),
            Command::Global(_) => edit_with_modes(&dir, allow, |r| r.fixed = resolved_target),
            Command::Seconds(value) => {
                let Some(seconds) = value
                    .parse::<f64>()
                    .ok()
                    .filter(|s| (0.1..=60.).contains(s))
                else {
                    model.issue = Some("请选择有效的耗时");
                    return model;
                };
                edit_with_modes(&dir, allow, |r| r.seconds = seconds)
            }
            Command::Set(id, slot, value) => edit_with_modes(&dir, allow, |r| {
                let mut rule = r.apps.get(&id).cloned().unwrap_or_default();
                match slot {
                    Slot::App => {
                        rule.ignored = value == "-";
                        if !rule.ignored {
                            rule.target = resolved_target;
                        }
                    }
                    Slot::Address => rule.address = resolved_target,
                    Slot::Page => rule.page = resolved_target,
                }
                r.set_app(&id, rule);
            }),
        };
        match result {
            Ok(_) => Self::read_in(&dir, profile, backend, None).unwrap_or_else(|e| {
                model.issue = Some(e);
                model
            }),
            Err(_) => {
                model.issue = Some("保存失败。请检查 rules.json 或稍后重试");
                model
            }
        }
    }
}
