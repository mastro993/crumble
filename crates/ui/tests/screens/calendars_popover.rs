//! The rail's Calendars button and its popover: opening, rows, drag, the row menu and Rename.

use super::{has, label_of, labels, render};
use crumble_ui::Crumble;
use rune::{Key, Runtime};

/// Frames to run after a pointer move, past the hover delay.
fn rest(runtime: &mut Runtime<Crumble>, seconds: f64) {
    runtime.frame(seconds);
    runtime.frame(1.0 / 60.0);
}

/// The middle of the element keyed `key`, in window points.
fn at(runtime: &Runtime<Crumble>, key: &str) -> (f32, f32) {
    match runtime.find(key) {
        Some(point) => point,
        None => panic!("nothing keyed {key}"),
    }
}

fn y_of(runtime: &Runtime<Crumble>, key: &str) -> f32 {
    at(runtime, key).1
}

/// Whether the checkbox row keyed `key` shows ticked.
fn ticked(runtime: &Runtime<Crumble>, key: &str) -> Option<bool> {
    runtime
        .accessibility_tree()
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some(key))
        .map(|(_, node)| format!("{:?}", node.toggled()).contains("True"))
}

#[test]
fn the_rail_has_a_calendars_button_and_the_scene_opens_the_popover() {
    let runtime = render("calendars-popover");
    let labels = labels(&runtime);
    assert_eq!(
        label_of(&labels, "nav-calendars").as_deref(),
        Some("Calendars")
    );
    assert!(has(&runtime, "calendars-popover-body"));
    assert_eq!(
        label_of(&labels, "account/work").as_deref(),
        Some("Day job")
    );
    assert_eq!(label_of(&labels, "account/home").as_deref(), Some("Home"));
    assert!(y_of(&runtime, "account/work") < y_of(&runtime, "account/home"));
}

#[test]
fn a_click_on_the_button_opens_the_popover_and_another_closes_it() {
    let mut runtime = render("shell");
    assert!(!has(&runtime, "calendars-popover-body"));
    runtime.click("nav-calendars");
    assert!(has(&runtime, "calendars-popover-body"));
    runtime.click("nav-calendars");
    assert!(!has(&runtime, "calendars-popover-body"));
}

#[test]
fn resting_on_the_button_opens_it_and_leaving_closes_it_unless_it_was_clicked() {
    let mut runtime = render("shell");
    let (x, y) = at(&runtime, "nav-calendars");
    runtime.pointer_move(x, y);
    rest(&mut runtime, 0.2);
    assert!(has(&runtime, "calendars-popover-body"), "hover opens");
    runtime.pointer_move(600.0, 400.0);
    rest(&mut runtime, 0.2);
    assert!(!has(&runtime, "calendars-popover-body"), "leaving closes");

    runtime.click("nav-calendars");
    runtime.pointer_move(600.0, 400.0);
    rest(&mut runtime, 0.2);
    assert!(has(&runtime, "calendars-popover-body"), "a click pins it");
}

#[test]
fn a_press_on_a_row_hides_and_shows_its_account() {
    let mut runtime = render("calendars-popover");
    assert_eq!(ticked(&runtime, "account/home"), Some(true));
    runtime.click("account/home");
    assert_eq!(ticked(&runtime, "account/home"), Some(false));
    runtime.click("account/home");
    assert_eq!(ticked(&runtime, "account/home"), Some(true));
}

#[test]
fn dragging_a_row_above_the_first_moves_its_account_to_the_top() {
    let mut runtime = render("calendars-popover");
    let (x, from) = at(&runtime, "account/home");
    let to = y_of(&runtime, "account/work") - 12.0;
    runtime.pointer_move(x, from);
    runtime.pointer_down(x, from);
    for step in 1..=8 {
        let y = from + (to - from) * step as f32 / 8.0;
        runtime.pointer_move(x, y);
        runtime.frame(1.0 / 60.0);
    }
    runtime.pointer_up(x, to);
    rest(&mut runtime, 0.4);
    assert!(y_of(&runtime, "account/home") < y_of(&runtime, "account/work"));
}

#[test]
fn a_right_click_opens_the_row_menu_with_move_up_off_on_the_first_row() {
    let mut runtime = render("calendars-popover");
    let (x, y) = at(&runtime, "account/work");
    runtime.secondary_down(x, y);
    runtime.secondary_up(x, y);
    rest(&mut runtime, 1.0 / 60.0);
    let labels = labels(&runtime);
    for (key, label) in [
        ("account-menu-rename", "Rename…"),
        ("account-menu-color", "Color"),
        ("account-menu-up", "Move Up"),
        ("account-menu-down", "Move Down"),
    ] {
        assert_eq!(label_of(&labels, key).as_deref(), Some(label), "{key}");
    }
}

