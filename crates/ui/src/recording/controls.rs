//! The Recording's controls: Record, the running Recording with Stop, the Player, the lines under
//! the card when a track stays silent or a Recording failed, and the header pill.

use super::clock::{clock, elapsed, next_second};
use crate::crumble::Crumble;
use crate::icons;
use crumble_notes::Note;
use crumble_theme::{Surfaces, kit};
use rune::{Cx, El, Tx, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Slider};
use std::time::Duration;

/// How long a track may stay silent before its line shows.
const SILENCE_LINE_AFTER: Duration = Duration::from_secs(10);
/// The scrubber's width.
const SCRUBBER_WIDTH: f32 = 140.0;
/// System Settings › Privacy & Security › Screen & System Audio Recording.
const SYSTEM_AUDIO_SETTINGS: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture";
/// System Settings › Privacy & Security › Microphone.
const MICROPHONE_SETTINGS: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone";

pub(crate) const RECORD_KEY: &str = "recording-record";
pub(crate) const EMPTY_RECORD_KEY: &str = "note-empty-record";
pub(crate) const STOP_KEY: &str = "recording-stop";
pub(crate) const ELAPSED_KEY: &str = "recording-elapsed";
pub(crate) const PLAY_KEY: &str = "recording-play";
pub(crate) const SCRUBBER_KEY: &str = "recording-scrubber";
pub(crate) const POSITION_KEY: &str = "recording-position";
pub(crate) const SYSTEM_LINE_KEY: &str = "recording-hint-system";
pub(crate) const SYSTEM_BUTTON_KEY: &str = "recording-hint-system-open";
pub(crate) const MIC_LINE_KEY: &str = "recording-hint-mic";
pub(crate) const MIC_BUTTON_KEY: &str = "recording-hint-mic-open";
pub(crate) const FAILED_KEY: &str = "recording-failed";
pub(crate) const PILL_KEY: &str = "recording-pill";

/// The card's trailing controls for the shown `note`: the running Recording with Stop, the
/// Player once recorded, or Record. Nothing for a Recording with no stored length, as one that
/// runs elsewhere or cannot be read has no controls.
pub(crate) fn card_controls(
    s: &Crumble,
    cx: &mut Cx<Crumble>,
    ui: &Surfaces,
    note: &Note,
) -> Option<El> {
    let k = kit(ui.dark);
    if let Some(active) = s
        .recording
        .active
        .as_ref()
        .filter(|a| a.target.note == note.id)
    {
        wake(s, cx);
        let shown = elapsed(active.started_at, cx.wall_time());
        let stop = Button::new("Stop")
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .leading(icon(&icons::STOP, 14.0).color(ui.ink))
            .on_press(Crumble::stop)
            .build(k)
            .key(STOP_KEY);
        return Some(
            row()
                .gap(8.0)
                .center_y()
                .child(red_dot(ui))
                .child(
                    text(clock(shown))
                        .key(ELAPSED_KEY)
                        .font(k.ty.text_small)
                        .color(ui.muted),
                )
                .child(stop),
        );
    }
    if let Some(playback) = s.note.playback.as_ref().filter(|p| p.note() == &note.id) {
        let (glyph, label) = if playback.playing {
            (&icons::PAUSE, "Pause")
        } else {
            (&icons::PLAY, "Play")
        };
        let play = IconButton::new(glyph)
            .variant(IconButtonVariant::GhostMuted)
            .label(label)
            .help(label)
            .side(28.0)
            .on_press(|s: &mut Crumble, tx: &mut Tx| s.toggle_playback(tx))
            .build(k)
            .key(PLAY_KEY);
        let text_of = format!("{} / {}", clock(playback.position), clock(playback.length));
        let scrubber = Slider::new(SCRUBBER_KEY, playback.position.as_secs_f32())
            .range(0.0..=playback.length.as_secs_f32().max(0.1))
            .step(0.1)
            .control_size(ControlSize::Small)
            .width(SCRUBBER_WIDTH)
            .label("Position")
            .hide_label()
            .value_text(text_of.clone())
            .on_change(|s: &mut Crumble, to: f32, _| {
                s.seek(Duration::from_secs_f32(to.max(0.0)));
            })
            .build(k);
        return Some(
            row().gap(8.0).center_y().child(play).child(scrubber).child(
                text(text_of)
                    .key(POSITION_KEY)
                    .font(k.ty.text_small)
                    .color(ui.muted),
            ),
        );
    }
    if note.recording.is_some() {
        return None;
    }
    Some(record_button(s, ui, RECORD_KEY, ButtonVariant::Ghost))
}

