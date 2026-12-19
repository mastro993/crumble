//! The Note detail view on fixture state: what typing saves and when, and what closing asks.

use super::subject::Subject;
use super::view::{FAILED_KEY, MEMO_KEY, TITLE_KEY};
use crate::{Crumble, SIZE, fixture};
use chrono::{DateTime, Local, TimeZone};
use crumble_eventkit::Event;
use rune::{CloseResponse, Env, Key, KeyEvent, Mods, QuitReason, QuitResponse, Runtime};
use std::rc::Rc;
use std::time::SystemTime;

/// A Wednesday at 11:07: the Standup has a Note, Design review has none.
fn now() -> DateTime<Local> {
    match Local.with_ymd_and_hms(2026, 1, 14, 11, 7, 0).single() {
        Some(now) => now,
        None => panic!("11:07 is not one local time"),
    }
}

fn event(state: &Crumble, id: &str) -> Rc<Event> {
    match state.agenda.events.events().iter().find(|e| e.id == id) {
        Some(event) => event.clone(),
        None => panic!("no fixture Event {id}"),
    }
}

/// The Agenda page open on the Standup, which has a Note.
fn on_standup() -> Runtime<Crumble> {
    let mut state = fixture::state(now());
    let standup = event(&state, "standup");
    state.open_event(standup);
    start(state)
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

fn type_text(runtime: &mut Runtime<Crumble>, text: &str) {
    for c in text.chars() {
        runtime.key(KeyEvent {
            key: Key::Text(c.to_string()),
            mods: Mods::default(),
        });
        runtime.frame(0.0);
    }
}

/// The Memo of the Standup as `Notes` stores it.
fn stored_memo(runtime: &mut Runtime<Crumble>) -> String {
    let standup = event(&runtime.state, "standup");
    match runtime.state.notes.for_event(&standup) {
        Ok(Some(note)) => note.memo,
        other => panic!("the Standup's Note: {other:?}"),
    }
}

const STANDUP_MEMO: &str =
    "Ship the calendar redesign this week.\nAsk Sam about the offsite budget.";

fn has(runtime: &Runtime<Crumble>, key: &str) -> bool {
    runtime
        .elements()
        .into_iter()
        .any(|element| element.key.as_deref() == Some(key) && !element.exiting)
}

#[test]
fn the_memo_saves_500_ms_after_typing_pauses() {
    let mut runtime = on_standup();
    runtime.click(MEMO_KEY);
    type_text(&mut runtime, "!");
    runtime.frame(0.4);
    assert_eq!(stored_memo(&mut runtime), STANDUP_MEMO, "not yet");
    runtime.frame(0.2);
    assert_eq!(stored_memo(&mut runtime), format!("{STANDUP_MEMO}!"));
}

#[test]
fn every_keystroke_waits_another_500_ms() {
    let mut runtime = on_standup();
    runtime.click(MEMO_KEY);
    type_text(&mut runtime, "a");
    runtime.frame(0.4);
    type_text(&mut runtime, "b");
    runtime.frame(0.4);
    assert_eq!(stored_memo(&mut runtime), STANDUP_MEMO, "still typing");
    runtime.frame(0.2);
    assert_eq!(stored_memo(&mut runtime), format!("{STANDUP_MEMO}ab"));
}

#[test]
fn leaving_the_memo_saves_it_at_once() {
    let mut runtime = on_standup();
    runtime.click(MEMO_KEY);
    type_text(&mut runtime, "!");
    runtime.click(TITLE_KEY);
    assert_eq!(stored_memo(&mut runtime), format!("{STANDUP_MEMO}!"));
}

#[test]
fn showing_another_row_saves_the_memo_first() {
    let mut runtime = on_standup();
    runtime.click(MEMO_KEY);
    type_text(&mut runtime, "!");
    runtime.click("agenda-event-lunch/card");
    assert!(has(&runtime, "note-empty-new"), "Lunch has no Note yet");
    assert_eq!(stored_memo(&mut runtime), format!("{STANDUP_MEMO}!"));
}

#[test]
fn a_row_selected_from_outside_the_list_saves_the_memo_too() {
    let mut runtime = on_standup();
    runtime.click(MEMO_KEY);
    type_text(&mut runtime, "!");
    // As an Event clicked in the Calendar page does: no click on the page, so no blur first.
    let lunch = event(&runtime.state, "lunch");
    runtime.state.open_event(lunch);
    runtime.frame(1.0 / 60.0);
    assert!(has(&runtime, "note-empty-new"), "Lunch has no Note yet");
    assert_eq!(stored_memo(&mut runtime), format!("{STANDUP_MEMO}!"));
}

#[test]
fn quitting_saves_a_memo_typed_a_moment_ago() {
    let mut runtime = on_standup();
    runtime.click(MEMO_KEY);
    type_text(&mut runtime, "!");
    runtime.frame(0.1);
    assert_eq!(
        stored_memo(&mut runtime),
        STANDUP_MEMO,
        "the pause is not over"
    );
    assert_eq!(runtime.request_quit(QuitReason::User), QuitResponse::Quit);
    assert_eq!(stored_memo(&mut runtime), format!("{STANDUP_MEMO}!"));
}

#[test]
fn closing_the_window_saves_and_asks_nothing_while_every_save_works() {
    let mut runtime = on_standup();
    runtime.click(MEMO_KEY);
    type_text(&mut runtime, "!");
    assert_eq!(runtime.request_close(), CloseResponse::Close);
    assert_eq!(stored_memo(&mut runtime), format!("{STANDUP_MEMO}!"));
}

/// The shown Note deleted behind the view's back, so no save of it works any more.
fn unsaveable() -> Runtime<Crumble> {
    let mut runtime = on_standup();
    let Some(id) = runtime.state.note.shown().cloned() else {
        panic!("the Standup's Note shows");
    };
    if let Err(error) = runtime.state.notes.delete(&id, now().into()) {
        panic!("delete the Note: {error}");
    }
    runtime
}

#[test]
fn a_memo_that_fails_to_save_says_so_and_keeps_its_text() {
    let mut runtime = unsaveable();
    runtime.click(MEMO_KEY);
    type_text(&mut runtime, "!");
    assert!(!has(&runtime, FAILED_KEY));
    runtime.frame(0.6);
    assert!(
        has(&runtime, FAILED_KEY),
        "Couldn't save shows under the card"
    );
    assert_eq!(
        runtime
            .state
            .note
            .unsaved_memos
            .values()
            .next()
            .map(String::as_str),
        Some(format!("{STANDUP_MEMO}!").as_str()),
        "the text is kept in memory"
    );
}

#[test]
fn closing_asks_first_while_a_save_fails_and_quitting_does_not() {
    let mut runtime = unsaveable();
    runtime.click(MEMO_KEY);
    type_text(&mut runtime, "!");
    assert_eq!(runtime.request_close(), CloseResponse::Defer);
    runtime.frame(1.0 / 60.0);
    assert!(
        has(&runtime, "note-close-unsaved-confirm"),
        "the alert asks"
    );
    runtime.click("note-close-unsaved-cancel");
    assert!(
        !has(&runtime, "note-close-unsaved-confirm"),
        "Cancel keeps the window"
    );
    assert_eq!(runtime.request_quit(QuitReason::User), QuitResponse::Quit);
}

#[test]
fn a_title_saves_on_enter_and_an_empty_one_is_none() {
    let mut runtime = on_standup();
    runtime.click(TITLE_KEY);
    // The field starts with its end as the caret, after "Standup notes".
    type_text(&mut runtime, "!");
    runtime.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert_eq!(
        stored_title(&mut runtime),
        Some("Standup notes!".to_owned())
    );
    for _ in 0.."Standup notes!".len() {
        runtime.key(KeyEvent {
            key: Key::Backspace,
            mods: Mods::default(),
        });
    }
    runtime.click(MEMO_KEY);
    assert_eq!(
        stored_title(&mut runtime),
        None,
        "an empty title is saved as none"
    );
}

fn stored_title(runtime: &mut Runtime<Crumble>) -> Option<String> {
    let standup = event(&runtime.state, "standup");
    match runtime.state.notes.for_event(&standup) {
        Ok(Some(note)) => note.title,
        other => panic!("the Standup's Note: {other:?}"),
    }
}

#[test]
fn a_delete_that_fails_says_so_under_the_card_of_the_shown_note() {
    let mut runtime = unsaveable();
    runtime.click("note-actions-trigger");
    runtime.click("note-delete");
    runtime.click("agenda-delete-note-confirm");
    assert!(
        has(&runtime, FAILED_KEY),
        "Couldn't save shows under the card"
    );
    assert!(has(&runtime, MEMO_KEY), "the Note stays");
}

#[test]
fn a_delete_of_another_note_that_fails_says_so_in_a_toast() {
    let mut runtime = unsaveable();
    let Some(id) = runtime.state.note.shown().cloned() else {
        panic!("the Standup's Note shows");
    };
    runtime.click("agenda-event-lunch/card");
    // As the row menu asks for it, while another row shows.
    runtime.state.shell.dialog = Some(crate::shell::OpenDialog::DeleteNote(id));
    runtime.frame(1.0 / 60.0);
    runtime.click("agenda-delete-note-confirm");
    assert!(
        has(&runtime, "toast"),
        "Couldn't delete the note shows in a toast"
    );
    assert!(!has(&runtime, FAILED_KEY), "and not under the card");
}

#[test]
fn a_failed_read_holds_back_only_the_row_it_failed_on() {
    let mut state = fixture::state(now());
    let at: DateTime<chrono::Utc> = now().into();
    let standup = event(&state, "standup");
    let review = event(&state, "review");
    // As if reading the Standup's Note had just failed: nothing shows, this minute.
    state.open_event(standup.clone());
    state.note.subject = None;
    state.note.read_failed = Some((at.timestamp() / 60, Subject::Event(standup)));
    assert!(
        !state.sync_note(at),
        "the failed row waits for a later minute"
    );
    assert!(state.note.subject.is_none());

    state.open_event(review);
    assert!(state.sync_note(at), "another row is not held back");
    assert!(state.note.subject.is_some());
}
