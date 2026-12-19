//! The API key row of a Provider's dialog. With no key saved, or after Replace, a masked field:
//! what is typed is held against the Provider's key format at once, and a key that looks right
//! is pinged once typing pauses for 400 ms, or at once on Enter or a paste; an edit of the
//! address holds that ping until the address is finished. A key that passes is kept in the
//! Keychain, and the field empties; the ping outlives the dialog, so a key typed just before it
//! closes is still kept. With a key saved, the row says so, with Replace and Remove. A key is
//! never shown or read back; only its ping sends it.
//!
//! The pause is a keyed wake the edit arms; `Crumble::poll_key_pause` pings once it is due. The
//! ping runs on the task pool, fenced by the attempt `Providers::typed` holds for the
//! Provider, so a newer edit drops its answer (ADR 0012).

use super::{Check, ProviderDialog, field_edit};
use crate::crumble::Crumble;
use crate::providers::listing::CheckKey;
use crumble_remote::{KeyCheck, KeyFormat, Listed};
use rune::machine::Attempt;
use rune::{TextEdit, Tx, WakeKey};
use std::time::Duration;

/// How long typing pauses before a key that looks right is pinged.
pub(crate) const PAUSE: Duration = Duration::from_millis(400);
/// The wake the pause arms; one dialog is open at a time.
pub(super) const PAUSE_KEY: WakeKey = WakeKey::new(0x6b65_795f_7061_7573);

/// The API key row's field and what it says.
pub(crate) struct KeyField {
    pub(crate) edit: TextEdit,
    format: &'static KeyFormat,
    /// Whether the field shows although a key is saved, after Replace; the saved key stays
    /// until a new one passes its ping.
    pub(crate) replacing: bool,
    pub(crate) status: KeyStatus,
    /// Set by a paste, so the change it makes is pinged at once.
    pasted: bool,
}

/// What the API key row says of the key typed, or of the one saved.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum KeyStatus {
    /// Nothing beyond the row's own line: the field is empty, or the saved key is as it was.
    Idle,
    /// What is typed can't be one of the Provider's keys: why.
    Invalid(String),
    /// What is typed looks like a key. `due`: it is pinged once the clock reaches it; `None`
    /// until the address is finished.
    Waiting { due: Option<f64> },
    /// The typed key is being pinged.
    Checking,
    /// The typed key failed its ping or couldn't be kept, or the saved one couldn't be
    /// removed: why, for the user.
    Failed(String),
    /// The typed key passed its ping and is kept in the Keychain.
    Saved,
}

impl KeyField {
    /// The key field of a Provider whose keys look as `format` says.
    pub(super) fn new(format: &'static KeyFormat) -> Self {
        Self {
            edit: field_edit("").secure(),
            format,
            replacing: false,
            status: KeyStatus::Idle,
            pasted: false,
        }
    }

    /// Whether the Provider needs a key at all.
    pub(crate) fn required(&self) -> bool {
        self.format.required()
    }

    /// What the typed text is, held against the format.
    fn typed(&self) -> KeyCheck {
        self.format.check(&self.edit.text)
    }
}

impl ProviderDialog {
    /// The key typed, trimmed, when it looks like one of the Provider's.
    fn valid_key(&self) -> Option<String> {
        let key = self.key.as_ref()?;
        (key.typed() == KeyCheck::Valid).then(|| key.edit.text.trim().to_owned())
    }
}

impl Crumble {
    /// Follows an edit of the key field, dropping any ping running: says why what is typed
    /// can't be a key, or pings it once typing pauses, or at once after a paste.
    pub(crate) fn key_edited(&mut self, tx: &mut Tx) {
        let Some(dialog) = self.providers.dialog.as_mut() else {
            return;
        };
        let provider = dialog.provider;
        let Some(key) = dialog.key.as_mut() else {
            return;
        };
        let pasted = std::mem::take(&mut key.pasted);
        let status = match key.typed() {
            KeyCheck::Empty => KeyStatus::Idle,
            KeyCheck::Invalid(why) => KeyStatus::Invalid(why),
            KeyCheck::Valid => KeyStatus::Waiting {
                due: Some(tx.clock() + PAUSE.as_secs_f64()),
            },
        };
        let valid = matches!(status, KeyStatus::Waiting { .. });
        key.status = status;
        // A newer edit drops the ping running, and the pause before it.
        self.providers.typed.remove(&provider);
        tx.cancel_wake(PAUSE_KEY);
        if valid && pasted {
            self.check_key();
        } else if valid {
            tx.wake_after_key(PAUSE_KEY, PAUSE);
        }
    }

    /// Notes that the next change of the key field is a paste; the field inserts the text.
    pub(crate) fn key_pasted(&mut self) {
        if let Some(key) = (self.providers.dialog.as_mut()).and_then(|d| d.key.as_mut()) {
            key.pasted = true;
        }
    }

    /// Pings the key typed when the pause before it is over; `poll` calls it with the clock.
    /// True when something drawn changed.
    pub(crate) fn poll_key_pause(&mut self, now: f64) -> bool {
        let due = (self.providers.dialog.as_ref())
            .and_then(|dialog| dialog.key.as_ref())
            .is_some_and(
                |key| matches!(key.status, KeyStatus::Waiting { due: Some(due) } if now >= due),
            );
        if due {
            self.check_key();
        }
        due
    }

