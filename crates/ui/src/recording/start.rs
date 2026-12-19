//! Starting a Recording: Record, the microphone question that may come first, and the Record
//! of the empty state and of a Suggestion.

use super::{Active, Target};
use crate::agenda::Selected;
use crate::crumble::Crumble;
use crate::note::Subject;
use crate::route::Route;
use chrono::{DateTime, Utc};
use crumble_audio::{Access, Recorder};
use crumble_notes::{NoteId, RecordingInfo};
use rune::Tx;

impl Crumble {
    /// Records the shown Note, asking for the microphone first if macOS has not yet. A denied
    /// microphone still records the Mac's sound; its silence brings up the line under the card.
    pub(crate) fn record(&mut self, tx: &mut Tx) {
        let Some(target) = self.record_target() else {
            return;
        };
        let audio = self.recording.audio;
        // With nothing to hear the answer through, there is nothing to wait for.
        let app = match (audio.mic_access(), self.app.clone()) {
            (Access::NotDetermined, Some(app)) => app,
            _ => return self.begin_recording(target, tx),
        };
        self.recording.asking = Some(target);
        audio.request_mic(move |_| app.update(|s, tx| s.mic_answered(tx)));
    }

    /// The shown Note's Record target, unless a Recording runs, one waits for the microphone,
    /// or the Note has one: a Note has at most one Recording.
    fn record_target(&self) -> Option<Target> {
        let (note, subject) = (self.note.shown_note()?, self.note.subject()?);
        if self.recording.active.is_some()
            || self.recording.asking.is_some()
            || note.recording.is_some()
        {
            return None;
        }
        let name = match &note.title {
            Some(title) if !title.trim().is_empty() => title.clone(),
            _ => subject.placeholder(),
        };
        Some(Target {
            note: note.id.clone(),
            name,
            subject: subject.clone(),
        })
    }

    /// Records the shown Note as if it began at `started`, on no devices: how a scene opens on a
    /// Recording, which cannot start on the Mac.
    pub(crate) fn record_since(&mut self, started: DateTime<Utc>) {
        let Some(target) = self.record_target() else {
            return;
        };
        match self.notes.set_recording_started(&target.note, started) {
            Ok(info) => self.recording_started(target, info, Ok(None), started),
            Err(error) => self.recording_failed(&target.note, &format!("{error:#}")),
        }
    }

    /// The microphone question was answered, whatever the answer: the Recording starts.
    fn mic_answered(&mut self, tx: &mut Tx) {
        if let Some(target) = self.recording.asking.take() {
            self.begin_recording(target, tx);
        }
    }

    fn begin_recording(&mut self, target: Target, tx: &mut Tx) {
        if self.recording.active.is_some() {
            return;
        }
        let now: DateTime<Utc> = tx.wall_time().into();
        let id = target.note.clone();
        let info = match self.notes.set_recording_started(&id, now) {
            Ok(info) => info,
            Err(error) => return self.recording_failed(&id, &format!("{error:#}")),
        };
        let recorder = self.recording.audio.start(&self.notes.recording_dir(&id));
        self.recording_started(target, info, recorder, now);
        self.arm_recording_tick(tx);
    }

    /// The Recording `target` began as `info` and `recorder` says: it runs, or, when no track
    /// starts, is forgotten and the Note says "Couldn't record".
    pub(super) fn recording_started(
        &mut self,
        target: Target,
        info: RecordingInfo,
        recorder: anyhow::Result<Option<Recorder>>,
        now: DateTime<Utc>,
    ) {
        let id = target.note.clone();
        let recorder = match recorder {
            Ok(recorder) => recorder,
            Err(error) => {
                if let Err(error) = self.notes.delete_recording(&id, now) {
                    eprintln!("Could not forget the Recording that did not start: {error:#}");
                }
                return self.recording_failed(&id, &format!("{error:#}"));
            }
        };
        self.recording.active = Some(Active {
            target,
            started_at: info.started_at,
            recorder,
            mic_silent: false,
            system_silent: false,
        });
        self.recording.failed.take_if(|failed| *failed == id);
        self.recording_changed(&id, Some(info));
    }

    pub(super) fn recording_failed(&mut self, id: &NoteId, error: &str) {
        eprintln!("Could not record: {error}");
        self.recording.failed = Some(id.clone());
    }

    /// Makes the shown Event's Note, or takes the one it has, and records it unless a Recording
    /// runs or the Note has one: the empty state's Record, and a Suggestion's.
    pub(crate) fn record_new_note(&mut self, tx: &mut Tx) {
        if self.recording.active.is_some() || self.recording.asking.is_some() {
            return;
        }
        self.new_note(false, tx.wall_time().into(), tx);
        self.record(tx);
    }

    /// Goes to the page of the Note being recorded and shows it.
    pub(crate) fn open_recording(&mut self) {
        let Some(active) = &self.recording.active else {
            return;
        };
        match active.target.subject.clone() {
            Subject::QuickNote(note) => {
                self.agenda.selected = Some(Selected::QuickNote(note));
                self.shell.navigate(Route::Agenda);
            }
            Subject::Event(event) => self.open_event(event),
        }
    }
}
