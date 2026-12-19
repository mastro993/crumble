//! The Transcript queue: one job at a time, a Note leaving it, a cancelled job's answer, and the
//! hooks Settings calls.

use super::{saved_text, transcribed, with_remote};
use crate::Crumble;
use crate::engines::harness::{has, heard, pump, recorded, redraw, script, second_note};
use crate::transcription::Failure;
use crate::transcription::ask::CONSENT_SEND_KEY;
use crumble_notes::NoteId;
use crumble_remote::{Job, Provider};
use rune::Runtime;
use rune::machine::Seq;

/// A queue of two Notes on a script that holds its jobs.
fn held_pair() -> (Runtime<Crumble>, NoteId, NoteId) {
    let (mut runtime, first) = recorded();
    let second = second_note(&mut runtime);
    script(&runtime.state).hold();
    runtime.state.transcribe(first.clone(), None, true);
    runtime.state.transcribe(second.clone(), None, true);
    (runtime, first, second)
}

#[test]
fn one_job_runs_at_a_time_first_come_first() {
    let (mut runtime, first, second) = held_pair();
    assert!(runtime.state.transcription.job(&first).is_some());
    assert!(runtime.state.transcription.job(&second).is_none());
    assert!(runtime.state.transcription.busy(&second), "it waits");
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| r
        .state
        .transcription
        .job(&second)
        .is_some()));
    assert!(!runtime.state.transcription.busy(&first));
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| !r.state.transcription.busy(&second)));
    assert_eq!(transcribed(&runtime), 2);
}

#[test]
fn a_note_that_leaves_the_queue_is_never_transcribed() {
    let (mut runtime, first, second) = held_pair();
    runtime.state.cancel_transcription(&second);
    assert!(!runtime.state.transcription.busy(&second));
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| !r.state.transcription.busy(&first)));
    redraw(&mut runtime);
    assert_eq!(transcribed(&runtime), 1);
    assert!(runtime.state.transcription.running.is_none());
}

#[test]
fn a_cancelled_jobs_answer_is_dropped_and_it_holds_the_slot_until_it_ends() {
    let (mut runtime, first, second) = held_pair();
    if let Ok(mut next) = script(&runtime.state).transcripts.lock() {
        next.push_front(Ok(vec![heard(1, "Not wanted.")]));
    }
    runtime.state.cancel_transcription(&first);
    assert!(
        !runtime.state.transcription.busy(&first),
        "the Note no longer waits"
    );
    assert!(
        runtime.state.transcription.running.is_some(),
        "its thread still runs"
    );
    assert!(
        runtime.state.transcription.job(&second).is_none(),
        "so the next one waits"
    );
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| r
        .state
        .transcription
        .job(&second)
        .is_some()));
    assert!(
        saved_text(&mut runtime, &first).is_empty(),
        "its answer was dropped"
    );
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| !r.state.transcription.busy(&second)));
}

#[test]
fn an_answer_from_an_older_attempt_changes_nothing() {
    let (mut runtime, first, _) = held_pair();
    let mut other = Seq::default();
    other.next();
    let stale = other.next();
    let made = crate::transcription::job::Made {
        provider: Provider::Apple,
        model: "Apple".to_owned(),
        locale: "en_US".to_owned(),
        result: Ok(vec![]),
    };
    let now = crate::engines::harness::now().into();
    assert!(!runtime.state.transcription_done(&first, stale, made, now));
    assert!(runtime.state.transcription.job(&first).is_some());
    script(&runtime.state).release();
    script(&runtime.state).release();
}

