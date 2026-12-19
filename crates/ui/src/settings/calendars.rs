//! Calendars: each Account's Enabled switch, Alias field and Calendars, or the line that says
//! what is missing.

use super::form::{FIELD_WIDTH, HEADING_GAP, ROW_PADDING, card, hint, setting_row};
use crate::account_color::tint;
use crate::crumble::Crumble;
use crumble_eventkit::{Access, Account};
use crumble_store::{CalendarsSection, account_label, calendars_section};
use crumble_theme::Surfaces;
use rune::{Color, El, col, el, row, text};
use rune_kit::{Kit, Switch, TextInput};

/// The Calendars section's content.
pub(super) fn view(s: &Crumble, k: &Kit, ui: &Surfaces) -> Vec<El> {
    let accounts = s.calendars.accounts();
    let listed = s.store.listed_accounts(accounts).len();
    let section = calendars_section(
        s.calendars.access(),
        s.calendars.loaded(),
        accounts.len(),
        listed,
    );
    match section {
        CalendarsSection::Hidden => Vec::new(),
        CalendarsSection::Connect | CalendarsSection::AllowAccess => vec![note(
            k,
            ui,
            "settings-calendars-connect",
            "Connect calendars from the Calendars button in the rail.",
        )],
        CalendarsSection::AddAccounts => vec![note(
            k,
            ui,
            "settings-calendars-empty",
            "Add accounts in System Settings › Internet Accounts.",
        )],
        CalendarsSection::AllDisabled | CalendarsSection::Accounts => s
            .store
            .ordered_accounts(accounts)
            .into_iter()
            .map(|account| group(s, k, ui, account))
            .collect(),
    }
}

fn note(k: &Kit, ui: &Surfaces, key: &str, line: &str) -> El {
    hint(k, ui, key, line)
}

/// One Account: its heading, then a card of its Enabled switch, Alias field and Calendars.
/// A Disabled Account fades its Calendars and keeps their switches as they were.
fn group(s: &Crumble, k: &Kit, ui: &Surfaces, account: &Account) -> El {
    debug_assert!(s.calendars.access() != Access::Unsupported);
    let id = account.id.clone();
    let enabled = !s.store.is_account_disabled(&id);
    let color = tint(s.store.account_color(&id), ui.dark);
    let title = match s.store.account_alias(&id) {
        Some(alias) => format!("{alias} ({})", account_label(account)),
        None => account_label(account).to_owned(),
    };
    let heading = row()
        .key(format!("settings-account-{id}"))
        .label(title.clone())
        .gap(8.0)
        .center_y()
        .child(dot(color, 10.0))
        .child(text(title).font(k.ty.ui_medium).color(ui.ink));

    let toggle = {
        let target = id.clone();
        Switch::new(enabled)
            .label("Enabled")
            .hide_label()
            .on_toggle(move |s: &mut Crumble| s.store.toggle_account_disabled(&target))
            .build(k)
            .key(format!("settings-account-{id}/enabled"))
    };
    let mut rows = vec![setting_row(
        k,
        ui,
        format!("settings-account-{id}/enabled-row"),
        "Enabled",
        toggle,
    )];
    if let Some(edit) = s.settings.alias_field(&id) {
        let lens_id = id.clone();
        let change_id = id.clone();
        let field = TextInput::new(edit)
            .placeholder(account_label(account))
            .label("Alias")
            .width(Some(FIELD_WIDTH))
            .on_edit(move |s: &mut Crumble| s.settings.alias_edit(&lens_id))
            .on_change(move |s: &mut Crumble, _: &mut rune::Tx| s.save_alias(&change_id))
            .build(k)
            .key(format!("settings-account-{id}/alias"));
        rows.push(setting_row(
            k,
            ui,
            format!("settings-account-{id}/alias-row"),
            "Alias",
            field,
        ));
    }
    let calendars = s
        .calendars
        .calendars()
        .iter()
        .filter(|c| c.account_id == id)
        .map(|calendar| {
            let cid = calendar.id.clone();
            let on = !s.store.is_calendar_disabled(&cid);
            let toggle = {
                let target = cid.clone();
                Switch::new(on)
                    .label(&calendar.name)
                    .hide_label()
                    .on_toggle(move |s: &mut Crumble| s.store.toggle_calendar_disabled(&target))
                    .build(k)
                    .key(format!("settings-calendar-{cid}"))
            };
            let line = row()
                .key(format!("settings-calendar-{cid}/row"))
                .w_full()
                .px(ROW_PADDING)
                .py(ROW_PADDING)
                .gap(10.0)
                .center_y()
                .child(dot(Color::srgb(calendar.color), 10.0))
                .child(
                    text(&calendar.name)
                        .font(k.ty.ui)
                        .color(ui.ink)
                        .grow(1.0)
                        .shrink(),
                )
                .child(toggle);
            if enabled { line } else { line.opacity(0.5) }
        });
    rows.extend(calendars);
    col()
        .key(format!("settings-group-{id}"))
        .w_full()
        .gap(HEADING_GAP)
        .child(heading)
        .child(card(ui, format!("settings-card-{id}"), rows))
}

fn dot(color: Color, size: f32) -> El {
    el().size(size, size).radius(size / 2.0).fill(color)
}
