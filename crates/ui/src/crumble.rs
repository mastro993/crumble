//! The main window's state, `S` of the Rune app (ADR 0012): one struct, its fields grouped by
//! area, each with one owner.

use crate::calendar::CalendarPage;
use crate::shell::Shell;
use crumble_eventkit::Access;
use crumble_store::Store;
use crumble_sync::CalendarSync;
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
            attached: false,
        }
    }

    /// The state of the running app: Crumble's database, and sync types with no reader until
    /// [`Crumble::attach_live`] runs in `on_ready`, after the first frame.
    pub fn live() -> Self {
        Self::new(Store::open(), CalendarSync::default())
    }

    /// Starts reading EventKit: the access, the Accounts and Calendars, and the Calendar page's
    /// Events, each waking the window when a read lands. Does nothing twice.
    pub fn attach_live(&mut self, app: &AppHandle<Crumble>) {
        if self.attached {
            return;
        }
        self.attached = true;
        let handle = app.clone();
        let waker: rune::Waker = Arc::new(move || handle.wake());
        self.calendars.attach(waker.clone());
        self.calendar.events.attach(waker);
        self.refresh_events(false);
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
    pub(crate) fn poll(&mut self) -> bool {
        // An EventKit change, or an answer to the access prompt, can move the Events too.
        let polled = self.calendars.poll();
        let cleared = polled.eventkit_changed && self.refresh_events(true);
        let landed = self.calendar.events.poll();
        polled.changed || cleared || landed
    }
}

/// `AppSpec::poll`: [`Crumble::poll`], drawing without animation when it changed anything.
pub(crate) fn poll(s: &mut Crumble, _: f64, tx: &mut Tx) -> bool {
    let changed = s.poll();
    if changed {
        tx.instant();
    }
    changed
}
