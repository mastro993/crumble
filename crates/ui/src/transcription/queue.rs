//! Feeding and running the Transcript queue: Stop, Transcribe with…, Transcribe all and Try
//! again queue a Note with a Provider; one job runs at a time, first come first, and reports
//! each stage through the app handle. A job's answer changes nothing unless its record still
//! holds its attempt, and a cancelled job's result is dropped.

use super::job::Made;
use super::{Failure, Running, Stage};
use crate::crumble::Crumble;
use chrono::{DateTime, Utc};
use crumble_notes::{NoteId, Track, TranscriptSegment};
use crumble_remote::{Job, Provider};
use crumble_transcribe::{Segment, Transcriber};
use rune::machine::Attempt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

impl Crumble {
    /// Hands the Note `id`'s stored Recording to be transcribed, if Stop ended it: right after
    /// Stop, and once a length that failed to save is stored. Any other way a Recording stops
    /// leaves it for the user to ask for (ADR 0010). `can_ask` is true only for Stop itself: a
    /// save that lands later asks nobody, so its Note waits for the user to ask.
    pub(crate) fn transcribe_stopped(&mut self, id: &NoteId, can_ask: bool) {
        // The Recording is stored now, whether or not a job takes it.
        self.transcription.untranscribed = None;
        if self.transcription.after_save.remove(id) {
            self.transcribe(id.clone(), None, can_ask);
        }
    }

    /// Transcribes the Note `id` with `provider`, else the Transcription Model picked in
    /// Settings. A remote Model the user has not agreed to send audio to asks first when
    /// `can_ask` and no other question is open; otherwise the Note waits for the user to ask.
    pub(crate) fn transcribe(&mut self, id: NoteId, provider: Option<Provider>, can_ask: bool) {
        // A Transcript needs the Recording's length stored; it is transcribed once that saves.
        if self.note.has_unsaved_recording(&id) {
            return;
        }
        let provider = provider.unwrap_or_else(|| self.transcription_provider());
        if !self.ready_for(provider, Job::Transcription) {
            // Its Transcript tab points to Settings instead.
            self.transcription.failed.remove(&id);
            return;
        }
        match self.consent_for(provider) {
            None => self.queue_transcription(id, provider),
            Some(consent) if can_ask && self.shell.dialog.is_none() => {
                self.ask_consent(vec![id], consent);
            }
            Some(_) => {}
        }
    }

    /// Queues the Note `id` to be transcribed by `provider`, unless it already waits or runs.
    pub(crate) fn queue_transcription(&mut self, id: NoteId, provider: Provider) {
        if self.transcription.enqueue(id, provider) {
            self.next_transcription();
        }
    }

    /// Forgets the Note `id`'s Transcript work, as when its Recording is deleted: a job running
    /// for it finishes unseen and its result is dropped.
    pub(crate) fn cancel_transcription(&mut self, id: &NoteId) {
        self.transcription.cancel(id);
    }

    /// Starts the first queued job that can run, unless one runs or there is no app handle for
    /// it to report through, as in a headless snapshot.
    pub(super) fn next_transcription(&mut self) {
        if self.transcription.running.is_some() || self.app.is_none() {
            return;
        }
        while let Some((id, provider)) = self.transcription.queue.pop_front() {
            // Checked again on the job's turn: a Model or address changed while the Note waited
            // must not get audio the user did not agree to send.
            if self.consent_for(provider).is_some() {
                continue;
            }
            let cancel = Arc::new(AtomicBool::new(false));
            match self.transcriber(provider, &cancel) {
                Ok(transcriber) => {
                    if self.start_transcription(id.clone(), transcriber, cancel) {
                        return;
                    }
                    let message = Some("Couldn't start the Transcript.".to_owned());
                    self.transcription
                        .failed
                        .insert(id, Failure::Transcribe { message, provider });
                }
                Err(message) => {
                    let failure = Failure::Transcribe {
                        message: Some(message),
                        provider,
                    };
                    self.transcription.failed.insert(id, failure);
                }
            }
        }
    }

