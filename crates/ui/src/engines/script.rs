//! What a test's jobs answer, and a gate that holds them running.

use crate::transcription::Failure;
use crumble_remote::Provider;
use crumble_summarize::Availability;
use crumble_transcribe::Segment;
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

/// One job that ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ran {
    pub(crate) provider: Provider,
    pub(crate) model: String,
}

/// The answers the next jobs give, and when they give them.
pub(crate) struct Script {
    pub(crate) locale: String,
    pub(crate) apple: Mutex<Availability>,
    /// The Transcript each job makes, first job first; an empty one when the script runs out.
    pub(crate) transcripts: Mutex<VecDeque<Result<Vec<Segment>, Failure>>>,
    /// The Summary each job makes; "A summary." when the script runs out.
    pub(crate) summaries: Mutex<VecDeque<anyhow::Result<String>>>,
    /// The Transcripts that began, and the Summaries.
    pub(crate) transcribed: Mutex<Vec<Ran>>,
    pub(crate) summarized: Mutex<Vec<Ran>>,
    /// Jobs that have begun and wait for [`Script::release`], while held.
    gate: Mutex<Gate>,
    opened: Condvar,
}

#[derive(Default)]
struct Gate {
    held: bool,
    permits: usize,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            locale: "en_US".to_owned(),
            apple: Mutex::new(Availability::Available),
            transcripts: Mutex::default(),
            summaries: Mutex::default(),
            transcribed: Mutex::default(),
            summarized: Mutex::default(),
            gate: Mutex::default(),
            opened: Condvar::new(),
        }
    }
}

impl Script {
    pub(crate) fn apple_now(&self) -> Availability {
        self.apple.lock().map_or(Availability::Unavailable, |a| *a)
    }

    /// Makes every job wait, once it has begun, until [`Script::release`].
    pub(crate) fn hold(&self) {
        if let Ok(mut gate) = self.gate.lock() {
            gate.held = true;
        }
    }

    /// Lets every job go on, those waiting and those to come.
    pub(crate) fn open(&self) {
        if let Ok(mut gate) = self.gate.lock() {
            gate.held = false;
        }
        self.opened.notify_all();
    }

    /// Lets one waiting job go on.
    pub(crate) fn release(&self) {
        if let Ok(mut gate) = self.gate.lock() {
            gate.permits += 1;
        }
        self.opened.notify_all();
    }

    /// Called by a job once it has begun: waits for a permit while held.
    pub(crate) fn pass(&self) {
        let Ok(mut gate) = self.gate.lock() else {
            return;
        };
        while gate.held && gate.permits == 0 {
            match self.opened.wait_timeout(gate, Duration::from_secs(10)) {
                Ok((next, timeout)) if !timeout.timed_out() => gate = next,
                // A test that never released is not left hanging.
                _ => return,
            }
        }
        if gate.held {
            gate.permits -= 1;
        }
    }
}
