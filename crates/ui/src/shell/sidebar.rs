//! The sidebar column of a page with one, such as the Agenda list: its surface, its slide and
//! its resize grip. Its width and whether it shows are `Shell::sidebar`, one `PaneState` the
//! Agenda list and the Settings sections share.

use crate::crumble::Crumble;
use crumble_theme::Surfaces;
use crumble_theme::sidebar::{
    DEFAULT_WIDTH, GRIP_WIDTH, HIGHLIGHT_WIDTH, KEY_STEP, MAX_WIDTH, MIN_WIDTH, SLIDE_SECONDS,
};
use rune::{Anim, Cursor, Curve, Cx, Drag, Easing, El, Phase, Tx, col, el, row};
use rune_kit::PaneState;

/// Key of the resize grip, which the screens test and the inspector find it by.
pub(crate) const GRIP_KEY: &str = "sidebar-grip";
/// Key of the column that slides.
pub(crate) const COLUMN_KEY: &str = "sidebar";

/// Strength of the ring color in the held edge's line.
const HIGHLIGHT_OPACITY: f32 = 0.5;

/// A sidebar open at its starting width, resizing between [`MIN_WIDTH`] and [`MAX_WIDTH`]. It
/// never collapses by dragging: the toggle closes it.
pub(super) fn pane() -> PaneState {
    PaneState::new(DEFAULT_WIDTH)
        .range(MIN_WIDTH, MAX_WIDTH)
        .auto_collapse(false)
}

/// How the column's width moves: [`SLIDE_SECONDS`] on an ease-in-out curve, or at once when the
/// system asks for less motion.
pub(crate) fn slide(reduced_motion: bool) -> Anim {
    if reduced_motion {
        Anim::INSTANT
    } else {
        Curve::tween(SLIDE_SECONDS, Easing::EASE_IN_OUT).into()
    }
}

/// `content` in the sidebar column: on the column surface with a hairline on its trailing edge,
/// slid open or shut, and the grip along its trailing edge while open. The content keeps its
/// full width, pinned to the trailing edge, so it slides out with the column instead of
/// reflowing. Settings' column is always open; the grip only ever sets the width, so it never
/// opens a collapsed Agenda list.
pub(crate) fn view(s: &Crumble, cx: &Cx<Crumble>, ui: &Surfaces, content: El) -> El {
    let pane = &s.shell.sidebar;
    let open = s.shell.sidebar_shown();
    let shown_width = if open { pane.width() } else { 0.0 };
    let body = col()
        .key("sidebar-body")
        .w(pane.width())
        .h_full()
        .border_sides([0.0, 1.0, 0.0, 0.0], ui.edge)
        .child(content);
    let body = if open {
        body
    } else {
        body.inert().a11y_hidden()
    };
    let column = row()
        .key(COLUMN_KEY)
        .h_full()
        .justify_end()
        .fill(ui.column())
        .animated_width(shown_width, slide(cx.is_reduced_motion()))
        .clip_soft(0.0)
        .child(body);
    if open {
        column.child(grip(s, ui))
    } else {
        column
    }
}

/// The resize grip: a separator that takes Tab focus. Dragging it, the arrow keys and Home and
/// End set the width between the pane's limits; while it is held a line in the ring color at
/// half strength covers the hairline.
fn grip(s: &Crumble, ui: &Surfaces) -> El {
    let pane = &s.shell.sidebar;
    let grip = el()
        .key(GRIP_KEY)
        .role("separator")
        .label("Resize sidebar")
        .range_value(
            f64::from(pane.width()),
            f64::from(pane.min_width()),
            f64::from(pane.max_width()),
        )
        .range_step(f64::from(KEY_STEP))
        .pin(None, Some(0.0), Some(0.0), Some(0.0))
        .w(GRIP_WIDTH)
        .cursor(Cursor::ResizeColumn)
        .focusable(true)
        .focus_ring(2.0, -2.0, ui.muted)
        .on_drag(|s: &mut Crumble, d: &mut Drag, _: &mut Tx| match d.phase {
            Phase::Down => {
                d.data = s.shell.sidebar.width();
                s.shell.sidebar_held = true;
            }
            Phase::Move => s.shell.sidebar.set_width(d.data + d.dx),
            Phase::Up => s.shell.sidebar_held = false,
        })
        .on_double_press(|s: &mut Crumble| s.shell.sidebar.reset_width())
        .on_step(|s: &mut Crumble, steps: i32, tx: &mut Tx| {
            s.shell.resize_sidebar_by(steps as f32 * KEY_STEP);
            tx.instant();
        })
        .on_step_limit(|s: &mut Crumble, end: bool, tx: &mut Tx| {
            s.shell
                .sidebar
                .set_width(if end { MAX_WIDTH } else { MIN_WIDTH });
            tx.instant();
        });
    if s.shell.sidebar_held {
        grip.child(
            el().key("sidebar-grip-line")
                .pin(
                    Some((GRIP_WIDTH - HIGHLIGHT_WIDTH) / 2.0 + 1.0),
                    Some(0.0),
                    None,
                    Some(0.0),
                )
                .w(HIGHLIGHT_WIDTH)
                .fill(ui.muted.alpha(ui.muted.a * HIGHLIGHT_OPACITY)),
        )
    } else {
        grip
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slide_takes_220_ms_and_none_under_reduced_motion() {
        let slide = slide(false);
        assert!((slide.curve.logical_duration() - 0.22).abs() < 1e-6);
        assert!(!slide.is_instant());
        assert!(super::slide(true).is_instant());
    }

    #[test]
    fn the_pane_starts_at_320_and_resizes_between_240_and_480() {
        let mut pane = pane();
        assert_eq!(pane.width(), 320.0);
        assert!(pane.is_open());
        pane.set_width(10.0);
        assert_eq!(pane.width(), 240.0);
        pane.set_width(900.0);
        assert_eq!(pane.width(), 480.0);
        pane.drag_to(1.0);
        assert!(pane.is_open(), "dragging never collapses it");
    }
}
