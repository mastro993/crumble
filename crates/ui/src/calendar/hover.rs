//! When an Event's details card is open: the pointer rests on its chip for 500 ms to open it,
//! and leaving the chip and the card for 150 ms closes it, so the pointer can cross the gap to
//! the card. One timer machine per chip the pointer is on, so a chip the pointer passes over on
//! its way to the card neither closes the card nor opens its own at once.

use rune_kit::headless::{TooltipEvent, TooltipPhase, TooltipState};

/// How long the pointer rests on a chip before its card opens, in seconds.
const OPEN_DELAY: f64 = 0.5;
/// How long the pointer is off the chip and the card before the card closes, in seconds.
const CLOSE_DELAY: f64 = 0.15;

/// Hover timers for the chips of one page, keyed by the chip's element key. Times are seconds on
/// one monotonic clock, which the caller supplies.
#[derive(Default)]
pub(crate) struct CardHover {
    chips: Vec<(String, TooltipState)>,
}

fn machine() -> TooltipState {
    TooltipState::new(OPEN_DELAY, CLOSE_DELAY)
        .skip_delay(0.0)
        .open_on_focus(false)
        .interactive(true)
        .dismiss_on_press(false)
}

impl CardHover {
    /// The key of the chip whose card is open, if any.
    pub(crate) fn open(&self) -> Option<&str> {
        self.chips
            .iter()
            .find(|(_, chip)| chip.is_open())
            .map(|(key, _)| key.as_str())
    }

    /// The pointer entered (`over`) or left the chip keyed `key`. A leave from a chip nobody
    /// entered, as a chip that was drawn again, changes nothing.
    pub(crate) fn chip(&mut self, key: &str, over: bool, now: f64) {
        let at = self.chips.iter().position(|(chip, _)| chip == key);
        let at = match (at, over) {
            (Some(at), _) => at,
            (None, true) => {
                self.chips.push((key.to_owned(), machine()));
                self.chips.len() - 1
            }
            (None, false) => return,
        };
        let _ = self.chips[at].1.step(if over {
            TooltipEvent::TriggerEnter { now }
        } else {
            TooltipEvent::TriggerLeave { now }
        });
        self.forget_closed();
    }

    /// The pointer entered (`over`) or left the open card.
    pub(crate) fn card(&mut self, over: bool, now: f64) {
        let Some((_, open)) = self.chips.iter_mut().find(|(_, chip)| chip.is_open()) else {
            return;
        };
        let _ = open.step(if over {
            TooltipEvent::ContentEnter { now }
        } else {
            TooltipEvent::ContentLeave { now }
        });
        self.forget_closed();
    }

    /// Moves every timer to `now`. True when the open card changed.
    pub(crate) fn tick(&mut self, now: f64) -> bool {
        let before = self.open().map(str::to_owned);
        for (_, chip) in &mut self.chips {
            let _ = chip.step(TooltipEvent::Tick { now });
        }
        self.forget_closed();
        before.as_deref() != self.open()
    }

    /// Opens the card of the chip keyed `key` at once, as when a scene shows it.
    pub(crate) fn show(&mut self, key: &str) {
        self.reset();
        self.chip(key, true, 0.0);
        self.tick(OPEN_DELAY);
    }

    /// When the next timer is due.
    pub(crate) fn next_due(&self) -> Option<f64> {
        self.chips
            .iter()
            .filter_map(|(_, chip)| chip.next_due())
            .reduce(f64::min)
    }

    /// Closes the card and forgets every chip, as when the Events on screen change.
    pub(crate) fn reset(&mut self) {
        self.chips.clear();
    }

    fn forget_closed(&mut self) {
        self.chips
            .retain(|(_, chip)| chip.phase() != TooltipPhase::Closed);
    }
}

#[cfg(test)]
mod tests {
    use super::CardHover;

    fn resting(key: &str) -> CardHover {
        let mut hover = CardHover::default();
        hover.chip(key, true, 0.0);
        hover.tick(0.5);
        hover
    }

    #[test]
    fn the_card_opens_after_the_pointer_rests_on_a_chip_for_500_ms() {
        let mut hover = CardHover::default();
        hover.chip("a", true, 10.0);
        assert!(!hover.tick(10.49));
        assert_eq!(hover.open(), None);
        assert!(hover.tick(10.5), "the open card changed");
        assert_eq!(hover.open(), Some("a"));
    }

    #[test]
    fn leaving_before_the_delay_opens_nothing() {
        let mut hover = CardHover::default();
        hover.chip("a", true, 0.0);
        hover.chip("a", false, 0.3);
        hover.tick(1.0);
        assert_eq!(hover.open(), None);
        assert_eq!(hover.next_due(), None);
    }

    #[test]
    fn the_card_closes_150_ms_after_the_pointer_leaves_the_chip() {
        let mut hover = resting("a");
        hover.chip("a", false, 2.0);
        assert!(!hover.tick(2.14));
        assert_eq!(hover.open(), Some("a"));
        assert!(
            hover
                .next_due()
                .is_some_and(|due| (due - 2.15).abs() < 1e-9)
        );
        assert!(hover.tick(2.15));
        assert_eq!(hover.open(), None);
    }

    #[test]
    fn crossing_the_gap_to_the_card_keeps_it_open_and_leaving_the_card_closes_it_after_150_ms() {
        let mut hover = resting("a");
        hover.chip("a", false, 2.0);
        hover.card(true, 2.1);
        assert!(!hover.tick(2.2), "the card holds it open");
        hover.card(false, 3.0);
        assert!(!hover.tick(3.1));
        assert!(hover.tick(3.15));
    }

    #[test]
    fn coming_back_to_the_chip_cancels_the_close() {
        let mut hover = resting("a");
        hover.chip("a", false, 2.0);
        hover.chip("a", true, 2.1);
        assert!(!hover.tick(2.2));
        assert_eq!(hover.open(), Some("a"));
    }

    #[test]
    fn a_chip_on_the_way_to_the_card_leaves_the_card_open_for_its_own_150_ms_and_waits_500_ms_itself()
     {
        let mut hover = resting("a");
        hover.chip("a", false, 2.0);
        hover.chip("b", true, 2.0);
        assert!(!hover.tick(2.1), "not reset: the card of a stays");
        assert_eq!(hover.open(), Some("a"));
        assert!(hover.tick(2.15), "a closes on its own timer");
        assert_eq!(hover.open(), None);
        assert!(
            hover.tick(2.5),
            "b opens 500 ms after the pointer entered it"
        );
        assert_eq!(hover.open(), Some("b"));
    }

    #[test]
    fn a_leave_from_a_chip_nobody_entered_changes_nothing() {
        let mut hover = resting("a");
        hover.chip("gone", false, 2.0);
        assert_eq!(hover.open(), Some("a"));
    }

    #[test]
    fn reset_closes_the_card_and_drops_the_timers() {
        let mut hover = resting("a");
        hover.reset();
        assert_eq!(hover.open(), None);
        assert_eq!(hover.next_due(), None);
    }
}
