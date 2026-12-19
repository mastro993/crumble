//! Stopping a Recording, which Stop, quitting, closing the window and deleting its Note all do,
//! and deleting a finished one.

use super::clock::elapsed;
use crate::crumble::Crumble;
use chrono::{DateTime, Utc};
use crumble_notes::{NoteId, RecordingInfo};
use rune::Tx;
use std::time::{Duration, SystemTime};

impl Crumble {
    /// Stop: ends the Recording and hands it on to be transcribed. A length that fails to save
    /// is transcribed once it is stored, as no other way of stopping is.
    pub(crate) fn stop(&mut self, tx: &mut Tx) {
        let Some(ended) = (self.recording.active.as_ref()).map(|active| active.target.note.clone())
        else {
            return;
        };
        self.transcription.expect_after_stop(&ended);
        match self.stop_recording(tx.wall_time()) {
            Some(id) => self.transcribe_stopped(&id, true),
            // Not kept at all: nothing to transcribe later either.
            None if !self.note.has_unsaved_recording(&ended) => {
                self.transcription.cancel(&ended);
            }
            None => {}
        }
    }

    /// Stops the Recording and keeps it as [`Notes::finish_recording`] does; on quit, window
    /// close and Note deletion too. A stop that fails keeps what the files hold. One whose
    /// files cannot be read stays unfinished, for the next launch to read again. Returns the
    /// Note when its finished Recording is stored, so Stop can transcribe it.
    ///
    /// [`Notes::finish_recording`]: crumble_notes::Notes::finish_recording
    pub(crate) fn stop_recording(&mut self, now: SystemTime) -> Option<NoteId> {
        let active = self.recording.active.take()?;
        let id = active.target.note;
        let dir = self.notes.recording_dir(&id);
        let stopped = match active.recorder {
            Some(recorder) => recorder.stop(),
            // No devices: the Recording ran as long as the clock says.
            None => Ok(elapsed(active.started_at, now)),
        };
        let clean = stopped.is_ok();
        let length = stopped.or_else(|error| {
            eprintln!("The Recording did not stop cleanly: {error:#}");
            self.recording.audio.recorded_length(&dir)
        });
        let stored = self.recording_stopped(&id, active.started_at, clean, length, now.into());
        // Another Note's player stays as it is.
        if self.note.shown() == Some(&id) {
            self.show_player();
        }
        stored.then_some(id)
    }

    /// Keeps the stopped Recording of the Note `id`: its `length`, which `clean` says whether
    /// the Recorder ended well, as [`Notes::finish_recording`] stores it. A length that fails to
    /// save is handled as a failed Memo save: the Recording shows as finished, "Couldn't save"
    /// shows, and the length is written again with every later save. True when it is stored.
    ///
    /// [`Notes::finish_recording`]: crumble_notes::Notes::finish_recording
    pub(super) fn recording_stopped(
        &mut self,
        id: &NoteId,
        started_at: DateTime<Utc>,
        clean: bool,
        length: anyhow::Result<Duration>,
        now: DateTime<Utc>,
    ) -> bool {
        let finished = length.and_then(|duration| {
            match self.notes.finish_recording(id, duration, now) {
                // The files are complete, so the Recording shows as finished; its length is
                // kept in memory and written again with every later save, as a failed Memo is.
                Err(error) if !duration.is_zero() => {
                    eprintln!("Could not save the Recording's length: {error:#}");
                    let info = RecordingInfo {
                        started_at,
                        duration: Some(duration),
                    };
                    self.note.keep_unsaved_recording(id, info);
                    Ok(Some(info))
                }
                finished => finished,
            }
        });
        let stored = finished
            .as_ref()
            .ok()
            .is_some_and(|info| info.is_some() && !self.note.has_unsaved_recording(id));
        match finished {
            Ok(info) => {
                self.recording_changed(id, info);
                if clean {
                    self.recording.failed.take_if(|failed| failed == id);
                } else {
                    // What was kept stays, but part of it may be missing.
                    self.recording_failed(id, "it did not stop cleanly");
                }
            }
            Err(error) => self.recording_failed(id, &format!("{error:#}")),
        }
        stored
    }

    /// Keeps every in-memory copy of the Note `id` in step with its Recording.
    pub(crate) fn recording_changed(&mut self, id: &NoteId, info: Option<RecordingInfo>) {
        self.note_changed(id, |note| note.recording = info);
    }

    /// Deletes the audio of the Note `id`'s finished Recording, and the Transcript and Summary
    /// made from it. Refused while it records; a failure says "Couldn't record" under the Note.
    pub(crate) fn delete_recording(&mut self, id: &NoteId, tx: &mut Tx) {
        if self.recording.is_recording(id) {
            return;
        }
        // Closes the files before they go.
        self.close_player(id);
        self.cancel_transcription(id);
        match self.notes.delete_recording(id, tx.wall_time().into()) {
            Ok(()) => {
                // Only now the Summary job goes, as a Recording that stays keeps its Summary work.
                self.cancel_summary(id);
                self.note.forget_unsaved_recording(id);
                if self.note.shown() == Some(id) {
                    self.note.transcript = Vec::new();
                }
                self.note_changed(id, |note| {
                    note.recording = None;
                    note.transcript = None;
                    note.summary = None;
                });
                self.recording.failed.take_if(|failed| failed == id);
            }
            Err(error) => {
                // The Recording stays, so its Player does.
                self.show_player();
                self.recording_failed(id, &format!("{error:#}"));
            }
        }
    }
}
