//! The window: header, rail and the page panel.

use super::rail;
use crate::calendar;
use crate::crumble::Crumble;
use crate::icons;
use crate::route::Route;
use crumble_theme::{
    HEADER_HEIGHT, PANEL_INSET, SURFACE_RADIUS, Surfaces, kit, panel_shadow, surfaces,
};
use rune::{Cx, El, Icon, col, el, row, text};
use rune_kit::{IconButton, IconButtonVariant};

/// Space between the traffic lights and the first header button.
const HEADER_LEADING_GAP: f32 = 8.0;
/// Gap between header buttons.
const HEADER_GAP: f32 = 2.0;

/// `AppSpec::view`: the header across the top, then the rail and the panel under it.
pub(crate) fn view(s: &Crumble, cx: &mut Cx<Crumble>) -> El {
    let ui = surfaces(cx.system_dark());
    col()
        .key("shell")
        .w_full()
        .h_full()
        .fill(ui.shell)
        .child(header(s, cx, ui))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(rail::view(s, ui))
                .child(panel(s, cx, ui)),
        )
}

/// The 42 pt header. Empty space in it moves the window and zooms it on a double click; its
/// buttons do neither.
fn header(s: &Crumble, cx: &mut Cx<Crumble>, ui: &Surfaces) -> El {
    let k = kit(ui.dark);
    let leading = row()
        .h_full()
        .center_y()
        .pl(cx.chrome_insets().leading + HEADER_LEADING_GAP)
        .gap(HEADER_GAP)
        .child(arrow(
            k,
            &icons::CHEVRON_LEFT,
            "Back",
            "nav-back",
            s.shell.can_go_back(),
            ui,
            |s: &mut Crumble| {
                s.shell.go_back();
            },
        ))
        .child(arrow(
            k,
            &icons::CHEVRON_RIGHT,
            "Forward",
            "nav-forward",
            s.shell.can_go_forward(),
            ui,
            |s: &mut Crumble| {
                s.shell.go_forward();
            },
        ));
    let bar = row()
        .key("header")
        .w_full()
        .h(HEADER_HEIGHT)
        .center_y()
        .window_drag()
        .child(match s.shell.route {
            Route::Calendar => leading.children(calendar::today_button(s, ui)),
            _ => leading,
        });
    match s.shell.route {
        // Previous, the title and Next sit centred on the window, whatever the sides hold.
        Route::Calendar => bar.child(
            row()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .window_drag()
                .justify_center()
                .center_y()
                .child(calendar::period_nav(s, ui)),
        ),
        _ => bar,
    }
}

/// A back or forward arrow: dimmed to a fifth of the secondary ink while there is nowhere to
/// go, and drawing the rail's fill under the pointer.
fn arrow(
    k: &rune_kit::Kit,
    glyph: &'static Icon,
    label: &'static str,
    key: &'static str,
    enabled: bool,
    ui: &Surfaces,
    press: fn(&mut Crumble),
) -> El {
    let button = IconButton::new(glyph)
        .variant(IconButtonVariant::GhostMuted)
        .label(label)
        .help(label)
        .side(28.0)
        .disabled(!enabled);
    let button = if enabled {
        button.on_press(press)
    } else {
        button
    };
    let _ = ui;
    button.build(k).key(key)
}

/// The page, in a panel on the page color with rounded corners, a hairline edge and a small
/// space to the window's trailing and bottom edges.
fn panel(s: &Crumble, cx: &mut Cx<Crumble>, ui: &Surfaces) -> El {
    let page = match &s.shell.route {
        Route::Calendar => calendar::page(s, cx, ui),
        route => title_only(route, ui),
    };
    let mut panel = el()
        .key("panel")
        .grow(1.0)
        .h_full()
        .shrink_by(0.0)
        .mr(PANEL_INSET)
        .mb(PANEL_INSET)
        .radius(SURFACE_RADIUS)
        .fill(ui.page)
        .border(1.0, ui.edge)
        .clip_rounded(SURFACE_RADIUS)
        .child(page);
    for shadow in panel_shadow() {
        panel = panel.box_shadow(shadow);
    }
    panel
}

/// A page that is not ported yet shows its title.
fn title_only(route: &Route, ui: &Surfaces) -> El {
    let page = col()
        .key(format!("page-{}", route.title().to_lowercase()))
        .w_full()
        .h_full()
        .padding(if route.fills_panel() {
            0.0
        } else {
            crumble_theme::CONTENT_PADDING
        })
        .child(
            text(route.title())
                .key("page-title")
                .font(kit(ui.dark).ty.body_medium)
                .color(ui.ink),
        );
    if route.scrolls_itself() {
        page
    } else {
        page.scroll(rune::ScrollSpec::default())
    }
}
