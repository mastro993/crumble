//! The app's spec and the named states `--scene` and the `screens` test render.

use crate::crumble::{Crumble, poll};
use crate::route::Route;
use crate::shell;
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
    ("calendar-week", |s| s.shell.navigate(Route::Calendar)),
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
