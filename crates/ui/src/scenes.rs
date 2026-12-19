//! The app's spec and the named states `--scene` and the `screens` test render.

use crate::crumble::{Crumble, poll};
use crate::route::Route;
use crate::shell;
use crumble_calendar::CalendarView;
use rune::AppSpec;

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
];

/// The Calendar page in `view`.
fn calendar(s: &mut Crumble, view: CalendarView) {
    s.shell.navigate(Route::Calendar);
    s.show_calendar_view(view);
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
