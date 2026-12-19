//! One row of the Agenda list: a day header, the Now line, an Event, which shows its progress
//! when it marks now, a Quick note, or the end.

use super::now_line;
use crate::crumble::Crumble;
use crate::event_details::title;
use crate::shell::OpenMenu;
use chrono::{DateTime, Local};
use crumble_calendar::agenda::{Row, day_label, progress, time_label, time_left};
use crumble_eventkit::Event;
use crumble_theme::sidebar::{RADIUS, ROW_PADDING};
use crumble_theme::{CONTENT_PADDING, Surfaces, kit, surfaces};
use rune::{Color, El, col, el, row, text};

/// Height of a day header: 16 pt above its 20 pt line, 4 pt below.
const DAY_HEIGHT: f32 = 40.0;
/// Height of the "No more events today" line.
const NOTHING_HEIGHT: f32 = 20.0;
/// Height of an Event's or a Quick note's row.
pub(super) const EVENT_HEIGHT: f32 = 48.0;
/// Height of the footer.
const END_HEIGHT: f32 = 48.0;
/// Width of the bar in an Event's color at a row's leading edge.
const BAR: f32 = 3.0;
/// Strength of the accent in the time left on the Event marking now, quieter than the title.
const TIME_LEFT_OPACITY: f32 = 0.5;
/// Space between an Event's card and the column's edges.
const CARD_INSET: f32 = CONTENT_PADDING - ROW_PADDING;
/// The soft tan filling the part of the Event marking now that has passed: the accent's hue,
/// saturated enough to read brown rather than grey, a shade below the card in lightness, and a
/// step deeper over a selected row so it still shows. Dark mode mirrors the lightness.
const PASSED_SATURATION: f32 = 0.45;
const PASSED_LIGHTNESS: f32 = 0.885;
const PASSED_SELECTED_LIGHTNESS: f32 = 0.845;

/// How tall `row` is, so the list knows its extent before it builds the rows.
pub(super) fn height(row: &Row) -> f32 {
    match row {
        Row::Day(_) => DAY_HEIGHT,
        Row::Now => now_line::HEIGHT,
        Row::NothingLeft => NOTHING_HEIGHT,
        Row::Event(_) | Row::Current(_) | Row::QuickNote(_) => EVENT_HEIGHT,
        Row::End => END_HEIGHT,
    }
}

/// The key of every row's element, which is its key in the list.
pub(super) fn list_key(row: &Row) -> String {
    match row {
        Row::Day(day) => format!("agenda-day-{day}"),
        Row::Now => now_line::KEY.to_owned(),
        Row::NothingLeft => "agenda-nothing-left".to_owned(),
        Row::End => "agenda-end".to_owned(),
        Row::Event(_) | Row::Current(_) | Row::QuickNote(_) => key(row).unwrap_or_default(),
    }
}

/// The key of an Event's or a Quick note's row, which also owns its context menu.
pub(super) fn key(row: &Row) -> Option<String> {
    match row {
        Row::Event(event) | Row::Current(event) => Some(format!("agenda-event-{}", event.id)),
        Row::QuickNote(note) => Some(format!("agenda-note-{}", note.id)),
        _ => None,
    }
}

/// What the card of the Event marking now adds: how much of it has passed, and what is left.
struct Current {
    progress: f32,
    left: Option<String>,
}

/// The row `row` of the list at `now`: Events and Quick notes select on a press, and on Enter or
/// Space once Tab reaches them, and open their context menu on a right press.
pub(super) fn view(s: &Crumble, dark: bool, row: &Row, now: DateTime<Local>) -> El {
    let ui = surfaces(dark);
    let k = kit(dark);
    let placed = |content: El, height: f32| {
        col()
            .key(list_key(row))
            .w_full()
            .h(height)
            .px(CONTENT_PADDING)
            .child(content)
    };
    match row {
        Row::Day(day) => placed(
            text(day_label(*day, now.date_naive()))
                .font(k.ty.body_medium)
                .color(ui.ink)
                .pt(16.0),
            DAY_HEIGHT,
        ),
        Row::Now => now_line::view(ui),
        Row::NothingLeft => placed(
            text("No more events today")
                .font(k.ty.text_xsmall)
                .color(ui.muted),
            NOTHING_HEIGHT,
        ),
        Row::Current(event) => event_row(s, ui, row, event, Some(current(event, now))),
        Row::Event(event) => event_row(s, ui, row, event, None),
        // No Account color: a Quick note belongs to none.
        Row::QuickNote(note) => selectable(
            s,
            ui,
            row,
            ui.muted.alpha(ui.muted.a * 0.5),
            note.label.clone(),
            note.at.format("%H:%M").to_string(),
            None,
        ),
        Row::End => placed(
            text(if s.agenda.is_alone() {
                "No notes yet"
            } else {
                "End of Agenda"
            })
            .font(k.ty.text_xsmall)
            .color(ui.muted)
            .py(16.0),
            END_HEIGHT,
        ),
    }
}

fn current(event: &Event, now: DateTime<Local>) -> Current {
    Current {
        progress: progress(event, now),
        left: time_left(event, now),
    }
}

fn event_row(s: &Crumble, ui: &Surfaces, row: &Row, event: &Event, current: Option<Current>) -> El {
    let color = s.calendar_color(&event.calendar_id, ui).unwrap_or(ui.muted);
    selectable(
        s,
        ui,
        row,
        color,
        title(event),
        time_label(&event.when),
        current,
    )
}

