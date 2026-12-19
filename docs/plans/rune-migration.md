# Crumble runs on Rune

## Context

Crumble moves from GPUI and GPUI Kit to Rune and rune-kit, with every behaviour in [`docs/architecture/`](../architecture/native.md) kept, and nothing left of GPUI, gpui-kit or gpui-mcp. Only the GPUI layer changes: `apps/desktop`, `crates/ui` (16.5k lines, 73 files, 77 tests), `crates/sync`, `crates/theme`, the agent tooling and the docs. Domain crates stay as they are, apart from making `Store::in_memory` and `Notes::in_memory` public for fixtures.

Contract: this plan · [ADR 0012](../adr/0012-ui-on-rune.md) (state, sync, jobs, fixtures, crate boundaries) · the behaviour pages in `docs/architecture/`.

Decisions:

- rune-kit components themed from Crumble's palette replace the hand-built menus, selects and combo boxes. Behaviour (keys, focus, what each control does) stays; component measurements and motion follow rune-kit, and each unit updates the docs where they differ.
- New UI features are frozen on main until this merges. Bug fixes and domain work keep landing on main.
- The work lives on the long-lived branch `chore/migrate-to-rune`. Each unit is a draft PR into it. Main is merged into the branch before each unit starts, never rebased; a conflict on a deleted UI file, or a change to `docs/architecture/`, is a fix to port in that unit.
- The rewrite happens in place, deleting first: unit 1 deletes the GPUI views, and each port reads the old code from `origin/main`.
- One Rune `dev` rev is pinned in `[workspace.dependencies]` (`2b8afc8b` when planned) and moved only on purpose, every Rune crate on the same URL and rev.
- Out of scope: new features; non-macOS platforms; replacing crumble-notify with rune-notify, the Keychain code with `rune::credentials`, or the audio Player with rune-media-av; the SQLite schema; the bundle ID, signing and `scripts/macos-runner.sh`, which stay so calendar consent carries over.

Tier: L. About 10 units over several crates, with a residual unknown (a pre-1.0 framework) that unit 1 settles before the rest is built. The plan is re-evaluated after unit 1.

## Acceptance criteria

- `sh scripts/rune-migration-check.sh` passes: (1) no file outside `docs/adr/` and `docs/plans/` mentions gpui; (2) `cargo fmt`, `cargo clippy`, `cargo test` and `scripts/check-crate-boundaries.py` pass as CLAUDE.md runs them; (3) `cargo test -p crumble-ui --locked --test screens` renders the shell and every screen from fixture data. Baseline on `731941b`: stage 1 fails with 120 files, stage 2 passes, stage 3 fails with ``error: no test target named `screens` in `crumble-ui` package``.
- Every unit's real-app scenario passes on the signed `Crumble.app` with live EventKit.

## Order

1. rune-migration-1, the tracer bullet and go/no-go gate. Nothing else starts until the user says go.
2. Three lanes run in parallel after it, on disjoint files: rune-migration-2 (Calendar page); rune-migration-3 → 4 → 5 → 6 (Agenda, Notes, Recording, Transcripts); rune-migration-7 → (8 ∥ 9) (Settings). 8 and 9 each add one Settings section entry; the second to land resolves that line.
3. rune-migration-10 closes it after all others, with the PR from the branch into main.

Every unit adds its area to `Crumble` and its scenes to the scene list; when two parallel units land, the second resolves those lines.

## rune-migration-1: Crumble opens on Rune, with the shell and Week view on live EventKit

### Context
The thinnest path through every layer: Rune app and window chrome, theme, sync, state, fixtures, headless tests, agent tooling, and one page that reads EventKit. It settles whether Rune holds up before the other screens are built on it.
> The plan opens with a tracer [...] and a go/no-go gate before the other screens.

### Scope
In: pin Rune; remove `gpui`, `gpui-pre`, `gpui-kit`, `gpui-mcp`, the `[patch.crates-io]` block, the `mcp` feature and `apps/desktop/src/mcp.rs`; delete the GPUI views in `crates/ui` (keep `route.rs`); `crumble-theme` builds the `Kit`; all three `crumble-sync` types on `rune-core` (ADR 0012); `Crumble` state with its `shell` and `calendar` areas; the `fixture` module, scenes, and the `screens` test; `apps/desktop` on Rune: titlebar, menu bar, keymap, the worker branch before Rune starts, fixture state when `rune::is_headless()`; the rail, header, back and forward, page panel, Home and Chat; the Calendar page's Week view and header (Previous, Next, Today, `Cmd-T`, `Cmd-←`, `Cmd-→`); `scripts/check-crate-boundaries.py` as ADR 0012 lists; `.mcp.json` on `rune inspect mcp`; a `rune` project skill replacing `.claude/skills/gpui-kit` (written by a fresh subagent after loading writing-for-agents); the CLAUDE.md sections later units follow (Where code goes, Testing, Keyboard, Build and verify).
Out: Month and Year (rune-migration-2); the Calendars button and Settings (rune-migration-7); the sidebar toggle and resize (rune-migration-3). Pages not ported yet show their title.

