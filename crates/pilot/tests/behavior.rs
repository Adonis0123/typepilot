use pilot::*;
use std::{fs, time::Duration};
const ZERO: Duration = Duration::ZERO;
const DAY: &str = "2026-12-15";
fn go(e: &mut Engine, id: &str, src: &str) -> Option<Request> {
    e.enter(id, Area::App, src.into(), ZERO)
}
fn fixed() -> Engine {
    Engine::new(
        Rules {
            fixed: Some("ABC".into()),
            ..Rules::default()
        },
        State::default(),
    )
}
#[test]
fn auto_learns_manual_only() {
    let mut e = Engine::default();
    assert_eq!(go(&mut e, "A", "ABC"), None);
    assert_eq!(go(&mut e, "B", "拼"), None);
    assert_eq!(go(&mut e, "A", "ABC").unwrap().target, Target::from("拼"));
    assert!(e.take_dirty());
    assert_eq!(e.state.remembered["B"].source, "ABC");
}
#[test]
fn no_change_no_stat_no_learning() {
    let mut e = fixed();
    assert!(go(&mut e, "A", "ABC").is_none());
    go(&mut e, "B", "ABC");
    assert_eq!(e.state, State::default());
    assert!(!e.take_dirty());
}
#[test]
fn chrome_overrides_and_disabled_access_falls_back_to_app() {
    let mut e = fixed();
    e.rules.set_app(
        CHROME,
        Rule {
            target: Some("拼".into()),
            address: Some("US".into()),
            ..Rule::default()
        },
    );
    for (area, src) in [(Area::Address, "US"), (Area::Page, "拼"), (Area::App, "拼")] {
        assert_eq!(
            e.enter(CHROME, area, "de".into(), ZERO)
                .unwrap()
                .target
                .source,
            src
        );
    }
    assert_eq!(go(&mut e, "B", "拼").unwrap().target.source, "ABC");
}
#[test]
fn inconclusive_chrome_focus_neither_guesses_nor_undoes_manual_input() {
    let mut e = Engine::default();
    e.rules.set_app(
        CHROME,
        Rule {
            address: Some("ABC".into()),
            page: Some("拼".into()),
            ..Rule::default()
        },
    );
    go(&mut e, "A", "ABC");
    assert_eq!(e.enter(CHROME, Area::Unknown, "de".into(), ZERO), None);
    assert_eq!(e.state.remembered["A"].source, "de");
    let r = e.enter(CHROME, Area::Address, "de".into(), ZERO).unwrap();
    e.complete(r.epoch, true, r.target, DAY, ZERO);
    assert_eq!(e.enter(CHROME, Area::Unknown, "de".into(), ZERO), None);
    assert_eq!(e.enter(CHROME, Area::Address, "de".into(), ZERO), None);
    assert_eq!(
        e.enter(CHROME, Area::Page, "de".into(), ZERO)
            .unwrap()
            .target
            .source,
        "拼"
    );
}
#[test]
fn windows_address_only_restores_the_previous_mode_without_learning_it() {
    let mut e = Engine::default();
    let native = Target::new("pinyin", Some(Mode::Native));
    let latin = Target::new("pinyin", Some(Mode::Latin));
    e.rules.set_app(
        WINDOWS_CHROME,
        Rule {
            address: Some(latin.clone()),
            ..Rule::default()
        },
    );
    assert!(
        e.enter(WINDOWS_CHROME, Area::Page, native.clone(), ZERO)
            .is_none()
    );
    let req = e
        .enter(WINDOWS_CHROME, Area::Address, native.clone(), ZERO)
        .unwrap();
    e.complete(req.epoch, true, latin.clone(), DAY, ZERO);
    assert!(
        e.enter(WINDOWS_CHROME, Area::Unknown, latin.clone(), ZERO)
            .is_none()
    );
    let page = e.enter(WINDOWS_CHROME, Area::Page, latin, ZERO).unwrap();
    assert_eq!(page.target, native);
    e.complete(page.epoch, true, native.clone(), DAY, ZERO);
    assert!(
        e.enter(WINDOWS_CHROME, Area::Page, native.clone(), ZERO)
            .is_none()
    );
    e.enter("other.exe", Area::App, native, ZERO);
    assert!(e.state.remembered.is_empty());
    let counts = e.state.totals(Some(DAY));
    assert_eq!((counts.switches, counts.corrections), (2, 0));
}

