//! Recording on fixture state with no audio devices: what Record, Stop, quitting and closing do
//! to the Note and what the window shows meanwhile. The clock is pinned and moved by hand.

use super::controls::{
    ELAPSED_KEY, EMPTY_RECORD_KEY, FAILED_KEY, MIC_BUTTON_KEY, MIC_LINE_KEY, PLAY_KEY, RECORD_KEY,
    STOP_KEY, SYSTEM_BUTTON_KEY, SYSTEM_LINE_KEY,
};
use super::{Audio, Target};
use crate::note::Subject;
use crate::route::Route;
use crate::test_support::now;
use crate::{Crumble, SIZE, fixture};
use chrono::{DateTime, Utc};
use crumble_audio::Access;
use crumble_eventkit::Event;
use crumble_notes::NoteId;
use rune::privacy::SystemSettingsPane;
use rune::{CloseResponse, Env, QuitReason, QuitResponse, Runtime};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

fn event(state: &Crumble, id: &str) -> Rc<Event> {
    match state.agenda.events.events().iter().find(|e| e.id == id) {
        Some(event) => event.clone(),
        None => panic!("no fixture Event {id}"),
    }
}

fn start(state: Crumble) -> Runtime<Crumble> {
    let mut runtime = crate::app()
        .with_state(state)
        .headless_runtime(SIZE, Env::new(false, 1.0));
    runtime.set_wall_time(SystemTime::from(now()));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
    runtime
}

/// The Agenda page open on the Standup, which has a Note, on no audio devices.
fn on_standup() -> Runtime<Crumble> {
    let mut state = fixture::state(now());
    let standup = event(&state, "standup");
    state.open_event(standup);
    start(state)
}

/// Moves the clock `seconds` and a half past 11:07 and draws. Each frame moves the clock a
/// little too, so a Recording started by a click began some tens of ms after 11:07, and the half
/// second keeps the whole seconds it shows clear of that.
fn later(runtime: &mut Runtime<Crumble>, seconds: u64) {
    runtime.set_wall_time(SystemTime::from(now()) + Duration::from_millis(seconds * 1000 + 500));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
}

/// Draws what a test changed in the state directly, which no handler flagged.
fn redraw(runtime: &mut Runtime<Crumble>) {
    runtime.invalidate();
    runtime.frame(1.0 / 60.0);
}

fn has(runtime: &Runtime<Crumble>, key: &str) -> bool {
    runtime
        .elements()
        .into_iter()
        .any(|element| element.key.as_deref() == Some(key) && !element.exiting)
}

/// What the element keyed `key` draws.
fn text_of(runtime: &Runtime<Crumble>, key: &str) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key) && !element.exiting)?
        .text
}

fn disabled(runtime: &Runtime<Crumble>, key: &str) -> bool {
    runtime
        .elements()
        .into_iter()
        .any(|element| element.key.as_deref() == Some(key) && element.disabled)
}

/// What the element keyed `key` is named for assistive technology.
fn name_of(runtime: &Runtime<Crumble>, key: &str) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key) && !element.exiting)?
        .accessible_name
}

/// The tooltip of the element keyed `key`.
fn tooltip(runtime: &Runtime<Crumble>, key: &str) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key) && !element.exiting)?
        .help
}

/// The Standup's Note's Recording as `Notes` stores it.
fn stored_recording(runtime: &mut Runtime<Crumble>) -> Option<(DateTime<Utc>, Option<Duration>)> {
    let standup = event(&runtime.state, "standup");
    match runtime.state.notes.for_event(&standup) {
        Ok(Some(note)) => note.recording.map(|r| (r.started_at, r.duration)),
        other => panic!("the Standup's Note: {other:?}"),
    }
}

