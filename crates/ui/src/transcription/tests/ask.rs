//! Who may receive a Recording's audio, and the questions asked before it goes: the consent
//! question, the replace question, and what the Note actions menu offers.

use super::{open_tab, saved_text, transcribed, with_remote};
use crate::engines::harness::{has, name_of, pump, redraw, script, second_note};
use crate::note::actions::{BUTTON_KEY, TRANSCRIBE_KEY};
use crate::transcription::ask::{
    CONSENT_CANCEL_KEY, CONSENT_SEND_KEY, REPLACE_CANCEL_KEY, REPLACE_CONFIRM_KEY,
};
use crate::transcription::view::START_KEY;
use crumble_remote::Provider;
use std::time::Duration;

#[test]
fn a_remote_model_is_asked_about_before_any_audio_leaves_the_mac() {
    let (mut runtime, id) = with_remote();
    runtime.state.transcribe(id.clone(), None, true);
    redraw(&mut runtime);
    assert!(has(&runtime, CONSENT_SEND_KEY), "the question is open");
    assert!(!runtime.state.transcription.busy(&id));
    assert_eq!(transcribed(&runtime), 0, "nothing was sent");

    runtime.click(CONSENT_CANCEL_KEY);
    assert!(!has(&runtime, CONSENT_SEND_KEY));
    assert!(!runtime.state.transcription.busy(&id));
    assert!(
        runtime.state.consent_for(Provider::OpenAi).is_some(),
        "still not agreed"
    );
    open_tab(&mut runtime);
    assert_eq!(
        name_of(&runtime, START_KEY).as_deref(),
        Some("Transcribe with OpenAI"),
        "the tab offers it again"
    );
}

#[test]
fn send_remembers_the_answer_and_transcribes() {
    let (mut runtime, id) = with_remote();
    runtime.state.transcribe(id.clone(), None, true);
    redraw(&mut runtime);
    runtime.click(CONSENT_SEND_KEY);
    assert!(pump(&mut runtime, |r| transcribed(r) == 1
        && !r.state.transcription.busy(&id)));
    let script = script(&runtime.state);
    let providers: Vec<Provider> = match script.transcribed.lock() {
        Ok(ran) => ran.iter().map(|ran| ran.provider).collect(),
        Err(_) => panic!("the script's record"),
    };
    assert_eq!(providers, [Provider::OpenAi]);
    assert!(
        runtime.state.consent_for(Provider::OpenAi).is_none(),
        "asked once"
    );
    // The same Model and host are not asked about again.
    let other = second_note(&mut runtime);
    runtime.state.transcribe(other, None, true);
    redraw(&mut runtime);
    assert!(!has(&runtime, CONSENT_SEND_KEY));
}

#[test]
fn consent_is_checked_again_on_the_jobs_turn() {
    let (mut runtime, id) = with_remote();
    runtime
        .state
        .transcription
        .queue
        .push_back((id.clone(), Provider::OpenAi));
    runtime.state.next_transcription();
    assert!(
        runtime.state.transcription.queue.is_empty(),
        "the turn came"
    );
    assert!(
        runtime.state.transcription.running.is_none(),
        "but no audio goes"
    );
    assert_eq!(transcribed(&runtime), 0);

    if let Some(consent) = runtime.state.consent_for(Provider::OpenAi) {
        runtime
            .state
            .store
            .add_audio_consent(Provider::OpenAi.id(), &consent.model, &consent.host);
    }
    runtime
        .state
        .queue_transcription(id.clone(), Provider::OpenAi);
    assert!(pump(&mut runtime, |r| transcribed(r) == 1));
}

#[test]
fn replacing_a_transcript_asks_first_and_then_may_ask_for_consent() {
    let (mut runtime, id) = with_remote();
    let now = crate::engines::harness::now().into();
    let segments = [crumble_notes::TranscriptSegment {
        track: crumble_notes::Track::Mic,
        start: Duration::from_secs(1),
        end: Duration::from_secs(2),
        text: "Old.".to_owned(),
    }];
    match runtime
        .state
        .notes
        .set_transcript(&id, "apple", "Apple", "en_US", &segments, now)
    {
        Ok(info) => runtime
            .state
            .note_changed(&id, |note| note.transcript = Some(info.clone())),
        Err(error) => panic!("a Transcript: {error}"),
    }
    runtime.state.transcribe_again(id.clone(), Provider::OpenAi);
    redraw(&mut runtime);
    assert!(has(&runtime, REPLACE_CONFIRM_KEY));
    runtime.click(REPLACE_CANCEL_KEY);
    assert!(!has(&runtime, REPLACE_CONFIRM_KEY) && !runtime.state.transcription.busy(&id));

    runtime.state.transcribe_again(id.clone(), Provider::OpenAi);
    redraw(&mut runtime);
    runtime.click(REPLACE_CONFIRM_KEY);
    assert!(!has(&runtime, REPLACE_CONFIRM_KEY));
    assert!(
        has(&runtime, CONSENT_SEND_KEY),
        "the consent question takes its place"
    );
    assert_eq!(transcribed(&runtime), 0);
    assert_eq!(
        saved_text(&mut runtime, &id),
        ["Old."],
        "the old one stays until the new one is made"
    );
}

#[test]
fn the_notes_menu_offers_the_providers_that_are_ready_to_transcribe() {
    let (mut runtime, _) = with_remote();
    runtime.click(BUTTON_KEY);
    runtime.click(TRANSCRIBE_KEY);
    assert!(has(&runtime, &format!("{TRANSCRIBE_KEY}-apple")));
    assert!(has(&runtime, &format!("{TRANSCRIBE_KEY}-openai")));
    assert!(
        !has(&runtime, &format!("{TRANSCRIBE_KEY}-local")),
        "not downloaded"
    );
}

#[test]
fn try_again_on_a_remote_model_asks_for_consent_too() {
    let (mut runtime, id) = with_remote();
    let failure = crate::transcription::Failure::Transcribe {
        message: Some("The server said no.".to_owned()),
        provider: Provider::OpenAi,
    };
    runtime
        .state
        .transcription
        .failed
        .insert(id.clone(), failure);
    open_tab(&mut runtime);
    runtime.click(crate::transcription::view::RETRY_KEY);
    assert!(has(&runtime, CONSENT_SEND_KEY));
    assert_eq!(transcribed(&runtime), 0, "nothing was sent");
}
