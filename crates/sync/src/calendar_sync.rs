//! The Accounts and Calendars read from EventKit, kept current while the app runs.

use anyhow::Result;
use crumble_eventkit::{self as eventkit, Access, Account, Calendar, ChangeObserver};
use rune_core::{Latest, Tracked, Waker};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// System Settings › Privacy & Security › Calendars.
const CALENDAR_PRIVACY: &str =
    "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Calendars";
/// System Settings › Internet Accounts.
const INTERNET_ACCOUNTS: &str =
    "x-apple.systempreferences:com.apple.Internet-Accounts-Settings.extension";

/// What one [`CalendarSync::poll`] found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Polled {
    /// The access, the Accounts or the Calendars changed, so the window draws.
    pub changed: bool,
    /// EventKit reported a change, or an answer to the access prompt came: Events already read
    /// may be stale even when the lists above are not.
    pub eventkit_changed: bool,
}

/// What Crumble knows of the user's Accounts and Calendars.
///
/// Once attached it reads them only when access is already granted, so launching never prompts,
/// and again whenever EventKit reports a change. A failed read is logged and the last data stays.
pub struct CalendarSync {
    access: Access,
    accounts: Tracked<Vec<Account>>,
    calendars: Tracked<Vec<Calendar>>,
    /// Whether a read has finished since access was granted.
    loaded: bool,
    /// Set from EventKit's threads, which call back in bursts; `poll` swaps it, so a burst is
    /// one reload.
    changed: Arc<AtomicBool>,
    /// Wakes the window when EventKit calls back; `None` until attached.
    waker: Option<Waker>,
    observer: Option<ChangeObserver>,
    /// The read in flight; a newer request drops a stale answer.
    read: Latest<Result<(Vec<Account>, Vec<Calendar>)>>,
}

impl Default for CalendarSync {
    /// No reader and no data, with access not yet asked.
    fn default() -> Self {
        Self {
            access: Access::NotDetermined,
            accounts: Tracked::default(),
            calendars: Tracked::default(),
            loaded: false,
            changed: Arc::default(),
            waker: None,
            observer: None,
            read: Latest::default(),
        }
    }
}

impl CalendarSync {
    /// Already-read data and no reader, for fixtures.
    pub fn fixture(access: Access, accounts: Vec<Account>, calendars: Vec<Calendar>) -> Self {
        Self {
            access,
            loaded: access == Access::Granted,
            accounts: accounts.into(),
            calendars: calendars.into(),
            ..Self::default()
        }
    }

    /// Starts watching EventKit and reads at once if access is already granted. `waker` runs
    /// `poll` on the window when EventKit calls back or a read lands.
    pub fn attach(&mut self, waker: Waker) {
        self.read.set_waker(waker.clone());
        let (flag, wake) = (self.changed.clone(), waker.clone());
        self.observer = Some(eventkit::observe_changes(move || {
            flag.store(true, Ordering::Release);
            wake();
        }));
        self.waker = Some(waker);
        self.reload();
    }

    /// The calendar access the user has given Crumble, as last read.
    pub fn access(&self) -> Access {
        self.access
    }

    /// Every Account, sorted by name.
    pub fn accounts(&self) -> &[Account] {
        &self.accounts
    }

    /// Every Calendar of every Account, sorted by name.
    pub fn calendars(&self) -> &[Calendar] {
        &self.calendars
    }

    /// Whether a read has finished since access was granted.
    pub fn loaded(&self) -> bool {
        self.loaded
    }

    /// Shows the macOS permission prompt, then reads again whatever the user chose.
    pub fn request_access(&self) {
        let (flag, waker) = (self.changed.clone(), self.waker.clone());
        eventkit::request_access(move |_| {
            flag.store(true, Ordering::Release);
            if let Some(waker) = waker {
                waker();
            }
        });
    }

    /// Opens System Settings › Privacy & Security › Calendars, where a refused Crumble is
    /// allowed. Opens nothing until attached, so a fixture never does.
    pub fn open_calendar_privacy(&self) {
        self.open_system_settings(CALENDAR_PRIVACY);
    }

    /// Opens System Settings › Internet Accounts, where Accounts are added. Opens nothing until
    /// attached, so a fixture never does.
    pub fn open_internet_accounts(&self) {
        self.open_system_settings(INTERNET_ACCOUNTS);
    }

    fn open_system_settings(&self, link: &'static str) {
        if self.waker.is_none() {
            return;
        }
        // `open` takes tens of milliseconds, too long for the UI thread; waiting reaps it.
        std::thread::spawn(move || {
            match std::process::Command::new("/usr/bin/open")
                .arg(link)
                .status()
            {
                Ok(status) if status.success() => {}
                Ok(status) => eprintln!("Could not open System Settings: open ended with {status}"),
                Err(error) => eprintln!("Could not open System Settings: {error}"),
            }
        });
    }

    /// Follows an EventKit change and takes a landed read. Both flags are false at rest.
    pub fn poll(&mut self) -> Polled {
        let eventkit_changed = self.changed.swap(false, Ordering::Acquire);
        let mut changed = eventkit_changed && self.reload();
        match self.read.take() {
            Some(Ok((accounts, calendars))) => {
                Tracked::set(&mut self.accounts, accounts);
                Tracked::set(&mut self.calendars, calendars);
                self.loaded = true;
                changed = true;
            }
            Some(Err(error)) => eprintln!("Could not read calendars: {error}"),
            None => {}
        }
        Polled {
            changed,
            eventkit_changed,
        }
    }

    /// Reads the access again and, when granted, the Accounts and Calendars off the main thread.
    /// Returns whether the access changed.
    fn reload(&mut self) -> bool {
        let before = self.access;
        self.access = eventkit::access();
        if self.access == Access::Granted {
            // Apple advises reading off the main thread.
            self.read
                .request((), |()| Ok((eventkit::accounts()?, eventkit::calendars()?)));
        }
        before != self.access
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fixture_holds_its_data_and_polls_quietly() {
        let mut sync = CalendarSync::fixture(Access::Granted, Vec::new(), Vec::new());
        assert_eq!(sync.access(), Access::Granted);
        assert!(sync.loaded());
        assert_eq!(sync.poll(), Polled::default());
    }

    #[test]
    fn an_eventkit_change_is_reported_even_when_the_lists_wait_for_their_read() {
        let mut sync = CalendarSync::default();
        sync.changed.store(true, Ordering::Release);
        assert!(sync.poll().eventkit_changed);
        assert!(!sync.poll().eventkit_changed, "the flag is taken once");
    }

    #[test]
    fn without_access_nothing_is_loaded() {
        let sync = CalendarSync::fixture(Access::Denied, Vec::new(), Vec::new());
        assert!(!sync.loaded());
    }

    #[test]
    fn an_unattached_sync_has_no_access_asked_yet() {
        let mut sync = CalendarSync::default();
        assert_eq!(sync.access(), Access::NotDetermined);
        assert_eq!(sync.poll(), Polled::default());
    }
}
