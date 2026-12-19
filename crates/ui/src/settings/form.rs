//! The parts every section is made of: a heading, a card of rows, and a row's label and control.

use crumble_theme::Surfaces;
use rune::{El, TextStyle, col, el, row, text};
use rune_kit::Kit;

/// Settings never stretch past this, and sit centered in the space beside the sidebar.
pub(crate) const CONTENT_MAX_WIDTH: f32 = 720.0;
/// Space around the content, and between sections' heading and the first card.
pub(crate) const PAGE_PADDING: f32 = 40.0;
/// Space between the section's title and its first heading.
pub(crate) const TITLE_GAP: f32 = 32.0;
/// Space between one group and the next.
pub(crate) const GROUP_GAP: f32 = 44.0;
/// Space between a heading and its card.
pub(crate) const HEADING_GAP: f32 = 16.0;
/// Space between a card's edge and a row's content, above and below.
pub(crate) const ROW_PADDING: f32 = 14.0;
/// Strength of the hairline between rows, a step fainter than the card's edge.
const ROW_HAIRLINE_ALPHA: f32 = 0.5;
/// A card's corner radius.
pub(crate) const CARD_RADIUS: f32 = 12.0;
/// Width of a text field or select in a row.
pub(crate) const FIELD_WIDTH: f32 = 240.0;

/// A card: its rows on the card color, a hairline between each.
pub(crate) fn card(ui: &Surfaces, key: impl Into<String>, rows: Vec<El>) -> El {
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
pub(crate) fn setting_row(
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
pub(crate) fn hint(k: &Kit, ui: &Surfaces, key: impl Into<String>, line: &str) -> El {
    text(line)
        .key(key.into())
        .font(k.caption())
        .color(ui.muted)
        .wrap()
}

/// A group's heading.
const HEADING: TextStyle = TextStyle::new(16.0, 500.0).lh(24.0);

/// A group: its heading, when it has one, over a card of `rows`.
pub(crate) fn group(
    ui: &Surfaces,
    key: impl Into<String>,
    heading: Option<&str>,
    rows: Vec<El>,
) -> El {
    let key = key.into();
    let mut group = col().key(format!("{key}-group")).w_full().gap(HEADING_GAP);
    if let Some(heading) = heading {
        group = group.child(
            text(heading)
                .key(format!("{key}-heading"))
                .font(HEADING)
                .color(ui.ink),
        );
    }
    group.child(card(ui, key, rows))
}

/// A setting with lines of description under its title, such as a hint or a link, and its
/// control at the trailing edge.
pub(crate) fn setting(
    k: &Kit,
    ui: &Surfaces,
    key: impl Into<String>,
    title: &str,
    lines: Vec<El>,
    control: El,
) -> El {
    let title = text(title).font(k.ty.ui).color(ui.ink);
    let info = col()
        .grow(1.0)
        .shrink()
        .gap(4.0)
        .child(title)
        .children(lines);
    row()
        .key(key.into())
        .w_full()
        .py(ROW_PADDING)
        .px(ROW_PADDING)
        .gap(16.0)
        .center_y()
        .child(info)
        .child(control)
}

/// A line of text in `color`, read out as a status under `key`.
pub(crate) fn status(k: &Kit, key: impl Into<String>, line: &str, color: rune::Color) -> El {
    text(line)
        .key(key.into())
        .role("status")
        .label(line)
        .font(k.caption())
        .color(color)
        .wrap()
}
