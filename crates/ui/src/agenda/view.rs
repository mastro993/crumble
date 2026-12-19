//! The Agenda page: the list in the sidebar column, the content area beside it, and the header's
//! sidebar toggle and Event buttons.

use super::now_line;
use super::rows;
use super::state::{LIST_KEY, Selected};
use crate::crumble::Crumble;
use crate::event_details::{self, Details};
use crate::icons;
use crate::note;
use crate::shell::sidebar;
use chrono::{DateTime, Duration, Local, Timelike};
use crumble_eventkit::Access;
use crumble_theme::{CONTENT_PADDING, Surfaces, kit};
use rune::{
    Cx, El, GrowthSpec, ScrollFade, ScrollPos, ScrollSpec, Spring, SpringPair, Transition, Tx, col,
    el, row, text,
};
use rune_kit::{IconButton, IconButtonVariant};
use std::time::SystemTime;

/// Key of the list's rows, inside the scrolling viewport.
const ROWS_KEY: &str = "agenda-rows";
/// Key of the list while the first read is pending.
const PENDING_KEY: &str = "agenda-rows-pending";
/// Key of the button that scrolls the list back to its top.
pub(crate) const TOP_KEY: &str = "agenda-top";
/// Key of the sidebar toggle in the header.
pub(crate) const TOGGLE_KEY: &str = "sidebar-toggle";
/// Key of the New note button in the header.
pub(crate) const NEW_NOTE_KEY: &str = "agenda-new-note";
/// Rows scrolled past the list's top fade out over this many points.
const TOP_FADE: f32 = 32.0;
/// Seconds the rows take to fade in after the first read, and how far they rise.
const REVEAL_SECONDS: f32 = 0.28;
const REVEAL_RISE: f32 = 8.0;
/// Seconds the list takes to scroll back to its top.
const TOP_SECONDS: f32 = 0.3;
/// Space between the column's top and the scroll-to-top button.
const TOP_BUTTON_GAP: f32 = 8.0;
/// The button's width and height.
const TOP_BUTTON_SIDE: f32 = 28.0;

/// The page: the sidebar column holding the list, and the content area beside it, which waits
/// for the Note detail view.
pub(crate) fn page(s: &Crumble, cx: &mut Cx<Crumble>, ui: &Surfaces, layer: &mut Vec<El>) -> El {
    let now: DateTime<Local> = cx.wall_time().into();
    wake(s, cx, now);
    if s.agenda.over_now {
        layer.push(now_line::chip(ui, now, cx.is_reduced_motion()));
    }
    row()
        .key("page-agenda")
        .w_full()
        .h_full()
        .child(sidebar::view(s, cx, ui, list(s, cx, ui)))
        .child(note::content(s, cx, ui))
}

/// Asks to be drawn again when the list's minute turns, and each second while the Now line shows
/// the time.
fn wake(s: &Crumble, cx: &mut Cx<Crumble>, now: DateTime<Local>) {
    let from_zero = |now: DateTime<Local>| now.with_nanosecond(0).unwrap_or(now);
    let next = if s.agenda.over_now {
        from_zero(now) + Duration::seconds(1)
    } else {
        from_zero(now.with_second(0).unwrap_or(now)) + Duration::minutes(1)
    };
    cx.wake_at_wall_time(SystemTime::from(next));
}

