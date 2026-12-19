//! Week view: an hourly grid from 00:00 to 24:00 that scrolls on its own, with the Events of the
//! week placed over its days and the current time marked across them.

use crate::crumble::Crumble;
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, Timelike};
use crumble_calendar::events::{columns, day_order, minutes_on, on_day};
use crumble_calendar::period::{is_weekend, week_days, week_start};
use crumble_eventkit::{Event, When};
use crumble_theme::{SURFACE_RADIUS, Surfaces, kit};
use rune::{Color, Cx, El, GridTrack, ScrollSpec, col, el, row, text};
use rune_kit::Kit;
use std::time::SystemTime;

const HOUR_HEIGHT: f32 = 48.0;
const HOUR_GUTTER: f32 = 56.0;
/// Short Events draw at least this tall so they stay clickable.
const MIN_BLOCK_MINUTES: f32 = 22.0;
/// Space after a block, and between it and the next one below.
const BLOCK_GAP_X: f32 = 6.0;
const BLOCK_GAP_Y: f32 = 4.0;
/// Blocks shorter than this show only their title.
const TWO_LINE_HEIGHT: f32 = 36.0;
const NOW_LINE: f32 = 2.0;
const NOW_DOT: f32 = 8.0;
const NOW_LABEL: f32 = 16.0;
/// All-day Events listed per day before "+N more".
const ALL_DAY_LINES: usize = 2;
const ALL_DAY_LINE_HEIGHT: f32 = 18.0;
/// Where the hours open: 08:00.
pub(super) const OPENING_SCROLL: f32 = 8.0 * HOUR_HEIGHT;
const HOURS_KEY: &str = "week-hours";

/// An Event with the color of its Account.
struct Shown<'a> {
    event: &'a Event,
    color: Color,
}

pub(super) fn view(s: &Crumble, cx: &mut Cx<Crumble>, ui: &Surfaces) -> El {
    let k = kit(ui.dark);
    let now: DateTime<Local> = cx.wall_time().into();
    let today = now.date_naive();
    let first_day = s.store.first_day_of_week();
    let days: Vec<NaiveDate> = week_days(week_start(s.calendar.focused, first_day)).collect();
    let shown = shown(s, ui);
    // The red line sits in the week that holds today and moves at the start of each minute.
    let now_minutes = days
        .contains(&today)
        .then(|| now.hour() * 60 + now.minute());
    if now_minutes.is_some() {
        let next_minute = now
            .with_second(0)
            .and_then(|t| t.with_nanosecond(0))
            .unwrap_or(now)
            + Duration::minutes(1);
        cx.wake_at_wall_time(SystemTime::from(next_minute));
    }

    let mut frame = col()
        .key("week")
        .w_full()
        .h_full()
        .radius(SURFACE_RADIUS)
        .clip_rounded(SURFACE_RADIUS)
        .border(1.0, ui.edge)
        .child(day_names(&days, today, ui, k));
    if let Some(strip) = all_day_strip(&days, &shown, ui, k) {
        frame = frame.child(strip);
    }
    frame.child(hours(&days, &shown, now, now_minutes, s, ui, k))
}

/// The Events of the shown Calendars with their Account's color; an Event whose Calendar is
/// gone is dropped.
fn shown<'a>(s: &'a Crumble, ui: &Surfaces) -> Vec<Shown<'a>> {
    s.calendar
        .events
        .events()
        .iter()
        .filter_map(|event| {
            let calendar = s
                .calendars
                .calendars()
                .iter()
                .find(|c| c.id == event.calendar_id)?;
            let (dark, light) = s.store.account_color(&calendar.account_id).tones();
            Some(Shown {
                event,
                color: Color::srgb(if ui.dark { dark } else { light }),
            })
        })
        .collect()
}

fn weekend_fill(ui: &Surfaces) -> Color {
    ui.fill.alpha(0.5)
}

