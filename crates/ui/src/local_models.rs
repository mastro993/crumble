//! Settings › Local Models: Handy's list of Models Crumble can download and run on the Mac,
//! filtered by name, streaming and language and sorted, with each one's download, Use and Delete
//! (ADR 0010). `crumble-local-models` downloads and deletes; downloads run as jobs that report
//! back through the app handle (ADR 0012). `rows` decides what the list shows, `downloads` runs
//! the jobs, `view` and `card` draw it, and only the rows in view are built.

mod card;
mod downloads;
mod filters;
mod languages;
mod progress;
mod rows;
mod scenes;
mod view;

use crumble_local_models::{Downloaded, Library, Model, catalog};
use rows::{Row, Sort, View};
use rune::machine::Seq;
use rune::{Selector, TextEdit, Tracked};
use rune_kit::{ComboboxState, SelectState};
use std::collections::HashMap;
use std::rc::Rc;

pub(crate) use downloads::Download;
pub(crate) use scenes::{deleting, in_progress};
pub(crate) use view::{overlay, view};

/// What the Local Models section shows, and the downloads running.
pub(crate) struct LocalModels {
    /// The models folder; `None` when this platform has no data folder.
    library: Option<Library>,
    /// The Models Handy's list offers.
    models: Tracked<Vec<Model>>,
    /// The downloaded Models as last read. Read again by [`LocalModels::reread`] when Settings
    /// opens, a section is picked, a download ends or a Model is deleted, as Finder may have
    /// changed the folder too.
    downloaded: Tracked<Vec<Downloaded>>,
    /// The ISO 639 code of each locale SpeechAnalyzer transcribes, once read.
    apple_languages: Tracked<Option<Vec<String>>>,
    /// The downloads running, by slug.
    pub(crate) downloads: HashMap<String, Download>,
    /// Why each Model's last download failed, until it is tried again.
    pub(crate) failures: HashMap<String, String>,
    /// Fences each download's updates: one that finds another attempt in its record is stale.
    seq: Seq,
    /// The search field.
    pub(crate) search: TextEdit,
    /// Whether only Models that can stream show.
    pub(crate) streaming: bool,
    /// The language filter as an ISO 639 code; `None` shows every language.
    pub(crate) language: Option<String>,
    /// The language combo box's open state and search.
    pub(crate) language_box: ComboboxState,
    /// The picked order, and whether it runs from the most down; picking it again flips it.
    sorted: (Sort, bool),
    /// The sort select's open state.
    pub(crate) sort_select: SelectState,
    /// The rows under the filters, recomputed only when one of them or the Models changed.
    rows: Selector<Vec<Row>>,
}

impl Default for LocalModels {
    /// No models folder and no Model downloaded, with Handy's list.
    fn default() -> Self {
        Self::with(None, catalog().to_vec(), Vec::new())
    }
}

impl LocalModels {
    /// The models folder as it is on this Mac, read now.
    pub(crate) fn open() -> Self {
        let library = Library::open()
            .inspect_err(|error| eprintln!("Could not find the models folder: {error:#}"))
            .ok();
        let downloaded = library
            .as_ref()
            .map(Library::downloaded)
            .unwrap_or_default();
        Self::with(library, catalog().to_vec(), downloaded)
    }

    /// Local Models over `library`, offering `models`, with `downloaded` read already.
    pub(crate) fn with(
        library: Option<Library>,
        models: Vec<Model>,
        downloaded: Vec<Downloaded>,
    ) -> Self {
        Self {
            library,
            models: Tracked::new(models),
            downloaded: Tracked::new(downloaded),
            apple_languages: Tracked::new(None),
            downloads: HashMap::new(),
            failures: HashMap::new(),
            seq: Seq::default(),
            search: TextEdit::default(),
            streaming: false,
            language: None,
            language_box: ComboboxState::default(),
            sorted: (Sort::Recommended, true),
            sort_select: SelectState::default(),
            rows: Selector::new(),
        }
    }

    /// The Model `slug` of Handy's list.
    pub(crate) fn model(&self, slug: &str) -> Option<Model> {
        self.models.iter().find(|model| model.slug == slug).cloned()
    }

    /// The downloaded Models.
    pub(crate) fn downloaded(&self) -> &[Downloaded] {
        &self.downloaded
    }

    /// Reads the models folder again, so a Model deleted or added outside Crumble shows.
    pub(crate) fn reread(&mut self) {
        let Some(library) = &self.library else {
            return;
        };
        let downloaded = library.downloaded();
        if downloaded != *self.downloaded {
            Tracked::set(&mut self.downloaded, downloaded);
        }
    }

    /// Follows the section showing: reads the folder again, and SpeechAnalyzer's locales the first
    /// time.
    pub(crate) fn shown(&mut self) {
        self.reread();
        self.load_apple_languages();
    }

    /// Records SpeechAnalyzer's locales, as ISO 639 codes, for the language filter.
    pub(crate) fn set_apple_languages(&mut self, locales: &[String]) {
        let mut codes: Vec<String> = locales
            .iter()
            .filter_map(|locale| locale.split(['_', '-']).next())
            .map(str::to_owned)
            .collect();
        codes.sort_unstable();
        codes.dedup();
        Tracked::set(&mut self.apple_languages, Some(codes));
    }

    /// Reads SpeechAnalyzer's locales from the Mac the first time, as the section opens.
    fn load_apple_languages(&mut self) {
        if self.apple_languages.is_none() {
            self.set_apple_languages(&crumble_transcribe::supported_locales());
        }
    }

    /// The rows under the search field and filters.
    fn rows(&self) -> Rc<Vec<Row>> {
        let language = self.language.as_deref();
        let (sort, descending) = self.sorted;
        let key = (
            self.search.text.as_str(),
            self.streaming,
            language,
            sort,
            descending,
        );
        self.rows.get_or_compute_eq(key, || {
            let apple_languages = self.apple_languages.as_deref().unwrap_or_default();
            let view = View {
                query: &self.search.text,
                streaming: self.streaming,
                language,
                sort,
                descending,
                apple_languages,
            };
            rows::rows(&view, &self.models, &self.downloaded)
        })
    }
}

impl crate::crumble::Crumble {
    /// The downloaded Local Model Transcripts use, when the one picked in Settings is still
    /// downloaded.
    pub(crate) fn picked_local_model(&self) -> Option<&Downloaded> {
        let slug = self.store.local_model()?;
        (self.local_models.downloaded().iter()).find(|downloaded| downloaded.model.slug == slug)
    }

    /// The models folder and the picked Local Model, read from disk now, as a job needs it.
    pub(crate) fn local_model_on_disk(&self) -> Option<(&Library, Downloaded)> {
        let library = self.local_models.library.as_ref()?;
        Some((library, library.get(self.store.local_model()?)?))
    }

    /// The picked Local Model's name, from its download or Handy's list, for the user.
    pub(crate) fn local_model_name(&self) -> String {
        let slug = self.store.local_model().unwrap_or_default();
        self.picked_local_model()
            .map(|downloaded| downloaded.model.name.clone())
            .or_else(|| self.local_models.model(slug).map(|model| model.name))
            .unwrap_or_else(|| "The Local Model".to_owned())
    }
}
