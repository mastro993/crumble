//! What runs a Transcript or a Summary, and what the Mac says about them: Apple's speech and
//! language models, the locale, and the work of a job. Fixtures never start a job, as no app
//! handle is set, and if one were, [`Engines::Silent`] fails every job; tests use
//! [`Engines::Scripted`], which answers from a script. Neither reaches Swift, a worker, the
//! Keychain or the network (ADR 0012).

use crumble_summarize::{Availability, apple_availability};

/// Who answers for the Mac: the Mac itself, or in a test a script.
#[derive(Clone)]
pub(crate) enum Engines {
    /// Apple's models, Local Models and remote Providers: the live app.
    Mac,
    /// Fixtures: every job fails at once, and Apple's Model can run.
    Silent,
    /// A test's script.
    #[cfg(test)]
    Scripted(std::sync::Arc<script::Script>),
}

impl Default for Engines {
    /// Fixtures stay silent; a test gets a script that answers every job with nothing said. The
    /// live state takes [`Engines::Mac`].
    fn default() -> Self {
        #[cfg(test)]
        return Engines::Scripted(Default::default());
        #[cfg(not(test))]
        Engines::Silent
    }
}

impl Engines {
    /// The locale Transcripts are made in when Settings picks none: the Mac's.
    pub(crate) fn locale(&self) -> String {
        match self {
            Engines::Mac => crumble_transcribe::current_locale(),
            Engines::Silent => "en_US".to_owned(),
            #[cfg(test)]
            Engines::Scripted(script) => script.locale.clone(),
        }
    }

    /// Whether Apple's on-device model can run now.
    pub(crate) fn apple_availability(&self) -> Availability {
        match self {
            Engines::Mac => apple_availability(),
            Engines::Silent => Availability::Available,
            #[cfg(test)]
            Engines::Scripted(script) => script.apple_now(),
        }
    }
}

#[cfg(test)]
pub(crate) mod harness;
#[cfg(test)]
pub(crate) mod script;

#[cfg(test)]
mod tests {
    use super::Engines;
    use crate::transcription::Failure;
    use crumble_summarize::Availability;
    use std::path::Path;

    /// What fixtures run on answers for the Mac without asking it, and fails a Transcript before
    /// it reaches Swift, a worker or the network.
    #[test]
    fn silent_engines_answer_for_the_mac_without_asking_it() {
        let silent = Engines::Silent;
        assert_eq!(silent.locale(), "en_US");
        assert_eq!(silent.apple_availability(), Availability::Available);
        let made = silent.transcribe(
            &crumble_transcribe::Apple,
            Path::new("/no/such/recording"),
            "en_US",
            &mut |_| {},
        );
        assert!(matches!(made.result, Err(Failure::Transcribe { .. })));
    }
}
