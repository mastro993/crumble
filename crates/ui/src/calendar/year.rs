//! Year view: twelve months as rounded cards in a 4×3 grid. Every card has six week rows, so the
//! cards in a grid row end level. Clicking a card opens its month.

use super::grid::{day_number, weekend_fill};
use crate::crumble::Crumble;
use chrono::{Datelike, Days, NaiveDate, Weekday};
use crumble_calendar::CalendarView;
use crumble_calendar::period::{is_weekend, week_start, year_months};
use crumble_theme::{SURFACE_RADIUS, Surfaces, kit};
use rune::{Cursor, Cx, El, GridTrack, ScrollSpec, TextStyle, col, el, row, text};
use rune_kit::Kit;

/// Week rows in every month, so the months in each grid row end level.
const WEEKS: u64 = 6;
const DAY_HEIGHT: f32 = 20.0;
/// Keeps the day columns compact on wide windows.
const MAX_WIDTH: f32 = 1200.0;
/// Corner radius of a weekend strip.
const STRIP_RADIUS: f32 = 8.0;

pub(super) fn view(s: &Crumble, cx: &mut Cx<Crumble>, ui: &Surfaces) -> El {
    let k = kit(ui.dark);
    let today = chrono::DateTime::<chrono::Local>::from(cx.wall_time()).date_naive();
    let first_day = s.store.first_day_of_week();
    let cards =
        year_months(s.calendar.focused).map(|first| month_card(first, first_day, today, ui, k));
    let grid = el()
        .key("year")
        .w_full()
        .max_w(MAX_WIDTH)
        .grid_columns(&[GridTrack::new(0.0, 1.0); 4])
        .gap(16.0)
        .children(cards);
    el().key("year-months")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(row().w_full().justify_center().child(grid))
}

/// Whether the weekend strip of `column` of a grid whose first column is `first` is open on its
/// left and right, which means round there: neighbouring weekend columns share one strip, so
/// only its outer ends are round.
fn strip_ends(first: NaiveDate, column: u64) -> (bool, bool) {
    let weekend_at = |offset: i64| {
        (0..7).contains(&(column as i64 + offset))
            && is_weekend(first + Days::new((column as i64 + offset) as u64))
    };
    (!weekend_at(-1), !weekend_at(1))
}

/// One month in a rounded card; pressing it opens the month in Month view.
fn month_card(
    first: NaiveDate,
    first_day: Weekday,
    today: NaiveDate,
    ui: &Surfaces,
    k: &Kit,
) -> El {
    let current = (first.year(), first.month()) == (today.year(), today.month());
    let grid_start = week_start(first, first_day);
    // Columns rather than rows, so each weekend column is one shaded, rounded strip.
    let columns = (0..7).map(|column| {
        let top = grid_start + Days::new(column);
        let mut strip = col().grow(1.0).min_w(0.0).items_center().py(4.0);
        if is_weekend(top) {
            let (left, right) = strip_ends(grid_start, column);
            let r = |round| if round { STRIP_RADIUS } else { 0.0 };
            strip = strip
                .fill(weekend_fill(ui))
                .corners([r(left), r(right), r(right), r(left)]);
        }
        strip
            .child(
                row().h(DAY_HEIGHT).center_y().child(
                    text(
                        top.weekday()
                            .to_string()
                            .chars()
                            .take(2)
                            .collect::<String>(),
                    )
                    .font(k.ty.text_xsmall)
                    .color(ui.muted),
                ),
            )
            .children((0..WEEKS).map(|week| {
                let date = top + Days::new(week * 7);
                let slot = row().h(DAY_HEIGHT).center_y();
                if date.month() == first.month() {
                    slot.child(day_number(date, today, DAY_HEIGHT, false, ui, k))
                } else {
                    slot
                }
            }))
    });
    let name = text(first.format("%B").to_string())
        .font(if current {
            TextStyle {
                weight: 600.0,
                ..k.ty.text_small_medium
            }
        } else {
            k.ty.text_small
        })
        .color(if current { ui.primary } else { ui.ink })
        .px(4.0);
    col()
        .key(format!("year/{}", first.format("%Y-%m")))
        .label(first.format("%B %Y").to_string())
        .cursor(Cursor::Pointer)
        .focusable(true)
        .press_on_return()
        .on_press(move |s: &mut Crumble| s.open_period(CalendarView::Month, first))
        .gap(4.0)
        .padding(12.0)
        .border(1.0, ui.edge)
        .fill(ui.card)
        .radius(SURFACE_RADIUS)
        .child(name)
        .child(row().children(columns))
}

#[cfg(test)]
mod tests {
    use super::strip_ends;
    use chrono::NaiveDate;

    fn date(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 1, day).unwrap_or_default()
    }

    #[test]
    fn saturday_and_sunday_next_to_each_other_share_one_strip() {
        // Monday 5 January starts the grid: Saturday is column 5, Sunday column 6.
        let monday = date(5);
        assert_eq!(
            strip_ends(monday, 5),
            (true, false),
            "Saturday: round on the left only"
        );
        assert_eq!(
            strip_ends(monday, 6),
            (false, true),
            "Sunday: round on the right only"
        );
    }

    #[test]
    fn weekend_columns_at_opposite_ends_are_strips_of_their_own() {
        // Sunday 4 January starts the grid: Sunday is column 0, Saturday column 6.
        let sunday = date(4);
        assert_eq!(strip_ends(sunday, 0), (true, true));
        assert_eq!(strip_ends(sunday, 6), (true, true));
    }
}