#[test]
fn record_starts_a_recording_of_the_shown_note_and_offers_stop() {
    let mut runtime = on_standup();
    assert!(has(&runtime, RECORD_KEY) && !has(&runtime, STOP_KEY));
    runtime.click(RECORD_KEY);
    assert!(has(&runtime, STOP_KEY), "the running Recording offers Stop");
    assert!(!has(&runtime, RECORD_KEY));
    let started = stored_recording(&mut runtime);
    let Some((began, None)) = started else {
        panic!("started, with no length yet: {started:?}");
    };
    let late = began - now().with_timezone(&Utc);
    assert!(
        late >= chrono::Duration::zero() && late < chrono::Duration::milliseconds(500),
        "started when the click came: {late}"
    );
    assert_eq!(text_of(&runtime, ELAPSED_KEY).as_deref(), Some("0:00"));
}

#[test]
fn the_elapsed_time_is_redrawn_each_second_from_the_start_and_the_clock() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    later(&mut runtime, 1);
    assert_eq!(text_of(&runtime, ELAPSED_KEY).as_deref(), Some("0:01"));
    later(&mut runtime, 65);
    assert_eq!(text_of(&runtime, ELAPSED_KEY).as_deref(), Some("1:05"));
    later(&mut runtime, 3600 + 125);
    assert_eq!(text_of(&runtime, ELAPSED_KEY).as_deref(), Some("1:02:05"));
}

#[test]
fn stop_keeps_the_recording_at_the_length_it_ran_and_shows_the_player() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    later(&mut runtime, 12);
    runtime.click(STOP_KEY);
    let length = stored_recording(&mut runtime).and_then(|(_, length)| length);
    assert!(
        length.is_some_and(
            |length| (Duration::from_secs(12)..Duration::from_secs(13)).contains(&length)
        ),
        "the length it ran: {length:?}"
    );
    assert!(!has(&runtime, STOP_KEY) && !has(&runtime, RECORD_KEY));
    assert!(
        has(&runtime, PLAY_KEY),
        "a finished Recording shows its Player"
    );
    assert!(runtime.state.recording.active.is_none());
}

#[test]
fn stopping_before_any_audio_deletes_the_recording_and_says_nothing() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    let Some(started) = runtime
        .state
        .recording
        .active
        .as_ref()
        .map(|a| a.started_at)
    else {
        panic!("recording");
    };
    // The Recording ran for no time at all.
    assert!(runtime.state.stop_recording(started.into()).is_none());
    redraw(&mut runtime);
    assert_eq!(
        stored_recording(&mut runtime),
        None,
        "the empty Recording is gone"
    );
    assert!(has(&runtime, RECORD_KEY), "Record is offered again");
    assert!(!has(&runtime, FAILED_KEY), "with no error shown");
}

#[test]
fn record_is_disabled_and_names_the_note_while_another_note_records() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    runtime.click("agenda-event-lunch/card");
    assert!(has(&runtime, EMPTY_RECORD_KEY), "Lunch has no Note yet");
    assert!(disabled(&runtime, EMPTY_RECORD_KEY));
    assert_eq!(
        tooltip(&runtime, EMPTY_RECORD_KEY).as_deref(),
        Some("Recording “Standup notes”")
    );
    runtime.click(EMPTY_RECORD_KEY);
    assert!(
        has(&runtime, EMPTY_RECORD_KEY),
        "a click on it makes no Note: Lunch still has none"
    );
    assert!(runtime.state.recording.active.is_some());
}

/// The Standup's Note, after its Recording was deleted behind the view's back, so a length no
/// longer has a Recording to be stored on.
fn recording_vanished() -> Runtime<Crumble> {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    let Some(id) = runtime.state.note.shown().cloned() else {
        panic!("the Standup's Note shows");
    };
    if let Err(error) = runtime.state.notes.delete_recording(&id, now().into()) {
        panic!("delete the Recording: {error}");
    }
    later(&mut runtime, 5);
    runtime
}

