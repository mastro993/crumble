//! The Transcript tab: the job's progress, why it failed, an offer to transcribe a Recording no
//! job took, or the Transcript and who made it, each line with its time, which seeks the Player.

use super::{Failure, Stage};
use crate::crumble::Crumble;
use crate::provider_reads::SettingsTarget;
use crate::recording::clock::clock;
use crumble_notes::{Note, Track};
use crumble_remote::{Job, Provider};
use crumble_theme::{Surfaces, kit};
use rune::{El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Progress};

/// The width of the time column, so the columns after it line up whatever the time's digits.
const TIME_WIDTH: f32 = 48.0;
/// The width of the "You" and "Others" column.
const SPEAKER_WIDTH: f32 = 52.0;
/// Space around the tab's content inside the card.
const PADDING: f32 = 12.0;

pub(crate) const TAB_KEY: &str = "transcript";
pub(crate) const STATUS_KEY: &str = "transcript-status";
pub(crate) const PROGRESS_KEY: &str = "transcript-progress";
pub(crate) const RETRY_KEY: &str = "transcript-retry";
pub(crate) const START_KEY: &str = "transcript-start";
pub(crate) const SETTINGS_KEY: &str = "transcript-settings";
pub(crate) const LOCAL_MODELS_KEY: &str = "transcript-local-models";
pub(crate) const BY_KEY: &str = "transcript-by";
pub(crate) const EMPTY_KEY: &str = "transcript-empty";
/// Key of the line `index`, and of the link in its time column.
pub(crate) fn line_key(index: usize) -> String {
    format!("transcript-line-{index}")
}
pub(crate) fn time_key(index: usize) -> String {
    format!("transcript-time-{index}")
}

/// The Transcript tab of the shown `note`.
pub(crate) fn tab(s: &Crumble, ui: &Surfaces, note: &Note) -> El {
    let k = kit(ui.dark);
    let body = col().key(TAB_KEY).w_full().gap(8.0).padding(PADDING);
    let transcription = &s.transcription;
    if let Some(job) = transcription.job(&note.id) {
        let (status, fraction) = match &job.stage {
            Stage::Starting => ("Transcribing…".to_owned(), None),
            Stage::Downloading { language, fraction } => (
                format!(
                    "Downloading the speech model for {language}… {}",
                    percent(*fraction)
                ),
                Some(*fraction),
            ),
            Stage::Transcribing(fraction) => (
                format!("Transcribing… {}", percent(*fraction)),
                Some(*fraction),
            ),
        };
        return body
            .child(status_text(k, ui, status))
            .child(Progress::new(fraction).build(k).key(PROGRESS_KEY));
    }
    if transcription.busy(&note.id) {
        return body.child(status_text(k, ui, "Waiting to transcribe…".to_owned()));
    }
    if let Some(failure) = transcription.failed.get(&note.id) {
        if matches!(failure, Failure::Unsupported { .. }) {
            return body.child(status_text(k, ui, failure.message()));
        }
        let provider = failure.provider();
        let id = note.id.clone();
        return body.child(line(
            k,
            ui,
            failure.message(),
            action("Try again", RETRY_KEY, k, move |s: &mut Crumble| {
                s.transcribe(id.clone(), Some(provider), true)
            }),
        ));
    }
    let Some(made) = &note.transcript else {
        return body.child(offer(s, k, ui, note));
    };
    let lines = s
        .note
        .transcript
        .iter()
        .enumerate()
        .map(|(index, segment)| {
            let start = segment.start;
            let who = match segment.track {
                Track::Mic => "You",
                Track::System => "Others",
            };
            let seek = Button::new(clock(start))
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Mini)
                .on_press(move |s: &mut Crumble| s.seek(start))
                .build(k)
                .key(time_key(index))
                .label(format!("Play from {}", clock(start)));
            row()
                .key(line_key(index))
                .gap(12.0)
                .items_start()
                .child(el().w(TIME_WIDTH).shrink_by(0.0).child(seek))
                .child(
                    el().w(SPEAKER_WIDTH)
                        .shrink_by(0.0)
                        .child(text(who).font(k.ty.text_small).color(ui.muted)),
                )
                .child(
                    text(segment.text.clone())
                        .wrap()
                        .grow(1.0)
                        .shrink()
                        .font(k.ty.text_small)
                        .color(ui.ink),
                )
        });
    // ponytail: every line is built each frame; build only the visible ones if hour-long
    // Transcripts feel slow.
    body.child(
        text(transcribed_by(&made.provider, &made.model))
            .key(BY_KEY)
            .font(k.ty.text_xsmall)
            .color(ui.muted),
    )
    .children(s.note.transcript.is_empty().then(|| {
        text("No speech was heard.")
            .key(EMPTY_KEY)
            .font(k.ty.text_small)
            .color(ui.muted)
    }))
    .children(lines)
}

