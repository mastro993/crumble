//! The Transcription, Summary and Intelligence sections: what their selects offer and what
//! picking in them saves, through a headless runtime on fixture state.

use super::view::USE_PREFIX;
use crate::crumble::Crumble;
use crate::fixture;
use crate::providers::Providers;
use crate::route::Route;
use crate::settings::{ModelSettings, SettingsSection};
use crate::test_support::{Fake, has, label, now, runtime, settle};
use crumble_remote::Provider;
use crumble_store::ProviderSettings;
use crumble_summarize::Availability;
use rune::Runtime;
use std::time::Duration;

/// Fixture state on Settings `section`, with Summaries by Anthropic as the `settings-summary`
/// scene picks.
fn state(section: SettingsSection) -> Crumble {
    let mut state = fixture::state(now());
    state.store.set_summary_provider(Provider::Anthropic.id());
    state.shell.navigate(Route::Settings);
    state.settings.section = section;
    state
}

/// The section, drawn.
fn open(section: SettingsSection) -> Runtime<Crumble> {
    runtime(state(section))
}

/// Opens the select or combo box keyed `key` and picks its option `id`.
fn pick(runtime: &mut Runtime<Crumble>, key: &str, id: &str) {
    runtime.click(&format!("{key}-trigger"));
    runtime.frame(1.0 / 60.0);
    runtime.click(&format!("{key}-option-{id}"));
    runtime.frame(1.0 / 60.0);
}

#[test]
fn transcription_offers_apple_local_models_and_each_remote_provider_that_transcribes() {
    let mut runtime = open(SettingsSection::Transcription);
    runtime.click("settings-transcription-provider-trigger");
    runtime.frame(1.0 / 60.0);
    for id in ["apple", "local", "openai", "openai-compatible"] {
        assert!(
            has(
                &runtime,
                &format!("settings-transcription-provider-option-{id}")
            ),
            "{id}"
        );
    }
    // A company that only chats isn't offered.
    assert!(!has(
        &runtime,
        "settings-transcription-provider-option-anthropic"
    ));
}

#[test]
fn picking_local_models_takes_the_first_downloaded_model_and_shows_the_model_select() {
    let mut runtime = open(SettingsSection::Transcription);
    assert!(!has(&runtime, "settings-local-model-trigger"));
    pick(&mut runtime, "settings-transcription-provider", "local");
    let first = runtime.state.local_models.downloaded()[0]
        .model
        .slug
        .clone();
    assert_eq!(runtime.state.store.transcription_provider(), "local");
    assert_eq!(runtime.state.store.local_model(), Some(first.as_str()));
    assert!(has(&runtime, "settings-local-model-trigger"));
    let second = runtime.state.local_models.downloaded()[1]
        .model
        .slug
        .clone();
    pick(&mut runtime, "settings-local-model", &second);
    assert_eq!(runtime.state.store.local_model(), Some(second.as_str()));
}

#[test]
fn picking_a_language_saves_it_and_system_clears_it() {
    let mut runtime = open(SettingsSection::Transcription);
    pick(&mut runtime, "settings-language", "it_IT");
    assert_eq!(runtime.state.store.transcription_locale(), Some("it_IT"));
    pick(&mut runtime, "settings-language", "system");
    assert_eq!(runtime.state.store.transcription_locale(), None);
}

#[test]
fn picking_a_summary_provider_saves_its_id() {
    let mut runtime = open(SettingsSection::Summary);
    pick(
        &mut runtime,
        "settings-summary-provider",
        "openai-compatible",
    );
    assert_eq!(
        runtime.state.store.summary_provider(true),
        Some("openai-compatible")
    );
    // The server's Model is the one saved for it, so its select shows that.
    assert!(has(&runtime, "settings-summary-model-trigger"));
}

#[test]
fn apple_that_cannot_run_says_why_under_summary_and_intelligence() {
    for (section, key) in [
        (SettingsSection::Summary, "summary-apple-unavailable"),
        (
            SettingsSection::Intelligence,
            "intelligence-apple-unavailable",
        ),
    ] {
        let mut state = state(section);
        state.settings.models = ModelSettings::fixture(Availability::NotEnabled, Vec::new());
        let runtime = runtime(state);
        assert!(has(&runtime, key), "{section:?}");
        let tree = format!("{:?}", runtime.accessibility_tree());
        assert!(
            tree.contains("Apple isn't available: Turn on Apple Intelligence in System Settings."),
            "{section:?}"
        );
    }
}

#[test]
fn a_picked_provider_that_is_no_longer_set_up_stays_as_a_row() {
    let mut state = state(SettingsSection::Summary);
    state.store.set_summary_provider(Provider::Xai.id());
    let mut runtime = runtime(state);
    runtime.click("settings-summary-provider-trigger");
    runtime.frame(1.0 / 60.0);
    assert!(has(&runtime, "settings-summary-provider-option-xai"));
}

