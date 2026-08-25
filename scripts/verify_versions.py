#!/usr/bin/env python3
"""Verify that every duplicated version pin agrees with versions.toml."""

from __future__ import annotations

import re
import sys
import tomllib
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]


def load_toml(relative_path: str) -> dict[str, Any]:
    with (ROOT / relative_path).open("rb") as stream:
        return tomllib.load(stream)


def normalize_exact(value: str) -> str:
    return value.removeprefix("=")


def dependency_version(entry: Any) -> str:
    if isinstance(entry, str):
        return normalize_exact(entry)
    if isinstance(entry, dict) and isinstance(entry.get("version"), str):
        return normalize_exact(entry["version"])
    raise TypeError(f"dependency entry has no explicit version: {entry!r}")


def expect(errors: list[str], label: str, actual: str, expected: str) -> None:
    if actual != expected:
        errors.append(f"{label}: expected {expected!r}, found {actual!r}")


def extract(pattern: str, text: str, label: str) -> str:
    match = re.search(pattern, text, flags=re.MULTILINE)
    if match is None:
        raise ValueError(f"could not find {label}")
    return match.group(1)


def main() -> int:
    ledger = load_toml("versions.toml")
    cargo = load_toml("Cargo.toml")
    pyproject = load_toml("pyproject.toml")
    toolchain = load_toml("rust-toolchain.toml")

    errors: list[str] = []

    toolchains = ledger["toolchains"]
    expect(errors, "rust-toolchain.toml", toolchain["toolchain"]["channel"], toolchains["rust"])
    expected_rust_floor = ".".join(toolchains["rust"].split(".")[:2])
    expect(
        errors,
        "Cargo.toml workspace rust-version",
        cargo["workspace"]["package"]["rust-version"],
        expected_rust_floor,
    )
    expect(
        errors,
        ".python-version",
        (ROOT / ".python-version").read_text().strip(),
        toolchains["python"],
    )

    workspace = cargo["workspace"]
    workspace_dependencies = workspace["dependencies"]
    rust_ledger = ledger["rust"]
    cargo_names = {
        "dioxus": "dioxus",
        "eframe": "eframe",
        "wgpu": "wgpu",
        "pyo3": "pyo3",
        "serde": "serde",
        "serde_json": "serde_json",
        "bytemuck": "bytemuck",
        "wasm_bindgen": "wasm-bindgen",
        "web_sys": "web-sys",
        "console_error_panic_hook": "console_error_panic_hook",
    }
    for ledger_name, cargo_name in cargo_names.items():
        expect(
            errors,
            f"Cargo.toml workspace dependency {cargo_name}",
            dependency_version(workspace_dependencies[cargo_name]),
            rust_ledger[ledger_name],
        )

    build_requires = pyproject["build-system"]["requires"]
    maturin_build = next(
        requirement.split("==", maxsplit=1)[1]
        for requirement in build_requires
        if requirement.startswith("maturin==")
    )
    expect(errors, "pyproject build-system maturin", maturin_build, ledger["python"]["maturin"])

    dev_requirements = pyproject["dependency-groups"]["dev"]
    parsed_dev = dict(requirement.split("==", maxsplit=1) for requirement in dev_requirements)
    for package, expected in ledger["python"].items():
        expect(errors, f"pyproject dev dependency {package}", parsed_dev[package], expected)

    workflow = (ROOT / ".github/workflows/ci.yml").read_text()
    actions = ledger["github_actions"]
    action_patterns = {
        "checkout": r"actions/checkout@v([0-9.]+)",
        "setup_uv": r"astral-sh/setup-uv@v([0-9.]+)",
        "rust_cache": r"Swatinem/rust-cache@v([0-9.]+)",
        "setup_just": r"extractions/setup-just@v([0-9.]+)",
        "configure_pages": r"actions/configure-pages@v([0-9.]+)",
        "upload_pages_artifact": r"actions/upload-pages-artifact@v([0-9.]+)",
        "deploy_pages": r"actions/deploy-pages@v([0-9.]+)",
    }
    for action, pattern in action_patterns.items():
        found = set(re.findall(pattern, workflow))
        expected = actions[action]
        if found != {expected}:
            errors.append(
                f"CI action {action}: expected only {expected!r}, found {sorted(found)!r}"
            )

    rust_action_versions = set(re.findall(r"dtolnay/rust-toolchain@([0-9.]+)", workflow))
    if rust_action_versions != {toolchains["rust"]}:
        errors.append(
            "CI Rust action: expected only "
            f"{toolchains['rust']!r}, found {sorted(rust_action_versions)!r}"
        )

    expect(
        errors,
        "CI uv version",
        extract(r'^\s+version: "([0-9.]+)"$', workflow, "setup-uv version"),
        toolchains["uv"],
    )
    expect(
        errors,
        "CI Just version",
        extract(r'^\s+just-version: "([0-9.]+)"$', workflow, "setup-just version"),
        toolchains["just"],
    )

    justfile = (ROOT / "Justfile").read_text()
    expected_recipes = {
        "bootstrap",
        "lock",
        "check",
        "check-quality",
        "check-native",
        "prose",
        "pages-build",
        "pages-serve",
        "gallery-dev",
        "bundle-web",
        "agent-plugin",
        "clean",
        "ci-quality",
        "ci-native",
    }
    recipes = set(re.findall(r"^([a-z][a-z0-9-]*)(?:\s+[^:]*)?:$", justfile, re.MULTILINE))
    missing_recipes = sorted(expected_recipes - recipes)
    if missing_recipes:
        errors.append(f"Justfile is missing recipes: {missing_recipes}")

    if errors:
        print("Version pin verification failed:", file=sys.stderr)
        for error in errors:
            print(f"  - {error}", file=sys.stderr)
        return 1

    print("Version pins agree with versions.toml.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