    /// Runs the job for the Note `id` on the task pool. False when no thread could be started.
    fn start_transcription(
        &mut self,
        id: NoteId,
        transcriber: Box<dyn Transcriber + Send>,
        cancel: Arc<AtomicBool>,
    ) -> bool {
        let Some(app) = self.app.clone() else {
            return false;
        };
        let attempt = self.transcription.seq.next();
        let dir = self.notes.recording_dir(&id);
        let locale = self.transcription_locale();
        let engines = self.engines.clone();
        self.transcription.running = Some(Running {
            note: id.clone(),
            attempt,
            stage: Stage::Starting,
            cancel,
        });
        let spawned = rune::task::spawn("transcribe", move || {
            let (provider, model) = (transcriber.provider(), transcriber.model().to_owned());
            let reporter = app.clone();
            let note = id.clone();
            let mut shown = None;
            let mut stage = move |next: Stage| {
                // One update per whole percent, not per callback.
                let key = (std::mem::discriminant(&next), next.percent());
                if shown.replace(key) == Some(key) {
                    return;
                }
                let note = note.clone();
                reporter.update_if(move |s: &mut Crumble, _| {
                    s.transcription_stage(&note, attempt, next)
                });
            };
            // A panic still ends the job, so the queue never sticks.
            let made = catch_unwind(AssertUnwindSafe(|| {
                engines.transcribe(transcriber.as_ref(), &dir, &locale, &mut stage)
            }))
            .unwrap_or_else(|_| Made {
                provider,
                model,
                locale: locale.clone(),
                result: Err(Failure::Transcribe {
                    message: None,
                    provider,
                }),
            });
            app.update_if(move |s: &mut Crumble, tx| {
                s.transcription_done(&id, attempt, made, tx.wall_time().into())
            });
        });
        if spawned.is_err() {
            self.transcription.running = None;
        }
        spawned.is_ok()
    }

    /// A job's report of its stage. True when what shows changed.
    pub(crate) fn transcription_stage(
        &mut self,
        note: &NoteId,
        attempt: Attempt,
        stage: Stage,
    ) -> bool {
        let shown = self.note.shown() == Some(note);
        let Some(job) = (self.transcription.running.as_mut())
            .filter(|job| &job.note == note && job.attempt == attempt && !job.cancelled())
        else {
            return false;
        };
        let changed = job.stage != stage;
        job.stage = stage;
        changed && shown
    }

    /// A job's end. A result whose job the record no longer holds changes nothing; one whose Note
    /// no longer wants it frees the slot and is dropped. True when something drawn changed.
    pub(crate) fn transcription_done(
        &mut self,
        note: &NoteId,
        attempt: Attempt,
        made: Made,
        now: DateTime<Utc>,
    ) -> bool {
        if !self.transcription.is_running(note, attempt) {
            return false;
        }
        let Some(job) = self.transcription.running.take() else {
            return false;
        };
        let Made {
            provider,
            model,
            locale,
            result,
        } = made;
        if !job.cancelled() {
            match result {
                Ok(segments) => {
                    self.store_transcript(note, (provider, &model, &locale), &segments, now);
                }
                Err(failure) => {
                    self.transcription.failed.insert(note.clone(), failure);
                }
            }
        }
        self.transcription.untranscribed = None;
        self.next_transcription();
        true
    }