#[test]
fn a_model_is_picked_from_the_list_even_when_it_is_the_default() {
    let mut runtime = open(SettingsSection::Summary);
    assert_eq!(
        runtime.state.store.provider("anthropic").summary_model,
        None
    );
    pick(&mut runtime, "settings-summary-model", "claude-sonnet-5-5");
    let saved = runtime.state.store.provider("anthropic").summary_model;
    assert_eq!(saved.as_deref(), Some("claude-sonnet-5-5"));
}

#[test]
fn a_model_the_provider_does_not_list_is_typed_and_offered_as_a_last_row() {
    let mut runtime = open(SettingsSection::Summary);
    runtime.click("settings-summary-model-trigger");
    runtime.frame(1.0 / 60.0);
    crate::test_support::type_text(&mut runtime, "  my-model ");
    runtime.frame(1.0 / 60.0);
    let key = format!("settings-summary-model-option-{USE_PREFIX}my-model");
    assert!(has(&runtime, &key), "a row offers the text, trimmed");
    assert_eq!(label(&runtime, &key).as_deref(), Some("Use “my-model”"));
    runtime.click(&key);
    runtime.frame(1.0 / 60.0);
    let saved = runtime.state.store.provider("anthropic").summary_model;
    assert_eq!(saved.as_deref(), Some("my-model"));
}

#[test]
fn a_typed_name_that_a_row_already_has_offers_no_row_of_its_own() {
    let mut runtime = open(SettingsSection::Summary);
    runtime.click("settings-summary-model-trigger");
    runtime.frame(1.0 / 60.0);
    crate::test_support::type_text(&mut runtime, "CLAUDE-SONNET-5-5");
    runtime.frame(1.0 / 60.0);
    assert!(has(
        &runtime,
        "settings-summary-model-option-claude-sonnet-5-5"
    ));
    let key = format!("settings-summary-model-option-{USE_PREFIX}CLAUDE-SONNET-5-5");
    assert!(!has(&runtime, &key));
}

/// Fixture state on `section`, with Anthropic's address at `fake` and its key in the Keychain
/// seam, picked for Summaries.
fn at_fake(section: SettingsSection, fake: &Fake) -> Crumble {
    let mut state = state(section);
    state.providers = Providers::fixture(&[Provider::Anthropic]);
    let settings = ProviderSettings {
        base_url: Some(fake.address.clone()),
        ..ProviderSettings::default()
    };
    state.store.set_provider(Provider::Anthropic.id(), settings);
    state.store.set_summary_provider(Provider::Anthropic.id());
    state
}

#[test]
fn showing_a_section_lists_the_picked_providers_models_once() {
    let fake = Fake::start(200, Duration::ZERO);
    let mut runtime = runtime(at_fake(SettingsSection::General, &fake));
    runtime.click("settings-nav-summary");
    settle(&mut runtime, |rt| {
        rt.state.providers.listed(Provider::Anthropic).is_some()
    });
    assert_eq!(fake.requests(), ["GET /v1/models?limit=1000"]);
    pick(&mut runtime, "settings-summary-model", "claude-fake-2");
    assert_eq!(
        runtime
            .state
            .store
            .provider("anthropic")
            .summary_model
            .as_deref(),
        Some("claude-fake-2")
    );
    // Showing the section again doesn't list again: they were listed this run.
    runtime.click("settings-nav-general");
    runtime.click("settings-nav-summary");
    runtime.frame(0.1);
    assert_eq!(fake.requests().len(), 1);
}

#[test]
fn picking_a_remote_provider_lists_its_models_at_once() {
    let fake = Fake::start(200, Duration::ZERO);
    let mut state = at_fake(SettingsSection::Summary, &fake);
    state.store.set_summary_provider(Provider::Apple.id());
    let mut runtime = runtime(state);
    runtime.frame(0.1);
    assert!(fake.requests().is_empty());
    pick(&mut runtime, "settings-summary-provider", "anthropic");
    settle(&mut runtime, |rt| {
        rt.state.providers.listed(Provider::Anthropic).is_some()
    });
    assert_eq!(fake.requests(), ["GET /v1/models?limit=1000"]);
}

#[test]
fn a_failed_listing_says_why_and_is_tried_again_when_the_section_shows_again() {
    let fake = Fake::start(500, Duration::ZERO);
    let mut runtime = runtime(at_fake(SettingsSection::Summary, &fake));
    runtime.click("settings-nav-general");
    runtime.click("settings-nav-summary");
    settle(&mut runtime, |rt| has(rt, "summary-listing-failure"));
    let said = label(&runtime, "summary-listing-failure").unwrap_or_default();
    assert!(said.starts_with("Couldn't list its Models."), "{said}");
    runtime.click("settings-nav-general");
    runtime.click("settings-nav-summary");
    settle(&mut runtime, |_| fake.requests().len() >= 2);
}

#[test]
fn the_links_open_the_sections_they_name() {
    let mut runtime = open(SettingsSection::Summary);
    runtime.click("summary-add-provider");
    assert!(has(&runtime, "settings-providers"));
    runtime.click("settings-nav-transcription");
    runtime.click("transcription-get-models");
    assert!(has(&runtime, "settings-local-models"));
}
