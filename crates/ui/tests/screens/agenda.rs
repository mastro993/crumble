//! The Agenda page on fixture state with the clock pinned at 11:07 on Wednesday 2026-01-14:
//! Design review is In progress (10:00 to 11:30), Lunch and Quick sync are still to come, the
//! Standup has a Note, and Planning is tomorrow.

use super::{click, has, label_of, labels, now, render};
use crumble_eventkit::{Event, When};
use crumble_ui::{Crumble, SIZE, fixture, spec};
use rune::{App, Env, Key, KeyEvent, Mods, Runtime};
use std::rc::Rc;
use std::time::SystemTime;

/// The center of the element keyed `key`.
fn center(runtime: &Runtime<Crumble>, key: &str) -> (f32, f32) {
    match runtime.find(key) {
        Some(point) => point,
        None => panic!("nothing keyed {key}"),
    }
}

/// The `(x0, y0, x1, y1)` of the element keyed `key`, in window points.
fn bounds(runtime: &Runtime<Crumble>, key: &str) -> Option<(f64, f64, f64, f64)> {
    let element = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key) && !element.exiting)?;
    let [x, y, w, h] = element.rect.map(f64::from);
    Some((x, y, x + w, y + h))
}

/// Draws frames a sixtieth of a second apart for `seconds`.
fn frames(runtime: &mut Runtime<Crumble>, seconds: f64) {
    let steps = (seconds * 60.0).ceil() as usize;
    for _ in 0..steps {
        runtime.frame(1.0 / 60.0);
    }
}

fn draw_in(state: Crumble, size: (f32, f32), reduced_motion: bool) -> Runtime<Crumble> {
    let mut runtime = App::new(spec())
        .with_state(state)
        .headless_runtime(size, Env::new(false, 1.0));
    runtime.set_wall_time(SystemTime::from(now()));
    runtime.set_system_reduced_motion(reduced_motion);
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
    runtime
}

fn agenda() -> Runtime<Crumble> {
    render("agenda")
}

fn press(runtime: &mut Runtime<Crumble>, key: Key) {
    runtime.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    frames(runtime, 0.05);
}

fn secondary_click(runtime: &mut Runtime<Crumble>, key: &str) {
    let (x, y) = center(runtime, key);
    runtime.pointer_move(x, y);
    runtime.frame(1.0 / 60.0);
    runtime.secondary_down(x, y);
    runtime.secondary_up(x, y);
    frames(runtime, 0.05);
}

/// The key of the element that has keyboard focus.
fn focused(runtime: &Runtime<Crumble>) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.focused)
        .and_then(|element| element.key)
}

fn is_selected(runtime: &Runtime<Crumble>, key: &str) -> bool {
    runtime
        .accessibility_tree()
        .nodes
        .iter()
        .any(|(_, node)| node.author_id() == Some(key) && node.is_selected() == Some(true))
}

fn width_of(runtime: &Runtime<Crumble>, key: &str) -> f64 {
    bounds(runtime, key).map_or(0.0, |b| b.2 - b.0)
}

fn grip_value(runtime: &Runtime<Crumble>) -> Option<f64> {
    runtime
        .accessibility_tree()
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some("sidebar-grip"))
        .and_then(|(_, node)| node.numeric_value())
}

#[test]
fn the_agenda_lists_what_is_still_to_come_what_is_in_progress_and_what_has_a_note() {
    let runtime = agenda();
    let labels = labels(&runtime);
    for (key, title) in [
        ("agenda-event-planning", "Planning"),
        ("agenda-event-quick", "Quick sync"),
        ("agenda-event-lunch", "Lunch"),
        ("agenda-event-review", "Design review"),
        ("agenda-event-standup", "Standup"),
    ] {
        assert_eq!(
            label_of(&labels, &format!("{key}/card")).as_deref(),
            Some(title),
            "{key}"
        );
    }
    assert!(
        !labels.iter().any(|(key, _)| key == "agenda-event-coffee"),
        "an ended Event without a Note is left out"
    );
    assert!(
        !labels.iter().any(|(key, _)| key == "agenda-event-offsite"),
        "an all-day Event is left out"
    );
    let quick_notes = labels
        .iter()
        .filter(|(key, _)| key.starts_with("agenda-note-") && key.ends_with("/card"))
        .count();
    assert_eq!(quick_notes, 2, "both Quick notes are listed");
}

