//! What the Agenda page keeps: the Events and Quick notes read so far, the rows built from them,
//! the selection and the list's reading position. `poll` keeps it current while the page shows.

use crate::crumble::Crumble;
use crate::event_details::Details;
use crate::route::Route;
use chrono::{DateTime, Local, NaiveDate, Timelike, Utc};
use crumble_calendar::agenda::{self, QuickNote, Row, horizon};
use crumble_calendar::{events, local_midnight};
use crumble_eventkit::{Access, Event};
use crumble_notes::{Note, NoteId, Notes};
use crumble_sync::AgendaEvents;
use crumble_theme::Surfaces;
use rune::{Color, Selector, Tracked, Tx};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::SystemTime;

/// The list reads further back until it holds this many rows, enough to fill a tall window.
const MIN_ROWS: usize = 40;
/// Key of the scrolling list.
pub(crate) const LIST_KEY: &str = "agenda-list";

/// The selected row of the Agenda list.
pub(crate) enum Selected {
    Event(Rc<Event>),
    QuickNote(NoteId),
}

/// The Events and Quick notes read so far and the list showing them; kept in memory while the
/// app runs, so the Agenda reopens where it was left.
pub(crate) struct AgendaPage {
    pub(crate) events: AgendaEvents,
    /// The Quick notes of the days the Events cover, newest first.
    quick_notes: Tracked<Vec<Note>>,
    /// The ids of the Events read that have a Note.
    noted: Tracked<HashSet<String>>,
    pub(crate) selected: Option<Selected>,
    /// Whether the list still has to scroll the selected row into view, after an Event was
    /// opened from outside the list.
    reveal: bool,
    rows: Selector<Vec<Row>>,
    /// The rows the list shows.
    shown: Rc<Vec<Row>>,
    /// The minute the Notes were last read for, as minutes since the epoch.
    notes_read: Option<i64>,
    /// Set when a Note was made or deleted, so the Notes are read again.
    notes_stale: bool,
    /// Whether the list is scrolled near its end, so it reads further back.
    near_end: bool,
    /// Whether the list is scrolled away from its top.
    pub(crate) scrolled: bool,
    /// How far the list is scrolled, which it is put back to when the page opens again.
    pub(crate) offset: f32,
    /// Whether the first read landed on this poll, which fades the list in.
    pub(super) revealed: bool,
    /// Whether the pointer is on the Now line, which then shows the time.
    pub(crate) over_now: bool,
    /// The box of the selected Event that is open, if any.
    pub(crate) details: Option<Details>,
    /// The minute the rows were built for, which their progress and day labels read.
    pub(crate) at: DateTime<Local>,
}

impl Default for AgendaPage {
    fn default() -> Self {
        Self {
            events: AgendaEvents::default(),
            quick_notes: Tracked::default(),
            noted: Tracked::default(),
            selected: None,
            reveal: false,
            rows: Selector::new(),
            shown: Rc::default(),
            notes_read: None,
            notes_stale: true,
            near_end: false,
            scrolled: false,
            offset: 0.0,
            revealed: false,
            over_now: false,
            details: None,
            at: SystemTime::UNIX_EPOCH.into(),
        }
    }
}

impl AgendaPage {
    /// The rows the list shows.
    pub(crate) fn rows(&self) -> &Rc<Vec<Row>> {
        &self.shown
    }

    /// The Quick note `id`, if it is listed.
    pub(crate) fn quick_note(&self, id: &NoteId) -> Option<&Note> {
        self.quick_notes.iter().find(|note| &note.id == id)
    }

    /// The listed Quick note with the id `id`.
    pub(crate) fn rows_quick_note(&self, id: &str) -> Option<&Note> {
        self.quick_notes
            .iter()
            .find(|note| note.id.to_string() == id)
    }

    /// Whether the list shows no Event or Quick note, only Today's header and the Now line.
    pub(crate) fn is_alone(&self) -> bool {
        !self
            .shown
            .iter()
            .any(|row| matches!(row, Row::Event(_) | Row::Current(_) | Row::QuickNote(_)))
    }

