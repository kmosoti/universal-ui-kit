#!/usr/bin/env python3
"""Portable repository gates used by Just and GitHub Actions."""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
from collections.abc import Iterable, Iterator
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / ".build"


class CheckError(RuntimeError):
    """A repository invariant failed."""


def relative(path: Path) -> str:
    return path.relative_to(ROOT).as_posix()


def section(name: str) -> None:
    print(f"== {name} ==", flush=True)


def run(
    command: list[str],
    *,
    env: dict[str, str] | None = None,
    capture: bool = False,
) -> subprocess.CompletedProcess[bytes]:
    print("+", " ".join(command), flush=True)
    return subprocess.run(
        command,
        cwd=ROOT,
        env=env,
        check=True,
        stdout=subprocess.PIPE if capture else None,
    )


def shipping_lines(text: str) -> Iterator[tuple[int, str]]:
    """Yield Rust shipping lines while excluding cfg(test) modules."""
    state = "code"
    for number, line in enumerate(text.splitlines(), start=1):
        if state == "code":
            if line.startswith("#[cfg(test)]"):
                state = "attribute"
                continue
            yield number, line
        elif state == "attribute":
            state = "inside" if line.rstrip().endswith("{") else "code"
        elif line == "}":
            state = "code"


def rust_files(*roots: str) -> Iterator[tuple[Path, str]]:
    for root in roots:
        for path in sorted((ROOT / root).rglob("*.rs")):
            yield path, path.read_text(encoding="utf-8")


def sites(needle: str, *roots: str) -> list[str]:
    hits: list[str] = []
    for path, text in rust_files(*roots):
        for number, line in enumerate(text.splitlines(), start=1):
            if needle in line and not line.lstrip().startswith(("//", "///", "//!")):
                hits.append(f"{relative(path)}:{number}")
    return hits


def check_tokens_and_visual_constants() -> None:
    section("tokens contract")
    token_path = ROOT / "crates/theme/assets/tokens.json"
    document = json.loads(token_path.read_text(encoding="utf-8"))

    for token_section in ("color", "motion", "space", "radius"):
        if token_section not in document or not document[token_section]:
            raise CheckError(f"tokens.json is missing the {token_section!r} section")

    for name, token in document["color"].items():
        for field in ("value", "role", "use", "avoid"):
            if not token.get(field):
                raise CheckError(f"colour token {name!r} has no {field!r}")

    for name, token in document["motion"].items():
        for field in ("duration_ms", "easing", "iterations", "means"):
            if not token.get(field):
                raise CheckError(f"motion token {name!r} has no {field!r}")
        if not isinstance(token["duration_ms"], int):
            raise CheckError(f"motion token {name!r} has a non-integer duration")

    print(
        f"tokens.json ok: {len(document['color'])} colours, "
        f"{len(document['motion'])} motions, {len(document['space'])} space steps, "
        f"{len(document['radius'])} radii"
    )

    hex_color = re.compile(r"#(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{4}|[0-9a-fA-F]{3})\b")
    css_time_property = re.compile(r"\b(?:animation|transition)(?:-duration|-delay)?\s*:")
    bare_time = re.compile(r"(?<![\w.])-?\d+(?:\.\d+)?m?s\b")
    roots = (ROOT / "crates", ROOT / "apps/gallery", ROOT / "apps/web")
    exempt = ROOT / "crates/theme/assets/base.css"
    offences: list[str] = []

    for root in roots:
        paths = sorted([*root.rglob("*.rs"), *root.rglob("*.css")])
        for path in paths:
            if path == exempt:
                continue
            text = path.read_text(encoding="utf-8")
            lines: Iterable[tuple[int, str]]
            if path.suffix == ".rs":
                lines = shipping_lines(text)
            else:
                lines = enumerate(text.splitlines(), start=1)
            for number, line in lines:
                if hex_color.search(line):
                    offences.append(f"{relative(path)}:{number}: hex colour: {line.strip()[:120]}")
                if css_time_property.search(line) and bare_time.search(line):
                    offences.append(
                        f"{relative(path)}:{number}: literal duration: {line.strip()[:120]}"
                    )

    if offences:
        raise CheckError(
            "hardcoded visual constant in shipping code\n  "
            + "\n  ".join(offences)
            + "\n  put it in crates/theme/assets/tokens.json and reference the token"
        )
    print("no hex literals and no literal durations in shipping Rust or CSS")