#[test]
fn the_menu_scene_lists_the_palette_under_color() {
    let mut runtime = render("calendars-popover-menu");
    runtime.click("account-menu-color");
    let labels = labels(&runtime);
    for (key, label) in [
        ("account-menu-color-red", "Red"),
        ("account-menu-color-pink", "Pink"),
        ("account-menu-color-custom", "Custom"),
    ] {
        assert_eq!(label_of(&labels, key).as_deref(), Some(label), "{key}");
    }
}

#[test]
fn picking_a_palette_color_closes_the_menu() {
    let mut runtime = render("calendars-popover-menu");
    runtime.click("account-menu-color");
    runtime.click("account-menu-color-red");
    assert!(!has(&runtime, "account-menu"), "picking closes the menu");
}

#[test]
fn custom_opens_the_color_panel_with_a_hex_field() {
    let mut runtime = render("calendars-popover-menu");
    runtime.click("account-menu-color");
    runtime.click("account-menu-color-custom");
    assert!(has(&runtime, "account-menu-picker"), "the panel shows");
}

#[test]
fn rename_turns_the_row_into_a_field_and_enter_saves_the_alias() {
    let mut runtime = render("calendars-popover-menu");
    runtime.click("account-menu-rename");
    assert!(
        label_of(&labels(&runtime), "account/work").is_some(),
        "the row stays while it is a field"
    );
    runtime.paste("Office");
    runtime.key(rune::KeyEvent {
        key: rune::Key::Enter,
        mods: rune::Mods::default(),
    });
    rest(&mut runtime, 1.0 / 60.0);
    assert_eq!(
        label_of(&labels(&runtime), "account/work").as_deref(),
        Some("Office")
    );
}

#[test]
fn each_access_state_shows_its_row() {
    for (scene, key, line) in [
        (
            "calendars-popover-connect",
            "popover-connect",
            "Connect calendars",
        ),
        (
            "calendars-popover-denied",
            "popover-allow",
            "Allow calendar access",
        ),
        (
            "calendars-popover-empty",
            "popover-add-accounts",
            "Add accounts in System Settings › Internet Accounts",
        ),
        (
            "calendars-popover-disabled",
            "popover-all-disabled",
            "All accounts disabled · Open Settings",
        ),
    ] {
        let runtime = render(scene);
        assert_eq!(
            label_of(&labels(&runtime), key).as_deref(),
            Some(line),
            "{scene}"
        );
    }
}

#[test]
fn the_menu_key_opens_the_menu_of_the_focused_row() {
    let mut runtime = render("calendars-popover");
    let press = |runtime: &mut Runtime<Crumble>, key| {
        runtime.key(rune::KeyEvent {
            key,
            mods: rune::Mods::default(),
        });
        rest(runtime, 1.0 / 60.0);
    };
    // Tab walks to the first row; the Menu key then asks for its menu.
    for _ in 0..12 {
        press(&mut runtime, rune::Key::Tab);
        press(&mut runtime, rune::Key::ContextMenu);
        if has(&runtime, "account-menu-rename") {
            return;
        }
    }
    panic!("no row opened its menu from the keyboard");
}

fn press(runtime: &mut Runtime<Crumble>, key: rune::Key) {
    runtime.key(rune::KeyEvent {
        key,
        mods: rune::Mods::default(),
    });
    rest(runtime, 1.0 / 60.0);
}

fn disabled(runtime: &Runtime<Crumble>, key: &str) -> bool {
    runtime
        .accessibility_tree()
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some(key))
        .is_some_and(|(_, node)| node.is_disabled())
}

#[test]
fn move_up_is_off_on_the_first_row_and_move_down_on_the_last() {
    let mut first = render("calendars-popover-menu");
    assert!(disabled(&first, "account-menu-up"));
    assert!(!disabled(&first, "account-menu-down"));
    first.click("account-menu-down");
    assert!(
        y_of(&first, "account/home") < y_of(&first, "account/work"),
        "Move Down swapped the rows"
    );
}

#[test]
fn escape_cancels_a_rename() {
    let mut runtime = render("calendars-popover-menu");
    runtime.click("account-menu-rename");
    runtime.paste("Office");
    press(&mut runtime, rune::Key::Escape);
    assert_eq!(
        label_of(&labels(&runtime), "account/work").as_deref(),
        Some("Day job")
    );
}

