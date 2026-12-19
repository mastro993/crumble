//! The header pill, a Quick note's Recording, and the microphone question that may come first.

use super::{
    Access, Audio, Env, Route, Runtime, SIZE, Subject, SystemTime, Target, event, fixture, has,
    later, name_of, now, on_standup, redraw, standup_id, start,
};
use crate::Crumble;
use crate::recording::controls::{PILL_KEY, RECORD_KEY, STOP_KEY};

#[test]
fn the_pill_shows_the_time_on_every_page_and_leads_back_to_the_note() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    assert!(has(&runtime, PILL_KEY), "the Agenda shows it too");
    for route in [Route::Home, Route::Calendar, Route::Chat] {
        runtime.state.shell.navigate(route.clone());
        redraw(&mut runtime);
        assert!(has(&runtime, PILL_KEY), "{route:?}");
    }
    later(&mut runtime, 65);
    assert_eq!(
        name_of(&runtime, PILL_KEY).as_deref(),
        Some("Recording · 1:05")
    );
    runtime.click(PILL_KEY);
    assert!(has(&runtime, "page-agenda"), "the pill opens the Agenda");
    assert!(
        has(&runtime, crate::note::view::MEMO_KEY),
        "on the Note being recorded"
    );
    assert!(has(&runtime, STOP_KEY));
}

#[test]
fn the_pill_goes_when_the_recording_stops() {
    let mut runtime = on_standup();
    runtime.click(RECORD_KEY);
    runtime.click(STOP_KEY);
    assert!(!has(&runtime, PILL_KEY));
}

#[test]
fn the_pill_leads_to_a_quick_note_too() {
    let mut runtime = on_standup();
    runtime.click("agenda-new-note");
    runtime.click(RECORD_KEY);
    let quick = standup_id(&runtime);
    assert!(runtime.state.recording.is_recording(&quick));
    runtime.click("agenda-event-lunch/card");
    runtime.state.shell.navigate(Route::Home);
    redraw(&mut runtime);
    runtime.click(PILL_KEY);
    assert_eq!(
        runtime.state.note.shown(),
        Some(&quick),
        "the Quick note shows again"
    );
}

#[test]
fn a_quick_note_row_moves_to_the_start_of_its_recording() {
    let mut runtime = on_standup();
    runtime.click("agenda-new-note");
    let id = standup_id(&runtime);
    runtime.click(RECORD_KEY);
    let listed = runtime
        .state
        .agenda
        .quick_note(&id)
        .and_then(|note| note.recording);
    assert!(
        listed.is_some(),
        "the list's copy of the Note has its Recording"
    );
}

/// The Standup's page on a microphone macOS has not been asked about, answered by `answer`.
fn asking_for_the_microphone() -> Runtime<Crumble> {
    let mut state = fixture::state(now());
    let standup = event(&state, "standup");
    state.open_event(standup);
    state.recording.audio = Audio::Silent {
        mic: Access::NotDetermined,
    };
    let app = crate::app();
    state.connect(&app.handle());
    let mut runtime = app
        .with_state(state)
        .headless_runtime(SIZE, Env::new(false, 1.0));
    runtime.set_wall_time(SystemTime::from(now()));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
    runtime
}

#[test]
fn record_waits_for_the_microphone_answer_and_then_records_whatever_it_was() {
    let mut runtime = asking_for_the_microphone();
    runtime.click(RECORD_KEY);
    // The answer reaches the window through its handle, one frame later.
    runtime.frame(1.0 / 60.0);
    assert!(
        runtime.state.recording.active.is_some(),
        "recording after the answer"
    );
    assert!(runtime.state.recording.asking.is_none());
    assert!(has(&runtime, STOP_KEY));
}

#[test]
fn a_second_record_press_while_the_microphone_is_asked_does_nothing() {
    let mut runtime = asking_for_the_microphone();
    runtime.state.recording.asking = Some(Target {
        note: standup_id(&runtime),
        name: "Standup notes".into(),
        subject: Subject::Event(event(&runtime.state, "standup")),
    });
    runtime.click(RECORD_KEY);
    assert!(
        runtime.state.recording.active.is_none(),
        "one question at a time"
    );
}
