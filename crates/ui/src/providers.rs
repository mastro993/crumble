//! Settings › Providers: which remote Providers have a key in the Keychain and the Models each
//! listed this run, whether a Provider is set up or ready for a job, and the changes Settings
//! makes to one: its key through `Keychain`, its address and Models through `Store`, each kept
//! as it changes. The section's list is drawn in `list`, each Provider's logo in `logo` and the
//! line saying what it does in `detail`; Set up and Edit open its dialog, in `dialog`, which
//! sets up its key and address. Its Models are picked in the sections of their jobs, which list
//! them through `listing`. A key is never read back to show: only a check or a job reads it
//! (ADR 0011).

mod detail;
pub(crate) mod dialog;
mod keychain;
pub(crate) mod list;
mod listing;
pub(crate) mod logo;

use crate::crumble::Crumble;
pub(crate) use dialog::ProviderDialog;
pub(crate) use keychain::Keychain;
pub(crate) use listing::Listing;

use crumble_remote::{Job, Listed, Provider, Remote, runs_locally};
use crumble_store::ProviderSettings;
use crumble_summarize::Availability;
use rune::machine::{Attempt, Seq};
use std::collections::{HashMap, HashSet};

/// What Settings knows of the remote Providers besides what `Store` keeps.
pub(crate) struct Providers {
    keychain: Keychain,
    /// The Providers with a key: listed at launch without reading a key, then kept as keys are
    /// saved and removed.
    saved_keys: HashSet<Provider>,
    /// The Models each Provider listed when it was last checked this run.
    listed: HashMap<Provider, Listed>,
    /// The listings of Models running, and those that failed since Settings last showed a
    /// section.
    listing: HashMap<Provider, Listing>,
    /// Issues the attempts that fence a ping's answer.
    seq: Seq,
    /// The ping of a key being typed, by Provider. It outlives the dialog, so a key typed just
    /// before it closes is still kept once its ping passes.
    typed: HashMap<Provider, Attempt>,
    /// The open Provider's dialog.
    pub(crate) dialog: Option<ProviderDialog>,
}

impl Providers {
    /// The Providers of the running app, with the keys the login Keychain holds. Reads none.
    pub(crate) fn live() -> Self {
        Self::with(Keychain::Live)
    }

    /// The Providers a fixture shows: `keys` stand in for the Keychain, and no job runs.
    pub(crate) fn fixture(keys: &[Provider]) -> Self {
        let keychain = Keychain::memory();
        for provider in keys {
            // Not a real key: fixtures never touch the Mac's Keychain.
            let _ = keychain.set(*provider, "fixture-key");
        }
        Self::with(keychain)
    }

    fn with(keychain: Keychain) -> Self {
        Self {
            saved_keys: with_keys(keychain.saved()),
            keychain,
            listed: HashMap::new(),
            listing: HashMap::new(),
            seq: Seq::new(),
            typed: HashMap::new(),
            dialog: None,
        }
    }

    /// Whether `provider` has a key.
    pub(crate) fn has_key(&self, provider: Provider) -> bool {
        self.saved_keys.contains(&provider)
    }

    /// The Models `provider` listed when it was last checked this run.
    pub(crate) fn listed(&self, provider: Provider) -> Option<&Listed> {
        self.listed.get(&provider)
    }

    /// The keys, for tests to look in.
    #[cfg(test)]
    pub(crate) fn keychain(&self) -> &Keychain {
        &self.keychain
    }
}

/// The remote Providers among `accounts`, the Keychain's; an id this Crumble doesn't know is
/// left out.
fn with_keys(accounts: impl IntoIterator<Item = String>) -> HashSet<Provider> {
    (accounts.into_iter())
        .filter_map(|id| Provider::from_id(&id))
        .filter(|provider| provider.remote().is_some())
        .collect()
}

/// The Model `settings` keep for `job`; `None` for the Provider's default.
pub(crate) fn saved_model(settings: &ProviderSettings, job: Job) -> Option<&str> {
    match job {
        Job::Transcription => settings.transcription_model.as_deref(),
        Job::Summary => settings.summary_model.as_deref(),
        Job::Intelligence => settings.intelligence_model.as_deref(),
    }
}

/// Whether the remote Provider `remote`, with `settings` and a key when `has_key`, is ready for
/// `job`: it has a key if it needs one, an address requests can go to, and a Model for `job`,
/// which it must do.
fn remote_ready(remote: &Remote, job: Job, has_key: bool, settings: &ProviderSettings) -> bool {
    let saved_base_url = settings.base_url.as_deref().unwrap_or_default();
    remote.is_set_up(has_key, saved_base_url)
        && remote.model(job, saved_model(settings, job)).is_some()
}

/// A remote Provider set up for a job, as the Provider selects list it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SetUp {
    pub(crate) provider: Provider,
    /// Whether its address is on this Mac, so what it gets stays here.
    pub(crate) on_this_mac: bool,
}

impl Crumble {
    /// The address requests to `provider` go to: the one saved in Settings, else its usual
    /// one; "" for a server not given one yet, and for Apple's and Local Models.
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

    /// `provider`'s key, for a job about to start; `None` when it has none. The error is for the
    /// user. Only a job, a check or a listing reads a key, to put it in a request's header.
    pub(crate) fn saved_key(&self, provider: Provider) -> Result<Option<String>, String> {
        self.providers.keychain.get(provider)
    }