### Acceptance criteria
- Given the signed app, when it launches, then the traffic lights sit centred in the 42 pt header, double-clicking empty header space zooms the window, dragging it moves the window, and header buttons do neither.
- Given calendar access, when the Week view shows, then it opens scrolled to 08:00 with live Events placed as calendar.md says; an Event edited in Calendar.app moves within seconds; the red now line moves each minute.
- Rail, Back and Forward, `Cmd-[`, `Cmd-]` behave as native.md's Shell section says.
- `crumble --snap` and `--tree` with `--scene shell` and `--scene calendar-week` render fixture data with no Mac permission asked.
- `rune inspect mcp` reads the tree, clicks a rail button and takes a snapshot of the running signed app.

### Implementation notes
Footprint: `Cargo.toml`, `Cargo.lock`, `apps/desktop`, `crates/ui`, `crates/sync`, `crates/theme`, `crates/store/src/lib.rs` and `crates/notes/src/lib.rs` (`in_memory` made `pub`), `scripts/check-crate-boundaries.py`, `.mcp.json`, `.claude/skills/`, `CLAUDE.md`. Views take the time from `cx.wall_time()`. Rune's flags (`--scene`, `--window`, `--script`) must not collide with the worker's arguments.

### Dependencies
Blocked by: none · Parallel with: none · Feature flag: none

### Definition of done
- Tests for every acceptance criterion; `screens` covers `shell` and `calendar-week`.
- Real app: the first two criteria above, on `cargo run -p crumble` with `CRUMBLE_SIGNING_IDENTITY` set; calendar consent from the GPUI build still holds.
- Performance, for the gate, through the measure skill: clean build and a view-edit rebuild against [build-timings](../architecture/build-timings.md) (A 97.46 s, B 2.08 s); CPU at rest with the window idle; time to first frame. No pass mark: the numbers go to the user with the go/no-go.
- Go/no-go report to the user: what worked, every Rune gap met, the numbers.

Tier: L · Trigger: unknowns (tracer bullet and spike)

## rune-migration-2: The Calendar page shows Month and Year, and Event cards

### Context
The rest of the Calendar page and the Event details card. Contract: [calendar.md](../architecture/calendar.md) (Calendar page) and [events.md](../architecture/events.md) (Cards).

### Scope
In: Month and Year views, the Week | Month | Year switch, the saved Calendar view, day and card clicks, the details card on a resting pointer, an Event click opening the Agenda page. Out: the Agenda itself (rune-migration-3).

### Acceptance criteria
- Every behaviour in calendar.md's Calendar page section and events.md's Cards section holds, measured in rune-kit's terms.
- Resting 500 ms on an Event shows its card beside it, flipped when there is no room, and closes 150 ms after the pointer leaves both.

### Implementation notes
Footprint: `crates/ui` Calendar page and card modules, their tests and scenes.

### Dependencies
Blocked by: rune-migration-1 · Parallel with: rune-migration-3, rune-migration-7

### Definition of done
- Tests for every acceptance criterion; scenes `calendar-month`, `calendar-year`, `event-card`.
- Real app: hover a live Event in Month view: its card shows its attendees; click it: the Agenda page opens.
- Docs updated where rune-kit changes a stated measurement.

Tier: L · Trigger: size

## rune-migration-3: The Agenda lists today, the next day and Notes, beside a sidebar that slides and resizes

### Context
Contract: [calendar.md](../architecture/calendar.md) (Agenda) and native.md's Shell section (sidebar). First unit with a menu: events.md's Context menus section moves to rune-kit's `Menu` here.

### Scope
In: the Agenda list and its reads, the Now line and its time chip, selection, the row menu (Open folder, Delete note with its alert), the description and participants cards, Join, the up arrow, the first-read fade; the shared sidebar: `Cmd-B`, the 220 ms slide (skipped under reduced motion), resizing from 240 to 480 pt with a focusable grip. Out: the Note detail beside the list (rune-migration-4).