#[test]
fn forget_failures_clears_only_that_providers_failed_notes() {
    let (mut runtime, id) = recorded();
    let other = second_note(&mut runtime);
    let failed = |provider| Failure::Transcribe {
        message: None,
        provider,
    };
    runtime
        .state
        .transcription
        .failed
        .insert(id.clone(), failed(Provider::OpenAi));
    runtime
        .state
        .transcription
        .failed
        .insert(other.clone(), failed(Provider::Apple));
    runtime
        .state
        .forget_failures(Provider::OpenAi, Some(Job::Summary));
    assert!(
        runtime.state.transcription.failed.contains_key(&id),
        "another job's reset"
    );
    runtime
        .state
        .forget_failures(Provider::OpenAi, Some(Job::Transcription));
    assert!(!runtime.state.transcription.failed.contains_key(&id));
    assert!(
        runtime.state.transcription.failed.contains_key(&other),
        "another Provider's stays"
    );
    runtime.state.forget_failures(Provider::Apple, None);
    assert!(runtime.state.transcription.failed.is_empty());
}

#[test]
fn transcribe_all_queues_every_untranscribed_recording_and_counts_them() {
    let (mut runtime, id) = recorded();
    let other = second_note(&mut runtime);
    runtime.state.transcription.untranscribed = None;
    runtime.state.poll_transcription();
    assert_eq!(runtime.state.untranscribed_count(), 2);
    script(&runtime.state).hold();
    runtime.state.transcribe_untranscribed();
    assert!(runtime.state.transcription.busy(&id) && runtime.state.transcription.busy(&other));
    script(&runtime.state).release();
    script(&runtime.state).release();
    assert!(pump(&mut runtime, |r| {
        !r.state.transcription.busy(&id) && !r.state.transcription.busy(&other)
    }));
    runtime.state.poll_transcription();
    assert_eq!(runtime.state.untranscribed_count(), 0);
}

#[test]
fn transcribe_all_asks_once_for_a_remote_model_and_sends_nothing_before_the_answer() {
    let (mut runtime, id) = with_remote();
    let other = second_note(&mut runtime);
    runtime.state.transcribe_untranscribed();
    redraw(&mut runtime);
    assert!(has(&runtime, CONSENT_SEND_KEY));
    assert!(runtime.elements().iter().any(|e| {
        e.text
            .as_deref()
            .is_some_and(|t| t.contains("Send 2 Recordings to OpenAI?"))
            || e.accessible_name.as_deref() == Some("Send 2 Recordings to OpenAI?")
    }));
    assert!(!runtime.state.transcription.busy(&id) && !runtime.state.transcription.busy(&other));
    assert_eq!(transcribed(&runtime), 0);
}

#[test]
fn a_saved_length_never_opens_the_consent_question_from_a_background_save() {
    let (mut runtime, id) = super::stopped_unsaved();
    runtime.state.provider_reads =
        crate::provider_reads::ProviderReads::fixture(&[Provider::OpenAi]);
    runtime
        .state
        .store
        .set_transcription_provider(Provider::OpenAi.id());
    let now = crate::engines::harness::now();
    if let Err(error) = runtime.state.notes.set_recording_started(&id, now.into()) {
        panic!("start the Recording again: {error}");
    }
    runtime.state.save_note(now.into());
    redraw(&mut runtime);
    assert!(!has(&runtime, CONSENT_SEND_KEY), "nobody asked for it");
    assert!(!runtime.state.transcription.busy(&id));
    assert_eq!(super::transcribed(&runtime), 0, "nothing was sent");
}

#[test]
fn a_stop_that_queues_nothing_still_counts_for_transcribe_all() {
    let (mut runtime, _) = super::stopped_unsaved();
    runtime.state.poll_transcription();
    let before = runtime.state.untranscribed_count();
    let now = crate::engines::harness::now();
    let id = crate::engines::harness::shown(&runtime).id;
    if let Err(error) = runtime.state.notes.set_recording_started(&id, now.into()) {
        panic!("start the Recording again: {error}");
    }
    // A remote Model nobody agreed to: the saved length queues nothing.
    runtime.state.provider_reads =
        crate::provider_reads::ProviderReads::fixture(&[Provider::OpenAi]);
    runtime
        .state
        .store
        .set_transcription_provider(Provider::OpenAi.id());
    runtime.state.save_note(now.into());
    runtime.state.poll_transcription();
    assert_eq!(
        runtime.state.untranscribed_count(),
        before + 1,
        "the stored Recording waits for Transcribe all"
    );
}
