//! Native desktop lifecycle: the window, its menus and key bindings, and the two ways to start:
//! live on the Mac's data, or headless on fixture state.

use crumble_theme::HEADER_HEIGHT;
use crumble_ui::{Crumble, app, fixture};
use rune::{App, AppHandle, MenuItem, Shortcut, Titlebar};

fn main() -> std::process::ExitCode {
    // A Local Model's worker is this binary started again (ADR 0010); it never opens a window.
    if let Some(code) = crumble_transcribe::run_if_asked() {
        return code;
    }
    if let Err(error) = run() {
        eprintln!("Could not start Crumble: {error}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

fn run() -> anyhow::Result<()> {
    // `--snap`, `--tree`, `--script` and listings run headless: they get fixture state, so they
    // ask the Mac for nothing and never touch the user's database.
    let headless = rune::is_headless();
    let app = app()
        .init(move || {
            if headless {
                fixture::state(chrono::Local::now())
            } else {
                Crumble::live()
            }
        })
        .titlebar(Titlebar::new(HEADER_HEIGHT))
        .app_id("crumble");
    let app = menus(app)?;
    if headless {
        app.run();
    } else {
        // EventKit starts reading after the first frame, so the window opens at once.
        let handle = app.handle();
        Crumble::hear_suggestion_clicks(&handle);
        app.on_ready(move |_| attach(&handle)).run();
    }
    Ok(())
}

/// Starts the readers that wake the window: EventKit's observer and its reads.
fn attach(handle: &AppHandle<Crumble>) {
    let readers = handle.clone();
    handle.update(move |crumble, tx| crumble.attach_live(&readers, tx.wall_time()));
}

/// The View and Go menus. Rune supplies the app menu with Quit. Previous, Next and Today act
/// only on the Calendar page, and Toggle Sidebar only on the Agenda page.
fn menus(app: App<Crumble>) -> anyhow::Result<App<Crumble>> {
    let item =
        |title: &str, id: &str, menu: &str, keys: &str, action: fn(&mut Crumble, &mut rune::Tx)| {
            anyhow::Ok(
                MenuItem::new(title, action)
                    .keys_first()
                    .id(id)
                    .menu(menu)
                    .key_equivalent(keys.parse::<Shortcut>()?),
            )
        };
    let app = app
        .menu_item(item("Today", "view-today", "View", "mod+t", |s, tx| {
            s.calendar_today(tx.wall_time())
        })?)
        .menu_item(item(
            "Previous Period",
            "view-previous",
            "View",
            "mod+left",
            |s, _| s.calendar_step(false),
        )?)
        .menu_item(item(
            "Next Period",
            "view-next",
            "View",
            "mod+right",
            |s, _| s.calendar_step(true),
        )?)
        .menu_item(item(
            "Toggle Sidebar",
            "view-sidebar",
            "View",
            "mod+b",
            |s, tx| {
                s.toggle_sidebar();
                tx.animated();
            },
        )?)
        .menu_item(item("Back", "go-back", "Go", "mod+[", |s, _| s.go_back())?)
        .menu_item(item("Forward", "go-forward", "Go", "mod+]", |s, _| {
            s.go_forward()
        })?);
    #[cfg(debug_assertions)]
    let app = app.menu_item(item(
        "Suggest Sample Meeting",
        "debug-suggest-sample",
        "Debug",
        "mod+alt+shift+s",
        |s, tx| s.suggest_sample(tx),
    )?);
    Ok(app)
}
