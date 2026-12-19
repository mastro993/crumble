//! A Note's Recording: Record and Stop on any page, the elapsed time, the silent-track lines and
//! the header pill that leads back to the Note being recorded. One Recording runs at a time in the
//! whole app, and it keeps running while other pages show. Starting is in `start`, stopping and
//! deleting in `stop`, the controls, lines and pill in `controls`, and the wake that samples the
//! running Recorder in `tick`. What plays a finished Recording is the Player, in `note`.

mod audio;
pub(crate) mod clock;
pub(crate) mod controls;
mod start;
mod stop;
#[cfg(test)]
mod tests;
mod tick;

pub(crate) use audio::Audio;
use chrono::{DateTime, Utc};
use crumble_audio::{Access, Recorder};
use crumble_eventkit::Event;
use crumble_notes::NoteId;

use crate::note::Subject;

/// The Note to record, kept from the click until recording starts, as macOS may ask for the
/// microphone first.
pub(crate) struct Target {
    pub(crate) note: NoteId,
    /// The Note's title, or its Event's, for the tooltip of every other Record button.
    pub(crate) name: String,
    /// Where the Note shows, so the header pill can open it.
    pub(crate) subject: Subject,
}

/// The Recording running now.
pub(crate) struct Active {
    pub(crate) target: Target,
    pub(crate) started_at: DateTime<Utc>,
    /// `None` where [`Audio`] has no devices: fixtures and tests.
    pub(crate) recorder: Option<Recorder>,
    /// Whether the microphone track has heard only digital silence so far, as last sampled.
    pub(crate) mic_silent: bool,
    /// Whether the system track has, as last sampled.
    pub(crate) system_silent: bool,
}

/// What the Recording area keeps: the running Recording and the Note it is about.
pub(crate) struct Recording {
    /// What reaches the Mac's audio; the live app sets [`Audio::Mac`].
    pub(crate) audio: Audio,
    pub(crate) active: Option<Active>,
    /// The Note to record while macOS asks for the microphone.
    asking: Option<Target>,
    /// The Note whose Recording last failed to start, stop in full, or delete.
    failed: Option<NoteId>,
}

impl Default for Recording {
    fn default() -> Self {
        Self {
            audio: Audio::Silent {
                mic: Access::Granted,
            },
            active: None,
            asking: None,
            failed: None,
        }
    }
}

impl Recording {
    /// The Recording of the running app, on the Mac's devices.
    pub(crate) fn live() -> Self {
        Self {
            audio: Audio::Mac,
            ..Self::default()
        }
    }

    /// Whether the Note `id` is being recorded now.
    pub(crate) fn is_recording(&self, id: &NoteId) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| &active.target.note == id)
    }

    /// The name of the Note being recorded, when one is.
    pub(crate) fn recording_name(&self) -> Option<&str> {
        self.active
            .as_ref()
            .map(|active| active.target.name.as_str())
    }

    /// The Event being recorded, when a Recording of an Event's Note runs.
    pub(crate) fn event(&self) -> Option<&Event> {
        match &self.active.as_ref()?.target.subject {
            Subject::Event(event) => Some(event),
            Subject::QuickNote(_) => None,
        }
    }

    /// Whether "Couldn't record" shows under the Note `id`.
    pub(crate) fn failed_for(&self, id: &NoteId) -> bool {
        self.failed.as_ref() == Some(id)
    }
}
