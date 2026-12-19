//! What the Transcript and Summary jobs read of the Providers: where each one's requests go, its
//! Models, whether it is ready for a job, its API key, whether Apple's Models can run, and the
//! Local Model picked and downloaded. They are Settings' to own (`providers`, `local_models`),
//! which are not on this branch yet; the lane merge deletes this module and `Crumble` takes the
//! same methods from there. Keys are read through `crumble_store::secrets` only (ADR 0011).

use crate::crumble::Crumble;
use crate::route::Route;
use crumble_local_models::{Downloaded, Library, find};
use crumble_remote::{Job, Provider, Remote};
use crumble_store::{ProviderSettings, secrets};
use crumble_summarize::Availability;
use std::collections::{HashMap, HashSet};

/// Where API keys are kept: the login Keychain, or for fixtures and tests a map in memory, so a
/// snapshot or a test never asks the Mac for a key.
pub(crate) enum Keychain {
    Live,
    Memory(HashMap<String, String>),
}

impl Keychain {
    /// The ids of the Providers that have a key, read without reading any key.
    fn saved(&self) -> HashSet<Provider> {
        let accounts: Vec<String> = match self {
            Keychain::Live => {
                // First, so a key an earlier Crumble saved counts.
                if let Err(error) = secrets::move_old_keys() {
                    eprintln!("Could not move the old API keys: {error:#}");
                }
                secrets::saved()
                    .unwrap_or_else(|error| {
                        eprintln!("Could not read which API keys the Keychain holds: {error:#}");
                        Default::default()
                    })
                    .into_iter()
                    .collect()
            }
            Keychain::Memory(keys) => keys.keys().cloned().collect(),
        };
        (accounts.iter())
            .filter_map(|id| Provider::from_id(id))
            .filter(|provider| provider.remote().is_some())
            .collect()
    }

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
    /// The Providers with a key, listed once without reading any key.
    saved: HashSet<Provider>,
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
            saved: HashSet::new(),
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
            saved: keychain.saved(),
            keychain,
            apple: Availability::Available,
            library: None,
            downloaded: Vec::new(),
        }
    }

    /// Reads which Providers have a key, whether Apple's Models can run (`apple`), and which
    /// Local Models are downloaded.
    pub(crate) fn read(&mut self, apple: Availability) {
        self.saved = self.keychain.saved();
        self.apple = apple;
        self.reread_downloaded();
    }

    /// Reads the models folder again.
    pub(crate) fn reread_downloaded(&mut self) {
        if let Some(library) = &self.library {
            self.downloaded = library.downloaded();
        }
    }

    /// Whether `provider` has a key.
    fn has_key(&self, provider: Provider) -> bool {
        self.saved.contains(&provider)
    }
}

/// The Model `settings` keep for `job`; `None` for the Provider's default.
fn saved_model(settings: &ProviderSettings, job: Job) -> Option<&str> {
    match job {
        Job::Transcription => settings.transcription_model.as_deref(),
        Job::Summary => settings.summary_model.as_deref(),
        Job::Intelligence => settings.intelligence_model.as_deref(),
    }
}

/// Whether the remote Provider `remote`, with `settings` and a key when `has_key`, is ready for
/// `job`: it has a key if it needs one, an address requests can go to, and a Model for `job`.
fn remote_ready(remote: &Remote, job: Job, has_key: bool, settings: &ProviderSettings) -> bool {
    let saved_base_url = settings.base_url.as_deref().unwrap_or_default();
    remote.is_set_up(has_key, saved_base_url)
        && remote.model(job, saved_model(settings, job)).is_some()
}

/// The part of Settings an "Open Settings" button leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsTarget {
    LocalModels,
    Providers,
    Summary,
}

