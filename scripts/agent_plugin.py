#!/usr/bin/env python3
"""Distill tracked Agent Skills into the ignored repo-local Codex plugin."""

from __future__ import annotations

import json
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CANONICAL_SKILLS = ROOT / "skills"
MARKETPLACE_ROOT = ROOT / ".agents/codex"
PLUGIN_NAME = "universal-ui-kit-workflows"
PLUGIN_ROOT = MARKETPLACE_ROOT / "plugins" / PLUGIN_NAME
MARKETPLACE = MARKETPLACE_ROOT / "marketplace.json"
SKILL_NAMES = ("universal-ui-kit-maintainer", "universal-ui-kit-release")


class PluginError(RuntimeError):
    """The generated plugin does not satisfy its local contract."""


def write_json(path: Path, value: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def parse_skill(path: Path) -> tuple[str, str]:
    text = path.read_text(encoding="utf-8")
    if "[TODO:" in text:
        raise PluginError(f"unfinished placeholder in {path}")
    match = re.match(r"^---\n(.*?)\n---\n", text, re.DOTALL)
    if match is None:
        raise PluginError(f"missing YAML frontmatter in {path}")
    fields: dict[str, str] = {}
    for line in match.group(1).splitlines():
        key, separator, value = line.partition(":")
        if separator:
            fields[key.strip()] = value.strip()
    name = fields.get("name", "")
    description = fields.get("description", "")
    if not name or not description:
        raise PluginError(f"skill frontmatter needs name and description: {path}")
    if name != path.parent.name:
        raise PluginError(f"skill name {name!r} does not match folder {path.parent.name!r}")
    if len(name) > 64 or re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", name) is None:
        raise PluginError(f"invalid skill name: {name}")
    return name, description


def generate() -> None:
    for name in SKILL_NAMES:
        parse_skill(CANONICAL_SKILLS / name / "SKILL.md")

    if MARKETPLACE_ROOT.exists():
        shutil.rmtree(MARKETPLACE_ROOT)
    (PLUGIN_ROOT / ".codex-plugin").mkdir(parents=True)
    (PLUGIN_ROOT / "skills").mkdir()
    for name in SKILL_NAMES:
        shutil.copytree(CANONICAL_SKILLS / name, PLUGIN_ROOT / "skills" / name)

    manifest = {
        "name": PLUGIN_NAME,
        "version": "0.1.0",
        "description": "Maintenance and GitHub Pages release workflows for Universal UI Kit.",
        "author": {
            "name": "Kennedy Mosoti",
            "email": "47609243+kmosoti@users.noreply.github.com",
            "url": "https://github.com/kmosoti",
        },
        "homepage": "https://kmosoti.github.io/universal-ui-kit/",
        "repository": "https://github.com/kmosoti/universal-ui-kit",
        "license": "MIT OR Apache-2.0",
        "keywords": ["rust", "wasm", "dioxus", "github-pages"],
        "skills": "./skills/",
        "interface": {
            "displayName": "Universal UI Kit Workflows",
            "shortDescription": "Maintain, validate, and release Universal UI Kit.",
            "longDescription": (
                "Repository-aware workflows for architecture-safe maintenance and verified "
                "GitHub Pages deployment."
            ),
            "developerName": "Kennedy Mosoti",
            "category": "Productivity",
            "capabilities": [],
            "defaultPrompt": "Check this repository and prepare a verified Pages release.",
        },
    }
    write_json(PLUGIN_ROOT / ".codex-plugin/plugin.json", manifest)

    marketplace = {
        "name": "universal-ui-kit",
        "interface": {"displayName": "Universal UI Kit"},
        "plugins": [
            {
                "name": PLUGIN_NAME,
                "source": {
                    "source": "local",
                    "path": f"./plugins/{PLUGIN_NAME}",
                },
                "policy": {
                    "installation": "AVAILABLE",
                    "authentication": "ON_INSTALL",
                },
                "category": "Productivity",
            }
        ],
    }
    write_json(MARKETPLACE, marketplace)
    validate()


def validate() -> None:
    manifest_path = PLUGIN_ROOT / ".codex-plugin/plugin.json"
    if not manifest_path.is_file():
        raise PluginError(f"plugin manifest is missing: {manifest_path}")
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    if PLUGIN_ROOT.name != manifest.get("name") or manifest.get("name") != PLUGIN_NAME:
        raise PluginError("plugin folder and manifest names disagree")
    if re.fullmatch(r"\d+\.\d+\.\d+", str(manifest.get("version"))) is None:
        raise PluginError("plugin version is not strict semantic versioning")
    if manifest.get("skills") != "./skills/":
        raise PluginError("plugin does not declare its skills directory")
    for name in SKILL_NAMES:
        canonical = CANONICAL_SKILLS / name / "SKILL.md"
        generated = PLUGIN_ROOT / "skills" / name / "SKILL.md"
        parse_skill(generated)
        if generated.read_bytes() != canonical.read_bytes():
            raise PluginError(f"generated skill drifted from canonical source: {name}")

    marketplace = json.loads(MARKETPLACE.read_text(encoding="utf-8"))
    entries = marketplace.get("plugins", [])
    if len(entries) != 1 or entries[0].get("name") != PLUGIN_NAME:
        raise PluginError("marketplace must contain exactly the generated plugin")
    entry = entries[0]
    if entry.get("source", {}).get("path") != f"./plugins/{PLUGIN_NAME}":
        raise PluginError("marketplace source path does not resolve to the plugin")
    if entry.get("policy") != {
        "installation": "AVAILABLE",
        "authentication": "ON_INSTALL",
    }:
        raise PluginError("marketplace policy is incomplete")
    if entry.get("category") != "Productivity":
        raise PluginError("marketplace category is missing")

    print(f"Codex plugin validated: {PLUGIN_ROOT}")
    print(f"Local marketplace: {MARKETPLACE}")


def main() -> int:
    try:
        generate()
    except (OSError, ValueError, PluginError) as error:
        print(f"FAIL: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
