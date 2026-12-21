use pilot::{Counts, Mode, Rule, Rules, State, Target};
use serde_json::Value;
use std::collections::BTreeSet;

/// Collect field paths, replacing user-keyed map entries (app IDs, dates) with `*`.
fn fields(v: &Value, path: &str, maps: &[&str], out: &mut BTreeSet<String>) {
    if let Value::Object(o) = v {
        for (k, child) in o {
            let key = if maps.contains(&path) {
                "*"
            } else {
                k.as_str()
            };
            let p = format!("{path}/{key}");
            out.insert(p.clone());
            fields(child, &p, maps, out);
        }
    }
}

fn persisted(v: &impl serde::Serialize, maps: &[&str]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    fields(&serde_json::to_value(v).unwrap(), "", maps, &mut out);
    out
}

/// Privacy contract: storage holds rules, remembered targets and daily counts only.
/// Adding a field here means the stored data changed; window titles, URLs and typed
/// text must never become one of them.
#[test]
fn persisted_documents_contain_only_reviewed_fields() {
    let t = Target::new("src", Some(Mode::Latin));
    let mut rules = Rules {
        fixed: Some(t.clone()),
        ..Rules::default()
    };
    rules.apps.insert(
        "chrome.exe".into(),
        Rule {
            ignored: false,
            target: Some(t.clone()),
            address: Some(t.clone()),
            page: Some(t.clone()),
        },
    );
    let mut state = State::default();
    state.remembered.insert("app".into(), t);
    state
        .days
        .entry("2026-01-01".into())
        .or_default()
        .insert("app".into(), Counts::default());

    let target = |p: &str| [format!("{p}/source"), format!("{p}/mode")];
    let mut want_rules: BTreeSet<String> = ["/paused", "/fixed", "/seconds", "/apps", "/apps/*"]
        .map(String::from)
        .into();
    want_rules.extend(target("/fixed"));
    for slot in ["target", "address", "page"] {
        want_rules.insert(format!("/apps/*/{slot}"));
        want_rules.extend(target(&format!("/apps/*/{slot}")));
    }
    want_rules.insert("/apps/*/ignored".into());
    assert_eq!(persisted(&rules, &["/apps"]), want_rules);

    let mut want_state: BTreeSet<String> = [
        "/remembered",
        "/remembered/*",
        "/days",
        "/days/*",
        "/days/*/*",
        "/days/*/*/switches",
        "/days/*/*/corrections",
        "/days/*/*/failures",
    ]
    .map(String::from)
    .into();
    want_state.extend(target("/remembered/*"));
    assert_eq!(
        persisted(&state, &["/remembered", "/days", "/days/*"]),
        want_state
    );
}
