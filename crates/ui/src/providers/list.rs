//! The Providers section: the remote Providers set up, under Connected, above the rest, under
//! Available, each a card listing its Providers with their logo, name and what it does, each
//! with the button that opens its dialog: Set up until it has a key, if it needs one, and an
//! address requests can go to, and Edit after. Only the button acts; the row itself is not
//! clickable.

use super::detail::detail_line;
use super::logo;
use crate::crumble::Crumble;
use crate::settings::form::{ROW_PADDING, group};
use crumble_remote::Provider;
use crumble_theme::Surfaces;
use rune::{El, TextStyle, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

/// A Provider's name.
const NAME: TextStyle = TextStyle::new(15.0, 500.0).lh(20.0);
/// The line under the name.
const DETAIL: TextStyle = TextStyle::new(13.0, 400.0).lh(18.0);

/// The section's groups: the remote Providers set up, then the rest, each in Settings' order.
pub(crate) fn view(s: &Crumble, k: &Kit, ui: &Surfaces) -> Vec<El> {
    let (connected, available): (Vec<Provider>, Vec<Provider>) =
        (Provider::REMOTE.into_iter()).partition(|&provider| s.is_set_up(provider));
    [
        ("settings-providers-connected", "Connected", connected),
        ("settings-providers-available", "Available", available),
    ]
    .into_iter()
    .filter(|(.., providers)| !providers.is_empty())
    .map(|(key, heading, providers)| {
        let rows = providers.into_iter().map(|p| provider_row(s, k, ui, p));
        group(ui, key, Some(heading), rows.collect())
    })
    .collect()
}

/// `provider`'s row: its logo, name and what it does, and Set up or Edit.
fn provider_row(s: &Crumble, k: &Kit, ui: &Surfaces, provider: Provider) -> El {
    let id = provider.id();
    let name = provider.name();
    let saved = s.store.provider(id).base_url.unwrap_or_default();
    let set_up = s.is_set_up(provider);
    let action = if set_up { "Edit" } else { "Set up" };
    let button = Button::new(action)
        .variant(ButtonVariant::Outline)
        .control_size(ControlSize::Small)
        .on_press(move |s: &mut Crumble, tx: &mut Tx| s.open_provider_dialog(provider, tx))
        .build(k)
        .key(format!("settings-provider-{id}-edit"))
        .label(format!("{action} {name}"));
    row()
        .key(format!("settings-provider-{id}"))
        .w_full()
        .py(ROW_PADDING)
        .px(ROW_PADDING)
        .gap(12.0)
        .center_y()
        .child(logo::tile(ui, provider))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .child(text(name).font(NAME).color(ui.ink))
                .child(
                    text(detail_line(provider, set_up, &saved))
                        .font(DETAIL)
                        .color(ui.muted)
                        .truncate(),
                ),
        )
        .child(button)
}