#[test]
fn windows_temporary_address_mode_respects_manual_choices_rules_and_other_windows() {
    for (case, expected) in [
        ("manual", None),
        ("failed", None),
        ("other_app", None),
        ("other_window", None),
        ("app", Some("app")),
        ("page", Some("page")),
        ("global", Some("global")),
        ("memory", Some("memory")),
    ] {
        let mut e = Engine::default();
        let mut rule = Rule {
            address: Some("en".into()),
            ..Rule::default()
        };
        match case {
            "app" => rule.target = Some("app".into()),
            "page" => rule.page = Some("page".into()),
            "global" => e.rules.fixed = Some("global".into()),
            "memory" => {
                e.state
                    .remembered
                    .insert(WINDOWS_CHROME.into(), "memory".into());
            }
            _ => {}
        }
        e.rules.set_app(WINDOWS_CHROME, rule);
        let req = e
            .enter(WINDOWS_CHROME, Area::Address, "zh".into(), ZERO)
            .unwrap();
        e.complete(req.epoch, case != "failed", "en".into(), DAY, ZERO);
        if case == "other_app" {
            go(&mut e, "other.exe", "en");
        }
        if case == "other_window" {
            e.invalidate();
        }
        let mode = if case == "manual" { "ja" } else { "en" };
        let next = e.enter(WINDOWS_CHROME, Area::Page, mode.into(), ZERO);
        assert_eq!(next.map(|r| r.target), expected.map(Target::from), "{case}");
    }
}

#[test]
fn manual_selection_survives_duplicate_events_until_exit() {
    let mut e = fixed();
    let req = go(&mut e, "A", "拼").unwrap();
    e.complete(req.epoch, true, "ABC".into(), DAY, ZERO);
    e.observed(&"拼".into(), Duration::from_secs(5));
    assert!(go(&mut e, "A", "拼").is_none());
    assert!(go(&mut e, "B", "拼").is_some());
    assert!(e.state.remembered.is_empty());
    let c = e.state.totals(None);
    assert_eq!((c.switches, c.corrections, c.estimate(1.6)), (1, 1, 0.));
}
#[test]
fn late_or_different_changes_are_not_corrections() {
    for (src, ms) in [("拼", 5001), ("JP", 10)] {
        let mut e = fixed();
        let req = go(&mut e, "A", "拼").unwrap();
        e.complete(req.epoch, true, "ABC".into(), DAY, ZERO);
        e.observed(&src.into(), Duration::from_millis(ms));
        assert_eq!(e.state.totals(Some(DAY)).estimate(1.6), 1.6);
    }
}
#[test]
fn late_replies_cannot_charge_the_next_visit() {
    let mut e = fixed();
    let a = go(&mut e, "A", "拼").unwrap();
    let b = go(&mut e, "B", "拼").unwrap();
    e.complete(a.epoch, true, "ABC".into(), DAY, ZERO);
    e.complete(b.epoch, false, "拼".into(), DAY, ZERO);
    e.complete(b.epoch, true, "ABC".into(), DAY, ZERO);
    assert_eq!(
        e.state.totals(None),
        Counts {
            failures: 1,
            ..Counts::default()
        }
    );
}
#[test]
fn secure_input_invalidates_learning_and_charges() {
    let mut e = Engine::default();
    go(&mut e, "A", "拼");
    e.invalidate();
    go(&mut e, "B", "ABC");
    assert_eq!(e.state, State::default());
    e.rules.fixed = Some("拼".into());
    let r = go(&mut e, "A", "ABC").unwrap();
    e.invalidate();
    e.complete(r.epoch, true, "拼".into(), DAY, ZERO);
    assert_eq!(e.state, State::default());
}
#[test]
fn paused_and_ignored_are_silent() {
    let mut e = fixed();
    e.rules.set_app(
        "A",
        Rule {
            ignored: true,
            ..Rule::default()
        },
    );
    assert!(go(&mut e, "A", "拼").is_none());
    e.rules.paused = true;
    assert!(go(&mut e, "B", "拼").is_none());
    assert_eq!(e.state, State::default());
}
#[test]
fn unavailable_memory_is_preserved() {
    let mut e = Engine::default();
    e.state.remembered.insert("A".into(), "old".into());
    let r = go(&mut e, "A", "ABC").unwrap();
    e.unavailable(r.epoch);
    go(&mut e, "B", "ABC");
    assert_eq!(e.state.remembered["A"].source, "old");
    let r = go(&mut e, "A", "ABC").unwrap();
    e.unavailable(r.epoch);
    go(&mut e, "B", "拼");
    assert_eq!(e.state.remembered["A"].source, "拼");
    assert_eq!(e.state.totals(None), Counts::default());
}

