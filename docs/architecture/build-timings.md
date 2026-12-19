# Build timings

Dev-build times before and after the UI moved to Rune ([ADR 0012](../adr/0012-ui-on-rune.md)). "Before" is `main` at 731941b, before the move to Rune; "after" is the head of `chore/migrate-to-rune`, the same app on Rune and rune-kit. The domain crates are the same on both, apart from doc comments and two `in_memory` constructors made public; `crumble-ui`, `crumble-sync`, `crumble-theme` and `apps/desktop` were rewritten, and the UI framework and everything it pulls in changed. The numbers check that the move does not make the edit loops slower and show what turning on `incremental` would buy now. An earlier version of this page measured the crate split of [ADR 0002](../adr/0002-crates-split-on-gpui-boundary.md) the same way; git history keeps it.

## Machine

| | |
| --- | --- |
| Machine | Mac16,7, Apple M4 Pro, 14 cores, 48 GB RAM, macOS 26.7.1 |
| Toolchain | rustc 1.100.0 (0ef1bc386 2026-11-09), aarch64-apple-darwin, LLVM 23.1.5; `rust-toolchain.toml` pins it on both commits |
| Before | `main` at 731941b, before the move to Rune ([ADR 0012](../adr/0012-ui-on-rune.md)), in a detached worktree |
| After | `b993fb7` on `chore/migrate-to-rune`: Crumble on Rune and rune-kit at `2b8afc8b` |
| Profile | `dev` from `Cargo.toml`, the same on both: `debug = 0`, `incremental = false`, dependencies at `opt-level = 2` |

## Results

Wall time in seconds, median of 3 runs (A with incremental on: one run). "incremental on" sets `CARGO_PROFILE_DEV_INCREMENTAL=true` in the environment; `Cargo.toml` is unchanged. Every timed run on the before tree is followed by the same run on the after tree, so a slow moment falls on both. A first pass ran while other work kept the machine's load average between 15 and 27; it is not used. The numbers below are a second pass with nothing else running except the antivirus scanner, which checks each new file and slows every build a little. Differences under about 0.1 s are noise.

| Scenario | off: before | off: after | off: delta | on: before | on: after | on: delta |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A. Clean build, `cargo build --workspace` | 88.43 | 98.53 | +10.10 | 83.93 | 96.06 | +12.13 |
| B. View edit, rebuild `-p crumble` | 2.39 | 2.31 | -0.08 | 1.79 | 1.66 | -0.13 |
| C. Logic edit, rebuild `-p crumble` | 2.82 | 2.63 | -0.19 | 2.08 | 1.86 | -0.22 |
| D. Logic edit, `cargo test --workspace --no-run` | 2.72 | 3.05 | +0.33 | 2.27 | 2.37 | +0.10 |
| E. Logic edit, Period tests alone | 0.74 | 0.77 | +0.03 | 0.78 | 0.81 | +0.03 |
| F. Store edit, `cargo test -p crumble-store` | 1.22 | 1.26 | +0.04 | 1.25 | 1.24 | -0.01 |

Per-crate compile time in the clean build (A, incremental off), from `cargo-timing.html`, median of the three runs. Each is the wall time of one unit, so it moves with what compiles beside it:

| Crate | Before | After |
| --- | ---: | ---: |
| `crumble-ui` | 1.56 | 2.06 |
| `crumble` (bin) | 0.84 | 1.15 |
| `crumble-sync` | 0.85 | 0.45 |
| `crumble-store` | 0.64 | 0.76 |
| `crumble-eventkit` | 0.46 | 0.44 |
| `crumble-calendar` | 0.34 | 0.54 |
| `crumble-theme` | 0.86 | 0.07 |
| The UI framework's crates, summed | 112.6 (30 crates) | 516.7 (52 crates) |
| Its largest crate | 24.9 | 66.8 (`rune-runtime`) |
| Every unit, summed | 893.2 (632 units) | 814.0 (241 units) |

Disk use of `target`, each tree and mode in its own target directory (see Protocol), as `du -sh` reports it:

| Step | before, off | before, on | after, off | after, on |
| --- | ---: | ---: | ---: | ---: |
| `cargo build --workspace` | 1.9 GB | 2.0 GB | 1.3 GB | 1.4 GB |
| then `cargo test --workspace --no-run` | 2.3 GB | 2.7 GB | 1.7 GB | 2.0 GB |
| then six logic edits, each rebuilding the app and the tests | 2.3 GB | 2.7 GB | 1.7 GB | 2.0 GB |

### Conclusion

Edits that rebuild the app did not get slower; a clean build and the workspace test build did:

