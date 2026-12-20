//! Summaries on fixture state with scripted jobs: each state of the Summary tab, the queue's
//! rules, and which Transcripts are summarized without being asked (ADR 0007).

use super::Queued;
use super::view::{BY_KEY, PROGRESS_KEY, RETRY_KEY, SETTINGS_KEY, START_KEY, TEXT_KEY};
use crate::engines::harness::{
    has, name_of, pump, redraw, script, second_note, shown, start, text_of,
};
use crate::note::NoteTab;
use crate::note::actions::{BUTTON_KEY, SUMMARIZE_KEY};
use crate::providers::Providers;
use crate::transcription::scenes::transcribed;
use crate::{Crumble, fixture};
use crumble_notes::{NoteId, Track, TranscriptSegment};
use crumble_remote::Provider;
use crumble_store::ProviderSettings;
use crumble_summarize::Availability;
use rune::Runtime;
use std::time::Duration;

/// The Standup with a stored Transcript and no Summary, shown on its Summary tab.
fn transcript_only() -> (Runtime<Crumble>, NoteId) {
    let mut state = fixture::state(crate::engines::harness::now());
    let Some((id, began)) = transcribed(&mut state) else {
        panic!("the Standup's Transcript");
    };
    state.sync_note(began);
    state.note.tab = Some(NoteTab::Summary);
    (start(state), id)
}

fn summarized(runtime: &Runtime<Crumble>) -> usize {
    script(&runtime.state)
        .summarized
        .lock()
        .map_or(0, |ran| ran.len())
}

/// A second Note, a Quick note, with a Transcript that has speech.
fn second_with_transcript(runtime: &mut Runtime<Crumble>) -> NoteId {
    let id = second_note(runtime);
    let segments = [TranscriptSegment {
        track: Track::Mic,
        start: Duration::from_secs(1),
        end: Duration::from_secs(3),
        text: "Something was said.".to_owned(),
    }];
    let now = crate::engines::harness::now().into();
    if let Err(error) = runtime.state.notes.set_transcript(
        &id,
        "apple",
        "Apple SpeechAnalyzer",
        "en_US",
        &segments,
        now,
    ) {
        panic!("a Transcript: {error}");
    }
    id
}

#[test]
fn a_transcript_no_job_took_offers_to_summarize_it() {
    let (mut runtime, id) = transcript_only();
    assert_eq!(
        name_of(&runtime, START_KEY).as_deref(),
        Some("Summarize with Apple, on this Mac")
    );
    runtime.click(START_KEY);
    assert!(pump(&mut runtime, |r| shown(r).summary.is_some()));
    assert!(has(&runtime, TEXT_KEY), "the Summary shows as Markdown");
    assert!(!has(&runtime, START_KEY));
    assert!(
        text_of(&runtime, BY_KEY).is_some_and(|by| by.starts_with("Summarized by Apple")),
        "it says who made it"
    );
    assert_eq!(summarized(&runtime), 1);
    assert!(!runtime.state.summarization.busy(&id));
}

#[test]
fn a_job_shows_its_progress_and_a_waiting_note_says_so() {
    let (mut runtime, id) = transcript_only();
    let other = second_with_transcript(&mut runtime);
    script(&runtime.state).hold();
    runtime.state.summarize(id.clone(), None);
    runtime.state.summarize(other.clone(), None);
    assert!(pump(&mut runtime, |r| r
        .state
        .summarization
        .job(&id)
        .is_some_and(|job| job.fraction == Some(0.5))));
    assert!(has(&runtime, PROGRESS_KEY));
    assert!(runtime.state.summarization.job(&other).is_none());
    assert!(runtime.state.summarization.busy(&other), "it waits");
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| r
        .state
        .summarization
        .job(&other)
        .is_some()));
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| !r.state.summarization.busy(&other)));
    assert_eq!(summarized(&runtime), 2);
}

