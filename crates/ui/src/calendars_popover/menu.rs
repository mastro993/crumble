//! The menu a right-click opens on an Account's row: Rename, Color and Move Up and Down.

use crate::account_color::{channels, pack, tint};
use crate::crumble::Crumble;
use crate::icons;
use crumble_store::AccountColor;
use crumble_theme::{Surfaces, kit};
use rune::{Color, El, el};
use rune_kit::{ColorPicker, Hsv, Kit, MenuEntry, MenuItem, context_menu};

/// The custom color picker's size.
const PICKER_SIZE: (f32, f32) = (220.0, 140.0);

/// The menu, pushed on `layer` while one is open.
pub(super) fn overlay(s: &Crumble, k: &Kit, ui: &Surfaces, layer: &mut Vec<El>) {
    let Some((id, at)) = &s.popover.menu_for else {
        return;
    };
    let accounts = s.calendars.accounts();
    let Some(account) = accounts.iter().find(|a| &a.id == id) else {
        return;
    };
    let listed = s.store.listed_accounts(accounts);
    let position = listed.iter().position(|a| &a.id == id);
    let count = listed.len();
    let rename = account.clone();
    let move_by = |up: bool| {
        let id = id.clone();
        move |s: &mut Crumble, _: &mut rune::Tx| {
            let accounts = s.calendars.accounts();
            let index = s
                .store
                .listed_accounts(accounts)
                .iter()
                .position(|a| a.id == id);
            if let Some(index) = index {
                let to = if up {
                    index.checked_sub(1)
                } else {
                    Some(index + 1)
                };
                if let Some(to) = to {
                    s.move_listed_account(index, to);
                }
            }
            s.close_account_menu();
        }
    };
    let can_up = position.is_some_and(|i| i > 0);
    let can_down = position.is_some_and(|i| i + 1 < count);
    context_menu("account-menu", el(), Some(*at))
        .label("Account")
        .open_state(&s.popover.menu, |s: &mut Crumble| &mut s.popover.menu)
        .item(
            MenuItem::new("Rename…")
                .key("account-menu-rename")
                .icon(&icons::PENCIL)
                .on_select_tx(move |s: &mut Crumble, _: &mut rune::Tx| s.start_rename(&rename)),
        )
        .item(
            MenuItem::new("Color")
                .key("account-menu-color")
                .icon(&icons::PAINT_BOARD)
                .submenu_entries(color_entries(s, k, ui, id)),
        )
        .separator()
        .item(
            MenuItem::new("Move Up")
                .key("account-menu-up")
                .icon(&icons::ARROW_UP)
                .aria_disabled(!can_up)
                .on_select_tx(move_by(true)),
        )
        .item(
            MenuItem::new("Move Down")
                .key("account-menu-down")
                .icon(&icons::ARROW_DOWN)
                .aria_disabled(!can_down)
                .on_select_tx(move_by(false)),
        )
        .on_close_tx(|s: &mut Crumble, _: &mut rune::Tx| s.close_account_menu())
        .build_overlay(k, layer);
}

/// The palette, each a dot and a name with a check on the current one, then Custom, which opens
/// the picker.
fn color_entries(s: &Crumble, k: &Kit, ui: &Surfaces, id: &str) -> Vec<MenuEntry> {
    let current = s.store.account_color(id);
    let mut entries: Vec<MenuEntry> = AccountColor::PALETTE
        .iter()
        .map(|color| {
            let color = *color;
            let target = id.to_owned();
            MenuEntry::item(
                MenuItem::new(color.name())
                    .key(format!(
                        "account-menu-color-{}",
                        color.name().to_lowercase()
                    ))
                    .lead(dot(tint(color, ui.dark)))
                    .checked(current == color)
                    .on_select_tx(move |s: &mut Crumble, _: &mut rune::Tx| {
                        s.set_account_color(&target, color);
                        s.close_account_menu();
                    }),
            )
        })
        .collect();
    entries.push(MenuEntry::Separator);
    let custom = matches!(current, AccountColor::Custom(_));
    entries.push(MenuEntry::item(
        MenuItem::new("Custom")
            .key("account-menu-color-custom")
            .lead(dot(if custom {
                tint(current, ui.dark)
            } else {
                ui.muted
            }))
            .checked(custom)
            .submenu_entries(vec![MenuEntry::Custom(picker(s, k, id))]),
    ));
    entries
}

/// The custom color panel: a square, a hue strip and a hex field. Each completed change saves.
fn picker(s: &Crumble, k: &Kit, id: &str) -> El {
    let target = id.to_owned();
    ColorPicker::new(s.popover.custom)
        .size(PICKER_SIZE.0, PICKER_SIZE.1)
        .hex_field(&s.popover.custom_hex, |s: &mut Crumble| {
            &mut s.popover.custom_hex
        })
        .on_change(|s: &mut Crumble, hsv: Hsv, _: &mut rune::Tx| s.popover.custom = hsv)
        .on_commit(move |s: &mut Crumble, hsv: Hsv, _: &mut rune::Tx| {
            s.popover.custom = hsv;
            s.set_account_color(&target, AccountColor::Custom(pack(hsv.to_srgb8())));
        })
        .build(k)
        .key("account-menu-picker")
}

fn dot(color: Color) -> El {
    el().size(10.0, 10.0).radius(5.0).fill(color)
}

const _: fn(u32) -> [u8; 3] = channels;
const _: fn(bool) -> &'static crumble_theme::Surfaces = crumble_theme::surfaces;
const _: fn(bool) -> &'static Kit = kit;
