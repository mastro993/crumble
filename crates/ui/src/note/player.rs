//! The Player of the shown Note's finished Recording: Play and Pause, the scrubber's seeking, and
//! the position sampled while it plays. It opens when a Note with a finished Recording shows and
//! goes when another row or page shows.

use crate::crumble::Crumble;
use crumble_audio::Player;
use crumble_notes::NoteId;
use rune::{Tx, WakeKey};
use std::time::Duration;

/// How often the position is copied while the Player plays.
const SAMPLE_EVERY: f64 = 0.2;
/// The wake that samples the position.
const SAMPLE: WakeKey = WakeKey::new(0x706c_6179_6572_0001);

/// The shown Note's finished Recording, ready to play.
pub(crate) struct Playback {
    note: NoteId,
    /// The longest track's length.
    pub(crate) length: Duration,
    /// How far playback is, as last sampled.
    pub(crate) position: Duration,
    pub(crate) playing: bool,
    /// `None` where [`Audio`](crate::recording::Audio) has no devices: fixtures and tests.
    engine: Option<Player>,
}

impl Playback {
    /// The Note whose Recording this plays.
    pub(crate) fn note(&self) -> &NoteId {
        &self.note
    }

    fn play(&mut self) {
        match &mut self.engine {
            Some(engine) => engine.play(),
            // As the Player does: from the start once it reached the end.
            None if self.position >= self.length => self.position = Duration::ZERO,
            None => {}
        }
        self.playing = true;
    }

    fn pause(&mut self) {
        if let Some(engine) = &mut self.engine {
            engine.pause();
        }
        self.playing = false;
    }

    fn seek(&mut self, to: Duration) {
        let to = to.min(self.length);
        match &mut self.engine {
            Some(engine) => {
                engine.seek(to);
                self.position = engine.position();
            }
            None => self.position = to,
        }
    }

    /// Copies the engine's position and whether it still plays; at the end it stops the engine,
    /// which runs until paused. True when either changed.
    fn sample(&mut self) -> bool {
        let Some(engine) = &mut self.engine else {
            return false;
        };
        let (position, playing) = (engine.position(), engine.is_playing());
        if self.playing && !playing {
            engine.pause();
        }
        let changed = (self.position, self.playing) != (position, playing);
        (self.position, self.playing) = (position, playing);
        changed
    }
}

impl Crumble {
    /// Opens the shown Note's finished Recording in the Player, or closes the Player when there
    /// is none. One already open on this Note stays as it is.
    pub(crate) fn show_player(&mut self) {
        let Some((id, recorded)) = self
            .note
            .shown_note()
            .and_then(|note| Some((note.id.clone(), note.recording?.duration?)))
        else {
            self.note.playback = None;
            return;
        };
        if self
            .note
            .playback
            .as_ref()
            .is_some_and(|open| open.note == id)
        {
            return;
        }
        self.note.playback = None;
        let dir = self.notes.recording_dir(&id);
        let engine = match self.recording.audio.open_player(&dir) {
            Ok(engine) => engine,
            Err(error) => {
                eprintln!("Could not open the Recording: {error:#}");
                return;
            }
        };
        self.note.playback = Some(Playback {
            length: engine.as_ref().map_or(recorded, Player::duration),
            note: id,
            position: Duration::ZERO,
            playing: false,
            engine,
        });
    }

    /// Closes the Player if it plays the Note `id`'s Recording, so its files can go.
    pub(crate) fn close_player(&mut self, id: &NoteId) {
        if self
            .note
            .playback
            .as_ref()
            .is_some_and(|open| &open.note == id)
        {
            self.note.playback = None;
        }
    }

    /// Play or Pause.
    pub(crate) fn toggle_playback(&mut self, tx: &mut Tx) {
        let Some(playback) = &mut self.note.playback else {
            return;
        };
        if playback.playing {
            playback.pause();
        } else {
            playback.play();
            arm_sample(tx);
        }
    }

    /// Moves the Player to `to`, as the scrubber and a Transcript line's time do.
    pub(crate) fn seek(&mut self, to: Duration) {
        if let Some(playback) = &mut self.note.playback {
            playback.seek(to);
        }
    }

    /// Copies the position while the Player plays and asks to run again. True when it moved.
    pub(crate) fn poll_player(&mut self, tx: &mut Tx) -> bool {
        let Some(playback) = &mut self.note.playback else {
            return false;
        };
        if !playback.playing {
            return false;
        }
        let changed = playback.sample();
        if playback.playing {
            arm_sample(tx);
        }
        changed
    }
}

/// Asks `poll` to run at the next 200 ms mark of the clock; asking again within it changes
/// nothing.
fn arm_sample(tx: &mut Tx) {
    let marks = (tx.clock() / SAMPLE_EVERY).floor() + 1.0;
    tx.wake_at_key(SAMPLE, marks * SAMPLE_EVERY);
}

#[cfg(test)]
mod tests {
    use super::Playback;
    use crumble_notes::Notes;
    use std::time::Duration;

    fn playback(length: u64) -> Playback {
        let Ok(note) = Notes::in_memory().create(None, chrono::Utc::now()) else {
            panic!("make a Quick note");
        };
        Playback {
            note: note.id,
            length: Duration::from_secs(length),
            position: Duration::ZERO,
            playing: false,
            engine: None,
        }
    }

    #[test]
    fn a_seek_never_goes_past_the_end() {
        let mut playback = playback(60);
        playback.seek(Duration::from_secs(25));
        assert_eq!(playback.position, Duration::from_secs(25));
        playback.seek(Duration::from_secs(90));
        assert_eq!(playback.position, Duration::from_secs(60));
    }

    #[test]
    fn playing_past_the_end_starts_again_from_the_beginning() {
        let mut playback = playback(60);
        playback.seek(Duration::from_secs(60));
        playback.play();
        assert!(playback.playing);
        assert_eq!(playback.position, Duration::ZERO);
        playback.pause();
        playback.seek(Duration::from_secs(10));
        playback.play();
        assert_eq!(
            playback.position,
            Duration::from_secs(10),
            "mid-way it goes on"
        );
    }
}
