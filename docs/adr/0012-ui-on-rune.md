# UI on Rune: one window state, plain sync types, jobs that report through the app handle

Crumble moves from GPUI and GPUI Kit to Rune and rune-kit. GPUI kept state in entities that views observe, and work in `Task`s a view held and dropped to cancel. Rune has neither: a window has one plain state `S`, a view is `fn(&S, &mut Cx<S>) -> El`, handlers get `&mut S` between frames, other threads reach `S` through `AppHandle::update`, and no job handle cancels. This ADR decides how Crumble's state is shaped under that model and who owns each piece. It supersedes, in [ADR 0002](0002-crates-split-on-gpui-boundary.md), the GPUI line (the question is now whether code needs Rune), `crumble-sync` as GPUI entities, `crumble-theme` as "unchanged", and the option "Abstract the executor so sync needs no GPUI". The rest of ADR 0002 stands.

Paths into Rune are in its repository at the pinned rev `2b8afc8b`.

## Rules

- **One window state, grouped by area.** `crumble-ui` defines one `Crumble` struct, the main window's `S`, whose fields are structs per area with their own methods. Views are free functions taking `&Crumble`; handlers are `|s: &mut Crumble, tx|` closures calling those methods. Rune gives a window one state and no lens onto part of it (`crates/rune-host/src/app/spec.rs:22-23`, `crates/rune/README.md:88-95`); rune-kit's stateful components take an accessor into it (`crates/rune-kit-core/src/shell/split.rs:244`). An action that crosses pages, such as an Event clicked in the Calendar page opening the Agenda page's detail, or a Suggestion's Record opening a page and starting a Recording, is a method on `Crumble`.
- **Who owns what.** Each piece of state has one owner and changes only through it:

  | State | Owner (field of `Crumble`) | Changed by |
  | --- | --- | --- |
  | `Store`, `Notes` | `store`, `notes` | their methods, on the UI thread |
  | Calendar access, Accounts, Calendars | `calendars: crumble_sync::CalendarSync` | `poll`, from EventKit |
  | The Calendar page's Events | `calendar.events: crumble_sync::CalendarEvents` | `poll`; the page asks for its Period |
  | The Agenda's Events and the days they cover | `agenda.events: crumble_sync::AgendaEvents` | `poll`; the list asks for more |
  | Today's Events, what was suggested this run, notification status, a click waiting for the first read | `suggestions`, with its own `CalendarEvents` | `poll`, clicks, authorization answers |
  | Route and back/forward history | `shell.route`, `shell.history` (today's `route.rs`) | `navigate`, `go_back`, `go_forward` |
  | Sidebar width and collapsed state, shared by the Agenda list and Settings | `shell.sidebar: rune_kit::PaneState` | rune-kit's grip and toggle, `Cmd-B` |
  | The open menu, select or combo box; the open dialog or alert | `shell.menu: Option<OpenMenu>`, `shell.dialog: Option<OpenDialog>`, enums naming which | their trigger and close |
  | Calendar view, Focused date | `calendar` | toolbar and its shortcuts |
  | Selected row, Now line hover | `agenda` | row press, the Now line's hover handler |
  | Settings section, Alias fields, Model pickers | `settings` | Settings' controls |
  | The shown Note, its title and Memo `TextEdit`s, unsaved edits, the open `Player` | `note` | the detail view |
  | The running `Recorder` and its target | `recording: Option<Recording>` | Record and Stop, on any page |
  | Transcript queue, running job, failures | `transcription` | queue methods, job updates |
  | Summary queue, running job, failures | `summarization` | queue methods, job updates |
  | Local Models, downloads with progress, failures | `local_models` | Download, Cancel, Delete, updates |
  | Which Providers have a key, the Models each listed, checks and listings running, the open Provider dialog | `providers`, the dialog in `providers.dialog` | key edits, checks, listings |
  | The handle jobs report through | `app: AppHandle<Crumble>`, added with the first job | set once, by `Crumble::attach_live` in `on_ready` |

  Focus, scroll offsets and hover are not in `Crumble`: Rune's runtime keeps them per element key (`ARCHITECTURE.md:104-116`), and Crumble asks for them through `Tx`, such as `tx.focus` (`crates/rune-el/src/el/tx/focus.rs:51`) or `tx.scroll_to_y` to open Week view at 8:00 (`crates/rune-el/src/el/tx/scroll.rs:359`). The exception is an offset a page keeps while another page is on screen, such as Week view's hours: `on_scroll_offset_state` writes it to the page's area and the page's `on_mount` puts it back with `tx.scroll_to_y`, since the page's elements leave the tree while another page shows. Hover lands in state only where it changes what is drawn, as the Now line's seconds. A text field's `TextEdit` sits in its owner's field (`crates/rune/README.md:285-296`). So a dialog with fields and checks of its own, as a Provider's dialog, lives in its area, not in `shell.dialog`, which names alerts and dialogs that hold no state.
- **Views only read.** What GPUI's `render` did to state (`maintain_agenda`, `maintain_note_detail`, `settle_calendars`) moves out: derived lists, such as the Agenda's rows, become `rune::Selector`s over `Tracked` fields, recomputed only when what they read changed (`crates/rune/README.md:111-130`); a read the screen wants, such as older Agenda days, comes from a handler, such as `El::on_visible` on a sentinel at the list's end (`crates/rune-el/src/el/layout_watch.rs:548`), or from `poll`. Views and `poll` take the time from `cx.wall_time()` and `tx.wall_time()` (`crates/rune-el/src/runtime/cx/clock.rs:54`, `crates/rune-el/src/el/tx.rs:513`), never `Local::now()`, so a test can pin it.
- **One `poll`.** `AppSpec::poll` (`crates/rune-host/src/app/spec.rs:37-46`) calls `Crumble::poll`, which takes landed EventKit reads, follows an EventKit change, posts the Suggestions due and samples a playing `Player`. It returns true only when something drawn changed, so a window at rest draws nothing (`crates/rune/README.md:401-404`).
- **`crumble-sync`: plain types on `rune-core`.** `CalendarSync`, `CalendarEvents` and `AgendaEvents` stay as plain structs the window state owns, keeping today's planning (`agenda::next_read`, staleness, the last failure). Their data sits in `Tracked` fields, so a `Selector` over them is reused until a read lands (`crates/rune-core/src/tracked.rs:1-8`), and the `reads()` counters go. The crate depends on `rune-core` alone, which has no GPU or window (`crates/rune-core/Cargo.toml:24-26`); `rune::Latest`, `Tracked` and `Waker` are its types re-exported (`crates/rune/src/lib.rs:27`, `:602`, `:828-834`, `:1027`).
  - **Reads off the main thread, stale ones dropped**: each type holds a `rune_core::Latest`. A request supersedes every earlier one: one not started never runs, one running finishes and its answer is dropped (`crates/rune-core/src/latest.rs:16-35`). The work runs on Rune's task pool, and `poll` takes the answer (`crates/rune-core/src/latest.rs:657-664`). A failed read keeps the last Events.
  - **EventKit's change observer**, called on EventKit's threads, sets an `Arc<AtomicBool>` and calls a `Waker` (`crates/rune-core/src/lib.rs:151`) made from the app handle, `Arc::new(move || handle.wake())` (`crates/rune-core/src/latest.rs:444-447`, `crates/rune-host/src/app/handle.rs:36-39`). `CalendarSync::poll` swaps the flag, so a burst becomes one reload; the access prompt's answer goes the same way. Only `crumble-sync` calls EventKit's read and watch functions.
  - **Attached late, or never**: a sync type built for fixtures holds data and no reader. The live app attaches the observer and readers in `App::on_ready`, after the first frame, where Rune puts startup work that draws nothing (`crates/rune/README.md:398-400`); headless runs skip `on_ready` (`crates/rune-host/src/app/headless.rs:22`).
- **Jobs: `rune::task::spawn`, reported through `AppHandle::update_if`, fenced by an `Attempt`.** A job runs its blocking domain call on Rune's task pool (`crates/rune-core/src/task.rs:170-187`), which starts a thread whenever none is free, so a long job holds up no other (`crates/rune-core/src/task/pool.rs:1-2`). It reports each step and its result with `app.update_if(move |s, _| ...)`, run on the UI thread in call order (`crates/rune-host/src/app/handle.rs:258-273`). Its record in state holds the `Attempt` it started with (`rune::machine::Seq`, `crates/rune-core/src/machine.rs:1-11`); an update whose attempt the record no longer holds changes nothing. Cancelling is dropping the record, or giving it a new attempt, and setting the job's `Arc<AtomicBool>` where the domain call stops on one. Rune's Settings example fences a background answer the same way (`examples/settings/src/main.rs:108-133`).

  | Work | Runs | Reports | Cancelled by | Owner |
  | --- | --- | --- | --- | --- |
  | Transcript queue | one job at a time; queue, consent re-check and choice of Transcriber stay on the UI thread | `update_if` per stage and at the end; stored through `Notes` | leaving the queue, or the running record dropped; the flag stops a Local Model's worker, Apple's and remote calls finish and are dropped | `transcription` |
  | Summary queue | as Transcripts | as Transcripts | the record dropped | `summarization` |
  | Local Model downloads | one job each, several at once | `update_if` per thousandth | Cancel sets the flag `Library::download` checks, keeping the partial file | `local_models` |
  | Key checks (pings), Model listings | one job per ping | `update_if`, fenced per Provider and purpose (typed key, saved key, a section's listing) | a newer check of that kind; closing a dialog keeps the typed key's attempt in `providers`, so a key that passes is kept | `providers` |
  | Pause before a typed key is pinged | keyed wake, `tx.wake_after_key` (`crates/rune-el/src/el/tx/wake.rs:109`) | `poll` pings when due | another edit re-arms it | `providers` |
  | Minute redraw of Week view's time line and the Now line | no job: the view asks `cx.wake_at_wall_time(next minute)`, or next second while the Now line shows seconds (`crates/rune-el/src/runtime/cx/clock.rs:65-76`) | the view rebuilds | the view stops asking | none |
  | Suggestions each minute | `poll`, woken by `tx.wake_at_wall_time_key` (`crates/rune-el/src/el/tx/wake.rs:130`), re-checked after sleep and clock changes (`wake.rs:115-121`), keeping ADR 0009's wake rule | `poll` posts them | runs while the app runs | `suggestions` |
  | Recorder's elapsed time | no job: computed from the start and `cx.wall_time()`, rebuilt at the next whole second | the view | the Recording stops | `recording` |
  | Player position | `poll` while playing copies `player.position()` and re-arms a 200 ms keyed wake; pauses the engine at the end | `poll` | Pause, or the Player closing | `note` |
  | Memo save once typing pauses | keyed wake | `poll` saves through `Notes` | a keystroke re-arms it | `note` |
  | Microphone and notification permission answers, notification clicks | macOS's threads | `app.update` | none | `recording`, `suggestions` |

  `rune::Latest` serves EventKit reads only: its requests share one process-wide limit of four at once (`crates/rune-core/src/latest/limiter.rs:11`, `:40-42`), so a 20 s ping on it would hold Agenda and Calendar reads back.
- **`Store` and `Notes` live in the window state and write on the UI thread**, as today: `Store` writes one row at a time (`crates/store/src/lib.rs:66-67`), and job results are stored through `Notes` as they land (`crates/ui/src/native_view/notes/transcript.rs:3-4`). Rune's state needs no `Send`. The live state opens both before the first frame; recovering Recordings a crash left and the Summary backlog move to `on_ready`.
- **Fixtures, with no trait.** A `fixture` module in `crumble-ui` builds a whole `Crumble` from data: an in-memory `Store` and `Notes` (their private `in_memory` constructors become public), sync types loaded with fixture Accounts, Calendars and Events and no reader, Notes with Transcripts and Summaries written through `Notes`, and `Providers` with the keys the fixture calls saved, in memory (`Keychain::Memory`, an enum variant, not a trait). Events are placed relative to a `now` the caller passes. Nothing in it reads EventKit, the microphone, the Keychain or the network, because that wiring lives only in the live constructor and `on_ready`.
  - `apps/desktop` builds state with `App::init` (`crates/rune-host/src/app/run.rs:150-159`): the fixture when `rune::is_headless()` says the process runs `--snap`, `--tree`, `--script` or a listing (`crates/rune-host/src/app/app_args.rs:136-152`), else the live state. Scenes are `AppSpec::scenes`, each a `fn(&mut Crumble)` applied on top (`crates/rune-host/src/app/spec.rs:24-26`, `run.rs:150-152`) that opens a page, dialog or state; `crumble-ui` exports the list for the app and the test. The notification click handler is installed in `main` before `App::run`, with the app's handle, and only when not headless, so a click that launches Crumble still arrives (ADR 0009).
  - `cargo test -p crumble-ui --test screens` seeds the same app with `App::with_state(fixture::state(now))` (the fixture takes the app's handle once a job reports through it), drives `App::headless_runtime` (`crates/rune-host/src/app/headless.rs:6-27`), whose handle updates apply each frame, and pins the views' clock with `Runtime::set_wall_time(now)` (`crates/rune-runtime/src/runtime/api/settings.rs:722-728`). For each scene it renders a frame and checks the keys and accessibility labels it expects.
- **Crate boundaries.** `rune`, `rune-kit` and every other Rune crate but `rune-core` are used only by `crumble` (`apps/desktop`), `crumble-ui` and `crumble-theme`; `rune-core` by those three and `crumble-sync`. Domain crates (calendar, store, notes, audio, transcribe, local-models, summarize, remote, notify, eventkit, db) use no Rune crate. Every Rune crate comes from one git URL and rev in `[workspace.dependencies]`, else Cargo builds two copies (`crates/rune/README.md:31-33`). `scripts/check-crate-boundaries.py` replaces its GPUI groups with:
  - `RUNE_USERS = {crumble, crumble-ui, crumble-theme}` for every `rune*` package but `rune-core`, where depending on one of the three counts as depending on Rune, as `GPUI_USERS` does today;
  - `RUNE_CORE_USERS = RUNE_USERS | {crumble-sync}` for `rune-core`;
  - source tokens `rune::` and `rune_kit::` outside `RUNE_USERS`, `rune_core::` outside `RUNE_CORE_USERS`;
  - `gpui`, `gpui-pre`, `gpui-kit` and `gpui-mcp` refused everywhere.
- **Shortcuts are menu items.** Each shortcut is an `App::menu_item` with a key equivalent in `apps/desktop`, marked `keys_first` so a focused field or an `on_key` handler takes the chord before the menu. Rune cannot enable or disable a menu item at runtime, so an action that belongs to one page does nothing on the others.
- **The theme builds the `Kit`.** `crumble-theme` depends on `rune-kit` and exports `kit(dark) -> &'static Kit`, built once per mode from Crumble's palette, beside its dimensions. Rune's OpenCode theme is a crate of this shape (`themes/opencode/Cargo.toml:14-17`, `themes/opencode/src/lib.rs:152-156`, `crates/rune-kit/README.md:19`).

## Considered Options

- **One flat struct**, as `NativeView` is today with about thirty fields: one owner per piece too, but nothing groups a page's or a job's state, and every method sees every field.
- **Per-page state behind accessors and messages**, each page reached through `Fn(&mut Crumble) -> &mut Page` as rune-kit's components are, cross-page actions sent as messages to a root dispatcher: most actions touch `Store`, `Notes`, the route and another page at once, so every page would need a message enum and the root a dispatcher, enforcing no rule Crumble has.
- **`crumble-sync` on `rune`**: `AppHandle<S>` names the window state, which lives in `crumble-ui`, so sync would need generics or a cycle, and would compile the renderer to read EventKit.
- **`crumble-sync` with no Rune dependency**, on std threads and its own generation counters: it rebuilds `Latest`, the hand-rolled threading ADR 0002 turned down.
- **Folding `crumble-sync` into `crumble-ui`**: one crate fewer, but EventKit reads beside views, and their tests compiling Rune.
- **The observer calling `AppHandle::update` per change**: sync would need the UI's state type, and a burst of 100 notifications would queue 100 reloads; the flag makes it one (prototype below).
- **`rune::Latest` for every job**: its limit of four is process-wide, so pings or downloads on it hold EventKit reads back (prototype below), and it keeps only the newest answer, while progress is a stream.
- **Job updates over `mpsc` channels in state, drained by `poll`**: the same result as `update_if`, plus a receiver per job to drain.
- **A `rune::task::queue` service per queue** (`crates/rune-core/src/task/queue.rs:6-12`): the queue would live twice, in the service and in the state the Transcript tab reads, and a waiting Note could not be removed or re-checked for consent on its turn.
- **A source trait (EventKit, a clock, a key store) with fakes**: CLAUDE.md allows a trait only with two real implementations, and a fixture is not one; leaving the live wiring out does the same job.
- **Headless runs on the real database and EventKit**: output would depend on the Mac, need calendar and microphone access, and a debug `--snap` would migrate the user's database.
- **`Store` and `Notes` behind a writer thread**: reads would cross threads too or need a second connection, for one-row writes no frame notices.
- **The `Kit` built in `crumble-ui`, `crumble-theme` dropped**: one crate fewer, but the palette-to-`Kit` mapping is pure and tested alone, as Rune's own themes are.

## Prototypes

Throwaway, against the pinned rev on toolchain 1.100.0, one binary with `PROTO` picking the variant.

- `PROTO=latest-cap`, four 2 s `Latest` requests then an instant read on a fifth: `pings_on_latest=true: read landed 'events' after 2.005481625s`. `PROTO=spawn-pings`, the four on `task::spawn`: `pings_on_latest=false: read landed 'events' after 66.643041ms`.
- `PROTO=handle`, a `task::spawn` job reporting through `update_if` with an `Attempt`, cancelled after its first step, then a second job, in `App::headless_runtime`: `progress=[(1, 1), (2, 1), (2, 2), (2, 3)] done=[2] dropped=1 running=None`.
- `PROTO=observer`, 100 notifications from a foreign thread: `100 notifications, 100 wakes, 1 reloads after 4 frames`.
- `--tree tree.json --scene agenda`: `rune::is_headless() = true`, `init built fixture state`, `page: agenda`, and `on_ready` never ran.

## Consequences

- `crumble-ui` holds no `Task`s and no entities; a job leaves a record with an attempt in state, and dropping it cancels.
- A blocking call already running still cannot be stopped: a cancelled Transcript or Summary finishes on its thread and only its answer is dropped.
- Task pool threads have 2 MiB stacks (`crates/rune-core/src/task/pool.rs:35`); the Swift bridges, the worker launch and `ureq` run on them.
- `Store::in_memory` and `Notes::in_memory` become public; no other domain crate changes.
- `CLAUDE.md`, `CONTEXT.md` (where "view" means a GPUI view), `docs/architecture/native.md` and `scripts/check-crate-boundaries.py` change to say Rune.
- `gpui-mcp` goes; agents run Rune's headless `--snap`, `--tree` and `--script` on fixture state (`crates/rune/README.md:425-447`), with no Mac permissions and no running app.
- Minute redraws stop being timers: a view off screen asks for no wake.

## Sources

- Rune at `2b8afc8b`: `crates/rune/README.md`, `ARCHITECTURE.md`, `crates/rune-kit/README.md`, `crates/rune-core/src`, `crates/rune-host/src/app`, `examples/settings`, `themes/opencode`
- [ADR 0002](0002-crates-split-on-gpui-boundary.md), [ADR 0009](0009-suggestions-through-user-notifications.md), [ADR 0010](0010-local-models-through-transcribe-cpp-and-handys-list.md), [ADR 0011](0011-remote-providers-as-a-registry.md)
