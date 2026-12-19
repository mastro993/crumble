//! What a click on a Suggestion's notification does: opens the Event's page, and for Record
//! records its Note too.

use super::minute_of;
use crate::crumble::Crumble;
use crate::route::Route;
use chrono::{DateTime, Local, Utc};
use crumble_calendar::suggestions::find;
use crumble_eventkit::Event;
use crumble_notify::{Action, Response};
use rune::{AppHandle, Tx};
use std::rc::Rc;

impl Crumble {
    /// Hands each click on a Suggestion's notification to the window. Call it once before the
    /// app runs, so a click that launches Crumble is heard: the window runs it once it is up.
    pub fn hear_suggestion_clicks(handle: &AppHandle<Crumble>) {
        let handle = handle.clone();
        crumble_notify::set_handler(move |response| {
            handle.update(move |s: &mut Crumble, tx| s.open_suggestion(response, tx));
        });
    }

    /// Opens the page of the Event `response` names, and for Record records its Note unless a
    /// Recording runs or the Note has one. Before today's Events are first read, the click waits
    /// for them; an Event not among them then opens the Agenda page with nothing selected.
    pub(crate) fn open_suggestion(&mut self, response: Response, tx: &mut Tx) {
        let now: DateTime<Utc> = tx.wall_time().into();
        let Some(event) = self.suggested_event(&response.key) else {
            if self.suggestions.today_read {
                self.agenda.selected = None;
                self.shell.navigate(Route::Agenda);
            } else {
                let minute = minute_of(DateTime::<Local>::from(now));
                self.suggestions.pending = Some((response, minute));
            }
            return;
        };
        self.open_event(Rc::new(event));
        self.sync_note(now);
        if response.action == Action::Record {
            // The click is the user starting it.
            self.record_new_note(tx);
        }
    }

    /// Answers the click that waited for today's Events, once they are read, or after a minute
    /// when no read came. True when the page changed.
    pub(super) fn answer_pending(&mut self, minute: i64, tx: &mut Tx) -> bool {
        let Some((_, at)) = &self.suggestions.pending else {
            return false;
        };
        if !self.suggestions.today_read && minute <= *at {
            return false;
        }
        let Some((response, _)) = self.suggestions.pending.take() else {
            return false;
        };
        // Whatever came of the read, the click is not left waiting.
        self.suggestions.today_read = true;
        self.open_suggestion(response, tx);
        true
    }

    /// The Event a notification of `key` was posted for: among today's, or the debug sample.
    fn suggested_event(&self, key: &str) -> Option<Event> {
        let event = find(self.suggestions.today.events(), key).cloned();
        #[cfg(debug_assertions)]
        let event = event.or_else(|| {
            self.suggestions
                .sample
                .clone()
                .filter(|sample| crumble_calendar::suggestions::key(sample) == key)
        });
        event
    }
}
