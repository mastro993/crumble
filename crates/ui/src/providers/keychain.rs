//! Where API keys are kept: the login Keychain through `crumble_store::secrets`, or, for
//! fixtures and tests, a map in memory, so a snapshot or a test never asks the Mac for a key
//! (ADR 0007, ADR 0011). A key is never shown, logged or put in an error; it is read only to go
//! into a request's header.

use crumble_remote::Provider;
use crumble_store::secrets;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

/// The store of API keys, by Provider id.
#[derive(Clone)]
pub(crate) enum Keychain {
    /// The login Keychain.
    Live,
    /// Keys held in memory, shared with the jobs that read them.
    Memory(Arc<Mutex<HashMap<String, String>>>),
}

impl Keychain {
    /// An empty store in memory.
    pub(crate) fn memory() -> Self {
        Self::Memory(Arc::default())
    }

    /// The ids of the Providers that have a key, read without reading any key.
    pub(crate) fn saved(&self) -> BTreeSet<String> {
        match self {
            Self::Live => {
                // First, so a key an earlier Crumble saved counts.
                if let Err(error) = secrets::move_old_keys() {
                    eprintln!("Could not move the old API keys: {error:#}");
                }
                secrets::saved().unwrap_or_else(|error| {
                    eprintln!("Could not read which API keys the Keychain holds: {error:#}");
                    BTreeSet::new()
                })
            }
            Self::Memory(keys) => keys
                .lock()
                .map(|keys| keys.keys().cloned().collect())
                .unwrap_or_default(),
        }
    }

    /// `provider`'s key; `None` when it has none. The error is for the user.
    pub(crate) fn get(&self, provider: Provider) -> Result<Option<String>, String> {
        match self {
            Self::Live => secrets::get(provider.id()).map_err(|error| {
                eprintln!("Could not read the API key: {error:#}");
                "Couldn't read the API key from the Keychain.".to_owned()
            }),
            Self::Memory(keys) => Ok(keys
                .lock()
                .ok()
                .and_then(|keys| keys.get(provider.id()).cloned())),
        }
    }

    /// Keeps `key` as `provider`'s. The error is for the user.
    pub(crate) fn set(&self, provider: Provider, key: &str) -> Result<(), String> {
        match self {
            Self::Live => secrets::set(provider.id(), key).map_err(|error| {
                eprintln!("Could not save the key: {error:#}");
                "Couldn't save the key.".to_owned()
            }),
            Self::Memory(keys) => {
                if let Ok(mut keys) = keys.lock() {
                    keys.insert(provider.id().to_owned(), key.to_owned());
                }
                Ok(())
            }
        }
    }

    /// Deletes `provider`'s key. The error is for the user.
    pub(crate) fn delete(&self, provider: Provider) -> Result<(), String> {
        match self {
            Self::Live => secrets::delete(provider.id()).map_err(|error| {
                eprintln!("Could not remove the key: {error:#}");
                "Couldn't remove the key.".to_owned()
            }),
            Self::Memory(keys) => {
                if let Ok(mut keys) = keys.lock() {
                    keys.remove(provider.id());
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Keychain;
    use crumble_remote::Provider;

    #[test]
    fn a_memory_keychain_keeps_and_forgets_keys_by_provider() {
        let keychain = Keychain::memory();
        assert_eq!(keychain.get(Provider::OpenAi), Ok(None));
        assert_eq!(keychain.set(Provider::OpenAi, "fake"), Ok(()));
        assert_eq!(keychain.get(Provider::OpenAi), Ok(Some("fake".to_owned())));
        assert_eq!(keychain.get(Provider::Anthropic), Ok(None));
        assert_eq!(keychain.saved().into_iter().collect::<Vec<_>>(), ["openai"]);
        assert_eq!(keychain.delete(Provider::OpenAi), Ok(()));
        assert!(keychain.saved().is_empty());
    }
}