    /// Keeps `segments` as the Note `id`'s Transcript, made by the Provider, Model and locale in
    /// `made`, shows it if the Note shows, and queues its Summary in place of the one the old
    /// Transcript had.
    fn store_transcript(
        &mut self,
        id: &NoteId,
        made: (Provider, &str, &str),
        segments: &[Segment],
        now: DateTime<Utc>,
    ) {
        let (provider, model, locale) = made;
        let segments: Vec<TranscriptSegment> = segments
            .iter()
            .map(|segment| TranscriptSegment {
                track: match segment.track {
                    crumble_transcribe::Track::Mic => Track::Mic,
                    crumble_transcribe::Track::System => Track::System,
                },
                start: segment.start,
                end: segment.end,
                text: segment.text.clone(),
            })
            .collect();
        match self
            .notes
            .set_transcript(id, provider.id(), model, locale, &segments, now)
        {
            Ok(info) => {
                self.note_changed(id, |note| {
                    note.transcript = Some(info.clone());
                    note.summary = None;
                });
                if self.note.shown() == Some(id) {
                    self.note.transcript = segments;
                }
                self.cancel_summary(id);
                self.summarize(id.clone(), None);
            }
            Err(error) => {
                eprintln!("Could not keep the Transcript: {error:#}");
                let failure = Failure::Save { provider };
                self.transcription.failed.insert(id.clone(), failure);
            }
        }
    }

    /// Reads the shown Note's Transcript into the page.
    pub(crate) fn show_transcript(&mut self) {
        let Some(note) = self
            .note
            .shown_note()
            .filter(|note| note.transcript.is_some())
        else {
            self.note.transcript = Vec::new();
            return;
        };
        let id = note.id.clone();
        self.note.transcript = self.notes.transcript(&id).unwrap_or_else(|error| {
            eprintln!("Could not read the Transcript: {error:#}");
            Vec::new()
        });
    }

    /// Forgets what `provider` failed at, as its key, address or Model changed: its failed
    /// Summaries for `Some(Job::Summary)`, its failed Transcripts for
    /// `Some(Job::Transcription)`, both for `None`, so those Notes can be tried again. Settings
    /// calls it; so do the tests, until the lane merge puts Settings on this branch.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn forget_failures(&mut self, provider: Provider, job: Option<Job>) {
        if matches!(job, None | Some(Job::Transcription)) {
            self.transcription.forget_failures(provider);
        }
        if matches!(job, None | Some(Job::Summary)) {
            self.summarization.forget_failures(provider);
        }
    }

    /// How many finished Recordings have no Transcript and aren't waiting for one, as last
    /// read.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn untranscribed_count(&self) -> usize {
        self.transcription
            .untranscribed
            .as_ref()
            .map_or(0, |ids| ids.len())
    }

    /// Queues every finished Recording without a Transcript for the Transcription Model picked
    /// in Settings, asking once first when it is remote and the user has not agreed to send it
    /// audio. Settings' Transcribe all calls it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn transcribe_untranscribed(&mut self) {
        let provider = self.transcription_provider();
        if !self.ready_for(provider, Job::Transcription) {
            return;
        }
        let ids = self.read_untranscribed();
        match self.consent_for(provider) {
            None => {
                for id in ids {
                    self.queue_transcription(id, provider);
                }
            }
            Some(consent) if !ids.is_empty() && self.shell.dialog.is_none() => {
                self.ask_consent(ids, consent);
            }
            Some(_) => {}
        }
    }

    /// Reads which finished Recordings have no Transcript and wait for no job.
    fn read_untranscribed(&mut self) -> Vec<NoteId> {
        match self.notes.untranscribed() {
            Ok(ids) => ids
                .into_iter()
                .filter(|id| !self.transcription.busy(id) && !self.note.has_unsaved_recording(id))
                .collect(),
            Err(error) => {
                eprintln!("Could not find the Recordings to transcribe: {error:#}");
                Vec::new()
            }
        }
    }

    /// Reads the untranscribed Recordings again when something may have changed them. True when
    /// their number changed.
    pub(crate) fn poll_transcription(&mut self) -> bool {
        if self.transcription.untranscribed.is_some() {
            return false;
        }
        let before = self.untranscribed_count();
        let ids = self.read_untranscribed();
        let changed = ids.len() != before;
        self.transcription.untranscribed = Some(ids);
        changed
    }
}
