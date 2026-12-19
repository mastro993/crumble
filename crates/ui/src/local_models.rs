//! Local Models: the downloaded ones, which Settings › Transcription lists and picks from. The
//! Local Models section grows this area (rune-migration-9).

use crate::crumble::Crumble;
use crumble_local_models::{Downloaded, Library};

/// The models folder and what it holds, read when Settings opens or picks a section.
#[derive(Default)]
pub(crate) struct LocalModels {
    /// The models folder; `None` for fixtures, which hold `downloaded` and read no folder.
    library: Option<Library>,
    downloaded: Vec<Downloaded>,
}

impl LocalModels {
    /// The Models downloaded when the folder was last read.
    pub(crate) fn downloaded(&self) -> &[Downloaded] {
        &self.downloaded
    }

    /// Reads the models folder again, so a Model deleted in Finder drops out. Does nothing for
    /// fixtures.
    pub(crate) fn reread(&mut self) {
        if let Some(library) = &self.library {
            self.downloaded = library.downloaded();
        }
    }

    /// The folder of the running app, read once now.
    pub(crate) fn live() -> Self {
        let library = Library::open()
            .map_err(|error| eprintln!("Could not open the models folder: {error:#}"))
            .ok();
        let mut models = Self {
            library,
            downloaded: Vec::new(),
        };
        models.reread();
        models
    }

    /// A fixture holding `downloaded` and reading no folder.
    pub(crate) fn fixture(downloaded: Vec<Downloaded>) -> Self {
        Self {
            library: None,
            downloaded,
        }
    }
}

impl Crumble {
    /// The downloaded Local Model Transcripts use, when the one picked in Settings is still
    /// downloaded.
    pub(crate) fn picked_local_model(&self) -> Option<&Downloaded> {
        let slug = self.store.local_model()?;
        (self.local_models.downloaded().iter()).find(|downloaded| downloaded.model.slug == slug)
    }
}

#[cfg(test)]
mod tests {
    use super::LocalModels;
    use crumble_local_models::Downloaded;

    fn downloaded(index: usize) -> Downloaded {
        Downloaded {
            model: crumble_local_models::catalog()[index].clone(),
            offered: true,
        }
    }

    #[test]
    fn a_fixture_holds_its_models_and_rereading_asks_no_folder() {
        let mut models = LocalModels::fixture(vec![downloaded(0), downloaded(1)]);
        assert_eq!(models.downloaded().len(), 2);
        models.reread();
        assert_eq!(models.downloaded().len(), 2);
        assert!(LocalModels::default().downloaded().is_empty());
    }
}
