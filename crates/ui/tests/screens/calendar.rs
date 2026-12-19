//! The Calendar page's Month and Year views, the Week | Month | Year switch and the Event
//! details card: what each scene shows, and what clicks, keys and a resting pointer do.

use super::{bounds, click, has, is_selected, label_of, labels, render, shows, title};
use crumble_ui::Crumble;
use rune::{Key, KeyEvent, Mods, Runtime};

/// Moves the pointer onto the middle of `key`, then draws.
fn point_at(runtime: &mut Runtime<Crumble>, key: &str) {
    let Some([x0, y0, x1, y1]) = bounds(runtime, key) else {
        panic!("nothing keyed {key} to point at");
    };
    runtime.pointer_move(((x0 + x1) / 2.0) as f32, ((y0 + y1) / 2.0) as f32);
    runtime.frame(0.0);
}

/// Lets `seconds` pass in frames of 10 ms, so each timer's wake runs `poll` when it is due.
fn pass(runtime: &mut Runtime<Crumble>, seconds: f32) {
    let frames = (seconds * 100.0).round() as u32;
    for _ in 0..frames {
        runtime.frame(0.01);
    }
}

/// The key of the element holding keyboard focus.
fn focused(runtime: &Runtime<Crumble>) -> Option<String> {
    let tree = runtime.accessibility_tree();
    let (_, node) = tree.nodes.iter().find(|(id, _)| *id == tree.focus)?;
    node.author_id().map(str::to_owned)
}

fn key_press(runtime: &mut Runtime<Crumble>, key: Key) {
    let event = KeyEvent {
        key,
        mods: Mods::default(),
    };
    runtime.key(event.clone());
    // A focused element answers Enter and Space when the key comes up.
    runtime.key_up(event);
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
}

const CARD: &str = "event-card";
const REVIEW: &str = "month/2026-01-14/review";

