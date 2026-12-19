//! The details card of the Event under a resting pointer: opened by the hover timers in
//! [`super::hover`], drawn by rune-kit's `HoverCard` over the whole window, beside the chip it
//! belongs to.

use super::chip;
use crate::crumble::Crumble;
use crate::event_details;
use crate::route::Route;
use chrono::{DateTime, Local};
use crumble_calendar::CalendarView;
use crumble_theme::Surfaces;
use rune::{Cx, El, Tx, WakeKey, col};
use rune_kit::{HoverCard, Kit, Placement};
use std::rc::Rc;

/// The wake that closes or opens the card when its timer is due.
const CARD_WAKE: WakeKey = WakeKey::new(0x00ca_1d01);

impl Crumble {
    /// The pointer entered or left the chip keyed `key`.
    pub(crate) fn card_chip(&mut self, key: &str, over: bool, tx: &mut Tx) {
        let before = self.calendar.card.open().map(str::to_owned);
        self.calendar.card.chip(key, over, tx.clock());
        self.arm_card(before, tx);
    }

    /// The pointer entered or left the open card.
    pub(crate) fn card_content(&mut self, over: bool, tx: &mut Tx) {
        let before = self.calendar.card.open().map(str::to_owned);
        self.calendar.card.card(over, tx.clock());
        self.arm_card(before, tx);
    }

    /// Moves the card's timers to `clock`. True when the card opened or closed.
    pub(crate) fn poll_card(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = self.calendar.card.tick(clock);
        // Events read again can leave the card's Event behind, and a page other than the
        // Calendar's has no chip for the pointer to leave.
        let gone = self.shell.route != Route::Calendar || self.open_card_event().is_none();
        if gone && self.calendar.card.open().is_some() {
            self.close_card();
            changed = true;
        }
        self.arm_wake(tx);
        changed
    }

    /// The Event of the open card, while it is still on screen.
    fn open_card_event(&self) -> Option<&crumble_eventkit::Event> {
        let id = chip::event_id(self.calendar.card.open()?)?;
        self.calendar.events.events().iter().find(|e| e.id == id)
    }

    /// Opens the card of the Event `id` on the Focused date at once, as a scene shows it.
    pub(crate) fn show_card(&mut self, id: &str) {
        let view = match self.calendar.view {
            CalendarView::Week => "week",
            CalendarView::Month => "month",
            CalendarView::Year => return,
        };
        let key = chip::key(view, self.calendar.focused, id);
        self.calendar.card.show(&key);
    }

    /// Closes the card, as when the Events on screen change.
    pub(crate) fn close_card(&mut self) {
        self.calendar.card.reset();
    }

    /// Wakes `poll` for the next timer. A handler that changed nothing drawn skips the rebuild.
    fn arm_card(&self, was_open: Option<String>, tx: &mut Tx) {
        self.arm_wake(tx);
        if was_open.as_deref() == self.calendar.card.open() {
            tx.live_only();
        }
    }

    /// Wakes `poll` when the next timer is due, or cancels the wake when none is.
    fn arm_wake(&self, tx: &mut Tx) {
        match self.calendar.card.next_due() {
            Some(due) => tx.wake_at_key(CARD_WAKE, due),
            None => tx.cancel_wake(CARD_WAKE),
        }
    }

    /// Opens the Event of the chip keyed by its Event id in the Agenda page.
    pub(crate) fn open_calendar_event(&mut self, id: &str) {
        let found = self.calendar.events.events().iter().find(|e| e.id == id);
        if let Some(event) = found.cloned() {
            self.close_card();
            self.open_event(Rc::new(event));
        }
    }
}

/// The open card over the window, pushed to `layer`, if the pointer has rested on a chip whose
/// Event is still on screen.
pub(crate) fn overlay(s: &Crumble, cx: &Cx<Crumble>, ui: &Surfaces, k: &Kit, layer: &mut Vec<El>) {
    let (Some(key), Some(event)) = (s.calendar.card.open(), s.open_card_event()) else {
        return;
    };
    let now: DateTime<Local> = cx.wall_time().into();
    HoverCard::new("event")
        .anchor_key(key)
        .placement(Placement::RightStart)
        .width(event_details::CARD_WIDTH + 2.0 * (CARD_PADDING + KIT_PADDING))
        .on_hover_tx(|s: &mut Crumble, over, tx: &mut Tx| s.card_content(over, tx))
        .child(
            col()
                .padding(CARD_PADDING)
                .child(event_details::card(event, now, ui, k)),
        )
        .open(true)
        .build_overlay(k, layer);
}

/// Space rune-kit's hover card keeps around its body, inside the width it is given.
const KIT_PADDING: f32 = 4.0;
/// Space around the card's content, on top of the kit's: 16 pt in all.
const CARD_PADDING: f32 = 12.0;
