//! Transcripts on fixture state with scripted jobs: what Stop starts, what the Transcript tab
//! shows in each state, who may receive audio, and how the queue treats a Note's job. The jobs
//! run on Rune's task pool and answer from a script; no test reaches Swift, a worker, the
//! Keychain or the network.

use super::view::{
    BY_KEY, EMPTY_KEY, LOCAL_MODELS_KEY, PROGRESS_KEY, RETRY_KEY, SETTINGS_KEY, START_KEY,
    STATUS_KEY, TAB_KEY, time_key,
};
use super::{Failure, Stage};

use crate::Crumble;
use crate::engines::harness::{
    has, heard, later, name_of, on_standup, pump, recorded, redraw, script, second_note, shown,
    text_of,
};
use crate::note::NoteTab;
use crate::provider_reads::ProviderReads;
use crate::recording::controls::{RECORD_KEY, STOP_KEY};
use crumble_notes::NoteId;
use crumble_remote::Provider;
use rune::Runtime;
use std::time::{Duration, SystemTime};

mod ask;
mod queue;

pub(super) fn open_tab(runtime: &mut Runtime<Crumble>) {
    runtime.state.note.tab = Some(NoteTab::Transcript);
    redraw(runtime);
}

pub(super) fn transcribed(runtime: &Runtime<Crumble>) -> usize {
    script(&runtime.state)
        .transcribed
        .lock()
        .map_or(0, |ran| ran.len())
}

pub(super) fn saved_text(runtime: &mut Runtime<Crumble>, id: &NoteId) -> Vec<String> {
    match runtime.state.notes.transcript(id) {
        Ok(segments) => segments.into_iter().map(|segment| segment.text).collect(),
        Err(error) => panic!("read the Transcript: {error}"),
    }
}

/// The Standup recorded, and a remote Transcription Model with a key picked and not agreed to.
pub(super) fn with_remote() -> (Runtime<Crumble>, NoteId) {
    let (mut runtime, id) = recorded();
    runtime.state.provider_reads = ProviderReads::fixture(&[Provider::OpenAi]);
    runtime
        .state
        .store
        .set_transcription_provider(Provider::OpenAi.id());
    (runtime, id)
}

#[test]
fn stop_transcribes_the_recording_and_then_summarizes_the_transcript() {
    let mut runtime = on_standup();
    if let Ok(mut next) = script(&runtime.state).transcripts.lock() {
        next.push_back(Ok(vec![heard(2, "Let us start the demo.")]));
    }
    runtime.click(RECORD_KEY);
    later(&mut runtime, 12);
    runtime.click(STOP_KEY);
    assert!(
        pump(&mut runtime, |r| shown(r).summary.is_some()),
        "a Summary follows the Transcript"
    );
    let id = shown(&runtime).id;
    assert_eq!(saved_text(&mut runtime, &id), ["Let us start the demo."]);
    let ran = script(&runtime.state);
    let (transcripts, summaries) = (ran.transcribed.lock(), ran.summarized.lock());
    let (Ok(transcripts), Ok(summaries)) = (transcripts, summaries) else {
        panic!("the script's record");
    };
    assert_eq!(transcripts.len(), 1);
    assert_eq!(transcripts[0].provider, Provider::Apple);
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].provider, Provider::Apple);
}

/// The Standup's Note, stopped after its Recording was deleted behind the view, so its length
/// could not be stored.
fn stopped_unsaved() -> (Runtime<Crumble>, NoteId) {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    let id = shown(&runtime).id;
    if let Err(error) = runtime
        .state
        .notes
        .delete_recording(&id, crate::engines::harness::now().into())
    {
        panic!("delete the Recording: {error}");
    }
    later(&mut runtime, 5);
    runtime.click(STOP_KEY);
    (runtime, id)
}

#[test]
fn a_length_that_failed_to_save_is_transcribed_once_it_is_stored() {
    let (mut runtime, id) = stopped_unsaved();
    assert!(runtime.state.note.has_unsaved_recording(&id));
    assert!(
        !runtime.state.transcription.busy(&id),
        "nothing to read yet"
    );
    assert!(runtime.state.transcription.after_save.contains(&id));
    let now = crate::engines::harness::now();
    if let Err(error) = runtime.state.notes.set_recording_started(&id, now.into()) {
        panic!("start the Recording again: {error}");
    }
    runtime.state.save_note(now.into());
    redraw(&mut runtime);
    assert!(
        pump(&mut runtime, |r| shown(r).transcript.is_some()),
        "stored, so transcribed"
    );
    assert_eq!(transcribed(&runtime), 1);
    assert!(!runtime.state.transcription.after_save.contains(&id));
}