/// What a finished Recording no job took offers: one stopped by quitting, one the user did not
/// agree to send, or one whose Transcript was never asked for.
fn offer(s: &Crumble, k: &Kit, ui: &Surfaces, note: &Note) -> El {
    let provider = s.transcription_provider();
    if !s.ready_for(provider, Job::Transcription) {
        let (message, key, target) = if provider == Provider::Local {
            (
                format!(
                    "Not transcribed yet. {} isn't downloaded.",
                    s.local_model_name()
                ),
                LOCAL_MODELS_KEY,
                SettingsTarget::LocalModels,
            )
        } else {
            (
                format!(
                    "Not transcribed yet. Finish setting up {} in Settings.",
                    provider.name()
                ),
                SETTINGS_KEY,
                SettingsTarget::Providers,
            )
        };
        return line(
            k,
            ui,
            message,
            action("Open Settings", key, k, move |s: &mut Crumble| {
                s.open_settings(target)
            }),
        );
    }
    let id = note.id.clone();
    line(
        k,
        ui,
        "Not transcribed yet".to_owned(),
        action(
            format!("Transcribe with {}", s.transcriber_name(provider)),
            START_KEY,
            k,
            move |s: &mut Crumble| s.transcribe(id.clone(), Some(provider), true),
        ),
    )
}

/// An outlined small button.
pub(crate) fn action(
    label: impl Into<String>,
    key: &'static str,
    k: &Kit,
    press: impl Fn(&mut Crumble) + 'static,
) -> El {
    Button::new(label)
        .variant(ButtonVariant::Outline)
        .control_size(ControlSize::Small)
        .on_press(press)
        .build(k)
        .key(key)
}

/// A line of muted text with an action at its end.
pub(crate) fn line(k: &Kit, ui: &Surfaces, message: String, action: El) -> El {
    row()
        .gap(8.0)
        .center_y()
        .child(
            text(message)
                .key(STATUS_KEY)
                .wrap()
                .grow(1.0)
                .shrink()
                .font(k.ty.text_small)
                .color(ui.muted),
        )
        .child(action)
}

/// A line of muted text.
pub(crate) fn status_text(k: &Kit, ui: &Surfaces, message: String) -> El {
    text(message)
        .key(STATUS_KEY)
        .wrap()
        .font(k.ty.text_small)
        .color(ui.muted)
}

/// "Transcribed by Apple, on this Mac", or by a Local or remote Provider and its Model.
pub(crate) fn transcribed_by(provider: &str, model: &str) -> String {
    match Provider::from_id(provider) {
        Some(Provider::Apple) => "Transcribed by Apple, on this Mac".to_owned(),
        Some(provider) => format!("Transcribed by {} · {model}", provider.name()),
        None => format!("Transcribed by {provider} · {model}"),
    }
}

/// `42%`.
pub(crate) fn percent(fraction: f32) -> String {
    format!("{:.0}%", (fraction * 100.0).clamp(0.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::{percent, transcribed_by};

    #[test]
    fn transcribed_by_names_the_provider_and_a_remote_model() {
        assert_eq!(
            transcribed_by("apple", "Apple SpeechAnalyzer"),
            "Transcribed by Apple, on this Mac"
        );
        assert_eq!(
            transcribed_by("openai-compatible", "whisper-1"),
            "Transcribed by OpenAI-compatible server · whisper-1"
        );
        assert_eq!(
            transcribed_by("openai", "gpt-transcribe"),
            "Transcribed by OpenAI · gpt-transcribe"
        );
    }

    #[test]
    fn percent_rounds_and_stays_in_range() {
        assert_eq!(percent(0.0), "0%");
        assert_eq!(percent(0.424), "42%");
        assert_eq!(percent(1.2), "100%");
    }
}
