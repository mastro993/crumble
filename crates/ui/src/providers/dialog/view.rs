//! Drawing a Provider's dialog: rune-kit's `Dialog` with the logo tile and name over a card of
//! the API key and address rows, Check again and Done in its footer.

use super::key::KeyStatus;
use super::{Check, DIALOG_KEY, ProviderDialog, content};
use crate::crumble::Crumble;
use crate::icons;
use crate::providers::logo;
use crate::settings::form::{self, FIELD_WIDTH, group, setting, status};
use crumble_remote::runs_locally;
use crumble_theme::{Surfaces, kit};
use rune::{Color, El, Tx, col, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, Dialog, IconButton, IconButtonVariant, Kit, Link, Spinner,
    TextInput,
};

/// Width of a Provider's dialog.
const WIDTH: f32 = 520.0;

/// Mounts the open Provider's dialog on `layer`.
pub(crate) fn overlay(s: &Crumble, ui: &Surfaces, layer: &mut Vec<El>) {
    let Some(dialog) = s.providers.dialog.as_ref() else {
        return;
    };
    let k = kit(ui.dark);
    let provider = dialog.provider;
    let has_key = s.providers.has_key(provider);
    let on_this_mac = runs_locally(provider, &dialog.address());
    let mut rows = Vec::new();
    rows.extend(dialog.key_row(s, k, ui));
    rows.push(dialog.address_row(k, ui));
    let mut body = col()
        .w_full()
        .gap(16.0)
        .child(title(k, ui, dialog))
        .child(group(ui, "provider-connection", None, rows));
    if on_this_mac {
        body = body.child(form::hint(
            k,
            ui,
            "provider-on-this-mac",
            "This server is on this Mac.",
        ));
    }
    Dialog::new(DIALOG_KEY, provider.name())
        .open(true)
        .width(WIDTH)
        .fit()
        .header(false)
        .body_padded(true)
        .child(body)
        .footer(footer(k, ui, dialog, has_key))
        .on_close_tx(|s: &mut Crumble, tx: &mut Tx| s.close_provider_dialog(tx))
        .build(k, layer);
}

/// The logo tile, the Provider's name and the close button.
fn title(k: &Kit, ui: &Surfaces, dialog: &ProviderDialog) -> El {
    let close = IconButton::new(&icons::CANCEL)
        .variant(IconButtonVariant::GhostMuted)
        .label("Close")
        .help("Close")
        .on_press(|s: &mut Crumble, tx: &mut Tx| s.close_provider_dialog(tx))
        .build(k)
        .key("provider-dialog-close");
    row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(logo::tile(ui, dialog.provider))
        .child(
            text(dialog.provider.name())
                .key("provider-dialog-title")
                .font(k.ty.ui_medium)
                .color(ui.ink)
                .grow(1.0)
                .shrink(),
        )
        .child(close)
}

/// How the last check went, Check again while a key is saved or none is needed, and Done.
fn footer(k: &Kit, ui: &Surfaces, dialog: &ProviderDialog, has_key: bool) -> El {
    let mut footer = row().w_full().gap(8.0).center_y().child(
        row()
            .grow(1.0)
            .shrink()
            .gap(6.0)
            .center_y()
            .children(check_line(k, ui, &dialog.check)),
    );
    if dialog.checks_again(has_key) {
        footer = footer.child(
            Button::new("Check again")
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Small)
                .disabled(!dialog.is_set_up(has_key) || dialog.is_checking())
                .on_press(|s: &mut Crumble, _: &mut Tx| s.start_check())
                .build(k)
                .key("provider-check-again"),
        );
    }
    footer.child(
        Button::new("Done")
            .variant(ButtonVariant::Contrast)
            .control_size(ControlSize::Small)
            .on_press(|s: &mut Crumble, tx: &mut Tx| s.close_provider_dialog(tx))
            .build(k)
            .key("provider-done"),
    )
}

/// The footer's line on the last check: "Checking…", "Checked", or why it failed.
fn check_line(k: &Kit, ui: &Surfaces, check: &Check) -> Vec<El> {
    let (line, color, running) = match check {
        Check::Running(_) => ("Checking…", ui.muted, true),
        Check::Passed => ("Checked", success(k), false),
        Check::Failed(why) => (why.as_str(), ui.danger, false),
        Check::Idle => return Vec::new(),
    };
    let mut parts = Vec::new();
    if running {
        parts.push(spinner(k, ui));
    }
    parts.push(status(k, "provider-check-status", line, color));
    parts
}

/// The spinner beside "Checking…".
fn spinner(k: &Kit, ui: &Surfaces) -> El {
    Spinner::new().size(12.0).color(ui.muted).build(k)
}

/// The green of a passed check.
fn success(k: &Kit) -> Color {
    k.c.success.fg
}

