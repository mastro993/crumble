//! The Calendars popover: the Accounts the sidebar lists, shown or hidden from the rail. Its row
//! menu renames, colors and moves an Account.

mod account_row;
mod menu;
mod order;
mod state;
mod view;

use crate::account_color::channels;
use crate::crumble::Crumble;
use crumble_eventkit::Account;
use crumble_store::AccountColor;
use rune::{PointerPress, TextEdit};
use rune_kit::shell::{Reorder, ReorderLanding};
use rune_kit::{Hsv, MenuState};
use state::PopoverState;

pub(crate) use view::{overlay, rail_button};

/// Space between rows. The drag measures a row's pitch from it.
const ROW_GAP: f32 = 2.0;

/// What the popover shows, and the menu, Rename field and drag it holds open.
pub(crate) struct CalendarsPopover {
    pub(crate) state: PopoverState,
    reorder: Reorder,
    /// The row menu's open state, with the submenu it has open.
    menu: MenuState,
    /// The Account a row menu is open for, and where it opened.
    menu_for: Option<(String, PointerPress)>,
    /// The Account being renamed, and its field.
    renaming: Option<String>,
    rename_edit: TextEdit,
    /// The color the custom picker shows, and its hex field.
    custom: Hsv,
    custom_hex: TextEdit,
}

impl Default for CalendarsPopover {
    fn default() -> Self {
        Self {
            state: PopoverState::default(),
            reorder: Reorder::new().gap(ROW_GAP).landing(ReorderLanding::HalfRow),
            menu: MenuState::new(),
            menu_for: None,
            renaming: None,
            rename_edit: TextEdit::default(),
            custom: Hsv::from_srgb8([0, 0, 0]),
            custom_hex: TextEdit::default(),
        }
    }
}

impl CalendarsPopover {
    /// The popover open as a click on the rail button leaves it.
    pub(crate) fn pinned() -> Self {
        Self {
            state: PopoverState::pinned(),
            ..Self::default()
        }
    }

    /// Whether a row menu, a Rename field or a drag keeps the popover open.
    fn held(&self) -> bool {
        self.menu_for.is_some() || self.renaming.is_some() || self.reorder.dragging().is_some()
    }

    /// Re-reads what holds the popover open, after it ended.
    fn release(&mut self) {
        let held = self.held();
        self.state.settle(held);
    }
}

impl Crumble {
    /// A click, or Enter or Space, on the rail's Calendars button.
    pub(crate) fn popover_click_button(&mut self) {
        self.commit_rename();
        self.popover.state.click_button();
        self.popover.release();
    }

    /// The pointer rested on the rail's Calendars button, or left it.
    pub(crate) fn popover_hover_button(&mut self, over: bool) {
        let held = self.popover.held();
        self.popover.state.hover_button(over, held);
    }

    /// The pointer entered the open popover, or left it for the hover delay.
    pub(crate) fn popover_hover_surface(&mut self, over: bool) {
        let held = self.popover.held();
        self.popover.state.hover_surface(over, held);
    }

    /// Escape, or a press outside. A press away from a Rename field saves it, as leaving any
    /// field does; a row menu or a drag takes its own presses.
    pub(crate) fn popover_close(&mut self) {
        self.commit_rename();
        if !self.popover.held() {
            self.popover.state.press_outside();
        }
    }

    /// Drops what the popover holds open for an Account that EventKit no longer lists.
    pub(crate) fn prune_popover(&mut self) {
        let listed = |id: &str| self.calendars.accounts().iter().any(|a| a.id == id);
        if self
            .popover
            .renaming
            .as_deref()
            .is_some_and(|id| !listed(id))
        {
            self.popover.renaming = None;
        }
        if self
            .popover
            .menu_for
            .as_ref()
            .is_some_and(|(id, _)| !listed(id))
        {
            self.popover.menu_for = None;
            self.popover.menu.close();
        }
        self.popover.release();
    }

    /// Shows or hides the Account's Events, which the Calendar page reads again.
    pub(crate) fn toggle_account_shown(&mut self, id: &str) {
        self.store.toggle_account_hidden(id);
        self.refresh_events(false);
    }

    /// Moves the listed Account at `from` to `to`, among the Accounts the popover lists.
    pub(crate) fn move_listed_account(&mut self, from: usize, to: usize) {
        let accounts = self.calendars.accounts();
        let listed: Vec<String> = self
            .store
            .listed_accounts(accounts)
            .into_iter()
            .map(|account| account.id.clone())
            .collect();
        if let Some(order) = order::moved(listed, from, to) {
            self.store.set_listed_order(accounts, order);
        }
        self.popover.release();
    }

    /// Opens the row menu of Account `id` at `at`.
    pub(crate) fn open_account_menu(&mut self, id: &str, at: PointerPress) {
        // A Custom color is its own tone; a palette color shows its dark one.
        let srgb = self.store.account_color(id).tones().0;
        let hsv = Hsv::from_srgb8(channels(srgb));
        self.popover.custom = hsv;
        self.popover.custom_hex = TextEdit::new(hsv.hex());
        self.popover.menu_for = Some((id.to_owned(), at));
        self.popover.menu.open();
        self.popover.state.pin();
    }

    /// Closes the row menu.
    pub(crate) fn close_account_menu(&mut self) {
        self.popover.menu_for = None;
        self.popover.menu.close();
        self.popover.release();
    }

    /// Turns the row of Account `id` into a field holding its name, all selected.
    pub(crate) fn start_rename(&mut self, account: &Account) {
        let name = self.store.account_name(account).to_owned();
        let end = name.len();
        let mut edit = TextEdit::new(name);
        edit.set_selection(0, end);
        edit.focused = true;
        self.popover.rename_edit = edit;
        self.popover.renaming = Some(account.id.clone());
        self.close_account_menu();
    }

    /// Saves the Rename field as the Alias, and turns the row back.
    pub(crate) fn commit_rename(&mut self) {
        let Some(id) = self.popover.renaming.take() else {
            return;
        };
        let own = self
            .calendars
            .accounts()
            .iter()
            .find(|a| a.id == id)
            .map(|a| crumble_store::account_label(a).to_owned());
        if let Some(own) = own {
            let alias = self.popover.rename_edit.text.clone();
            self.store.set_account_alias(&id, &alias, &own);
            // Settings' Alias field follows what the popover saved.
            let saved = self.store.account_alias(&id).unwrap_or_default().to_owned();
            self.settings.alias_edit(&id).replace_text(saved);
        }
        self.popover.release();
    }

    /// Drops the Rename field without saving.
    pub(crate) fn cancel_rename(&mut self) {
        self.popover.renaming = None;
        self.popover.release();
    }

    /// Gives Account `id` `color`.
    pub(crate) fn set_account_color(&mut self, id: &str, color: AccountColor) {
        self.store.set_account_color(id, color);
    }
}
