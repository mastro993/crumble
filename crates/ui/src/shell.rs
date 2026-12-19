//! The shell: the page on screen and the in-memory history of pages visited.

mod chrome;
mod rail;
pub(crate) mod sidebar;
pub(crate) mod toast;

pub(crate) use chrome::view;

use crate::route::{History, Route};
use crate::transcription::ask::{ConsentAsk, ReplaceAsk};
use crumble_notes::NoteId;
use rune_kit::PaneState;

/// The context menu that is open, and where it opened.
pub(crate) enum OpenMenu {
    /// An Agenda row's, over its Note.
    AgendaRow {
        /// Key of the row it belongs to; focus returns there.
        row: String,
        note: NoteId,
        at: rune::PointerPress,
    },
    /// The shown Note's actions, below their button in the header.
    NoteActions,
}

/// The dialog that is open.
pub(crate) enum OpenDialog {
    /// Asks before deleting a Note.
    DeleteNote(NoteId),
    /// Asks before deleting a Note's Recording.
    DeleteRecording(NoteId),
    /// Asks before closing the window while a title or Memo cannot be saved.
    CloseWithoutSaving,
    /// Asks before sending Recordings to a remote Model.
    Consent(ConsentAsk),
    /// Asks before a new Transcript replaces a Note's.
    TranscribeAgain(ReplaceAsk),
    /// Asks before deleting the downloaded Local Model with this slug.
    DeleteLocalModel(String),
}

/// Which page shows, where Back and Forward lead, the sidebar the pages with one share, and the
/// menu and dialog that are open.
pub(crate) struct Shell {
    pub(crate) route: Route,
    history: History,
    /// Width and openness of the sidebar column, shared by the Agenda list and Settings. Only
    /// the Agenda page's toggle opens and closes it.
    pub(crate) sidebar: PaneState,
    /// Whether the sidebar's grip is held, for its highlight.
    pub(crate) sidebar_held: bool,
    pub(crate) menu: Option<OpenMenu>,
    pub(crate) dialog: Option<OpenDialog>,
    pub(crate) toast: Option<toast::Shown>,
}

impl Default for Shell {
    fn default() -> Self {
        Self {
            route: Route::default(),
            history: History::default(),
            sidebar: sidebar::pane(),
            sidebar_held: false,
            menu: None,
            dialog: None,
            toast: None,
        }
    }
}

impl Shell {
    /// Whether the page on screen has a sidebar that the toggle and `Cmd-B` open and close.
    pub(crate) fn has_sidebar(&self) -> bool {
        self.route == Route::Agenda
    }

    /// Whether the page on screen shows the sidebar column open: Settings always does, whatever
    /// the Agenda list's toggle left; the Agenda page while it is open.
    pub(crate) fn sidebar_shown(&self) -> bool {
        self.route == Route::Settings || self.sidebar.is_open()
    }

    /// Shows or hides the sidebar; does nothing on a page without a toggle.
    pub(crate) fn toggle_sidebar(&mut self) {
        if self.has_sidebar() {
            self.sidebar.toggle();
        }
    }

    /// Moves the sidebar's width by `delta`, within its limits.
    pub(crate) fn resize_sidebar_by(&mut self, delta: f32) {
        self.sidebar.set_width(self.sidebar.width() + delta);
    }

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
    fn the_sidebar_toggles_only_on_the_agenda_page() {
        let mut shell = Shell::default();
        shell.toggle_sidebar();
        assert!(shell.sidebar.is_open(), "Home has no sidebar to toggle");
        shell.navigate(Route::Agenda);
        shell.toggle_sidebar();
        assert!(!shell.sidebar.is_open());
        shell.navigate(Route::Calendar);
        shell.toggle_sidebar();
        assert!(
            !shell.sidebar.is_open(),
            "the Calendar page leaves it alone"
        );
        shell.navigate(Route::Agenda);
        shell.toggle_sidebar();
        assert!(shell.sidebar.is_open());
    }

    #[test]
    fn resizing_keeps_the_sidebar_between_240_and_480() {
        let mut shell = Shell::default();
        shell.resize_sidebar_by(-1000.0);
        assert_eq!(shell.sidebar.width(), 240.0);
        shell.resize_sidebar_by(8.0);
        assert_eq!(shell.sidebar.width(), 248.0);
        shell.resize_sidebar_by(1000.0);
        assert_eq!(shell.sidebar.width(), 480.0);
    }

    #[test]
    fn back_and_forward_with_no_history_stay_put() {
        let mut shell = Shell::default();
        shell.go_back();
        shell.go_forward();
        assert_eq!(shell.route, Route::Home);
    }
}
