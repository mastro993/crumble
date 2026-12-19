//! What the Transcript and Summary jobs read of the Providers: where each one's requests go, its
//! Models, whether it is ready for a job, its API key, whether Apple's Models can run, and the
//! Local Model picked and downloaded. They are Settings' to own (`providers`, `local_models`),
//! which are not on this branch yet; the lane merge deletes this module and `Crumble` takes the
//! same methods from there. Keys are read through `crumble_store::secrets` only (ADR 0011).

use crate::crumble::Crumble;
use crate::providers::saved_model;
use crumble_local_models::{Downloaded, Library, find};
use crumble_remote::{Job, Provider};
use crumble_store::secrets;
use crumble_summarize::Availability;
use std::collections::HashMap;

/// Where API keys are kept: the login Keychain, or for fixtures and tests a map in memory, so a
/// snapshot or a test never asks the Mac for a key.
pub(crate) enum Keychain {
    Live,
    Memory(HashMap<String, String>),
}

impl Keychain {
    /// `provider`'s key; `None` when it has none. The error is for the user.
    fn get(&self, provider: Provider) -> Result<Option<String>, String> {
        match self {
            Keychain::Live => secrets::get(provider.id()).map_err(|error| {
                eprintln!("Could not read the API key: {error:#}");
                "Couldn't read the API key from the Keychain.".to_owned()
            }),
            Keychain::Memory(keys) => Ok(keys.get(provider.id()).cloned()),
        }
    }
}

/// What the jobs know of Providers besides what `Store` keeps.
pub(crate) struct ProviderReads {
    keychain: Keychain,
    /// Whether Apple's Models can run, as last read.
    pub(crate) apple: Availability,
    /// The models folder; `None` where this platform has no data folder.
    library: Option<Library>,
    /// The downloaded Local Models as last read.
    downloaded: Vec<Downloaded>,
}

impl ProviderReads {
    /// The reads of the running app: nothing is read until [`ProviderReads::read`].
    pub(crate) fn live() -> Self {
        Self {
            keychain: Keychain::Live,
            apple: Availability::Unavailable,
            library: Library::open().ok(),
            downloaded: Vec::new(),
        }
    }

    /// The reads a fixture shows: `keys` stand in for the Keychain, Apple's Models can run, and
    /// no Local Model is downloaded.
    pub(crate) fn fixture(keys: &[Provider]) -> Self {
        let keys: HashMap<String, String> = keys
            .iter()
            // Not a real key: fixtures never touch the Mac's Keychain.
            .map(|provider| (provider.id().to_owned(), "fixture-key".to_owned()))
            .collect();
        let keychain = Keychain::Memory(keys);
        Self {
            keychain,
            apple: Availability::Available,
            library: None,
            downloaded: Vec::new(),
        }
    }

    /// Reads whether Apple's Models can run (`apple`), and which Local Models are downloaded.
    pub(crate) fn read(&mut self, apple: Availability) {
        self.apple = apple;
        self.reread_downloaded();
    }

    /// Reads the models folder again.
    pub(crate) fn reread_downloaded(&mut self) {
        if let Some(library) = &self.library {
            self.downloaded = library.downloaded();
        }
    }
}

impl Crumble {
    /// The Model the remote `provider` uses for `job`: the one saved in Settings, else its
    /// default; `None` when it doesn't do `job` or has neither.
    pub(crate) fn provider_model(&self, provider: Provider, job: Job) -> Option<String> {
        let remote = provider.remote()?;
        let settings = self.store.provider(provider.id());
        remote
            .model(job, saved_model(&settings, job))
            .map(str::to_owned)
    }

    /// `provider`'s key, for a job about to start; `None` when it has none. The error is for the
    /// user.
    pub(crate) fn saved_key(&self, provider: Provider) -> Result<Option<String>, String> {
        self.provider_reads.keychain.get(provider)
    }

    /// The models folder and the picked Local Model, read from disk now, as a job needs it.
    pub(crate) fn local_model_on_disk(&self) -> Option<(&Library, Downloaded)> {
        let library = self.provider_reads.library.as_ref()?;
        Some((library, library.get(self.store.local_model()?)?))
    }

    /// The picked Local Model's name, from its download or the list, for the user.
    pub(crate) fn local_model_name(&self) -> String {
        let slug = self.store.local_model().unwrap_or_default();
        self.picked_local_model()
            .map(|downloaded| downloaded.model.name.clone())
            .or_else(|| find(slug).map(|model| model.name.clone()))
            .unwrap_or_else(|| "The Local Model".to_owned())
    }
}
