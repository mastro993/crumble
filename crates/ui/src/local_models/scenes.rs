//! The states `--scene` and the `screens` test open the Local Models section in, on top of the
//! fixture's: what each kind of row looks like.

use super::Download;
use crate::crumble::Crumble;
use crate::route::Route;
use crate::settings::SettingsSection;
use crate::shell::OpenDialog;
use crumble_local_models::find;

/// The Model in use, which the fixture downloaded.
pub(crate) const IN_USE: &str = "whisper-medium";
/// A Model that is downloading, a third of the way.
pub(crate) const DOWNLOADING: &str = "nemotron-3.5-asr-streaming-0.6b";
/// A Model whose last download failed.
pub(crate) const FAILED: &str = "cohere-transcribe-03-2026";

/// The section with a Model in use, a download in progress and a failed one.
pub(crate) fn in_progress(s: &mut Crumble) {
    s.shell.navigate(Route::Settings);
    s.settings.section = SettingsSection::LocalModels;
    s.use_local_model(IN_USE);
    if let Some(model) = find(DOWNLOADING) {
        let total = model.file.size;
        s.local_models
            .downloads
            .insert(DOWNLOADING.to_owned(), Download::at(total / 3, total));
    }
    s.local_models.failures.insert(
        FAILED.to_owned(),
        "Couldn't reach Hugging Face. Check the connection and try again.".to_owned(),
    );
}

/// The alert asking before the Model in use is deleted.
pub(crate) fn deleting(s: &mut Crumble) {
    in_progress(s);
    s.shell.dialog = Some(OpenDialog::DeleteLocalModel(IN_USE.to_owned()));
}
