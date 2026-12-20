# Window state and jobs

Part of the [native architecture](native.md): how `crates/ui` holds the window's state, reads EventKit, runs work off the UI thread, and builds fixture state. [ADR 0012](../adr/0012-ui-on-rune.md) records what was decided and why, and its table says which area of `Crumble` owns what. Paths into Rune are in its repository at the pinned rev `2b8afc8b`.

## State

- `Crumble` (`crates/ui/src/crumble.rs`) is the main window's state `S`, one struct with a field per area; [native.md](native.md) lists the areas. Views are free functions taking `&Crumble`; handlers are `|s: &mut Crumble, tx|` closures calling methods on it, and an action that crosses pages, such as `Crumble::open_event`, is a method on `Crumble`.
- Focus, scroll offsets and hover are not in `Crumble`: Rune keeps them per element key (`ARCHITECTURE.md:104-116`), and handlers ask for them through `Tx`, such as `tx.focus` (`crates/rune-el/src/el/tx/focus.rs:51`) or `tx.scroll_to_y` (`crates/rune-el/src/el/tx/scroll.rs:359`).
- An offset a page keeps while another page shows, as Week view's hours (`calendar.hours_scroll`, first 08:00) and the Agenda list's (`agenda.offset`), is written to the page's area by `on_scroll_offset_state` and put back by the page's `on_mount` with `tx.scroll_to_y`, since the page's elements leave the tree while another page shows.
- Hover lands in state only where it changes what is drawn: the Now line's seconds (`agenda.over_now`), the Event card's open and close delays (`calendar.card`), and the Calendars popover a resting pointer opens (`popover.state`).
- A text field's `TextEdit` sits in its owner's field (`crates/rune/README.md:285-296`), and a select's or combo box's open state (`SelectState`, `ComboboxState`) in the area that draws it, as `settings.first_day` or `local_models.sort_select`. So a dialog with fields and checks of its own, as a Provider's dialog, lives in its area (`providers.dialog`); `shell.dialog` names the alerts and questions, which hold only what they ask about.
- Derived lists, such as the Agenda's rows and the Local Models list, are `rune::Selector`s over `Tracked` fields, recomputed only when what they read changed (`crates/rune/README.md:111-130`). A read the screen wants comes from a handler or `poll`: the Agenda list's scroll handler marks it near its end (`agenda.near_end`), and `poll` reads older days.
- Views and `poll` take the time from `cx.wall_time()` and `tx.wall_time()` (`crates/rune-el/src/runtime/cx/clock.rs:54`, `crates/rune-el/src/el/tx.rs:513`), never `Local::now()`, so a test pins it.

## `poll`

`AppSpec::poll` (`crates/rune-host/src/app/spec.rs:37-46`) calls `crumble::poll`, which takes the EventKit reads that landed and follows an EventKit change; reads the Agenda again after the day or the shown Calendars change, and further back near the list's end; follows the selected row's Note and saves a Memo whose pause is over; samples a running Recorder's silent tracks and a playing Player; drops a toast whose time is up; posts the Suggestions due; reads the untranscribed Recordings again; notices Settings shown or left, and while it shows asks again, at most once a second, whether Apple's Model can run; pings a typed key whose pause is over; and moves the Event card's delays. It returns true only when something drawn changed, so a window at rest draws nothing (`crates/rune/README.md:401-404`); only the Agenda's first read fades in.

## Reading EventKit

- `CalendarSync`, `CalendarEvents` and `AgendaEvents` (`crates/sync`) keep their data in `Tracked` fields (`crates/rune-core/src/tracked.rs:1-8`), so a `Selector` over them is reused until a read lands, with the planning beside it: `agenda::next_read`, staleness, the last failure.
- Each reads through a `rune_core::Latest`: a request supersedes every earlier one; one not started never runs, one running finishes and its answer is dropped (`crates/rune-core/src/latest.rs:16-35`). The read runs on Rune's task pool, and `poll` takes the answer (`latest.rs:657-664`). A failed read keeps the last Events.
- EventKit's change observer, called on EventKit's threads, sets an `Arc<AtomicBool>` and calls a `Waker` made from the app handle, `Arc::new(move || handle.wake())` (`crates/rune-core/src/latest.rs:444-447`, `crates/rune-host/src/app/handle.rs:36-39`). `CalendarSync::poll` swaps the flag, so a burst of changes becomes one reload; the access prompt's answer goes the same way.
- `Crumble::attach_live` runs from `App::on_ready`, after the first frame (`crates/rune/README.md:398-400`): it sets the app handle, finishes Recordings a crash left, reads whether Apple's Model can run, queues the Summary backlog, attaches the observer and the readers, and reads the notification permission. Headless runs skip `on_ready` (`crates/rune-host/src/app/headless.rs:22`).

## Jobs

A job runs its blocking domain call with `rune::task::spawn` (`crates/rune-core/src/task.rs:170-187`) and reports through `AppHandle::update_if`, run on the UI thread in call order (`crates/rune-host/src/app/handle.rs:258-273`). Its record holds the `Attempt` it started with (`rune::machine::Seq`, `crates/rune-core/src/machine.rs:1-11`), and an update whose attempt the record no longer holds changes nothing.

