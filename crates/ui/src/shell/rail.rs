//! The rail: one icon button per page, with Settings pinned to the bottom.

use crate::calendars_popover;
use crate::crumble::Crumble;
use crate::icons;
use crate::route::Route;
use crumble_theme::Surfaces;
use crumble_theme::rail::{BUTTON_SIZE, GAP, ICON_SIZE, RADIUS, WIDTH};
use rune::{El, Icon, Side, col, el, icon, row};

/// Share of the secondary ink's strength over a rail button while it is pressed, a step past
/// the hover fill.
const PRESS_SHARE: f32 = 0.15;
/// How wide the hairline over the Calendars button is.
const HAIRLINE_WIDTH: f32 = 20.0;

/// The rail runs from below the header to the window's bottom, on the shell color.
pub(super) fn view(s: &Crumble, ui: &Surfaces) -> El {
    let button = |route: Route| nav_button(route.clone(), s.shell.route == route, ui);
    col()
        .key("rail")
        .w(WIDTH)
        .h_full()
        .shrink_by(0.0)
        .py(GAP)
        .gap(GAP)
        .items_center()
        .child(button(Route::Home))
        .child(button(Route::Agenda))
        .child(button(Route::Calendar))
        .child(button(Route::Chat))
        .children(calendars_button(s, ui).into_iter().flatten())
        .child(el().grow(1.0))
        .child(button(Route::Settings))
}

/// A hairline, then the button that opens the Calendars popover, unless EventKit is missing.
fn calendars_button(s: &Crumble, ui: &Surfaces) -> Option<[El; 2]> {
    let open = s.popover.state.is_open();
    let button = calendars_popover::rail_button(s, ui, button_frame(ui, open))?;
    Some([el().w(HAIRLINE_WIDTH).h(1.0).fill(ui.edge), button])
}

/// What every rail button shares: its size, its fills under the pointer, the selected fill, and
/// the keyboard: Tab reaches it, and Return and Space press it.
fn button_frame(ui: &Surfaces, selected: bool) -> El {
    let button = row()
        .size(BUTTON_SIZE, BUTTON_SIZE)
        .center()
        .radius(RADIUS)
        .focusable(true)
        .press_on_return()
        .hover(ui.fill)
        .press(ui.muted.alpha(ui.muted.a * PRESS_SHARE));
    if selected {
        button.fill(ui.fill)
    } else {
        button
    }
}

/// The button that opens `route`, named by a tooltip. The current page's button keeps the fill
/// a button shows under the pointer and draws its icon solid, in the primary color.
fn nav_button(route: Route, selected: bool, ui: &Surfaces) -> El {
    let title = route.title();
    let (plain, solid) = icons_of(&route);
    let ink = if selected { ui.primary } else { ui.faint() };
    button_frame(ui, selected)
        .key(format!("nav-{}", title.to_lowercase()))
        .label(title)
        .help(title)
        .help_side(Side::Right)
        .on_press(move |s: &mut Crumble| s.shell.navigate(route.clone()))
        .child(icon(if selected { solid } else { plain }, ICON_SIZE).color(ink))
}

/// A page's outline icon, and the solid one its selected button shows.
fn icons_of(route: &Route) -> (&'static Icon, &'static Icon) {
    match route {
        Route::Home => (&icons::HOME, &icons::HOME_SELECTED),
        Route::Agenda => (&icons::AGENDA, &icons::AGENDA_SELECTED),
        Route::Calendar => (&icons::CALENDAR, &icons::CALENDAR_SELECTED),
        Route::Chat => (&icons::CHAT, &icons::CHAT_SELECTED),
        Route::Settings => (&icons::SETTINGS, &icons::SETTINGS_SELECTED),
    }
}
