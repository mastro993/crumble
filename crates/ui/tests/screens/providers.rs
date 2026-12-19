//! Settings › Transcription, Summary, Intelligence and Providers, and a Provider's dialog, as
//! their scenes draw them on fixture state: no Keychain, network or Mac setting is read.

use super::{has, label_of, labels, render};

#[test]
fn the_providers_scene_lists_set_up_providers_under_connected_and_the_rest_under_available() {
    let runtime = render("providers");
    let labels = labels(&runtime);
    for (key, label) in [
        ("settings-provider-anthropic-edit", "Edit Anthropic"),
        ("settings-provider-openai-edit", "Edit OpenAI"),
        (
            "settings-provider-openai-compatible-edit",
            "Edit OpenAI-compatible server",
        ),
        ("settings-provider-gemini-edit", "Set up Google Gemini"),
        ("settings-provider-xai-edit", "Set up xAI"),
    ] {
        assert_eq!(label_of(&labels, key).as_deref(), Some(label), "{key}");
    }
    assert!(has(&runtime, "settings-providers-connected"));
    assert!(has(&runtime, "settings-providers-available"));
    assert!(
        has(&runtime, "provider-logo-anthropic"),
        "each row leads with its logo"
    );
    assert!(!has(&runtime, "provider-dialog"));
}

#[test]
fn set_up_opens_the_providers_dialog_and_done_closes_it() {
    let mut runtime = render("providers");
    runtime.click("settings-provider-gemini-edit");
    runtime.frame(1.0 / 60.0);
    for key in [
        "provider-dialog",
        "provider-key",
        "provider-address",
        "provider-done",
    ] {
        assert!(has(&runtime, key), "{key}");
    }
    runtime.click("provider-done");
    runtime.frame(1.0 / 60.0);
    assert!(!has(&runtime, "provider-dialog"));
}

#[test]
fn the_dialog_scene_asks_for_the_key_a_company_needs() {
    let runtime = render("provider-dialog");
    assert!(has(&runtime, "provider-dialog"));
    assert!(has(&runtime, "provider-key") && has(&runtime, "provider-address"));
    assert!(
        has(&runtime, "provider-key-get"),
        "the link to where keys are made"
    );
    assert!(
        !has(&runtime, "provider-key-status"),
        "nothing to say of a key not typed"
    );
}

#[test]
fn the_transcription_scene_shows_the_provider_and_language_selects_and_transcribe_all() {
    let runtime = render("settings-transcription");
    for key in [
        "settings-transcription",
        "settings-transcription-provider-trigger",
        "settings-language-trigger",
        "transcription-get-models",
        "transcription-add-provider",
        "transcription-transcribe-all",
    ] {
        assert!(has(&runtime, key), "{key}");
    }
    // Apple's Model is picked, which has no Model select of its own.
    assert!(!has(&runtime, "settings-transcription-model-trigger"));
}

#[test]
fn the_summary_and_intelligence_scenes_show_their_provider_and_model_selects() {
    let summary = render("settings-summary");
    assert!(has(&summary, "settings-summary-provider-trigger"));
    assert!(
        has(&summary, "settings-summary-model-trigger"),
        "Anthropic is picked"
    );
    let intelligence = render("settings-intelligence");
    assert!(has(&intelligence, "settings-intelligence-provider-trigger"));
    assert!(
        !has(&intelligence, "settings-intelligence-model-trigger"),
        "none is picked"
    );
}
