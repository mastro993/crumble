//! Suggestions on fixture state with a silent notifier: which Events are posted and when, and
//! what each click on one does. The clock is pinned at 11:07 and moved by hand.

use super::Notifier;
use crate::recording::controls::{RECORD_KEY, STOP_KEY};
use crate::route::Route;
use crate::settings::SettingsSection;
use crate::{Crumble, SIZE, fixture};
use chrono::{DateTime, Duration, Local, TimeZone};
use crumble_calendar::suggestions::key;
use crumble_eventkit::{Event, Join, When};
use crumble_notify::{Action, Response, Status};
use crumble_sync::CalendarEvents;
use rune::{AppHandle, Env, Runtime};
use std::time::SystemTime;

fn now() -> DateTime<Local> {
    match Local.with_ymd_and_hms(2026, 1, 14, 11, 7, 0).single() {
        Some(now) => now,
        None => panic!("11:07 is not one local time"),
    }
}

/// The fixture's Event `id` moved to start `minutes` ago, with a join link so it is suggested.
fn started(state: &Crumble, id: &str, minutes: i64) -> Event {
    let Some(event) = state.agenda.events.events().iter().find(|e| e.id == id) else {
        panic!("no fixture Event {id}");
    };
    let start = now() - Duration::minutes(minutes);
    Event {
        when: When::Timed {
            start,
            end: start + Duration::minutes(30),
        },
        join: Some(Join {
            url: "https://meet.example.com/x".into(),
            service: "Google Meet",
        }),
        ..(**event).clone()
    }
}

/// The window on state whose today holds `today`, with the notifier answering `status`.
fn start(
    mut state: Crumble,
    today: Vec<Event>,
    status: Status,
) -> (Runtime<Crumble>, AppHandle<Crumble>) {
    state.suggestions.today = CalendarEvents::fixture(today);
    state.suggestions.notifier = Notifier::Silent(status);
    let app = crate::app();
    let handle = app.handle();
    state.connect(&handle);
    let mut runtime = app
        .with_state(state)
        .headless_runtime(SIZE, Env::new(false, 1.0));
    runtime.set_wall_time(SystemTime::from(now()));
    runtime.frame(0.0);
    // What macOS answered reaches the window one frame later.
    runtime.frame(1.0 / 60.0);
    (runtime, handle)
}

fn posted(runtime: &Runtime<Crumble>) -> Vec<String> {
    runtime
        .state
        .suggestions
        .posted
        .iter()
        .map(|suggestion| suggestion.key.clone())
        .collect()
}

fn click(
    runtime: &mut Runtime<Crumble>,
    handle: &AppHandle<Crumble>,
    event: &Event,
    action: Action,
) {
    let response = Response {
        key: key(event),
        action,
    };
    handle.update(move |s: &mut Crumble, tx| s.open_suggestion(response, tx));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
}

fn has(runtime: &Runtime<Crumble>, key: &str) -> bool {
    runtime
        .elements()
        .into_iter()
        .any(|element| element.key.as_deref() == Some(key) && !element.exiting)
}

#[test]
fn an_event_that_just_started_is_posted_once_with_its_title() {
    let state = fixture::state(now());
    let review = started(&state, "review", 1);
    let (mut runtime, _) = start(state, vec![review.clone()], Status::Allowed);
    assert_eq!(posted(&runtime), [key(&review)]);
    assert_eq!(runtime.state.suggestions.posted[0].title, "Design review");
    // The next minutes check again and post nothing more for it.
    for minute in 1..=3 {
        runtime.set_wall_time(SystemTime::from(now() + Duration::minutes(minute)));
        runtime.frame(0.0);
        runtime.frame(1.0 / 60.0);
    }
    assert_eq!(posted(&runtime).len(), 1, "never twice for one Event");
}

