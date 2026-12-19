//! The address row of a Provider's dialog: where its requests go, kept as it is typed, empty for
//! the Provider's usual address. Once it is finished, with Enter or by leaving the field after
//! a change, the Provider is checked again there, and so is a key being typed; nothing is sent
//! to an address half typed.

use super::{ProviderDialog, field_edit};
use crate::crumble::Crumble;
use rune::{TextEdit, Tx};

/// The address row's field.
pub(crate) struct AddressField {
    pub(crate) edit: TextEdit,
    /// Whether it changed since it was last finished.
    changed: bool,
}

impl AddressField {
    /// The field showing `saved`, the address saved for the Provider.
    pub(super) fn new(saved: &str) -> Self {
        Self {
            edit: field_edit(saved),
            changed: false,
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.edit.text.is_empty()
    }
}

impl ProviderDialog {
    /// The address requests go to: the one typed, else the Provider's usual one; "" for a
    /// server not given one yet.
    pub(crate) fn address(&self) -> String {
        (self.remote.base_url(&self.address.edit.text)).to_owned()
    }

    /// Whether the Provider has what every request needs: a key if it requires one, and an
    /// address, as typed, requests can go to.
    pub(crate) fn is_set_up(&self, has_key: bool) -> bool {
        self.remote.is_set_up(has_key, &self.address.edit.text)
    }
}

impl Crumble {
    /// Keeps the address as typed, and drops what was checked at the old one; a key being
    /// typed waits for the address to be finished.
    pub(crate) fn address_edited(&mut self, tx: &mut Tx) {
        let Some(dialog) = self.providers.dialog.as_mut() else {
            return;
        };
        let (provider, typed) = (dialog.provider, dialog.address.edit.text.clone());
        dialog.address.changed = true;
        dialog.check = super::Check::Idle;
        self.set_provider_address(provider, &typed);
        self.drop_key_check(tx);
    }

    /// Checks a key being typed at a finished address, on Enter or on leaving the field after a
    /// change, and the Provider too when it has a key or needs none.
    pub(crate) fn address_finished(&mut self, entered: bool) {
        let Some(provider) = self.providers.dialog.as_ref().map(|dialog| dialog.provider) else {
            return;
        };
        let has_key = self.providers.has_key(provider);
        let Some(dialog) = self.providers.dialog.as_mut() else {
            return;
        };
        if !entered && !dialog.address.changed {
            return;
        }
        dialog.address.changed = false;
        let set_up = dialog.is_set_up(has_key);
        self.check_key();
        if set_up {
            self.start_check();
        }
    }
}
