//! Which Note the detail view shows: the selected Agenda row's, read from `Notes`, and making and
//! deleting one.

use super::subject::Subject;
use crate::agenda::Selected;
use crate::crumble::Crumble;
use crate::route::Route;
use chrono::{DateTime, Utc};
use crumble_notes::{Note, NoteId};
use rune::Tx;

impl Crumble {
    /// What the page shows the Note of: the selected Agenda row.
    fn note_subject(&self) -> Option<Subject> {
        if self.shell.route != Route::Agenda {
            return None;
        }
        match self.agenda.selected.as_ref()? {
            // A Quick note that is not listed has no Note to show.
            Selected::QuickNote(id) if self.agenda.quick_note(id).is_none() => None,
            selected => Some(Subject::of(selected)),
        }
    }

    /// Keeps the Note detail current: on the selected row, and saved once typing has paused.
    /// True when something drawn changed.
    pub(crate) fn poll_note(&mut self, clock: f64, now: DateTime<Utc>) -> bool {
        let saved = self.save_memo_when_due(clock, now);
        let shown = self.sync_note(now);
        saved || shown
    }

    /// Keeps the Note detail on the selected row: when the subject changed, saves the shown Note
    /// and reads the new subject's. `poll` runs it after every handler, so it reads nothing while
    /// the subject stays. True when what shows changed.
    pub(crate) fn sync_note(&mut self, now: DateTime<Utc>) -> bool {
        let subject = self.note_subject();
        match (&mut self.note.subject, &subject) {
            (Some(shown), Some(subject)) if shown.same(subject) => {
                // The same occurrence, maybe with new details, such as a new Event title.
                let renamed = shown.placeholder() != subject.placeholder();
                *shown = subject.clone();
                return renamed;
            }
            (None, None) => return false,
            _ => {}
        }
        // A failed read waits for a later minute, so it is not tried again on every frame.
        let minute = now.timestamp() / 60;
        if let (Some(subject), Some((failed_in, failed))) = (&subject, &self.note.read_failed)
            && *failed_in == minute
            && failed.same(subject)
        {
            return false;
        }
        self.save_note(now);
        self.note.subject = subject;
        let note = match &self.note.subject {
            None => None,
            Some(Subject::QuickNote(id)) => self.agenda.quick_note(id).cloned(),
            Some(Subject::Event(event)) => match self.notes.for_event(event) {
                Ok(note) => note,
                Err(error) => {
                    eprintln!("Could not read the Event's Note: {error}");
                    // Shows nothing rather than "No note yet", and reads again in a later minute.
                    self.note.read_failed = self.note.subject.take().map(|failed| (minute, failed));
                    self.show_note(None);
                    return true;
                }
            },
        };
        self.note.read_failed = None;
        self.show_note(note);
        true
    }

    /// Shows `note` and fills the fields with it, with a title or Memo that failed to save in
    /// place of the stored one.
    fn show_note(&mut self, mut note: Option<Note>) {
        let page = &mut self.note;
        if let Some(note) = &mut note {
            if let Some(title) = page.unsaved_titles.get(&note.id) {
                note.title.clone_from(title);
            }
            if let Some(memo) = page.unsaved_memos.get(&note.id) {
                note.memo.clone_from(memo);
            }
            // Finished, though its length is still to be saved.
            if let Some(recording) = page.unsaved_recordings.get(&note.id) {
                note.recording = Some(*recording);
            }
        }
        page.memo_due = None;
        // The fields keep their focus and history identity; only the text changes.
        let (title, memo) = note
            .as_ref()
            .map(|note| (note.title.clone().unwrap_or_default(), note.memo.clone()))
            .unwrap_or_default();
        page.title.replace_text(title);
        page.memo.replace_text(memo);
        page.note = note;
        self.show_transcript();
        self.show_player();
    }

    /// Makes a Quick note when `quick`, else the shown Event's Note, or a Quick note when no
    /// Event shows; shows it and focuses its Memo. An Event that has a Note keeps it.
    pub(crate) fn new_note(&mut self, quick: bool, now: DateTime<Utc>, tx: &mut Tx) {
        self.save_note(now);
        let event = match &self.note.subject {
            Some(Subject::Event(event)) if !quick => Some(event.clone()),
            _ => None,
        };
        let note = match self.notes.create(event.as_deref(), now) {
            Ok(note) => note,
            Err(error) => {
                eprintln!("Could not make a Note: {error}");
                // A toast, as no Note may show to say it under.
                self.shell
                    .show_toast("Couldn't make a note", tx.wall_time());
                return;
            }
        };
        if event.is_some() {
            self.agenda.notes_changed();
            self.show_note(Some(note));
        } else {
            self.agenda.select_new_quick_note(note);
            self.sync_note(now);
        }
        self.note.memo.focused = true;
    }

    /// Deletes the Note `id`, shown or not; its row leaves the Agenda, unless it is an Event's
    /// that is upcoming or In progress Today.
    pub(crate) fn delete_note(&mut self, id: &NoteId, tx: &mut Tx) {
        let now: DateTime<Utc> = tx.wall_time().into();
        let shown = self.note.shown() == Some(id);
        // The Recording goes with its Note: stop and keep it, so it stays whole if the delete
        // fails, and close its files before they go. It is not transcribed, as it is going.
        if self.recording.is_recording(id) {
            self.stop_recording(tx.wall_time());
        }
        self.close_player(id);
        self.cancel_transcription(id);
        if let Err(error) = self.notes.delete(id, now) {
            eprintln!("Could not delete the Note: {error}");
            // The Note stays, so does its Recording's Player.
            self.show_player();
            if shown {
                self.note.save_failed = true;
            } else {
                // A toast, as the Note is not shown to say it under.
                self.shell
                    .show_toast("Couldn't delete the note", tx.wall_time());
            }
            return;
        }
        // Only now the Summary job goes, as a Note that stays keeps its Summary work.
        self.cancel_summary(id);
        self.agenda.note_deleted(id);
        self.note.unsaved_titles.remove(id);
        self.note.unsaved_memos.remove(id);
        self.note.forget_unsaved_recording(id);
        // Clears "Couldn't save" from an earlier failed attempt.
        self.retry_unsaved(now);
        if shown {
            self.show_note(None);
        }
    }
}