impl Crumble {
    /// The address requests to `provider` go to: the one saved in Settings, else its usual one;
    /// "" for a server not given one yet, and for Apple's and Local Models.
    pub(crate) fn provider_address(&self, provider: Provider) -> String {
        let Some(remote) = provider.remote() else {
            return String::new();
        };
        let saved = self.store.provider(provider.id()).base_url;
        remote
            .base_url(saved.as_deref().unwrap_or_default())
            .to_owned()
    }

    /// The Model the remote `provider` uses for `job`: the one saved in Settings, else its
    /// default; `None` when it doesn't do `job` or has neither.
    pub(crate) fn provider_model(&self, provider: Provider, job: Job) -> Option<String> {
        let remote = provider.remote()?;
        let settings = self.store.provider(provider.id());
        remote
            .model(job, saved_model(&settings, job))
            .map(str::to_owned)
    }

    /// Whether `provider` can do `job` with what Settings holds. Apple's Models always offer to
    /// transcribe, and do the rest while Apple Intelligence can run; a Local Model transcribes
    /// once picked and downloaded; a remote Provider needs a key if it takes one, an address
    /// requests can go to, and a Model for `job`.
    pub(crate) fn ready_for(&self, provider: Provider, job: Job) -> bool {
        if !provider.does(job) {
            return false;
        }
        match provider.remote() {
            Some(remote) => remote_ready(
                remote,
                job,
                self.provider_reads.has_key(provider),
                &self.store.provider(provider.id()),
            ),
            None if provider == Provider::Local => self.picked_local_model().is_some(),
            None => {
                job == Job::Transcription || self.provider_reads.apple == Availability::Available
            }
        }
    }

    /// `provider`'s key, for a job about to start; `None` when it has none. The error is for the
    /// user.
    pub(crate) fn saved_key(&self, provider: Provider) -> Result<Option<String>, String> {
        self.provider_reads.keychain.get(provider)
    }

    /// The picked Local Model, while it is downloaded as last read.
    pub(crate) fn picked_local_model(&self) -> Option<&Downloaded> {
        let slug = self.store.local_model()?;
        (self.provider_reads.downloaded.iter()).find(|downloaded| downloaded.model.slug == slug)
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

    /// Opens Settings. Its sections are not on this branch, so `target` only names where the
    /// lane merge sends the user.
    pub(crate) fn open_settings(&mut self, _target: SettingsTarget) {
        self.shell.navigate(Route::Settings);
    }
}

#[cfg(test)]
mod tests {
    use super::{remote_ready, saved_model};
    use crumble_remote::{Job, Provider};
    use crumble_store::ProviderSettings;

    #[test]
    fn each_job_reads_its_own_saved_model() {
        let settings = ProviderSettings {
            summary_model: Some("summary".to_owned()),
            transcription_model: Some("transcription".to_owned()),
            ..ProviderSettings::default()
        };
        assert_eq!(saved_model(&settings, Job::Summary), Some("summary"));
        assert_eq!(
            saved_model(&settings, Job::Transcription),
            Some("transcription")
        );
        assert_eq!(saved_model(&settings, Job::Intelligence), None);
    }

    #[test]
    fn a_company_is_ready_with_its_key_and_a_server_with_an_address() {
        let remote = |provider: Provider| match provider.remote() {
            Some(remote) => remote,
            None => panic!("{provider:?} isn't remote"),
        };
        let defaults = ProviderSettings::default();
        let anthropic = remote(Provider::Anthropic);
        assert!(remote_ready(anthropic, Job::Summary, true, &defaults));
        assert!(!remote_ready(anthropic, Job::Summary, false, &defaults));
        assert!(!remote_ready(
            anthropic,
            Job::Transcription,
            true,
            &defaults
        ));
        let server = remote(Provider::OpenAiCompatible);
        assert!(!remote_ready(server, Job::Transcription, false, &defaults));
        let addressed = ProviderSettings {
            base_url: Some("http://localhost:11434/v1".to_owned()),
            ..ProviderSettings::default()
        };
        assert!(remote_ready(server, Job::Transcription, false, &addressed));
    }
}