/// A hairline on the given side of the element, as `[top, right, bottom, left]`.
fn hairline(widths: [f32; 4], ui: &Surfaces) -> impl FnOnce(El) -> El + use<> {
    let edge = ui.edge;
    move |el| el.border_sides(widths, edge)
}

/// Weekday names and day numbers; today's number is circled in the primary color.
fn day_names(days: &[NaiveDate], today: NaiveDate, ui: &Surfaces, k: &Kit) -> El {
    let mut header = row().key("week-days").w_full().pl(HOUR_GUTTER);
    for &date in days {
        let is_today = date == today;
        let number = text(date.day().to_string())
            .key(format!("week/{date}/number"))
            .font(k.ty.text_small)
            .color(if is_today { ui.page } else { ui.ink });
        let number = row().size(24.0, 24.0).center().radius(12.0).child(number);
        let number = if is_today {
            number.fill(ui.primary)
        } else {
            number
        };
        let cell = row()
            .key(format!("week/{date}/name"))
            .grow(1.0)
            .min_w(0.0)
            .justify_center()
            .center_y()
            .gap(4.0)
            .py(4.0)
            .child(
                text(date.weekday().to_string())
                    .font(k.ty.text_small)
                    .color(ui.muted),
            )
            .child(number);
        header = header.child(if is_weekend(date) {
            cell.fill(weekend_fill(ui))
        } else {
            cell
        });
    }
    hairline([0.0, 0.0, 1.0, 0.0], ui)(header)
}

/// All-day Events in a strip between the day names and the hours, two per day before "+N more";
/// `None` when the week has none.
fn all_day_strip(days: &[NaiveDate], shown: &[Shown], ui: &Surfaces, k: &Kit) -> Option<El> {
    let all_day: Vec<&Shown> = shown
        .iter()
        .filter(|s| matches!(s.event.when, When::AllDay { .. }))
        .collect();
    if !days
        .iter()
        .any(|&date| all_day.iter().any(|s| on_day(s.event, date)))
    {
        return None;
    }
    let mut strip = row().key("week-all-day").w_full().pl(HOUR_GUTTER);
    for &date in days {
        let day = day_order(all_day.iter().map(|s| s.event), date);
        let more = day.len().saturating_sub(ALL_DAY_LINES);
        let mut cell = col()
            .key(format!("week/{date}/all-day"))
            .grow(1.0)
            .min_w(0.0)
            .padding(2.0)
            .gap(1.0);
        for event in day.into_iter().take(ALL_DAY_LINES) {
            if let Some(shown) = all_day.iter().find(|s| std::ptr::eq(s.event, event)) {
                cell = cell.child(bar(shown, date, ui, k));
            }
        }
        if more > 0 {
            cell = cell.child(
                text(format!("+{more} more"))
                    .font(k.ty.text_xsmall)
                    .color(ui.muted)
                    .px(4.0),
            );
        }
        let cell = hairline([0.0, 0.0, 0.0, 1.0], ui)(cell);
        strip = strip.child(if is_weekend(date) {
            cell.fill(weekend_fill(ui))
        } else {
            cell
        });
    }
    Some(hairline([0.0, 0.0, 1.0, 0.0], ui)(strip))
}

fn title_of(event: &Event) -> String {
    if event.title.is_empty() {
        "(No title)".into()
    } else {
        event.title.clone()
    }
}

/// An all-day Event: a bar tinted with its color.
fn bar(shown: &Shown, date: NaiveDate, ui: &Surfaces, k: &Kit) -> El {
    let title = title_of(shown.event);
    row()
        .key(format!("week/{date}/{}", shown.event.id))
        .label(title.clone())
        .w_full()
        .h(ALL_DAY_LINE_HEIGHT)
        .px(4.0)
        .center_y()
        .radius(4.0)
        .fill(shown.color.alpha(0.22))
        .child(text(title).font(k.ty.text_xsmall).color(ui.ink).truncate())
}

