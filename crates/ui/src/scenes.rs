//! The app's spec and the named states `--scene` and the `screens` test render.

use crate::calendars_popover::CalendarsPopover;
use crate::crumble::{Crumble, poll};
use crate::route::Route;
use crate::settings::SettingsSection;
use crate::shell;
use crumble_eventkit::Access;
use crumble_notify::Status;
use crumble_remote::Provider;
use crumble_sync::CalendarSync;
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
    // The popover as a click on the rail's Calendars button leaves it.
    ("calendars-popover", |s| {
        s.popover = CalendarsPopover::pinned()
    }),
    // A right-click on the first row.
    ("calendars-popover-menu", |s| {
        s.popover = CalendarsPopover::pinned();
        s.open_account_menu("work", PointerPress { x: 220.0, y: 150.0 });
    }),
    // The rows the popover shows before it lists Accounts, one scene per reason.
    ("calendars-popover-connect", |s| {
        without_accounts(s, Access::NotDetermined)
    }),
    ("calendars-popover-denied", |s| {
        without_accounts(s, Access::Denied)
    }),
    ("calendars-popover-empty", |s| {
        without_accounts(s, Access::Granted)
    }),
    ("calendars-popover-disabled", |s| {
        s.popover = CalendarsPopover::pinned();
        s.store.toggle_account_disabled("work");
        s.store.toggle_account_disabled("home");
    }),
    ("local-models", crate::local_models::in_progress),
    ("local-models-delete", crate::local_models::deleting),
    ("settings-recording", |s| {
        settings(s, SettingsSection::Recording);
        s.settings.notifications = Some(Status::Denied);
    }),
    // Settings › Transcription, Summary, Intelligence: the Provider and Model selects.
    ("settings-transcription", |s| {
        settings(s, SettingsSection::Transcription)
    }),
    ("settings-summary", |s| {
        settings(s, SettingsSection::Summary)
    }),
    ("settings-intelligence", |s| {
        settings(s, SettingsSection::Intelligence)
    }),
    // Settings › Providers, Connected over Available.
    ("providers", |s| settings(s, SettingsSection::Providers)),
    // A Provider that needs a key and has none, in its dialog.
    ("provider-dialog", |s| {
        settings(s, SettingsSection::Providers);
        s.show_provider_dialog(Provider::Gemini);
    }),
];

/// The popover open on a Mac that lists no Accounts, with `access` as EventKit answered.
fn without_accounts(s: &mut Crumble, access: Access) {
    s.calendars = CalendarSync::fixture(access, Vec::new(), Vec::new());
    s.popover = CalendarsPopover::pinned();
}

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