/// The empty state's Record: makes a Note for the Event and records it at once.
pub(crate) fn empty_record(s: &Crumble, ui: &Surfaces) -> El {
    record_button(s, ui, EMPTY_RECORD_KEY, ButtonVariant::Outline)
}

/// Record, or Record greyed out with the recording Note's name when another Note records.
fn record_button(s: &Crumble, ui: &Surfaces, key: &'static str, variant: ButtonVariant) -> El {
    let button = Button::new("Record")
        .variant(variant)
        .control_size(ControlSize::Small)
        .leading(icon(&icons::MIC, 14.0).color(ui.ink));
    let button = match s.recording.recording_name() {
        // Stays focusable, so its tooltip is found.
        Some(name) => button
            .aria_disabled(true)
            .help(format!("Recording “{name}”")),
        None if key == EMPTY_RECORD_KEY => button.on_press(|s: &mut Crumble, tx: &mut Tx| {
            s.record_new_note(tx);
        }),
        None => button.on_press(|s: &mut Crumble, tx: &mut Tx| s.record(tx)),
    };
    button.build(kit(ui.dark)).key(key)
}

/// Under the card, while the shown Note records: a line for each track that has stayed silent
/// since the start, with a button to the System Settings pane that allows it.
pub(crate) fn silence_lines(s: &Crumble, cx: &Cx<Crumble>, ui: &Surfaces, note: &Note) -> Vec<El> {
    let Some(active) = s
        .recording
        .active
        .as_ref()
        .filter(|a| a.target.note == note.id)
    else {
        return Vec::new();
    };
    if elapsed(active.started_at, cx.wall_time()) < SILENCE_LINE_AFTER {
        return Vec::new();
    }
    let mut lines = Vec::new();
    if active.system_silent {
        lines.push(silence_line(
            ui,
            SYSTEM_LINE_KEY,
            SYSTEM_BUTTON_KEY,
            "No sound from the Mac yet. If a call is playing, allow Crumble in System Settings › \
             Privacy & Security › Screen & System Audio Recording.",
            SYSTEM_AUDIO_SETTINGS,
        ));
    }
    if active.mic_silent {
        lines.push(silence_line(
            ui,
            MIC_LINE_KEY,
            MIC_BUTTON_KEY,
            "No sound from the microphone yet. Allow Crumble in System Settings › Privacy & \
             Security › Microphone.",
            MICROPHONE_SETTINGS,
        ));
    }
    lines
}

fn silence_line(
    ui: &Surfaces,
    key: &'static str,
    button_key: &'static str,
    words: &'static str,
    pane: &'static str,
) -> El {
    let k = kit(ui.dark);
    row()
        .key(key)
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text(words)
                .wrap()
                .grow(1.0)
                .shrink()
                .font(k.ty.text_xsmall)
                .color(ui.muted),
        )
        .child(
            Button::new("Open System Settings")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(move |_: &mut Crumble, tx: &mut Tx| {
                    if let Err(error) = tx.open_url(pane) {
                        eprintln!("Could not open System Settings: {error}");
                    }
                })
                .build(k)
                .key(button_key)
                .shrink_by(0.0),
        )
}

/// "Couldn't record" under the Note whose Recording last failed.
pub(crate) fn failed_line(s: &Crumble, ui: &Surfaces, note: &Note) -> Option<El> {
    s.recording.failed_for(&note.id).then(|| {
        text("Couldn't record")
            .key(FAILED_KEY)
            .font(kit(ui.dark).ty.text_xsmall)
            .color(ui.danger)
    })
}

/// The header's "● Recording · 12:03" pill while a Recording runs; it opens that Note.
pub(crate) fn pill(s: &Crumble, cx: &mut Cx<Crumble>, ui: &Surfaces) -> Option<El> {
    let active = s.recording.active.as_ref()?;
    wake(s, cx);
    let shown = elapsed(active.started_at, cx.wall_time());
    let label = format!("Recording · {}", clock(shown));
    Some(
        Button::new(label)
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .leading(red_dot(ui))
            .help(format!("Open “{}”", active.target.name))
            .on_press(|s: &mut Crumble| s.open_recording())
            .build(kit(ui.dark))
            .key(PILL_KEY)
            .no_window_drag(),
    )
}

/// Asks to be drawn again when the elapsed time next gains a second.
fn wake(s: &Crumble, cx: &mut Cx<Crumble>) {
    if let Some(active) = &s.recording.active {
        cx.wake_at_wall_time(next_second(active.started_at, cx.wall_time()));
    }
}

fn red_dot(ui: &Surfaces) -> El {
    el().size(8.0, 8.0).radius(4.0).fill(ui.danger)
}