### Acceptance criteria
- Every behaviour in calendar.md's Agenda section holds.
- `Cmd-B` toggles the sidebar on the Agenda page only; the slide takes 220 ms, or none under reduced motion.
- The grip takes Tab focus; arrows, Home and End resize between 240 and 480 pt.

### Implementation notes
Footprint: `crates/ui` Agenda modules, `shell` sidebar, `docs/architecture/events.md` (menus). `PaneState::range(240.0, 480.0)` and `grip_tab_stop(true)`; SplitView only springs, so the slide is `animated_width`.

### Dependencies
Blocked by: rune-migration-1 · Parallel with: rune-migration-2, rune-migration-7

### Definition of done
- Tests for every acceptance criterion; scenes `agenda`, `agenda-row-menu`.
- Real app: with live Events, the In progress card shows the time left and the Now line sits above it; `Cmd-B` slides the list away.
- Docs updated where rune-kit changes a stated measurement.

Tier: L · Trigger: size

## rune-migration-4: A Note opens beside the Agenda, and its Memo saves itself

### Context
Contract: [notes.md](../architecture/notes.md).

### Scope
In: the Note detail (title, muted line, tabs), the Memo saving 500 ms after typing pauses and on blur, row change and quit, "Couldn't save" and the close question, "No note yet" with New note, New note in the Agenda header, the Note actions menu and Delete note. Out: Record, Transcripts and Summaries (rune-migration-5, rune-migration-6).

### Acceptance criteria
- Every behaviour in notes.md holds, except Recording, Transcript and Summary.
- Typing in the Memo, then pausing 500 ms, saves it; quitting with an unsaved Memo saves it first.

### Implementation notes
Footprint: `crates/ui` `note` area and views. The Memo save is a keyed wake handled in `poll` (ADR 0012).

### Dependencies
Blocked by: rune-migration-3 · Parallel with: rune-migration-2, rune-migration-7

### Definition of done
- Tests for every acceptance criterion; scenes `note`, `note-empty`.
- Real app: make a Quick note, type, quit within a second, relaunch: the text is there.

Tier: L · Trigger: size

## rune-migration-5: Recordings start, stop and play, and Suggestions offer them

### Context
Contract: [recording.md](../architecture/recording.md), ADR 0005, ADR 0009.

### Scope
In: Record and Stop, the header pill on every page, the Player with its scrubber, the silent-track line, Delete recording, Suggestions each minute with their Record button and clicks, the debug sample Suggestion. Out: transcribing after Stop (rune-migration-6).

### Acceptance criteria
- Every behaviour in recording.md holds.
- A notification click that launches Crumble opens the Agenda on its Event (ADR 0012 installs the handler in `main`; check it here).

### Implementation notes
Footprint: `crates/ui` `recording` and `suggestions` areas, Player in `note`, `apps/desktop` (notification handler). The elapsed time comes from `cx.wall_time()`; Player position is sampled in `poll`.

### Dependencies
Blocked by: rune-migration-4 · Parallel with: rune-migration-2, rune-migration-7

### Definition of done
- Tests for every acceptance criterion; scenes `recording`, `note-player`.
- Real app: record 10 s of a call, stop, play it back; `⌘⌥⇧S`, click Record on the banner: a Recording starts.

Tier: L · Trigger: size

## rune-migration-6: Transcripts and Summaries are made, queued and shown

### Context
Contract: [transcripts-and-summaries.md](../architecture/transcripts-and-summaries.md), ADR 0008, ADR 0010.

### Scope
In: the Transcript and Summary tabs in every state, the two queues as ADR 0012's jobs, Transcribe and Summarize (again) with…, the consent alert, transcribing after Stop, the Summary backlog in `on_ready`, Markdown Summaries (rune-kit's `markdown` feature), seeking the Player from a Transcript line. Out: picking Models in Settings (rune-migration-8).

### Acceptance criteria
- Every behaviour in transcripts-and-summaries.md and ADR 0008's consent rules holds.
- Apple's Transcriber and Summarizer run on Rune's task pool without overflowing its 2 MiB stacks; if they do, those jobs get their own thread.

### Implementation notes
Footprint: `crates/ui` `transcription` and `summarization` areas, Note tabs. A running call can't be stopped: a cancelled job's answer is dropped by its `Attempt`.

### Dependencies
Blocked by: rune-migration-5 · Parallel with: rune-migration-2, rune-migration-8, rune-migration-9

