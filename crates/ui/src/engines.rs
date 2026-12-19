//! What runs a Transcript or a Summary, and what the Mac says about them: Apple's speech and
//! language models, the locale, and the work of a job. Fixtures never start a job, as no app
//! handle is set; tests use [`Engines::Scripted`], which answers from a script and never reaches
//! Swift, a worker or the network (ADR 0012).

use crumble_summarize::{Availability, apple_availability};

/// Who answers for the Mac: the Mac itself, or in a test a script.
#[derive(Clone)]
pub(crate) enum Engines {
    /// Apple's models, Local Models and remote Providers: the live app.
    Mac,
    /// A test's script.
    #[cfg(test)]
    Scripted(std::sync::Arc<script::Script>),
}

impl Default for Engines {
    /// The Mac; a test gets a script that answers every job with nothing said.
    fn default() -> Self {
        #[cfg(test)]
        return Engines::Scripted(Default::default());
        #[cfg(not(test))]
        Engines::Mac
    }
}

impl Engines {
    /// The locale Transcripts are made in when Settings picks none: the Mac's.
    pub(crate) fn locale(&self) -> String {
        match self {
            Engines::Mac => crumble_transcribe::current_locale(),
            #[cfg(test)]
            Engines::Scripted(script) => script.locale.clone(),
        }
    }

    /// Whether Apple's on-device model can run now.
    pub(crate) fn apple_availability(&self) -> Availability {
        match self {
            Engines::Mac => apple_availability(),
            #[cfg(test)]
            Engines::Scripted(script) => script.apple_now(),
        }
    }
}

#[cfg(test)]
pub(crate) mod harness;
#[cfg(test)]
pub(crate) mod script;