def check_observatory_optics() -> None:
    section("observatory optics")
    source_roots = (ROOT / "crates", ROOT / "apps")
    halo_sites = [
        relative(path)
        for root in source_roots
        for path in root.rglob("*")
        if path.is_file() and "HALO_STEPS" in path.read_text(encoding="utf-8", errors="ignore")
    ]
    if halo_sites:
        raise CheckError(f"HALO_STEPS is back in {halo_sites}; the halo is flat discs again")

    gradient_sites = sorted(
        relative(path)
        for root in source_roots
        for path in root.rglob("*.rs")
        if "create_radial_gradient" in path.read_text(encoding="utf-8")
    )
    if gradient_sites != ["crates/ui-dioxus/src/surface.rs"]:
        raise CheckError(
            f"a radial gradient is built outside surface::halo_sprite: {gradient_sites}"
        )

    source = ROOT / "crates/ui-dioxus/src/observatory/painter.rs"
    head = "Op::Glow { c, r, ink } => {"
    text = source.read_text(encoding="utf-8")
    if head not in text:
        raise CheckError(f"{relative(source)} has no {head!r} arm")

    start = text.index(head) + len(head) - 1
    depth = 0
    body = None
    for index in range(start, len(text)):
        if text[index] == "{":
            depth += 1
        elif text[index] == "}":
            depth -= 1
            if depth == 0:
                body = text[start : index + 1]
                break
    if body is None:
        raise CheckError(f"could not find the end of the Op::Glow arm in {relative(source)}")

    problems: list[str] = []
    if "draw_image_with_html_canvas_element_and_dw_and_dh" not in body:
        problems.append("it does not blit the pre-rasterised halo sprite")
    if "set_global_alpha(1.0)" not in body:
        problems.append("it does not restore globalAlpha to 1.0")
    for banned in (".fill()", ".arc(", "fill_with", "create_radial_gradient", "fill_rect"):
        if banned in body:
            problems.append(f"it calls {banned!r}; the halo is being painted, not blitted")
    if problems:
        raise CheckError("the observatory halo is not one sprite blit\n  " + "\n  ".join(problems))
    print("observatory Op::Glow is one sprite blit with globalAlpha restored")


def check_single_implementations() -> None:
    section("one implementation per problem")
    failures: list[str] = []
    cases = (
        (
            'get_context("2d")',
            "crates/ui-dioxus/src/surface.rs",
            "surface::context_2d is the one way to reach a 2d context",
        ),
        (
            "device_pixel_ratio()",
            "crates/ui-dioxus/src/surface.rs",
            "surface::backing_for owns the DPR cap",
        ),
        (
            "ui_theme::parse_color(",
            "crates/ui-dioxus/src/surface.rs",
            "surface::Rgb::from_token_value is the one colour adapter",
        ),
    )
    for needle, home, reason in cases:
        hits = sites(needle, "crates/ui-dioxus", "apps/gallery")
        if len(hits) != 1 or not hits[0].startswith(home):
            failures.append(f"{needle!r} must appear once in {home}: {reason}; found {hits}")

    readers = sorted(
        relative(path) for path, text in rust_files("crates", "apps/gallery") if "fn hex4(" in text
    )
    if readers != ["crates/protocol/src/json.rs"]:
        failures.append(f"the JSON reader must live only in protocol/json.rs; found {readers}")

    serde_sites = sites("serde_json", "crates", "apps/gallery")
    if serde_sites:
        failures.append(
            f"serde_json is back in source; ui_protocol::json is the reader: {serde_sites}"
        )
    manifests = [
        *sorted((ROOT / "crates").glob("*/Cargo.toml")),
        ROOT / "apps/gallery/Cargo.toml",
    ]
    for manifest in manifests:
        for number, line in enumerate(manifest.read_text(encoding="utf-8").splitlines(), 1):
            if line.lstrip().startswith(("serde_json", "serde-json")):
                failures.append(f"{relative(manifest)}:{number} declares serde_json")

    expected_painters = {
        "crates/ui-dioxus/src/observatory/driver.rs",
        "crates/ui-dioxus/src/library/parts_canvas.rs",
    }
    mounts = {
        hit.rsplit(":", maxsplit=1)[0] for hit in sites("Painter::new(", "crates", "apps/gallery")
    }
    if mounts != expected_painters:
        failures.append(
            f"Painter::new mounts changed: expected {expected_painters}, found {mounts}"
        )

    if failures:
        raise CheckError("one-implementation gate failed\n  " + "\n  ".join(failures))
    print("one 2d context, one DPR cap, one colour adapter, one JSON reader, two painter mounts")


