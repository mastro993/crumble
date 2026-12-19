//! The dialog Set up and Edit open for a remote Provider: its API key and its address, and for
//! a server at a loopback address a line saying it is on this Mac. Its Models are picked in the
//! sections of their jobs. Everything in it is kept as it changes, so Done, Escape and the close
//! button only close it; a key still being checked is kept once its ping passes. It fades in
//! over the scrim every dialog uses (rune-kit's `Dialog`), titled with the Provider's logo and
//! name, with Check again and Done in its footer.
//!
//! `ProviderDialog` owns the fields and what they say. Keeping a change goes through `Crumble`
//! methods, which write `Store` and `Keychain` and answer the dialog. The API key row is in
//! `key`, the address row in `address`, the checks with the saved key in `check`, what each says
//! in `content`, and the drawing in `view`.

mod address;
mod check;
pub(super) mod content;
mod key;
#[cfg(test)]
mod tests;
mod view;

pub(crate) use address::AddressField;
pub(crate) use check::Check;
pub(crate) use key::KeyField;
pub(crate) use view::overlay;

use crate::crumble::Crumble;
use crumble_remote::{Provider, Remote};
use rune::{TextEdit, Tx};

/// The dialog's key: rune-kit's `Dialog` keys its surface `provider-dialog`.
pub(crate) const DIALOG_KEY: &str = "provider";

/// A remote Provider's dialog: its fields, and what the checks found.
pub(crate) struct ProviderDialog {
    pub(crate) provider: Provider,
    remote: &'static Remote,
    /// The API key row; `None` for a Provider that takes no key.
    pub(crate) key: Option<KeyField>,
    pub(crate) address: AddressField,
    /// The last check with the saved key.
    pub(crate) check: Check,
}

impl ProviderDialog {
    /// The dialog of `provider`, reached as `remote` says, showing `saved_address`, the address
    /// saved for it, "" for its usual one.
    fn new(provider: Provider, remote: &'static Remote, saved_address: &str) -> Self {
        Self {
            provider,
            remote,
            key: remote.api_key().map(KeyField::new),
            address: AddressField::new(saved_address),
            check: Check::Idle,
        }
    }
}

/// A field with `text` in it, empty for none.
fn field_edit(text: &str) -> TextEdit {
    TextEdit::new(text)
}

impl Crumble {
    /// Opens `provider`'s dialog. The field the Provider most needs takes the focus: the key a
    /// company needs, or the address a server needs.
    pub(crate) fn open_provider_dialog(&mut self, provider: Provider, tx: &mut Tx) {
        if !self.show_provider_dialog(provider) {
            return;
        }
        let Some(dialog) = self.providers.dialog.as_ref() else {
            return;
        };
        let needs_key = dialog
            .key
            .as_ref()
            .is_some_and(|key| key.required() && !self.providers.has_key(provider));
        let needs_address = dialog.remote.default_base_url().is_none() && dialog.address.is_empty();
        let field = if needs_key {
            Some("provider-key")
        } else {
            needs_address.then_some("provider-address")
        };
        if let Some(field) = field {
            tx.focus_when_shown(field, false);
        }
    }

    /// Shows `provider`'s dialog, with no field focused. False for Apple's Models and Local
    /// Models, which have none.
    pub(crate) fn show_provider_dialog(&mut self, provider: Provider) -> bool {
        let Some(remote) = provider.remote() else {
            return false;
        };
        let saved = self.store.provider(provider.id()).base_url;
        let saved = saved.as_deref().unwrap_or_default();
        self.providers.dialog = Some(ProviderDialog::new(provider, remote, saved));
        true
    }

    /// Closes the dialog. A key typed that is waiting for typing to pause is pinged now, and
    /// one being pinged stays so: either is kept once its ping passes. What Check again was
    /// finding is dropped.
    pub(crate) fn close_provider_dialog(&mut self, tx: &mut Tx) {
        if self.providers.dialog.is_none() {
            return;
        }
        self.check_key_if_waiting_for_pause();
        tx.cancel_wake(key::PAUSE_KEY);
        self.providers.dialog = None;
    }

    /// Whether `provider`'s dialog is the one open.
    pub(crate) fn provider_dialog_open(&self, provider: Provider) -> bool {
        (self.providers.dialog.as_ref()).is_some_and(|dialog| dialog.provider == provider)
    }
}
