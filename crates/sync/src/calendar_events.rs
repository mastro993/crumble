//! The Events of the dates the Calendar page shows.

use anyhow::Result;
use chrono::NaiveDate;
use crumble_calendar::local_midnight;
use crumble_eventkit::{self as eventkit, Event};
use rune_core::{Latest, Tracked, Waker};

/// What an Event read covers: a range of dates and the shown Calendars.
#[derive(Clone, PartialEq, Eq)]
struct EventsRead {
    first: NaiveDate,
    /// The day after the last.
    end: NaiveDate,
    calendar_ids: Vec<String>,
}

/// The Events of the dates on screen, read again when those dates, the shown Calendars, or
/// EventKit change.
#[derive(Default)]
pub struct CalendarEvents {
    events: Tracked<Vec<Event>>,
    /// The read the shown Events answer, or will once `read` lands.
    wanted: Option<EventsRead>,
    /// Whether this reads EventKit; fixtures hold their Events and ask for nothing.
    attached: bool,
    read: Latest<Result<Vec<Event>>>,
}

impl CalendarEvents {
    /// Already-read Events and no reader, for fixtures.
    pub fn fixture(events: Vec<Event>) -> Self {
        Self {
            events: events.into(),
            ..Self::default()
        }
    }

    /// Lets this read EventKit; `waker` runs `poll` on the window when a read lands.
    pub fn attach(&mut self, waker: Waker) {
        self.read.set_waker(waker);
        self.attached = true;
    }

    /// The Events last read.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Reads the Events from the first date of `range` up to the day before its end in
    /// `calendar_ids`, unless they are already read; `None` wants no Events. `force` reads
    /// again anyway, as after EventKit reports a change. A newer read replaces one in flight.
    /// Returns whether the shown Events changed at once, as when none are wanted.
    pub fn refresh(
        &mut self,
        range: Option<(NaiveDate, NaiveDate)>,
        calendar_ids: Vec<String>,
        force: bool,
    ) -> bool {
        if !self.attached {
            return false;
        }
        let wanted = range.map(|(first, end)| EventsRead {
            first,
            end,
            calendar_ids,
        });
        if !force && wanted == self.wanted {
            return false;
        }
        self.wanted.clone_from(&wanted);
        let Some((start, end, calendar_ids)) = wanted.and_then(|read| {
            Some((
                local_midnight(read.first)?,
                local_midnight(read.end)?,
                read.calendar_ids,
            ))
        }) else {
            self.read.cancel();
            let had = !self.events.is_empty();
            self.events.clear();
            return had;
        };
        // Apple advises reading off the main thread.
        self.read
            .request((), move |()| eventkit::events(start, end, &calendar_ids));
        false
    }

    /// Takes a landed read. True when the Events changed, so the window draws; false at rest.
    /// A failed read is logged and the last Events stay.
    pub fn poll(&mut self) -> bool {
        match self.read.take() {
            Some(Ok(events)) => {
                Tracked::set(&mut self.events, events);
                true
            }
            Some(Err(error)) => {
                eprintln!("Could not read events: {error}");
                false
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 7, day).unwrap_or_default()
    }

    #[test]
    fn a_fixture_holds_its_events_and_asks_for_nothing() {
        let mut events = CalendarEvents::fixture(Vec::new());
        assert!(!events.refresh(Some((day(6), day(13))), vec!["a".into()], true));
        assert!(!events.poll());
        assert!(events.events().is_empty());
    }
}
