//! The Settings page: its sidebar, its sections and what their controls do.

use super::{has, label_of, labels, render};

#[test]
fn settings_lists_its_sections_and_opens_on_general() {
    let runtime = render("settings-general");
    let labels = labels(&runtime);
    for (key, label) in [
        ("settings-nav-general", "General"),
        ("settings-nav-calendars", "Calendars"),
        ("settings-nav-recording", "Recording"),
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
    assert!(has(&runtime, "settings-nav-general"));
    assert!(has(&runtime, "settings-grip"), "its grip still resizes it");
}