/// The list with the button that scrolls it back to the top, or what to do without access.
fn list(s: &Crumble, cx: &Cx<Crumble>, ui: &Surfaces) -> El {
    let k = kit(ui.dark);
    if s.calendars.access() != Access::Granted {
        return col()
            .key("agenda-no-access")
            .w_full()
            .h_full()
            .px(CONTENT_PADDING)
            .pt(16.0)
            .child(
                text("Connect calendars from the Calendars button in the rail to see past Events.")
                    .font(k.ty.text_small)
                    .color(ui.muted),
            );
    }
    let dark = ui.dark;
    let count = s.agenda.rows().len();
    // The list under another key until the first read lands, so it mounts then and its
    // transition plays.
    let mut rows_list = col().key(PENDING_KEY).growth(GrowthSpec::default());
    if !s.agenda.events.first_read_pending() {
        rows_list = rows_list
            .key(ROWS_KEY)
            .virtual_rows(
                count,
                rows::EVENT_HEIGHT,
                |s: &Crumble, index| {
                    s.agenda
                        .rows()
                        .get(index)
                        .map_or_else(String::new, rows::list_key)
                        .into()
                },
                move |s: &Crumble, index| match s.agenda.rows().get(index) {
                    Some(row) => rows::view(s, dark, row, s.agenda.at),
                    None => el(),
                },
            )
            .virtual_row_heights(|s: &Crumble, index| s.agenda.rows().get(index).map(rows::height))
            .scroll_anchor_off_top()
            .transition(reveal(cx.is_reduced_motion()));
    }
    let viewport = col()
        .key(LIST_KEY)
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .scroll_fade(ScrollFade::feather(TOP_FADE).with_end(ScrollFade::strength(0.0)))
        .on_scroll_offset_state(|s: &mut Crumble, pos: ScrollPos, tx: &mut Tx| {
            if s.agenda.scrolled_to(pos.offset[1], pos.max[1]) {
                tx.instant();
            }
        })
        .on_mount(|s: &mut Crumble, tx| tx.scroll_to_y(LIST_KEY, s.agenda.offset))
        .child(rows_list);
    let mut list = el()
        .key("agenda-list-frame")
        .w_full()
        .h_full()
        .child(viewport);
    if s.agenda.scrolled {
        list = list.child(top_button(ui));
    }
    list
}

/// How the rows arrive after the first read: fading in while rising a little into place, or at
/// once under reduced motion.
fn reveal(reduced_motion: bool) -> Transition {
    if reduced_motion {
        return Transition::none();
    }
    let spring = Spring::new(REVEAL_SECONDS, 0.0);
    Transition::opacity()
        .combined(Transition::offset(0.0, REVEAL_RISE))
        .springs(SpringPair::new(spring, spring))
}

/// The round up-arrow button floating at the column's top centre.
fn top_button(ui: &Surfaces) -> El {
    let button = IconButton::new(&icons::ARROW_UP)
        .variant(IconButtonVariant::Neutral)
        .label("Scroll to top")
        .help("Scroll to top")
        .side(TOP_BUTTON_SIDE)
        .on_press(|_: &mut Crumble, tx: &mut Tx| {
            tx.scroll_to_with(LIST_KEY, 0.0, 0.0, Spring::new(TOP_SECONDS, 0.0));
        })
        .build(kit(ui.dark))
        .key(TOP_KEY)
        .radius(TOP_BUTTON_SIDE / 2.0);
    col()
        .key("agenda-top-holder")
        .pin(Some(0.0), Some(TOP_BUTTON_GAP), Some(0.0), None)
        .items_center()
        .child(button)
}

/// The sidebar toggle, after Forward in the header: it hides and shows the list.
pub(crate) fn sidebar_toggle(s: &Crumble, ui: &Surfaces) -> El {
    let open = s.shell.sidebar.is_open();
    let label = if open { "Hide sidebar" } else { "Show sidebar" };
    IconButton::new(if open {
        &icons::PANEL_LEFT_CLOSE
    } else {
        &icons::PANEL_LEFT_OPEN
    })
    .variant(IconButtonVariant::GhostMuted)
    .label(label)
    .help(label)
    .side(28.0)
    .on_press(|s: &mut Crumble, tx: &mut Tx| {
        s.shell.toggle_sidebar();
        tx.animated();
    })
    .build(kit(ui.dark))
    .key(TOGGLE_KEY)
    .no_window_drag()
}