#[test]
fn an_event_that_starts_later_is_posted_when_its_minute_comes() {
    let state = fixture::state(now());
    let review = started(&state, "review", -2);
    let (mut runtime, _) = start(state, vec![review.clone()], Status::Allowed);
    assert!(posted(&runtime).is_empty(), "not yet started");
    runtime.set_wall_time(SystemTime::from(now() + Duration::minutes(2)));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
    assert_eq!(posted(&runtime), [key(&review)]);
}

#[test]
fn the_setting_switches_suggestions_off() {
    let mut state = fixture::state(now());
    state.store.set_suggests_recording(false);
    let review = started(&state, "review", 1);
    let (runtime, _) = start(state, vec![review], Status::Allowed);
    assert!(posted(&runtime).is_empty());
}

#[test]
fn an_event_a_long_time_after_its_start_is_not_posted() {
    let state = fixture::state(now());
    let review = started(&state, "review", 6);
    let (runtime, _) = start(state, vec![review], Status::Allowed);
    assert!(posted(&runtime).is_empty());
}

#[test]
fn a_denial_posts_nothing_and_the_event_still_counts_as_suggested() {
    let state = fixture::state(now());
    let review = started(&state, "review", 1);
    let (mut runtime, _) = start(state, vec![review.clone()], Status::Denied);
    assert!(posted(&runtime).is_empty());
    assert!(runtime.state.suggestions.suggested.contains(&key(&review)));
    assert_eq!(
        runtime.state.suggestions.status,
        Status::Denied,
        "Settings explains it"
    );
    // Allowed later, the same Event is not offered again.
    runtime.state.suggestions.notifier = Notifier::Silent(Status::Allowed);
    runtime.set_wall_time(SystemTime::from(now() + Duration::minutes(1)));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
    assert!(posted(&runtime).is_empty());
}

#[test]
fn the_event_being_recorded_is_not_suggested() {
    let mut state = fixture::state(now());
    state.store.set_suggests_recording(false);
    let review = started(&state, "review", 1);
    let (mut runtime, handle) = start(state, vec![review.clone()], Status::Allowed);
    click(&mut runtime, &handle, &review, Action::Record);
    assert!(runtime.state.recording.active.is_some());
    runtime.state.store.set_suggests_recording(true);
    runtime.set_wall_time(SystemTime::from(now() + Duration::minutes(1)));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
    assert!(posted(&runtime).is_empty());
}

#[test]
fn coming_back_to_the_window_reads_the_notification_status_and_settings_shows_it() {
    let mut state = fixture::state(now());
    state.shell.navigate(Route::Settings);
    state.settings.section = SettingsSection::Recording;
    let (mut runtime, _) = start(state, Vec::new(), Status::Allowed);
    assert!(!has(&runtime, "settings-notifications-off"));
    // Turned off in System Settings, then back to Crumble.
    runtime.state.suggestions.notifier = Notifier::Silent(Status::Denied);
    runtime.state.read_notification_status();
    runtime.frame(1.0 / 60.0);
    assert_eq!(runtime.state.suggestions.status, Status::Denied);
    assert!(
        has(&runtime, "settings-notifications-off"),
        "Settings › Recording explains the denial"
    );
    // And on again.
    runtime.state.suggestions.notifier = Notifier::Silent(Status::Allowed);
    runtime.state.read_notification_status();
    runtime.frame(1.0 / 60.0);
    assert!(!has(&runtime, "settings-notifications-off"));
}

#[test]
fn clicking_the_notification_opens_the_event_without_recording() {
    let state = fixture::state(now());
    let review = started(&state, "review", 1);
    let (mut runtime, handle) = start(state, vec![review.clone()], Status::Allowed);
    click(&mut runtime, &handle, &review, Action::Open);
    assert!(has(&runtime, "page-agenda"));
    assert!(
        has(&runtime, "note-empty-new"),
        "Design review's card is open"
    );
    assert!(
        runtime.state.recording.active.is_none(),
        "Crumble records only after Record"
    );
}

#[test]
fn clicking_record_makes_the_note_and_records_it() {
    let state = fixture::state(now());
    let review = started(&state, "review", 1);
    let (mut runtime, handle) = start(state, vec![review.clone()], Status::Allowed);
    click(&mut runtime, &handle, &review, Action::Record);
    assert!(has(&runtime, STOP_KEY));
    assert!(runtime.state.recording.active.is_some());
}

