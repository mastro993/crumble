//! Opening an Event in the Agenda page. A stand-in until the Agenda page is ported, which then
//! selects the Event's row and shows its Note: today it only opens the page.

use crate::crumble::Crumble;
use crate::route::Route;
use crumble_eventkit::Event;
use std::rc::Rc;

impl Crumble {
    /// Opens the Agenda page on `event`, and records the page left for Back.
    pub(crate) fn open_event(&mut self, _event: Rc<Event>) {
        self.shell.navigate(Route::Agenda);
    }
}
