//! Each scene renders headless on fixture state and shows what its page promises: the keys and
//! accessibility labels the views set.

use chrono::{DateTime, Local, TimeZone};
use crumble_ui::{Crumble, SCENES, SIZE, fixture, spec};
use rune::{App, Env, Runtime};
use std::time::SystemTime;

// A target's root file looks for its modules beside it, so each area names its own file.
#[path = "screens/accessibility.rs"]
mod accessibility;
#[path = "screens/agenda.rs"]
mod agenda;
#[path = "screens/calendar.rs"]
mod calendar;
#[path = "screens/calendars_popover.rs"]
mod calendars_popover;
#[path = "screens/keyboard.rs"]
mod keyboard;
#[path = "screens/local_models.rs"]
mod local_models;
#[path = "screens/note.rs"]
mod note;
#[path = "screens/providers.rs"]
mod providers;
#[path = "screens/recording.rs"]
mod recording;
#[path = "screens/settings.rs"]
mod settings;
#[path = "screens/transcripts.rs"]
mod transcripts;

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
    draw(state)
}

fn draw(mut state: Crumble) -> Runtime<Crumble> {
    let app = App::new(spec());
    // Jobs such as downloads report through the app's handle.
    state.connect(&app.handle());
    let mut runtime = app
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
    assert_eq!(
        names,
        [
            "shell",
            "calendar-week",
            "calendar-month",
            "calendar-year",
            "event-card",
            "agenda",
            "agenda-row-menu",
            "note",
            "note-empty",
            "recording",
            "transcript",
            "summary",
            "consent",
            "note-player",
            "settings-general",
            "settings-calendars",
            "settings-collapsed-sidebar",
            "calendars-popover",
            "calendars-popover-menu",
            "calendars-popover-connect",
            "calendars-popover-denied",
            "calendars-popover-empty",
            "calendars-popover-disabled",
            "local-models",
            "local-models-delete",
            "settings-recording",
            "settings-transcription",
            "settings-summary",
            "settings-intelligence",
            "providers",
            "provider-dialog",
        ]
    );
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

/// The edges `[left, top, right, bottom]` of the element keyed `key`, in window points, unless
/// it is on its way out.
fn bounds(runtime: &Runtime<Crumble>, key: &str) -> Option<[f64; 4]> {
    let element = runtime
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key) && !e.exiting)?;
    let [x, y, w, h] = element.rect.map(f64::from);
    Some([x, y, x + w, y + h])
}

/// Whether the element keyed `key` is selected, as an Agenda row is.
fn is_selected(runtime: &Runtime<Crumble>, key: &str) -> bool {
    runtime
        .accessibility_tree()
        .nodes
        .iter()
        .any(|(_, node)| node.author_id() == Some(key) && node.is_selected() == Some(true))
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

/// The pointer moved onto the middle of the element keyed `key` as drawn, then a press and
/// release there, then two frames.
fn click(runtime: &mut Runtime<Crumble>, key: &str) {
    let Some((x, y)) = runtime.find(key) else {
        panic!("nothing keyed {key} to click");
    };
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
}

fn has(runtime: &Runtime<Crumble>, key: &str) -> bool {
    labels(runtime).iter().any(|(k, _)| k == key)
}

#[test]
fn the_header_buttons_take_their_own_presses_on_the_calendar_page() {
    let mut runtime = render("calendar-week");
    click(&mut runtime, "nav-back");
    assert!(has(&runtime, "page-home"), "Back opens Home");
    click(&mut runtime, "nav-forward");
    assert!(has(&runtime, "page-calendar"), "Forward returns");
}

/// What the `calendar-week` scene shows after `change` ran on its state.
fn calendar_after(change: impl FnOnce(&mut Crumble)) -> Runtime<Crumble> {
    let mut state = fixture::state(now());
    let Some((_, apply)) = SCENES.iter().find(|(name, _)| *name == "calendar-week") else {
        panic!("no calendar-week scene");
    };
    apply(&mut state);
    change(&mut state);
    draw(state)
}

fn title(runtime: &Runtime<Crumble>) -> Option<String> {
    runtime
        .accessibility_tree()
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some("calendar-title"))
        .map(|(_, node)| format!("{:?}", node.value()))
}

#[test]
fn previous_and_next_move_the_period_and_today_comes_back_by_the_pinned_clock() {
    let this_week = title(&calendar_after(|_| {}));
    assert!(this_week.is_some());
    let next = calendar_after(|s| s.calendar_step(true));
    let previous = calendar_after(|s| s.calendar_step(false));
    assert_ne!(title(&next), this_week);
    assert_ne!(title(&previous), this_week);
    assert_ne!(title(&next), title(&previous));
    assert!(!has(&calendar_after(|_| {}), "calendar-today"));
    assert!(has(&next, "calendar-today"));

    let mut runtime = next;
    click(&mut runtime, "calendar-today");
    assert_eq!(title(&runtime), this_week, "Today goes to the pinned date");
    assert!(!has(&runtime, "calendar-today"));
}
