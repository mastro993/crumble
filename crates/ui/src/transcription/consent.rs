//! The one check a Recording's audio passes before it leaves the Mac: a remote Model gets it
//! only once the user agreed to send audio to that Provider, Model and host, which `Store`
//! remembers (ADR 0008). `consent_needed` is that check and uses no Rune; the rest says which
//! Model makes a Transcript and what it needs.

use crate::crumble::Crumble;
use crumble_remote::{Job, Provider, host, runs_locally};
use crumble_transcribe::{Apple, Local, Transcriber};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// What the user agrees to before audio goes to a remote Model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Consent {
    pub(crate) provider: Provider,
    pub(crate) model: String,
    /// The host of the Provider's address in lowercase, as the consent is kept.
    pub(crate) host: String,
}

/// What the user must agree to before `provider`, at `address` with `model` for transcribing,
/// gets a Recording's audio; `None` when its address is on the Mac, it has no address requests
/// can go to or no Transcription Model, or `agreed` says the user already agreed for that
/// Provider, Model and host.
pub(crate) fn consent_needed(
    provider: Provider,
    address: &str,
    model: Option<String>,
    agreed: impl Fn(&str, &str, &str) -> bool,
) -> Option<Consent> {
    if runs_locally(provider, address) {
        return None;
    }
    let consent = Consent {
        provider,
        model: model?,
        host: host(address)?,
    };
    (!agreed(provider.id(), &consent.model, &consent.host)).then_some(consent)
}

impl Crumble {
    /// The Transcription Model's Provider picked in Settings: Apple's until another is.
    pub(crate) fn transcription_provider(&self) -> Provider {
        Provider::from_id(self.store.transcription_provider()).unwrap_or(Provider::Apple)
    }

    /// The locale Transcripts are made in: the one picked in Settings, else the Mac's.
    pub(crate) fn transcription_locale(&self) -> String {
        self.store
            .transcription_locale()
            .map_or_else(|| self.engines.locale(), str::to_owned)
    }

    /// What the user must agree to before `provider` gets a Recording's audio, if anything.
    pub(crate) fn consent_for(&self, provider: Provider) -> Option<Consent> {
        consent_needed(
            provider,
            &self.provider_address(provider),
            self.provider_model(provider, Job::Transcription),
            |provider, model, host| self.store.has_audio_consent(provider, model, host),
        )
    }

    /// The Transcriber for `provider`, with the Settings picks and a remote Provider's key from
    /// the Keychain; or why there is none, for the user. `cancel` stops a Local Model's worker
    /// once set.
    pub(super) fn transcriber(
        &self,
        provider: Provider,
        cancel: &Arc<AtomicBool>,
    ) -> Result<Box<dyn Transcriber + Send>, String> {
        Ok(match provider {
            Provider::Apple => Box::new(Apple),
            Provider::Local => {
                let (library, downloaded) = self
                    .local_model_on_disk()
                    .ok_or_else(|| format!("{} isn't downloaded.", self.local_model_name()))?;
                Box::new(Local {
                    model: library.path(&downloaded.model),
                    vad: library.vad(),
                    name: downloaded.model.name,
                    cancel: cancel.clone(),
                })
            }
            _ => Box::new(crumble_transcribe::Remote {
                provider,
                base_url: self.provider_address(provider),
                api_key: self.saved_key(provider)?,
                model: self
                    .provider_model(provider, Job::Transcription)
                    .unwrap_or_default(),
            }),
        })
    }

    /// What `provider` is called where the user picks it to transcribe: the picked Local Model's
    /// name for a Local Model.
    pub(crate) fn transcriber_name(&self, provider: Provider) -> String {
        match provider {
            Provider::Local => self.local_model_name(),
            _ => provider.name().to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Consent, consent_needed};
    use crumble_remote::Provider;

    fn model(name: &str) -> Option<String> {
        Some(name.to_owned())
    }

    #[test]
    fn a_company_is_asked_about_until_its_model_and_host_were_agreed_to() {
        let wanted = consent_needed(
            Provider::OpenAi,
            "https://api.openai.com/v1",
            model("whisper-1"),
            |_, _, _| false,
        );
        assert_eq!(
            wanted,
            Some(Consent {
                provider: Provider::OpenAi,
                model: "whisper-1".to_owned(),
                host: "api.openai.com".to_owned(),
            })
        );
        let agreed = consent_needed(
            Provider::OpenAi,
            "https://api.openai.com/v1",
            model("whisper-1"),
            |provider, model, host| {
                (provider, model, host) == ("openai", "whisper-1", "api.openai.com")
            },
        );
        assert_eq!(agreed, None);
        // Another Model on the same host is another question.
        let other = consent_needed(
            Provider::OpenAi,
            "https://api.openai.com/v1",
            model("gpt-transcribe"),
            |_, model, _| model == "whisper-1",
        );
        assert_eq!(other.map(|c| c.model), Some("gpt-transcribe".to_owned()));
    }

    #[test]
    fn a_server_on_this_mac_is_never_asked_about() {
        for address in [
            "http://localhost:8000/v1",
            "http://127.0.0.1:8000/v1",
            "http://[::1]:8000/v1",
        ] {
            assert_eq!(
                consent_needed(
                    Provider::OpenAiCompatible,
                    address,
                    model("whisper-1"),
                    |_, _, _| false
                ),
                None,
                "{address}"
            );
        }
    }

    #[test]
    fn a_server_elsewhere_is_asked_about_by_its_own_host() {
        let wanted = consent_needed(
            Provider::OpenAiCompatible,
            "http://whisper.lan:8000/v1",
            model("whisper-1"),
            |_, _, _| false,
        );
        assert_eq!(wanted.map(|c| c.host), Some("whisper.lan".to_owned()));
    }

    #[test]
    fn a_company_behind_a_proxy_on_this_mac_is_still_asked_about() {
        let wanted = consent_needed(
            Provider::OpenAi,
            "http://localhost:4000/v1",
            model("whisper-1"),
            |_, _, _| false,
        );
        assert_eq!(wanted.map(|c| c.host), Some("localhost".to_owned()));
    }

    #[test]
    fn no_model_and_no_usable_address_mean_nothing_is_sent_to_agree_to() {
        let never = |_: &str, _: &str, _: &str| false;
        assert_eq!(
            consent_needed(Provider::OpenAi, "https://api.openai.com/v1", None, never),
            None
        );
        assert_eq!(
            consent_needed(Provider::OpenAiCompatible, "whisper.lan", model("m"), never),
            None
        );
    }

    #[test]
    fn apple_and_local_models_stay_on_this_mac() {
        let never = |_: &str, _: &str, _: &str| false;
        assert_eq!(consent_needed(Provider::Apple, "", None, never), None);
        assert_eq!(consent_needed(Provider::Local, "", None, never), None);
    }
}
