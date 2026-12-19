//! How an Event is drawn on the Calendar page: a block in Week view, a line or a bar in Month
//! view. Each chip shows its details card while the pointer rests on it, and opens the Event in
//! the Agenda page when pressed, clicked or activated with Enter or Space.

use crate::crumble::Crumble;
use chrono::NaiveDate;
use crumble_eventkit::{Event, When};
use crumble_theme::Surfaces;
use rune::{Color, Cursor, El, col, el, row, text};
use rune_kit::Kit;

/// Height of a Month view line and an all-day bar.
pub(super) const LINE_HEIGHT: f32 = 18.0;
const CORNER: f32 = 4.0;

/// An Event with the color of its Account.
pub(super) struct Shown<'a> {
    pub(super) event: &'a Event,
    pub(super) color: Color,
}

/// The Events of the shown Calendars with their Account's color; an Event whose Calendar is
/// gone is dropped.
pub(super) fn shown<'a>(s: &'a Crumble, ui: &Surfaces) -> Vec<Shown<'a>> {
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

pub(super) fn title_of(event: &Event) -> String {
    if event.title.is_empty() {
        "(No title)".into()
    } else {
        event.title.clone()
    }
}

/// The element key of the chip of `event_id` on `date` in `view`, which the details card anchors
/// to. An Event across days has one chip a day, so the date is part of it.
pub(super) fn key(view: &str, date: NaiveDate, event_id: &str) -> String {
    format!("{view}/{date}/{event_id}")
}

/// The Event id a chip key holds. The id may hold slashes itself.
pub(super) fn event_id(key: &str) -> Option<&str> {
    key.splitn(3, '/').nth(2)
}

/// How a chip is drawn.
#[derive(Clone, Copy)]
pub(super) enum Kind {
    /// A Week view block for a timed Event; a short one shows only its title.
    Block { one_line: bool },
    /// A Month view line for a timed Event: dot, start time, title.
    Line,
    /// A tinted bar for an all-day Event.
    Bar,
}

/// The chip of `shown` on `date` in `view`.
pub(super) fn chip(
    shown: &Shown,
    view: &str,
    date: NaiveDate,
    kind: Kind,
    ui: &Surfaces,
    k: &Kit,
) -> El {
    let event = shown.event;
    let title = title_of(event);
    let key = key(view, date, &event.id);
    let time = match event.when {
        When::Timed { start, .. } => Some(start.format("%H:%M").to_string()),
        When::AllDay { .. } => None,
    };
    let (id, hovered) = (event.id.clone(), key.clone());
    let chip = match kind {
        Kind::Block { one_line } => block(shown, &title, time, one_line, ui, k),
        Kind::Line => line(shown, &title, time, ui, k),
        Kind::Bar => bar(shown, &title, ui, k),
    };
    chip.key(key)
        .label(title)
        .focusable(true)
        // Space presses a focused element; Return needs this.
        .press_on_return()
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut Crumble| s.open_calendar_event(&id))
        .on_hover_change(move |s: &mut Crumble, over, tx| s.card_chip(&hovered, over, tx))
}

/// An all-day Event: a bar tinted with its color.
fn bar(shown: &Shown, title: &str, ui: &Surfaces, k: &Kit) -> El {
    row()
        .w_full()
        .h(LINE_HEIGHT)
        .px(4.0)
        .center_y()
        .radius(CORNER)
        .fill(shown.color.alpha(0.22))
        .child(
            text(title.to_owned())
                .font(k.ty.text_xsmall)
                .color(ui.ink)
                .truncate(),
        )
}

/// A timed Event in Week view: its title and start time on a tinted block with a bar of its
/// color.
fn block(
    shown: &Shown,
    title: &str,
    time: Option<String>,
    one_line: bool,
    ui: &Surfaces,
    k: &Kit,
) -> El {
    let mut lines = col()
        .grow(1.0)
        .min_w(0.0)
        .px(4.0)
        .py(if one_line { 0.0 } else { 2.0 });
    if one_line {
        lines = lines.justify_center();
    }
    lines = lines.child(
        text(title.to_owned())
            .font(k.ty.text_xsmall_medium)
            .color(ui.ink)
            .truncate(),
    );
    // A short block has room for the title only; the card says when.
    if let (false, Some(time)) = (one_line, time) {
        lines = lines.child(text(time).font(k.ty.text_xsmall).color(ui.muted).truncate());
    }
    row()
        .w_full()
        .h_full()
        .mr(super::week::BLOCK_GAP_X)
        .radius(CORNER)
        .clip_rounded(CORNER)
        .fill(shown.color.alpha(0.22))
        .child(el().w(3.0).h_full().fill(shown.color))
        .child(lines)
}

/// A timed Event in Month view: a dot in its color, the start time and the title.
fn line(shown: &Shown, title: &str, time: Option<String>, ui: &Surfaces, k: &Kit) -> El {
    row()
        .w_full()
        .h(LINE_HEIGHT)
        .px(4.0)
        .center_y()
        .gap(4.0)
        .radius(CORNER)
        .hover(ui.fill)
        .child(
            el().size(6.0, 6.0)
                .shrink_by(0.0)
                .radius(3.0)
                .fill(shown.color),
        )
        .children(time.map(|time| {
            text(time)
                .font(k.ty.text_xsmall)
                .color(ui.muted)
                .shrink_by(0.0)
        }))
        .child(
            text(title.to_owned())
                .font(k.ty.text_xsmall)
                .color(ui.ink)
                .truncate()
                .min_w(0.0),
        )
}

#[cfg(test)]
mod tests {
    use super::{event_id, key};
    use chrono::NaiveDate;

    #[test]
    fn a_chip_key_names_the_view_the_day_and_the_event() {
        let date = NaiveDate::from_ymd_opt(2026, 1, 14).unwrap_or_default();
        assert_eq!(key("week", date, "standup"), "week/2026-01-14/standup");
    }

    #[test]
    fn the_event_id_comes_back_from_a_key_even_when_the_id_holds_slashes() {
        assert_eq!(event_id("month/2026-01-14/standup"), Some("standup"));
        assert_eq!(event_id("month/2026-01-14/a/RID=1"), Some("a/RID=1"));
        assert_eq!(event_id("month/2026-01-14"), None);
    }
}
