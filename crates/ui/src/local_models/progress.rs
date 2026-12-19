//! A download's progress in place of Download, as wide: the button's fill grows from the left and
//! the percentage reads across it. Under the pointer it offers to cancel instead. rune-kit has no
//! button that fills with progress, so this is built from Rune's elements.

use crate::crumble::Crumble;
use crumble_theme::Surfaces;
use rune::{Cursor, El, Tx, el, row, text};
use rune_kit::Kit;

/// Width of Download, Use and the progress that stands in for Download.
pub(super) const BUTTON_WIDTH: f32 = 84.0;
/// Height of a small button.
pub(super) const BUTTON_HEIGHT: f32 = 24.0;

/// The fraction of the file held, from 0 to 1.
fn fraction(held: u64, total: u64) -> f32 {
    (held as f32 / total.max(1) as f32).clamp(0.0, 1.0)
}

/// The whole percent the button reads.
fn percent(held: u64, total: u64) -> String {
    format!("{:.0}%", fraction(held, total) * 100.0)
}

/// `label` across the whole button, in `color`.
fn across(k: &Kit, label: &str, color: rune::Color) -> El {
    row()
        .absolute(0.0, 0.0)
        .size(BUTTON_WIDTH, BUTTON_HEIGHT)
        .center()
        .child(text(label).font(k.ty.small_medium).color(color))
}

/// The progress button of `slug`, named `name`, with `held` of `total` bytes in. Pressing it
/// cancels the download.
pub(super) fn view(
    k: &Kit,
    ui: &Surfaces,
    slug: &str,
    name: &str,
    (held, total): (u64, u64),
) -> El {
    let (fill, ink) = (k.c.bg_contrast, k.c.text_contrast);
    let percent = percent(held, total);
    let slug = slug.to_owned();
    let bar = el()
        .absolute(0.0, 0.0)
        .w(BUTTON_WIDTH * fraction(held, total))
        .h(BUTTON_HEIGHT)
        .fill(fill)
        .clip_x()
        .child(across(k, &percent, ink));
    // The percentage in the fill's color over the track, and in the button ink over the fill;
    // both leave while the pointer is over the button, which says Cancel in their place.
    let resting = el()
        .absolute(0.0, 0.0)
        .size(BUTTON_WIDTH, BUTTON_HEIGHT)
        .group_opacity(1.0, 0.0)
        .child(across(k, &percent, fill))
        .child(bar);
    let cancel = across(k, "Cancel", fill).group_opacity(0.0, 1.0);
    row()
        .key(format!("local-model-progress-{slug}"))
        .label(format!("Cancel downloading {name}, {percent} done"))
        .size(BUTTON_WIDTH, BUTTON_HEIGHT)
        .shrink_by(0.0)
        .radius(k.radius.md)
        .clip_rounded(k.radius.md)
        .fill(ui.fill)
        .cursor(Cursor::Pointer)
        .hover_group()
        .focusable(true)
        .on_press(move |s: &mut Crumble, _: &mut Tx| s.local_models.cancel(&slug))
        .press_on_return()
        .child(resting)
        .child(cancel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fill_and_percentage_follow_the_bytes_held_and_never_pass_the_whole() {
        assert_eq!(fraction(0, 0), 0.0);
        assert_eq!(fraction(25, 100), 0.25);
        assert_eq!(fraction(300, 100), 1.0);
        assert_eq!(percent(0, 100), "0%");
        assert_eq!(percent(1, 3), "33%");
        assert_eq!(percent(100, 100), "100%");
    }
}
