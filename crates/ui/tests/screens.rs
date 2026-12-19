//! Each scene renders headless on fixture state and shows what its page promises: the keys and
//! accessibility labels the views set.

use chrono::{DateTime, Local, TimeZone};
use crumble_ui::{Crumble, SCENES, SIZE, fixture, spec};
use rune::{App, Env, Runtime};
use std::time::SystemTime;

/// A Wednesday at 11:07, so the fixture's overlap, the now line and the opening scroll all show.
fn now() -> DateTime<Local> {
    match Local.with_ymd_and_hms(2026, 1, 14, 11, 7, 0).single() {
        Some(now) => now,
        None => panic!("11:07 on 2026-01-14 is not one local time"),
    }
}

/// The scene on fixture state, drawn twice: once to lay out, once for what the first frame set.
fn render(scene: &str) -> Runtime<Crumble> {
    let mut state = fixture::state(now());
    let Some((_, apply)) = SCENES.iter().find(|(name, _)| *name == scene) else {
        panic!("no scene named {scene}");
    };
    apply(&mut state);
    let mut runtime = App::new(spec())
        .with_state(state)
        .headless_runtime(SIZE, Env::new(false, 1.0));
    runtime.set_wall_time(SystemTime::from(now()));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
    runtime
}

/// The accessibility labels of the nodes the views keyed.
fn labels(runtime: &Runtime<Crumble>) -> Vec<(String, Option<String>)> {
    runtime
        .accessibility_tree()
        .nodes
        .iter()
        .filter_map(|(_, node)| {
            Some((
                node.author_id()?.to_owned(),
                node.label().map(str::to_owned),
            ))
        })
        .collect()
}

fn label_of(labels: &[(String, Option<String>)], key: &str) -> Option<String> {
    labels.iter().find(|(k, _)| k == key)?.1.clone()
}

#[test]
fn every_scene_is_listed_once() {
    let names: Vec<_> = SCENES.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["shell", "calendar-week"]);
}

#[test]
fn the_shell_scene_shows_the_rail_and_a_header_that_can_go_back() {
    let runtime = render("shell");
    let labels = labels(&runtime);
    for (key, label) in [
        ("nav-home", "Home"),
        ("nav-agenda", "Agenda"),
        ("nav-calendar", "Calendar"),
        ("nav-chat", "Chat"),
        ("nav-settings", "Settings"),
        ("nav-back", "Back"),
    ] {
        assert_eq!(label_of(&labels, key).as_deref(), Some(label), "{key}");
    }
    assert!(
        labels.iter().any(|(key, _)| key == "page-title"),
        "Home shows its title"
    );
}

#[test]
fn the_calendar_week_scene_places_events_and_opens_at_eight() {
    let runtime = render("calendar-week");
    let labels = labels(&runtime);
    // Wednesday 2026-01-14: two overlapping Events share a column, a short one stays tall enough.
    for (key, title) in [
        ("week/2026-01-14/standup", "Standup"),
        ("week/2026-01-14/review", "Design review"),
        ("week/2026-01-14/coffee", "Coffee with Sam"),
        ("week/2026-01-14/quick", "Quick sync"),
        ("week/2026-01-15/planning", "Planning"),
        ("week/2026-01-16/offsite", "Offsite"),
    ] {
        assert_eq!(label_of(&labels, key).as_deref(), Some(title), "{key}");
    }
    assert_eq!(
        runtime.scroll_offset_f64("week-hours").map(|(_, y)| y),
        Some(8.0 * 48.0)
    );
    assert!(
        labels.iter().any(|(key, _)| key == "week-now-time"),
        "the red line labels the time"
    );
    assert!(labels.iter().any(|(key, _)| key == "calendar-title"));
}