    /// Whether the remote `provider` has what every request needs: a key if it requires one,
    /// and an address requests can go to. Its Models are then picked in their jobs' sections.
    pub(crate) fn is_set_up(&self, provider: Provider) -> bool {
        provider.remote().is_some_and(|remote| {
            let saved = self.store.provider(provider.id()).base_url;
            remote.is_set_up(
                self.providers.has_key(provider),
                saved.as_deref().unwrap_or_default(),
            )
        })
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
                self.providers.has_key(provider),
                &self.store.provider(provider.id()),
            ),
            None if provider == Provider::Local => self.picked_local_model().is_some(),
            None => {
                job == Job::Transcription || self.settings.models.apple == Availability::Available
            }
        }
    }

    /// The remote Providers set up for `job`, in Settings' order.
    pub(crate) fn set_up_remotes(&self, job: Job) -> Vec<SetUp> {
        (Provider::REMOTE.into_iter())
            .filter(|&provider| provider.does(job) && self.is_set_up(provider))
            .map(|provider| SetUp {
                provider,
                on_this_mac: runs_locally(provider, &self.provider_address(provider)),
            })
            .collect()
    }

    /// Keeps `key` as `provider`'s once a check passed with it, with the Models that check
    /// `listed`. The error is for the user.
    pub(crate) fn save_key(
        &mut self,
        provider: Provider,
        key: &str,
        listed: Listed,
    ) -> Result<(), String> {
        self.providers.keychain.set(provider, key.trim())?;
        self.providers.saved_keys.insert(provider);
        self.keep_listed(provider, listed);
        self.provider_changed(provider);
        Ok(())
    }

    /// Deletes `provider`'s key, and the Models it listed. The error is for the user.
    pub(crate) fn remove_key(&mut self, provider: Provider) -> Result<(), String> {
        self.providers.keychain.delete(provider)?;
        // A key typed before is no longer wanted: its ping must not save it over the Remove.
        self.providers.typed.remove(&provider);
        self.providers.saved_keys.remove(&provider);
        self.providers.forget_listed(provider);
        self.provider_changed(provider);
        Ok(())
    }

    /// Keeps `address` as where `provider`'s requests go, "" for its usual address, as it is
    /// typed. The Models it listed and its failures were about the old address.
    pub(crate) fn set_provider_address(&mut self, provider: Provider, address: &str) {
        let mut settings = self.store.provider(provider.id());
        settings.base_url = Some(address.to_owned());
        self.store.set_provider(provider.id(), settings);
        self.providers.forget_listed(provider);
        self.forget_failures(provider, None);
    }

    /// Keeps `model` as the Model `provider` uses for `job`, and forgets what its old Model
    /// failed at; a Summary Model may now summarize older Transcripts.
    pub(crate) fn set_provider_model(&mut self, provider: Provider, job: Job, model: &str) {
        let mut settings = self.store.provider(provider.id());
        let saved = match job {
            Job::Transcription => &mut settings.transcription_model,
            Job::Summary => &mut settings.summary_model,
            Job::Intelligence => &mut settings.intelligence_model,
        };
        *saved = Some(model.to_owned());
        self.store.set_provider(provider.id(), settings);
        match job {
            Job::Transcription => self.forget_failures(provider, Some(Job::Transcription)),
            Job::Summary => {
                self.forget_failures(provider, Some(Job::Summary));
                self.summarize_unsummarized();
            }
            Job::Intelligence => {}
        }
    }

    /// Follows a key saved or removed for `provider`: its failures may not happen again, and it
    /// may now summarize older Transcripts.
    fn provider_changed(&mut self, provider: Provider) {
        self.forget_failures(provider, None);
        self.summarize_unsummarized();
    }
}

#[cfg(test)]
mod tests {
    use super::{remote_ready, saved_model, with_keys};
    use crumble_remote::{Job, Provider, Remote};
    use crumble_store::ProviderSettings;
    use std::collections::HashSet;

    fn remote(provider: Provider) -> &'static Remote {
        provider
            .remote()
            .unwrap_or_else(|| panic!("{provider:?} isn't remote"))
    }

    #[test]
    fn keys_count_only_for_the_remote_providers_this_crumble_knows() {
        let accounts = [
            "anthropic",
            "openai-compatible",
            "apple",
            "claude",
            "copilot",
        ];
        assert_eq!(
            with_keys(accounts.map(str::to_owned)),
            HashSet::from([Provider::Anthropic, Provider::OpenAiCompatible])
        );
    }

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
    fn a_company_is_ready_with_its_key_for_the_jobs_it_does() {
        let anthropic = remote(Provider::Anthropic);
        let defaults = ProviderSettings::default();
        assert!(remote_ready(anthropic, Job::Summary, true, &defaults));
        assert!(remote_ready(anthropic, Job::Intelligence, true, &defaults));
        assert!(!remote_ready(anthropic, Job::Summary, false, &defaults));
        // Its Models don't transcribe.
        assert!(!remote_ready(
            anthropic,
            Job::Transcription,
            true,
            &defaults
        ));
        let unsendable = ProviderSettings {
            base_url: Some("api.anthropic.com".to_owned()),
            ..ProviderSettings::default()
        };
        assert!(!remote_ready(anthropic, Job::Summary, true, &unsendable));
    }

    #[test]
    fn a_server_needs_an_address_and_a_model_but_no_key() {
        let server = remote(Provider::OpenAiCompatible);
        let defaults = ProviderSettings::default();
        assert!(!remote_ready(server, Job::Transcription, true, &defaults));
        let addressed = ProviderSettings {
            base_url: Some("http://localhost:11434/v1".to_owned()),
            ..ProviderSettings::default()
        };
        // Its Transcription Model has a default; its chat Models are typed in.
        assert!(remote_ready(server, Job::Transcription, false, &addressed));
        assert!(!remote_ready(server, Job::Summary, false, &addressed));
        let with_model = ProviderSettings {
            summary_model: Some("llama3.2".to_owned()),
            ..addressed
        };
        assert!(remote_ready(server, Job::Summary, false, &with_model));
        assert!(!remote_ready(server, Job::Intelligence, false, &with_model));
    }
}