    /// Whether `row` is the selected one.
    pub(crate) fn is_selected(&self, row: &Row) -> bool {
        match (&self.selected, row) {
            (Some(Selected::Event(selected)), Row::Event(event) | Row::Current(event)) => {
                selected.id == event.id
            }
            (Some(Selected::QuickNote(id)), Row::QuickNote(note)) => id.to_string() == note.id,
            _ => false,
        }
    }

    /// Selects `row`, unless it is a day header or a line.
    pub(crate) fn select(&mut self, row: &Row) {
        self.details = None;
        self.selected = match row {
            Row::Event(event) | Row::Current(event) => Some(Selected::Event(event.clone())),
            Row::QuickNote(listed) => self
                .rows_quick_note(&listed.id)
                .map(|note| Selected::QuickNote(note.id.clone())),
            _ => return,
        };
    }

    /// Takes the saved edits of the Quick note `note` into its listed copy, so a Note shown again
    /// is as it was left.
    pub(crate) fn note_changed(&mut self, note: &Note) {
        if let Some(index) = self
            .quick_notes
            .iter()
            .position(|listed| listed.id == note.id)
        {
            let mut quick = self.quick_notes.to_vec();
            quick[index].clone_from(note);
            Tracked::set(&mut self.quick_notes, quick);
        }
    }

    /// Lists the Quick note just made at the top and selects it.
    pub(crate) fn select_new_quick_note(&mut self, note: Note) {
        self.details = None;
        self.selected = Some(Selected::QuickNote(note.id.clone()));
        let mut quick = vec![note];
        quick.extend(self.quick_notes.iter().cloned());
        Tracked::set(&mut self.quick_notes, quick);
    }

    /// An Event's Note was made: which Events have a Note is read again.
    pub(crate) fn notes_changed(&mut self) {
        self.notes_stale = true;
    }

    /// Drops a deleted Quick note's row, and the selection when it was on it.
    pub(crate) fn note_deleted(&mut self, id: &NoteId) {
        if matches!(&self.selected, Some(Selected::QuickNote(selected)) if selected == id) {
            self.selected = None;
        }
        self.notes_stale = true;
    }

    /// Whether the list is scrolled near its end, and whether it is away from its top, as its
    /// scroll position reports.
    pub(crate) fn scrolled_to(&mut self, offset: f32, max: f32) -> bool {
        self.offset = offset;
        let (near_end, scrolled) = (near_end(offset, max), offset > 0.0);
        let changed = (near_end, scrolled) != (self.near_end, self.scrolled);
        (self.near_end, self.scrolled) = (near_end, scrolled);
        changed
    }

    /// Whether the first read landed since this was last asked; asking clears it.
    pub(crate) fn take_first_read(&mut self) -> bool {
        std::mem::take(&mut self.revealed)
    }

    /// Keeps the selection on the same row after the rows are built again: an Event is found
    /// again even after it moved, and one with no row, as one opened from the Calendar page
    /// outside the days read, stays as it was opened; a Quick note that is gone clears it.
    fn reselect(&mut self) {
        self.selected = match self.selected.take() {
            Some(Selected::Event(selected)) => {
                let listed: Vec<Rc<Event>> = self
                    .shown
                    .iter()
                    .filter_map(|row| match row {
                        Row::Event(event) | Row::Current(event) => Some(event.clone()),
                        _ => None,
                    })
                    .collect();
                let id = events::latest(&listed, &selected).id.clone();
                let event = listed.into_iter().find(|event| event.id == id);
                Some(Selected::Event(event.unwrap_or(selected)))
            }
            Some(Selected::QuickNote(id)) => self
                .quick_note(&id)
                .is_some()
                .then_some(Selected::QuickNote(id)),
            None => None,
        };
    }

