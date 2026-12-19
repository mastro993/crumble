---
name: rune
description: Build, change and check Crumble's UI on Rune, the GPU Rust UI framework. Use when adding or changing a page, view, scene, fixture, theme token, menu or shortcut in `crates/ui`, `crates/theme` or `apps/desktop`, when looking up a Rune or rune-kit API, and when driving the running app or its headless snapshots.
---

# Crumble on Rune

[ADR 0012](../../../docs/adr/0012-ui-on-rune.md) is the source of truth for the state model, ownership table, jobs and crate boundaries; read it before you change what it decided. The working examples are `crates/ui/src/calendar/week.rs` (a view), `shell/chrome.rs` (chrome) and `fixture.rs` with `tests/screens.rs` (checks).

## Find the API before you use it

Rune's checkout is `~/.cargo/git/checkouts/rune-*/2b8afc8/` (the rev pinned in the root `Cargo.toml`). Never guess a method name.

- `rg <word> docs/api-index.md`: every public `El`, `Cx`, `Tx`, `App` and `AppSpec` method, one line each, with `file:line`.
- `rg <word> docs/kit-api-index.md`: rune-kit components and their builders.
- Read the source at that `file:line` for what the one-liner leaves out. `examples/` holds small apps (`settings`, `todo`, `kit-gallery`); `crates/rune/README.md` explains `Selector`, `Tracked`, `poll` and headless runs.

## Where code goes

- `rune`, `rune-kit` and `rune::` types appear only in `crumble` (`apps/desktop`), `crumble-ui` and `crumble-theme`; `rune_core::` also in `crumble-sync`. Domain crates stay free of Rune. `python3 scripts/check-crate-boundaries.py` enforces it.
- One window state: `Crumble` in `crates/ui/src/crumble.rs`, with a struct per area (`shell`, `calendar`, later `agenda`, `settings`, ...) and methods on `Crumble` for anything that crosses pages.
- Views only read. Handlers and `poll` change state. A read the screen needs comes from a handler or `poll`, never from a view.
- Domain rules, IO and persistence stay in domain crates; call `Store` and `Notes` methods from handlers.
- A file stays under 20,000 bytes: split a page into `foo.rs` plus a `foo/` folder.

## Add a page or a view

