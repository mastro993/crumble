//! Downloading, cancelling, using and deleting Local Models. A download is one job on Rune's task
//! pool, calling `Library::download`, which reports each thousandth and its end through the app
//! handle; the record in `LocalModels::downloads` holds its attempt, so an update from a job the
//! record no longer holds changes nothing (ADR 0012).

use super::LocalModels;
use crate::crumble::Crumble;
use crate::shell::OpenDialog;
use crumble_local_models::{Library, Model, Outcome};
use crumble_remote::Provider;
use rune::machine::Attempt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A download running.
pub(crate) struct Download {
    pub(crate) held: u64,
    pub(crate) total: u64,
    /// The job this record belongs to.
    attempt: Attempt,
    /// Set by Cancel; the download stops at its next read and keeps what arrived.
    cancel: Arc<AtomicBool>,
}

impl Download {
    /// A download of `total` bytes with `held` of them in, as its job last reported.
    pub(crate) fn at(held: u64, total: u64) -> Self {
        Self {
            held,
            total,
            attempt: Attempt::default(),
            cancel: Arc::default(),
        }
    }
}

impl LocalModels {
    /// Records a download of `model` and returns what its job needs, unless there is no models
    /// folder or it is already downloading. Forgets the last failure.
    fn begin(&mut self, model: &Model) -> Option<(Library, Attempt, Arc<AtomicBool>)> {
        let library = self.library.clone()?;
        if self.downloads.contains_key(&model.slug) {
            return None;
        }
        self.failures.remove(&model.slug);
        let attempt = self.seq.next();
        let cancel = Arc::new(AtomicBool::new(false));
        self.downloads.insert(
            model.slug.clone(),
            Download {
                held: 0,
                total: model.file.size,
                attempt,
                cancel: cancel.clone(),
            },
        );
        Some((library, attempt, cancel))
    }

    /// A job's report of the bytes held. True when it changed what shows.
    pub(crate) fn progress(&mut self, slug: &str, attempt: Attempt, held: u64, total: u64) -> bool {
        match self.downloads.get_mut(slug) {
            Some(download) if download.attempt == attempt => {
                (download.held, download.total) = (held, total);
                true
            }
            _ => false,
        }
    }

    /// A job's end. A finished download is read from the folder; a cancelled one leaves its
    /// partial file for the next Download and no failure; a failed one says why. True when it
    /// changed what shows.
    pub(crate) fn ended(
        &mut self,
        slug: &str,
        attempt: Attempt,
        result: Result<Outcome, String>,
    ) -> bool {
        if self.downloads.get(slug).map(|d| d.attempt) != Some(attempt) {
            return false;
        }
        self.downloads.remove(slug);
        match result {
            Ok(Outcome::Done) => self.reread(),
            Ok(Outcome::Cancelled) => {}
            Err(message) => {
                self.failures.insert(slug.to_owned(), message);
            }
        }
        true
    }

    /// Stops the download of `slug`, keeping what arrived for the next Download. The record stays
    /// until the job ends, so a new one cannot start on the same partial file.
    pub(crate) fn cancel(&mut self, slug: &str) {
        if let Some(download) = self.downloads.get(slug) {
            download.cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl Crumble {
    /// Starts downloading `model`, unless it is already downloading. Does nothing until the app
    /// handle is set, as in a headless snapshot.
    pub(crate) fn download_local_model(&mut self, model: &Model) {
        let Some(app) = self.app.clone() else {
            return;
        };
        let Some((library, attempt, cancel)) = self.local_models.begin(model) else {
            return;
        };
        let wanted = model.clone();
        let spawned = rune::task::spawn("download local model", move || {
            let slug = wanted.slug.clone();
            let mut shown = u64::MAX;
            let reporter = app.clone();
            let progress = &mut |held: u64, total: u64| {
                // One update per thousandth, not per read.
                let thousandths = held * 1000 / total.max(1);
                if thousandths != shown {
                    shown = thousandths;
                    let slug = slug.clone();
                    reporter.update_if(move |s: &mut Crumble, _| {
                        s.local_models.progress(&slug, attempt, held, total)
                    });
                }
            };
            // A panic still ends the job, so the row never sticks on Cancel.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                library.download(&wanted, progress, &cancel)
            }))
            .map_err(|_| "Couldn't finish the download.".to_owned())
            .and_then(|done| done.map_err(|error| error.to_string()));
            let slug = wanted.slug;
            app.update_if(move |s: &mut Crumble, _| s.local_models.ended(&slug, attempt, result));
        });
        if spawned.is_err() {
            let models = &mut self.local_models;
            models.downloads.remove(&model.slug);
            let failure = "Couldn't start the download.".to_owned();
            models.failures.insert(model.slug.clone(), failure);
        }
    }

    /// Whether the downloaded Local Model `slug` is the Transcription Model.
    pub(crate) fn local_model_in_use(&self, slug: &str) -> bool {
        self.store.transcription_provider() == Provider::Local.id()
            && self.store.local_model() == Some(slug)
    }

