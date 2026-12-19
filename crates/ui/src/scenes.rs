//! The app's spec and the named states `--scene` and the `screens` test render.

use crate::crumble::{Crumble, poll};
use crate::route::Route;
use crate::shell;
use crate::transcription;
use chrono::{DateTime, Utc};
use crumble_calendar::CalendarView;
use crumble_calendar::agenda::Row;
use crumble_eventkit::{Event, When};
use rune::{App, AppSpec, PointerPress};
use std::rc::Rc;
use std::time::Duration;

/// A scene: a name and how it changes the initial state.
pub type Scene = (&'static str, fn(&mut Crumble));

/// `AppSpec::scenes`: each changes the initial state, fixture state when headless.
pub const SCENES: &[Scene] = &[
    // Home after a visit to the Calendar page: Back is on, Forward is off.
    ("shell", |s| {
        s.shell.navigate(Route::Calendar);
        s.shell.navigate(Route::Home);
    }),
    ("calendar-week", |s| calendar(s, CalendarView::Week)),
    ("calendar-month", |s| calendar(s, CalendarView::Month)),
    ("calendar-year", |s| calendar(s, CalendarView::Year)),
    // The details card of the Design review, open beside its Month view line.
    ("event-card", |s| {
        calendar(s, CalendarView::Month);
        s.show_card("review");
    }),
    ("agenda", |s| s.shell.navigate(Route::Agenda)),
    // The context menu of the Standup's row, which has a Note, opened where it was clicked.
    ("agenda-row-menu", |s| {
        s.shell.navigate(Route::Agenda);
        let standup = s
            .agenda
            .events
            .events()
            .iter()
            .find(|event| event.id == "standup")
            .cloned();
        if let Some(standup) = standup {
            s.open_agenda_row_menu(&Row::Event(standup), PointerPress { x: 180.0, y: 300.0 });
        }
    }),
    // The Standup, whose Note has a title and a Memo, beside the list.
    ("note", |s| drop(open_event(s, "standup"))),
    // Tomorrow's Planning, which has no Note yet: "No note yet" and New note. The Agenda lists
    // the next day whatever the time, so the row shows in every picture.
    ("note-empty", |s| drop(open_event(s, "planning"))),
    // The Standup's Note being recorded since the Event began, with both tracks still silent: the
    // elapsed time, Stop, the two lines under the card, and the header pill.
    ("recording", |s| {
        let Some(began) = open_event(s, "standup").and_then(|event| began(&event)) else {
            return;
        };
        s.sync_note(began);
        s.record_since(began);
        if let Some(active) = &mut s.recording.active {
            (active.mic_silent, active.system_silent) = (true, true);
        }
    }),
    // The Standup's Transcript tab, Summary tab, and the question sending its Recording to a
    // remote Model asks.
    ("transcript", transcription::scenes::transcript),
    ("summary", transcription::scenes::summary),
    ("consent", transcription::scenes::consent),
    // The Standup's Note with a Recording 12:03 long, played to 3:41.
    ("note-player", |s| {
        let Some(event) = open_event(s, "standup") else {
            return;
        };
        let Some(began) = began(&event) else {
            return;
        };
        let length = Duration::from_secs(12 * 60 + 3);
        let note = s.notes.for_event(&event).ok().flatten();
        let recorded = note.and_then(|note| {
            s.notes.set_recording_started(&note.id, began).ok()?;
            s.notes.finish_recording(&note.id, length, began).ok()
        });
        if recorded.is_some() {
            s.sync_note(began);
            s.seek(Duration::from_secs(3 * 60 + 41));
        }
    }),
];

/// The Calendar page in `view`.
fn calendar(s: &mut Crumble, view: CalendarView) {
    s.shell.navigate(Route::Calendar);
    s.show_calendar_view(view);
}

/// Opens the Agenda page on the fixture Event `id` and returns it.
pub(crate) fn open_event(s: &mut Crumble, id: &str) -> Option<Rc<Event>> {
    let event = s
        .agenda
        .events
        .events()
        .iter()
        .find(|event| event.id == id)
        .cloned()?;
    s.open_event(event.clone());
    Some(event)
}

/// When a timed Event begins.
pub(crate) fn began(event: &Event) -> Option<DateTime<Utc>> {
    match event.when {
        When::Timed { start, .. } => Some(start.with_timezone(&Utc)),
        When::AllDay { .. } => None,
    }
}

/// The window's spec. The initial state comes from the caller (`App::init`): the fixture when
/// headless, the live state otherwise.
pub fn spec() -> AppSpec<Crumble> {
    AppSpec {
        scenes: SCENES,
        poll: Some(poll),
        min_size: Some(crate::MIN_SIZE),
        ..AppSpec::without_init("Crumble", crate::SIZE, shell::view)
    }
}

/// The window's app: its spec, and what runs as the window closes and the app quits. A Memo typed
/// within the last 500 ms is saved first; a close asks first while a title or Memo cannot be
/// saved, and quitting does not ask.
pub fn app() -> App<Crumble> {
    App::new(spec())
        .on_close_request(Crumble::request_close)
        .on_quit(Crumble::save_before_quit)
}