#[test]
fn a_length_that_fails_to_save_shows_the_recording_as_finished_and_says_couldnt_save() {
    let mut runtime = recording_vanished();
    runtime.click(STOP_KEY);
    assert!(
        has(&runtime, PLAY_KEY),
        "the files are complete, so the Player shows"
    );
    assert!(
        has(&runtime, crate::note::view::FAILED_KEY),
        "Couldn't save shows"
    );
    assert!(
        !has(&runtime, FAILED_KEY),
        "it is not a Recording that failed"
    );
    assert!(
        runtime
            .state
            .note
            .has_unsaved_recording(&standup_id(&runtime))
    );
}

#[test]
fn the_unsaved_length_is_written_again_with_the_next_save() {
    let mut runtime = recording_vanished();
    runtime.click(STOP_KEY);
    let id = standup_id(&runtime);
    // The Recording is there again to be stored on.
    if let Err(error) = runtime.state.notes.set_recording_started(&id, now().into()) {
        panic!("start the Recording again: {error}");
    }
    runtime.state.save_note(now().into());
    redraw(&mut runtime);
    assert!(!runtime.state.note.has_unsaved_recording(&id));
    assert!(!has(&runtime, crate::note::view::FAILED_KEY));
    assert!(stored_recording(&mut runtime).is_some_and(|(_, length)| length.is_some()));
}

fn standup_id(runtime: &Runtime<Crumble>) -> NoteId {
    match runtime.state.note.shown() {
        Some(id) => id.clone(),
        None => panic!("the Standup's Note shows"),
    }
}

#[test]
fn a_recording_that_does_not_start_is_forgotten_and_the_note_says_couldnt_record() {
    let mut runtime = on_standup();
    let id = standup_id(&runtime);
    let Ok(info) = runtime.state.notes.set_recording_started(&id, now().into()) else {
        panic!("start");
    };
    let target = Target {
        note: id,
        name: "Standup notes".into(),
        subject: Subject::Event(event(&runtime.state, "standup")),
    };
    runtime.state.recording_started(
        target,
        info,
        Err(anyhow::anyhow!("no track starts")),
        now().into(),
    );
    redraw(&mut runtime);
    assert!(runtime.state.recording.active.is_none());
    assert_eq!(
        stored_recording(&mut runtime),
        None,
        "nothing is left to find"
    );
    assert!(has(&runtime, FAILED_KEY), "Couldn't record");
    assert!(has(&runtime, RECORD_KEY), "and Record is offered again");
}

#[test]
fn starting_on_a_deleted_note_says_couldnt_record() {
    let mut runtime = on_standup();
    let id = standup_id(&runtime);
    if let Err(error) = runtime.state.notes.delete(&id, now().into()) {
        panic!("delete the Note: {error}");
    }
    runtime.click(RECORD_KEY);
    assert!(runtime.state.recording.active.is_none());
    assert!(has(&runtime, FAILED_KEY));
}

#[test]
fn a_recording_that_does_not_stop_cleanly_is_kept_and_says_couldnt_record() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    later(&mut runtime, 3);
    let Some(active) = runtime.state.recording.active.take() else {
        panic!("recording");
    };
    let (id, started) = (active.target.note, active.started_at);
    let stored = runtime.state.recording_stopped(
        &id,
        started,
        false,
        Ok(Duration::from_secs(3)),
        now().into(),
    );
    redraw(&mut runtime);
    assert!(stored);
    assert_eq!(
        stored_recording(&mut runtime).and_then(|(_, length)| length),
        Some(Duration::from_secs(3)),
        "what was kept stays"
    );
    assert!(
        has(&runtime, FAILED_KEY),
        "with a note that part may be missing"
    );
}

#[test]
fn files_that_cannot_be_read_leave_the_recording_unfinished() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    let Some(active) = runtime.state.recording.active.take() else {
        panic!("recording");
    };
    let (id, started) = (active.target.note, active.started_at);
    let stored = runtime.state.recording_stopped(
        &id,
        started,
        false,
        Err(anyhow::anyhow!("unreadable")),
        now().into(),
    );
    assert!(!stored);
    assert!(
        stored_recording(&mut runtime).is_some_and(|(_, length)| length.is_none()),
        "left for the next launch to finish"
    );
}

