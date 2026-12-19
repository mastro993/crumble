//! The wake that runs each second while a Recording runs: it samples the Recorder for the
//! silent-track lines. The elapsed time itself is drawn from the start and the clock.

use super::clock::next_second;
use crate::crumble::Crumble;
use rune::{Tx, WakeKey};

/// The wake that samples the running Recorder.
const TICK: WakeKey = WakeKey::new(0x7265_636f_7264_6572);

impl Crumble {
    /// Asks `poll` to run when the running Recording's elapsed time next gains a second.
    /// Asking again for the same second changes nothing.
    pub(super) fn arm_recording_tick(&mut self, tx: &mut Tx) {
        if let Some(active) = &self.recording.active {
            tx.wake_at_wall_time_key(TICK, next_second(active.started_at, tx.wall_time()));
        }
    }

    /// Samples whether each track has heard only silence, and keeps the wake going. True when a
    /// line under the card appears or goes.
    pub(crate) fn poll_recording(&mut self, tx: &mut Tx) -> bool {
        self.arm_recording_tick(tx);
        let Some(active) = &mut self.recording.active else {
            return false;
        };
        let Some(recorder) = &active.recorder else {
            return false;
        };
        let status = recorder.status();
        let changed =
            (active.mic_silent, active.system_silent) != (status.mic_silent, status.system_silent);
        active.mic_silent = status.mic_silent;
        active.system_silent = status.system_silent;
        changed
    }
}
