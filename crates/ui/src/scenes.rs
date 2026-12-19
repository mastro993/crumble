//! The app's spec and the named states `--scene` and the `screens` test render.

use crate::crumble::{Crumble, poll};
use crate::route::Route;
use crate::settings::SettingsSection;
use crate::shell;
use crumble_notify::Status;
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
    ("settings-general", |s| {
        settings(s, SettingsSection::General)
    }),
    ("settings-calendars", |s| {
        settings(s, SettingsSection::Calendars)
    }),
    // Settings after `Cmd-B` collapsed the sidebar the Agenda list shares: Settings keeps its own.
    ("settings-collapsed-sidebar", |s| {
        s.shell.sidebar.set_open(false);
        settings(s, SettingsSection::General);
    }),
    ("settings-recording", |s| {
        settings(s, SettingsSection::Recording);
        s.settings.notifications = Some(Status::Denied);
    }),
];

fn settings(s: &mut Crumble, section: SettingsSection) {
    s.shell.navigate(Route::Settings);
    s.settings.section = section;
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
