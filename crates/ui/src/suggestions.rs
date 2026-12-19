//! Suggestions: a notification as a meeting starts, offering to record it. Each minute, today's
//! Events in the shown Calendars go through `crumble_calendar::suggestions::due`; clicking a
//! notification opens the Event in the Agenda page, and its Record button also records there, as
//! the empty state's Record does. Crumble never records without that click. Which Events are
//! due and the clicks are here, posting and the notification permission in `notifier`, and the
//! debug-only sample in `sample`.

mod click;
mod notifier;
#[cfg(debug_assertions)]
mod sample;
#[cfg(test)]
mod tests;

use crate::crumble::Crumble;
use chrono::{DateTime, Days, Local, NaiveDate, Timelike};
use crumble_calendar::suggestions::{self, key};
use crumble_eventkit::Access;
use crumble_notify::{Response, Status, Suggestion};
use crumble_sync::{CalendarEvents, Polled};
pub(crate) use notifier::Notifier;
use rune::{Tx, WakeKey};
use std::collections::HashSet;
use std::time::SystemTime;

/// The wake that runs the check at the start of each minute.
const MINUTE: WakeKey = WakeKey::new(0x7375_6767_6573_7421);

/// What the Suggestions need while the app runs.
pub(crate) struct Suggestions {
    /// What posts the notifications and answers for the permission.
    pub(crate) notifier: Notifier,
    /// Today's Events in the shown Calendars.
    today: CalendarEvents,
    /// Whether `today` was read, or nothing is coming, so a click can be answered. Fixtures and
    /// tests hold their Events, so it is true there.
    today_read: bool,
    /// Whether EventKit is read, so the calendar access is known.
    attached: bool,
    /// The keys of the Events suggested in this run.
    suggested: HashSet<String>,
    /// Whether notifications show, as last read; Settings explains a denial.
    status: Status,
    /// A click that came before today's Events were read, as when it launched Crumble, and the
    /// minute it came in; it is handled once they are, and given up on at the next minute.
    pending: Option<(Response, i64)>,
    /// The minute the Events were last checked in, as minutes since the epoch.
    minute: Option<i64>,
    /// The invented Event the debug-only sample posted, so its clicks find it.
    #[cfg(debug_assertions)]
    sample: Option<crumble_eventkit::Event>,
    /// What the silent notifier was asked to post, for tests to read.
    #[cfg(test)]
    posted: Vec<Suggestion>,
}

impl Default for Suggestions {
    fn default() -> Self {
        Self {
            notifier: Notifier::Silent(Status::Allowed),
            today: CalendarEvents::default(),
            today_read: true,
            attached: false,
            suggested: HashSet::new(),
            status: Status::NotDetermined,
            pending: None,
            minute: None,
            #[cfg(debug_assertions)]
            sample: None,
            #[cfg(test)]
            posted: Vec::new(),
        }
    }
}

impl Suggestions {
    /// The state of the running app: posting on the Mac, and today's Events not read yet.
    pub(crate) fn live() -> Self {
        Self {
            notifier: Notifier::Mac,
            today_read: false,
            ..Self::default()
        }
    }

    /// Lets today's Events be read from EventKit, waking the window when a read lands.
    pub(crate) fn attach(&mut self, waker: rune::Waker) {
        self.attached = true;
        self.today.attach(waker);
    }

    /// Whether macOS shows Crumble's notifications, as last read.
    #[allow(dead_code)] // Settings explains a denial from it (rune-migration-7).
    pub(crate) fn status(&self) -> Status {
        self.status
    }
}

impl Crumble {
    /// Reads today's Events in the shown Calendars, unless they are already read; `force` reads
    /// again anyway, as after EventKit reports a change.
    fn refresh_today(&mut self, now: DateTime<Local>, force: bool) {
        let range = today_range(self.calendars.access(), self.calendars.loaded(), now);
        let ids = self.store.shown_calendar_ids(self.calendars.calendars());
        self.suggestions.today.refresh(range, ids, force);
    }

    /// Keeps the Suggestions going: reads today's Events when the day, the shown Calendars or
    /// EventKit changed, checks for Events due at the start of each minute and as a read lands,
    /// and answers a click that waited for the read. True when something drawn changed.
    pub(crate) fn poll_suggestions(
        &mut self,
        now: DateTime<Local>,
        polled: Polled,
        tx: &mut Tx,
    ) -> bool {
        let minute = minute_of(now);
        let new_minute = self.suggestions.minute != Some(minute);
        if polled.changed || polled.eventkit_changed || new_minute {
            self.refresh_today(now, polled.eventkit_changed);
        }
        let landed = self.suggestions.today.poll();
        // With no access nothing is read, so a click is not left waiting for it.
        let no_access = self.suggestions.attached && self.calendars.access() != Access::Granted;
        if landed || no_access {
            self.suggestions.today_read = true;
        }
        if landed || new_minute {
            self.suggest(now);
        }
        self.suggestions.minute = Some(minute);
        tx.wake_at_wall_time_key(MINUTE, next_minute(now));
        self.answer_pending(minute, tx)
    }

    /// Posts a Suggestion for each Event due at `now`, when the setting is on.
    fn suggest(&mut self, now: DateTime<Local>) {
        if !self.store.suggests_recording() {
            return;
        }
        let shown = self.store.shown_calendar_ids(self.calendars.calendars());
        let recording = self.recording.event().map(key);
        let due: Vec<Suggestion> = suggestions::due(
            self.suggestions.today.events(),
            &shown,
            recording.as_deref(),
            &self.suggestions.suggested,
            now,
        )
        .into_iter()
        .map(|event| Suggestion {
            key: key(event),
            title: crate::event_details::title(event),
        })
        .collect();
        // A denial is not asked again; the Event still counts as suggested.
        self.suggestions
            .suggested
            .extend(due.iter().map(|suggestion| suggestion.key.clone()));
        self.post_suggestions(due);
    }
}

/// The dates today's Events are read for: today, once there is access and the Calendars loaded.
/// Before that the shown Calendars are not known, and a read of none lands empty at once.
fn today_range(
    access: Access,
    loaded: bool,
    now: DateTime<Local>,
) -> Option<(NaiveDate, NaiveDate)> {
    if access != Access::Granted || !loaded {
        return None;
    }
    let today = now.date_naive();
    Some((today, today.checked_add_days(Days::new(1))?))
}

/// The minute of `now`, as minutes since the epoch.
fn minute_of(now: DateTime<Local>) -> i64 {
    now.timestamp().div_euclid(60)
}

/// The start of the minute after `now`.
fn next_minute(now: DateTime<Local>) -> SystemTime {
    let start = now
        .with_second(0)
        .and_then(|now| now.with_nanosecond(0))
        .unwrap_or(now);
    SystemTime::from(start + chrono::Duration::minutes(1))
}

#[cfg(test)]
mod range_tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn today_is_read_only_once_there_is_access_and_the_calendars_loaded() {
        let now = Local
            .with_ymd_and_hms(2026, 1, 14, 11, 7, 0)
            .single()
            .unwrap_or_default();
        let day = now.date_naive();
        assert_eq!(
            today_range(Access::Granted, true, now),
            Some((day, day + Days::new(1)))
        );
        // Granted at once on attach, but the Calendars come later: a read now would hold none.
        assert_eq!(today_range(Access::Granted, false, now), None);
        assert_eq!(today_range(Access::Denied, true, now), None);
    }
}