#[test]
fn a_failed_summary_says_why_and_try_again_asks_the_same_provider() {
    let (mut runtime, id) = transcript_only();
    if let Ok(mut next) = script(&runtime.state).summaries.lock() {
        next.push_back(Err(anyhow::anyhow!("The model is busy.")));
    }
    runtime.state.summarize(id, Some(Provider::Apple));
    assert!(pump(&mut runtime, |r| has(r, RETRY_KEY)));
    assert_eq!(
        text_of(&runtime, crate::transcription::view::STATUS_KEY).as_deref(),
        Some("The model is busy.")
    );
    runtime.click(RETRY_KEY);
    assert!(pump(&mut runtime, |r| shown(r).summary.is_some()));
    assert!(!has(&runtime, RETRY_KEY));
}

#[test]
fn with_no_summary_model_the_tab_points_to_settings() {
    let (mut runtime, _) = transcript_only();
    runtime.state.settings.models.apple = Availability::Unavailable;
    redraw(&mut runtime);
    assert!(has(&runtime, SETTINGS_KEY));
    assert!(!has(&runtime, START_KEY));
}

#[test]
fn summarize_again_with_runs_the_provider_picked_in_the_menu() {
    let (mut runtime, id) = transcript_only();
    runtime.state.providers = Providers::fixture(&[Provider::OpenAi]);
    runtime.click(BUTTON_KEY);
    runtime.click(SUMMARIZE_KEY);
    assert!(has(&runtime, &format!("{SUMMARIZE_KEY}-apple")));
    runtime.click(&format!("{SUMMARIZE_KEY}-openai"));
    assert!(pump(&mut runtime, |r| summarized(r) == 1
        && !r.state.summarization.busy(&id)));
    let providers: Vec<Provider> = match script(&runtime.state).summarized.lock() {
        Ok(ran) => ran.iter().map(|ran| ran.provider).collect(),
        Err(_) => panic!("the script's record"),
    };
    assert_eq!(providers, [Provider::OpenAi]);
}

#[test]
fn a_note_that_leaves_the_queue_is_not_summarized_and_a_cancelled_answer_is_dropped() {
    let (mut runtime, id) = transcript_only();
    let other = second_with_transcript(&mut runtime);
    script(&runtime.state).hold();
    runtime.state.summarize(id.clone(), None);
    runtime.state.summarize(other.clone(), None);
    runtime.state.cancel_summary(&other);
    runtime.state.cancel_summary(&id);
    assert!(
        runtime.state.summarization.running.is_some(),
        "its thread still runs"
    );
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| r
        .state
        .summarization
        .running
        .is_none()));
    redraw(&mut runtime);
    assert!(shown(&runtime).summary.is_none(), "the answer was dropped");
    assert_eq!(summarized(&runtime), 1, "the one that left never ran");
}

#[test]
fn only_a_summary_model_on_this_mac_gets_older_transcripts_unasked() {
    let (mut runtime, id) = transcript_only();
    script(&runtime.state).hold();
    runtime.state.summarize_unsummarized();
    assert!(
        runtime.state.summarization.busy(&id),
        "Apple's Model runs on this Mac"
    );
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| !r.state.summarization.busy(&id)));

    // A company's Model would be sent the text: it waits for the user to ask.
    let other = second_with_transcript(&mut runtime);
    runtime.state.providers = Providers::fixture(&[Provider::OpenAi]);
    runtime
        .state
        .store
        .set_summary_provider(Provider::OpenAi.id());
    runtime.state.summarize_unsummarized();
    assert!(!runtime.state.summarization.busy(&other));

    // A server on this Mac is as local as Apple's Model.
    let settings = ProviderSettings {
        base_url: Some("http://localhost:8000/v1".to_owned()),
        summary_model: Some("local-model".to_owned()),
        ..ProviderSettings::default()
    };
    runtime
        .state
        .store
        .set_provider(Provider::OpenAiCompatible.id(), settings);
    runtime
        .state
        .store
        .set_summary_provider(Provider::OpenAiCompatible.id());
    script(&runtime.state).hold();
    runtime.state.summarize_unsummarized();
    assert!(runtime.state.summarization.busy(&other));
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| !r.state.summarization.busy(&other)));
}

