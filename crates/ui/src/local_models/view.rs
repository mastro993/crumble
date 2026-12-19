//! The Local Models section: a search field and filters over two groups, the downloaded Models
//! with Apple's built-in one first, then those available to download. The groups are one list
//! that builds only the rows in view, scrolling with the section's title and filters.

use super::card;
use super::filters;
use super::rows::Row;
use crate::crumble::Crumble;
use crate::settings::form::{GROUP_GAP, HEADING_GAP};
use crate::shell::OpenDialog;
use crumble_local_models::size_label;
use crumble_theme::Surfaces;
use rune::{El, GrowthSpec, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Link};

/// Where Handy's model list comes from, credited under the list.
const HANDY: &str = "https://github.com/cjpais/Handy";

/// The section's content: the search field and filters, then the list. Popups go on `layer`.
pub(crate) fn view(s: &Crumble, k: &Kit, ui: &Surfaces, layer: &mut Vec<El>) -> Vec<El> {
    let filters = filters::view(s, k, ui, layer);
    let rows = s.local_models.rows();
    let dark = ui.dark;
    let list = col()
        .key("local-models-list")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows_key_with(
            rows.len(),
            estimate(&Row::Credit),
            |s: &Crumble, i, emit| emit(&key(&s.local_models.rows()[i])),
            move |s: &Crumble, i| build(s, i, dark),
        )
        .virtual_row_estimates(|s: &Crumble, i| estimate(&s.local_models.rows()[i]));
    vec![col().w_full().child(filters).child(list)]
}

/// The key a row keeps while it scrolls in and out of view.
fn key(row: &Row) -> String {
    match row {
        Row::Label(text) => format!(
            "local-models-label-{}",
            text.to_lowercase().replace(' ', "-")
        ),
        Row::Apple(_) => "local-models-apple".to_owned(),
        Row::Card(card, _) => format!("local-models-row-{}", card.slug()),
        Row::Nothing => "local-models-nothing".to_owned(),
        Row::Credit => "local-models-credit".to_owned(),
    }
}

/// A guess at a row's height before it is shown, low rather than high so that a few more rows
/// mount than needed and none is missed. A shown row keeps the height it was measured at.
fn estimate(row: &Row) -> f32 {
    match row {
        Row::Label(_) => 60.0,
        Row::Apple(_) | Row::Card(..) => 104.0,
        Row::Nothing | Row::Credit => 24.0,
    }
}

/// Row `index`, which the list builds as it comes into view.
fn build(s: &Crumble, index: usize, dark: bool) -> El {
    let (k, ui) = (crumble_theme::kit(dark), crumble_theme::surfaces(dark));
    let rows = s.local_models.rows();
    let row = &rows[index];
    // The rows of a card touch; other rows sit a heading's gap apart, and the section's own
    // padding sits under the last.
    let joined = matches!(row, Row::Apple(place) | Row::Card(_, place) if !place.last);
    let below = if index + 1 == rows.len() || joined {
        0.0
    } else {
        HEADING_GAP
    };
    let body = match row {
        // Set apart from the cards above, as a group is from the one before it.
        Row::Label(label) => text(*label)
            .font(k.ty.ui_medium)
            .color(ui.ink)
            .pt(GROUP_GAP - HEADING_GAP),
        Row::Apple(place) => card::apple(s, k, ui, *place),
        Row::Card(card, place) => card::model(s, k, ui, card, *place),
        Row::Nothing => text("No Model matches.").font(k.ty.ui).color(ui.muted),
        Row::Credit => credit(k, ui),
    };
    col().w_full().pb(below).child(body)
}

/// Where the list and its scores come from.
fn credit(k: &Kit, ui: &Surfaces) -> El {
    let small = |line: &str| text(line.to_owned()).font(k.ty.small).color(ui.muted);
    row()
        .gap(4.0)
        .center_y()
        .child(small("Model list and scores from"))
        .child(
            Link::new("Handy")
                .on_press(|_: &mut Crumble, tx: &mut Tx| {
                    let _ = tx.open_url(HANDY);
                })
                .build(k)
                .key("local-models-handy"),
        )
        .child(small("· Speed measured on Handy's reference laptop."))
}

/// The alert asking before a downloaded Model is deleted, pushed on `layer` while it is open.
pub(crate) fn overlay(s: &Crumble, ui: &Surfaces, layer: &mut Vec<El>) {
    let Some(OpenDialog::DeleteLocalModel(slug)) = &s.shell.dialog else {
        return;
    };
    let Some(model) = s
        .local_models
        .downloaded()
        .iter()
        .map(|downloaded| &downloaded.model)
        .find(|model| &model.slug == slug)
    else {
        return;
    };
    let k = crumble_theme::kit(ui.dark);
    let freed = size_label(model.file.size);
    let description = if s.local_model_in_use(slug) {
        format!("It frees {freed}. Transcripts will use Apple's Model until you pick another.")
    } else {
        format!("It frees {freed}. You can download it again.")
    };
    let confirm = {
        let slug = slug.clone();
        Button::new("Delete")
            .variant(ButtonVariant::Danger)
            .on_press(move |s: &mut Crumble| {
                s.shell.dialog = None;
                s.delete_local_model(&slug);
            })
            .build(k)
            .key("local-models-delete-confirm")
    };
    let cancel = Button::new("Cancel")
        .variant(ButtonVariant::Outline)
        .on_press(|s: &mut Crumble| s.shell.dialog = None)
        .build(k)
        .key("local-models-delete-cancel");
    Dialog::alert("local-models-delete", format!("Delete {}?", model.name))
        .open(true)
        .fit()
        .description(description)
        .footer(row().gap(8.0).justify_end().child(cancel).child(confirm))
        .on_close(|s: &mut Crumble| s.shell.dialog = None)
        .build(k, layer);
}