- **Clean builds are 10 s slower** (88.43 s to 98.53 s; each of the three pairs differs by 9 to 11 s). The Rune build has far fewer units (241 against 632) and less compile work overall (814 s against 893 s summed), but much more of it is the UI framework itself (517 s over 52 crates against 113 s over 30). Its largest crate, `rune-runtime`, compiles for 67 s on its own, from 26 s into the build until 93 s; `rune-kit-core` finishes at 97 s and the app links last. Before, the old framework's two largest crates compiled one after the other from 42 s to 88 s, and the app linked right after. Both builds end on such a chain; Rune's is longer.
- **Edits that rebuild the app are as fast or slightly faster.** A view edit (B) is unchanged within noise. A logic edit (C) takes 2.63 s instead of 2.82 s: one more C run per tree with `--timings` shows `crumble-ui` recompiling in 0.98 s instead of 1.29 s, and the app's link taking 1.00 s instead of 0.67 s.
- **The test build after a logic edit is 0.33 s slower** (D, 2.72 s to 3.05 s). It ends on `crumble-ui`'s own test binary, which compiles in 2.32 s instead of 1.83 s, and a second one now builds beside it: `tests/screens.rs`, which renders every scene headless.
- **The domain test loops are unchanged** (E, F): neither builds the UI.
- **`target` is 0.6 GB smaller** after a build and after the tests.

### Recommendation on `incremental`

Turning `incremental` on is now worth proposing. On Rune it saves 0.65 s on a view edit (B, 2.31 s to 1.66 s), 0.77 s on a logic edit that rebuilds the app (C, 2.63 s to 1.86 s) and 0.68 s on the test build (D, 3.05 s to 2.37 s): about a quarter of each. The domain test loops (E, F) gain nothing. In exchange `target` grows by 0.1 GB after a build and 0.3 GB after the tests (1.7 GB to 2.0 GB); six edits added nothing `du -sh` shows, where the earlier measurement saw the incremental directory grow with every edit. Clean builds are not affected: Cargo uses incremental only for workspace members and path dependencies, not for the crates.io and git units that dominate a clean build, Rune among them, and the incremental-on clean build came out no slower (96.06 s against 98.53 s). It stays `incremental = false` until that change is approved; it is one line in `[profile.dev]`.

### Raw numbers

Before:

| Scenario | off: run 1 | run 2 | run 3 | on: run 1 | run 2 | run 3 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A | 91.36 | 88.43 | 85.23 | 83.93 | | |
| B | 2.39 | 2.38 | 2.41 | 2.42 | 1.79 | 1.78 |
| C | 2.82 | 2.88 | 2.73 | 2.08 | 2.09 | 2.06 |
| D | 3.36 | 2.70 | 2.72 | 2.30 | 2.24 | 2.27 |
| E | 0.75 | 0.72 | 0.74 | 0.78 | 0.80 | 0.78 |
| F | 1.22 | 1.22 | 1.21 | 1.25 | 1.24 | 1.45 |

After:

| Scenario | off: run 1 | run 2 | run 3 | on: run 1 | run 2 | run 3 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A | 102.11 | 98.53 | 94.17 | 96.06 | | |
| B | 2.29 | 2.31 | 2.34 | 1.67 | 1.65 | 1.66 |
| C | 2.66 | 2.61 | 2.63 | 1.92 | 1.85 | 1.86 |
| D | 3.05 | 3.13 | 3.05 | 2.42 | 2.34 | 2.37 |
| E | 0.77 | 0.81 | 0.75 | 0.84 | 0.78 | 0.81 |
| F | 1.26 | 1.23 | 1.34 | 1.46 | 1.23 | 1.24 |

Clean builds got faster from run to run on both trees, by 3 to 4 s each time. Each before run had its after run right beside it, and every such pair differs by 9 to 11 s.

## Protocol

Each scenario edits a source file so that it really changes, then times one Cargo command with `/usr/bin/time -p`. The edit restores the file from `HEAD` and appends `const _: u32 = <n>;` with a fresh `<n>` for each run.