#[test]
fn a_backlog_entry_is_dropped_at_its_turn_when_its_address_is_no_longer_local() {
    let (mut runtime, id) = transcript_only();
    runtime.state.providers = Providers::fixture(&[Provider::OpenAi]);
    runtime.state.summarization.queue.push_back(Queued {
        note: id.clone(),
        provider: Some(Provider::OpenAi),
        backlog: true,
    });
    runtime.state.next_summary();
    assert!(runtime.state.summarization.queue.is_empty());
    assert!(runtime.state.summarization.running.is_none());
    assert_eq!(summarized(&runtime), 0, "nothing was sent");
    // The user asking for the same Provider is another matter.
    runtime.state.summarize(id.clone(), Some(Provider::OpenAi));
    assert!(pump(&mut runtime, |r| summarized(r) == 1));
}

#[test]
fn a_note_whose_summary_failed_is_not_summarized_again_unasked() {
    let (mut runtime, id) = transcript_only();
    let failure = super::Failure {
        message: "no".to_owned(),
        asked: None,
        ran: Provider::Apple,
    };
    runtime
        .state
        .summarization
        .failed
        .insert(id.clone(), failure);
    runtime.state.summarize_unsummarized();
    assert!(!runtime.state.summarization.busy(&id));
    runtime
        .state
        .forget_failures(Provider::Apple, Some(crumble_remote::Job::Summary));
    runtime.state.summarize_unsummarized();
    assert!(runtime.state.summarization.busy(&id));
}

#[test]
fn a_new_transcript_replaces_the_summary_with_a_new_one() {
    let (mut runtime, id) = transcript_only();
    runtime.click(START_KEY);
    assert!(pump(&mut runtime, |r| shown(r).summary.is_some()));
    if let Ok(mut next) = script(&runtime.state).transcripts.lock() {
        next.push_back(Ok(vec![crate::engines::harness::heard(
            1,
            "A different talk.",
        )]));
    }
    runtime.state.transcribe(id, Some(Provider::Apple), true);
    assert!(pump(&mut runtime, |r| summarized(r) == 2
        && r.state.summarization.running.is_none()));
    assert!(shown(&runtime).summary.is_some());
}

#[test]
fn a_failed_summary_shows_its_error_above_the_one_the_note_already_had() {
    let (mut runtime, id) = transcript_only();
    runtime.click(START_KEY);
    assert!(pump(&mut runtime, |r| shown(r).summary.is_some()));
    if let Ok(mut next) = script(&runtime.state).summaries.lock() {
        next.push_back(Err(anyhow::anyhow!("The model is busy.")));
    }
    runtime.state.summarize(id, Some(Provider::Apple));
    assert!(pump(&mut runtime, |r| has(r, RETRY_KEY)));
    assert!(
        has(&runtime, TEXT_KEY),
        "the old Summary stays below the error"
    );
}

#[test]
fn a_summary_that_cannot_be_saved_fails_with_try_again() {
    let (mut runtime, id) = transcript_only();
    script(&runtime.state).hold();
    runtime.state.summarize(id.clone(), Some(Provider::Apple));
    assert!(pump(&mut runtime, |r| r
        .state
        .summarization
        .job(&id)
        .is_some()));
    // The Note's row goes behind the queue's back, so the answer has nowhere to be kept.
    let now = crate::engines::harness::now().into();
    if let Err(error) = runtime.state.notes.delete(&id, now) {
        panic!("deleting the Note: {error}");
    }
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| has(r, RETRY_KEY)));
    assert_eq!(
        text_of(&runtime, crate::transcription::view::STATUS_KEY).as_deref(),
        Some("Couldn't save the Summary.")
    );
    let failure = runtime.state.summarization.failed.get(&id);
    assert_eq!(
        failure.and_then(|failure| failure.asked),
        Some(Provider::Apple),
        "Try again asks the same Provider"
    );
}

#[test]
fn a_transcript_with_no_speech_is_not_summarized_and_has_no_summary_tab() {
    let (mut runtime, id) = crate::engines::harness::recorded();
    // The script's default Transcript has no segments.
    runtime.state.transcribe(id.clone(), None, true);
    assert!(pump(&mut runtime, |r| shown(r).transcript.is_some()
        && !r.state.transcription.busy(&id)));
    redraw(&mut runtime);
    assert!(!has(&runtime, "note-tab-summary"));
    assert!(has(&runtime, "note-tab-transcript"));
    assert_eq!(summarized(&runtime), 0);
}