#[test]
fn the_now_line_sits_above_the_event_in_progress_which_says_what_is_left() {
    let runtime = agenda();
    let (Some(now_line), Some(card)) = (
        bounds(&runtime, "agenda-now"),
        bounds(&runtime, "agenda-event-review/card"),
    ) else {
        panic!("the Now line and the In progress card are both drawn");
    };
    assert!(now_line.3 <= card.1 + 0.5, "the line is above the card");
    let (Some(passed), Some(card)) = (
        bounds(&runtime, "agenda-event-review/passed"),
        bounds(&runtime, "agenda-event-review/card"),
    ) else {
        panic!("the card fills as far as the Event has gone");
    };
    // 67 of the Event's 90 minutes have passed.
    let share = (passed.2 - passed.0) / (card.2 - card.0);
    assert!((share - 67.0 / 90.0).abs() < 0.01, "{share}");
    let tree = runtime.accessibility_tree();
    let left = tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some("agenda-event-review/left"))
        .map(|(_, node)| format!("{:?}", node.value()));
    assert!(
        left.is_some_and(|text| text.contains("23m left")),
        "23 minutes remain at 11:07"
    );
}

#[test]
fn clicking_a_row_selects_it_and_shows_its_events_buttons_in_the_header() {
    let mut runtime = agenda();
    assert!(!has(&runtime, "event-participants"), "nothing is selected");
    click(&mut runtime, "agenda-event-review/card");
    assert!(is_selected(&runtime, "agenda-event-review/card"));
    assert!(!is_selected(&runtime, "agenda-event-lunch/card"));
    for key in [
        "event-description",
        "event-participants",
        "event-header-join",
    ] {
        assert!(has(&runtime, key), "{key}");
    }
    let labels = labels(&runtime);
    assert_eq!(
        label_of(&labels, "event-participants").as_deref(),
        Some("Participants, 4")
    );
    click(&mut runtime, "agenda-event-lunch/card");
    assert!(is_selected(&runtime, "agenda-event-lunch/card"));
    assert!(
        !has(&runtime, "event-participants"),
        "Lunch has no participants to show"
    );
}

#[test]
fn the_description_and_participants_open_in_boxes_that_close_with_escape() {
    let mut runtime = agenda();
    click(&mut runtime, "agenda-event-review/card");
    click(&mut runtime, "event-participants");
    assert!(has(&runtime, "participant-0"), "the box lists everyone");
    assert!(has(&runtime, "participant-3"));
    press(&mut runtime, Key::Escape);
    assert!(!has(&runtime, "participant-0"), "Escape closes the box");
    click(&mut runtime, "event-description");
    assert!(has(&runtime, "event-description-text"));
    // A click away from the box closes it too.
    click(&mut runtime, "agenda-content");
    assert!(!has(&runtime, "event-description-text"));
}

#[test]
fn opening_an_event_from_elsewhere_shows_the_agenda_with_it_selected() {
    let mut state = fixture::state(now());
    let event = Event {
        id: "review".into(),
        series_uid: None,
        occurrence: None,
        calendar_id: "work-cal".into(),
        title: "Design review".into(),
        when: When::Timed {
            start: now(),
            end: now(),
        },
        location: None,
        description: None,
        join: None,
        participants: Vec::new(),
    };
    state.open_event(Rc::new(event));
    let runtime = draw_in(state, SIZE, false);
    assert!(has(&runtime, "page-agenda"));
    assert!(is_selected(&runtime, "agenda-event-review/card"));
}

#[test]
fn a_row_with_a_note_opens_a_menu_on_a_right_click_and_one_without_opens_none() {
    let mut runtime = agenda();
    secondary_click(&mut runtime, "agenda-event-lunch/card");
    assert!(!has(&runtime, "agenda-open-folder"), "Lunch has no Note");
    secondary_click(&mut runtime, "agenda-event-standup/card");
    let labels = labels(&runtime);
    assert_eq!(
        label_of(&labels, "agenda-open-folder").as_deref(),
        Some("Open folder")
    );
    assert_eq!(
        label_of(&labels, "agenda-delete-note-item").as_deref(),
        Some("Delete note")
    );
    assert!(
        !is_selected(&runtime, "agenda-event-standup/card"),
        "the right click does not select the row"
    );
}