/// The scrolling hours: lines and labels, the day columns with their Events, and the red line.
fn hours(
    days: &[NaiveDate],
    shown: &[Shown],
    now: DateTime<Local>,
    now_minutes: Option<u32>,
    s: &Crumble,
    ui: &Surfaces,
    k: &Kit,
) -> El {
    // The current time takes the place of an hour label it would overlap.
    let covered = |hour: u32| {
        now_minutes.is_some_and(|minutes| {
            let line = (hour * 60) as f32;
            (line - 10.0..line + 30.0).contains(&(minutes as f32))
        })
    };
    let mut grid = col()
        .key("week-grid")
        .w_full()
        .h(24.0 * HOUR_HEIGHT)
        .shrink_by(0.0);
    for hour in 0..24 {
        let label = if covered(hour) {
            String::new()
        } else {
            format!("{hour:02}:00")
        };
        let line = row()
            .key(format!("week-hour-{hour}"))
            .w_full()
            .h(HOUR_HEIGHT)
            .shrink_by(0.0)
            .child(
                row()
                    .w(HOUR_GUTTER)
                    .h_full()
                    .shrink_by(0.0)
                    .pr(8.0)
                    .justify_end()
                    .child(text(label).font(k.ty.text_xsmall).color(ui.muted)),
            )
            .child(hairline([0.0, 0.0, u8::from(hour < 23) as f32, 0.0], ui)(
                el().grow(1.0).h_full(),
            ));
        grid = grid.child(line);
    }
    // Weekend shading and day dividers stay behind the hours; Events and the red line over them.
    let backdrop = row()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .pl(HOUR_GUTTER)
        .children(days.iter().map(|&date| {
            let column = hairline([0.0, 0.0, 0.0, 1.0], ui)(el().grow(1.0).h_full());
            if is_weekend(date) {
                column.fill(weekend_fill(ui))
            } else {
                column
            }
        }));
    let blocks = row()
        .absolute(0.0, 0.0)
        .w_full()
        .h(24.0 * HOUR_HEIGHT)
        .pl(HOUR_GUTTER)
        .children(days.iter().map(|&date| day_blocks(date, shown, ui, k)));
    let mut content = el()
        .key("week-content")
        .w_full()
        .h(24.0 * HOUR_HEIGHT)
        .child(backdrop)
        .child(grid)
        .child(blocks);
    if let Some(minutes) = now_minutes {
        content = content.child(now_line(days, now, minutes, ui, k));
    }
    let scroll = s.calendar.hours_scroll.clone();
    let remembered = scroll.clone();
    let scroller = el()
        .key(HOURS_KEY)
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .on_scroll_offset(move |at| scroll.set(at.offset[1]))
        .on_mount(move |_: &mut Crumble, tx| tx.scroll_to_y(HOURS_KEY, remembered.get()))
        .child(content);
    el().key("week-hours-area")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(scroller)
}

fn to_px(minutes: f32) -> f32 {
    minutes / 60.0 * HOUR_HEIGHT
}

/// The minutes an Event from `start` to `end` takes on screen: short ones stretch to a block that
/// stays clickable.
fn span(start: f32, end: f32) -> (f32, f32) {
    (start, end.max(start + MIN_BLOCK_MINUTES))
}

/// One day's timed Events, placed by time over the column. Overlapping ones share its width.
fn day_blocks(date: NaiveDate, shown: &[Shown], ui: &Surfaces, k: &Kit) -> El {
    let timed: Vec<(&Shown, (f32, f32))> = shown
        .iter()
        .filter_map(|s| Some((s, minutes_on(s.event, date)?)))
        .collect();
    let spans: Vec<(f32, f32)> = timed
        .iter()
        .map(|&(_, (start, end))| span(start, end))
        .collect();
    let placed = columns(&spans);
    let mut day = el()
        .key(format!("week/{date}/blocks"))
        .grow(1.0)
        .min_w(0.0)
        .h_full();
    for (((shown, _), (start, end)), (column, width)) in timed.into_iter().zip(spans).zip(placed) {
        let height = to_px(end - start) - BLOCK_GAP_Y;
        let one_line = to_px(end - start) < TWO_LINE_HEIGHT;
        // A grid of as many equal columns as the overlap holds puts the block in its own.
        let tracks = vec![GridTrack::new(0.0, 1.0); width];
        day = day.child(
            el().absolute(0.0, to_px(start) + BLOCK_GAP_Y / 2.0)
                .w_full()
                .h(height)
                .grid_columns(&tracks)
                .child(block(shown, date, one_line, ui, k).grid_place(column, 1, 0, 1)),
        );
    }
    day
}

