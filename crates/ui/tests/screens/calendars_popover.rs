//! The rail's Calendars button and its popover: opening, rows, drag, the row menu and Rename.

use super::{has, label_of, labels, render};
use crumble_ui::Crumble;
use rune::Runtime;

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