#[test]
fn delete_note_asks_first_and_deleting_drops_the_row() {
    let mut runtime = render("agenda-row-menu");
    assert!(has(&runtime, "agenda-delete-note-item"));
    click(&mut runtime, "agenda-delete-note-item");
    assert!(has(&runtime, "agenda-delete-note-confirm"), "it asks first");
    click(&mut runtime, "agenda-delete-note-cancel");
    assert!(!has(&runtime, "agenda-delete-note-confirm"));
    assert!(
        has(&runtime, "agenda-event-standup"),
        "Cancel keeps the Note"
    );

    secondary_click(&mut runtime, "agenda-event-standup/card");
    click(&mut runtime, "agenda-delete-note-item");
    click(&mut runtime, "agenda-delete-note-confirm");
    assert!(
        !has(&runtime, "agenda-event-standup"),
        "the ended Event has no Note any more, so it leaves the list"
    );
}

#[test]
fn deleting_a_quick_note_drops_its_row() {
    let mut runtime = agenda();
    let note_cards = |runtime: &Runtime<Crumble>| -> Vec<String> {
        labels(runtime)
            .into_iter()
            .map(|(key, _)| key)
            .filter(|key| key.starts_with("agenda-note-") && key.ends_with("/card"))
            .collect()
    };
    let before = note_cards(&runtime);
    assert_eq!(before.len(), 2, "both Quick notes are listed");
    click(&mut runtime, &before[0]);
    assert!(is_selected(&runtime, &before[0]));
    secondary_click(&mut runtime, &before[0]);
    click(&mut runtime, "agenda-delete-note-item");
    click(&mut runtime, "agenda-delete-note-confirm");
    let after = note_cards(&runtime);
    assert_eq!(after.len(), 1, "the deleted Quick note's row is gone");
    assert!(!after.contains(&before[0]));
}

#[test]
fn the_sidebar_slides_over_220_ms_and_at_once_under_reduced_motion() {
    let mut runtime = agenda();
    let open = width_of(&runtime, "sidebar");
    assert!((open - 320.0).abs() < 1.0, "it starts 320 pt wide: {open}");
    click(&mut runtime, "sidebar-toggle");
    frames(&mut runtime, 0.11);
    let halfway = width_of(&runtime, "sidebar");
    assert!(halfway > 1.0 && halfway < open - 1.0, "sliding: {halfway}");
    frames(&mut runtime, 0.2);
    assert!(width_of(&runtime, "sidebar") < 1.0, "shut after 220 ms");
    assert!(!has(&runtime, "sidebar-grip"), "a shut sidebar has no grip");
    click(&mut runtime, "sidebar-toggle");
    frames(&mut runtime, 0.4);
    assert!((width_of(&runtime, "sidebar") - 320.0).abs() < 1.0);

    let mut reduced = draw_in(fixture_agenda(), SIZE, true);
    click(&mut reduced, "sidebar-toggle");
    assert!(
        width_of(&reduced, "sidebar") < 1.0,
        "no slide when the system asks for less motion"
    );
}

fn fixture_agenda() -> Crumble {
    let mut state = fixture::state(now());
    let Some((_, apply)) = crumble_ui::SCENES
        .iter()
        .find(|(name, _)| *name == "agenda")
    else {
        panic!("no agenda scene");
    };
    apply(&mut state);
    state
}

