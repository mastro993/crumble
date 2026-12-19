#!/bin/sh
# Done-check for the move from GPUI to Rune (docs/plans/rune-migration.md).
#
# Run from the repository root: `sh scripts/rune-migration-check.sh`. It runs every stage, prints
# PASS or FAIL for each, and exits non-zero while any stage fails. The migration is done when it
# passes; the change that merges the branch into main deletes this script.
set -u

failed=0

stage() {
	name=$1
	shift
	echo "== $name"
	if "$@"; then
		echo "PASS $name"
	else
		echo "FAIL $name"
		failed=1
	fi
}

# 1. Nothing outside the ADRs and the plan names GPUI, gpui-kit or gpui-mcp. Two exceptions:
# `scripts/check-crate-boundaries.py`, the guard that keeps GPUI out (ADR 0012), and ADR 0002's
# file name, which never changes, so each line drops it before the match and a link to that ADR
# is no mention.
no_gpui() {
	matches=$(rg -l -i --hidden -g '!.git' -g '!docs/adr/**' -g '!docs/plans/**' \
		-g '!scripts/rune-migration-check.sh' -g '!scripts/check-crate-boundaries.py' gpui . |
		while IFS= read -r file; do
			sed 's/0002-crates-split-on-gpui-boundary\.md//g' "$file" | grep -qi gpui && echo "$file"
		done)
	[ -z "$matches" ] && return 0
	echo "$matches" | sort
	echo "$(echo "$matches" | wc -l | tr -d ' ') files still mention gpui"
	return 1
}

# 2. The checks CLAUDE.md asks for before any work is called done.
repo_checks() {
	cargo fmt --all --check &&
		cargo clippy --workspace --all-targets --locked -- -D warnings &&
		cargo test --workspace --locked &&
		python3 scripts/check-crate-boundaries.py
}

# 3. The shell and every screen render headless from fixture data.
screens() {
	cargo test -p crumble-ui --locked --test screens
}

stage "no gpui" no_gpui
stage "repo checks" repo_checks
stage "screens" screens

exit "$failed"