#[test]
fn the_month_scene_lists_each_days_events_three_at_a_time() {
    let runtime = render("calendar-month");
    let labels = labels(&runtime);
    for (key, title) in [
        ("month/2026-01-14/standup", "Standup"),
        ("month/2026-01-14/review", "Design review"),
        ("month/2026-01-14/late", "Movie night"),
        ("month/2026-01-15/planning", "Planning"),
        ("month/2026-01-16/offsite", "Offsite"),
        ("month/2026-01-17/busy-1", "Breakfast"),
        ("month/2026-01-17/busy-3", "Gym"),
    ] {
        assert_eq!(label_of(&labels, key).as_deref(), Some(title), "{key}");
    }
    // Saturday 17 January holds five timed Events: three show, then "+2 more".
    assert!(
        !labels
            .iter()
            .any(|(key, _)| key == "month/2026-01-17/busy-4")
    );
    assert!(labels.iter().any(|(key, _)| key == "month/2026-01-17/more"));
    assert_eq!(
        label_of(&labels, "month/2026-01-14").as_deref(),
        Some("Wednesday 14 January 2026")
    );
    assert_eq!(title(&runtime).as_deref(), Some(r#"Some("January 2026")"#));
}

#[test]
fn the_year_scene_shows_twelve_month_cards_and_no_events() {
    let runtime = render("calendar-year");
    let labels = labels(&runtime);
    for month in 1..=12 {
        assert!(
            labels
                .iter()
                .any(|(key, _)| *key == format!("year/2026-{month:02}")),
            "month {month}"
        );
    }
    assert_eq!(
        label_of(&labels, "year/2026-03").as_deref(),
        Some("March 2026")
    );
    assert!(
        !labels
            .iter()
            .any(|(key, _)| key.starts_with("week/") || key.starts_with("month/")),
        "Year view draws no Events"
    );
}

#[test]
fn the_switch_changes_the_view_and_names_each_view() {
    let mut runtime = render("calendar-month");
    let labels_now = labels(&runtime);
    for (key, label) in [
        ("calendar-view-week", "Week"),
        ("calendar-view-month", "Month"),
        ("calendar-view-year", "Year"),
    ] {
        assert_eq!(label_of(&labels_now, key).as_deref(), Some(label), "{key}");
    }
    click(&mut runtime, "calendar-view-year");
    assert!(has(&runtime, "year") && !has(&runtime, "month"));
    click(&mut runtime, "calendar-view-week");
    assert!(has(&runtime, "week") && !has(&runtime, "year"));
    click(&mut runtime, "calendar-view-month");
    assert!(has(&runtime, "month") && !has(&runtime, "week"));
}

#[test]
fn a_day_opens_its_week_and_a_month_card_opens_its_month() {
    let mut runtime = render("calendar-month");
    click(&mut runtime, "month/2026-01-22");
    assert!(has(&runtime, "week"), "the day opens Week view");
    assert_eq!(
        title(&runtime).as_deref(),
        Some(r#"Some("Jan 19 – 25, 2026")"#)
    );

    let mut runtime = render("calendar-year");
    click(&mut runtime, "year/2026-03");
    assert!(has(&runtime, "month"), "the card opens Month view");
    assert_eq!(title(&runtime).as_deref(), Some(r#"Some("March 2026")"#));
}

#[test]
fn an_event_click_opens_the_agenda_and_not_its_day() {
    let mut runtime = render("calendar-month");
    click(&mut runtime, "month/2026-01-14/standup");
    assert!(has(&runtime, "page-agenda"), "the Agenda page opens");
    assert!(!has(&runtime, "week"), "its day stays closed");
    click(&mut runtime, "nav-back");
    assert!(
        has(&runtime, "page-calendar"),
        "Back returns to the Calendar page"
    );
    assert!(has(&runtime, "month"));
}

#[test]
fn an_event_click_selects_its_agenda_row_and_shows_its_note() {
    for (scene, chip) in [
        ("calendar-week", "week/2026-01-14/standup"),
        ("calendar-month", "month/2026-01-14/standup"),
    ] {
        let mut runtime = render(scene);
        click(&mut runtime, chip);
        assert!(
            has(&runtime, "page-agenda"),
            "{scene}: the Agenda page opens"
        );
        assert!(
            is_selected(&runtime, "agenda-event-standup/card"),
            "{scene}: the Standup's row is selected"
        );
        assert!(
            !is_selected(&runtime, "agenda-event-review/card"),
            "{scene}: and no other"
        );
        assert!(has(&runtime, "note-memo"), "{scene}: its Note shows");
        assert!(
            shows(&runtime, "Standup notes"),
            "{scene}: the Note's title"
        );
        assert!(
            shows(&runtime, "Ship the calendar redesign"),
            "{scene}: the Note's Memo"
        );
    }
}

#[test]
fn tab_reaches_an_event_and_enter_and_space_open_it() {
    for key in [Key::Enter, Key::Text(" ".into())] {
        let mut runtime = render("calendar-month");
        for _ in 0..80 {
            if focused(&runtime).as_deref() == Some("month/2026-01-14/standup") {
                break;
            }
            key_press(&mut runtime, Key::Tab);
        }
        assert_eq!(
            focused(&runtime).as_deref(),
            Some("month/2026-01-14/standup"),
            "Tab reaches the Event"
        );
        key_press(&mut runtime, key.clone());
        assert!(has(&runtime, "page-agenda"), "{key:?} opens the Event");
    }
}

#[test]
fn the_card_opens_beside_an_event_after_500_ms_and_closes_150_ms_after_the_pointer_leaves() {
    let mut runtime = render("calendar-month");
    point_at(&mut runtime, REVIEW);
    pass(&mut runtime, 0.45);
    assert!(!has(&runtime, CARD), "not before 500 ms");
    pass(&mut runtime, 0.1);
    assert!(has(&runtime, CARD), "after 500 ms");
    let (card, chip) = (bounds(&runtime, CARD), bounds(&runtime, REVIEW));
    let (Some(card), Some(chip)) = (card, chip) else {
        panic!("card {card:?} chip {chip:?}");
    };
    assert!(
        card[0] >= chip[2],
        "to the right, not over the Event: {card:?} {chip:?}"
    );
    assert!(
        (card[1] - chip[1]).abs() < 1.5,
        "top edges level: {card:?} {chip:?}"
    );

    runtime.pointer_move(5.0, 600.0);
    runtime.frame(0.0);
    pass(&mut runtime, 0.1);
    assert!(has(&runtime, CARD), "still open 100 ms after leaving");
    pass(&mut runtime, 0.1);
    assert!(!has(&runtime, CARD), "closed 200 ms after leaving");
}

#[test]
fn crossing_the_gap_to_the_card_keeps_it_open_until_the_pointer_leaves_it() {
    let mut runtime = render("calendar-month");
    point_at(&mut runtime, REVIEW);
    pass(&mut runtime, 0.55);
    point_at(&mut runtime, CARD);
    pass(&mut runtime, 0.5);
    assert!(has(&runtime, CARD), "on the card, it stays");
    runtime.pointer_move(5.0, 600.0);
    runtime.frame(0.0);
    pass(&mut runtime, 0.25);
    assert!(!has(&runtime, CARD), "off the card, it closes");
}

#[test]
fn the_card_flips_to_the_left_when_the_window_has_no_room_on_the_right() {
    let mut runtime = render("calendar-month");
    let chip = "month/2026-01-17/busy-1";
    point_at(&mut runtime, chip);
    pass(&mut runtime, 0.55);
    let (Some(card), Some(chip)) = (bounds(&runtime, CARD), bounds(&runtime, chip)) else {
        panic!("no card beside a Saturday Event");
    };
    assert!(card[2] <= chip[0], "left of the Event: {card:?} {chip:?}");
    assert!(card[0] >= 8.0, "at least 8 pt inside the window: {card:?}");
}

#[test]
fn a_chip_on_the_way_to_the_card_neither_closes_it_early_nor_opens_its_own_at_once() {
    let mut runtime = render("calendar-month");
    point_at(&mut runtime, REVIEW);
    pass(&mut runtime, 0.55);
    point_at(&mut runtime, "month/2026-01-14/standup");
    pass(&mut runtime, 0.05);
    assert!(has(&runtime, CARD), "the Design review card lingers");
    pass(&mut runtime, 0.2);
    assert!(!has(&runtime, CARD), "it closes on its own timer");
    pass(&mut runtime, 0.4);
    assert!(
        has(&runtime, CARD),
        "the new chip opens 500 ms after the pointer entered it"
    );
}

#[test]
fn the_card_shows_what_the_event_holds() {
    let runtime = render("event-card");
    let labels = labels(&runtime);
    assert!(has(&runtime, CARD));
    for key in [
        "event-card-title",
        "event-card-when",
        "event-card-description",
        "event-card-more",
    ] {
        assert!(labels.iter().any(|(k, _)| k == key), "{key}");
    }
    // Three of five participants, with their answers named, then "+2 more".
    assert_eq!(
        label_of(&labels, "participant-0").as_deref(),
        Some("Ada Lovelace, Accepted")
    );
    assert_eq!(
        label_of(&labels, "participant-2").as_deref(),
        Some("Grace Hopper, Declined")
    );
    assert!(!labels.iter().any(|(k, _)| k == "participant-3"));
    // The Design review is happening at 11:07, so Join is offered, named after its service.
    assert_eq!(
        label_of(&labels, "event-card-join").as_deref(),
        Some("Join Google Meet")
    );
}

#[test]
fn join_shows_only_for_an_event_today_that_has_not_ended() {
    for (chip, joinable) in [
        ("month/2026-01-14/review", true),
        ("month/2026-01-14/standup", false),
        ("month/2026-01-15/planning", false),
    ] {
        let mut runtime = render("calendar-month");
        point_at(&mut runtime, chip);
        pass(&mut runtime, 0.55);
        assert!(has(&runtime, CARD), "{chip}");
        assert_eq!(has(&runtime, "event-card-join"), joinable, "{chip}");
    }
}

#[test]
fn week_blocks_show_the_card_too() {
    let mut runtime = render("calendar-week");
    point_at(&mut runtime, "week/2026-01-14/review");
    pass(&mut runtime, 0.55);
    assert!(has(&runtime, CARD));
}

#[test]
fn changing_the_period_closes_the_card() {
    let mut runtime = render("event-card");
    assert!(has(&runtime, CARD));
    click(&mut runtime, "calendar-next");
    assert!(!has(&runtime, CARD));
}

#[test]
fn the_card_is_352_wide_with_16_pt_around_its_content() {
    let runtime = render("event-card");
    let (Some(card), Some(content)) = (
        bounds(&runtime, CARD),
        bounds(&runtime, "event-card-content"),
    ) else {
        panic!("no card in the event-card scene");
    };
    assert!((card[2] - card[0] - 352.0).abs() < 0.5, "width: {card:?}");
    assert!(
        (content[0] - card[0] - 16.0).abs() < 0.5,
        "left padding: {card:?} {content:?}"
    );
    assert!(
        (card[2] - content[2] - 16.0).abs() < 0.5,
        "right padding: {card:?} {content:?}"
    );
}

#[test]
fn leaving_the_calendar_page_closes_the_card() {
    let mut runtime = render("event-card");
    assert!(has(&runtime, CARD));
    click(&mut runtime, "nav-home");
    pass(&mut runtime, 0.1);
    click(&mut runtime, "nav-calendar");
    pass(&mut runtime, 0.1);
    assert!(
        !has(&runtime, CARD),
        "the card does not come back with the page"
    );
}

#[test]
fn clicking_an_event_whose_card_is_open_opens_the_agenda() {
    let mut runtime = render("calendar-month");
    point_at(&mut runtime, REVIEW);
    pass(&mut runtime, 0.6);
    assert!(has(&runtime, CARD), "the card is open");
    click(&mut runtime, REVIEW);
    assert!(has(&runtime, "page-agenda"), "the Agenda page opens");
}
