#!/usr/bin/env python3
"""Fail if a crate crosses the Rune / persistence / Objective-C / C++ inference boundaries.

The crate graph is supposed to keep domain crates free of Rune and Diesel out of
the UI; this check encodes that so a new dependency cannot silently undo it (ADR 0012).
Run from the workspace root. No cargo build is required.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

if sys.version_info < (3, 11):
    sys.exit(f"needs Python 3.11+ for tomllib; this is {sys.version.split()[0]}")

import tomllib

ROOT = Path(__file__).resolve().parents[1]

# GPUI is gone (ADR 0012); no crate takes any of it again.
DIESEL = frozenset({"diesel", "diesel_migrations"})

# Who may take each group; every other package, including a new one, may not. `rune-core`, the
# plain-data crate, is the one Rune crate `crumble-sync` may take beside the three UI crates.
RUNE_USERS = frozenset({"crumble", "crumble-ui", "crumble-theme"})
RUNE_CORE_USERS = RUNE_USERS | {"crumble-sync"}
DIESEL_USERS = frozenset({"crumble-db", "crumble-store", "crumble-notes"})
OBJC_USERS = frozenset({"crumble-eventkit", "crumble-audio", "crumble-notify"})
# transcribe.cpp builds ggml's C++ with CMake; only the crate that runs Local Models takes it
# (ADR 0010).
TRANSCRIBE_CPP = frozenset({"transcribe-cpp", "transcribe-cpp-sys"})
TRANSCRIBE_CPP_USERS = frozenset({"crumble-transcribe"})

# Crates that call `unsafe` under their own lint table (AGENTS.md lists the ADRs).
UNSAFE_CRATES = frozenset(
    {
        "crumble-eventkit",
        "crumble-audio",
        "crumble-transcribe",
        "crumble-summarize",
        "crumble-notify",
    }
)


def is_gpui(dep: str) -> bool:
    """`gpui` and every crate named after it (`gpui-kit`, `gpui_platform`, ...)."""
    return dep == "gpui" or dep.startswith(("gpui-", "gpui_"))


def is_objc(dep: str) -> bool:
    return dep == "block2" or dep.startswith("objc2")


def is_rune(dep: str) -> bool:
    """Any Rune crate but `rune-core`."""
    return (dep == "rune" or dep.startswith("rune-")) and dep != "rune-core"


def forbidden(package: str, dep: str) -> bool:
    # A Rune user brings Rune with it, so depending on one counts as depending on Rune.
    # ponytail: only Rune is followed through workspace crates; `crumble-ui` reaches Diesel and
    # objc2 through `crumble-store` and `crumble-eventkit` by design. Use `cargo metadata` if a
    # transitive Diesel or objc2 rule is ever wanted.
    return (
        is_gpui(dep)
        or ((is_rune(dep) or dep in RUNE_USERS) and package not in RUNE_USERS)
        or ((dep == "rune-core" or dep in RUNE_CORE_USERS) and package not in RUNE_CORE_USERS)
        or (dep in DIESEL and package not in DIESEL_USERS)
        or (is_objc(dep) and package not in OBJC_USERS)
        or (dep in TRANSCRIBE_CPP and package not in TRANSCRIBE_CPP_USERS)
    )


# Source tokens that would smuggle a forbidden crate past Cargo.toml. `rune::` must not match the
# tail of another path such as `prune::`, so each is searched as a path start.
def forbidden_tokens(package: str) -> tuple[str, ...]:
    tokens: list[str] = []
    if package not in RUNE_USERS:
        tokens += ["rune::", "rune_kit::"]
    if package not in RUNE_CORE_USERS:
        tokens.append("rune_core::")
    if package not in DIESEL_USERS:
        tokens += ["diesel::", "diesel_migrations", "SqliteConnection"]
    if package not in TRANSCRIBE_CPP_USERS:
        tokens.append("transcribe_cpp::")
    return tuple(tokens)


# A path through any GPUI crate, in source.
GPUI_PATH = re.compile(r"(?<![A-Za-z0-9_])gpui(_[a-z0-9_]+)?::")


def mentions(text: str, token: str) -> bool:
    return re.search(rf"(?<![A-Za-z0-9_]){re.escape(token)}", text) is not None


def member_manifests() -> list[Path]:
    return sorted(ROOT.glob("crates/*/Cargo.toml")) + sorted(ROOT.glob("apps/*/Cargo.toml"))


def check_members(root: dict) -> list[str]:
    """Every workspace member sits under `crates/` or `apps/`, where the checks look."""
    checked = set(member_manifests())
    errors: list[str] = []
    for pattern in root.get("workspace", {}).get("members", []):
        for manifest in ROOT.glob(f"{pattern}/Cargo.toml"):
            if manifest not in checked:
                errors.append(
                    f"Cargo.toml: workspace member {pattern} is outside crates/ and apps/, "
                    "so nothing checks it"
                )
    return errors


def check_root(root: dict, workspace_deps: dict) -> list[str]:
    """GPUI stays out of the root manifest, and no `[patch]` swaps a crate under the checks."""
    errors: list[str] = []
    for key, spec in workspace_deps.items():
        if is_gpui(package_name(key, spec, workspace_deps)):
            errors.append(f"Cargo.toml: workspace dependency {key} is GPUI (ADR 0012)")
    for source, patched in root.get("patch", {}).items():
        for key, spec in patched.items():
            dep = package_name(key, spec, {})
            if is_gpui(dep) or is_rune(dep) or dep == "rune-core":
                errors.append(f"Cargo.toml: [patch.{source}] replaces {dep}")
    return errors


def walk_dep_tables(data: dict) -> list[tuple[str, dict]]:
    found: list[tuple[str, dict]] = []

    def walk(node: object, path: str) -> None:
        if not isinstance(node, dict):
            return
        for key, value in node.items():
            here = f"{path}.{key}" if path else key
            if key in {"dependencies", "dev-dependencies", "build-dependencies"} and isinstance(
                value, dict
            ):
                found.append((here, value))
            else:
                walk(value, here)

    walk(data, "")
    return found


def check_workspace_versions(path: Path, data: dict) -> list[str]:
    errors: list[str] = []
    for table, deps in walk_dep_tables(data):
        for name, spec in deps.items():
            if isinstance(spec, str):
                errors.append(
                    f"{path}: {table}.{name} pins version {spec!r}; "
                    "take it from [workspace.dependencies]"
                )
            elif isinstance(spec, dict) and spec.get("workspace") is not True:
                errors.append(
                    f"{path}: {table}.{name} must set workspace = true (got {spec})"
                )
    return errors


def check_lints(path: Path, data: dict) -> list[str]:
    name = data.get("package", {}).get("name")
    lints = data.get("lints", {})
    if name in UNSAFE_CRATES:
        rust = lints.get("rust") if isinstance(lints, dict) else None
        if not isinstance(rust, dict) or rust.get("unsafe_code") != "deny":
            return [f"{path}: {name} must set lints.rust.unsafe_code = \"deny\""]
        return []
    if lints.get("workspace") is not True:
        return [f"{path}: [lints] workspace = true is required"]
    return []


def package_name(key: str, spec: object, workspace_deps: dict) -> str:
    """The crate a dependency entry pulls in, through `package =` renames here or in the root."""
    if isinstance(spec, dict) and spec.get("workspace") is True:
        spec = workspace_deps.get(key, {})
    if isinstance(spec, dict) and isinstance(spec.get("package"), str):
        return spec["package"]
    return key


def check_forbidden_deps(path: Path, data: dict, workspace_deps: dict) -> list[str]:
    name = data.get("package", {}).get("name")
    errors: list[str] = []
    for table, deps in walk_dep_tables(data):
        for key, spec in deps.items():
            dep = package_name(key, spec, workspace_deps)
            if forbidden(name, dep):
                errors.append(f"{path}: {name} must not depend on {dep} as {key} ({table})")
    return errors


def check_forbidden_src(path: Path, data: dict) -> list[str]:
    name = data.get("package", {}).get("name")
    errors: list[str] = []
    for src in (ROOT / path.parent).rglob("*.rs"):
        text = src.read_text()
        if GPUI_PATH.search(text):
            errors.append(f"{src.relative_to(ROOT)}: {name} must not mention GPUI")
        for token in forbidden_tokens(name):
            if mentions(text, token):
                errors.append(f"{src.relative_to(ROOT)}: {name} must not mention {token!r}")
    return errors


def check_rune_source(workspace_deps: dict) -> list[str]:
    """Every Rune crate comes from one git URL and rev, else Cargo builds two copies of Rune."""
    sources: dict[tuple[str, str], list[str]] = {}
    errors: list[str] = []
    for key, spec in workspace_deps.items():
        dep = package_name(key, spec, workspace_deps)
        if not (is_rune(dep) or dep == "rune-core"):
            continue
        if not isinstance(spec, dict) or "git" not in spec or "rev" not in spec:
            errors.append(f"Cargo.toml: workspace dependency {key} must set git and rev")
            continue
        sources.setdefault((spec["git"], spec["rev"]), []).append(key)
    if len(sources) > 1:
        errors.append(f"Cargo.toml: Rune crates come from {len(sources)} git sources: {sorted(sources)}")
    return errors


def main() -> int:
    errors: list[str] = []
    manifests = member_manifests()
    if not manifests:
        print("no crate manifests found", file=sys.stderr)
        return 1
    root = tomllib.loads((ROOT / "Cargo.toml").read_text())
    workspace_deps = root.get("workspace", {}).get("dependencies", {})
    errors.extend(check_rune_source(workspace_deps))
    errors.extend(check_root(root, workspace_deps))
    errors.extend(check_members(root))
    for path in manifests:
        data = tomllib.loads(path.read_text())
        errors.extend(check_workspace_versions(path.relative_to(ROOT), data))
        errors.extend(check_lints(path.relative_to(ROOT), data))
        errors.extend(check_forbidden_deps(path.relative_to(ROOT), data, workspace_deps))
        errors.extend(check_forbidden_src(path.relative_to(ROOT), data))
    if errors:
        print("crate boundary check failed:", file=sys.stderr)
        for error in errors:
            print(f"  {error}", file=sys.stderr)
        return 1
    print(f"ok ({len(manifests)} manifests)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