#[test]
fn quitting_and_closing_leave_a_recording_for_the_user_to_ask_for() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    later(&mut runtime, 4);
    let ended = SystemTime::from(crate::engines::harness::now()) + Duration::from_secs(5);
    let stopped = runtime.state.stop_recording(ended);
    assert!(stopped.is_some(), "the Recording is stored");
    let id = shown(&runtime).id;
    assert!(!runtime.state.transcription.busy(&id));
    assert!(!runtime.state.transcription.after_save.contains(&id));
    assert_eq!(transcribed(&runtime), 0);
    open_tab(&mut runtime);
    assert_eq!(
        name_of(&runtime, START_KEY).as_deref(),
        Some("Transcribe with Apple, on this Mac"),
        "the tab offers it"
    );
}

#[test]
fn deleting_the_recording_before_the_length_saves_transcribes_nothing() {
    let (mut runtime, id) = stopped_unsaved();
    runtime.state.cancel_transcription(&id);
    runtime.state.note.forget_unsaved_recording(&id);
    assert!(!runtime.state.transcription.after_save.contains(&id));
    assert_eq!(transcribed(&runtime), 0);
}

#[test]
fn the_tab_shows_each_state_of_a_job() {
    let (mut runtime, id) = recorded();
    open_tab(&mut runtime);
    assert_eq!(
        name_of(&runtime, START_KEY).as_deref(),
        Some("Transcribe with Apple, on this Mac")
    );
    assert_eq!(
        text_of(&runtime, STATUS_KEY).as_deref(),
        Some("Not transcribed yet")
    );

    script(&runtime.state).hold();
    runtime.state.transcribe(id.clone(), None, true);
    assert!(pump(&mut runtime, |r| {
        r.state
            .transcription
            .job(&id)
            .is_some_and(|job| job.stage == Stage::Transcribing(0.5))
            && has(r, PROGRESS_KEY)
    }));
    assert_eq!(
        text_of(&runtime, STATUS_KEY).as_deref(),
        Some("Transcribing… 50%")
    );
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| !r.state.transcription.busy(&id)));
    assert!(!has(&runtime, PROGRESS_KEY));
    assert!(
        has(&runtime, EMPTY_KEY),
        "an empty Transcript says no speech was heard"
    );
    assert_eq!(
        text_of(&runtime, EMPTY_KEY).as_deref(),
        Some("No speech was heard.")
    );
    assert_eq!(
        text_of(&runtime, BY_KEY).as_deref(),
        Some("Transcribed by Apple, on this Mac")
    );
}

#[test]
fn a_waiting_note_says_so_and_a_done_one_lists_its_lines() {
    let (mut runtime, first) = recorded();
    let second = second_note(&mut runtime);
    script(&runtime.state).hold();
    if let Ok(mut next) = script(&runtime.state).transcripts.lock() {
        next.push_back(Ok(vec![heard(3, "First line.")]));
        next.push_back(Ok(vec![heard(65, "Second line.")]));
    }
    runtime.state.transcribe(second.clone(), None, true);
    runtime.state.transcribe(first.clone(), None, true);
    open_tab(&mut runtime);
    assert_eq!(
        text_of(&runtime, STATUS_KEY).as_deref(),
        Some("Waiting to transcribe…")
    );
    // A Transcript with speech queues its Summary, which the held script holds too.
    script(&runtime.state).open();
    assert!(pump(&mut runtime, |r| !r.state.transcription.busy(&first)));
    assert_eq!(saved_text(&mut runtime, &second), ["First line."]);
    assert!(has(&runtime, &super::view::line_key(0)));
    assert_eq!(
        name_of(&runtime, &time_key(0)).as_deref(),
        Some("Play from 1:05")
    );
    assert!(has(&runtime, TAB_KEY));
}

#[test]
fn a_failed_job_says_why_and_try_again_runs_it_again() {
    let (mut runtime, id) = recorded();
    let failure = Failure::Transcribe {
        message: Some("The server said no.".to_owned()),
        provider: Provider::Apple,
    };
    if let Ok(mut next) = script(&runtime.state).transcripts.lock() {
        next.push_back(Err(failure));
        next.push_back(Ok(vec![heard(1, "Back again.")]));
    }
    runtime.state.transcribe(id.clone(), None, true);
    open_tab(&mut runtime);
    assert!(pump(&mut runtime, |r| has(r, RETRY_KEY)));
    assert_eq!(
        text_of(&runtime, STATUS_KEY).as_deref(),
        Some("The server said no.")
    );
    runtime.click(RETRY_KEY);
    assert!(pump(&mut runtime, |r| shown(r).transcript.is_some()));
    assert!(!has(&runtime, RETRY_KEY));
    assert_eq!(transcribed(&runtime), 2);
}