#[test]
fn quitting_stops_a_recording_like_stop_does() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    later(&mut runtime, 20);
    assert_eq!(runtime.request_quit(QuitReason::User), QuitResponse::Quit);
    assert!(runtime.state.recording.active.is_none());
    let length = stored_recording(&mut runtime).and_then(|(_, length)| length);
    assert!(
        length.is_some_and(|l| l >= Duration::from_secs(20)),
        "{length:?}"
    );
}

#[test]
fn closing_the_window_stops_a_recording() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    later(&mut runtime, 7);
    assert_eq!(runtime.request_close(), CloseResponse::Close);
    assert!(runtime.state.recording.active.is_none());
    assert!(stored_recording(&mut runtime).is_some_and(|(_, length)| length.is_some()));
}

#[test]
fn closing_over_an_unsaved_memo_stops_the_recording_only_when_close_is_chosen() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    let id = standup_id(&runtime);
    // A Memo that cannot be saved asks first; the Recording runs on while it asks.
    if let Err(error) = runtime.state.notes.delete(&id, now().into()) {
        panic!("delete the Note: {error}");
    }
    runtime.click("note-memo");
    runtime.key(rune::KeyEvent {
        key: rune::Key::Text("!".into()),
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    assert_eq!(runtime.request_close(), CloseResponse::Defer);
    runtime.frame(1.0 / 60.0);
    assert!(runtime.state.recording.active.is_some(), "still recording");
    runtime.click(crate::note::actions::CLOSE_CONFIRM_KEY);
    assert!(runtime.state.recording.active.is_none(), "Close stops it");
}

#[test]
fn deleting_the_note_that_records_stops_the_recording_without_transcribing_it() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    runtime.click(crate::note::actions::BUTTON_KEY);
    runtime.click(crate::note::actions::DELETE_KEY);
    runtime.click("agenda-delete-note-confirm");
    assert!(runtime.state.recording.active.is_none());
    assert!(has(&runtime, "note-empty-new"), "the card is empty again");
    assert!(!has(&runtime, STOP_KEY));
}

#[test]
fn delete_recording_asks_first_and_empties_the_player() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    later(&mut runtime, 4);
    runtime.click(STOP_KEY);
    assert!(has(&runtime, PLAY_KEY));
    runtime.click(crate::note::actions::BUTTON_KEY);
    runtime.click(crate::note::actions::DELETE_RECORDING_KEY);
    assert!(
        has(&runtime, crate::note::actions::DELETE_RECORDING_CONFIRM_KEY),
        "it asks first"
    );
    runtime.click(crate::note::actions::DELETE_RECORDING_CANCEL_KEY);
    assert!(has(&runtime, PLAY_KEY), "Cancel keeps it");

    runtime.click(crate::note::actions::BUTTON_KEY);
    runtime.click(crate::note::actions::DELETE_RECORDING_KEY);
    runtime.click(crate::note::actions::DELETE_RECORDING_CONFIRM_KEY);
    assert!(!has(&runtime, PLAY_KEY));
    assert_eq!(stored_recording(&mut runtime), None);
    assert!(has(&runtime, RECORD_KEY), "the Note can record again");
    assert!(
        has(&runtime, crate::note::view::MEMO_KEY),
        "and keeps its Memo"
    );
}

#[test]
fn a_recording_is_not_deleted_while_it_records() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    runtime.click(crate::note::actions::BUTTON_KEY);
    assert!(
        !has(&runtime, crate::note::actions::DELETE_RECORDING_KEY),
        "the menu offers no Delete recording yet"
    );
    runtime.state.shell.dialog = Some(crate::shell::OpenDialog::DeleteRecording(standup_id(
        &runtime,
    )));
    runtime.frame(1.0 / 60.0);
    runtime.click(crate::note::actions::DELETE_RECORDING_CONFIRM_KEY);
    assert!(runtime.state.recording.active.is_some(), "it runs on");
    assert!(stored_recording(&mut runtime).is_some());
}