def check_reduced_motion() -> None:
    section("reduced motion is answered once")
    setter = ROOT / "crates/ui-dioxus/src/lib.rs"
    answer = ROOT / "crates/theme/assets/base.css"
    found: list[str] = []
    for root_name in ("crates", "apps"):
        root = ROOT / root_name
        for path in sorted([*root.rglob("*.rs"), *root.rglob("*.css")]):
            for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                if "motion-reduced" not in line:
                    continue
                if line.lstrip().startswith(("//", "///", "//!", "/*", "*")):
                    continue
                if path in (setter, answer):
                    continue
                found.append(f"{relative(path)}:{number}: {line.strip()[:100]}")
    if found:
        raise CheckError(
            "motion-reduced is named outside its setter and answer\n  " + "\n  ".join(found)
        )
    print("motion-reduced: one setter, one answer")


def check_guide() -> None:
    section("guide covers AGENTS.md")
    headings = re.findall(
        r"^## (.+)$", (ROOT / "AGENTS.md").read_text(encoding="utf-8"), re.MULTILINE
    )
    guide = (ROOT / "apps/gallery/src/routes/guide.rs").read_text(encoding="utf-8")
    missing = [heading for heading in headings if heading not in guide]
    if missing:
        raise CheckError("guide.rs does not cover: " + ", ".join(missing))
    print(f"guide route covers all {len(headings)} AGENTS.md sections")


def tracked_files() -> list[str]:
    result = subprocess.run(
        ["git", "ls-files", "-z"],
        cwd=ROOT,
        check=True,
        stdout=subprocess.PIPE,
    )
    return [
        entry.decode()
        for entry in result.stdout.split(b"\0")
        if entry and (ROOT / entry.decode()).exists()
    ]


def contains_files(path: Path) -> bool:
    if path.is_file() or path.is_symlink():
        return True
    return path.is_dir() and any(child.is_file() or child.is_symlink() for child in path.rglob("*"))


def check_repository_hygiene() -> None:
    section("repository hygiene")
    failures: list[str] = []
    tracked = tracked_files()

    agent_files = [path for path in tracked if path == ".agents" or path.startswith(".agents/")]
    if agent_files:
        failures.append(f"agent workspace files are tracked: {agent_files[:8]}")

    raw_scripts = [path for path in tracked if Path(path).suffix.lower() in {".sh", ".ps1"}]
    if raw_scripts:
        failures.append(f"raw shell or PowerShell files are tracked: {raw_scripts}")

    vendor_files = [
        path for path in ("CLAUDE.md", ".claude", ".codex") if contains_files(ROOT / path)
    ]
    if vendor_files:
        failures.append(
            "vendor-specific agent files must live below ignored .agents: " + str(vendor_files)
        )

    forbidden_paths = [
        ROOT / "target",
        ROOT / ".venv",
        ROOT / ".pytest_cache",
        ROOT / ".ruff_cache",
        ROOT / "dist",
    ]
    for app in (ROOT / "apps").glob("*"):
        forbidden_paths.extend((app / "target", app / "dist", app / ".dioxus"))
    present = [relative(path) for path in forbidden_paths if contains_files(path)]
    if present:
        failures.append(f"generated directories exist outside .build: {present}")

    generated_design = [
        relative(path)
        for path in (ROOT / "design-canvas").glob("*.html")
        if not path.name.endswith(".dc.html")
    ]
    if generated_design:
        failures.append(f"generated design HTML exists in the source tree: {generated_design}")

    extensions = [
        relative(path)
        for suffix in ("*.so", "*.pyd", "*.dylib")
        for path in (ROOT / "python").rglob(suffix)
    ]
    if extensions:
        failures.append(f"compiled Python extensions exist in the source tree: {extensions}")

    archives = [
        relative(path)
        for pattern in ("*.zip", "*.tar", "*.tar.gz", "*.tgz", "*.SHA256")
        for path in ROOT.glob(pattern)
    ]
    if archives:
        failures.append(f"scaffold archives exist at repository root: {archives}")

    cache_dirs: list[str] = []
    for current, directories, _files in os.walk(ROOT):
        current_path = Path(current)
        if current_path in (ROOT / ".git", ROOT / ".build", ROOT / ".agents"):
            directories[:] = []
            continue
        if "__pycache__" in directories:
            cache_dirs.append(relative(current_path / "__pycache__"))
            directories.remove("__pycache__")
    if cache_dirs:
        failures.append(f"Python caches exist outside .build: {cache_dirs}")

    for workflow in sorted((ROOT / ".github/workflows").glob("*.y*ml")):
        for number, line in enumerate(workflow.read_text(encoding="utf-8").splitlines(), 1):
            match = re.match(r"^\s*-?\s*run:\s*(.+?)\s*$", line)
            if match is None:
                continue
            command = match.group(1).strip("\"'")
            if not command.startswith("just "):
                failures.append(f"{relative(workflow)}:{number} bypasses Just with run: {command}")

    if failures:
        raise CheckError("repository hygiene failed\n  " + "\n  ".join(failures))
    print("tracked agent data absent; generated output is isolated to .build")