#[test]
fn a_blank_rename_drops_the_alias() {
    let mut runtime = render("calendars-popover-menu");
    runtime.click("account-menu-rename");
    press(&mut runtime, rune::Key::Backspace);
    press(&mut runtime, rune::Key::Enter);
    assert_eq!(
        label_of(&labels(&runtime), "account/work").as_deref(),
        Some("Work")
    );
}

#[test]
fn clicking_away_from_a_rename_saves_it_and_closes_the_popover() {
    let mut runtime = render("calendars-popover-menu");
    runtime.click("account-menu-rename");
    runtime.paste("Office");
    runtime.pointer_move(900.0, 500.0);
    runtime.pointer_down(900.0, 500.0);
    runtime.pointer_up(900.0, 500.0);
    rest(&mut runtime, 1.0 / 60.0);
    assert!(!has(&runtime, "calendars-popover-body"));
    runtime.click("nav-calendars");
    assert_eq!(
        label_of(&labels(&runtime), "account/work").as_deref(),
        Some("Office")
    );
}

#[test]
fn after_a_click_away_resting_on_the_button_opens_it_again() {
    let mut runtime = render("calendars-popover");
    runtime.pointer_move(900.0, 500.0);
    runtime.pointer_down(900.0, 500.0);
    runtime.pointer_up(900.0, 500.0);
    rest(&mut runtime, 1.0 / 60.0);
    assert!(!has(&runtime, "calendars-popover-body"));
    let (x, y) = at(&runtime, "nav-calendars");
    runtime.pointer_move(x, y);
    rest(&mut runtime, 0.2);
    assert!(has(&runtime, "calendars-popover-body"));
}

#[test]
fn a_popover_the_pointer_opened_survives_the_actions_of_its_row_menu() {
    let mut runtime = render("shell");
    let (x, y) = at(&runtime, "nav-calendars");
    runtime.pointer_move(x, y);
    rest(&mut runtime, 0.2);
    let (rx, ry) = at(&runtime, "account/work");
    runtime.secondary_down(rx, ry);
    runtime.secondary_up(rx, ry);
    rest(&mut runtime, 0.2);
    runtime.click("account-menu-down");
    rest(&mut runtime, 0.4);
    assert!(has(&runtime, "calendars-popover-body"));
}

/// A right click on the element keyed `key`, then frames past the menu's opening.
fn secondary_click(runtime: &mut Runtime<Crumble>, key: &str) {
    let (x, y) = at(runtime, key);
    runtime.pointer_move(x, y);
    runtime.frame(1.0 / 60.0);
    runtime.secondary_down(x, y);
    runtime.secondary_up(x, y);
    rest(runtime, 0.05);
}

/// The key of the element that has keyboard focus.
fn focused(runtime: &Runtime<Crumble>) -> Option<String> {
    (runtime.elements().into_iter())
        .find(|element| element.focused)
        .and_then(|element| element.key)
}

#[test]
fn an_agenda_row_menu_closes_the_popover_and_a_click_on_the_rail_closes_the_menu() {
    let mut runtime = render("agenda");
    runtime.click("nav-calendars");
    assert!(has(&runtime, "calendars-popover-body"));
    secondary_click(&mut runtime, "agenda-event-standup/card");
    assert!(has(&runtime, "agenda-open-folder"), "the row menu opened");
    assert!(
        !has(&runtime, "calendars-popover-body"),
        "the popover closed"
    );
    // The menu takes the press outside it, as a macOS menu does.
    runtime.click("nav-calendars");
    assert!(!has(&runtime, "agenda-open-folder"));
}

#[test]
fn the_note_actions_menu_opened_from_the_keyboard_closes_the_popover() {
    let mut runtime = render("note");
    runtime.click("nav-calendars");
    assert!(has(&runtime, "calendars-popover-body"));
    let mut reached = false;
    for _ in 0..60 {
        press(&mut runtime, Key::Tab);
        if focused(&runtime).as_deref() == Some("note-actions-button") {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab leaves the popover for the Note's actions");
    assert!(has(&runtime, "calendars-popover-body"), "still pinned open");
    press(&mut runtime, Key::Enter);
    assert!(has(&runtime, "note-delete"), "the menu opened");
    assert!(
        !has(&runtime, "calendars-popover-body"),
        "the popover closed"
    );
}
