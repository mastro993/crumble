# UI on Rune: one window state, plain sync types, jobs that report through the app handle

Crumble moves from GPUI and GPUI Kit to Rune and rune-kit. GPUI kept state in entities that views observe, and work in `Task`s a view held and dropped to cancel. Rune has neither: a window has one plain state `S`, a view is `fn(&S, &mut Cx<S>) -> El`, handlers get `&mut S` between frames, other threads reach `S` through `AppHandle::update`, and no job handle cancels. This ADR decides how Crumble's state is shaped under that model and who owns each piece. It supersedes, in [ADR 0002](0002-crates-split-on-gpui-boundary.md), the GPUI line (the question is now whether code needs Rune), `crumble-sync` as GPUI entities, `crumble-theme` as "unchanged", and the option "Abstract the executor so sync needs no GPUI". The rest of ADR 0002 stands.

Paths into Rune are in its repository at the pinned rev `2b8afc8b`. [Window state and jobs](../architecture/window-state.md) describes how the code follows these rules today: each job, the seams, the fixtures and the headless runs.

Amended once the units landed: a cancelled job keeps its running slot until its call returns (Jobs), and the seams fixtures and tests replace are enums, not traits (Fixtures).

## Rules

- **One window state, grouped by area.** `crumble-ui` defines one `Crumble` struct, the main window's `S`, whose fields are structs per area with their own methods. Views are free functions taking `&Crumble`; handlers are `|s: &mut Crumble, tx|` closures calling those methods. Rune gives a window one state and no lens onto part of it (`crates/rune-host/src/app/spec.rs:22-23`, `crates/rune/README.md:88-95`); rune-kit's stateful components take an accessor into it (`crates/rune-kit-core/src/shell/split.rs:244`). An action that crosses pages, such as an Event clicked in the Calendar page opening the Agenda page's detail, or a Suggestion's Record opening a page and starting a Recording, is a method on `Crumble`.
- **Who owns what.** Each piece of state has one owner and changes only through it:

  | State | Owner (field of `Crumble`) | Changed by |
  | --- | --- | --- |
  | `Store`, `Notes` | `store`, `notes` | their methods, on the UI thread |
  | Calendar access, Accounts, Calendars | `calendars: crumble_sync::CalendarSync` | `poll`, from EventKit |
  | The Calendar page's Events | `calendar.events: crumble_sync::CalendarEvents` | `poll`; the page asks for its Period |
  | The Agenda's Events and the days they cover | `agenda.events: crumble_sync::AgendaEvents` | `poll`; the list asks for more |
  | Today's Events, what was suggested this run, notification status, a click waiting for the first read, what posts notifications (`Notifier`) | `suggestions`, with its own `CalendarEvents` | `poll`, clicks, authorization answers |
  | Route and back/forward history | `shell.route`, `shell.history` (`route.rs`) | `navigate`, `go_back`, `go_forward` |
  | Sidebar width and collapsed state, shared by the Agenda list and Settings | `shell.sidebar: rune_kit::PaneState` | rune-kit's grip, the sidebar toggle, `Cmd-B` |
  | The open context menu (an Agenda row's, the Note actions), the open alert or question, the toast | `shell.menu: Option<OpenMenu>`, `shell.dialog: Option<OpenDialog>`, enums naming which; `shell.toast` | their trigger and close; a failed action |
  | Calendar view, Focused date, Week view's scroll, the Event card | `calendar` | toolbar and its shortcuts, scroll, hover |
  | Selected row, Now line hover, the list's scroll, the description or participants box | `agenda` | row press, hover, scroll, the header's Event buttons |
  | Settings section, Alias fields, Model pickers and their selects | `settings` | Settings' controls |
  | The shown Note, its title and Memo `TextEdit`s, unsaved edits, the open `Player` | `note` | the detail view |
  | The running `Recorder` and its target, a Note waiting on the microphone prompt, what reaches the Mac's audio (`Audio`) | `recording`, the running one in `recording.active` | Record and Stop, on any page |
  | Transcript queue, running job, failures | `transcription` | queue methods, job updates |
  | Summary queue, running job, failures | `summarization` | queue methods, job updates |
  | What runs a Transcript or a Summary (`Engines`) | `engines` | set once, by `Crumble::live` |
  | Local Models, downloads with progress, failures, the list's search, filters and sort | `local_models` | Download, Cancel, Delete, the filters, updates |
  | Which Providers have a key, where keys are kept (`Keychain`), the Models each listed, checks and listings running, the open Provider dialog | `providers`, the dialog in `providers.dialog` | key edits, checks, listings |
  | The Calendars popover: open, the drag that reorders, the row menu, the rename field, the custom color | `popover` | the rail's Calendars button, its rows and row menu |
  | The handle jobs report through | `app: Option<AppHandle<Crumble>>` | set once, by `Crumble::connect`: `attach_live` in `on_ready`, or a test |

  Focus, scroll offsets and hover stay in Rune, which keeps them per element key (`ARCHITECTURE.md:104-116`); state keeps only an offset a page puts back after another page showed, and hover that changes what is drawn. A text field's `TextEdit` and a select's open state sit in the field of the area that draws them (`crates/rune/README.md:285-296`). So a dialog with fields and checks of its own, as a Provider's dialog, lives in its area, not in `shell.dialog`, which names alerts and questions that hold only what they ask about.
- **Views only read.** What GPUI's `render` did to state (`maintain_agenda`, `maintain_note_detail`, `settle_calendars`) moves out: derived lists become `rune::Selector`s over `Tracked` fields, recomputed only when what they read changed (`crates/rune/README.md:111-130`), and a read the screen wants comes from a handler or `poll`. Views and `poll` take the time from `cx.wall_time()` and `tx.wall_time()`, never `Local::now()`, so a test can pin it.
- **One `poll`.** `AppSpec::poll` (`crates/rune-host/src/app/spec.rs:37-46`) calls `crumble::poll`, which takes landed EventKit reads, follows an EventKit change, posts the Suggestions due, samples a playing `Player`, and does whatever else a wake made due. It returns true only when something drawn changed, so a window at rest draws nothing (`crates/rune/README.md:401-404`).
- **`crumble-sync`: plain types on `rune-core`.** `CalendarSync`, `CalendarEvents` and `AgendaEvents` stay as plain structs the window state owns, keeping today's planning (`agenda::next_read`, staleness, the last failure). Their data sits in `Tracked` fields, so a `Selector` over them is reused until a read lands (`crates/rune-core/src/tracked.rs:1-8`), and the `reads()` counters go. The crate depends on `rune-core` alone, which has no GPU or window (`crates/rune-core/Cargo.toml:24-26`); `rune::Latest`, `Tracked` and `Waker` are its types re-exported (`crates/rune/src/lib.rs:27`, `:602`, `:828-834`, `:1027`).
  - **Reads off the main thread, stale ones dropped**: each type reads through a `rune_core::Latest`, where a request supersedes every earlier one (`crates/rune-core/src/latest.rs:16-35`), and `poll` takes the answer. A failed read keeps the last Events.
  - **EventKit's change observer** sets an `Arc<AtomicBool>` and calls a `Waker` made from the app handle (`crates/rune-core/src/lib.rs:151`); `CalendarSync::poll` swaps the flag, so a burst becomes one reload. Only `crumble-sync` calls EventKit's read and watch functions.
  - **Attached late, or never**: a sync type built for fixtures holds data and no reader. The live app attaches the observer and readers in `App::on_ready`, after the first frame, where Rune puts startup work that draws nothing (`crates/rune/README.md:398-400`).
- **Jobs: `rune::task::spawn`, reported through `AppHandle::update_if`, fenced by an `Attempt`.** A job runs its blocking domain call on Rune's task pool (`crates/rune-core/src/task.rs:170-187`), which starts a thread whenever none is free, so a long job holds up no other (`crates/rune-core/src/task/pool.rs:1-2`). It reports each step and its result with `app.update_if(move |s, _| ...)`, run on the UI thread in call order (`crates/rune-host/src/app/handle.rs:258-273`). Its record in state holds the `Attempt` it started with (`rune::machine::Seq`, `crates/rune-core/src/machine.rs:1-11`); an update whose attempt the record no longer holds changes nothing, so a newer request of the same kind, such as a newer check of a key, supersedes an older one by a new attempt. Rune's Settings example fences a background answer the same way (`examples/settings/src/main.rs:108-133`).
  - **A cancelled job keeps its slot until its call returns.** A waiting Transcript or Summary just leaves its queue. Cancelling a running one, or a download, marks its record and sets the job's `Arc<AtomicBool>` where the domain call stops on one, as a Local Model's worker and `Library::download` do. The record stays until the call returns; its answer is then dropped, and only then does the queue start its next job. A call into Swift or a remote Model cannot be stopped, so freeing the slot at once would run two of a queue's jobs together, for an answer nobody keeps.
  - **Timers are wakes, not jobs.** A redraw at the next minute or second is the view asking `cx.wake_at_wall_time`; a pause or tick `poll` acts on, such as a Memo save, a key's ping or the minute's Suggestions, is a keyed wake, re-checked after sleep and clock changes, which keeps ADR 0009's wake rule.
  - `rune::Latest` serves EventKit reads only: its requests share one process-wide limit of four at once (`crates/rune-core/src/latest/limiter.rs:11`, `:40-42`), so a 20 s ping on it would hold Agenda and Calendar reads back.
- **`Store` and `Notes` live in the window state and write on the UI thread**, as today: `Store` writes one row at a time (`crates/store/src/lib.rs:66-67`), and job results are stored through `Notes` as they land. Rune's state needs no `Send`. The live state opens both before the first frame; recovering Recordings a crash left and the Summary backlog move to `on_ready`.
- **Fixtures and tests replace the Mac through enums, not traits.** AGENTS.md adds a trait only for two real implementations, and a fixture is not one. So each place the live app reaches the Mac is an enum whose live variant does and whose others stay in the process: `Keychain::{Live, Memory}`, `Audio::{Mac, Silent}`, `Notifier::{Mac, Silent}`, and `Engines::{Mac, Silent, Scripted}`, with `Scripted` only under `cfg(test)`. A `fixture` module in `crumble-ui` builds a whole `Crumble` from data, with in-memory `Store` and `Notes` (their `in_memory` constructors made public), sync types holding fixture Events and no reader, and the in-memory or silent variant of every seam. Fixtures never reach EventKit, the microphone, notifications, Swift, a worker, the Keychain or the network: only `Crumble::live` sets the live variants, and EventKit is read once `attach_live` runs in `on_ready`, which headless runs skip (`crates/rune-host/src/app/headless.rs:22`).
  - `apps/desktop` builds the fixture when `rune::is_headless()` says the process runs `--snap`, `--tree`, `--script` or a listing, else the live state; scenes, each a `fn(&mut Crumble)`, apply on top, and the `screens` test renders them. The notification click handler is installed in `main` before `App::run`, only when not headless, so a click that launches Crumble still arrives (ADR 0009).
- **Crate boundaries.** `rune`, `rune-kit` and every other Rune crate but `rune-core` are used only by `crumble` (`apps/desktop`), `crumble-ui` and `crumble-theme`; `rune-core` by those three and `crumble-sync`. Domain crates (calendar, store, notes, audio, transcribe, local-models, summarize, remote, notify, eventkit, db) use no Rune crate. Every Rune crate comes from one git URL and rev in `[workspace.dependencies]`, else Cargo builds two copies (`crates/rune/README.md:31-33`). `scripts/check-crate-boundaries.py` enforces this in place of its GPUI groups, counting a dependency on one of the Rune users as one on Rune and checking the `rune::`, `rune_kit::` and `rune_core::` paths in source, and refuses `gpui`, `gpui-pre`, `gpui-kit` and `gpui-mcp` everywhere.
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
- **A trait per seam (EventKit, a clock, the Keychain, audio, notifications, the jobs' engines) with fakes**: AGENTS.md allows a trait only with two real implementations, and a fixture is not one; an enum variant that stays in the process, and leaving the live wiring out, do the same job.
- **Freeing a cancelled job's slot at once**: the queue's next job would start while the cancelled Swift or remote call still runs, two calls at once for one answer kept.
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

- `crumble-ui` holds no `Task`s and no entities; a job leaves a record with an attempt in state, and cancelling marks it.
- A blocking call already running still cannot be stopped: a cancelled Transcript or Summary finishes on its thread, holding its queue's slot, so the next job waits, and only its answer is dropped.
- Task pool threads have 2 MiB stacks (`crates/rune-core/src/task/pool.rs:35`); the Swift bridges, the worker launch and `ureq` run on them.
- `Store::in_memory` and `Notes::in_memory` become public; no other domain crate changes.
- `CLAUDE.md`, `CONTEXT.md` (where "view" means a GPUI view), `docs/architecture/native.md` and `scripts/check-crate-boundaries.py` change to say Rune.
- `gpui-mcp` goes; agents run Rune's headless `--snap`, `--tree` and `--script` on fixture state (`crates/rune/README.md:425-447`), with no Mac permissions and no running app.
- Minute redraws stop being timers: a view off screen asks for no wake.

## Sources

- Rune at `2b8afc8b`: `crates/rune/README.md`, `ARCHITECTURE.md`, `crates/rune-kit/README.md`, `crates/rune-core/src`, `crates/rune-host/src/app`, `examples/settings`, `themes/opencode`
- [ADR 0002](0002-crates-split-on-gpui-boundary.md), [ADR 0009](0009-suggestions-through-user-notifications.md), [ADR 0010](0010-local-models-through-transcribe-cpp-and-handys-list.md), [ADR 0011](0011-remote-providers-as-a-registry.md)