#[test]
fn the_grip_takes_focus_and_arrows_home_and_end_resize_between_240_and_480() {
    let mut runtime = agenda();
    assert_eq!(grip_value(&runtime), Some(320.0));
    // Tab walks the page's controls and reaches the grip.
    let mut reached = false;
    for _ in 0..40 {
        press(&mut runtime, Key::Tab);
        if focused(&runtime).as_deref() == Some("sidebar-grip") {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches the grip");
    press(&mut runtime, Key::Right);
    assert_eq!(grip_value(&runtime), Some(328.0));
    press(&mut runtime, Key::Left);
    press(&mut runtime, Key::Left);
    assert_eq!(grip_value(&runtime), Some(312.0));
    press(&mut runtime, Key::Home);
    assert_eq!(grip_value(&runtime), Some(240.0));
    press(&mut runtime, Key::Left);
    assert_eq!(grip_value(&runtime), Some(240.0), "never below 240");
    press(&mut runtime, Key::End);
    assert_eq!(grip_value(&runtime), Some(480.0));
    press(&mut runtime, Key::Right);
    assert_eq!(grip_value(&runtime), Some(480.0), "never above 480");
}

#[test]
fn dragging_the_grip_resizes_within_the_limits() {
    let mut runtime = agenda();
    let (x, y) = center(&runtime, "sidebar-grip");
    runtime.pointer_down(x, y);
    runtime.pointer_move(x + 60.0, y);
    runtime.frame(0.2);
    runtime.pointer_up(x + 60.0, y);
    frames(&mut runtime, 0.05);
    assert_eq!(grip_value(&runtime), Some(380.0));
    let (x, y) = center(&runtime, "sidebar-grip");
    runtime.pointer_down(x, y);
    runtime.pointer_move(x + 900.0, y);
    runtime.frame(0.4);
    runtime.pointer_up(x + 900.0, y);
    frames(&mut runtime, 0.05);
    assert_eq!(grip_value(&runtime), Some(480.0));
}

#[test]
fn the_up_arrow_shows_once_the_list_scrolls_and_takes_it_back_to_the_top() {
    // A window too short for the whole list.
    let mut runtime = draw_in(fixture_agenda(), (1180.0, 360.0), false);
    assert!(!has(&runtime, "agenda-top"), "the list is at its top");
    let (x, y) = center(&runtime, "agenda-list");
    runtime.pointer_move(x, y);
    // A wheel turned toward the user scrolls the list down.
    runtime.wheel(x, y, -300.0);
    frames(&mut runtime, 0.5);
    assert!(has(&runtime, "agenda-top"), "scrolled away from the top");
    assert_eq!(
        label_of(&labels(&runtime), "agenda-top").as_deref(),
        Some("Scroll to top")
    );
    click(&mut runtime, "agenda-top");
    frames(&mut runtime, 1.0);
    assert_eq!(
        runtime.scroll_offset_f64("agenda-list").map(|(_, y)| y),
        Some(0.0)
    );
    assert!(!has(&runtime, "agenda-top"), "back at the top it goes away");
}

#[test]
fn hovering_the_now_line_shows_the_time_with_seconds_in_a_chip() {
    let mut runtime = agenda();
    assert!(!has(&runtime, "agenda-now-time"));
    let (x, y) = center(&runtime, "agenda-now");
    runtime.pointer_move(x, y);
    frames(&mut runtime, 0.3);
    let tree = runtime.accessibility_tree();
    let chip = tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some("agenda-now-time"))
        .map(|(_, node)| format!("{:?}", node.label()));
    assert!(
        chip.is_some(),
        "the chip shows while the pointer is on the line"
    );
    runtime.pointer_move(x + 100.0, y + 300.0);
    frames(&mut runtime, 0.5);
    assert!(
        !has(&runtime, "agenda-now-time"),
        "and goes with the pointer"
    );
}

#[test]
fn the_list_reopens_where_it_was_left() {
    let mut runtime = draw_in(fixture_agenda(), (1180.0, 360.0), false);
    let (x, y) = center(&runtime, "agenda-list");
    runtime.pointer_move(x, y);
    runtime.wheel(x, y, -300.0);
    frames(&mut runtime, 0.5);
    let left_at = runtime
        .scroll_offset_f64("agenda-list")
        .map_or(0.0, |(_, y)| y);
    assert!(left_at > 0.0, "the list scrolled");
    click(&mut runtime, "nav-calendar");
    frames(&mut runtime, 0.3);
    click(&mut runtime, "nav-agenda");
    frames(&mut runtime, 0.5);
    let back_at = runtime
        .scroll_offset_f64("agenda-list")
        .map_or(0.0, |(_, y)| y);
    assert!(
        (back_at - left_at).abs() < 1.0,
        "left at {left_at}, back at {back_at}"
    );
    assert!(has(&runtime, "agenda-top"), "still away from the top");
}
