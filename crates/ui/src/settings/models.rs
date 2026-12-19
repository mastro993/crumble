//! The state of the Transcription, Summary and Intelligence sections: whether Apple's Model can
//! run, the locales it transcribes, the open state of each select, and what picking in them
//! saves. The rows of each select are pure functions in `rows`, `choices` and `languages`; the
//! sections are drawn in `view`.

mod choices;
mod languages;
mod rows;
#[cfg(test)]
mod tests;
mod view;

use crate::crumble::Crumble;
use crate::route::Route;
use crate::settings::SettingsSection;
use crumble_remote::{Job, Provider};
use crumble_summarize::Availability;
use rune_kit::{ComboboxState, SelectState};

pub(crate) use languages::{LanguageRow, apple_language_rows};
pub(crate) use view::{intelligence, summary, transcription};

/// How often Settings asks macOS whether Apple's Model can run, while it shows.
const APPLE_READ_EVERY: f64 = 1.0;

/// A job's Provider select and Model combo box.
#[derive(Default)]
pub(crate) struct JobPicker {
    pub(crate) provider: SelectState,
    pub(crate) model: ComboboxState,
}

/// What the AI sections own: Apple's availability and the pickers.
pub(crate) struct ModelSettings {
    /// Whether Apple's on-device Model can run, as macOS last said.
    pub(crate) apple: Availability,
    /// Whether this is the running app, which asks macOS; a fixture never does.
    reads_apple: bool,
    /// The wall time macOS was last asked, `None` until a poll does.
    apple_read_at: Option<f64>,
    /// The locales Apple's SpeechAnalyzer transcribes, read once Crumble runs.
    pub(crate) apple_languages: Vec<LanguageRow>,
    transcription: JobPicker,
    summary: JobPicker,
    intelligence: JobPicker,
    /// The Local Model select under the Transcription Provider select.
    pub(crate) local_model: SelectState,
    /// The Transcription Language select.
    pub(crate) language: ComboboxState,
}

impl Default for ModelSettings {
    fn default() -> Self {
        Self {
            apple: Availability::Unavailable,
            reads_apple: false,
            apple_read_at: None,
            apple_languages: Vec::new(),
            transcription: JobPicker::default(),
            summary: JobPicker::default(),
            intelligence: JobPicker::default(),
            local_model: SelectState::default(),
            language: ComboboxState::default(),
        }
    }
}

impl ModelSettings {
    /// What a fixture shows: Apple's Model able to run when `apple` is, and `languages` for it.
    pub(crate) fn fixture(apple: Availability, languages: Vec<LanguageRow>) -> Self {
        Self {
            apple,
            apple_languages: languages,
            ..Self::default()
        }
    }

    /// `job`'s pickers.
    pub(crate) fn picker(&self, job: Job) -> &JobPicker {
        match job {
            Job::Transcription => &self.transcription,
            Job::Summary => &self.summary,
            Job::Intelligence => &self.intelligence,
        }
    }

    /// `job`'s pickers, for the states a control owns.
    pub(crate) fn picker_mut(&mut self, job: Job) -> &mut JobPicker {
        match job {
            Job::Transcription => &mut self.transcription,
            Job::Summary => &mut self.summary,
            Job::Intelligence => &mut self.intelligence,
        }
    }
}

impl Crumble {
    /// Reads whether Apple's Model can run, which Settings and the jobs go by, and the locales it
    /// transcribes, as the running app starts. Headless runs never call it.
    pub(crate) fn read_apple(&mut self) {
        let models = &mut self.settings.models;
        models.apple = self.engines.apple_availability();
        models.apple_languages = apple_language_rows();
        models.reads_apple = true;
    }

