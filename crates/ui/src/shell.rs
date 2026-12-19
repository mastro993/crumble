//! The shell: the page on screen and the in-memory history of pages visited.

mod chrome;
mod rail;

pub(crate) use chrome::view;

use crate::route::{History, Route};
use rune_kit::shell::PaneState;

/// The dialog that covers the window, if one is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OpenDialog {
    /// Asks before deleting the downloaded Local Model with this slug.
    DeleteLocalModel(String),
}

/// Which page shows, and where Back and Forward lead.
pub(crate) struct Shell {
    pub(crate) route: Route,
    history: History,
    /// The width and collapsed state of the sidebar the Agenda list and Settings share. Settings
    /// reads its width and never its collapsed state. Not saved across restarts.
    pub(crate) sidebar: PaneState,
    /// What the Settings handle drags: a copy of `sidebar` that is always open, so dragging it
    /// can never reopen a collapsed Agenda list. Its width goes back to `sidebar` as it changes.
    pub(crate) settings_handle: PaneState,
    /// The open dialog, shown over the whole window.
    pub(crate) dialog: Option<OpenDialog>,
}

impl Default for Shell {
    fn default() -> Self {
        Self {
            route: Route::default(),
            history: History::default(),
            sidebar: sidebar_pane(320.0),
            settings_handle: sidebar_pane(320.0),
            dialog: None,
        }
    }
}

/// A sidebar pane: 240 to 480 pt, never collapsed by dragging.
fn sidebar_pane(width: f32) -> PaneState {
    PaneState::new(width)
        .range(240.0, 480.0)
        .auto_collapse(false)
}

impl Shell {
    /// Opens `route` and records the current page for Back.
    pub(crate) fn navigate(&mut self, route: Route) {
        if self.route != route {
            self.history.push(std::mem::replace(&mut self.route, route));
            self.dialog = None;
        }
    }

    pub(crate) fn go_back(&mut self) {
        if let Some(route) = self.history.back(self.route.clone()) {
            self.route = route;
            self.dialog = None;
        }
    }

    pub(crate) fn go_forward(&mut self) {
        if let Some(route) = self.history.forward(self.route.clone()) {
            self.route = route;
            self.dialog = None;
        }
    }

    pub(crate) fn can_go_back(&self) -> bool {
        self.history.can_go_back()
    }

    pub(crate) fn can_go_forward(&self) -> bool {
        self.history.can_go_forward()
    }
}

#[cfg(test)]
mod tests {
    use super::{Route, Shell};

    #[test]
    fn the_app_starts_on_home_with_nowhere_to_go() {
        let shell = Shell::default();
        assert_eq!(shell.route, Route::Home);
        assert!(!shell.can_go_back() && !shell.can_go_forward());
    }

    #[test]
    fn a_rail_button_opens_its_page_and_back_returns() {
        let mut shell = Shell::default();
        shell.navigate(Route::Calendar);
        assert_eq!(shell.route, Route::Calendar);
        assert!(shell.can_go_back());
        shell.go_back();
        assert_eq!(shell.route, Route::Home);
        assert!(shell.can_go_forward());
        shell.go_forward();
        assert_eq!(shell.route, Route::Calendar);
    }

    #[test]
    fn opening_the_page_already_open_records_nothing() {
        let mut shell = Shell::default();
        shell.navigate(Route::Home);
        assert!(!shell.can_go_back());
    }

    #[test]
    fn back_and_forward_with_no_history_stay_put() {
        let mut shell = Shell::default();
        shell.go_back();
        shell.go_forward();
        assert_eq!(shell.route, Route::Home);
    }
}