#[test]
fn record_on_an_event_whose_note_has_a_recording_only_opens_it() {
    let mut state = fixture::state(now());
    let review = started(&state, "review", 1);
    let at = now().into();
    let recorded = state.notes.create(Some(&review), at).and_then(|note| {
        state.notes.set_recording_started(&note.id, at)?;
        state
            .notes
            .finish_recording(&note.id, std::time::Duration::from_secs(5), at)
    });
    assert!(recorded.is_ok(), "{recorded:?}");
    let (mut runtime, handle) = start(state, vec![review.clone()], Status::Allowed);
    click(&mut runtime, &handle, &review, Action::Record);
    assert!(
        runtime.state.recording.active.is_none(),
        "a Note has one Recording"
    );
    assert!(has(&runtime, "page-agenda"), "it only opens");
    assert!(has(&runtime, crate::recording::controls::PLAY_KEY));
}

#[test]
fn record_while_another_note_records_only_opens_the_page() {
    let state = fixture::state(now());
    let standup = state.agenda.events.events()[0].clone();
    let review = started(&state, "review", 1);
    let (mut runtime, handle) = start(
        state,
        vec![(*standup).clone(), review.clone()],
        Status::Allowed,
    );
    click(&mut runtime, &handle, &review, Action::Record);
    click(&mut runtime, &handle, &standup, Action::Record);
    assert_eq!(
        runtime.state.recording.recording_name(),
        Some("Design review")
    );
    assert!(has(&runtime, "page-agenda"));
    assert!(
        has(&runtime, RECORD_KEY),
        "the Standup's card shows its Record, disabled"
    );
}

#[test]
fn a_click_that_launches_crumble_waits_for_todays_events() {
    let mut state = fixture::state(now());
    let review = started(&state, "review", 1);
    state.suggestions.today_read = false;
    let (mut runtime, handle) = start(state, Vec::new(), Status::Allowed);
    click(&mut runtime, &handle, &review, Action::Record);
    assert!(runtime.state.suggestions.pending.is_some(), "waits");
    assert!(runtime.state.recording.active.is_none());
    // The read lands.
    runtime.state.suggestions.today = CalendarEvents::fixture(vec![review.clone()]);
    runtime.state.suggestions.today_read = true;
    runtime.set_wall_time(SystemTime::from(now() + Duration::seconds(1)));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
    assert!(runtime.state.suggestions.pending.is_none());
    assert!(
        runtime.state.recording.active.is_some(),
        "the click is answered"
    );
}

#[test]
fn a_click_whose_read_never_lands_opens_the_agenda_at_the_next_minute() {
    let mut state = fixture::state(now());
    let review = started(&state, "review", 1);
    state.suggestions.today_read = false;
    let (mut runtime, handle) = start(state, Vec::new(), Status::Allowed);
    click(&mut runtime, &handle, &review, Action::Open);
    assert!(!has(&runtime, "page-agenda"), "it waits");
    assert!(runtime.state.suggestions.pending.is_some());
    runtime.set_wall_time(SystemTime::from(now() + Duration::minutes(1)));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
    assert!(runtime.state.suggestions.pending.is_none());
    assert!(has(&runtime, "page-agenda"));
}

#[test]
fn an_event_no_longer_among_todays_opens_the_agenda_with_nothing_selected() {
    let mut state = fixture::state(now());
    let standup = started(&state, "standup", 1);
    state.open_event(std::rc::Rc::new(standup.clone()));
    state.shell.navigate(crate::route::Route::Home);
    let (mut runtime, handle) = start(state, Vec::new(), Status::Allowed);
    click(&mut runtime, &handle, &standup, Action::Record);
    assert!(has(&runtime, "page-agenda"));
    assert!(runtime.state.agenda.selected.is_none());
    assert!(runtime.state.recording.active.is_none());
}
