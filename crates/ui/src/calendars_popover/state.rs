//! When the Calendars popover is open and why. Pure state: the view reports where the pointer
//! is, after the delays Rune applies (`El::hover_delays`), and what holds the popover open.

/// Whether the popover is open, and why.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PopoverState {
    open: bool,
    /// Opened by a click or a key, so it stays open after the pointer leaves.
    pinned: bool,
    /// Closed with Escape or a click while the pointer is over it; it stays closed until the
    /// pointer leaves.
    dismissed: bool,
    over_button: bool,
    over_surface: bool,
}

impl PopoverState {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// The popover as a click on the rail button left it, as the `calendars-popover` scene
    /// shows it.
    pub(crate) fn pinned() -> Self {
        Self {
            open: true,
            pinned: true,
            ..Self::default()
        }
    }

    /// The pointer has rested on the rail button, or left it, for the hover delay.
    pub(crate) fn hover_button(&mut self, over: bool, held: bool) {
        self.over_button = over;
        self.settle(held);
    }

    /// The pointer has entered the open popover, or left it for the hover delay.
    pub(crate) fn hover_surface(&mut self, over: bool, held: bool) {
        self.over_surface = over;
        self.settle(held);
    }

    /// A click, or Enter or Space, on the button: opens the popover pinned, pins one the pointer
    /// opened, or closes a pinned one.
    pub(crate) fn click_button(&mut self) {
        if self.open && !self.pinned {
            self.pinned = true;
            return;
        }
        self.open = !self.open;
        self.pinned = self.open;
        self.dismissed = !self.open;
    }

    /// Keeps an open popover open after the pointer leaves, as a row menu does: the menu's
    /// backdrop hides the pointer from the popover, so what it was over is not known afterwards.
    pub(crate) fn pin(&mut self) {
        self.pinned = self.open;
    }

    /// Escape, or a press outside the popover and the button.
    pub(crate) fn press_outside(&mut self) {
        self.open = false;
        self.pinned = false;
    }

    /// Follows what holds the popover open ending, or starting: a menu, a Rename field or a
    /// drag. A hold only keeps an open popover open.
    pub(crate) fn settle(&mut self, held: bool) {
        let over = self.over_button || (self.open && self.over_surface);
        if !over {
            self.dismissed = false;
        }
        let wanted = !self.dismissed && (self.pinned || over || (held && self.open));
        self.open = wanted;
        if !wanted {
            self.pinned = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PopoverState;

    #[test]
    fn it_opens_while_the_pointer_rests_on_the_button_and_closes_when_it_leaves() {
        let mut popover = PopoverState::default();
        popover.hover_button(true, false);
        assert!(popover.is_open());
        popover.hover_button(false, false);
        assert!(!popover.is_open());
    }

    #[test]
    fn the_pointer_can_cross_from_the_button_to_the_popover() {
        // The leave delay lets the pointer reach the popover first.
        let mut popover = PopoverState::default();
        popover.hover_button(true, false);
        popover.hover_surface(true, false);
        popover.hover_button(false, false);
        assert!(popover.is_open(), "the pointer is on the popover");
        popover.hover_surface(false, false);
        assert!(!popover.is_open());
    }

    #[test]
    fn a_click_pins_it_open_until_clicked_again() {
        let mut popover = PopoverState::default();
        popover.click_button();
        assert!(popover.is_open());
        popover.hover_button(true, false);
        popover.hover_button(false, false);
        assert!(popover.is_open(), "pinned by the click");
        popover.click_button();
        assert!(!popover.is_open());
    }

    #[test]
    fn clicking_it_closed_keeps_it_closed_while_the_pointer_stays() {
        let mut popover = PopoverState::default();
        popover.hover_button(true, false);
        popover.click_button();
        popover.click_button();
        assert!(!popover.is_open());
        popover.hover_button(true, false);
        assert!(!popover.is_open(), "dismissed until the pointer leaves");
        popover.hover_button(false, false);
        popover.hover_button(true, false);
        assert!(popover.is_open());
    }

    #[test]
    fn a_click_on_a_popover_the_pointer_opened_pins_it_instead_of_closing_it() {
        let mut popover = PopoverState::default();
        popover.hover_button(true, false);
        popover.click_button();
        assert!(popover.is_open());
        popover.hover_button(false, false);
        assert!(popover.is_open(), "pinned by the click");
    }

    #[test]
    fn closing_from_elsewhere_lets_the_next_hover_open_it_again() {
        let mut popover = PopoverState::pinned();
        popover.press_outside();
        assert!(!popover.is_open());
        popover.hover_button(true, false);
        assert!(popover.is_open());
    }

    #[test]
    fn a_pin_keeps_a_popover_the_pointer_opened_open_once_the_pointer_is_unknown() {
        let mut popover = PopoverState::default();
        popover.hover_button(true, false);
        popover.hover_button(false, true);
        popover.pin();
        popover.settle(false);
        assert!(popover.is_open());
    }

    #[test]
    fn a_menu_rename_or_drag_keeps_an_open_popover_open_but_never_opens_it() {
        let mut popover = PopoverState::default();
        popover.settle(true);
        assert!(!popover.is_open(), "a menu elsewhere must not open it");
        popover.hover_button(true, false);
        popover.hover_surface(true, true);
        popover.hover_button(false, true);
        popover.hover_surface(false, true);
        assert!(popover.is_open(), "held by a row's menu");
        popover.settle(false);
        assert!(!popover.is_open(), "closes when the hold ends");
    }

    #[test]
    fn a_press_outside_closes_a_pinned_popover() {
        let mut popover = PopoverState::pinned();
        popover.press_outside();
        assert!(!popover.is_open());
    }
}
