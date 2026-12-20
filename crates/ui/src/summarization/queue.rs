//! Feeding and running the Summary queue. Once a Transcript is stored its Note is queued; older
//! Transcripts are queued without being asked only for a Summary Model that runs on this Mac
//! (ADR 0007). One job runs at a time, first come first.

use super::{Failure, Running};
use crate::crumble::Crumble;
use crate::engines::Engines;
use chrono::{DateTime, Utc};
use crumble_notes::{NoteId, Track};
use crumble_remote::{Job, Provider, runs_locally};
use crumble_summarize::{Apple, Availability, Speaker, Summarizer, transcript_text};
use rune::machine::Attempt;
use std::panic::{AssertUnwindSafe, catch_unwind};

impl Engines {
    /// The Summary of `transcript` with `summarizer`, sending its progress to `progress`.
    /// Blocks, on a task thread. The error is for the user.
    fn summarize(
        &self,
        summarizer: &dyn Summarizer,
        transcript: &str,
        progress: &mut dyn FnMut(f32),
    ) -> Result<String, String> {
        match self {
            Engines::Mac => summarizer
                .summarize(transcript, progress)
                .map_err(|error| error.to_string()),
            Engines::Silent => Err("Fixtures make no Summaries.".to_owned()),
            #[cfg(test)]
            Engines::Scripted(script) => {
                if let Ok(mut ran) = script.summarized.lock() {
                    ran.push(crate::engines::script::Ran {
                        provider: summarizer.provider(),
                        model: summarizer.model().to_owned(),
                    });
                }
                progress(0.5);
                script.pass();
                script
                    .summaries
                    .lock()
                    .ok()
                    .and_then(|mut next| next.pop_front())
                    .unwrap_or_else(|| Ok("A summary.".to_owned()))
                    .map_err(|error| error.to_string())
            }
        }
    }
}

impl Crumble {
    /// The Summary Model's Provider picked in Settings, else Apple's when it can run.
    pub(crate) fn summary_provider(&self) -> Option<Provider> {
        self.store
            .summary_provider(self.settings.models.apple == Availability::Available)
            .and_then(Provider::from_id)
    }

    /// Whether the shown Note's Transcript has speech: at least one segment with text.
    pub(crate) fn spoken(&self) -> bool {
        self.note
            .transcript
            .iter()
            .any(|segment| !segment.text.trim().is_empty())
    }

    /// Queues the older Notes whose Transcript has no Summary, as when the app quit while
    /// summarizing or no Summary Model was picked yet, when the Summary Model keeps the text on
    /// the Mac. A remote one gets an older Transcript only when the user asks, from its Note's
    /// Summary tab. Run at launch, when a Summary Model is picked, when Apple's Model becomes
    /// able to run, and when a Provider's key is saved or removed, a check of it passes, or its
    /// Summary Model is picked.
    pub(crate) fn summarize_unsummarized(&mut self) {
        let Some(provider) = self.summary_provider().filter(|&provider| {
            runs_locally(provider, &self.provider_address(provider))
                && self.ready_for(provider, Job::Summary)
        }) else {
            return;
        };
        // Each keeps this Provider, so a remote one picked while they wait never gets them. A
        // Note that failed keeps its error and Try again rather than running again unasked.
        match self.notes.unsummarized() {
            Ok(ids) => {
                for id in ids {
                    if !self.summarization.failed.contains_key(&id) {
                        self.queue_summary(id, Some(provider), true);
                    }
                }
            }
            Err(error) => eprintln!("Could not find the Transcripts to summarize: {error:#}"),
        }
    }

    /// Queues the Note `id` to be summarized by `provider`, else by the Summary Model picked in
    /// Settings, unless it already waits or runs.
    pub(crate) fn summarize(&mut self, id: NoteId, provider: Option<Provider>) {
        self.queue_summary(id, provider, false);
    }

    pub(super) fn queue_summary(
        &mut self,
        note: NoteId,
        provider: Option<Provider>,
        backlog: bool,
    ) {
        if self.summarization.enqueue(note, provider, backlog) {
            self.next_summary();
        }
    }

    /// Forgets the Note `id`'s Summary work, as when its Transcript changes or goes.
    pub(crate) fn cancel_summary(&mut self, id: &NoteId) {
        self.summarization.cancel(id);
    }

    /// Starts the first queued job that can run, unless one runs or there is no app handle for
    /// it to report through, as in a headless snapshot.
    pub(super) fn next_summary(&mut self) {
        if self.summarization.running.is_some() || self.app.is_none() {
            return;
        }
        while let Some(queued) = self.summarization.queue.pop_front() {
            let id = queued.note;
            let text = match self.transcript_text(&id) {
                Ok(text) if text.is_empty() => continue,
                Ok(text) => text,
                Err(error) => {
                    eprintln!("Could not read the Transcript to summarize: {error:#}");
                    continue;
                }
            };
            let asked = queued.provider;
            let Some(provider) = asked.or_else(|| self.summary_provider()) else {
                // The tab says to pick one; picking it summarizes the Note when that keeps the
                // text on the Mac, and offers to otherwise.
                continue;
            };
            if queued.backlog && !runs_locally(provider, &self.provider_address(provider)) {
                // Its address changed while it waited; the tab offers it again.
                continue;
            }
            let summarizer = match self.summarizer(provider) {
                Ok(summarizer) => summarizer,
                Err(message) => {
                    let failure = Failure {
                        message,
                        asked,
                        ran: provider,
                    };
                    self.summarization.failed.insert(id, failure);
                    continue;
                }
            };
            if self.start_summary(id.clone(), asked, summarizer, text) {
                return;
            }
            let failure = Failure {
                message: "Couldn't start the Summary.".to_owned(),
                asked,
                ran: provider,
            };
            self.summarization.failed.insert(id, failure);
        }
    }

