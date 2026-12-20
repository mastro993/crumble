//! A Note's Summary: the queue of Notes to summarize and the one job that runs at a time, which a
//! stored Transcript, Summarize with…, Try again and the backlog of older Transcripts feed. The
//! Model runs on Rune's task pool and reports through the app handle; its Summary is stored
//! through `Notes` on the UI thread, if the job's record still holds its attempt (ADR 0012). The
//! queue is in `queue`, the Summary tab in `view`.

mod queue;
#[cfg(test)]
mod tests;
pub(crate) mod view;

use crumble_notes::NoteId;
use crumble_remote::Provider;
use rune::machine::{Attempt, Seq};
use std::collections::{HashMap, VecDeque};

/// What the Summary queue keeps: the Notes waiting, the job running, and what failed.
#[derive(Default)]
pub(crate) struct Summarization {
    /// Notes waiting their turn, first come first.
    queue: VecDeque<Queued>,
    running: Option<Running>,
    /// Why each Note's last attempt failed, until it is tried again.
    pub(crate) failed: HashMap<NoteId, Failure>,
    /// Issues the attempts that fence a job's answers.
    seq: Seq,
}

struct Queued {
    note: NoteId,
    /// The Provider asked for, else the Summary Model picked in Settings when it starts.
    provider: Option<Provider>,
    /// Whether it is an older Transcript, which only a Provider that runs locally may get.
    backlog: bool,
}

/// The job running now.
pub(crate) struct Running {
    pub(crate) note: NoteId,
    attempt: Attempt,
    provider: Provider,
    model: String,
    /// The Provider asked for, which a failure keeps for Try again.
    asked: Option<Provider>,
    /// How far it is, once the Model said.
    pub(crate) fraction: Option<f32>,
    /// Whether its Note no longer wants it. A Model's answer cannot be stopped, so a cancelled
    /// job holds the slot until it ends, and its result is dropped.
    cancelled: bool,
}

/// Why a Note's Summary failed, for the user: the Model's error, or a Summary that couldn't be
/// saved.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Failure {
    pub(crate) message: String,
    /// The Provider asked for, to try again with.
    pub(crate) asked: Option<Provider>,
    /// The Provider that failed.
    ran: Provider,
}

impl Summarization {
    /// Whether the Note `id` is waiting, being summarized, or failed: its Summary tab shows.
    pub(crate) fn involves(&self, id: &NoteId) -> bool {
        self.busy(id) || self.failed.contains_key(id)
    }

    /// Whether the Note `id` is waiting or being summarized.
    pub(crate) fn busy(&self, id: &NoteId) -> bool {
        self.job(id).is_some() || self.queue.iter().any(|queued| &queued.note == id)
    }

    /// The job running for the Note `id`, unless it was cancelled.
    pub(crate) fn job(&self, id: &NoteId) -> Option<&Running> {
        self.running
            .as_ref()
            .filter(|job| &job.note == id && !job.cancelled)
    }

    /// Queues the Note `id`, unless it already waits or runs. True when queued.
    fn enqueue(&mut self, note: NoteId, provider: Option<Provider>, backlog: bool) -> bool {
        if self.busy(&note) {
            return false;
        }
        self.failed.remove(&note);
        self.queue.push_back(Queued {
            note,
            provider,
            backlog,
        });
        true
    }

    /// Forgets the Note `id`'s Summary work, as when its Transcript changes or goes: a job
    /// running for it finishes unseen and its result is dropped.
    pub(crate) fn cancel(&mut self, id: &NoteId) {
        self.queue.retain(|queued| &queued.note != id);
        self.failed.remove(id);
        if let Some(job) = self.running.as_mut().filter(|job| &job.note == id) {
            job.cancelled = true;
        }
    }

    /// Forgets the failures `provider` may have caused, as when its settings change, so the next
    /// backfill tries those Notes again.
    pub(crate) fn forget_failures(&mut self, provider: Provider) {
        self.failed.retain(|_, failure| failure.ran != provider);
    }

    fn is_running(&self, note: &NoteId, attempt: Attempt) -> bool {
        self.running
            .as_ref()
            .is_some_and(|job| &job.note == note && job.attempt == attempt)
    }
}
