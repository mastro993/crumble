//! The Events the Agenda page lists, read further into the past as the list wants more.

use anyhow::Result;
use chrono::{Local, NaiveDate};
use crumble_calendar::agenda::{self, Span};
use crumble_calendar::local_midnight;
use crumble_eventkit::{self as eventkit, Event};
use rune_core::{Latest, Tracked, Waker};
use std::collections::HashSet;
use std::rc::Rc;

/// What a landed read says about the Events it was asked for.
struct Landed {
    older: bool,
    events: Vec<Event>,
}

/// The Events read so far for the Agenda and the days they cover; kept in memory while the app
/// runs, so the Agenda reopens where it was left.
#[derive(Default)]
pub struct AgendaEvents {
    events: Tracked<Vec<Rc<Event>>>,
    /// The days `events` cover once the read under way lands; `None` before the first read.
    span: Option<Span>,
    /// Set when EventKit reports a change, so the covered days are read again.
    stale: bool,
    reading: bool,
    /// Whether this reads EventKit; fixtures hold their Events and ask for nothing.
    attached: bool,
    /// The read in flight, with the span it replaced so a failure can put it back.
    read: Latest<Result<Landed>>,
    previous: Option<Span>,
    /// The span and kind of the read in flight.
    requested: Option<(Span, bool)>,
    /// The last read that failed and whether it was older; it is not tried again until
    /// EventKit reports a change or another read is wanted.
    failed: Option<(Span, bool)>,
    /// Whether a read has landed since the last EventKit change.
    read_once: bool,
    /// Set when a read further back added Events, until [`Self::take_older_read`].
    older_read: bool,
}

impl AgendaEvents {
    /// Already-read Events covering `span` and no reader, for fixtures.
    pub fn fixture(events: Vec<Event>, span: Span) -> Self {
        Self {
            events: events.into_iter().map(Rc::new).collect(),
            span: Some(span),
            read_once: true,
            ..Self::default()
        }
    }

    /// Lets this read EventKit; `waker` runs `poll` on the window when a read lands.
    pub fn attach(&mut self, waker: Waker) {
        self.read.set_waker(waker);
        self.attached = true;
    }

    /// The Events read so far, newest first.
    pub fn events(&self) -> &[Rc<Event>] {
        &self.events
    }

    /// The days the Events cover, or will once the read under way lands; `None` before the
    /// first read.
    pub fn span(&self) -> Option<&Span> {
        self.span.as_ref()
    }

    /// Whether a read is under way.
    pub fn reading(&self) -> bool {
        self.reading
    }

    /// Whether nothing is read yet: no read has landed, and none has failed since the last
    /// EventKit change.
    pub fn first_read_pending(&self) -> bool {
        !self.read_once && self.failed.is_none()
    }

    /// Reads the covered days again the next time a read is asked for.
    pub fn mark_stale(&mut self) {
        self.stale = true;
        self.failed = None;
    }

    /// Whether a read further back added Events since this was last asked; asking clears it.
    pub fn take_older_read(&mut self) -> bool {
        std::mem::take(&mut self.older_read)
    }

    /// Starts the read [`agenda::next_read`] asks for on `today` in `calendar_ids`, unless it is
    /// the one that last failed; `wants_more` says the list is short or scrolled near its end.
    pub fn read_next(&mut self, today: NaiveDate, calendar_ids: Vec<String>, wants_more: bool) {
        if !self.attached {
            return;
        }
        let wanted = agenda::next_read(
            self.span.as_ref(),
            self.stale,
            self.reading,
            wants_more,
            today,
            calendar_ids,
        );
        if let Some((span, older)) = wanted.filter(|wanted| self.failed.as_ref() != Some(wanted)) {
            self.stale = false;
            self.read(span, older);
        }
    }

    /// Starts reading `span`; `older` adds its Events to those already read instead of
    /// replacing them.
    fn read(&mut self, span: Span, older: bool) {
        // A read that supersedes one under way keeps the span the first one replaced as the
        // one to fall back to.
        if !self.reading {
            self.previous.clone_from(&self.span);
        }
        let covered = self.span.replace(span.clone());
        self.reading = true;
        self.requested = Some((span.clone(), older));
        // An older read covers only the days before those already read.
        let to = match &covered {
            Some(covered) if older => covered.from,
            _ => span.to,
        };
        // Apple advises reading off the main thread.
        self.read.request((), move |()| {
            read_span(span.from, to, &span.calendar_ids).map(|events| Landed { older, events })
        });
    }

    /// Takes a landed read. True when the Events or the covered days changed, so the window
    /// draws; false at rest. A failed read is logged, and the last Events and the days they
    /// cover stay.
    pub fn poll(&mut self) -> bool {
        let Some(result) = self.read.take() else {
            return false;
        };
        self.reading = false;
        match result {
            Ok(Landed { older, mut events }) => {
                self.failed = None;
                self.read_once = true;
                if older {
                    // A long In progress Event was read with Today already.
                    let known: HashSet<&str> =
                        self.events.iter().map(|event| event.id.as_str()).collect();
                    events.retain(|event| !known.contains(event.id.as_str()));
                    self.older_read |= !events.is_empty();
                    self.events.extend(events.into_iter().map(Rc::new));
                } else {
                    Tracked::set(&mut self.events, events.into_iter().map(Rc::new).collect());
                }
            }
            Err(error) => {
                eprintln!("Could not read the Agenda: {error}");
                self.span = self.previous.take();
                self.failed = self.requested.take();
            }
        }
        true
    }
}

/// The Events starting from `from` up to the day before `to`, read in the pieces EventKit
/// accepts and kept as [`agenda::span_events`] says.
fn read_span(from: NaiveDate, to: NaiveDate, ids: &[String]) -> Result<Vec<Event>> {
    let now = Local::now();
    let mut pieces = Vec::new();
    for piece in agenda::read_pieces(from, to) {
        if let (Some(start), Some(stop)) = (local_midnight(piece.start), local_midnight(piece.end))
        {
            let read = eventkit::events(start, stop, ids)?;
            pieces.push((piece, read));
        }
    }
    Ok(agenda::span_events(pieces, now))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 7, 8).unwrap_or_default()
    }

    #[test]
    fn a_fixture_has_read_and_polls_quietly() {
        let span = Span {
            from: today(),
            to: today(),
            calendar_ids: Vec::new(),
        };
        let mut agenda = AgendaEvents::fixture(Vec::new(), span.clone());
        assert!(!agenda.first_read_pending());
        assert_eq!(agenda.span(), Some(&span));
        assert!(!agenda.poll());
        assert!(!agenda.take_older_read());
    }

    #[test]
    fn an_unattached_agenda_asks_for_no_read() {
        let mut agenda = AgendaEvents::default();
        agenda.read_next(today(), vec!["a".into()], true);
        assert!(agenda.span().is_none());
        assert!(!agenda.reading());
        assert!(agenda.first_read_pending());
    }
}