/// A timed Event: its title and start time on a tinted block with a bar of its color.
fn block(shown: &Shown, date: NaiveDate, one_line: bool, ui: &Surfaces, k: &Kit) -> El {
    let title = title_of(shown.event);
    let mut lines = col()
        .grow(1.0)
        .min_w(0.0)
        .px(4.0)
        .py(if one_line { 0.0 } else { 2.0 });
    lines = if one_line {
        lines.justify_center()
    } else {
        lines
    };
    lines = lines.child(
        text(title.clone())
            .font(k.ty.text_xsmall_medium)
            .color(ui.ink)
            .truncate(),
    );
    if let (false, When::Timed { start, .. }) = (one_line, shown.event.when) {
        lines = lines.child(
            text(start.format("%H:%M").to_string())
                .font(k.ty.text_xsmall)
                .color(ui.muted)
                .truncate(),
        );
    }
    row()
        .key(format!("week/{date}/{}", shown.event.id))
        .label(title)
        .w_full()
        .h_full()
        .mr(BLOCK_GAP_X)
        .radius(4.0)
        .clip_rounded(4.0)
        .fill(shown.color.alpha(0.22))
        .child(el().w(3.0).h_full().fill(shown.color))
        .child(lines)
}

/// The current time across the week, over the Events: a hairline on every day, thicker on today
/// and starting there from a dot, with the time in the hour column.
fn now_line(days: &[NaiveDate], now: DateTime<Local>, minutes: u32, ui: &Surfaces, k: &Kit) -> El {
    let today = now.date_naive();
    let top = minutes as f32 / 60.0 * HOUR_HEIGHT - NOW_LABEL / 2.0;
    let label = row()
        .w(HOUR_GUTTER)
        .shrink_by(0.0)
        .pr(8.0)
        .justify_end()
        .child(
            text(now.format("%H:%M").to_string())
                .key("week-now-time")
                .font(k.ty.text_xsmall)
                .color(ui.danger),
        );
    let lines = row()
        .grow(1.0)
        .h_full()
        .center_y()
        .children(days.iter().map(|&date| {
            let line = el()
                .grow(1.0)
                .h(if date == today { NOW_LINE } else { 1.0 })
                .fill(ui.danger);
            if date == today {
                line.child(
                    el().absolute(-NOW_DOT / 2.0, (NOW_LINE - NOW_DOT) / 2.0)
                        .size(NOW_DOT, NOW_DOT)
                        .radius(NOW_DOT / 2.0)
                        .fill(ui.danger),
                )
            } else {
                line
            }
        }));
    row()
        .key("week-now")
        .absolute(0.0, top)
        .w_full()
        .h(NOW_LABEL)
        .child(label)
        .child(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_event_stretches_to_the_minimum_and_a_long_one_stays() {
        assert_eq!(span(600.0, 615.0), (600.0, 600.0 + MIN_BLOCK_MINUTES));
        assert_eq!(span(600.0, 660.0), (600.0, 660.0));
    }

    #[test]
    fn a_block_under_45_minutes_shows_only_its_title() {
        let one_line = |minutes: f32| to_px(minutes) < TWO_LINE_HEIGHT;
        assert!(one_line(MIN_BLOCK_MINUTES));
        assert!(one_line(44.0));
        assert!(
            !one_line(45.0),
            "45 min is 36 pt, tall enough for two lines"
        );
    }
}
