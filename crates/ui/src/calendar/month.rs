//! Month view: 4 to 6 week rows that fill the page, each day listing its Events. Clicking a day
//! opens its week; clicking an Event opens the Event.

use super::chip::{Kind, Shown, chip, shown};
use super::grid::{day_number, hairline, weekend_fill};
use crate::crumble::Crumble;
use chrono::{Datelike, NaiveDate, Weekday};
use crumble_calendar::CalendarView;
use crumble_calendar::events::day_order;
use crumble_calendar::period::{is_weekend, month_weeks, week_days, weekdays};
use crumble_eventkit::When;
use crumble_theme::{SURFACE_RADIUS, Surfaces, kit};
use rune::{Cursor, Cx, El, col, row, text};
use rune_kit::Kit;

/// Lines a day shows before "+N more".
const DAY_LINES: usize = 3;

pub(super) fn view(s: &Crumble, cx: &mut Cx<Crumble>, ui: &Surfaces) -> El {
    let k = kit(ui.dark);
    let today = chrono::DateTime::<chrono::Local>::from(cx.wall_time()).date_naive();
    let first_day = s.store.first_day_of_week();
    let focused = s.calendar.focused;
    let shown = shown(s, ui);
    let weeks = month_weeks(focused, first_day);
    let last_row = weeks.len() - 1;
    let rows = weeks.into_iter().enumerate().map(|(row_ix, start)| {
        row()
            .key(format!("month/week-{row_ix}"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .children(week_days(start).enumerate().map(|(column, date)| {
                let edges = [
                    0.0,
                    f32::from(u8::from(column < 6)),
                    f32::from(u8::from(row_ix < last_row)),
                    0.0,
                ];
                day(date, focused, today, edges, &shown, ui, k)
            }))
    });
    col()
        .key("month")
        .w_full()
        .h_full()
        .child(weekday_header(first_day, ui, k))
        .child(
            col()
                .key("month-frame")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .radius(SURFACE_RADIUS)
                .clip_rounded(SURFACE_RADIUS)
                .border(1.0, ui.edge)
                .children(rows),
        )
}

/// Weekday names in column order.
fn weekday_header(first_day: Weekday, ui: &Surfaces, k: &Kit) -> El {
    row().w_full().children(weekdays(first_day).map(|day| {
        text(day.to_string())
            .font(k.ty.text_xsmall)
            .color(ui.muted)
            .grow(1.0)
            .min_w(0.0)
            .px(8.0)
            .pb(4.0)
    }))
}

/// One day: its number, then its Events. Pressing the day opens its week.
fn day(
    date: NaiveDate,
    focused: NaiveDate,
    today: NaiveDate,
    edges: [f32; 4],
    shown: &[Shown],
    ui: &Surfaces,
    k: &Kit,
) -> El {
    let cell = col()
        .key(format!("month/{date}"))
        .label(date.format("%A %-d %B %Y").to_string())
        .cursor(Cursor::Pointer)
        .focusable(true)
        .press_on_return()
        .on_press(move |s: &mut Crumble| s.open_period(CalendarView::Week, date))
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .gap(4.0)
        .padding(4.0)
        .clip_rounded(0.0)
        .child(day_number(
            date,
            today,
            24.0,
            date.month() != focused.month(),
            ui,
            k,
        ))
        .child(events(date, shown, ui, k));
    let cell = hairline(edges, ui)(cell);
    if is_weekend(date) {
        cell.fill(weekend_fill(ui))
    } else {
        cell
    }
}

/// A day's Events, all-day first: the first few as chips, then "+N more".
fn events(date: NaiveDate, shown: &[Shown], ui: &Surfaces, k: &Kit) -> El {
    let day = day_order(shown.iter().map(|s| s.event), date);
    let more = day.len().saturating_sub(DAY_LINES);
    col()
        .gap(1.0)
        .min_w(0.0)
        .children(day.into_iter().take(DAY_LINES).filter_map(|event| {
            let shown = shown.iter().find(|s| std::ptr::eq(s.event, event))?;
            let kind = match event.when {
                When::AllDay { .. } => Kind::Bar,
                When::Timed { .. } => Kind::Line,
            };
            Some(chip(shown, "month", date, kind, ui, k))
        }))
        .children((more > 0).then(|| {
            text(format!("+{more} more"))
                .key(format!("month/{date}/more"))
                .font(k.ty.text_xsmall)
                .color(ui.muted)
                .px(4.0)
        }))
}