#[test]
fn an_interrupted_layout_request_cannot_be_learned_as_a_manual_choice() {
    let mut e = Engine::default();
    e.state.remembered.insert("a.exe".into(), "saved".into());
    let req = e.enter("a.exe", Area::App, "current".into(), ZERO).unwrap();
    e.interrupted(req.epoch);
    e.complete(req.epoch, true, req.target, DAY, ZERO);
    assert!(e.is_visiting("a.exe", Area::App));
    e.leave(Some("late".into()), ZERO);
    assert_eq!(e.state.remembered["a.exe"], Target::from("saved"));
    assert!(e.state.days.is_empty());

    let new = e.enter("a.exe", Area::App, "current".into(), ZERO).unwrap();
    e.interrupted(req.epoch);
    e.complete(new.epoch, true, new.target, DAY, ZERO);
    assert_eq!(e.state.totals(Some(DAY)).switches, 1);
}

#[test]
fn unavailable_reply_cannot_cancel_a_newer_switch() {
    let mut e = fixed();
    let stale = go(&mut e, "A", "拼").unwrap();
    let current = go(&mut e, "B", "拼").unwrap();
    e.unavailable(stale.epoch);
    e.complete(current.epoch, true, current.target, DAY, ZERO);
    assert_eq!(e.state.totals(None).switches, 1);
}