impl ProviderDialog {
    /// The API key row: the field and what it says of the key typed, or the saved key with
    /// Replace and Remove; `None` for a Provider that takes no key.
    fn key_row(&self, s: &Crumble, k: &Kit, ui: &Surfaces) -> Option<El> {
        let key = self.key.as_ref()?;
        let provider = self.provider;
        let line = |text: &str, color| status(k, "provider-key-status", text, color);
        if s.providers.has_key(provider) && !key.replacing {
            let saved = match key.status {
                KeyStatus::Saved => line("Saved in Keychain · Checked", success(k)),
                _ => line("Saved in Keychain", ui.muted),
            };
            let mut lines = vec![saved];
            if let KeyStatus::Failed(why) = &key.status {
                lines.push(status(k, "provider-key-failure", why, ui.danger));
            }
            let buttons = row()
                .gap(8.0)
                .child(small_button(
                    k,
                    "Replace",
                    "provider-key-replace",
                    |s, tx| s.replace_key(tx),
                ))
                .child(small_button(k, "Remove", "provider-key-remove", |s, tx| {
                    s.remove_saved_key(tx)
                }));
            return Some(setting(
                k,
                ui,
                "provider-key-row",
                "API key",
                lines,
                buttons,
            ));
        }
        let lines = match &key.status {
            // A key typed, waiting for typing to pause, says nothing yet.
            KeyStatus::Waiting { .. } => Vec::new(),
            KeyStatus::Idle => self
                .remote
                .key_url()
                .map(|url| get_key_link(k, url))
                .into_iter()
                .collect(),
            KeyStatus::Invalid(why) => vec![line(why, ui.danger)],
            KeyStatus::Checking => vec![
                row()
                    .gap(6.0)
                    .center_y()
                    .child(spinner(k, ui))
                    .child(line("Checking…", ui.muted)),
            ],
            KeyStatus::Failed(why) => vec![
                col()
                    .gap(4.0)
                    .items_start()
                    .child(line(why, ui.danger))
                    .child(
                        Button::new("Try again")
                            .variant(ButtonVariant::Outline)
                            .control_size(ControlSize::Mini)
                            .on_press(|s: &mut Crumble, tx: &mut Tx| {
                                // The field holds the key being checked, so it takes the focus.
                                tx.focus_when_shown("provider-key", false);
                                s.check_key();
                            })
                            .build(k)
                            .key("provider-key-try-again"),
                    ),
            ],
            KeyStatus::Saved => vec![line("Saved in Keychain · Checked", success(k))],
        };
        let field = TextInput::new(&key.edit)
            .placeholder(content::key_placeholder(provider, key.required()))
            .label("API key")
            .width(Some(FIELD_WIDTH))
            .on_edit_opt(|s: &mut Crumble| {
                (s.providers.dialog.as_mut())
                    .and_then(|dialog| dialog.key.as_mut())
                    .map(|key| &mut key.edit)
            })
            .on_change(|s: &mut Crumble, tx: &mut Tx| s.key_edited(tx))
            .on_submit(|s: &mut Crumble, _: &mut Tx| s.check_key())
            .on_input_paste(|s: &mut Crumble, _, _: &mut Tx| {
                s.key_pasted();
                // The field inserts the text itself.
                false
            })
            .build(k)
            .key("provider-key");
        Some(setting(k, ui, "provider-key-row", "API key", lines, field))
    }

    /// The address row: the field, what an empty one means, and why requests can't go to what
    /// is typed.
    fn address_row(&self, k: &Kit, ui: &Surfaces) -> El {
        let mut lines = vec![form::hint(
            k,
            ui,
            "provider-address-help",
            &content::address_description(self.remote),
        )];
        if let Some(why) = content::address_error(&self.address.edit.text) {
            lines.push(status(k, "provider-address-error", &why, ui.danger));
        }
        let field = TextInput::new(&self.address.edit)
            .placeholder(content::address_placeholder(self.remote))
            .label("Address")
            .width(Some(FIELD_WIDTH))
            .on_edit_opt(|s: &mut Crumble| {
                (s.providers.dialog.as_mut()).map(|dialog| &mut dialog.address.edit)
            })
            .on_change(|s: &mut Crumble, tx: &mut Tx| s.address_edited(tx))
            .on_submit(|s: &mut Crumble, _: &mut Tx| s.address_finished(true))
            .on_focus_change(|s: &mut Crumble, focused: bool, _: &mut Tx| {
                if !focused {
                    s.address_finished(false);
                }
            })
            .build(k)
            .key("provider-address");
        setting(k, ui, "provider-address-row", "Address", lines, field)
    }
}

/// A small outline button.
fn small_button(
    k: &Kit,
    label: &'static str,
    key: &'static str,
    press: fn(&mut Crumble, &mut Tx),
) -> El {
    Button::new(label)
        .variant(ButtonVariant::Outline)
        .control_size(ControlSize::Small)
        .on_press(press)
        .build(k)
        .key(key)
}

/// The link to the page where the Provider's keys are made.
fn get_key_link(k: &Kit, url: &'static str) -> El {
    Link::new("Get an API key")
        .on_press(move |_: &mut Crumble, tx: &mut Tx| {
            let _ = tx.open_url(url);
        })
        .build(k)
        .key("provider-key-get")
}
