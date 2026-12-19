//! The parts every section is made of: a heading, a card of rows, and a row's label and control.

use crumble_theme::Surfaces;
use rune::{El, col, el, row, text};
use rune_kit::Kit;

/// Settings never stretch past this, and sit centered in the space beside the sidebar.
pub(super) const CONTENT_MAX_WIDTH: f32 = 720.0;
/// Space around the content, and between sections' heading and the first card.
pub(super) const PAGE_PADDING: f32 = 40.0;
/// Space between the section's title and its first heading.
pub(super) const TITLE_GAP: f32 = 32.0;
/// Space between one group and the next.
pub(crate) const GROUP_GAP: f32 = 44.0;
/// Space between a heading and its card.
pub(crate) const HEADING_GAP: f32 = 16.0;
/// Space between a card's edge and a row's content, above and below.
pub(super) const ROW_PADDING: f32 = 14.0;
/// Strength of the hairline between rows, a step fainter than the card's edge.
const ROW_HAIRLINE_ALPHA: f32 = 0.5;
/// A card's corner radius.
pub(super) const CARD_RADIUS: f32 = 12.0;
/// Width of a text field or select in a row.
pub(super) const FIELD_WIDTH: f32 = 240.0;

/// A card: its rows on the card color, a hairline between each.
pub(super) fn card(ui: &Surfaces, key: impl Into<String>, rows: Vec<El>) -> El {
    let mut card = col()
        .key(key.into())
        .w_full()
        .fill(ui.card)
        .radius(CARD_RADIUS)
        .border(1.0, ui.edge)
        .clip_rounded(CARD_RADIUS);
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            card = card.child(el().w_full().h(1.0).fill(ui.edge.alpha(ROW_HAIRLINE_ALPHA)));
        }
        card = card.child(row);
    }
    card
}

/// A setting's row: its label at the leading edge and its control at the trailing one.
pub(super) fn setting_row(
    k: &Kit,
    ui: &Surfaces,
    key: impl Into<String>,
    label: &str,
    control: El,
) -> El {
    row()
        .key(key.into())
        .w_full()
        .py(ROW_PADDING)
        .px(ROW_PADDING)
        .gap(16.0)
        .center_y()
        .child(text(label).font(k.ty.ui).color(ui.ink).grow(1.0).shrink())
        .child(control)
}

/// A line of muted text, such as the hint under a control.
pub(super) fn hint(k: &Kit, ui: &Surfaces, key: impl Into<String>, line: &str) -> El {
    text(line).key(key.into()).font(k.ty.small).color(ui.muted)
}