#[test]
fn a_track_silent_for_ten_seconds_brings_up_its_line_and_it_goes_when_sound_comes() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    if let Some(active) = &mut runtime.state.recording.active {
        active.system_silent = true;
        active.mic_silent = true;
    }
    later(&mut runtime, 9);
    assert!(!has(&runtime, SYSTEM_LINE_KEY), "not before ten seconds");
    later(&mut runtime, 10);
    assert!(has(&runtime, SYSTEM_LINE_KEY) && has(&runtime, MIC_LINE_KEY));
    assert!(
        has(&runtime, MIC_BUTTON_KEY),
        "with its Open System Settings button"
    );
    runtime.click(SYSTEM_BUTTON_KEY);
    runtime.click(MIC_BUTTON_KEY);
    assert_eq!(
        rune::privacy::take_open_settings_requests(),
        [
            SystemSettingsPane::ScreenRecording,
            SystemSettingsPane::Microphone
        ],
        "each button opens its own pane"
    );
    if let Some(active) = &mut runtime.state.recording.active {
        active.system_silent = false;
    }
    later(&mut runtime, 11);
    assert!(!has(&runtime, SYSTEM_LINE_KEY) && has(&runtime, MIC_LINE_KEY));
    runtime.click(STOP_KEY);
    assert!(
        !has(&runtime, MIC_LINE_KEY),
        "the lines go with the Recording"
    );
}

#[test]
fn the_empty_states_record_makes_the_note_and_records_it() {
    let mut state = fixture::state(now());
    let planning = event(&state, "planning");
    state.open_event(planning);
    let mut runtime = start(state);
    assert!(has(&runtime, EMPTY_RECORD_KEY));
    runtime.click(EMPTY_RECORD_KEY);
    assert!(has(&runtime, STOP_KEY), "its new Note records");
    assert!(runtime.state.recording.active.is_some());
}

#[test]
fn a_note_with_a_recording_offers_no_record() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    later(&mut runtime, 4);
    runtime.click(STOP_KEY);
    assert!(
        !has(&runtime, RECORD_KEY),
        "a Note has at most one Recording"
    );
}

mod pill;

#[test]
fn a_delete_recording_that_fails_keeps_the_player_and_says_couldnt_record() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    later(&mut runtime, 4);
    runtime.click(STOP_KEY);
    let id = standup_id(&runtime);
    // The Note is gone behind the view's back, so deleting its Recording fails.
    if let Err(error) = runtime.state.notes.delete(&id, now().into()) {
        panic!("delete the Note: {error}");
    }
    runtime.state.shell.dialog = Some(crate::shell::OpenDialog::DeleteRecording(id));
    redraw(&mut runtime);
    runtime.click(crate::note::actions::DELETE_RECORDING_CONFIRM_KEY);
    assert!(
        has(&runtime, PLAY_KEY),
        "the Recording stays, so does its Player"
    );
    assert!(has(&runtime, FAILED_KEY));
}

#[test]
fn the_empty_states_record_makes_no_note_while_the_microphone_is_asked() {
    let mut state = fixture::state(now());
    let planning = event(&state, "planning");
    state.open_event(planning.clone());
    let mut runtime = start(state);
    let asked = standup_id(&{
        let mut other = on_standup();
        other.frame(0.0);
        other
    });
    runtime.state.recording.asking = Some(Target {
        note: asked,
        name: "Asked".into(),
        subject: Subject::Event(planning),
    });
    runtime.click(EMPTY_RECORD_KEY);
    assert!(
        has(&runtime, EMPTY_RECORD_KEY),
        "Planning still has no Note"
    );
}