| Work | Runs | Reports | Cancelled by | Owner |
| --- | --- | --- | --- | --- |
| Transcript queue | one job at a time; the queue, the consent re-check and the choice of Transcriber stay on the UI thread | `update_if` per stage and at the end; stored through `Notes` | leaving the queue; a running job is marked cancelled and its flag stops a Local Model's worker, while Apple's and remote calls run on. Its record keeps the running slot until the call returns, then its answer is dropped and the next job starts | `transcription` |
| Summary queue | as Transcripts | `update_if` with progress and at the end | as Transcripts, with no flag: every call runs on | `summarization` |
| Local Model downloads | one job each, several at once | `update_if` per thousandth | Cancel sets the flag `Library::download` checks, keeping the partial file; the record stays until the job ends | `local_models` |
| Key checks (pings), Model listings | one job per ping | `update_if`, fenced per Provider and purpose (typed key, saved key, a section's listing) | a newer check of that kind; closing a dialog keeps the typed key's attempt in `providers`, so a key that passes is kept | `providers` |
| The 400 ms pause before a typed key is pinged | keyed wake, `tx.wake_after_key` (`crates/rune-el/src/el/tx/wake.rs:109`) | `poll` pings when due | another edit re-arms it | `providers` |
| Week view's time line, the Now line, a toast's end | no job: the view asks `cx.wake_at_wall_time` for the next minute, the next second while the Now line shows seconds, or the toast's end (`crates/rune-el/src/runtime/cx/clock.rs:65-76`) | the view rebuilds | the view stops asking | none |
| Suggestions each minute | `poll`, woken by `tx.wake_at_wall_time_key` (`crates/rune-el/src/el/tx/wake.rs:130`), re-checked after sleep and clock changes (`wake.rs:115-121`) | `poll` posts them | runs while the app runs | `suggestions` |
| Recorder's elapsed time and silent tracks | no job: the time is drawn from the start and `cx.wall_time()`, rebuilt at the next whole second; a keyed wake each second has `poll` sample the silent tracks | the view; `poll` | the Recording stops | `recording` |
| Player position | `poll` while playing copies `player.position()` and re-arms a 200 ms keyed wake; it pauses the engine at the end | `poll` | Pause, or the Player closing | `note` |
| Memo save once typing pauses 500 ms | keyed wake | `poll` saves through `Notes` | a keystroke re-arms it | `note` |
| The Event card's 500 ms open and 150 ms close delays | keyed wake | `poll` opens or closes the card | the pointer coming back or leaving | `calendar` |
| Microphone and notification permission answers, notification clicks | macOS's threads | `app.update` | none | `recording`, `suggestions` |

Task pool threads have 2 MiB stacks (`crates/rune-core/src/task/pool.rs:35`); the Swift bridges, the worker launch and `ureq` run on them. `rune::Latest` serves EventKit reads only: its requests share one process-wide limit of four (`crates/rune-core/src/latest/limiter.rs:11`, `:40-42`).

## Fixtures, seams and headless runs

- Each place the live app reaches the Mac is an enum whose live variant does and whose other variants stay in the process, held by the area that uses it:

  | Seam | Live | Fixtures | Tests | Owner |
  | --- | --- | --- | --- | --- |
  | API keys | `Keychain::Live`, the login Keychain | `Keychain::Memory`, with the keys the fixture calls saved | `Keychain::Memory` | `providers` |
  | Microphone, process tap and playback | `Audio::Mac` | `Audio::Silent { mic }`: a Recording holds no files and a Player plays nothing | `Audio::Silent` | `recording` |
  | Notifications | `Notifier::Mac` | `Notifier::Silent(status)`: posts nothing, opens nothing, reports `status` | `Notifier::Silent` | `suggestions` |
  | Transcripts, Summaries, Apple's Models, the locale | `Engines::Mac` | `Engines::Silent`: every job fails at once, Apple's Model can run, the locale is `en_US` | `Engines::Scripted`, under `cfg(test)`, answering from a script | `engines` |

- `fixture::state(now)` builds a whole `Crumble` from data: in-memory `Store` and `Notes`, the sync types' `fixture` constructors with no reader, Notes with Transcripts and Summaries written through `Notes`, Events placed relative to `now`, and the fixture column above. `Crumble::live` sets the live variants; nothing else does.
- `apps/desktop` builds the state in `App::init` (`crates/rune-host/src/app/run.rs:150-159`): the fixture when `rune::is_headless()` says the process runs `--snap`, `--tree`, `--script` or a listing (`crates/rune-host/src/app/app_args.rs:136-152`), else the live state. Only the live app installs the notification click handler, in `main` before `App::run`, so a click that launches Crumble still arrives ([ADR 0009](../adr/0009-suggestions-through-user-notifications.md)).
- A scene is a `fn(&mut Crumble)` in `crumble_ui::SCENES`, applied on top of the fixture (`crates/rune-host/src/app/spec.rs:24-26`, `run.rs:150-152`); `--scene <name>` picks one.
- `cargo test -p crumble-ui --test screens` seeds the same app with `App::with_state(fixture::state(now))`, gives the state the app's handle (`Crumble::connect`), drives `App::headless_runtime` (`crates/rune-host/src/app/headless.rs:6-27`), and pins the views' clock with `Runtime::set_wall_time(now)` (`crates/rune-runtime/src/runtime/api/settings.rs:722-728`). For each scene it draws two frames and checks the keys and accessibility labels it expects, and that every button has a label. The lib tests drive the same runtime through `test_support`, with `Engines::Scripted` for the jobs and Provider addresses on 127.0.0.1.
