//! The Calendar page: the Period on screen, its Events, and the header controls that move it.

mod card;
mod chip;
mod grid;
mod hover;
mod month;
mod week;
mod year;

pub(crate) use card::overlay as card_overlay;

use crate::crumble::Crumble;
use crate::icons;
use crate::route::Route;
use chrono::{DateTime, Local, NaiveDate};
use crumble_calendar::{CalendarView, today};
use crumble_sync::CalendarEvents;
use crumble_theme::{CONTENT_PADDING, Surfaces, kit};
use rune::{Cx, El, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, SegmentedControl};
use std::time::SystemTime;

/// What the Calendar page shows.
pub(crate) struct CalendarPage {
    /// The Calendar view, saved so the page opens on it after a restart.
    pub(crate) view: CalendarView,
    /// The Focused date: the Period that holds it is the one on screen. Kept in memory only.
    pub(crate) focused: NaiveDate,
    /// The Events of the dates on screen, read by `crumble-sync`.
    pub(crate) events: CalendarEvents,
    /// Where Week view's hours were last scrolled to, so the page comes back where it was left.
    pub(crate) hours_scroll: f32,
    /// Which Event's details card is open, and the timers that open and close it.
    pub(crate) card: hover::CardHover,
}

impl CalendarPage {
    /// The page on the Period containing today in `view`, with Week view scrolled to the morning.
    pub(crate) fn new(view: CalendarView) -> Self {
        Self {
            view,
            focused: today(),
            events: CalendarEvents::default(),
            hours_scroll: week::OPENING_SCROLL,
            card: hover::CardHover::default(),
        }
    }
}

impl Crumble {
    /// Focuses the date of `now`. Only the Calendar page answers.
    pub fn calendar_today(&mut self, now: SystemTime) {
        self.focus_calendar(DateTime::<Local>::from(now).date_naive());
    }

    /// Moves the Focused date one Period back or forward. Only the Calendar page answers.
    pub fn calendar_step(&mut self, forward: bool) {
        let date = self.calendar.view.step(self.calendar.focused, forward);
        self.focus_calendar(date);
    }

    /// Shows `view` on the Period that holds the Focused date and saves it as the Calendar view
    /// the page opens on.
    pub(crate) fn show_calendar_view(&mut self, view: CalendarView) {
        self.store.set_calendar_view(view);
        self.calendar.view = view;
        self.close_card();
        self.refresh_events(false);
    }

    /// Opens `view` on the Period that holds `date`.
    pub(crate) fn open_period(&mut self, view: CalendarView, date: NaiveDate) {
        self.calendar.focused = date;
        self.show_calendar_view(view);
    }

    fn focus_calendar(&mut self, date: NaiveDate) {
        if self.shell.route == Route::Calendar && self.calendar.focused != date {
            self.calendar.focused = date;
            self.close_card();
            self.refresh_events(false);
        }
    }
}

/// The page: the Calendar view in the panel's padding.
pub(crate) fn page(s: &Crumble, cx: &mut Cx<Crumble>, ui: &Surfaces) -> El {
    let view = match s.calendar.view {
        CalendarView::Week => week::view(s, cx, ui),
        CalendarView::Month => month::view(s, cx, ui),
        CalendarView::Year => year::view(s, cx, ui),
    };
    row()
        .key("page-calendar")
        .w_full()
        .h_full()
        .padding(CONTENT_PADDING)
        .child(view)
}

/// The segmented Week | Month | Year switch, at the header's trailing end.
pub(crate) fn view_switch(s: &Crumble, ui: &Surfaces) -> El {
    let selected = CalendarView::ALL.iter().position(|v| *v == s.calendar.view);
    let mut switch = SegmentedControl::new(&CalendarView::ALL.map(CalendarView::label), selected)
        .as_tabs()
        .key("calendar-views")
        .label("Calendar view")
        .on_pick(|s: &mut Crumble, index, _| {
            if let Some(view) = CalendarView::ALL.get(index) {
                s.show_calendar_view(*view);
            }
        });
    for (i, view) in CalendarView::ALL.iter().enumerate() {
        switch = switch.segment_key(i, format!("calendar-view-{}", view.label().to_lowercase()));
    }
    switch.build(kit(ui.dark)).no_window_drag()
}

/// The Today button, while the Period on screen does not hold today.
pub(crate) fn today_button(s: &Crumble, cx: &Cx<Crumble>, ui: &Surfaces) -> Option<El> {
    let first_day = s.store.first_day_of_week();
    let CalendarPage { view, focused, .. } = s.calendar;
    let today = DateTime::<Local>::from(cx.wall_time()).date_naive();
    if view.contains(focused, today, first_day) {
        return None;
    }
    Some(
        Button::new("Today")
            .variant(ButtonVariant::Ghost)
            .on_press(|s: &mut Crumble, tx: &mut rune::Tx| s.calendar_today(tx.wall_time()))
            .build(kit(ui.dark))
            .key("calendar-today"),
    )
}

/// Previous, the Period's title and Next, as the header centres them.
pub(crate) fn period_nav(s: &Crumble, ui: &Surfaces) -> El {
    let k = kit(ui.dark);
    let step = |glyph, label: &'static str, forward| {
        IconButton::new(glyph)
            .variant(IconButtonVariant::GhostMuted)
            .label(label)
            .help(label)
            .side(28.0)
            .on_press(move |s: &mut Crumble| s.calendar_step(forward))
            .build(k)
            .key(if forward {
                "calendar-next"
            } else {
                "calendar-previous"
            })
    };
    let title = s
        .calendar
        .view
        .title(s.calendar.focused, s.store.first_day_of_week());
    row()
        .key("calendar-period")
        .center_y()
        .gap(8.0)
        .child(step(&icons::CHEVRON_LEFT, "Previous", false))
        .child(
            text(title)
                .key("calendar-title")
                .font(k.ty.ui_medium)
                .color(ui.ink),
        )
        .child(step(&icons::CHEVRON_RIGHT, "Next", true))
}

#[cfg(test)]
mod tests {
    use super::CalendarPage;
    use crate::fixture;
    use chrono::{Local, TimeZone};
    use crumble_calendar::CalendarView;

    #[test]
    fn the_picked_calendar_view_is_saved_and_the_page_opens_on_it_next_time() {
        let now = Local
            .with_ymd_and_hms(2026, 1, 14, 11, 7, 0)
            .single()
            .unwrap_or_else(Local::now);
        let mut state = fixture::state(now);
        assert_eq!(
            state.calendar.view,
            CalendarView::Month,
            "Month to begin with"
        );
        state.show_calendar_view(CalendarView::Year);
        assert_eq!(state.calendar.view, CalendarView::Year);
        assert_eq!(state.store.calendar_view(), CalendarView::Year);
        assert_eq!(
            CalendarPage::new(state.store.calendar_view()).view,
            CalendarView::Year
        );
    }
}
