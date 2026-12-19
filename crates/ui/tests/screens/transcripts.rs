//! The scenes of Transcripts and Summaries on fixture state: the Standup's Note with a 12:03
//! Recording, its Transcript tab, its Summary tab, and the question about sending audio to a
//! remote Model. The text is made up.

use super::{click, has, label_of, labels, render};
use crumble_ui::Crumble;
use rune::Runtime;

/// What the element keyed `key` draws.
fn drawn(runtime: &Runtime<Crumble>, key: &str) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key) && !element.exiting)?
        .text
}

#[test]
fn the_transcript_scene_lists_each_line_with_its_time_and_who_made_it() {
    let runtime = render("transcript");
    let labels = labels(&runtime);
    assert!(has(&runtime, "transcript"));
    for (index, time) in ["0:04", "0:19", "1:02", "1:05"].into_iter().enumerate() {
        assert!(
            has(&runtime, &format!("transcript-line-{index}")),
            "line {index}"
        );
        assert_eq!(
            label_of(&labels, &format!("transcript-time-{index}")).as_deref(),
            Some(format!("Play from {time}").as_str())
        );
    }
    assert_eq!(
        drawn(&runtime, "transcript-by").as_deref(),
        Some("Transcribed by Apple, on this Mac")
    );
    assert!(!has(&runtime, "transcript-empty") && !has(&runtime, "transcript-retry"));
}

#[test]
fn a_line_of_the_transcript_seeks_the_player() {
    let mut runtime = render("transcript");
    click(&mut runtime, "transcript-time-2");
    assert_eq!(
        drawn(&runtime, "recording-position").as_deref(),
        Some("1:02 / 12:03")
    );
}

#[test]
fn the_summary_scene_renders_the_summary_and_names_its_model() {
    let runtime = render("summary");
    assert!(has(&runtime, "summary") && has(&runtime, "summary-text"));
    assert!(
        drawn(&runtime, "summary-by").is_some_and(
            |by| by.starts_with("Summarized by Apple") && by.ends_with("Foundation Models")
        ),
        "who made it"
    );
    assert!(!has(&runtime, "summary-start") && !has(&runtime, "summary-retry"));
}

#[test]
fn the_consent_scene_asks_before_sending_and_offers_both_answers() {
    let mut runtime = render("consent");
    let labels = labels(&runtime);
    assert!(has(&runtime, "consent-send") && has(&runtime, "consent-dont-send"));
    assert_eq!(label_of(&labels, "consent-send").as_deref(), Some("Send"));
    assert_eq!(
        label_of(&labels, "consent-dont-send").as_deref(),
        Some("Don't send")
    );
    let asked = runtime.elements().into_iter().any(|element| {
        element
            .text
            .as_deref()
            .is_some_and(|text| text.starts_with("Send this Recording to OpenAI"))
    });
    assert!(asked, "the title names the Provider");
    click(&mut runtime, "consent-dont-send");
    assert!(!has(&runtime, "consent-send"), "Don't send closes it");
}
