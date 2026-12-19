//! Listing a remote Provider's Models for the Model select of a section that picked it: once a
//! run, in the background, with the saved key, or with none for a server that takes none. A
//! failure shows under the select until the Provider's key or address changes, or Settings
//! shows a section again. Also the ping every check sends, on Rune's task pool, reporting
//! through the app handle (ADR 0012): pings never go through `rune::Latest`, whose limit of four
//! at once is shared with EventKit's reads.

use super::{Keychain, Providers};
use crate::crumble::Crumble;
use crumble_remote::{Listed, Provider};
use rune::machine::Attempt;

/// The key a ping sends.
pub(crate) enum CheckKey {
    /// One typed in a Provider's dialog, not kept yet.
    Typed(String),
    /// The one in the Keychain, read on the task pool.
    Saved,
    /// None, for a server that takes none.
    NoKey,
}

/// A listing of a Provider's Models.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Listing {
    /// Running; its answer counts only while the attempt is still this one.
    Running(Attempt),
    /// Failed, and why, for the user.
    Failed(String),
}

impl Providers {
    /// Whether to list `provider`'s Models once it is `set_up`: it didn't list them this run,
    /// and no listing of them runs or failed.
    fn lists(&self, provider: Provider, set_up: bool) -> bool {
        set_up && !self.listed.contains_key(&provider) && !self.listing.contains_key(&provider)
    }

    /// Keeps the Models `provider` listed, which ends its listing.
    pub(super) fn keep_listed(&mut self, provider: Provider, listed: Listed) {
        self.listed.insert(provider, listed);
        self.listing.remove(&provider);
    }

    /// Forgets the Models `provider` listed, and its listing, as its key or address changed. A
    /// listing running then answers to no attempt, and is dropped.
    pub(super) fn forget_listed(&mut self, provider: Provider) {
        self.listed.remove(&provider);
        self.listing.remove(&provider);
    }

    /// Why `provider`'s Models couldn't be listed, when its last listing failed.
    fn failure(&self, provider: Provider) -> Option<&str> {
        match self.listing.get(&provider) {
            Some(Listing::Failed(why)) => Some(why),
            _ => None,
        }
    }

    /// Forgets the listings that failed, leaving those running.
    fn forget_failures(&mut self) {
        (self.listing).retain(|_, listing| matches!(listing, Listing::Running(_)));
    }

    pub(super) fn keychain_clone(&self) -> Keychain {
        self.keychain.clone()
    }
}

impl Crumble {
    /// Pings `provider` at `address` with `key` on the task pool, then runs `done` on the UI
    /// thread with the Models it lists, or why its key or address won't do, for the user.
    /// `done` fences its own answer with an attempt and returns whether something drawn
    /// changed. This returns false when nothing can report back, as in a fixture with no app
    /// handle.
    pub(crate) fn spawn_ping(
        &self,
        provider: Provider,
        address: String,
        key: CheckKey,
        done: impl FnOnce(&mut Crumble, Result<Listed, String>) -> bool + Send + 'static,
    ) -> bool {
        let Some(app) = self.app.clone() else {
            return false;
        };
        let keychain = self.providers.keychain_clone();
        let started = rune::task::spawn("provider ping", move || {
            let key = match key {
                CheckKey::Typed(key) => Ok(Some(key)),
                CheckKey::Saved => keychain.get(provider),
                CheckKey::NoKey => Ok(None),
            };
            let result = key.and_then(|key| {
                crumble_remote::ping(provider, &address, key.as_deref())
                    .map_err(|error| error.to_string())
            });
            app.update_if(move |crumble, _| done(crumble, result));
        });
        started.is_ok()
    }

    /// Keeps the Models a check of `provider` listed, for the Model selects.
    pub(crate) fn keep_listed(&mut self, provider: Provider, listed: Listed) {
        self.providers.keep_listed(provider, listed);
    }

    /// Lists the Models of `provider`, on the task pool, once it is set up, unless it listed
    /// them this run or a listing of them runs or failed.
    pub(crate) fn list_models(&mut self, provider: Provider) {
        if !(self.providers).lists(provider, self.is_set_up(provider)) {
            return;
        }
        let key = if self.providers.has_key(provider) {
            CheckKey::Saved
        } else {
            CheckKey::NoKey
        };
        let attempt = self.providers.seq.next();
        let address = self.provider_address(provider);
        let started = self.spawn_ping(provider, address, key, move |crumble, listed| {
            crumble.models_listed(provider, attempt, listed)
        });
        if started {
            (self.providers.listing).insert(provider, Listing::Running(attempt));
        }
    }

    /// Follows a listing of `provider`'s Models: keeps what it listed, or why it failed. One
    /// that passed found the Provider answering at its address, so a Summary Model there may
    /// backfill. An answer to an attempt this state no longer holds changes nothing.
    fn models_listed(
        &mut self,
        provider: Provider,
        attempt: Attempt,
        listed: Result<Listed, String>,
    ) -> bool {
        if self.providers.listing.get(&provider) != Some(&Listing::Running(attempt)) {
            return false;
        }
        match listed {
            Ok(listed) => {
                self.keep_listed(provider, listed);
                self.summarize_unsummarized();
            }
            Err(why) => {
                (self.providers.listing).insert(provider, Listing::Failed(why));
            }
        }
        true
    }

    /// Why `provider`'s Models couldn't be listed, when its last listing failed.
    pub(crate) fn listing_failure(&self, provider: Provider) -> Option<&str> {
        self.providers.failure(provider)
    }

    /// Forgets the listings that failed, so showing a section lists their Models again.
    pub(crate) fn forget_listing_failures(&mut self) {
        self.providers.forget_failures();
    }
}

#[cfg(test)]
mod tests {
    use super::{Listing, Providers};
    use crumble_remote::{Listed, Provider};
    use rune::machine::Seq;

    #[test]
    fn models_are_listed_once_a_run_and_again_once_a_failure_is_forgotten() {
        let mut providers = Providers::fixture(&[]);
        let server = Provider::OpenAiCompatible;
        assert!(!providers.lists(server, false));
        assert!(providers.lists(server, true));

        // Showing a section again leaves a listing running.
        let running = Listing::Running(Seq::new().next());
        providers.listing.insert(server, running);
        providers.forget_failures();
        assert!(!providers.lists(server, true));

        // A failure stays until it is forgotten, then the Models are listed again.
        providers
            .listing
            .insert(server, Listing::Failed("No answer.".to_owned()));
        assert_eq!(providers.failure(server), Some("No answer."));
        assert!(!providers.lists(server, true));
        providers.forget_failures();
        assert_eq!(providers.failure(server), None);
        assert!(providers.lists(server, true));

        // Listed, they are not listed again until the key or the address changes.
        providers.keep_listed(server, Listed::default());
        assert!(!providers.lists(server, true));
        providers
            .listing
            .insert(server, Listing::Failed("No answer.".to_owned()));
        providers.forget_listed(server);
        assert_eq!(providers.failure(server), None);
        assert!(providers.lists(server, true));
    }
}
