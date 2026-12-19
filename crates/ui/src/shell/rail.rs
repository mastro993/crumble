//! The rail: one icon button per page, with Settings pinned to the bottom.

use crate::crumble::Crumble;
use crate::icons;
use crate::route::Route;
use crumble_theme::Surfaces;
use crumble_theme::rail::{BUTTON_SIZE, GAP, ICON_SIZE, RADIUS, WIDTH};
use rune::{El, Icon, Side, col, el, icon, row};

/// Strength of the ink over a rail button while it is pressed, a step past the hover fill.
const PRESS_ALPHA: f32 = 0.15;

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
        .child(el().grow(1.0))
        .child(button(Route::Settings))
}

/// The button that opens `route`, named by a tooltip. The current page's button keeps the fill
/// a button shows under the pointer and draws its icon solid, in the primary color.
fn nav_button(route: Route, selected: bool, ui: &Surfaces) -> El {
    let title = route.title();
    let (plain, solid) = icons_of(&route);
    let ink = if selected { ui.primary } else { ui.faint() };
    let button = row()
        .key(format!("nav-{}", title.to_lowercase()))
        .size(BUTTON_SIZE, BUTTON_SIZE)
        .center()
        .radius(RADIUS)
        .hover(ui.fill)
        .press(ui.muted.alpha(PRESS_ALPHA))
        .label(title)
        .help(title)
        .help_side(Side::Right)
        .on_press(move |s: &mut Crumble| s.shell.navigate(route.clone()))
        .child(icon(if selected { solid } else { plain }, ICON_SIZE).color(ink));
    if selected {
        button.fill(ui.fill)
    } else {
        button
    }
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
