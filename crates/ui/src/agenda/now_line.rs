//! The Now line: a thin, faint red line of rounded dashes across the whole column, between two
//! rows with a little space on either side. Under the pointer the current time, to the second,
//! in a red chip, slides in from the left and fades in beside the line's trailing end, outside
//! the column, and slides on to the right and fades out after.

use crate::crumble::Crumble;
use chrono::{DateTime, Local};
use crumble_theme::{CONTENT_PADDING, Surfaces, kit};
use rune::{
    Align, Color, El, LineCap, Shape, Side, Spring, SpringPair, StrokeStyle, Transition, Tx, el,
    row, text,
};

/// The key of the line's row, which the chip anchors to.
pub(super) const KEY: &str = "agenda-now";
/// Thickness of the line.
const LINE: f32 = 2.0;
/// Diameter of the dot that starts the line, as on the Calendar's current time line.
const DOT: f32 = 8.0;
/// Length of each rounded dash of the line, and the gap between two, as drawn.
const DASH: f32 = 6.0;
const GAP: f32 = 4.0;
/// Strength of the red in the line, quieter than the time's chip.
const LINE_OPACITY: f32 = 0.5;
/// Space between the line and the rows above and below it.
const SPACE: f32 = 3.0;
/// Height of the line's row: the line and its space.
pub(super) const HEIGHT: f32 = LINE + 2.0 * SPACE;
/// Space between the column's edge and the chip.
const CHIP_GAP: f32 = 6.0;
/// How far left of its place the chip starts as it enters, and right of it it ends as it leaves.
const CHIP_SLIDE: f32 = 4.0;
/// Seconds the chip takes to enter or leave.
const CHIP_SECONDS: f32 = 0.18;
/// Height of the chip.
const CHIP_HEIGHT: f32 = 16.0;
/// A line longer than any column; the row clips it.
const LONGEST: f32 = 4000.0;

/// The line's row. The pointer on it shows the time (see [`chip`]); the row is the strip the
/// pointer hovers, which Rune keeps from spilling over the rows around it.
pub(super) fn view(s: &Crumble, ui: &Surfaces, _now: DateTime<Local>) -> El {
    let _ = s;
    let red = ui.danger;
    // The dashes carry round caps, which add half the line's thickness to each end.
    let dashes = StrokeStyle::new()
        .with_cap(LineCap::Round)
        .with_dash_array([DASH - LINE, GAP + LINE]);
    let line = Shape::new().stroke_styled(
        vec![[0.0, LINE / 2.0], [LONGEST, LINE / 2.0]],
        false,
        LINE,
        dashes,
        red.alpha(LINE_OPACITY),
    );
    row()
        .key(KEY)
        .w_full()
        .h(HEIGHT)
        .label("Now")
        .on_hover_change(|s: &mut Crumble, over, tx: &mut Tx| {
            s.agenda.over_now = over;
            tx.animated();
        })
        // Starts where the day headers and the Event color bars do and runs on to the column's
        // trailing edge.
        .child(
            el().absolute(CONTENT_PADDING, SPACE)
                .pin(Some(CONTENT_PADDING), Some(SPACE), Some(0.0), None)
                .h(LINE)
                .clip_soft(0.0)
                .shape(line),
        )
        .child(
            el().absolute(CONTENT_PADDING - DOT / 2.0, SPACE + (LINE - DOT) / 2.0)
                .size(DOT, DOT)
                .radius(DOT / 2.0)
                .fill(red),
        )
}

/// The current time with seconds in a red chip with white text and tabular figures, beside the
/// line's trailing end. It is mounted in the window's overlay layer, so the column's clip does
/// not cut it.
pub(super) fn chip(ui: &Surfaces, now: DateTime<Local>, reduced_motion: bool) -> El {
    let k = kit(ui.dark);
    let slide = |x: f32| Transition::offset(x, 0.0).combined(Transition::opacity());
    let motion = if reduced_motion {
        Transition::none()
    } else {
        Transition::asymmetric(slide(-CHIP_SLIDE), slide(CHIP_SLIDE)).springs(SpringPair::new(
            Spring::new(CHIP_SECONDS, 0.0),
            Spring::new(CHIP_SECONDS, 0.0),
        ))
    };
    row()
        .key("agenda-now-time")
        .h(CHIP_HEIGHT)
        .px(8.0)
        .center()
        .radius(CHIP_HEIGHT / 2.0)
        .fill(ui.danger)
        .label("Time")
        .child(
            text(now.format("%H:%M:%S").to_string())
                .font(k.ty.text_xsmall_medium)
                .font_features([(*b"tnum", 1)])
                .color(Color::WHITE),
        )
        .anchored(KEY, Side::Right, Align::Center, CHIP_GAP)
        .transition(motion)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_holds_the_line_and_its_space() {
        assert_eq!(HEIGHT, 8.0);
    }
}