#[test]
fn a_language_this_mac_cannot_transcribe_offers_no_retry() {
    let (mut runtime, id) = recorded();
    let language = "Klingon".to_owned();
    if let Ok(mut next) = script(&runtime.state).transcripts.lock() {
        next.push_back(Err(Failure::Unsupported { language }));
    }
    runtime.state.transcribe(id, None, true);
    open_tab(&mut runtime);
    assert!(pump(&mut runtime, |r| has(r, STATUS_KEY)
        && !has(r, PROGRESS_KEY)));
    assert!(
        text_of(&runtime, STATUS_KEY).is_some_and(|text| text.contains("Klingon")),
        "it names the language"
    );
    assert!(!has(&runtime, RETRY_KEY));
}

#[test]
fn a_model_that_is_not_ready_points_to_settings_instead_of_offering_to_transcribe() {
    let (mut runtime, _) = recorded();
    runtime
        .state
        .store
        .set_transcription_provider(Provider::Local.id());
    open_tab(&mut runtime);
    assert!(
        has(&runtime, LOCAL_MODELS_KEY),
        "a Local Model not downloaded"
    );
    assert!(!has(&runtime, START_KEY));

    runtime
        .state
        .store
        .set_transcription_provider(Provider::Gemini.id());
    redraw(&mut runtime);
    assert!(has(&runtime, SETTINGS_KEY), "a company with no key");
    assert!(!has(&runtime, START_KEY));
}

#[test]
fn a_transcript_line_seeks_the_player() {
    let (mut runtime, id) = recorded();
    if let Ok(mut next) = script(&runtime.state).transcripts.lock() {
        next.push_back(Ok(vec![heard(5, "Early."), heard(125, "Later.")]));
    }
    runtime.state.transcribe(id.clone(), None, true);
    open_tab(&mut runtime);
    assert!(pump(&mut runtime, |r| has(r, &time_key(1))));
    runtime.click(&time_key(1));
    assert_eq!(
        runtime
            .state
            .note
            .playback
            .as_ref()
            .map(|player| player.position),
        Some(Duration::from_secs(125))
    );
}

#[test]
fn the_download_of_apples_speech_model_shows_its_percent() {
    let (mut runtime, id) = recorded();
    script(&runtime.state).hold();
    runtime.state.transcribe(id.clone(), None, true);
    open_tab(&mut runtime);
    // The job has begun and waits at the gate, so it reports nothing more.
    assert!(pump(&mut runtime, |r| r
        .state
        .transcription
        .job(&id)
        .is_some_and(|job| job.stage == Stage::Transcribing(0.5))));
    // The script never downloads a model, so the job's stage is set as the job would report it.
    let stage = Stage::Downloading {
        language: "English (United States)".to_owned(),
        fraction: 0.42,
    };
    let attempt = match runtime.state.transcription.running.as_ref() {
        Some(job) => job.attempt,
        None => panic!("the job runs"),
    };
    assert!(
        runtime.state.transcription_stage(&id, attempt, stage),
        "the shown Note's stage changed"
    );
    redraw(&mut runtime);
    assert_eq!(
        text_of(&runtime, STATUS_KEY).as_deref(),
        Some("Downloading the speech model for English (United States)… 42%")
    );
    assert!(has(&runtime, PROGRESS_KEY));
    script(&runtime.state).open();
    assert!(pump(&mut runtime, |r| !r.state.transcription.busy(&id)));
}

#[test]
fn each_failure_says_what_went_wrong_in_a_sentence() {
    let said = |failure: Failure| failure.message();
    assert_eq!(
        said(Failure::Download),
        "Couldn't download the speech model."
    );
    assert_eq!(
        said(Failure::Save {
            provider: Provider::Apple
        }),
        "Couldn't save the Transcript."
    );
    assert_eq!(
        said(Failure::Transcribe {
            message: None,
            provider: Provider::Apple
        }),
        "Couldn't transcribe this recording."
    );
    assert_eq!(
        Failure::Save {
            provider: Provider::OpenAi
        }
        .provider(),
        Provider::OpenAi,
        "Try again uses the Provider that failed"
    );
}
