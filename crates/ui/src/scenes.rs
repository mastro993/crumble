//! The app's spec and the named states `--scene` and the `screens` test render.

use crate::crumble::{Crumble, poll};
use crate::route::Route;
use crate::shell;
use crumble_calendar::agenda::Row;
use rune::{AppSpec, PointerPress};

/// A scene: a name and how it changes the initial state.
pub type Scene = (&'static str, fn(&mut Crumble));

/// `AppSpec::scenes`: each changes the initial state, fixture state when headless.
pub const SCENES: &[Scene] = &[
    // Home after a visit to the Calendar page: Back is on, Forward is off.
    ("shell", |s| {
        s.shell.navigate(Route::Calendar);
        s.shell.navigate(Route::Home);
    }),
    ("calendar-week", |s| s.shell.navigate(Route::Calendar)),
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
];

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
