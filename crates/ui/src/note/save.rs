//! Saving the shown Note: the title on Enter or blur, the Memo once typing pauses or on blur,
//! and again what failed to save, which closing the window asks about first.

use crate::crumble::Crumble;
use chrono::{DateTime, Utc};
use crumble_notes::{Note, NoteId};
use rune::{Tx, WakeKey};
use std::time::Duration;

/// How long typing pauses before the Memo is saved.
const MEMO_SAVE_DELAY: Duration = Duration::from_millis(500);
/// The wake that saves the Memo; each keystroke arms it again.
const MEMO_WAKE: WakeKey = WakeKey::new(0x6e6f_7465_6d65_6d6f);

impl Crumble {
    /// The Memo changed: it is saved once typing has paused for 500 ms.
    pub(crate) fn memo_changed(&mut self, tx: &mut Tx) {
        let due = tx.clock() + MEMO_SAVE_DELAY.as_secs_f64();
        self.note.memo_due = Some(due);
        tx.wake_at_key(MEMO_WAKE, due);
    }

    /// Saves the Memo when its pause is over. True when something drawn changed.
    pub(super) fn save_memo_when_due(&mut self, clock: f64, now: DateTime<Utc>) -> bool {
        if self.note.memo_due.is_none_or(|due| clock < due) {
            return false;
        }
        let before = self.note.save_failed;
        self.save_memo(now);
        before != self.note.save_failed
    }

    /// Saves the shown Note's title and Memo where they changed, and tries again the ones that
    /// failed to save.
    pub(crate) fn save_note(&mut self, now: DateTime<Utc>) {
        self.save_title(now);
        self.save_memo(now);
        self.retry_unsaved(now);
    }

    /// Writes again the titles and Memos that failed to save, and says "Couldn't save" while
    /// any still fails.
    pub(super) fn retry_unsaved(&mut self, now: DateTime<Utc>) {
        let note = &mut self.note;
        let notes = &mut self.notes;
        let mut saved_titles = Vec::new();
        note.unsaved_titles.retain(|id, title| {
            let failed = notes.set_title(id, title.as_deref(), now).is_err();
            if !failed {
                saved_titles.push((id.clone(), title.clone()));
            }
            failed
        });
        let mut saved_memos = Vec::new();
        note.unsaved_memos.retain(|id, memo| {
            let failed = notes.set_memo(id, memo, now).is_err();
            if !failed {
                saved_memos.push((id.clone(), memo.clone()));
            }
            failed
        });
        let mut saved_recordings = Vec::new();
        note.unsaved_recordings.retain(|id, recording| {
            let failed = recording
                .duration
                .is_some_and(|duration| notes.finish_recording(id, duration, now).is_err());
            if !failed {
                saved_recordings.push(id.clone());
            }
            failed
        });
        note.save_failed = note.has_unsaved() || !note.unsaved_recordings.is_empty();
        // A rebuilt Agenda listed a Quick note as stored before, so it takes the saved edits.
        for (id, title) in saved_titles {
            self.update_quick_note(&id, |note| note.title = title);
        }
        for (id, memo) in saved_memos {
            self.update_quick_note(&id, |note| note.memo = memo);
        }
        for id in saved_recordings {
            self.transcribe_stopped(&id, false);
        }
    }

    /// Keeps every in-memory copy of the Note `id` in step: the shown one and the Agenda's listed
    /// one, which a Quick note's row moves by.
    pub(crate) fn note_changed(&mut self, id: &NoteId, change: impl Fn(&mut Note)) {
        if let Some(note) = self.note.note.as_mut().filter(|note| &note.id == id) {
            change(note);
            let note = note.clone();
            self.agenda.note_changed(&note);
        } else {
            self.update_quick_note(id, change);
        }
    }

    /// Changes the Agenda's listed copy of the Quick note `id`, if it is listed.
    fn update_quick_note(&mut self, id: &NoteId, change: impl FnOnce(&mut Note)) {
        if let Some(mut note) = self.agenda.quick_note(id).cloned() {
            change(&mut note);
            self.agenda.note_changed(&note);
        }
    }

    /// Writes the Memo field to the shown Note if it changed, then tries again what failed to
    /// save; a failure keeps the text and says so under the card.
    pub(crate) fn save_memo(&mut self, now: DateTime<Utc>) {
        let page = &mut self.note;
        // A Memo kept after a failed save is written again, even unchanged since.
        let kept = page
            .note
            .as_ref()
            .is_some_and(|note| page.unsaved_memos.contains_key(&note.id));
        if page.memo_due.is_none() && !kept {
            return;
        }
        page.memo_due = None;
        let memo = page.memo.text.clone();
        let Some(note) = &mut page.note else {
            return;
        };
        note.memo.clone_from(&memo);
        let note = note.clone();
        if let Err(error) = self.notes.set_memo(&note.id, &memo, now) {
            eprintln!("Could not save the Memo: {error}");
            self.note.unsaved_memos.insert(note.id.clone(), memo);
        } else {
            self.note.unsaved_memos.remove(&note.id);
        }
        self.agenda.note_changed(&note);
        self.retry_unsaved(now);
    }

    /// Writes the title field to the shown Note if it changed, then tries again what failed to
    /// save; an empty title is none, and a failure keeps the title as the Memo's does.
    pub(crate) fn save_title(&mut self, now: DateTime<Utc>) {
        let page = &mut self.note;
        let typed = page.title.text.trim().to_owned();
        let title = (!typed.is_empty()).then_some(typed);
        let Some(note) = &mut page.note else {
            return;
        };
        // A title kept after a failed save is written again, even unchanged since.
        if note.title == title && !page.unsaved_titles.contains_key(&note.id) {
            return;
        }
        note.title.clone_from(&title);
        let note = note.clone();
        if let Err(error) = self.notes.set_title(&note.id, title.as_deref(), now) {
            eprintln!("Could not save the title: {error}");
            self.note.unsaved_titles.insert(note.id.clone(), title);
        } else {
            self.note.unsaved_titles.remove(&note.id);
        }
        self.agenda.note_changed(&note);
        self.retry_unsaved(now);
    }
}