/// The New note button, after the sidebar toggle: it makes a Quick note, selects its row and
/// focuses its Memo. Without calendar access the list shows no rows, so there is none.
pub(crate) fn new_note_button(s: &Crumble, ui: &Surfaces) -> Option<El> {
    (s.calendars.access() == Access::Granted).then(|| {
        IconButton::new(&icons::NOTE_ADD)
            .variant(IconButtonVariant::GhostMuted)
            .label("New note")
            .help("New note")
            .side(28.0)
            .on_press(|s: &mut Crumble, tx: &mut Tx| s.new_note(true, tx.wall_time().into(), tx))
            .build(kit(ui.dark))
            .key(NEW_NOTE_KEY)
            .no_window_drag()
    })
}

/// The header's trailing buttons for the selected Event: its description, its participants, and
/// Join while it can be joined. A selected Quick note has none.
pub(crate) fn event_buttons(
    s: &Crumble,
    cx: &Cx<Crumble>,
    ui: &Surfaces,
    layer: &mut Vec<El>,
) -> Option<El> {
    let Some(Selected::Event(event)) = &s.agenda.selected else {
        return None;
    };
    let now: DateTime<Local> = cx.wall_time().into();
    let open: Option<Details> = s.agenda.details;
    Some(event_details::buttons(event, open, now, ui, layer).no_window_drag())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture;
    use crumble_sync::AgendaEvents;
    use rune::{App, Env};

    fn drawn(state: Crumble) -> Vec<String> {
        let mut state = state;
        state.shell.navigate(crate::route::Route::Agenda);
        let mut runtime = App::new(crate::spec())
            .with_state(state)
            .headless_runtime(crate::SIZE, Env::new(false, 1.0));
        runtime.set_wall_time(std::time::SystemTime::from(chrono::Local::now()));
        runtime.frame(0.0);
        runtime.frame(1.0 / 60.0);
        runtime
            .elements()
            .into_iter()
            .filter_map(|element| element.key)
            .collect()
    }

    #[test]
    fn the_list_stays_empty_until_the_first_read_lands() {
        let now = chrono::Local::now();
        let mut waiting = fixture::state(now);
        waiting.agenda.events = AgendaEvents::default();
        let keys = drawn(waiting);
        assert!(
            keys.iter().any(|key| key == PENDING_KEY),
            "the list is there"
        );
        assert!(
            !keys.iter().any(|key| key.starts_with("agenda-day-")),
            "with no rows while the first read is pending"
        );
        assert!(
            drawn(fixture::state(now))
                .iter()
                .any(|key| key.starts_with("agenda-day-")),
            "the rows appear once it landed"
        );
    }

    #[test]
    fn the_rows_fade_in_when_the_first_read_lands() {
        let now = chrono::Local::now();
        let mut waiting = fixture::state(now);
        let landed = std::mem::take(&mut waiting.agenda.events);
        waiting.shell.navigate(crate::route::Route::Agenda);
        let mut runtime = App::new(crate::spec())
            .with_state(waiting)
            .headless_runtime(crate::SIZE, Env::new(false, 1.0));
        runtime.set_wall_time(std::time::SystemTime::from(now));
        runtime.frame(0.0);
        runtime.frame(1.0 / 60.0);
        let opacity = |runtime: &rune::Runtime<Crumble>| {
            runtime
                .elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some(ROWS_KEY))
                .map(|element| element.opacity)
        };
        assert_eq!(opacity(&runtime), None, "no rows while the read is pending");

        // The read lands.
        runtime.state.agenda.events = landed;
        runtime.state.agenda.revealed = true;
        runtime.frame(1.0 / 60.0);
        let first = opacity(&runtime);
        assert!(first.is_some_and(|o| o < 1.0), "fading in: {first:?}");
        for _ in 0..60 {
            runtime.frame(1.0 / 60.0);
        }
        assert_eq!(opacity(&runtime), Some(1.0), "settled");
    }
}