    /// Asks macOS again whether Apple's Model can run while Settings shows, at most once a
    /// second. Does nothing for a fixture, which never read it. When it newly can run, its
    /// failures are forgotten and the backfill starts. True when the answer changed.
    pub(crate) fn poll_apple(&mut self, now: f64) -> bool {
        let models = &mut self.settings.models;
        let due = (models.apple_read_at).is_none_or(|read| now - read >= APPLE_READ_EVERY);
        if !models.reads_apple || !due || self.shell.route != Route::Settings {
            return false;
        }
        let was = models.apple;
        models.apple = self.engines.apple_availability();
        models.apple_read_at = Some(now);
        let now_runs = was != Availability::Available && models.apple == Availability::Available;
        if now_runs {
            self.forget_failures(Provider::Apple, None);
            self.summarize_unsummarized();
        }
        was != self.settings.models.apple
    }

    /// Saves `provider` as the one that does `job`. Local Models, for Transcripts, take the
    /// first downloaded Model when none is picked; a Summary Provider forgets the previous
    /// one's failures and may summarize older Transcripts.
    pub(crate) fn pick_job_provider(&mut self, job: Job, provider: Provider) {
        match job {
            Job::Transcription => {
                self.forget_transcription_failures();
                self.store.set_transcription_provider(provider.id());
                if provider == Provider::Local && self.picked_local_model().is_none() {
                    let first = self.local_models.downloaded().first();
                    let slug = first.map(|downloaded| downloaded.model.slug.clone());
                    self.store.set_local_model(slug.as_deref());
                }
            }
            Job::Summary => {
                let previous = self
                    .store
                    .summary_provider(self.settings.models.apple == Availability::Available);
                let previous = previous.and_then(Provider::from_id);
                self.store.set_summary_provider(provider.id());
                if let Some(previous) = previous {
                    self.forget_failures(previous, Some(Job::Summary));
                }
                self.summarize_unsummarized();
            }
            Job::Intelligence => self.store.set_intelligence_provider(provider.id()),
        }
        // A newly picked remote Provider lists its Models now, not when the section shows again.
        self.list_models(provider);
    }

    /// Forgets the failed Transcripts of the Transcription Provider, as it is about to change.
    pub(crate) fn forget_transcription_failures(&mut self) {
        if let Some(previous) = Provider::from_id(self.store.transcription_provider()) {
            self.forget_failures(previous, Some(Job::Transcription));
        }
    }

    /// The Provider picked for `job`: Apple's for Transcripts until another is, and for
    /// Summaries while it can run, as last read rather than asking macOS on each frame.
    pub(crate) fn picked_provider(&self, job: Job) -> Option<Provider> {
        let id = match job {
            Job::Transcription => Some(self.store.transcription_provider()),
            Job::Summary => {
                let apple_runs = self.settings.models.apple == Availability::Available;
                self.store.summary_provider(apple_runs)
            }
            Job::Intelligence => self.store.intelligence_provider(),
        };
        id.and_then(Provider::from_id)
    }

    /// Lists, once a run, the Models of the remote Provider picked for each of `jobs`.
    pub(crate) fn list_picked_models(&mut self, jobs: &[Job]) {
        let picked: Vec<Provider> = (jobs.iter())
            .filter_map(|&job| self.picked_provider(job))
            .collect();
        for provider in picked {
            self.list_models(provider);
        }
    }

    /// Saves the downloaded Local Model `slug` as the one Transcripts use.
    pub(crate) fn pick_local_model(&mut self, slug: &str) {
        self.store.set_local_model(Some(slug));
    }

    /// Saves `locale` for Transcripts, `None` for the Mac's; the Transcripts that failed may be
    /// tried again.
    pub(crate) fn pick_language(&mut self, locale: Option<&str>) {
        self.store.set_transcription_locale(locale);
        // A language that failed, or one Apple's Model lacked, may work now.
        for provider in Provider::ALL {
            if provider.does(Job::Transcription) {
                self.forget_failures(provider, Some(Job::Transcription));
            }
        }
    }

    /// Shows Settings on `section`, as a link elsewhere opens it. Reads the models folder, so a
    /// Local Model deleted in Finder drops out of the lists.
    pub(crate) fn open_settings(&mut self, section: SettingsSection) {
        self.shell.navigate(Route::Settings);
        self.pick_settings_section(section);
    }
}