def static_checks() -> None:
    check_tokens_and_visual_constants()
    check_observatory_optics()
    check_single_implementations()
    check_reduced_motion()
    check_guide()
    check_repository_hygiene()


def validate_pdf(data: bytes) -> None:
    if not data.startswith(b"%PDF-1.4\n"):
        raise CheckError("the file does not start with PDF 1.4")
    if not data.rstrip(b"\n").endswith(b"%%EOF"):
        raise CheckError("the file does not end with EOF")

    startxref = data.rfind(b"startxref")
    if startxref < 0:
        raise CheckError("the PDF has no startxref")
    xref_at = int(data[startxref:].split(b"\n")[1])
    if not data[xref_at:].startswith(b"xref"):
        raise CheckError(f"startxref points at {xref_at}, which is not an xref table")

    lines = data[xref_at:].split(b"\n")
    count = int(lines[1].split()[1])
    checked = 0
    for number, line in enumerate(lines[2 : 2 + count]):
        if line.split()[2:3] != [b"n"]:
            continue
        offset = int(line.split()[0])
        expected = f"{number} 0 obj".encode()
        if not data[offset:].startswith(expected):
            raise CheckError(f"xref entry {number} points at {offset}, not {expected.decode()!r}")
        checked += 1
    if checked == 0:
        raise CheckError("the xref table has no in-use entries")

    streams = 0
    for match in re.finditer(rb"/Length (\d+)[^>]*>>\s*stream\n", data):
        length = int(match.group(1))
        body_at = match.end()
        if data[body_at + length : body_at + length + 10] != b"\nendstream":
            raise CheckError(
                f"a stream length of {length} at byte {match.start()} misses endstream"
            )
        streams += 1
    if streams == 0:
        raise CheckError("the document has no content stream")
    print(
        f"ats pdf ok: {checked} xref entries and {streams} stream lengths byte-accurate, "
        f"{len(data)} bytes"
    )


def check_pdf() -> None:
    section("resume ATS PDF offset walk")
    output = BUILD / "reports/ats-resume.pdf"
    output.parent.mkdir(parents=True, exist_ok=True)
    result = run(
        ["cargo", "run", "-q", "-p", "ui-dioxus", "--example", "ats_pdf"],
        capture=True,
    )
    output.write_bytes(result.stdout)
    validate_pdf(result.stdout)