### Definition of done
- Tests for every acceptance criterion; scenes `transcript`, `summary`, `consent`.
- Real app: stop a Recording: it is transcribed on this Mac, then summarized; the Summary shows as Markdown.

Tier: L · Trigger: size

## rune-migration-7: Settings opens, and Accounts can be shown, ordered, renamed and colored

### Context
Contract: [settings.md](../architecture/settings.md) (layout, General, Calendars, Recording) and [events.md](../architecture/events.md) (the Calendars popover, in its Events section).

### Scope
In: the Settings page and its always-open sidebar on the shared width, General, Calendars and Recording; the rail's Calendars button and popover: show and hide, drag to reorder, Rename, the Color submenu and the custom color panel, Move Up and Down, the access states. Out: AI sections (rune-migration-8, rune-migration-9).

### Acceptance criteria
- Every behaviour in settings.md's layout, General, Calendars and Recording parts and in the Calendars popover holds.
- `Cmd-B` does nothing on Settings, and its sidebar stays open whatever the shared collapsed state says.

### Implementation notes
Footprint: `crates/ui` `settings` area, Calendars popover modules. Reorder through `SidebarRow::reorder`.

### Dependencies
Blocked by: rune-migration-1 · Parallel with: rune-migration-2, rune-migration-3

### Definition of done
- Tests for every acceptance criterion; scenes `settings-general`, `settings-calendars`, `calendars-popover`.
- Real app: drag an Account to the top in the popover: Settings › Calendars lists it first after relaunch.

Tier: L · Trigger: size

## rune-migration-8: Providers are set up and Models picked for each job

### Context
Contract: [providers.md](../architecture/providers.md), [settings.md](../architecture/settings.md) (Transcription, Summary, Intelligence), ADR 0011.

### Scope
In: Settings › Transcription, Summary, Intelligence and Providers; the Provider dialog with its key field, address field, pings and listings; selects and combo boxes on rune-kit.

### Acceptance criteria
- Every behaviour in providers.md and those settings.md sections holds; events.md's Selects section holds on rune-kit.
- API keys still reach only the Keychain, never SQLite, logs, errors or UI text.

### Implementation notes
Footprint: `crates/ui` `providers` area and AI settings sections. Pings and listings use `task::spawn`, not `Latest` (ADR 0012).

### Dependencies
Blocked by: rune-migration-7 · Parallel with: rune-migration-9, rune-migration-6

### Definition of done
- Tests for every acceptance criterion; scenes `providers`, `provider-dialog`, `settings-transcription`.
- Real app: paste a malformed key: the red sentence shows and nothing is sent; paste a real key: "Saved in Keychain · Checked".

Tier: L · Trigger: size

## rune-migration-9: Local Models can be found, downloaded and used

### Context
Contract: [settings.md](../architecture/settings.md) (Local Models), ADR 0010.

### Scope
In: the Local Models section: search, filters, sort, the two groups, rows, downloads with progress and Cancel, Delete, Use.

### Acceptance criteria
- Every behaviour in settings.md's Local Models section holds.
- Cancel keeps the partial download, and the next Download resumes it.

### Implementation notes
Footprint: `crates/ui` `local_models` area. Only visible rows are built (`virtual_rows`).

### Dependencies
Blocked by: rune-migration-7 · Parallel with: rune-migration-8, rune-migration-6

### Definition of done
- Tests for every acceptance criterion; scene `local-models`.
- Real app: download the smallest Model, cancel at about 30%, download again: it resumes, then Use marks it In use.

Tier: L · Trigger: size

## rune-migration-10: Crumble on Rune merges into main

### Context
Close the migration: nothing mentions GPUI, the done-check passes, and the branch goes to main.

### Scope
In: the remaining gpui mentions (CONTEXT.md's "view", native.md, the other `docs/architecture/` pages, README, CLAUDE.md); [build-timings](../architecture/build-timings.md) measured again; an accessibility pass on every scene; the draft PR from `chore/migrate-to-rune` into main, with before and after pictures, which deletes `scripts/rune-migration-check.sh` once it passes.

### Acceptance criteria
- `sh scripts/rune-migration-check.sh` passes on the branch head.
- Every icon-only button has a label in the accessibility tree.

### Implementation notes
Footprint: docs, CLAUDE.md, README, the check script.

### Dependencies
Blocked by: rune-migration-1 to rune-migration-9 · Parallel with: none

### Definition of done
- The done-check passes; every earlier unit's real-app scenario passes again on the branch head.
- Performance: build-timings re-measured and the page updated.

Tier: L · Trigger: release ordering
