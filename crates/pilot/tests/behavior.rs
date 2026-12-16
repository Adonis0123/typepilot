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
    e.replace_rules(changed);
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
    e.replace_rules(changed);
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