#[test]
fn unconfirmed_request_cannot_masquerade_as_manual_input() {
    let mut e = Engine::default();
    e.state.remembered.insert("A".into(), "拼".into());
    let r = go(&mut e, "A", "ABC").unwrap();
    e.complete(r.epoch, false, "ABC".into(), DAY, ZERO);
    go(&mut e, "B", "de");
    assert_eq!(e.state.remembered["A"].source, "拼");
    assert_eq!(e.state.totals(None).failures, 1);
}
#[test]
#[cfg(unix)]
fn refuses_to_follow_a_replaced_rules_file() {
    let dir = std::env::temp_dir().join(format!("pilot-link-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let other = dir.join("outside.json");
    fs::write(&other, b"{}").unwrap();
    std::os::unix::fs::symlink(&other, dir.join(RULES)).unwrap();
    assert!(edit(&dir, |r| r.paused = true).is_err());
    assert!(dir.join(RULES).is_symlink());
    assert_eq!(fs::read(other).unwrap(), b"{}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[cfg(unix)]
fn instance_lock_cannot_be_redirected_to_another_file() {
    let dir = std::env::temp_dir().join(format!("pilot-lock-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("core.lock");
    let other = dir.join("other");
    std::os::unix::fs::symlink(&other, &path).unwrap();
    let refused = lock(&path).is_err() && !other.exists();
    fs::remove_dir_all(dir).unwrap();
    assert!(refused);
}

#[test]
fn rules_are_atomic_serialized_and_validated() {
    let dir = std::env::temp_dir().join(format!("pilot-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join(RULES);
    let guard = lock(&dir.join("rules.lock")).unwrap();
    assert!(edit(&dir, |r| r.paused = true).is_err());
    drop(guard);
    edit(&dir, |r| r.paused = true).unwrap();
    edit(&dir, |r| r.seconds = 2.5).unwrap();
    assert!(edit(&dir, |r| r.seconds = 0.).is_err());
    let r: Rules = load(&path).unwrap();
    assert!(r.paused);
    assert_eq!(r.seconds, 2.5);
    fs::write(&path, b"{").unwrap();
    assert!(edit(&dir, |r| r.paused = false).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"{");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn editing_the_estimate_cannot_undo_a_manual_switch() {
    let mut e = fixed();
    let r = go(&mut e, "A", "拼").unwrap();
    e.complete(r.epoch, true, r.target, DAY, ZERO);
    let mut changed = e.rules.clone();
    changed.seconds = 3.;
    changed.set_app(
        "B",
        Rule {
            target: Some("拼".into()),
            ..Rule::default()
        },
    );
    assert!(!e.replace_rules(changed));
    assert_eq!(go(&mut e, "A", "拼"), None);
    e.observed(&"拼".into(), Duration::from_secs(1));
    assert_eq!(e.state.totals(None).corrections, 1);
}

#[test]
fn editing_the_current_rule_cancels_pending_work() {
    let mut e = fixed();
    let r = go(&mut e, "A", "拼").unwrap();
    let mut changed = e.rules.clone();
    changed.set_app(
        "A",
        Rule {
            target: Some("DE".into()),
            ..Rule::default()
        },
    );
    assert!(e.replace_rules(changed));
    e.complete(r.epoch, true, r.target, DAY, ZERO);
    assert_eq!(e.state, State::default());
    assert_eq!(go(&mut e, "A", "拼").unwrap().target.source, "DE");
}

#[test]
fn restart_remembers_manual_choice_but_not_focus_or_pending_work() {
    let mut e = Engine::default();
    go(&mut e, "A", "ABC");
    go(&mut e, "B", "拼");
    let state: State = serde_json::from_slice(&serde_json::to_vec(&e.state).unwrap()).unwrap();
    let mut next = Engine::new(Rules::default(), state);
    let r = go(&mut next, "A", "ABC").unwrap();
    assert_eq!(r.target.source, "拼");
    next.complete(r.epoch, true, r.target, DAY, ZERO);
    next.observed(&"ABC".into(), Duration::from_millis(10));
    go(&mut next, "B", "ABC");
    assert_eq!(next.state.remembered["A"].source, "ABC");
    assert_eq!(
        next.state.totals(None),
        Counts {
            switches: 1,
            corrections: 1,
            failures: 0
        }
    );
}

#[test]
fn per_thread_departure_separates_learning_and_prevents_false_correction() {
    let latin = Target::new("0804:ms-pinyin", Some(Mode::Latin));
    let native = Target::new("0804:ms-pinyin", Some(Mode::Native));
    let mut e = Engine::default();
    assert_eq!(
        e.enter_with_departure("A.exe", Area::App, None, latin.clone(), ZERO),
        None
    );
    // User toggled A to Native, while B's own thread is still Latin.
    assert_eq!(
        e.enter_with_departure(
            "B.exe",
            Area::App,
            Some(native.clone()),
            latin.clone(),
            ZERO
        ),
        None
    );
    assert_eq!(e.state.remembered.get("A.exe"), Some(&native));
    // Unreadable departure from B must not record C's state as B's manual choice.
    assert_eq!(
        e.enter_with_departure("C.exe", Area::App, None, native.clone(), ZERO),
        None
    );
    assert!(!e.state.remembered.contains_key("B.exe"));

    // Auto-switching FixedApp from Latin -> Native, then focusing OtherApp (already Latin)
    // within 5s while FixedApp stayed Native must NOT count as a user correction.
    e.rules.set_app(
        "Fixed.exe",
        Rule {
            target: Some(native.clone()),
            ..Rule::default()
        },
    );
    let req = e
        .enter_with_departure(
            "Fixed.exe",
            Area::App,
            Some(native.clone()),
            latin.clone(),
            ZERO,
        )
        .unwrap();
    e.complete(req.epoch, true, native.clone(), DAY, ZERO);
    e.enter_with_departure(
        "Other.exe",
        Area::App,
        Some(native.clone()),
        latin,
        Duration::from_secs(1),
    );
    assert_eq!(
        e.state.totals(Some(DAY)),
        Counts {
            switches: 1,
            corrections: 0,
            failures: 0
        }
    );
}

#[test]
fn windows_chrome_regions_and_target_mode_keys_round_trip() {
    let dir = std::env::temp_dir().join(format!("pilot-win-rules-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();

    let native = Target::new("0804:{81d4e9c9}", Some(Mode::Native));
    let latin = Target::new("0804:{81d4e9c9}", Some(Mode::Latin));
    assert_eq!(Target::from_key(&native.to_key()), Some(native.clone()));
    assert_eq!(Target::from_key(&latin.to_key()), Some(latin.clone()));
    assert_eq!(Target::from_key("US"), Some(Target::from("US")));
    assert_eq!(Target::from_key(""), None);
    assert_eq!(Target::from_key("-"), None);
    assert_eq!(Target::from_key("-\tNative"), None);
    assert!(!valid_id("-"));
    assert_eq!(Target::from_key("US\tUnknown"), None);
    assert_eq!(Target::from_key("bad\n\tNative"), None);

    // v0.1.0 JSON without `mode` fields loads on both macOS and Windows profiles and omits `mode: null`.
    let legacy = br#"{
  "paused": false,
  "fixed": { "source": "com.apple.keylayout.ABC" },
  "seconds": 1.6,
  "apps": {
    "com.google.Chrome": {
      "ignored": false,
      "address": { "source": "com.apple.keylayout.ABC" },
      "page": { "source": "com.apple.inputmethod.SCIM.ITABC" }
    }
  }
}"#;
    fs::write(dir.join(RULES), legacy).unwrap();
    let mac_loaded: Rules = load_with_modes(&dir.join(RULES), false).unwrap();
    let win_loaded: Rules = load_with_modes(&dir.join(RULES), true).unwrap();
    assert_eq!(mac_loaded, win_loaded);
    let serialized = serde_json::to_string(&mac_loaded).unwrap();
    assert!(!serialized.contains("\"mode\""));

    let saved = edit_with_modes(&dir, true, |r| {
        r.set_app(
            WINDOWS_CHROME,
            Rule {
                address: Some(latin.clone()),
                page: Some(native.clone()),
                ..Rule::default()
            },
        );
    })
    .unwrap();
    assert!(saved.regions());
    assert!(saved.regions_for(WINDOWS_CHROME));
    // Non-browser apps still cannot hold address/page rules.
    assert!(
        edit_with_modes(&dir, true, |r| {
            r.set_app(
                "notepad.exe",
                Rule {
                    address: Some(latin.clone()),
                    ..Rule::default()
                },
            );
        })
        .is_err()
    );
    // macOS mode validation rejects targets that carry an explicit Mode.
    assert!(!load_with_modes::<Rules>(&dir.join(RULES), false).is_ok());

    let mut e = Engine::new(saved, State::default());
    assert_eq!(
        e.enter_with_departure(WINDOWS_CHROME, Area::Address, None, native.clone(), ZERO)
            .unwrap()
            .target,
        latin
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn panel_view_model_expands_modes_orders_sections_and_applies_commands() {
    use pilot::panel_model::*;
    struct FakeBackend;
    impl PanelBackend for FakeBackend {
        fn catalog(&self, _ids: &[&str]) -> Option<Catalog> {
            let mut c = Catalog::default();
            c.sources.insert("0409:00000409".into(), "US".into());
            c.sources.insert("0804:mspy".into(), "微软拼音".into());
            c.mode_sources.insert("0804:mspy".into());
            c.apps.insert(WINDOWS_CHROME.into(), "Google Chrome".into());
            c.apps.insert("notepad.exe".into(), "记事本".into());
            c.apps.insert("wechat.exe".into(), "微信".into());
            c.running = true;
            Some(c)
        }
        fn pick_application(&self) -> Option<String> {
            Some("obsidian.exe".into())
        }
        fn open_permission_settings(&self) {}
    }

    assert!(
        WINDOWS_PANEL_PROFILE
            .picks
            .iter()
            .all(|id| id.ends_with(".exe") && !id.bytes().any(|b| b.is_ascii_uppercase()))
    );

    let dir = std::env::temp_dir().join(format!("pilot-vm-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();

    let native_key = Target::new("0804:mspy", Some(Mode::Native)).to_key();
    let latin_key = Target::new("0804:mspy", Some(Mode::Latin)).to_key();
    save_with_modes(
        &dir.join(STATE),
        &State {
            remembered: [(
                "wechat.exe".into(),
                Target::new("0804:mspy", Some(Mode::Native)),
            )]
            .into_iter()
            .collect(),
            days: Default::default(),
        },
        true,
    )
    .unwrap();

    let m = PanelModel::apply_in(
        Ok(dir.clone()),
        &WINDOWS_PANEL_PROFILE,
        &FakeBackend,
        Command::Set(WINDOWS_CHROME.into(), Slot::Address, latin_key.clone()),
    );
    assert_eq!(m.issue, None);
    let opts = m.target_options(&WINDOWS_PANEL_PROFILE);
    assert!(opts.contains(&(native_key.clone(), "微软拼音 · 中文".into())));
    assert!(opts.contains(&(latin_key, "微软拼音 · 英文".into())));
    assert!(opts.contains(&("0409:00000409".into(), "US".into())));

    let (ordered, explicit) = m.ordered_apps(&WINDOWS_PANEL_PROFILE);
    assert_eq!(explicit, 2); // chrome.exe + notepad.exe from picks present in catalog
    assert_eq!(ordered.last().map(String::as_str), Some("wechat.exe"));

    let added = PanelModel::apply_in(
        Ok(dir.clone()),
        &WINDOWS_PANEL_PROFILE,
        &FakeBackend,
        Command::Add(String::new()),
    );
    assert_eq!(
        added.ordered_apps(&WINDOWS_PANEL_PROFILE).0[0],
        "obsidian.exe"
    );

    let invalid = PanelModel::apply_in(
        Ok(dir.clone()),
        &WINDOWS_PANEL_PROFILE,
        &FakeBackend,
        Command::Global("missing-source".into()),
    );
    assert_eq!(invalid.issue, Some("输入源已移除，请重新选择"));
    assert_eq!(PanelModel::format_estimate(90.), "1.5 分钟");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn chrome_region_transitions_and_rule_edits_isolate_active_area() {
    let mut e = Engine::default();
    e.rules.set_app(
        CHROME,
        Rule {
            address: Some("ABC".into()),
            ..Rule::default()
        },
    );
    // Enter Chrome address bar: switches from Pinyin -> ABC.
    let req = e.enter(CHROME, Area::Address, "拼".into(), ZERO).unwrap();
    assert_eq!(req.target, Target::from("ABC"));
    e.complete(req.epoch, true, "ABC".into(), DAY, ZERO);

    // Editing global `fixed` must NOT invalidate an active visit governed by an explicit `address` rule.
    let mut next = e.rules.clone();
    next.fixed = Some("US".into());
    e.replace_rules(next);
    assert_eq!(e.enter(CHROME, Area::Address, "拼".into(), ZERO), None);
    e.observed(&"拼".into(), Duration::from_secs(1));
    assert_eq!(e.state.totals(Some(DAY)).corrections, 1);

    // Moving from Address -> Page within Chrome counts as leaving Address; Page inherits global `fixed` ("US").
    let page_req = e
        .enter(CHROME, Area::Page, "拼".into(), Duration::from_secs(2))
        .unwrap();
    assert_eq!(page_req.target, Target::from("US"));
    e.complete(
        page_req.epoch,
        true,
        "US".into(),
        DAY,
        Duration::from_secs(2),
    );

    // Returning to Address re-applies the address rule even after manual override earlier.
    let addr_req = e
        .enter(CHROME, Area::Address, "US".into(), Duration::from_secs(3))
        .unwrap();
    assert_eq!(addr_req.target, Target::from("ABC"));

    // Editing Chrome's own region rule while `addr_req` is pending must invalidate the pending epoch.
    let mut region_edit = e.rules.clone();
    region_edit.set_app(
        CHROME,
        Rule {
            address: Some("DE".into()),
            ..Rule::default()
        },
    );
    e.replace_rules(region_edit);
    e.complete(
        addr_req.epoch,
        true,
        "ABC".into(),
        DAY,
        Duration::from_secs(3),
    );
    assert_eq!(e.state.totals(Some(DAY)).switches, 2);
}

#[test]
fn panel_preserves_regions_keeps_uninstalled_pick_memories_and_guards_corrupt_rules() {
    use pilot::panel_model::*;
    struct Backend;
    impl PanelBackend for Backend {
        fn catalog(&self, _ids: &[&str]) -> Option<Catalog> {
            let mut c = Catalog::default();
            c.sources.insert("ABC".into(), "ABC".into());
            c.sources.insert("PIN".into(), "简体拼音".into());
            c.apps.insert(MACOS_CHROME.into(), "Google Chrome".into());
            c.apps.insert("app.two".into(), "SameName".into());
            c.apps.insert("app.one".into(), "SameName".into());
            Some(c)
        }
        fn pick_application(&self) -> Option<String> {
            Some("   ".into())
        }
        fn open_permission_settings(&self) {}
    }

    let dir = std::env::temp_dir().join(format!("pilot-panel-guard-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();

    // `com.microsoft.VSCode` is in MACOS_PANEL_PROFILE.picks, not installed in `catalog.apps`,
    // and has no explicit rule, yet exists in `state.remembered`: it must still appear in auto memories.
    save_with_modes(
        &dir.join(STATE),
        &State {
            remembered: [("com.microsoft.VSCode".into(), Target::from("PIN"))]
                .into_iter()
                .collect(),
            days: Default::default(),
        },
        false,
    )
    .unwrap();

    let _ = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Set(MACOS_CHROME.into(), Slot::Address, "ABC".into()),
    );
    let m = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Set(MACOS_CHROME.into(), Slot::Page, "PIN".into()),
    );
    assert!(m.rules.regions_for(MACOS_CHROME));

    // Ignoring Chrome disables active region inspection while preserving both region settings on disk.
    let ignored = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Set(MACOS_CHROME.into(), Slot::App, "-".into()),
    );
    assert!(!ignored.rules.regions_for(MACOS_CHROME));
    assert_eq!(
        ignored.rules.apps[MACOS_CHROME],
        Rule {
            ignored: true,
            target: None,
            address: Some("ABC".into()),
            page: Some("PIN".into()),
        }
    );
    let restored = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Set(MACOS_CHROME.into(), Slot::App, String::new()),
    );
    assert!(restored.rules.regions_for(MACOS_CHROME));

    // Tie-breaking for identical display names and retaining uninstalled `picks` in the memory section.
    let _ = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Set("app.two".into(), Slot::App, "ABC".into()),
    );
    let ordered_model = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Set("app.one".into(), Slot::App, "ABC".into()),
    );
    let (ordered, explicit) = ordered_model.ordered_apps(&MACOS_PANEL_PROFILE);
    assert_eq!(&ordered[..explicit], &["app.one", "app.two", MACOS_CHROME]);
    assert_eq!(&ordered[explicit..], &["com.microsoft.VSCode"]);

    // Out-of-range seconds and whitespace app IDs report accurate user validation errors.
    let bad_secs = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Seconds("0".into()),
    );
    assert_eq!(bad_secs.issue, Some("请选择有效的耗时"));
    let bad_app = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Add(String::new()),
    );
    assert_eq!(bad_app.issue, Some("无法识别这个应用，请选择其他应用"));

    // Sentinel `"-"` is only valid on `Slot::App`; `Global("-")` and region `"-"` must fail without erasing existing rules.
    let with_global = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Global("ABC".into()),
    );
    assert_eq!(with_global.rules.fixed, Some("ABC".into()));
    let bad_global_dash = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Global("-".into()),
    );
    assert_eq!(bad_global_dash.issue, Some("输入源已移除，请重新选择"));
    let bad_region_dash = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Set(MACOS_CHROME.into(), Slot::Address, "-".into()),
    );
    assert_eq!(bad_region_dash.issue, Some("输入源已移除，请重新选择"));
    let bad_set_id = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Set("   ".into(), Slot::App, "ABC".into()),
    );
    assert_eq!(bad_set_id.issue, Some("无法识别这个应用，请选择其他应用"));
    let bad_region_app = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Set("app.one".into(), Slot::Address, "ABC".into()),
    );
    assert!(bad_region_app.issue.is_some());
    let reloaded: Rules = load_with_modes(&dir.join(RULES), false).unwrap();
    assert_eq!(reloaded.fixed, Some("ABC".into()));
    assert_eq!(reloaded.apps[MACOS_CHROME].address, Some("ABC".into()));

    // Corrupt `rules.json` must never be overwritten by panel edits.
    let rules_path = dir.join(RULES);
    fs::write(&rules_path, b"{corrupt").unwrap();
    let broken = PanelModel::apply_in(
        Ok(dir.clone()),
        &MACOS_PANEL_PROFILE,
        &Backend,
        Command::Pause,
    );
    assert_eq!(
        broken.issue,
        Some("rules.json 无效，自动切换已暂停。请修复文件后重试")
    );
    assert_eq!(fs::read(&rules_path).unwrap(), b"{corrupt");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_runtime_inputs_never_poison_persisted_state() {
    let dir = std::env::temp_dir().join(format!("pilot-state-inv-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();

    let mut e = Engine::default();
    // Seed valid auto-learned memory on app "A".
    e.enter_with_departure("A", Area::App, None, "ABC".into(), ZERO);
    e.enter_with_departure("B", Area::App, Some("拼".into()), "ABC".into(), ZERO);
    assert_eq!(e.state.remembered.get("A"), Some(&Target::from("拼")));

    // Invalid departing target from "B" must not overwrite or insert poison into `remembered`.
    for bad_src in ["", "   ", "-", "bad\nctrl"] {
        assert_eq!(
            e.enter_with_departure(
                "C",
                Area::App,
                Some(Target::new(bad_src, None)),
                "ABC".into(),
                ZERO,
            ),
            None
        );
    }
    assert!(!e.state.remembered.contains_key("B"));

    // Invalid app IDs or invalid entered targets must never start a visit or emit requests.
    let overlong = "x".repeat(513);
    for bad_app in ["", "   ", "-", "bad\0app", overlong.as_str()] {
        assert_eq!(
            e.enter_with_departure(bad_app, Area::App, None, "ABC".into(), ZERO),
            None
        );
    }
    for bad_entered in ["", "   ", "-", "bad\tkey"] {
        assert_eq!(
            e.enter_with_departure("A", Area::App, None, Target::new(bad_entered, None), ZERO),
            None
        );
    }

    // Invalid `day` or invalid `actual` in `complete` must not poison `state.days` or allow false learning.
    let req = e
        .enter_with_departure("A", Area::App, None, "ABC".into(), ZERO)
        .unwrap();
    e.complete(req.epoch, false, Target::from(""), "bad-day", ZERO);
    e.observed(&Target::from("-"), Duration::from_secs(1));
    // Leaving "A" after failed/unconfirmed switch must still have `learn = false` and keep prior memory "拼".
    e.enter_with_departure("B", Area::App, Some("DE".into()), "ABC".into(), ZERO);
    assert_eq!(e.state.remembered.get("A"), Some(&Target::from("拼")));

    // Valid day with invalid `actual` records a failure on the valid app/day without poisoning baseline.
    let req2 = e
        .enter_with_departure("A", Area::App, None, "ABC".into(), ZERO)
        .unwrap();
    e.complete(req2.epoch, true, Target::from("-"), DAY, ZERO);
    assert_eq!(e.state.totals(Some(DAY)).failures, 1);

    let state_path = dir.join(STATE);
    save_with_modes(&state_path, &e.state, true).unwrap();
    let loaded: State = load_with_modes(&state_path, true).unwrap();
    assert_eq!(loaded, e.state);
    fs::remove_dir_all(dir).unwrap();
}
