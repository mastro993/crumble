//! The Note detail view's state: the Note of the selected Agenda row or Event, and its title and
//! Memo fields. Edits are written through `Notes`: the title on Enter or blur, the Memo once
//! typing pauses, on blur, before another Note shows, and when the window closes or the app
//! quits. Which Note shows, and making and deleting one, are in `show`; saving it in `save`;
//! the view in `view`, with the Note actions in `actions`.

pub(crate) mod actions;
mod player;
mod save;
mod show;
mod subject;
mod tabs;
#[cfg(test)]
mod tests;
pub(crate) mod view;

pub(crate) use actions::{header_button, overlays};
pub(crate) use player::Playback;
pub(crate) use subject::Subject;
pub(crate) use view::content;

use crate::crumble::Crumble;
use crumble_notes::{Note, NoteId, RecordingInfo, TranscriptSegment};
use rune::TextEdit;
use std::collections::HashMap;
pub(crate) use tabs::NoteTab;

/// What the Note detail view keeps: the Note shown, its title and Memo fields, and the edits
/// that are waiting to be written or failed to be.
#[derive(Default)]
pub(crate) struct NotePage {
    /// What the Note below was read for.
    subject: Option<Subject>,
    /// The subject's Note, with the edits made since; `None` for an Event with no Note.
    note: Option<Note>,
    title: TextEdit,
    memo: TextEdit,
    /// The logical clock's second at which the Memo is saved: set by each keystroke, so typing
    /// that goes on keeps pushing it back. `None` while the Memo is as last saved.
    memo_due: Option<f64>,
    /// Titles and Memos whose save failed, shown again instead of the stored ones so no text is
    /// lost; each later save tries them again.
    unsaved_titles: HashMap<NoteId, Option<String>>,
    unsaved_memos: HashMap<NoteId, String>,
    /// Finished Recordings whose length failed to save, shown as finished and written again with
    /// every later save. A restart's crash recovery reads the length from the files too.
    unsaved_recordings: HashMap<NoteId, RecordingInfo>,
    /// Whether the last save failed.
    save_failed: bool,
    /// The shown Note's finished Recording, ready to play.
    pub(crate) playback: Option<Playback>,
    /// The shown Note's Transcript, in time order; empty while it has none.
    pub(crate) transcript: Vec<TranscriptSegment>,
    /// The Note actions submenu that is open.
    submenu: Option<actions::Submenu>,
    /// The tab the user picked, kept across Notes; `None` shows the first.
    pub(crate) tab: Option<NoteTab>,
    /// The minute a read of this Event's Note failed in, so it is tried again in a later one;
    /// another row is not held back by it.
    read_failed: Option<(i64, Subject)>,
}

impl NotePage {
    /// The shown Note's id.
    pub(crate) fn shown(&self) -> Option<&NoteId> {
        self.note.as_ref().map(|note| &note.id)
    }

    /// The shown Note.
    pub(crate) fn shown_note(&self) -> Option<&Note> {
        self.note.as_ref()
    }

    /// Whose Note shows: the selected Agenda row's.
    pub(crate) fn subject(&self) -> Option<&Subject> {
        self.subject.as_ref()
    }

    /// Keeps the finished Recording `info` of the Note `id`, whose length failed to save, shown
    /// and written again with every later save.
    pub(crate) fn keep_unsaved_recording(&mut self, id: &NoteId, info: RecordingInfo) {
        self.unsaved_recordings.insert(id.clone(), info);
        self.save_failed = true;
    }

    /// Whether the Note `id`'s Recording length is still to be saved.
    pub(crate) fn has_unsaved_recording(&self, id: &NoteId) -> bool {
        self.unsaved_recordings.contains_key(id)
    }

    /// Drops what is kept of the Note `id`'s Recording length, as when the Recording goes.
    pub(crate) fn forget_unsaved_recording(&mut self, id: &NoteId) {
        self.unsaved_recordings.remove(id);
    }

    /// Whether the Note actions apply: a Note shows.
    pub(crate) fn has_note(&self) -> bool {
        self.note.is_some()
    }

    /// Whether a title or Memo still fails to save, which closing the window asks about.
    pub(crate) fn has_unsaved(&self) -> bool {
        !self.unsaved_titles.is_empty() || !self.unsaved_memos.is_empty()
    }
}

impl Crumble {
    /// The shown Note's tabs, and the one that shows: the Summary once the Note has one or its
    /// job waits, runs or failed or its Transcript has speech, the Transcript once the Note has
    /// one or its job waits, runs or failed or a finished Recording's length is stored.
    fn note_tabs(&self) -> (Vec<NoteTab>, NoteTab) {
        let (summary, transcript) = match self.note.shown_note() {
            Some(note) => (
                note.summary.is_some() || self.summarization.involves(&note.id) || self.spoken(),
                note.transcript.is_some()
                    || self.transcription.involves(&note.id)
                    || (note.recording.is_some_and(|info| info.duration.is_some())
                        && !self.note.has_unsaved_recording(&note.id)),
            ),
            None => (false, false),
        };
        let tabs = tabs::tabs(summary, transcript);
        let shown = tabs::shown(self.note.tab, &tabs);
        (tabs, shown)
    }
}
