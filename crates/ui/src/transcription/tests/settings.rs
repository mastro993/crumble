//! What Settings changes reach the Transcript jobs through: the address, Model and key the
//! `providers` area keeps for a Provider, Transcribe all, and the picks that forget a Provider's
//! failed Transcripts so they can be tried again. Every key here is made up and kept in memory,
//! the scripted jobs send nothing anywhere, and a key check reaches only a server on this Mac.

use super::transcribed;
use crate::Crumble;
use crate::engines::harness::{has, pump, recorded, redraw, script, second_note};
use crate::engines::script::Ran;
use crate::providers::Providers;
use crate::settings::SettingsSection;
use crate::test_support::{Fake, settle, type_text};
use crate::transcription::Failure;
use crate::transcription::ask::CONSENT_SEND_KEY;
use crumble_notes::NoteId;
use crumble_remote::{Job, Listed, Provider};
use crumble_store::ProviderSettings;
use rune::Runtime;
use std::time::Duration;

/// An address off this Mac that no test reaches: the jobs here answer from a script.
const ADDRESS: &str = "https://speech.example.com/v1";
/// A made-up key in OpenAI's format, built at run time so secret scanners don't take it for a
/// real one.
fn openai_key() -> String {
    format!("sk-proj-{}", "made-up-".repeat(6))
}

/// A Transcript `provider` failed to make.
fn failed(provider: Provider) -> Failure {
    Failure::Transcribe {
        message: None,
        provider,
    }
}

/// The Standup and a Quick note, each with a finished Recording whose Transcript failed: the
/// Standup's with `first`, the Quick note's with `second`.
fn two_failed(first: Provider, second: Provider) -> (Runtime<Crumble>, NoteId, NoteId) {
    let (mut runtime, id) = recorded();
    let other = second_note(&mut runtime);
    let failures = &mut runtime.state.transcription.failed;
    failures.insert(id.clone(), failed(first));
    failures.insert(other.clone(), failed(second));
    (runtime, id, other)
}

/// Whether some element on screen draws `text`.
fn shows(runtime: &Runtime<Crumble>, text: &str) -> bool {
    (runtime.elements().iter()).any(|element| element.text.as_deref() == Some(text))
}

#[test]
fn a_job_reads_its_providers_address_model_and_key_from_the_providers_area() {
    let (mut runtime, id) = recorded();
    let s = &mut runtime.state;
    // As the Provider dialog and Settings › Transcription leave them.
    if let Err(error) = s.save_key(Provider::OpenAi, " sk-made-up ", Listed::default()) {
        panic!("keep the key: {error}");
    }
    s.set_provider_address(Provider::OpenAi, ADDRESS);
    s.set_provider_model(Provider::OpenAi, Job::Transcription, "whisper-made-up");
    s.store.set_transcription_provider(Provider::OpenAi.id());
    // Agreed for that Model at that host only: a job that read another address or Model would
    // ask again instead of running.
    s.store
        .add_audio_consent("openai", "whisper-made-up", "speech.example.com");
    assert_eq!(
        s.saved_key(Provider::OpenAi),
        Ok(Some("sk-made-up".to_owned())),
        "the job's key is the one the dialog kept"
    );

    s.transcribe(id.clone(), None, true);
    assert!(pump(&mut runtime, |r| !r.state.transcription.busy(&id)));
    assert!(!has(&runtime, CONSENT_SEND_KEY), "nothing to ask");
    assert_eq!(transcribed(&runtime), 1);
    let script = script(&runtime.state);
    let ran = script.transcribed.lock().map(|ran| ran.clone()).ok();
    let wanted = Ran {
        provider: Provider::OpenAi,
        model: "whisper-made-up".to_owned(),
    };
    assert_eq!(ran, Some(vec![wanted]));
}

#[test]
fn transcribe_all_in_settings_counts_the_untranscribed_recordings_and_queues_them() {
    let (mut runtime, id) = recorded();
    let other = second_note(&mut runtime);
    runtime.state.open_settings(SettingsSection::Transcription);
    // The Quick note's Recording was stored behind the page's back.
    runtime.state.transcription.untranscribed = None;
    redraw(&mut runtime);
    assert!(shows(&runtime, "2 Recordings have no Transcript."));

    script(&runtime.state).hold();
    runtime.click("transcription-transcribe-all");
    let queued = &runtime.state.transcription;
    assert!(queued.busy(&id) && queued.busy(&other), "both are queued");
    redraw(&mut runtime);
    assert!(
        shows(&runtime, "Every Recording has a Transcript."),
        "a queued Recording no longer counts"
    );
    script(&runtime.state).release();
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| {
        !r.state.transcription.busy(&id) && !r.state.transcription.busy(&other)
    }));
    assert_eq!(transcribed(&runtime), 2);
}

#[test]
fn a_key_kept_in_the_provider_dialog_forgets_that_providers_failed_transcripts_only() {
    let fake = Fake::start(200, Duration::ZERO);
    let (mut runtime, id, other) = two_failed(Provider::OpenAi, Provider::Apple);
    let s = &mut runtime.state;
    s.providers = Providers::fixture(&[]);
    // Straight to the server on this Mac, saved as the store keeps it, which forgets nothing.
    let settings = ProviderSettings {
        base_url: Some(fake.address.clone()),
        ..s.store.provider(Provider::OpenAi.id())
    };
    s.store.set_provider(Provider::OpenAi.id(), settings);
    s.open_settings(SettingsSection::Providers);
    redraw(&mut runtime);

    runtime.click("settings-provider-openai-edit");
    runtime.click("provider-key");
    let key = openai_key();
    type_text(&mut runtime, &key);
    runtime.frame(0.5);
    settle(&mut runtime, |r| {
        r.state.saved_key(Provider::OpenAi) == Ok(Some(key.clone()))
    });
    let failures = &runtime.state.transcription.failed;
    assert!(!failures.contains_key(&id), "OpenAI's may be tried again");
    assert!(failures.contains_key(&other), "Apple's stays");

    // Remove forgets them too.
    let failures = &mut runtime.state.transcription.failed;
    failures.insert(id.clone(), failed(Provider::OpenAi));
    runtime.click("provider-key-remove");
    assert_eq!(runtime.state.saved_key(Provider::OpenAi), Ok(None));
    let failures = &runtime.state.transcription.failed;
    assert!(!failures.contains_key(&id) && failures.contains_key(&other));
}

#[test]
fn use_on_a_local_model_or_apples_forgets_the_failed_transcripts_of_the_model_it_replaces() {
    let (mut runtime, id, other) = two_failed(Provider::Apple, Provider::OpenAi);
    runtime.state.open_settings(SettingsSection::LocalModels);
    redraw(&mut runtime);

    runtime.click("local-model-use-whisper-medium");
    let picked = runtime.state.picked_provider(Job::Transcription);
    assert_eq!(picked, Some(Provider::Local));
    let failures = &runtime.state.transcription.failed;
    assert!(!failures.contains_key(&id), "Apple's may be tried again");
    assert!(failures.contains_key(&other), "OpenAI's stays");

    let failures = &mut runtime.state.transcription.failed;
    failures.insert(id.clone(), failed(Provider::Local));
    runtime.click("local-model-use-apple");
    let picked = runtime.state.picked_provider(Job::Transcription);
    assert_eq!(picked, Some(Provider::Apple));
    let failures = &runtime.state.transcription.failed;
    assert!(
        !failures.contains_key(&id),
        "the Local Model's may be tried again"
    );
    assert!(failures.contains_key(&other));
}
