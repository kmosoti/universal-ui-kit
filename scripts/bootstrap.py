#!/usr/bin/env python3
"""Install the pinned development toolchain without writing into the source tree."""

from __future__ import annotations

import argparse
import shutil
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def run(*command: str) -> None:
    print("+", " ".join(command), flush=True)
    subprocess.run(command, cwd=ROOT, check=True)


def require(command: str) -> None:
    if shutil.which(command) is None:
        raise SystemExit(f"missing required command: {command}")


def command_output(*command: str) -> str:
    return subprocess.run(
        command,
        cwd=ROOT,
        check=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    ).stdout.strip()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--skip-dioxus",
        action="store_true",
        help="Skip the Dioxus CLI installation for native-only jobs.",
    )
    args = parser.parse_args()

    with (ROOT / "versions.toml").open("rb") as stream:
        versions = tomllib.load(stream)["toolchains"]

    for command in ("rustup", "cargo", "uv", "just"):
        require(command)

    just_version = command_output("just", "--version").removeprefix("just ")
    if just_version != versions["just"]:
        raise SystemExit(
            f"just {versions['just']} is required; found {just_version}. "
            "Install the pinned release and retry."
        )

    run(
        "rustup",
        "toolchain",
        "install",
        versions["rust"],
        "--profile",
        "minimal",
        "--component",
        "clippy",
        "--component",
        "rustfmt",
    )
    run(
        "rustup",
        "target",
        "add",
        "wasm32-unknown-unknown",
        "--toolchain",
        versions["rust"],
    )
    run("uv", "python", "install", versions["python"])
    run("uv", "sync", "--all-groups", "--no-install-project")

    if not args.skip_dioxus:
        dioxus_version = versions["dioxus_cli"]
        installed = None
        if shutil.which("dx") is not None:
            installed = command_output("dx", "--version")
        if installed is None or dioxus_version not in installed:
            run(
                "cargo",
                "install",
                "dioxus-cli",
                "--version",
                f"={dioxus_version}",
                "--locked",
            )

    print("Bootstrap complete. Run `just check` next.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