1. **State.** Add the area's struct as a field of `Crumble`, with its methods in an `impl Crumble` beside the page (see `calendar.rs`). Any piece of state has one owner (ADR 0012's table).
2. **Route.** A new page is a `Route` variant in `route.rs` (`title`, `fills_panel`, `scrolls_itself`), a rail button in `shell/rail.rs` (`icons_of` plus an outline and solid icon in `icons.rs`), and an arm in `panel` in `shell/chrome.rs`. Until ported, a page renders `title_only`.
3. **View.** `fn(&Crumble, &mut Cx<Crumble>) -> El`; a helper that needs no `Cx` omits it. Build with `col()`, `row()`, `el()`, `text()` and rune-kit builders `.build(kit(ui.dark))`.
4. **Handlers.** `|s: &mut Crumble| ...` or `|s: &mut Crumble, tx| ...`, calling a method on `Crumble`. Press handlers take plain `fn`s too.
5. **Keys and labels.** Put `.key(..)` on every element a test or the inspector must find, and `.label(..)` on every pressable or meaningful one: the key is the test's and the inspector's handle, the label is what VoiceOver reads and what `screens.rs` asserts. Existing keys: `nav-{route}`, `nav-back`, `page-{route}`, `calendar-title`, `week/{date}/{event.id}`. Repeated siblings get distinct keys built from ids or dates, never display names.
6. **Time.** Read it from `cx.wall_time()` (views) or `tx.wall_time()` (handlers), never `Local::now()`, so a test can pin it. Ask for a rebuild with `cx.wake_at_wall_time(next_minute)` only while the thing drawn changes (Week's Now line); a view that stops asking stops waking.
7. **Draw nothing at rest.** `poll` returns true only when something drawn changed; follow `crumble::poll`.

## Scenes, fixtures and `screens.rs`

- A scene is `(&'static str, fn(&mut Crumble))` in `SCENES` (`scenes.rs`), applied on top of fixture state: it navigates, opens a dialog, picks a date. `target/debug/crumble --list-scenes` lists them.
- `fixture::state(now)` builds the whole `Crumble` from data: in-memory `Store`, sync types from their `fixture` constructors with no reader, Events placed relative to `now`. New state a page shows gets fixture data here. The fixture touches no EventKit, microphone, Keychain, network or user database.
- `crates/ui/tests/screens.rs` renders each scene headless (`App::with_state(..).headless_runtime`, clock pinned with `set_wall_time`, two frames), then asserts on `accessibility_tree()`: the label of each key a page promises, and scroll offsets via `scroll_offset_f64(key)`. It also asserts the exact scene list, so adding a scene means adding its name there and a test that names its keys.
- Pure helpers (route history, row math) get plain `#[test]`s beside the code.

## Theme

`crumble_theme::surfaces(cx.system_dark())` returns the `Surfaces` palette (`shell`, `page`, `card`, `fill`, `ink`, `primary`, `muted`, `edge`, `danger`, `faint()`); `kit(dark)` returns the rune-kit `Kit` for components and typography (`k.ty.text_xsmall`). Both are built once per mode. A new color is a field on `Surfaces` in both palettes; a new size is a `const` in `crumble-theme`. Views hold no literal colors or sizes shared across pages.

Crumble draws its own header, rail and panel in `shell/chrome.rs`: rune-kit's `Toolbar` (`TOOLBAR_HEIGHT` 48) and `SplitView` (a 48-point titlebar band unless `.titlebar(false)`) draw bands that do not match the 42 pt header.

## Keyboard and menus

- Shortcuts are `MenuItem`s with key equivalents in `apps/desktop/src/main.rs`: `MenuItem::new(title, |s, tx| ..).id(..).menu("View").key_equivalent("mod+left".parse::<Shortcut>()?)`. Add `.keys_first()` so a focused field takes the chord first. The action is a `pub` method on `Crumble` that no-ops off its page (`calendar_step`).
- Any clickable element that is not a rune-kit button takes `.on_press` (the button role), `.focusable(true)` (a Tab stop) and `.press_on_return()` (Return presses it as Space does), as `calendar/chip.rs` does. `.hover(..)` and `.press(..)` style it.
- Update the shortcut tables in the `docs/architecture/` page that describes the area.

## Window chrome

`App::titlebar(Titlebar::new(HEADER_HEIGHT))` leaves the traffic lights over Crumble's own header. The header row sets `.window_drag()` (drag moves the window, a double click zooms it); start its leading content at `cx.chrome_insets().leading`. A control with `.on_press` keeps its own presses and is not a drag region; use `.no_window_drag()` for gaps between controls.

## Run and check

Build first with `cargo build -p crumble`.

**Headless, fixture state, never live data.** Run the bare binary, no window and no Mac permissions:

```sh
target/debug/crumble --scene calendar-week --snap out.png
target/debug/crumble --scene calendar-week --tree tree.json
```

`rune::is_headless()` selects the fixture in `main.rs`. Read the PNG to judge looks; read the tree for keys, rects and labels.

**Live, signed.** Calendar access needs the signed bundle, which `cargo run` builds through `scripts/macos-runner.sh` (it passes the arguments through):

```sh
cargo run -p crumble --locked -- --inspect-socket /tmp/crumble-inspect.sock
rune inspect --socket /tmp/crumble-inspect.sock tree        # prints the revision
rune inspect --socket /tmp/crumble-inspect.sock action --revision <n> --key nav-calendar click
rune inspect --socket /tmp/crumble-inspect.sock snap out.png
rune inspect --socket /tmp/crumble-inspect.sock call quit '{"confirm":true}'
```

Subcommands: `hello`, `windows`, `tree`, `tree-diff`, `a11y-audit`, `action`, `input`, `snap`, `wait`, `clock`, `call`, `mcp`; `rune inspect --help` has the flags. An `action` fails on a stale revision, so take a fresh `tree` first. `.mcp.json` runs `rune inspect --socket /tmp/crumble-inspect.sock mcp` for the same socket. Install the CLI with `cargo install --git https://github.com/anomalyco/rune --rev 2b8afc8b3c9e9a160ffa46920ec613a48fa97b7e rune-cli`. A live run shows the user's real Calendars: quit it when done and never paste what it shows into a PR or an issue.

Then the four checks in `AGENTS.md`, and the pages in `docs/architecture/` that describe what you changed.

## Rune gaps

Workarounds in the code today; look for a Rune answer in the indexes before copying one.

- **Scroll position survives leaving the page** in a field of the page state (`hours_scroll`): `on_scroll_offset_state` writes it (with `tx.live_only()`), `on_mount` replays it with `tx.scroll_to_y(key, ..)`. The first value is the opening offset (08:00).
- **Overlapping Event blocks**: `crumble_calendar::events::columns` gives each block a column and a width; the block sits in an `.absolute(0.0, top)` wrapper with `.grid_columns(&vec![GridTrack::new(0.0, 1.0); width])` and takes `.grid_place(column, 1, 0, 1)` (`week.rs`, `day_blocks`).
