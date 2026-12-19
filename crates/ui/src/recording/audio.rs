//! What reaches the Mac's audio: the microphone's permission, the Recorder and the Player.
//! Fixtures and tests use [`Audio::Silent`], which touches nothing, so a headless run never
//! reads the microphone or plays a sound (ADR 0012).

use anyhow::bail;
use crumble_audio::{Access, Player, Recorder};
use std::path::Path;
use std::time::Duration;

/// Where audio comes from and goes: the Mac's devices, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Audio {
    /// Core Audio: the live app.
    Mac,
    /// No devices: a Recording started on it holds no files and a Player opened on it plays
    /// nothing. `mic` is the microphone permission it reports.
    Silent { mic: Access },
}

impl Audio {
    /// Whether Crumble may record the microphone, and whether macOS has been asked.
    pub(crate) fn mic_access(self) -> Access {
        match self {
            Audio::Mac => crumble_audio::mic_access(),
            Audio::Silent { mic } => mic,
        }
    }

    /// Asks macOS for the microphone; `done` runs with the answer on whatever thread macOS
    /// answers on.
    pub(crate) fn request_mic(self, done: impl FnOnce(bool) + Send + 'static) {
        match self {
            Audio::Mac => crumble_audio::request_mic_access(done),
            Audio::Silent { mic } => done(mic == Access::Granted),
        }
    }

    /// Starts recording into `dir`; `None` when there are no devices to record.
    pub(crate) fn start(self, dir: &Path) -> anyhow::Result<Option<Recorder>> {
        match self {
            Audio::Mac => Recorder::start(dir).map(Some),
            Audio::Silent { .. } => Ok(None),
        }
    }

    /// Opens the Recording in `dir` for playback; `None` when there are no devices to play it.
    pub(crate) fn open_player(self, dir: &Path) -> anyhow::Result<Option<Player>> {
        match self {
            Audio::Mac => Player::open(dir).map(Some),
            Audio::Silent { .. } => Ok(None),
        }
    }

    /// How long the files in `dir` hold, as a stop that failed leaves them.
    pub(crate) fn recorded_length(self, dir: &Path) -> anyhow::Result<Duration> {
        match self {
            Audio::Mac => crumble_audio::recorded_length(dir),
            Audio::Silent { .. } => bail!("a silent Recording has no files"),
        }
    }
}
