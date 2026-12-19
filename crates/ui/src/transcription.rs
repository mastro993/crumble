//! A Note's Transcript: the queue of Notes to transcribe and the one job that runs at a time,
//! which Stop, Transcribe with…, Transcribe all and Try again feed. A job reads the Recording's
//! audio on Rune's task pool and reports each stage through the app handle; its result is stored
//! through `Notes` on the UI thread, if the job's record still holds its attempt (ADR 0012).
//! Nothing is transcribed on its own but a Recording Stop just ended (ADR 0010), and a remote
//! Model gets audio only once `consent` says the user agreed (ADR 0008). The queue is in
//! `queue`, the consent check in `consent` and its questions in `ask`, a job's work in `job`,
//! the Transcript tab in `view`.

pub(crate) mod ask;
pub(crate) mod consent;
mod job;
mod queue;
pub(crate) mod scenes;
#[cfg(test)]
mod tests;
pub(crate) mod view;

use crumble_notes::NoteId;
use crumble_remote::Provider;
use rune::machine::{Attempt, Seq};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the Transcript queue keeps: the Notes waiting, the job running, and what failed.
#[derive(Default)]
pub(crate) struct Transcription {
    /// Notes waiting their turn, first come first, each with the Provider to transcribe with.
    queue: VecDeque<(NoteId, Provider)>,
    running: Option<Running>,
    /// Why each Note's last attempt failed, until it is tried again.
    pub(crate) failed: HashMap<NoteId, Failure>,
    /// Issues the attempts that fence a job's answers.
    seq: Seq,
    /// Recordings Stop ended whose length failed to save: transcribed once it saves, which no
    /// other way of stopping does.
    after_save: HashSet<NoteId>,
    /// The Notes whose finished Recording has no Transcript and wait for no job, as last read;
    /// `None` until the next read.
    untranscribed: Option<Vec<NoteId>>,
}

/// The job running now.
pub(crate) struct Running {
    pub(crate) note: NoteId,
    /// The attempt its answers carry.
    attempt: Attempt,
    pub(crate) stage: Stage,
    /// Set once its Note no longer wants it, which stops a Local Model's worker. A call into
    /// Swift or a remote Model's answer cannot be stopped, so a cancelled job holds the slot
    /// until it ends, and its result is dropped.
    cancel: Arc<AtomicBool>,
}

impl Running {
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// How far a running job is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Stage {
    Starting,
    /// Apple's speech model for `language` is downloading.
    Downloading {
        language: String,
        fraction: f32,
    },
    Transcribing(f32),
}

impl Stage {
    /// The whole percent a stage shows, which is what a change in it is judged by.
    pub(crate) fn percent(&self) -> Option<u32> {
        match self {
            Stage::Starting => None,
            Stage::Downloading { fraction, .. } | Stage::Transcribing(fraction) => {
                Some((fraction * 100.0).clamp(0.0, 100.0).round() as u32)
            }
        }
    }
}

/// Why a Transcript was not made.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Failure {
    /// This Mac cannot transcribe `language`.
    Unsupported { language: String },
    /// Apple's speech model did not download.
    Download,
    /// The Model failed, saying why when it is a remote one; trying again uses `provider`.
    Transcribe {
        message: Option<String>,
        provider: Provider,
    },
    /// The Transcript `provider` made could not be stored.
    Save { provider: Provider },
}

impl Failure {
    /// The Provider that failed, which Try again uses.
    pub(crate) fn provider(&self) -> Provider {
        match self {
            Failure::Unsupported { .. } | Failure::Download => Provider::Apple,
            Failure::Transcribe { provider, .. } | Failure::Save { provider } => *provider,
        }
    }

    /// What the Transcript tab says about it.
    pub(crate) fn message(&self) -> String {
        match self {
            Failure::Unsupported { language } => {
                format!("Transcription isn't available for {language} on this Mac.")
            }
            Failure::Download => "Couldn't download the speech model.".to_owned(),
            Failure::Transcribe {
                message: Some(message),
                ..
            } => message.clone(),
            Failure::Transcribe { message: None, .. } => {
                "Couldn't transcribe this recording.".to_owned()
            }
            Failure::Save { .. } => "Couldn't save the Transcript.".to_owned(),
        }
    }
}

impl Transcription {
    /// Whether the Note `id` is waiting, being transcribed, or failed: its Transcript tab shows.
    pub(crate) fn involves(&self, id: &NoteId) -> bool {
        self.busy(id) || self.failed.contains_key(id)
    }

    /// Whether the Note `id` is waiting or being transcribed.
    pub(crate) fn busy(&self, id: &NoteId) -> bool {
        self.job(id).is_some() || self.queue.iter().any(|(queued, _)| queued == id)
    }

    /// The job running for the Note `id`, unless it was cancelled.
    pub(crate) fn job(&self, id: &NoteId) -> Option<&Running> {
        self.running
            .as_ref()
            .filter(|job| &job.note == id && !job.cancelled())
    }

    /// Queues the Note `id` for `provider`, unless it already waits or runs. True when queued.
    fn enqueue(&mut self, id: NoteId, provider: Provider) -> bool {
        if self.busy(&id) {
            return false;
        }
        self.failed.remove(&id);
        self.queue.push_back((id, provider));
        self.untranscribed = None;
        true
    }

    /// Notes that Stop just ended are transcribed once their length is stored.
    pub(crate) fn expect_after_stop(&mut self, id: &NoteId) {
        self.after_save.insert(id.clone());
    }

    /// Forgets the Note `id`'s work, as when its Recording is deleted: a queued Note leaves the
    /// queue, and a job running for it is told to stop and its result is dropped when it ends.
    pub(crate) fn cancel(&mut self, id: &NoteId) {
        self.queue.retain(|(queued, _)| queued != id);
        self.failed.remove(id);
        self.after_save.remove(id);
        if let Some(job) = self.running.as_ref().filter(|job| &job.note == id) {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.untranscribed = None;
    }

    /// Forgets what `provider` failed at, so its Notes can be transcribed again once its
    /// settings change.
    pub(crate) fn forget_failures(&mut self, provider: Provider) {
        self.failed
            .retain(|_, failure| failure.provider() != provider);
        self.untranscribed = None;
    }

    /// Whether `attempt` is the running job's.
    fn is_running(&self, note: &NoteId, attempt: Attempt) -> bool {
        self.running
            .as_ref()
            .is_some_and(|job| &job.note == note && job.attempt == attempt)
    }
}
