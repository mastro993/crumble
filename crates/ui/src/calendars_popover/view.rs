//! The rail's Calendars button, and the popover it opens beside it.

use super::{account_row, menu};
use crate::crumble::Crumble;
use crate::icons;
use crumble_eventkit::Access;
use crumble_store::{CalendarsSection, calendars_section};
use crumble_theme::{Surfaces, kit};
use rune::{El, col, icon, row, text};
use rune_kit::shell::SidebarRow;
use rune_kit::{Kit, Placement, Popover};
use std::time::Duration;

/// The popover's width.
const WIDTH: f32 = 240.0;
/// How long the pointer rests on, or leaves, the button or the popover before it follows.
const HOVER_DELAY: Duration = Duration::from_millis(150);
/// Where System Settings lets a refused app ask again.
const PRIVACY_URL: &str =
    "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Calendars";
/// Where System Settings adds an Account.
const INTERNET_ACCOUNTS_URL: &str =
    "x-apple.systempreferences:com.apple.Internet-Accounts-Settings.extension";

/// The button, shown unless EventKit is missing: it opens the popover on a click, and holds it
/// open while the pointer rests on it.
pub(crate) fn rail_button(s: &Crumble, ui: &Surfaces, base: El) -> Option<El> {
    if s.calendars.access() == Access::Unsupported {
        return None;
    }
    let open = s.popover.state.is_open();
    let (plain, solid) = (&icons::CALENDARS, &icons::CALENDARS_SELECTED);
    let ink = if open { ui.primary } else { ui.faint() };
    Some(
        base.key("nav-calendars")
            .label("Calendars")
            .help("Calendars")
            .help_side(rune::Side::Right)
            .child(
                icon(
                    if open { solid } else { plain },
                    crumble_theme::rail::ICON_SIZE,
                )
                .color(ink),
            )
            .hover_delays(HOVER_DELAY, HOVER_DELAY)
            .on_hover_change(|s: &mut Crumble, over: bool, _: &mut rune::Tx| {
                s.popover_hover_button(over);
            })
            .on_press(|s: &mut Crumble| s.popover_click_button()),
    )
}

/// The popover and the row menu, pushed on `layer` while they are open.
pub(crate) fn overlay(s: &Crumble, ui: &Surfaces, layer: &mut Vec<El>) {
    let k = kit(ui.dark);
    if s.popover.state.is_open() {
        Popover::new("calendars-popover")
            .anchor_key("nav-calendars")
            .placement(Placement::RightStart)
            .width(WIDTH)
            .padding(0.0)
            .label("Calendars")
            .non_blocking_dismiss(true)
            .exclude_anchor_press(true)
            .open(true)
            .on_close_tx(|s: &mut Crumble, _: &mut rune::Tx| s.popover_close())
            .child(body(s, k, ui))
            .build_overlay(k, layer);
    }
    menu::overlay(s, k, ui, layer);
}

/// The title and the rows, or the line that says what is missing.
fn body(s: &Crumble, k: &Kit, ui: &Surfaces) -> El {
    let accounts = s.calendars.accounts();
    let listed = s.store.listed_accounts(accounts);
    let section = calendars_section(
        s.calendars.access(),
        s.calendars.loaded(),
        accounts.len(),
        listed.len(),
    );
    let rows: Vec<El> = match section {
        CalendarsSection::Hidden => Vec::new(),
        CalendarsSection::Connect => vec![action(
            k,
            "popover-connect",
            "Connect calendars",
            |s: &mut Crumble, _: &mut rune::Tx| s.calendars.request_access(),
        )],
        CalendarsSection::AllowAccess => vec![action(
            k,
            "popover-allow",
            "Allow calendar access",
            |_: &mut Crumble, tx: &mut rune::Tx| {
                let _ = tx.open_url(PRIVACY_URL);
            },
        )],
        CalendarsSection::AddAccounts => vec![action(
            k,
            "popover-add-accounts",
            "Add accounts in System Settings › Internet Accounts",
            |_: &mut Crumble, tx: &mut rune::Tx| {
                let _ = tx.open_url(INTERNET_ACCOUNTS_URL);
            },
        )],
        CalendarsSection::AllDisabled => vec![action(
            k,
            "popover-all-disabled",
            "All accounts disabled · Open Settings",
            |s: &mut Crumble, _: &mut rune::Tx| {
                s.pick_settings_section(crate::settings::SettingsSection::Calendars);
                s.shell.navigate(crate::route::Route::Settings);
                s.popover.state.press_outside();
            },
        )],
        CalendarsSection::Accounts => listed
            .iter()
            .enumerate()
            .map(|(index, account)| account_row::view(s, k, ui, index, listed.len(), account))
            .collect(),
    };
    col()
        .key("calendars-popover-body")
        .w_full()
        .padding(8.0)
        .gap(4.0)
        .child(
            row().h(24.0).px(8.0).center_y().child(
                text("Calendars")
                    .key("calendars-popover-title")
                    .font(k.ty.ui_medium)
                    .color(ui.ink),
            ),
        )
        .child(
            col()
                .key("calendars-popover-rows")
                .w_full()
                .gap(super::ROW_GAP)
                .children(rows),
        )
        .hover_delays(Duration::ZERO, HOVER_DELAY)
        .on_hover_change(|s: &mut Crumble, over: bool, _: &mut rune::Tx| {
            s.popover_hover_surface(over);
        })
}

/// A row that does something once: connect, ask again in System Settings, add an Account.
fn action(
    k: &Kit,
    key: &'static str,
    title: &str,
    press: impl Fn(&mut Crumble, &mut rune::Tx) + 'static,
) -> El {
    SidebarRow::new(title).on_select(press).build(k).key(key)
}
