//! The keyboard reaches what the pointer presses: Tab focuses each button, with macOS's Keyboard
//! navigation off as well as on, and Return presses the one it reached.

use super::{has, is_selected, now, render};
use crumble_ui::{Crumble, SIZE, app, fixture};
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use std::time::SystemTime;

/// A key going down and coming up, then two frames: a focused element answers Return when the
/// key comes up.
fn press(runtime: &mut Runtime<Crumble>, key: Key) {
    let event = KeyEvent {
        key,
        mods: Mods::default(),
    };
    runtime.key(event.clone());
    runtime.key_up(event);
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
}

/// The key of the element that has keyboard focus.
fn focused(runtime: &Runtime<Crumble>) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.focused)
        .and_then(|element| element.key)
}

/// Presses Tab until the element keyed `key` has focus; false if 100 Tabs never reach it.
fn tab_to(runtime: &mut Runtime<Crumble>, key: &str) -> bool {
    for _ in 0..100 {
        if focused(runtime).as_deref() == Some(key) {
            return true;
        }
        press(runtime, Key::Tab);
    }
    false
}

#[test]
fn tab_reaches_the_rail_with_keyboard_navigation_off_and_return_opens_its_page() {
    let mut state = fixture::state(now());
    let app = app();
    state.connect(&app.handle());
    let mut runtime = app
        .with_state(state)
        .headless_runtime(SIZE, Env::new(false, 1.0));
    runtime.set_full_keyboard_access(false);
    runtime.set_wall_time(SystemTime::from(now()));
    runtime.frame(0.0);
    runtime.frame(1.0 / 60.0);
    assert!(tab_to(&mut runtime, "nav-agenda"), "Tab reaches the rail");
    press(&mut runtime, Key::Enter);
    assert!(has(&runtime, "page-agenda"), "Return opens the Agenda");
}

#[test]
fn tab_reaches_an_agenda_row_and_return_selects_it() {
    let mut runtime = render("agenda");
    let row = "agenda-event-lunch/card";
    assert!(!is_selected(&runtime, row));
    assert!(tab_to(&mut runtime, row), "Tab reaches the row");
    press(&mut runtime, Key::Enter);
    assert!(is_selected(&runtime, row), "Return selects the row");
}
