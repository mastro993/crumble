//! The Recording and the Player on fixture state, the clock pinned at 11:07 on Wednesday
//! 2026-01-14: the `recording` scene is the Standup's Note recorded since 09:30 with both tracks
//! silent; `note-player` is its finished 12:03 Recording, played to 3:41.

use super::{click, has, label_of, labels, render};
use crumble_ui::Crumble;
use rune::Runtime;

/// What the element keyed `key` draws.
fn drawn(runtime: &Runtime<Crumble>, key: &str) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))?
        .text
}

#[test]
fn the_recording_scene_shows_the_clock_stop_the_pill_and_both_silent_track_lines() {
    let runtime = render("recording");
    let labels = labels(&runtime);
    assert_eq!(label_of(&labels, "recording-stop").as_deref(), Some("Stop"));
    assert!(!has(&runtime, "recording-record"), "a Recording runs");
    // Since 09:30, at 11:07.
    assert_eq!(
        drawn(&runtime, "recording-elapsed").as_deref(),
        Some("1:37:00")
    );
    assert!(
        has(&runtime, "recording-pill"),
        "the header pill shows on the page"
    );
    for key in [
        "recording-hint-system",
        "recording-hint-system-open",
        "recording-hint-mic",
        "recording-hint-mic-open",
    ] {
        assert!(has(&runtime, key), "{key}");
    }
    assert!(!has(&runtime, "recording-failed"));
}

#[test]
fn stop_in_the_recording_scene_gives_way_to_the_player() {
    let mut runtime = render("recording");
    click(&mut runtime, "recording-stop");
    assert!(!has(&runtime, "recording-stop") && !has(&runtime, "recording-pill"));
    assert!(has(&runtime, "recording-play"));
    assert!(
        !has(&runtime, "recording-hint-system"),
        "the lines go with it"
    );
}

#[test]
fn the_note_player_scene_shows_play_the_scrubber_and_the_position() {
    let runtime = render("note-player");
    let labels = labels(&runtime);
    assert_eq!(label_of(&labels, "recording-play").as_deref(), Some("Play"));
    assert!(labels.iter().any(|(key, _)| key == "recording-scrubber"));
    assert_eq!(
        drawn(&runtime, "recording-position").as_deref(),
        Some("3:41 / 12:03")
    );
    assert!(!has(&runtime, "recording-record") && !has(&runtime, "recording-stop"));
    assert!(!has(&runtime, "recording-pill"), "nothing records");
}

#[test]
fn play_becomes_pause_and_back() {
    let mut runtime = render("note-player");
    click(&mut runtime, "recording-play");
    assert_eq!(
        label_of(&labels(&runtime), "recording-play").as_deref(),
        Some("Pause")
    );
    click(&mut runtime, "recording-play");
    assert_eq!(
        label_of(&labels(&runtime), "recording-play").as_deref(),
        Some("Play")
    );
}

#[test]
fn clicking_the_scrubber_seeks() {
    let mut runtime = render("note-player");
    click(&mut runtime, "recording-scrubber");
    let shown = drawn(&runtime, "recording-position");
    assert!(
        shown
            .as_deref()
            .is_some_and(|shown| shown.ends_with("/ 12:03") && shown != "3:41 / 12:03"),
        "the position moved: {shown:?}"
    );
}
