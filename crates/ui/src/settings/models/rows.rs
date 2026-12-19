//! The rows of the Transcription, Summary and Intelligence Provider selects: Apple's, Local
//! Models' for Transcripts, then each remote Provider set up for the job, each led by the
//! Provider's logo. A picked remote Provider no longer set up, such as one whose key was
//! removed, stays as a row of its own, so the pick isn't silently replaced; its jobs then say
//! what it lacks.

use crate::providers::SetUp;
use crumble_remote::{Job, Provider};

/// What a picked remote Provider that is no longer set up says in its row.
const NOT_SET_UP: &str = "Not set up";
/// What a set-up remote Provider at a loopback address says in its row.
const ON_THIS_MAC: &str = "On this Mac";

/// A row of a Provider select; Apple's is disabled while its Model can't make Summaries or
/// answer.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ProviderRow {
    pub(super) provider: Provider,
    pub(super) description: Option<&'static str>,
    pub(super) disabled: bool,
}

impl ProviderRow {
    /// `provider`'s row, enabled.
    fn new(provider: Provider, description: Option<&'static str>) -> Self {
        Self {
            provider,
            description,
            disabled: false,
        }
    }
}

/// The Provider select's rows for `job`, and the row of `picked`: Apple's, disabled for
/// Summaries and Intelligence unless `apple_runs`; for Transcripts, Local Models' when
/// `local_models` are downloaded or it is picked; then each of `set_up`; then `picked` when it
/// is a remote Provider that does `job` but is no longer set up.
pub(super) fn provider_rows(
    job: Job,
    apple_runs: bool,
    local_models: bool,
    set_up: &[SetUp],
    picked: Option<Provider>,
) -> (Vec<ProviderRow>, Option<usize>) {
    let transcribes = job == Job::Transcription;
    // Apple's Model always offers to transcribe.
    let mut rows = vec![ProviderRow {
        disabled: !transcribes && !apple_runs,
        ..ProviderRow::new(Provider::Apple, None)
    }];
    if transcribes && (local_models || picked == Some(Provider::Local)) {
        rows.push(ProviderRow::new(Provider::Local, None));
    }
    rows.extend((set_up.iter()).map(|set_up| {
        ProviderRow::new(set_up.provider, set_up.on_this_mac.then_some(ON_THIS_MAC))
    }));
    let selected = picked.and_then(|picked| {
        let found = rows.iter().position(|row| row.provider == picked);
        found.or_else(|| {
            (picked.remote().is_some() && picked.does(job)).then(|| {
                rows.push(ProviderRow::new(picked, Some(NOT_SET_UP)));
                rows.len() - 1
            })
        })
    });
    (rows, selected)
}

#[cfg(test)]
mod tests {
    use super::{ProviderRow, provider_rows};
    use crate::providers::SetUp;
    use crumble_remote::{Job, Provider};

    fn set_up(provider: Provider, on_this_mac: bool) -> SetUp {
        SetUp {
            provider,
            on_this_mac,
        }
    }

    /// Each row's name, description and whether it is disabled, as the select shows them.
    fn shown(rows: &[ProviderRow]) -> Vec<(&'static str, Option<&'static str>, bool)> {
        (rows.iter())
            .map(|row| (row.provider.name(), row.description, row.disabled))
            .collect()
    }

    #[test]
    fn summary_and_intelligence_rows_are_apple_then_each_set_up_provider() {
        let set_up = [
            set_up(Provider::Anthropic, false),
            set_up(Provider::OpenAiCompatible, true),
        ];
        let picked = Some(Provider::OpenAiCompatible);
        for job in [Job::Summary, Job::Intelligence] {
            let (rows, selected) = provider_rows(job, false, true, &set_up, picked);
            assert_eq!(
                shown(&rows),
                [
                    ("Apple, on this Mac", None, true),
                    ("Anthropic", None, false),
                    ("OpenAI-compatible server", Some("On this Mac"), false),
                ],
                "{job:?}"
            );
            assert_eq!(selected, Some(2));
        }
        // Apple's row is enabled once its Model can run.
        let (rows, _) = provider_rows(Job::Intelligence, true, false, &set_up, None);
        assert!(!rows[0].disabled);
    }

    #[test]
    fn a_picked_provider_no_longer_set_up_keeps_its_row() {
        let (rows, selected) = provider_rows(Job::Summary, true, false, &[], Some(Provider::Xai));
        assert_eq!(selected, Some(1));
        assert_eq!(shown(&rows)[1], ("xAI", Some("Not set up"), false));
        // Nothing to keep: none picked, or one that can't do the job.
        assert_eq!(provider_rows(Job::Summary, true, false, &[], None).1, None);
        let picked = Some(Provider::ElevenLabs);
        let (rows, selected) = provider_rows(Job::Summary, true, false, &[], picked);
        assert_eq!((rows.len(), selected), (1, None));
    }

    #[test]
    fn transcription_rows_are_apple_local_models_then_set_up_providers() {
        let set_up = [set_up(Provider::OpenAi, false)];
        let picked = Some(Provider::OpenAi);
        let (rows, selected) = provider_rows(Job::Transcription, false, true, &set_up, picked);
        assert_eq!(
            shown(&rows),
            [
                ("Apple, on this Mac", None, false),
                ("Crumble, on this Mac", None, false),
                ("OpenAI", None, false),
            ]
        );
        assert_eq!(selected, Some(2));
        // Local Models show once one is downloaded, or while picked.
        let picked = Some(Provider::Local);
        let (rows, selected) = provider_rows(Job::Transcription, true, false, &[], picked);
        assert_eq!((rows.len(), selected), (2, Some(1)));
        let (rows, _) = provider_rows(Job::Transcription, true, false, &[], None);
        assert_eq!(rows.len(), 1);
    }
}
