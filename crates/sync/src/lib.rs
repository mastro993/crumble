//! What Crumble reads from EventKit while it runs, held in plain structs the window state owns
//! (ADR 0012).
//!
//! Reads run on Rune's task pool through `rune_core::Latest`, and `poll` takes the answers on
//! the UI thread. A value built with `new` or `fixture` has no reader: it holds data and
//! never touches EventKit. The live app calls `attach` after the first frame.
//!
//! Only this crate calls EventKit's read and watch functions.

mod agenda_events;
mod calendar_events;
mod calendar_sync;

pub use agenda_events::AgendaEvents;
pub use calendar_events::CalendarEvents;
pub use calendar_sync::{CalendarSync, Polled};
