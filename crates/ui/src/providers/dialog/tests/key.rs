//! Typing and pasting a key: what it says, when it is pinged, and where it ends up.

use super::{KEY, PROVIDER, kept, open_dialog, runtime};
use crate::test_support::{Fake, has, label, settle, type_text};
use std::time::Duration;

#[test]
fn a_malformed_key_says_why_and_is_never_pinged() {
    let fake = Fake::start(200, Duration::ZERO);
    let mut runtime = runtime(&fake);
    open_dialog(&mut runtime);
    runtime.click("provider-key");
    type_text(&mut runtime, "hello");
    runtime.frame(1.0);
    runtime.frame(1.0);
    let said = label(&runtime, "provider-key-status").unwrap_or_default();
    assert!(said.starts_with("These keys start with"), "{said}");
    assert!(fake.requests().is_empty(), "{:?}", fake.requests());
    assert_eq!(kept(&runtime), None);
}

#[test]
fn a_typed_key_that_looks_right_is_pinged_after_the_pause_and_kept() {
    let fake = Fake::start(200, Duration::ZERO);
    let mut runtime = runtime(&fake);
    open_dialog(&mut runtime);
    runtime.click("provider-key");
    type_text(&mut runtime, KEY);
    runtime.frame(0.2);
    assert!(fake.requests().is_empty(), "not before the pause is over");
    runtime.frame(0.25);
    settle(&mut runtime, |rt| kept(rt).is_some());
    assert_eq!(kept(&runtime).as_deref(), Some(KEY));
    assert_eq!(fake.requests(), ["GET /v1/models?limit=1000"]);
    runtime.frame(0.05);
    assert_eq!(
        label(&runtime, "provider-key-status").as_deref(),
        Some("Saved in Keychain · Checked")
    );
    assert!(has(&runtime, "provider-key-remove"));
}

#[test]
fn a_pasted_key_is_pinged_at_once() {
    let fake = Fake::start(200, Duration::ZERO);
    let mut runtime = runtime(&fake);
    open_dialog(&mut runtime);
    runtime.click("provider-key");
    runtime.paste(KEY);
    runtime.frame(0.0);
    settle(&mut runtime, |rt| kept(rt).is_some());
    assert_eq!(fake.requests().len(), 1);
}

#[test]
fn a_key_the_provider_refuses_is_not_kept_and_says_so() {
    let fake = Fake::start(401, Duration::ZERO);
    let mut runtime = runtime(&fake);
    open_dialog(&mut runtime);
    runtime.click("provider-key");
    runtime.paste(KEY);
    settle(&mut runtime, |rt| has(rt, "provider-key-try-again"));
    let said = label(&runtime, "provider-key-status").unwrap_or_default();
    assert!(said.contains("didn't accept this key"), "{said}");
    assert_eq!(kept(&runtime), None);
}

#[test]
fn a_newer_edit_drops_the_answer_to_an_older_ping() {
    let fake = Fake::start(200, Duration::from_millis(300));
    let mut runtime = runtime(&fake);
    open_dialog(&mut runtime);
    runtime.click("provider-key");
    runtime.paste(KEY);
    runtime.frame(0.0);
    // The first ping is out; one more character is typed before it answers.
    type_text(&mut runtime, "X");
    settle(&mut runtime, |rt| kept(rt).is_some());
    assert_eq!(kept(&runtime), Some(format!("{KEY}X")));
    assert_eq!(
        fake.requests().len(),
        2,
        "the older answer was dropped, the newer asked"
    );
}

#[test]
fn a_key_typed_just_before_the_dialog_closes_is_still_kept() {
    let fake = Fake::start(200, Duration::from_millis(100));
    let mut runtime = runtime(&fake);
    open_dialog(&mut runtime);
    runtime.click("provider-key");
    type_text(&mut runtime, KEY);
    runtime.click("provider-done");
    runtime.frame(0.0);
    assert!(!runtime.state.provider_dialog_open(PROVIDER));
    settle(&mut runtime, |rt| kept(rt).is_some());
    assert_eq!(kept(&runtime).as_deref(), Some(KEY));
}

#[test]
fn a_key_reaches_only_the_keychain() {
    let fake = Fake::start(200, Duration::ZERO);
    let mut runtime = runtime(&fake);
    open_dialog(&mut runtime);
    runtime.click("provider-key");
    runtime.paste(KEY);
    settle(&mut runtime, |rt| kept(rt).is_some());
    runtime.frame(0.05);
    let stored = format!("{:?}", runtime.state.store.provider(PROVIDER.id()));
    let tree = format!("{:?}", runtime.accessibility_tree());
    for (place, text) in [("the Store", stored), ("the accessibility tree", tree)] {
        assert!(!text.contains(KEY), "the key is in {place}");
    }
    // The saved row shows no key, and the typed text is gone from the field.
    assert!(!has(&runtime, "provider-key"));
}

#[test]
fn a_typed_key_is_masked_in_the_tree_while_it_waits_is_checked_and_fails() {
    let fake = Fake::start(401, Duration::ZERO);
    let mut runtime = runtime(&fake);
    open_dialog(&mut runtime);
    runtime.click("provider-key");
    type_text(&mut runtime, KEY);
    let leaks = |rt: &rune::Runtime<crate::crumble::Crumble>| {
        format!("{:?}", rt.accessibility_tree()).contains(KEY)
    };
    assert!(!leaks(&runtime), "waiting for the pause");
    settle(&mut runtime, |rt| has(rt, "provider-key-try-again"));
    assert!(
        !leaks(&runtime),
        "after the ping failed, the text still in the field"
    );
}

#[test]
fn leaving_settings_with_a_key_in_its_pause_still_keeps_it() {
    let fake = Fake::start(200, Duration::ZERO);
    let mut runtime = runtime(&fake);
    open_dialog(&mut runtime);
    runtime.click("provider-key");
    type_text(&mut runtime, KEY);
    runtime.click("nav-home");
    runtime.frame(1.0 / 60.0);
    assert!(!runtime.state.provider_dialog_open(PROVIDER));
    settle(&mut runtime, |rt| kept(rt).is_some());
    assert_eq!(kept(&runtime).as_deref(), Some(KEY));
}