    /// Pings the key typed at once, if it looks like one: on Enter, Try again, a paste, a pause
    /// in typing, or a finished address.
    pub(crate) fn check_key(&mut self) {
        let Some(dialog) = self.providers.dialog.as_ref() else {
            return;
        };
        let (provider, address) = (dialog.provider, dialog.address());
        let Some(typed) = dialog.valid_key() else {
            return;
        };
        let attempt = self.providers.seq.next();
        let started = self.spawn_ping(
            provider,
            address,
            CheckKey::Typed(typed.clone()),
            move |crumble, checked| crumble.key_checked(provider, attempt, &typed, checked),
        );
        if started {
            self.providers.typed.insert(provider, attempt);
            self.set_key_status(KeyStatus::Checking);
        }
    }

    /// Pings the key typed now if the pause before it was still running, as the dialog closes.
    pub(super) fn check_key_if_waiting_for_pause(&mut self) {
        let waiting = (self.providers.dialog.as_ref())
            .and_then(|dialog| dialog.key.as_ref())
            .is_some_and(|key| matches!(key.status, KeyStatus::Waiting { due: Some(_) }));
        if waiting {
            self.check_key();
        }
    }

    /// Follows the ping of `typed`: a key that passed is kept, and a failure says why, keeping
    /// the text so it can be fixed. An answer to a ping a newer edit dropped changes nothing.
    fn key_checked(
        &mut self,
        provider: Provider,
        attempt: Attempt,
        typed: &str,
        checked: Result<Listed, String>,
    ) -> bool {
        if self.providers.typed.get(&provider) != Some(&attempt) {
            return false;
        }
        self.providers.typed.remove(&provider);
        match checked {
            Ok(listed) => {
                let saved = self.save_key(provider, typed, listed);
                self.key_saved(provider, saved);
            }
            Err(why) => {
                if self.provider_dialog_open(provider) {
                    self.set_key_status(KeyStatus::Failed(why));
                }
            }
        }
        true
    }

    /// Follows the key that passed its ping being kept, or failing to: a kept key empties the
    /// field, which goes, and the row shows it saved; what Check again found about the old key
    /// is dropped.
    fn key_saved(&mut self, provider: Provider, saved: Result<(), String>) {
        let Some(dialog) = (self.providers.dialog.as_mut()).filter(|d| d.provider == provider)
        else {
            return;
        };
        let Some(key) = dialog.key.as_mut() else {
            return;
        };
        match saved {
            Ok(()) => {
                key.edit.clear();
                key.replacing = false;
                key.status = KeyStatus::Saved;
                dialog.check = Check::Idle;
            }
            Err(why) => key.status = KeyStatus::Failed(why),
        }
    }

    /// Deletes the saved key without asking, forgets what Check again found about it, and shows
    /// the empty field, focused. A Keychain delete that fails says so.
    pub(crate) fn remove_saved_key(&mut self, tx: &mut Tx) {
        let Some(provider) = self.providers.dialog.as_ref().map(|d| d.provider) else {
            return;
        };
        let status = match self.remove_key(provider) {
            Ok(()) => {
                if let Some(dialog) = self.providers.dialog.as_mut() {
                    dialog.check = Check::Idle;
                }
                tx.focus_when_shown("provider-key", false);
                KeyStatus::Idle
            }
            Err(why) => KeyStatus::Failed(why),
        };
        self.set_key_status(status);
    }

    /// Shows the field again for a new key, focused; the saved key stays until it passes.
    pub(crate) fn replace_key(&mut self, tx: &mut Tx) {
        let Some(key) = (self.providers.dialog.as_mut()).and_then(|d| d.key.as_mut()) else {
            return;
        };
        key.replacing = true;
        key.status = KeyStatus::Idle;
        key.edit.clear();
        tx.focus_when_shown("provider-key", false);
    }

    /// Follows the address the key goes to changing: a ping of the key being typed is dropped,
    /// and held until the address is finished, so a key never goes to an address half typed;
    /// the saved key's check no longer holds.
    pub(super) fn drop_key_check(&mut self, tx: &mut Tx) {
        let Some(dialog) = self.providers.dialog.as_mut() else {
            return;
        };
        let provider = dialog.provider;
        let Some(key) = dialog.key.as_mut() else {
            return;
        };
        let status = match key.status {
            KeyStatus::Waiting { .. } | KeyStatus::Checking | KeyStatus::Failed(_) => {
                match key.typed() {
                    KeyCheck::Valid => KeyStatus::Waiting { due: None },
                    _ => KeyStatus::Idle,
                }
            }
            KeyStatus::Saved => KeyStatus::Idle,
            KeyStatus::Idle | KeyStatus::Invalid(_) => return,
        };
        key.status = status;
        self.providers.typed.remove(&provider);
        tx.cancel_wake(PAUSE_KEY);
    }

    fn set_key_status(&mut self, status: KeyStatus) {
        if let Some(key) = (self.providers.dialog.as_mut()).and_then(|d| d.key.as_mut()) {
            key.status = status;
        }
    }
}

use crumble_remote::Provider;
