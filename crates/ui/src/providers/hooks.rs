//! What a change to a Provider asks of the Notes areas, which are not on Rune yet: forgetting
//! the failed Transcripts and Summaries it may no longer cause, and the Summary backfill.

use crate::crumble::Crumble;
use crumble_remote::{Job, Provider};

impl Crumble {
    /// Forgets what `provider` failed at, as its key, address or Model changed: its failed
    /// Summaries for `Some(Job::Summary)`, its failed Transcripts for
    /// `Some(Job::Transcription)`, both for `None`.
    // rune-migration-6: the Transcript and Summary queues keep the failures; forget them here.
    pub(crate) fn forget_failures(&mut self, _provider: Provider, _job: Option<Job>) {}

    /// Summarizes every Note whose Transcript has speech but no Summary, once the Summary Model
    /// runs locally and is ready.
    // rune-migration-6: the Summary queue's backlog starts here.
    pub(crate) fn summarize_unsummarized(&mut self) {}
}

impl Crumble {
    /// How many finished Recordings have no Transcript and aren't waiting for one.
    // rune-migration-6: counted from the Notes' Recordings once they are on Rune.
    pub(crate) fn untranscribed_count(&self) -> usize {
        0
    }

    /// Queues every finished Recording without a Transcript for the Transcription Model.
    // rune-migration-6: Transcribe all queues them, asking consent first for a remote Provider.
    pub(crate) fn transcribe_untranscribed(&mut self) {}
}