    /// The key of the selected row's element, which is also its key in the list.
    pub(crate) fn selected_key(&self) -> Option<String> {
        self.shown
            .iter()
            .find(|row| self.is_selected(row))
            .and_then(super::rows::key)
    }

    /// Reads the Quick notes and which Events have a Note, as of `now`; a failed read is
    /// logged and the last ones stay.
    fn read_notes(&mut self, notes: &mut Notes, now: DateTime<Local>) {
        let today = now.date_naive();
        let from = self.events.span().map_or(today, |span| span.from);
        if let Some(quick) = read_quick_notes(notes, from, today) {
            Tracked::set(&mut self.quick_notes, quick);
        }
        match notes.noted(self.events.events().iter().map(|event| &**event)) {
            Ok(noted) => {
                Tracked::set(&mut self.noted, noted);
            }
            Err(error) => eprintln!("Could not read which Events have a Note: {error}"),
        }
        self.notes_read = Some(minute_of(now));
        self.notes_stale = false;
    }

    /// Builds the rows again when what they read changed or the minute turned, so Events move
    /// below now as they start and leave as they end without a Note, and keeps the selection on
    /// its row. True when the rows changed.
    fn rebuild(&mut self, now: DateTime<Local>) -> bool {
        let today = now.date_naive();
        let from = self.events.span().map_or(today, |span| span.from);
        let end = !self.events.reading() && from <= horizon(today);
        let (events, noted, quick_notes) = (&self.events, &self.noted, &self.quick_notes);
        let rows = self.rows.get_or_compute((minute_of(now), from, end), || {
            // Read inside, so the cached rows are built again when the Quick notes change.
            let quick: Vec<Rc<QuickNote>> = quick_notes
                .iter()
                .map(|note| {
                    Rc::new(QuickNote {
                        id: note.id.to_string(),
                        at: note.listed_at().with_timezone(&Local),
                        label: quick_note_label(note),
                    })
                })
                .collect();
            let noted = |event: &Event| noted.contains(&event.id);
            agenda::rows(events.events(), &quick, noted, now, from, end)
        });
        if Rc::ptr_eq(&rows, &self.shown) {
            return false;
        }
        self.shown = rows;
        self.at = now;
        self.reselect();
        true
    }

    /// The scroll-in-view request of an opened Event, once its row exists and the first read
    /// has landed; an Event with no row gives up.
    fn reveal_request(&mut self, tx: &mut Tx) {
        if !self.reveal || self.events.first_read_pending() {
            return;
        }
        self.reveal = false;
        if let Some(key) = self.selected_key() {
            tx.scroll_into_view_in(LIST_KEY, key);
        }
    }
}

impl Crumble {
    /// Opens the Agenda page on `event`: selects it, scrolls its row into view and records the
    /// page left for Back.
    pub fn open_event(&mut self, event: Rc<Event>) {
        self.agenda.selected = Some(Selected::Event(event));
        self.agenda.details = None;
        self.agenda.reveal = true;
        self.shell.navigate(Route::Agenda);
    }

    /// The color of the Account that owns `calendar_id`, in the appearance `ui` is for; `None`
    /// when the Calendar is gone.
    pub(crate) fn calendar_color(&self, calendar_id: &str, ui: &Surfaces) -> Option<Color> {
        let calendar = self
            .calendars
            .calendars()
            .iter()
            .find(|c| c.id == calendar_id)?;
        let (dark, light) = self.store.account_color(&calendar.account_id).tones();
        Some(Color::srgb(if ui.dark { dark } else { light }))
    }

    /// Selects `row`; the Note detail view (see the Notes page) reads the selection.
    pub(crate) fn select_agenda_row(&mut self, row: &Row) {
        self.agenda.select(row);
    }

