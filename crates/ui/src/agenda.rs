//! The Agenda page: today's upcoming and In progress Events, every other Event that has a Note,
//! and every Quick note, newest first, in a list that reads further into the past as it scrolls
//! toward its end. Selecting a row, or clicking an Event in the Calendar page, selects it, and
//! the Note detail shows beside the list.

pub(crate) mod menu;
mod now_line;
mod rows;
mod state;
mod view;

pub(crate) use state::{AgendaPage, Selected};
pub(crate) use view::{event_buttons, new_note_button, page, sidebar_toggle};
