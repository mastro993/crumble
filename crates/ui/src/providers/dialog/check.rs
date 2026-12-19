//! Checks of a Provider with the key in the Keychain, or with none for a server that takes none:
//! when its address is finished, and on Check again. Each runs on the task pool and answers
//! through the app handle, fenced by the attempt the dialog holds; a newer check, an edit of the
//! address, a saved or removed key or closing the dialog drops the running one's answer.

use crate::crumble::Crumble;
use crate::providers::listing::CheckKey;
use crumble_remote::{KeyFormat, Listed, Provider};
use rune::machine::Attempt;

/// How the last check with the saved key went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Check {
    /// None ran, or what it found no longer holds, as the address changed.
    Idle,
    /// Running.
    Running(Attempt),
    Passed,
    /// Failed, and why, for the user.
    Failed(String),
}

impl super::ProviderDialog {
    /// Whether Check again shows: a key is saved, or the Provider needs none.
    pub(crate) fn checks_again(&self, has_key: bool) -> bool {
        has_key || !self.remote.api_key().is_some_and(KeyFormat::required)
    }

    /// Whether a check with the saved key is running.
    pub(crate) fn is_checking(&self) -> bool {
        matches!(self.check, Check::Running(_))
    }
}

impl Crumble {
    /// Checks the Provider at its address with the saved key, or with none when none is saved,
    /// dropping any check running.
    pub(crate) fn start_check(&mut self) {
        let Some(dialog) = self.providers.dialog.as_ref() else {
            return;
        };
        let (provider, address) = (dialog.provider, dialog.address());
        let key = if self.providers.has_key(provider) {
            CheckKey::Saved
        } else {
            CheckKey::NoKey
        };
        let attempt = self.providers.seq.next();
        let started = self.spawn_ping(provider, address, key, move |crumble, checked| {
            crumble.dialog_checked(provider, attempt, checked)
        });
        if started && let Some(dialog) = self.providers.dialog.as_mut() {
            dialog.check = Check::Running(attempt);
        }
    }

    /// Follows a check: the Models it listed are kept, and a Summary Model at the address that
    /// answered may backfill.
    fn dialog_checked(
        &mut self,
        provider: Provider,
        attempt: Attempt,
        checked: Result<Listed, String>,
    ) -> bool {
        let running = (self.providers.dialog.as_ref()).is_some_and(|dialog| {
            dialog.provider == provider && dialog.check == Check::Running(attempt)
        });
        if !running {
            return false;
        }
        let check = match checked {
            Ok(listed) => {
                self.keep_listed(provider, listed);
                self.summarize_unsummarized();
                Check::Passed
            }
            Err(why) => Check::Failed(why),
        };
        if let Some(dialog) = self.providers.dialog.as_mut() {
            dialog.check = check;
        }
        true
    }
}