    /// Keeps the Agenda current while it shows: reads it the first time, again after the day,
    /// the shown Calendars or an EventKit change, and further back near the end of the list.
    /// True when something drawn changed.
    pub(crate) fn poll_agenda(&mut self, now: DateTime<Local>, tx: &mut Tx) -> bool {
        let was_pending = self.agenda.events.first_read_pending();
        let mut changed = self.agenda.events.poll();
        if was_pending && !self.agenda.events.first_read_pending() {
            self.agenda.revealed = true;
        }
        if self.shell.route != Route::Agenda {
            // Off the page nothing is under the pointer.
            self.agenda.over_now = false;
            return changed;
        }
        if self.calendars.access() != Access::Granted {
            // The rows are gone, so is their selection.
            let had = self.agenda.selected.take().is_some() || !self.agenda.shown.is_empty();
            self.agenda.shown = Rc::default();
            return changed || had;
        }
        let ids = self.store.shown_calendar_ids(self.calendars.calendars());
        let wants_more = self.agenda.shown.len() < MIN_ROWS || self.agenda.near_end;
        self.agenda
            .events
            .read_next(now.date_naive(), ids, wants_more);
        if changed || self.agenda.notes_stale || self.agenda.notes_read != Some(minute_of(now)) {
            self.agenda.read_notes(&mut self.notes, now);
        }
        changed |= self.agenda.rebuild(now);
        self.agenda.reveal_request(tx);
        changed
    }
}

/// The minute of `now`, as minutes since the epoch.
fn minute_of(now: DateTime<Local>) -> i64 {
    now.with_second(0)
        .and_then(|now| now.with_nanosecond(0))
        .unwrap_or(now)
        .timestamp()
        / 60
}

/// Whether a list scrolled to `offset` of at most `max` points is near its end: about twenty
/// rows from it.
fn near_end(offset: f32, max: f32) -> bool {
    /// Twenty rows of an Event's height.
    const PREFETCH: f32 = 20.0 * super::rows::EVENT_HEIGHT;
    max - offset <= PREFETCH
}

/// The Quick notes listed from `from` through `today`, newest first; `None` when they cannot be
/// read, which is logged, so the listed ones stay.
fn read_quick_notes(notes: &mut Notes, from: NaiveDate, today: NaiveDate) -> Option<Vec<Note>> {
    let start = |day: NaiveDate| local_midnight(day).map(|start| start.with_timezone(&Utc));
    let (Some(from), Some(to)) = (start(from), today.succ_opt().and_then(start)) else {
        return Some(Vec::new());
    };
    notes
        .quick_notes(from..to)
        .inspect_err(|error| eprintln!("Could not read the Quick notes: {error}"))
        .ok()
}

/// A Quick note's title, or `Quick note` when it has none.
fn quick_note_label(note: &Note) -> String {
    note.title
        .clone()
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| "Quick note".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_near_its_end_within_twenty_rows_of_it() {
        assert!(near_end(9_000.0, 9_500.0));
        assert!(near_end(0.0, 500.0), "a short list is always near its end");
        assert!(!near_end(100.0, 9_500.0));
    }

    #[test]
    fn scrolling_reports_only_what_changed() {
        let mut page = AgendaPage::default();
        assert!(!page.scrolled_to(0.0, 100_000.0));
        assert!(page.scrolled_to(10.0, 100_000.0));
        assert!(page.scrolled);
        assert!(
            !page.scrolled_to(20.0, 100_000.0),
            "still scrolled, still far"
        );
        assert!(page.scrolled_to(99_900.0, 100_000.0));
        assert!(page.near_end);
    }

    #[test]
    fn a_quick_note_is_labelled_by_its_title_else_quick_note() {
        let made = match Notes::in_memory().create(None, Utc::now()) {
            Ok(made) => made,
            Err(error) => panic!("make a Quick note: {error}"),
        };
        let note = |title: Option<&str>| Note {
            title: title.map(str::to_owned),
            ..made.clone()
        };
        assert_eq!(quick_note_label(&note(Some("Kickoff"))), "Kickoff");
        assert_eq!(quick_note_label(&note(Some("  "))), "Quick note");
        assert_eq!(quick_note_label(&note(None)), "Quick note");
    }
}
