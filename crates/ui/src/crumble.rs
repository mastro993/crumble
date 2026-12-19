//! The main window's state, `S` of the Rune app (ADR 0012): one struct, its fields grouped by
//! area, each with one owner.

use crate::calendar::CalendarPage;
use crate::calendars_popover::CalendarsPopover;
use crate::local_models::LocalModels;
use crate::providers::Providers;
use crate::settings::SettingsPage;
use crate::shell::Shell;
use crumble_eventkit::Access;
use crumble_store::Store;
use crumble_sync::{CalendarSync, Polled};
use rune::{AppHandle, Tx};
use std::sync::Arc;

/// Everything the window shows and changes. Views only read it; handlers and `poll` change it.
pub struct Crumble {
    /// Written through its own methods, on the UI thread.
    pub(crate) store: Store,
    /// Calendar access, Accounts and Calendars, read from EventKit by `poll`.
    pub(crate) calendars: CalendarSync,
    pub(crate) shell: Shell,
    pub(crate) calendar: CalendarPage,
    pub(crate) settings: SettingsPage,
    pub(crate) popover: CalendarsPopover,
    /// Remote Providers' keys and Models, and the dialog that sets one up.
    pub(crate) providers: Providers,
    /// Local Models: Handy's list, the downloaded ones and the downloads running.
    pub(crate) local_models: LocalModels,
    /// The handle jobs report through, set by [`Crumble::connect`].
    pub(crate) app: Option<AppHandle<Crumble>>,
    /// Whether [`Crumble::attach_live`] ran.
    attached: bool,
}

impl Crumble {
    /// State around `store` and `calendars`, on the Home page.
    pub(crate) fn new(store: Store, calendars: CalendarSync) -> Self {
        Self {
            store,
            calendars,
            shell: Shell::default(),
            calendar: CalendarPage::new(),
            settings: SettingsPage::default(),
            popover: CalendarsPopover::default(),
            providers: Providers::fixture(&[]),
            local_models: LocalModels::default(),
            app: None,
            attached: false,
        }
    }

    /// The state of the running app: Crumble's database, and sync types with no reader until
    /// [`Crumble::attach_live`] runs in `on_ready`, after the first frame.
    pub fn live() -> Self {
        let mut live = Self::new(Store::open(), CalendarSync::default());
        live.providers = Providers::live();
        live.local_models = LocalModels::open();
        live
    }

    /// Lets jobs report through `app`, as downloads, key checks and listings do. Done by
    /// [`Crumble::attach_live`] too; tests and fixtures call it alone, as it reads nothing from
    /// the Mac.
    pub fn connect(&mut self, app: &AppHandle<Crumble>) {
        self.app = Some(app.clone());
    }

    /// Starts reading EventKit: the access, the Accounts and Calendars, and the Calendar page's
    /// Events, each waking the window when a read lands. Does nothing twice.
    pub fn attach_live(&mut self, app: &AppHandle<Crumble>) {
        if self.attached {
            return;
        }
        self.attached = true;
        self.connect(app);
        let handle = app.clone();
        let waker: rune::Waker = Arc::new(move || handle.wake());
        self.calendars.attach(waker.clone());
        self.calendar.events.attach(waker.clone());
        self.settings.attach(waker);
        self.refresh_events(false);
        self.refresh_notifications();
        self.read_apple();
    }

    /// Opens the page before this one in the history, if any.
    pub fn go_back(&mut self) {
        self.shell.go_back();
    }

    /// Opens the page after this one in the history, if any.
    pub fn go_forward(&mut self) {
        self.shell.go_forward();
    }

    /// Reads the Events of the dates on screen in the shown Calendars, unless they are already
    /// read; `force` reads again anyway, as after EventKit reports a change. True when the shown
    /// Events changed at once, as when none are wanted any more.
    pub(crate) fn refresh_events(&mut self, force: bool) -> bool {
        let CalendarPage { view, focused, .. } = self.calendar;
        let range = (self.calendars.access() == Access::Granted)
            .then(|| view.event_range(focused, self.store.first_day_of_week()))
            .flatten();
        let ids = self.store.shown_calendar_ids(self.calendars.calendars());
        self.calendar.events.refresh(range, ids, force)
    }

    /// Takes what EventKit reads landed. True when something drawn changed, so a window at rest
    /// draws nothing.
    pub(crate) fn poll(&mut self, now: f64) -> bool {
        // An EventKit change, or an answer to the access prompt, can move the Events too.
        let polled = self.calendars.poll();
        if polled.changed {
            self.sync_alias_fields();
            self.prune_popover();
        }
        let cleared = reread(polled).is_some_and(|force| self.refresh_events(force));
        let landed = self.calendar.events.poll();
        let notified = self.settings.poll();
        let shown = self.poll_settings_shown();
        let apple = self.poll_apple(now);
        let paused = self.poll_key_pause(now);
        polled.changed || cleared || landed || notified || shown || apple || paused
    }
}

/// Whether the Events need a look after `polled`, and whether the read must be forced. New
/// Calendars or access can change which Events are wanted; an EventKit change can move Events
/// whatever is wanted. A read of what is already held is skipped, so unforced is cheap.
fn reread(polled: Polled) -> Option<bool> {
    (polled.changed || polled.eventkit_changed).then_some(polled.eventkit_changed)
}

/// `AppSpec::poll`: [`Crumble::poll`], drawing without animation when it changed anything.
pub(crate) fn poll(s: &mut Crumble, now: f64, tx: &mut Tx) -> bool {
    let changed = s.poll(now);
    if changed {
        tx.instant();
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landed_calendars_ask_for_an_unforced_read_and_an_eventkit_change_for_a_forced_one() {
        let polled = |changed, eventkit_changed| Polled {
            changed,
            eventkit_changed,
        };
        assert_eq!(reread(polled(false, false)), None);
        assert_eq!(reread(polled(true, false)), Some(false));
        assert_eq!(reread(polled(false, true)), Some(true));
        assert_eq!(reread(polled(true, true)), Some(true));
    }
}
