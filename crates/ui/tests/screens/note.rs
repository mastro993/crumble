//! The Note detail beside the Agenda list on fixture state, with the clock pinned at 11:07 on
//! Wednesday 2026-01-14: the Standup has a Note titled "Standup notes", Design review has none,
//! and two Quick notes are listed.

use super::{click, has, label_of, labels, render};
use crumble_ui::Crumble;
use rune::{Key, KeyEvent, Mods, Runtime};

/// The path of the element that has keyboard focus, which names the field around it.
fn focused(runtime: &Runtime<Crumble>) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.focused)
        .map(|element| element.path)
}

/// The Quick notes the list shows, by row key.
fn quick_rows(runtime: &Runtime<Crumble>) -> Vec<String> {
    labels(runtime)
        .into_iter()
        .filter(|(key, _)| key.starts_with("agenda-note-") && key.ends_with("/card"))
        .map(|(key, _)| key)
        .collect()
}

/// Whether some element draws `needle` in its text.
fn shows(runtime: &Runtime<Crumble>, needle: &str) -> bool {
    runtime.elements().into_iter().any(|element| {
        element
            .text
            .as_deref()
            .is_some_and(|text| text.contains(needle))
    })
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

#[test]
fn the_note_scene_shows_the_title_when_the_tab_bar_and_the_memo() {
    let runtime = render("note");
    let labels = labels(&runtime);
    for key in [
        "note-title",
        "note-when",
        "note-card",
        "note-tabs",
        "note-memo",
        "note-actions-trigger",
    ] {
        assert!(labels.iter().any(|(k, _)| k == key), "{key}");
    }
    assert_eq!(label_of(&labels, "note-tab-memo").as_deref(), Some("Memo"));
    assert_eq!(
        label_of(&labels, "agenda-new-note").as_deref(),
        Some("New note")
    );
    assert!(!has(&runtime, "note-empty-new"), "the Event has its Note");
    assert!(!has(&runtime, "note-save-failed"));
    assert!(shows(&runtime, "Standup notes"), "the title");
    assert!(shows(&runtime, "Ship the calendar redesign"), "the Memo");
}

#[test]
fn the_note_empty_scene_asks_for_a_note_and_offers_no_actions() {
    let runtime = render("note-empty");
    assert!(
        has(&runtime, "note-empty-new"),
        "No note yet, with New note"
    );
    assert!(!has(&runtime, "note-memo"));
    assert!(!has(&runtime, "note-tabs"));
    assert!(
        !has(&runtime, "note-actions-trigger"),
        "the Note actions wait for a Note"
    );
}

#[test]
fn new_note_on_an_event_makes_its_note_and_focuses_the_memo() {
    let mut runtime = render("note-empty");
    click(&mut runtime, "note-empty-new");
    assert!(has(&runtime, "note-memo"));
    assert!(!has(&runtime, "note-empty-new"));
    assert!(
        has(&runtime, "note-actions-trigger"),
        "the Note actions show for the new Note"
    );
    assert!(
        focused(&runtime).is_some_and(|path| path.contains("note-memo")),
        "the Memo has focus: {:?}",
        focused(&runtime)
    );
    type_text(&mut runtime, "x");
    runtime.frame(0.6);
    // Another row and back: the Memo is still what was typed, and Lunch still has no Note.
    click(&mut runtime, "agenda-event-lunch/card");
    assert!(has(&runtime, "note-empty-new"));
    click(&mut runtime, "agenda-event-review/card");
    assert!(
        has(&runtime, "note-memo"),
        "Design review keeps its new Note"
    );
}

#[test]
fn the_header_new_note_makes_a_quick_note_and_focuses_its_memo() {
    let mut runtime = render("note");
    let before = quick_rows(&runtime);
    click(&mut runtime, "agenda-new-note");
    let after = quick_rows(&runtime);
    assert_eq!(after.len(), before.len() + 1, "{before:?} then {after:?}");
    assert!(has(&runtime, "note-memo"));
    assert!(focused(&runtime).is_some_and(|path| path.contains("note-memo")));
}

#[test]
fn delete_note_from_the_actions_menu_asks_first_and_empties_the_card() {
    let mut runtime = render("note");
    click(&mut runtime, "note-actions-trigger");
    assert!(
        has(&runtime, "note-delete"),
        "the menu opens with Delete note"
    );
    click(&mut runtime, "note-delete");
    assert!(has(&runtime, "agenda-delete-note-confirm"), "it asks first");
    click(&mut runtime, "agenda-delete-note-cancel");
    assert!(has(&runtime, "note-memo"), "Cancel keeps the Note");

    click(&mut runtime, "note-actions-trigger");
    click(&mut runtime, "note-delete");
    click(&mut runtime, "agenda-delete-note-confirm");
    assert!(
        has(&runtime, "note-empty-new"),
        "the Event's card is empty again"
    );
    assert!(
        !has(&runtime, "note-actions-trigger"),
        "and has no Note actions"
    );
}

#[test]
fn deleting_a_quick_note_drops_its_row_and_clears_the_selection() {
    let mut runtime = render("note");
    click(&mut runtime, "agenda-new-note");
    let rows = quick_rows(&runtime).len();
    click(&mut runtime, "note-actions-trigger");
    click(&mut runtime, "note-delete");
    click(&mut runtime, "agenda-delete-note-confirm");
    // The list reads its Quick notes again at the next poll.
    runtime.frame(1.0 / 60.0);
    assert_eq!(quick_rows(&runtime).len(), rows - 1);
    assert!(!has(&runtime, "note-card"), "nothing is selected any more");
}

#[test]
fn the_empty_scene_shows_the_events_title_in_plain_text() {
    let runtime = render("note-empty");
    assert!(
        !has(&runtime, "note-title"),
        "an Event with no Note shows its title as text, not a field"
    );
    assert!(has(&runtime, "note-when"));
}

#[test]
fn a_memo_typed_into_a_new_quick_note_is_there_when_it_is_shown_again() {
    let mut runtime = render("note");
    click(&mut runtime, "agenda-new-note");
    type_text(&mut runtime, "hello");
    runtime.frame(0.6);
    click(&mut runtime, "agenda-event-standup/card");
    assert!(!shows(&runtime, "hello"), "the Standup's Memo shows");
    let new = quick_rows(&runtime).into_iter().max().unwrap_or_default();
    click(&mut runtime, &new);
    assert!(shows(&runtime, "hello"), "its Memo is as it was left");
}

#[test]
fn a_title_typed_into_a_quick_note_names_its_row() {
    let mut runtime = render("note");
    click(&mut runtime, "agenda-new-note");
    click(&mut runtime, "note-title");
    type_text(&mut runtime, "Plan");
    runtime.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    runtime.frame(1.0 / 60.0);
    assert!(
        labels(&runtime)
            .iter()
            .any(|(_, label)| label.as_deref() == Some("Plan")),
        "the row is named after the title"
    );
}