/// A selectable row: a bar in `color`, the title on one line, and the time under it.
fn selectable(
    s: &Crumble,
    ui: &Surfaces,
    row_data: &Row,
    color: Color,
    title: String,
    time: String,
    current: Option<Current>,
) -> El {
    let k = kit(ui.dark);
    let key = list_key(row_data);
    let selected = s.agenda.is_selected(row_data);
    let menu_open = matches!(&s.shell.menu, Some(OpenMenu::AgendaRow { row, .. }) if *row == key);
    // The secondary fill, in light mode a step stronger than a sidebar row's: half of a
    // sidebar row's would match the Event marking now, which sits on the shell color.
    let hover = ui.fill.alpha(0.5);
    // Over the Event marking now it replaces the card's shell color, so mix it in.
    let hover = if current.is_some() {
        ui.shell.mix(ui.fill, 0.5)
    } else {
        hover
    };
    let passed = passed_fill(ui, selected);
    let (pressed, secondary) = (row_data.clone(), row_data.clone());
    let mut card = row()
        .key(format!("{key}/card"))
        .w_full()
        .h_full()
        .px(ROW_PADDING)
        .gap(12.0)
        .center_y()
        .radius(RADIUS)
        .clip_rounded(RADIUS)
        .focusable(true)
        // Space presses a focused element; Return needs this.
        .press_on_return()
        .on_press(move |s: &mut Crumble| s.select_agenda_row(&pressed))
        .on_secondary_press(move |s: &mut Crumble, at, _: &mut rune::Tx| {
            s.open_agenda_row_menu(&secondary, at)
        })
        .label(title.clone())
        .a11y_selected(selected);
    card = if selected {
        card.fill(ui.fill)
    } else if menu_open {
        // The hover fill stays while the row's context menu is open.
        card.fill(hover)
    } else if current.is_some() {
        card.fill(ui.shell).hover(hover)
    } else {
        card.hover(hover)
    };
    if let Some(current) = &current {
        // The part of the Event that has passed fills the card from its leading edge.
        card = card.child(
            el().key(format!("{key}/passed"))
                .pin(Some(0.0), Some(0.0), None, Some(0.0))
                .w_frac(current.progress)
                .fill(passed),
        );
    }
    card = card
        .child(
            el().w(BAR)
                .h(EVENT_HEIGHT - 12.0 - 4.0)
                .radius(BAR / 2.0)
                .fill(color),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(title).font(k.ty.body).color(ui.ink).truncate())
                .child(text(time).font(k.ty.text_xsmall).color(ui.muted)),
        );
    if let Some(left) = current.and_then(|current| current.left) {
        card = card.child(
            text(left)
                .key(format!("{key}/left"))
                .font(k.ty.text_xsmall_medium)
                .color(ui.primary.alpha(TIME_LEFT_OPACITY)),
        );
    }
    row()
        .key(key)
        .w_full()
        .h(EVENT_HEIGHT)
        .px(CARD_INSET)
        .py(2.0)
        .child(card)
}

/// The tan of the part of the Event marking now that has passed, on a selected row or not.
fn passed_fill(ui: &Surfaces, selected: bool) -> Color {
    let lightness = if selected {
        PASSED_SELECTED_LIGHTNESS
    } else {
        PASSED_LIGHTNESS
    };
    hsl(
        hue(ui.primary),
        PASSED_SATURATION,
        if ui.dark { 1.0 - lightness } else { lightness },
    )
}

/// The hue of `color`, in degrees.
fn hue(color: Color) -> f32 {
    let (max, min) = (
        color.r.max(color.g).max(color.b),
        color.r.min(color.g).min(color.b),
    );
    let chroma = max - min;
    if chroma <= f32::EPSILON {
        return 0.0;
    }
    let sector = if max == color.r {
        ((color.g - color.b) / chroma).rem_euclid(6.0)
    } else if max == color.g {
        (color.b - color.r) / chroma + 2.0
    } else {
        (color.r - color.g) / chroma + 4.0
    };
    sector * 60.0
}

/// The color of hue `h` degrees, saturation `s` and lightness `l`, both from 0 to 1.
fn hsl(h: f32, s: f32, l: f32) -> Color {
    let chroma = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = chroma * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = l - chroma / 2.0;
    Color {
        r: r + m,
        g: g + m,
        b: b + m,
        a: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each channel of `color` as a byte.
    fn bytes(color: Color) -> [i32; 3] {
        [color.r, color.g, color.b].map(|channel| (channel * 255.0).round() as i32)
    }

    #[test]
    fn the_passed_part_is_about_the_tan_calendar_md_names_in_light_mode() {
        // "about #efe3d4 in light mode, a step deeper over a selected row"
        let light = surfaces(false);
        for (got, want) in bytes(passed_fill(light, false))
            .into_iter()
            .zip([0xef, 0xe3, 0xd4])
        {
            assert!((got - want).abs() <= 4, "{got} is not about {want}");
        }
        let deeper = passed_fill(light, true);
        assert!(deeper.luminance() < passed_fill(light, false).luminance());
    }

    #[test]
    fn dark_mode_mirrors_the_lightness() {
        let dark = surfaces(true);
        assert!(passed_fill(dark, false).luminance() < 0.2);
    }

    #[test]
    fn hue_and_hsl_round_trip() {
        for h in [0.0, 33.5, 120.0, 200.0, 300.0] {
            let color = hsl(h, 0.5, 0.5);
            assert!((hue(color) - h).abs() < 0.5, "{h}");
        }
        assert_eq!(hue(Color::srgb(0x808080)), 0.0);
    }
}