- **A. Clean build**: `cargo clean`, then `cargo build --workspace --locked --timings`, three times; then once more with incremental on. Per-crate times come from the `UNIT_DATA` array in `target/cargo-timings/cargo-timing.html`.
- **B. View edit**: probe `crates/ui/src/shell/chrome.rs` (the window chrome: header, rail and page panel), then `cargo build -p crumble --locked`. The before tree's file for the same chrome is `crates/ui/src/native_view/shell.rs`.
- **C. Logic edit**: probe `crates/calendar/src/period.rs`, which holds Period math and today, then `cargo build -p crumble --locked`.
- **D. Test build after a logic edit**: the C probe, then `cargo test --workspace --locked --no-run`.
- **E. Pure-logic test loop**: the C probe, then the Period tests alone: `cargo test -p crumble-calendar --locked -- period`.
- **F. Store test loop**: probe `crates/store/src/account_color.rs`, then `cargo test -p crumble-store --locked`.
- **Rebuild chains** (outside the script): after a warm build, one C probe with `cargo build -p crumble --locked --timings`, then another with `cargo test --workspace --locked --no-run --timings`, each tree once.
- **Disk use** (outside the script): for each tree and mode, a fresh `CARGO_TARGET_DIR`, then `cargo build --workspace --locked`, `cargo test --workspace --locked --no-run`, and six C probes each followed by `cargo build -p crumble --locked` and the same test build, with `du -sh` after each step. Separate directories keep one mode's artifacts out of the other's number.

B to F run three times each with `incremental` off, then again with `CARGO_PROFILE_DEV_INCREMENTAL=true`. Before each mode, one untimed warm build fills the cache, and D, E and F each get an untimed warm run first. `cargo build` is used instead of `cargo run`, which would launch the macOS runner. Run `cargo fetch --locked` first, so no run downloads crates.

### How to reproduce

From the repository root, on a clean tree, run the script below; it refuses to start on a dirty tree, prints one line per timed run (`<mode> <scenario> <run> <seconds>`) and leaves the tree as it found it. Update `VIEW`, `LOGIC`, `STORE`, and the E command to wherever the code lives when you run it. To compare two commits, check the other one out in a detached worktree (`git worktree add --detach <dir> <commit>`) and alternate the two trees run by run, as this measurement did. Close other heavy work first.

```sh
#!/bin/bash
set -euo pipefail
VIEW=crates/ui/src/shell/chrome.rs
LOGIC=crates/calendar/src/period.rs
STORE=crates/store/src/account_color.rs
OUT=${OUT:-/tmp/crumble-timings}
git diff --quiet HEAD || { echo "commit or stash your changes first" >&2; exit 1; }
trap 'git checkout -- "$VIEW" "$LOGIC" "$STORE"' EXIT # restore the probe files even if a build fails
unset CARGO_PROFILE_DEV_INCREMENTAL # A runs with the profile as committed
mkdir -p "$OUT"
n=0
probe() { # append a fresh `const _: u32 = <n>;` to the file so it really changes
  n=$((n + 1)); git show "HEAD:$1" > "$1"; echo "const _: u32 = $n;" >> "$1"
}
timed() { # timed <label> <cmd...>: log wall time in seconds
  local label=$1; shift
  /usr/bin/time -p "$@" > /dev/null 2> "$OUT/last.err" || { cat "$OUT/last.err"; exit 1; }
  echo "$label $(awk '/^real/ {print $2}' "$OUT/last.err")" | tee -a "$OUT/results.txt"
}
: > "$OUT/results.txt"

for i in 1 2 3; do
  cargo clean
  timed "off A $i" cargo build --workspace --locked --timings
  cp target/cargo-timings/cargo-timing.html "$OUT/cargo-timing-$i.html"
done
cargo clean
export CARGO_PROFILE_DEV_INCREMENTAL=true
timed "on A 1" cargo build --workspace --locked --timings
unset CARGO_PROFILE_DEV_INCREMENTAL

for mode in off on; do
  if [ $mode = on ]; then export CARGO_PROFILE_DEV_INCREMENTAL=true; else unset CARGO_PROFILE_DEV_INCREMENTAL; fi
  cargo build -p crumble --locked > /dev/null 2>&1
  for i in 1 2 3; do probe $VIEW;  timed "$mode B $i" cargo build -p crumble --locked; done
  git checkout -- $VIEW
  for i in 1 2 3; do probe $LOGIC; timed "$mode C $i" cargo build -p crumble --locked; done
  cargo test --workspace --locked --no-run > /dev/null 2>&1
  for i in 1 2 3; do probe $LOGIC; timed "$mode D $i" cargo test --workspace --locked --no-run; done
  cargo test -p crumble-calendar --locked -- period > /dev/null 2>&1
  for i in 1 2 3; do probe $LOGIC; timed "$mode E $i" cargo test -p crumble-calendar --locked -- period; done
  git checkout -- $LOGIC
  cargo test -p crumble-store --locked > /dev/null 2>&1
  for i in 1 2 3; do probe $STORE; timed "$mode F $i" cargo test -p crumble-store --locked; done
  git checkout -- $STORE
done
git diff --exit-code
```

Record the machine with `sysctl -n hw.model machdep.cpu.brand_string hw.ncpu hw.memsize` and `rustc -Vv`, and the commit with `git rev-parse HEAD`.
