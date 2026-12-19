//! A window on fixture state with scripted jobs, for the tests of Transcripts and Summaries.
//! The clock is pinned at 11:07 on Wednesday 2026-01-14, and jobs report through the window's
//! handle as they do in the app, one frame after they end.

use super::Engines;
use super::script::Script;
use crate::{Crumble, SIZE};
use chrono::{DateTime, Local, TimeZone};
use rune::{Env, Runtime};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// A Wednesday at 11:07: the Standup has a Note, Design review has none.
pub(crate) fn now() -> DateTime<Local> {
    match Local.with_ymd_and_hms(2026, 1, 14, 11, 7, 0).single() {
        Some(now) => now,
        None => panic!("11:07 is not one local time"),
    }
}

/// The script `state`'s jobs answer from.
pub(crate) fn script(state: &Crumble) -> Arc<Script> {
    match &state.engines {
        Engines::Scripted(script) => script.clone(),
        Engines::Mac => panic!("a test's jobs run on a script, never on the Mac"),
    }
}

/// The window on `state`, with jobs able to report through its handle.
pub(crate) fn start(mut state: Crumble) -> Runtime<Crumble> {
    let app = crate::app();
    state.connect(&app.handle());
    let mut runtime = app
        .with_state(state)
        .headless_runtime(SIZE, Env::new(false, 1.0));
    runtime.set_wall_time(SystemTime::from(now()));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
    runtime
}

/// Draws frames until `done`, which a job on another thread may need a moment for; false after
/// five seconds.
pub(crate) fn pump(
    runtime: &mut Runtime<Crumble>,
    done: impl Fn(&mut Runtime<Crumble>) -> bool,
) -> bool {
    let giving_up = Instant::now() + Duration::from_secs(5);
    while Instant::now() < giving_up {
        runtime.frame(0.0);
        runtime.frame(1.0 / 60.0);
        if done(runtime) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

/// Draws what a test changed in the state directly, which no handler flagged.
pub(crate) fn redraw(runtime: &mut Runtime<Crumble>) {
    runtime.invalidate();
    runtime.frame(1.0 / 60.0);
}

/// Whether an element keyed `key` is on screen.
pub(crate) fn has(runtime: &Runtime<Crumble>, key: &str) -> bool {
    runtime
        .elements()
        .into_iter()
        .any(|element| element.key.as_deref() == Some(key) && !element.exiting)
}

/// What the element keyed `key` draws.
pub(crate) fn text_of(runtime: &Runtime<Crumble>, key: &str) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key) && !element.exiting)?
        .text
}

/// The window on the Standup, which has a Note, with no Recording yet.
pub(crate) fn on_standup() -> Runtime<Crumble> {
    let mut state = crate::fixture::state(now());
    crate::scenes::open_event(&mut state, "standup");
    start(state)
}

/// The window on the Standup with a finished 12:03 Recording, and its Note.
pub(crate) fn recorded() -> (Runtime<Crumble>, crumble_notes::NoteId) {
    let mut state = crate::fixture::state(now());
    let Some((id, began)) = crate::transcription::scenes::recorded(&mut state) else {
        panic!("the Standup's Recording");
    };
    state.sync_note(began);
    (start(state), id)
}

/// One spoken line, heard on the other side of the call, that starts `start` seconds in.
pub(crate) fn heard(start: u64, text: &str) -> crumble_transcribe::Segment {
    crumble_transcribe::Segment {
        track: crumble_transcribe::Track::System,
        start: Duration::from_secs(start),
        end: Duration::from_secs(start + 4),
        text: text.to_owned(),
    }
}

/// The shown Note, as the page keeps it in step with what is stored.
pub(crate) fn shown(runtime: &Runtime<Crumble>) -> crumble_notes::Note {
    match runtime.state.note.shown_note() {
        Some(note) => note.clone(),
        None => panic!("a Note shows"),
    }
}

/// Moves the clock `seconds` and a half past 11:07 and draws, as a Recording's tests do.
pub(crate) fn later(runtime: &mut Runtime<Crumble>, seconds: u64) {
    runtime.set_wall_time(SystemTime::from(now()) + Duration::from_millis(seconds * 1000 + 500));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
}

/// What the element keyed `key` is named for assistive technology.
pub(crate) fn name_of(runtime: &Runtime<Crumble>, key: &str) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key) && !element.exiting)?
        .accessible_name
}

/// A second Note with a finished Recording, a Quick note.
pub(crate) fn second_note(runtime: &mut Runtime<Crumble>) -> crumble_notes::NoteId {
    let at = now().with_timezone(&chrono::Utc);
    let note = match runtime.state.notes.create(None, at) {
        Ok(note) => note,
        Err(error) => panic!("a Quick note: {error}"),
    };
    let done = runtime
        .state
        .notes
        .set_recording_started(&note.id, at)
        .and_then(|_| {
            runtime
                .state
                .notes
                .finish_recording(&note.id, Duration::from_secs(60), at)
        });
    if let Err(error) = done {
        panic!("its Recording: {error}");
    }
    note.id
}
