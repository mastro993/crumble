//! The Settings page: its sidebar, its sections and what their controls do.

use super::{click, has, label_of, labels, render};

#[test]
fn settings_lists_its_sections_and_opens_on_general() {
    let runtime = render("settings-general");
    let labels = labels(&runtime);
    for (key, label) in [
        ("settings-nav-general", "General"),
        ("settings-nav-calendars", "Calendars"),
        ("settings-nav-recording", "Recording"),
        ("settings-nav-transcription", "Transcription"),
        ("settings-nav-summary", "Summary"),
        ("settings-nav-intelligence", "Intelligence"),
        ("settings-nav-providers", "Providers"),
        ("settings-nav-local-models", "Local Models"),
    ] {
        assert_eq!(label_of(&labels, key).as_deref(), Some(label), "{key}");
    }
    assert!(has(&runtime, "page-settings"));
    assert!(has(&runtime, "settings-general"), "General is on screen");
    assert!(
        has(&runtime, "settings-first-day-trigger"),
        "its select shows"
    );
}

#[test]
fn picking_a_section_shows_it_beside_the_sidebar() {
    let mut runtime = render("settings-general");
    runtime.click("settings-nav-recording");
    assert!(has(&runtime, "settings-recording"));
    assert!(!has(&runtime, "settings-general"));
    assert!(has(&runtime, "settings-suggest-recording"));
}

#[test]
fn the_sidebar_stays_open_when_the_shared_one_is_collapsed() {
    let runtime = render("settings-collapsed-sidebar");
    assert!(has(&runtime, "sidebar-grip"), "its grip still resizes it");
    let width = runtime
        .accessibility_tree()
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some("sidebar"))
        .and_then(|(_, node)| node.bounds())
        .map(|bounds| bounds.x1 - bounds.x0);
    assert_eq!(width, Some(320.0), "open at the shared width");
}

/// The width the sidebar grip says it holds.
fn grip_value(runtime: &rune::Runtime<crumble_ui::Crumble>) -> Option<f64> {
    (runtime.accessibility_tree().nodes.iter())
        .find(|(_, node)| node.author_id() == Some("sidebar-grip"))
        .and_then(|(_, node)| node.numeric_value())
}

#[test]
fn dragging_the_settings_grip_resizes_the_agenda_list_without_opening_it() {
    let mut runtime = render("settings-collapsed-sidebar");
    let Some((x, y)) = runtime.find("sidebar-grip") else {
        panic!("no grip");
    };
    runtime.pointer_down(x, y);
    runtime.pointer_move(x + 60.0, y);
    runtime.frame(0.2);
    runtime.pointer_up(x + 60.0, y);
    runtime.frame(1.0 / 60.0);
    assert_eq!(grip_value(&runtime), Some(380.0));

    click(&mut runtime, "nav-agenda");
    assert!(
        !has(&runtime, "sidebar-grip"),
        "the Agenda list stays collapsed"
    );
    click(&mut runtime, "sidebar-toggle");
    assert_eq!(
        grip_value(&runtime),
        Some(380.0),
        "it opens at the width Settings left"
    );
}

/// Whether the switch or checkbox keyed `key` shows on.
fn on(runtime: &rune::Runtime<crumble_ui::Crumble>, key: &str) -> Option<bool> {
    runtime
        .accessibility_tree()
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some(key))
        .map(|(_, node)| format!("{:?}", node.toggled()).contains("True"))
}

#[test]
fn calendars_lists_each_account_with_its_alias_in_the_title_and_a_switch_per_calendar() {
    let runtime = render("settings-calendars");
    let labels = labels(&runtime);
    assert_eq!(
        label_of(&labels, "settings-account-work").as_deref(),
        Some("Day job (Work)")
    );
    assert_eq!(
        label_of(&labels, "settings-account-home").as_deref(),
        Some("Home")
    );
    for key in [
        "settings-account-work/enabled",
        "settings-account-work/alias",
        "settings-calendar-work-cal",
        "settings-account-home/enabled",
        "settings-calendar-home-cal",
    ] {
        assert!(has(&runtime, key), "{key}");
    }
}

#[test]
fn an_account_switch_turns_it_off_and_back_on() {
    let mut runtime = render("settings-calendars");
    assert_eq!(on(&runtime, "settings-account-home/enabled"), Some(true));
    runtime.click("settings-account-home/enabled");
    assert_eq!(on(&runtime, "settings-account-home/enabled"), Some(false));
    assert_eq!(
        on(&runtime, "settings-calendar-home-cal"),
        Some(true),
        "its Calendar keeps its own switch as it was"
    );
    runtime.click("settings-calendar-home-cal");
    assert_eq!(on(&runtime, "settings-calendar-home-cal"), Some(false));
}

#[test]
fn typing_an_alias_saves_it_at_each_keystroke() {
    let mut runtime = render("settings-calendars");
    runtime.click("settings-account-home/alias");
    runtime.paste("Family");
    runtime.frame(1.0 / 60.0);
    assert_eq!(
        label_of(&labels(&runtime), "settings-account-home").as_deref(),
        Some("Family (Home)")
    );
}

#[test]
fn recording_warns_only_while_notifications_are_denied() {
    let denied = render("settings-recording");
    assert!(has(&denied, "settings-notifications-off"));
    assert!(has(&denied, "settings-open-notifications"));
    let mut allowed = render("settings-general");
    allowed.click("settings-nav-recording");
    assert!(!has(&allowed, "settings-notifications-off"));
}

#[test]
fn the_suggest_switch_flips() {
    let mut runtime = render("settings-recording");
    assert_eq!(on(&runtime, "settings-suggest-recording"), Some(true));
    runtime.click("settings-suggest-recording");
    assert_eq!(on(&runtime, "settings-suggest-recording"), Some(false));
    assert!(
        !has(&runtime, "settings-notifications-off"),
        "the line goes with the switch"
    );
}

fn value_of(runtime: &rune::Runtime<crumble_ui::Crumble>, key: &str) -> String {
    runtime
        .accessibility_tree()
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some(key))
        .map(|(_, node)| format!("{:?}", node.value()))
        .unwrap_or_default()
}

#[test]
fn first_day_of_week_starts_on_monday_and_follows_the_pick() {
    let mut runtime = render("settings-general");
    assert!(value_of(&runtime, "settings-first-day-trigger").contains("Monday"));
    runtime.click("settings-first-day-trigger");
    runtime.click("settings-first-day-option-sun");
    assert!(value_of(&runtime, "settings-first-day-trigger").contains("Sunday"));
}