    /// Runs the job for the Note `id` on the task pool. False when no thread could be started.
    fn start_summary(
        &mut self,
        id: NoteId,
        asked: Option<Provider>,
        summarizer: Box<dyn Summarizer + Send>,
        text: String,
    ) -> bool {
        let Some(app) = self.app.clone() else {
            return false;
        };
        let attempt = self.summarization.seq.next();
        let (provider, model) = (summarizer.provider(), summarizer.model().to_owned());
        self.summarization.running = Some(Running {
            note: id.clone(),
            attempt,
            provider,
            model,
            asked,
            fraction: None,
            cancelled: false,
        });
        let engines = self.engines.clone();
        let spawned = rune::task::spawn("summarize", move || {
            let reporter = app.clone();
            let note = id.clone();
            let mut shown = None;
            let mut progress = move |fraction: f32| {
                // One update per whole percent, not per callback.
                let percent = (fraction * 100.0).clamp(0.0, 100.0).round() as u32;
                if shown.replace(percent) == Some(percent) {
                    return;
                }
                let note = note.clone();
                reporter.update_if(move |s: &mut Crumble, _| {
                    s.summary_progress(&note, attempt, fraction)
                });
            };
            // A panic still ends the job, so the queue never sticks.
            let result = catch_unwind(AssertUnwindSafe(|| {
                engines.summarize(summarizer.as_ref(), &text, &mut progress)
            }))
            .unwrap_or_else(|_| Err("Couldn't summarize this Transcript.".to_owned()));
            app.update_if(move |s: &mut Crumble, tx| {
                s.summary_done(&id, attempt, result, tx.wall_time().into())
            });
        });
        if spawned.is_err() {
            self.summarization.running = None;
        }
        spawned.is_ok()
    }

    /// The Note `id`'s Transcript as the Model reads it.
    fn transcript_text(&mut self, id: &NoteId) -> anyhow::Result<String> {
        let segments = self.notes.transcript(id)?;
        Ok(transcript_text(segments.iter().map(|segment| {
            let speaker = match segment.track {
                Track::Mic => Speaker::You,
                Track::System => Speaker::Others,
            };
            (speaker, segment.text.as_str())
        })))
    }

    /// The Summarizer for `provider`, with the Settings picks and its key from the Keychain; or
    /// why there is none, for the user.
    fn summarizer(&self, provider: Provider) -> Result<Box<dyn Summarizer + Send>, String> {
        Ok(match provider {
            Provider::Apple => match self.engines.apple_availability().reason() {
                Some(reason) => return Err(format!("Apple isn't available: {reason}")),
                None => Box::new(Apple),
            },
            Provider::Local => return Err("Local Models don't summarize.".to_owned()),
            _ => Box::new(crumble_summarize::Remote {
                provider,
                base_url: self.provider_address(provider),
                api_key: self.saved_key(provider)?,
                model: self
                    .provider_model(provider, Job::Summary)
                    .unwrap_or_default(),
            }),
        })
    }

    /// A job's report of how far it is. True when what shows changed.
    pub(crate) fn summary_progress(
        &mut self,
        note: &NoteId,
        attempt: Attempt,
        fraction: f32,
    ) -> bool {
        let shown = self.note.shown() == Some(note);
        let Some(job) = (self.summarization.running.as_mut())
            .filter(|job| &job.note == note && job.attempt == attempt && !job.cancelled)
        else {
            return false;
        };
        let changed = job.fraction != Some(fraction);
        job.fraction = Some(fraction);
        changed && shown
    }

    /// A job's end. A result whose job the record no longer holds changes nothing; one whose Note
    /// no longer wants it frees the slot and is dropped. The Summary is kept and shown if its Note
    /// shows; a Model's error, or a Summary that cannot be saved, is a failure with Try again.
    /// True when something drawn changed.
    pub(crate) fn summary_done(
        &mut self,
        note: &NoteId,
        attempt: Attempt,
        result: Result<String, String>,
        now: DateTime<Utc>,
    ) -> bool {
        if !self.summarization.is_running(note, attempt) {
            return false;
        }
        let Some(job) = self.summarization.running.take() else {
            return false;
        };
        if !job.cancelled {
            let stored = match result {
                Ok(text) => self
                    .notes
                    .set_summary(note, job.provider.id(), &job.model, &text, now)
                    .map_err(|error| {
                        eprintln!("Could not keep the Summary: {error:#}");
                        "Couldn't save the Summary.".to_owned()
                    }),
                Err(message) => {
                    eprintln!("Could not summarize the Transcript: {message}");
                    Err(message)
                }
            };
            match stored {
                Ok(info) => self.note_changed(note, |shown| shown.summary = Some(info.clone())),
                Err(message) => {
                    let failure = Failure {
                        message,
                        asked: job.asked,
                        ran: job.provider,
                    };
                    self.summarization.failed.insert(note.clone(), failure);
                }
            }
        }
        self.next_summary();
        true
    }
}
