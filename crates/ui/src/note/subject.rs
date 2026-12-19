//! Whose Note the detail view shows. Uses no Rune.

use crate::agenda::Selected;
use crumble_eventkit::Event;
use crumble_notes::NoteId;
use std::rc::Rc;

/// The selected Agenda row: a Quick note, or an Event occurrence, which has one Note or none.
#[derive(Clone)]
pub(crate) enum Subject {
    QuickNote(NoteId),
    Event(Rc<Event>),
}

impl Subject {
    /// What the Agenda has selected.
    pub(crate) fn of(selected: &Selected) -> Subject {
        match selected {
            Selected::Event(event) => Subject::Event(event.clone()),
            Selected::QuickNote(id) => Subject::QuickNote(id.clone()),
        }
    }

    /// Whether `self` and `other` show the same Note: the same Quick note, or the same Event
    /// occurrence, found by its series UID and occurrence once it has a UID, as `Event::id`
    /// changes when the Event moves (ADR 0004).
    pub(crate) fn same(&self, other: &Subject) -> bool {
        match (self, other) {
            (Subject::QuickNote(a), Subject::QuickNote(b)) => a == b,
            (Subject::Event(a), Subject::Event(b)) if a.series_uid.is_some() => {
                a.series_uid == b.series_uid && a.occurrence == b.occurrence
            }
            (Subject::Event(a), Subject::Event(b)) => a.id == b.id,
            _ => false,
        }
    }

    /// The title field's placeholder while the Note has no title: the Event's title, or
    /// `Quick note`.
    pub(crate) fn placeholder(&self) -> String {
        match self {
            Subject::Event(event) => crate::event_details::title(event),
            Subject::QuickNote(_) => "Quick note".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, TimeZone};
    use crumble_eventkit::{Occurrence, When};

    fn event(id: &str, uid: Option<&str>, occurrence: Option<&str>, title: &str) -> Subject {
        let Some(start) = Local.with_ymd_and_hms(2026, 1, 14, 9, 0, 0).single() else {
            panic!("9:00 is not one local time");
        };
        Subject::Event(Rc::new(Event {
            id: id.into(),
            series_uid: uid.map(str::to_owned),
            occurrence: occurrence.map(|day| match day.parse() {
                Ok(day) => Occurrence::Day(day),
                Err(error) => panic!("{day}: {error}"),
            }),
            calendar_id: "cal".into(),
            title: title.into(),
            when: When::Timed {
                start,
                end: start + chrono::Duration::hours(1),
            },
            location: None,
            description: None,
            join: None,
            participants: Vec::new(),
        }))
    }

    #[test]
    fn an_event_that_moved_is_the_same_subject_by_series_uid_and_occurrence() {
        let before = event("a", Some("uid"), Some("2026-01-14"), "Standup");
        let moved = event("b", Some("uid"), Some("2026-01-14"), "Standup, moved");
        let other_day = event("c", Some("uid"), Some("2026-01-15"), "Standup");
        let other_series = event("d", Some("other"), Some("2026-01-14"), "Standup");
        assert!(before.same(&moved));
        assert!(!before.same(&other_day));
        assert!(!before.same(&other_series));
    }

    #[test]
    fn an_event_without_a_uid_is_found_by_its_id() {
        let a = event("a", None, None, "Lunch");
        assert!(a.same(&event("a", None, None, "Lunch, renamed")));
        assert!(!a.same(&event("b", None, None, "Lunch")));
    }

    #[test]
    fn a_quick_note_and_an_event_never_match_and_the_placeholders_differ() {
        let made = crumble_notes::Notes::in_memory().create(None, chrono::Utc::now());
        let Ok(made) = made else {
            panic!("make a Quick note");
        };
        let quick = Subject::QuickNote(made.id);
        let lunch = event("a", None, None, "Lunch");
        assert!(!quick.same(&lunch));
        assert_eq!(quick.placeholder(), "Quick note");
        assert_eq!(lunch.placeholder(), "Lunch");
        assert_eq!(event("a", None, None, "").placeholder(), "(No title)");
    }
}
