//! One Account's row in the popover: a checkbox in its color, its name, and the drag to move it.

use super::ROW_GAP;
use crate::account_color::tint;
use crate::crumble::Crumble;
use crate::icons;
use crumble_eventkit::Account;
use crumble_theme::Surfaces;
use rune::{Color, El, el, icon};
use rune_kit::Kit;
use rune_kit::shell::SidebarRow;

/// The checkbox's side.
const CHECK_SIDE: f32 = 16.0;

/// The row of `account`, listed at `index` among `count`.
pub(super) fn view(
    s: &Crumble,
    k: &Kit,
    ui: &Surfaces,
    index: usize,
    count: usize,
    account: &Account,
) -> El {
    let id = account.id.clone();
    let shown = !s.store.is_account_hidden(&id);
    let color = tint(s.store.account_color(&id), ui.dark);
    let name = s.store.account_name(account).to_owned();
    let row = SidebarRow::new(&name).avatar(checkbox(shown, color, ui));
    let key = format!("account/{id}");
    if s.popover.renaming.as_deref() == Some(id.as_str()) {
        return row
            .renaming(
                &s.popover.rename_edit,
                |s: &mut Crumble| &mut s.popover.rename_edit,
                |s: &mut Crumble, _: &mut rune::Tx| s.commit_rename(),
                |s: &mut Crumble, _: &mut rune::Tx| s.cancel_rename(),
            )
            .build(k)
            .key(key);
    }
    let toggle = id.clone();
    let menu = id;
    row.on_select(move |s: &mut Crumble, _: &mut rune::Tx| s.toggle_account_shown(&toggle))
        .reorder(
            &s.popover.reorder,
            index,
            count,
            |s: &mut Crumble| &mut s.popover.reorder,
            |s: &mut Crumble, from, to| s.move_listed_account(from, to),
        )
        .build(k)
        .key(key)
        .role("checkbox")
        .checked(shown)
        .on_secondary_press(move |s: &mut Crumble, at, _: &mut rune::Tx| {
            s.open_account_menu(&menu, at);
        })
}

/// A rounded square: filled with the Account's color and ticked while its Events show, an outline
/// of it otherwise.
fn checkbox(shown: bool, color: Color, ui: &Surfaces) -> El {
    let base = el().size(CHECK_SIDE, CHECK_SIDE).radius(4.0).center();
    if shown {
        base.fill(color)
            .child(icon(&icons::TICK, 12.0).color(ui.card))
    } else {
        base.border(1.5, color)
    }
}

const _: () = assert!(ROW_GAP > 0.0);
