//! What the Week, Month and Year grids share: weekend shading, hairlines and day numbers.

use chrono::{Datelike, NaiveDate};
use crumble_theme::Surfaces;
use rune::{Color, El, row, text};
use rune_kit::Kit;

/// A step between the page and the hairlines, so the grid lines stay visible on weekends.
pub(super) fn weekend_fill(ui: &Surfaces) -> Color {
    ui.fill.alpha(0.5)
}

/// A hairline on the given sides of the element, as `[top, right, bottom, left]`.
pub(super) fn hairline(widths: [f32; 4], ui: &Surfaces) -> impl FnOnce(El) -> El + use<> {
    let edge = ui.edge;
    move |el| el.border_sides(widths, edge)
}

/// A day's number, circled in the primary color when it is today and muted when it belongs to a
/// neighbouring month.
pub(super) fn day_number(
    date: NaiveDate,
    today: NaiveDate,
    side: f32,
    muted: bool,
    ui: &Surfaces,
    k: &Kit,
) -> El {
    let is_today = date == today;
    let ink = match (is_today, muted) {
        (true, _) => ui.page,
        (false, true) => ui.muted,
        (false, false) => ui.ink,
    };
    let number = row()
        .size(side, side)
        .shrink_by(0.0)
        .center()
        .radius(side / 2.0)
        .child(
            text(date.day().to_string())
                .font(if side < 24.0 {
                    k.ty.text_xsmall
                } else {
                    k.ty.text_small
                })
                .color(ink),
        );
    if is_today {
        number.fill(ui.primary)
    } else {
        number
    }
}