    /// Whether Apple's Model is the Transcription Model.
    pub(crate) fn apple_model_in_use(&self) -> bool {
        self.store.transcription_provider() == Provider::Apple.id()
    }

    /// Makes the Local Model `slug` the Transcription Model.
    pub(crate) fn use_local_model(&mut self, slug: &str) {
        self.forget_transcription_failures();
        self.store.set_transcription_provider(Provider::Local.id());
        self.store.set_local_model(Some(slug));
    }

    /// Makes Apple's Model the Transcription Model.
    pub(crate) fn use_apple_model(&mut self) {
        self.forget_transcription_failures();
        self.store.set_transcription_provider(Provider::Apple.id());
    }

    /// Asks before deleting the downloaded Model `slug`.
    pub(crate) fn ask_to_delete_local_model(&mut self, slug: &str) {
        self.shell.dialog = Some(OpenDialog::DeleteLocalModel(slug.to_owned()));
    }

    /// Deletes the downloaded Model `slug`; deleting the one in use picks Apple's.
    pub(crate) fn delete_local_model(&mut self, slug: &str) {
        let Some(library) = &self.local_models.library else {
            return;
        };
        if let Err(error) = library.delete(slug) {
            eprintln!("Could not delete the Local Model: {error:#}");
            let failure = "Couldn't delete it.".to_owned();
            self.local_models.failures.insert(slug.to_owned(), failure);
        }
        if self.store.local_model() == Some(slug) {
            if self.store.transcription_provider() == Provider::Local.id() {
                self.use_apple_model();
            }
            self.store.set_local_model(None);
        }
        self.local_models.reread();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crumble_local_models::catalog;
    use std::fs;
    use std::path::PathBuf;

    /// A models folder that is removed when dropped.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("crumble-ui-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            Self(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn model() -> Model {
        catalog()[0].clone()
    }

    /// Local Models over `folder`.
    fn over(folder: &Folder) -> LocalModels {
        LocalModels {
            library: Some(Library::at(folder.0.clone())),
            ..LocalModels::default()
        }
    }

    #[test]
    fn a_download_starts_once_and_forgets_its_last_failure() {
        let folder = Folder::new("begin");
        let mut models = LocalModels::default();
        let model = model();
        assert!(models.begin(&model).is_none(), "no folder, no download");
        models = over(&folder);
        models.failures.insert(model.slug.clone(), "late".into());
        assert!(models.begin(&model).is_some());
        assert!(models.failures.is_empty());
        assert!(models.downloads.contains_key(&model.slug));
        assert!(models.begin(&model).is_none(), "already downloading");
    }

    #[test]
    fn progress_from_a_job_the_record_no_longer_holds_changes_nothing() {
        let folder = Folder::new("fence");
        let mut models = over(&folder);
        let model = model();
        let (_, first, _) = models.begin(&model).unwrap_or_else(|| panic!("no start"));
        assert!(models.progress(&model.slug, first, 10, 100));
        assert!(models.ended(&model.slug, first, Ok(Outcome::Cancelled)));
        let (_, second, _) = models
            .begin(&model)
            .unwrap_or_else(|| panic!("no second start"));
        assert_ne!(first, second);
        assert!(
            !models.progress(&model.slug, first, 99, 100),
            "a stale report"
        );
        assert!(!models.ended(&model.slug, first, Err("stale".into())));
        assert_eq!(models.downloads[&model.slug].held, 0);
        assert!(models.failures.is_empty());
    }

    // Cancel keeping the partial file is the domain crate's job and is checked against the real
    // app; this covers the record: the flag, and the row staying until the job really ends.
    #[test]
    fn cancel_sets_the_flag_the_job_checks_and_keeps_the_record_until_the_job_ends() {
        let folder = Folder::new("cancel");
        let mut models = over(&folder);
        let model = model();
        let (_, attempt, cancel) = models.begin(&model).unwrap_or_else(|| panic!("no start"));

        models.cancel(&model.slug);
        assert!(cancel.load(Ordering::Relaxed));
        assert!(
            models.downloads.contains_key(&model.slug),
            "the job is still running"
        );
        assert!(
            models.begin(&model).is_none(),
            "no second job on the partial file"
        );
        assert!(models.ended(&model.slug, attempt, Ok(Outcome::Cancelled)));
        assert!(models.downloads.is_empty());
        assert!(models.failures.is_empty(), "a cancel is not a failure");
        assert!(models.begin(&model).is_some(), "the next Download starts");
    }

    #[test]
    fn a_failed_download_says_why_until_it_is_tried_again() {
        let folder = Folder::new("failed");
        let mut models = over(&folder);
        let model = model();
        let (_, attempt, _) = models.begin(&model).unwrap_or_else(|| panic!("no start"));
        assert!(models.ended(
            &model.slug,
            attempt,
            Err("Couldn't reach Hugging Face.".into())
        ));
        assert_eq!(models.failures[&model.slug], "Couldn't reach Hugging Face.");
        assert!(models.downloads.is_empty());
    }
}