def extracted_ui_copy() -> str:
    string = re.compile(r'"((?:[^"\\]|\\.)*)"')
    braces = re.compile(r"\{[^{}]*\}")
    output: list[str] = []
    roots = (ROOT / "apps/gallery/src", ROOT / "crates/ui-dioxus/src")
    for root in roots:
        for path in sorted(root.rglob("*.rs")):
            for line in (text for _number, text in shipping_lines(path.read_text())):
                stripped = line.lstrip()
                if stripped.startswith(("//", "///", "//!")):
                    continue
                for match in string.finditer(line):
                    value = match.group(1)
                    if value.startswith(("http", "/", "--", "#")):
                        continue
                    masked = braces.sub("it", value)
                    if len(masked.split()) >= 4:
                        output.append(masked)

    tokens = json.loads((ROOT / "crates/theme/assets/tokens.json").read_text())
    for token_section in ("color", "motion"):
        for token in tokens.get(token_section, {}).values():
            for field in ("role", "means"):
                if field in token:
                    output.append(token[field])
            for field in ("use", "avoid"):
                output.extend(token.get(field, []))
    return "\n\n".join(dict.fromkeys(output)) + "\n"


def vale_lint(vale: str, paths: list[str]) -> None:
    human = subprocess.run(
        [vale, "--no-wrap", *paths],
        cwd=ROOT,
        check=False,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    print(human.stdout, end="")
    result = subprocess.run(
        [vale, "--no-wrap", "--output=JSON", *paths],
        cwd=ROOT,
        check=False,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )
    try:
        document = json.loads(result.stdout or "{}")
    except json.JSONDecodeError as error:
        raise CheckError(f"Vale produced invalid JSON: {error}") from error
    bad = sum(
        1
        for alerts in document.values()
        for alert in alerts
        if alert.get("Severity") in ("error", "warning")
    )
    if bad:
        raise CheckError(f"prose gate found {bad} error or warning finding(s)")


def check_prose() -> None:
    vale = shutil.which("vale")
    if vale is None:
        fallback = Path.home() / ".local/bin/vale"
        if fallback.is_file():
            vale = str(fallback)
    if vale is None:
        print("prose gate SKIPPED: vale not installed (https://vale.sh)")
        return

    section("prose: markdown")
    skill_paths = [relative(path) for path in sorted((ROOT / "skills").glob("*/SKILL.md"))]
    vale_lint(vale, ["AGENTS.md", "README.md", *skill_paths])

    section("prose: UI copy")
    output = BUILD / "tmp/ui-copy.md"
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(extracted_ui_copy(), encoding="utf-8")
    vale_lint(vale, [relative(output)])
    print("prose gate ok")


def python_tests(expected_backend: str) -> None:
    environment = os.environ.copy()
    environment["UNIVERSAL_UI_EXPECT_BACKEND"] = expected_backend
    if expected_backend == "fallback":
        source = str(ROOT / "python")
        existing = environment.get("PYTHONPATH")
        environment["PYTHONPATH"] = source if not existing else os.pathsep.join((source, existing))
    else:
        environment.pop("PYTHONPATH", None)
    run([sys.executable, "-m", "pytest"], env=environment)


def check_python_fallback() -> None:
    section("Python fallback contract")
    python_tests("fallback")


def check_python_native() -> None:
    section("Python native wheel contract")
    wheels = BUILD / "wheels"
    if wheels.exists():
        shutil.rmtree(wheels)
    wheels.mkdir(parents=True)
    run(["maturin", "build", "--release", "--out", str(wheels)])
    built = sorted(wheels.glob("*.whl"))
    if len(built) != 1:
        raise CheckError(f"expected one native wheel, found {[path.name for path in built]}")
    run(["uv", "pip", "install", "--python", sys.executable, "--reinstall", str(built[0])])
    python_tests("native")


def clean() -> None:
    expected = ROOT / ".build"
    if BUILD.resolve() != expected.resolve():
        raise CheckError(f"refusing to clean unexpected path: {BUILD}")
    if BUILD.exists():
        shutil.rmtree(BUILD)
        print(f"removed {BUILD}")
    else:
        print(f"already clean: {BUILD}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "command",
        choices=("static", "pdf", "prose", "python-fallback", "python-native", "clean"),
    )
    args = parser.parse_args()

    commands = {
        "static": static_checks,
        "pdf": check_pdf,
        "prose": check_prose,
        "python-fallback": check_python_fallback,
        "python-native": check_python_native,
        "clean": clean,
    }
    try:
        commands[args.command]()
    except (CheckError, subprocess.CalledProcessError) as error:
        print(f"FAIL: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
