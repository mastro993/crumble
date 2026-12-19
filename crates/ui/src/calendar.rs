//! The Calendar page: the Period on screen, its Events, and the header controls that move it.

mod week;

use crate::crumble::Crumble;
use crate::icons;
use crate::route::Route;
use chrono::{DateTime, Local, NaiveDate};
use crumble_calendar::{CalendarView, today};
use crumble_sync::CalendarEvents;
use crumble_theme::{CONTENT_PADDING, Surfaces, kit};
use rune::{Cx, El, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant};
use std::cell::Cell;
use std::rc::Rc;
use std::time::SystemTime;

/// What the Calendar page shows.
pub(crate) struct CalendarPage {
    /// The Calendar view. Only Week is ported, so this stays `Week` for now.
    pub(crate) view: CalendarView,
    /// The Focused date: the Period that holds it is the one on screen. Kept in memory only.
    pub(crate) focused: NaiveDate,
    /// The Events of the dates on screen, read by `crumble-sync`.
    pub(crate) events: CalendarEvents,
    /// Where Week view's hours were last scrolled to, so the page comes back where it was left.
    hours_scroll: Rc<Cell<f32>>,
}

impl CalendarPage {
    /// The page on the Week containing today, scrolled to the morning.
    pub(crate) fn new() -> Self {
        Self {
            view: CalendarView::Week,
            focused: today(),
            events: CalendarEvents::default(),
            hours_scroll: Rc::new(Cell::new(week::OPENING_SCROLL)),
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

    fn focus_calendar(&mut self, date: NaiveDate) {
        if self.shell.route == Route::Calendar && self.calendar.focused != date {
            self.calendar.focused = date;
            self.refresh_events(false);
        }
    }
}

/// The page: Week view in the panel's padding.
pub(crate) fn page(s: &Crumble, cx: &mut Cx<Crumble>, ui: &Surfaces) -> El {
    row()
        .key("page-calendar")
        .w_full()
        .h_full()
        .padding(CONTENT_PADDING)
        .child(week::view(s, cx, ui))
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
