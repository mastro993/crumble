//! A saved key's row, Replace, Remove, Check again, and how the dialog closes.

use super::{KEY, PROVIDER, kept, open_dialog, runtime};
use crate::providers::Providers;
use crate::test_support::{Fake, has, label, settle, type_text};
use rune::{Key, KeyEvent, Mods, Runtime};
use std::time::Duration;

/// The dialog open with a key already saved: the fixture's stand-in for one.
fn saved(fake: &Fake) -> Runtime<crate::crumble::Crumble> {
    let mut runtime = runtime(fake);
    runtime.state.providers = Providers::fixture(&[PROVIDER]);
    runtime.frame(1.0 / 60.0);
    open_dialog(&mut runtime);
    runtime
}

fn press(runtime: &mut Runtime<crate::crumble::Crumble>, key: Key) {
    runtime.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    runtime.frame(1.0 / 60.0);
}

#[test]
fn a_saved_key_is_never_shown_and_offers_replace_and_remove() {
    let fake = Fake::start(200, Duration::ZERO);
    let runtime = saved(&fake);
    assert_eq!(
        label(&runtime, "provider-key-status").as_deref(),
        Some("Saved in Keychain")
    );
    assert!(has(&runtime, "provider-key-replace") && has(&runtime, "provider-key-remove"));
    assert!(!has(&runtime, "provider-key"), "no field holds the key");
}

#[test]
fn remove_deletes_the_key_and_the_provider_is_no_longer_set_up() {
    let fake = Fake::start(200, Duration::ZERO);
    let mut runtime = saved(&fake);
    assert!(runtime.state.is_set_up(PROVIDER));
    runtime.click("provider-key-remove");
    runtime.frame(1.0 / 60.0);
    assert_eq!(kept(&runtime), None);
    assert!(!runtime.state.is_set_up(PROVIDER));
    assert!(
        has(&runtime, "provider-key"),
        "the field is back for a new key"
    );
}

#[test]
fn replace_keeps_the_saved_key_until_a_new_one_passes() {
    let fake = Fake::start(200, Duration::ZERO);
    let mut runtime = saved(&fake);
    runtime.click("provider-key-replace");
    runtime.frame(1.0 / 60.0);
    assert_eq!(kept(&runtime).as_deref(), Some("fixture-key"));
    runtime.click("provider-key");
    runtime.paste(KEY);
    settle(&mut runtime, |rt| kept(rt).as_deref() == Some(KEY));
    assert_eq!(
        label(&runtime, "provider-key-status").as_deref(),
        Some("Saved in Keychain · Checked")
    );
}

#[test]
fn remove_wins_over_a_typed_key_still_being_pinged() {
    let fake = Fake::start(200, Duration::from_millis(300));
    let mut runtime = saved(&fake);
    runtime.click("provider-key-replace");
    runtime.frame(1.0 / 60.0);
    runtime.click("provider-key");
    runtime.paste(KEY);
    runtime.frame(0.05);
    runtime.click("provider-done");
    runtime.frame(1.0 / 60.0);
    open_dialog(&mut runtime);
    runtime.click("provider-key-remove");
    runtime.frame(1.0 / 60.0);
    // The ping that was out answers after the Remove, and must not save its key again.
    settle(&mut runtime, |_| fake.requests().len() == 1);
    std::thread::sleep(Duration::from_millis(500));
    for _ in 0..3 {
        runtime.frame(0.1);
    }
    assert_eq!(kept(&runtime), None);
    assert!(!runtime.state.is_set_up(PROVIDER));
}

#[test]
fn check_again_pings_with_the_saved_key_and_says_it_checked() {
    let fake = Fake::start(200, Duration::ZERO);
    let mut runtime = saved(&fake);
    runtime.click("provider-check-again");
    settle(&mut runtime, |rt| {
        label(rt, "provider-check-status").as_deref() == Some("Checked")
    });
    assert_eq!(fake.requests().len(), 1);
    assert_eq!(kept(&runtime).as_deref(), Some("fixture-key"));
}

#[test]
fn enter_in_the_key_field_pings_at_once() {
    let fake = Fake::start(200, Duration::ZERO);
    let mut runtime = runtime(&fake);
    open_dialog(&mut runtime);
    runtime.click("provider-key");
    type_text(&mut runtime, KEY);
    press(&mut runtime, Key::Enter);
    settle(&mut runtime, |rt| kept(rt).is_some());
    assert_eq!(fake.requests().len(), 1);
}

#[test]
fn an_address_edit_holds_the_key_ping_until_the_address_is_finished() {
    let fake = Fake::start(200, Duration::ZERO);
    let mut runtime = runtime(&fake);
    open_dialog(&mut runtime);
    runtime.click("provider-key");
    type_text(&mut runtime, KEY);
    runtime.click("provider-address");
    // The click puts the caret where it landed.
    press(&mut runtime, Key::End);
    type_text(&mut runtime, "/v1");
    runtime.frame(0.6);
    assert!(fake.requests().is_empty(), "{:?}", fake.requests());
    press(&mut runtime, Key::Enter);
    settle(&mut runtime, |rt| kept(rt).is_some());
    assert_eq!(fake.requests().len(), 1);
}

#[test]
fn escape_and_done_close_the_dialog_before_and_after_a_key_is_saved() {
    let fake = Fake::start(200, Duration::ZERO);
    let mut runtime = runtime(&fake);
    open_dialog(&mut runtime);
    press(&mut runtime, Key::Escape);
    assert!(!runtime.state.provider_dialog_open(PROVIDER), "before");
    open_dialog(&mut runtime);
    runtime.click("provider-key");
    runtime.paste(KEY);
    settle(&mut runtime, |rt| kept(rt).is_some());
    runtime.frame(0.05);
    // The field that had the focus is gone; Escape still closes.
    press(&mut runtime, Key::Escape);
    assert!(!runtime.state.provider_dialog_open(PROVIDER), "after");
    open_dialog(&mut runtime);
    runtime.click("provider-done");
    runtime.frame(1.0 / 60.0);
    assert!(!runtime.state.provider_dialog_open(PROVIDER), "Done");
}
