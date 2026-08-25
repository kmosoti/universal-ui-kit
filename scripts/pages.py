#!/usr/bin/env python3
"""Build, validate, and locally serve the GitHub Pages artifact."""

from __future__ import annotations

import argparse
import functools
import http.server
import json
import mimetypes
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path, PurePosixPath
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / ".build"
PAGES = BUILD / "pages"
NEXT = BUILD / "pages-next"
DX_PUBLIC = BUILD / "cargo/dx/universal-ui-gallery/release/web/public"
ASSET_PATTERN = re.compile(r"(?:src|href)=[\"']([^\"']+)[\"']")
GLUE_PATTERN = re.compile(r"universal-ui-gallery-[A-Za-z0-9]+\.js")
WASM_PATTERN = re.compile(r"universal-ui-gallery_bg-[A-Za-z0-9]+\.wasm")


class PagesError(RuntimeError):
    """The Pages artifact is incomplete, stale, or incorrectly based."""


def normalize_base_path(value: str) -> str:
    stripped = value.strip()
    if not stripped or stripped == "/":
        return "/"
    return "/" + stripped.strip("/")


def remove_generated(path: Path) -> None:
    try:
        path.relative_to(BUILD)
    except ValueError as error:
        raise PagesError(f"refusing to remove a path outside .build: {path}") from error
    if path.exists():
        shutil.rmtree(path)


def locate_bundle_root(output: Path) -> Path:
    """Return the directory containing index.html across Dioxus layouts."""
    if (output / "index.html").is_file():
        return output
    nested = output / "public"
    if (nested / "index.html").is_file():
        return nested
    raise PagesError(f"Dioxus did not create a web artifact below {output}")


def promote_bundle(staging: Path, destination: Path) -> None:
    """Move only the deployable bundle into its canonical build directory."""
    bundle = locate_bundle_root(staging)
    os.replace(bundle, destination)
    if staging.exists():
        remove_generated(staging)


def run(*command: str) -> None:
    print("+", " ".join(command), flush=True)
    subprocess.run(command, cwd=ROOT, check=True)


def source_path(root: Path, url: str, base_path: str) -> Path | None:
    split = urlsplit(url)
    if split.scheme or split.netloc or url.startswith(("data:", "blob:", "#")):
        return None
    path = unquote(split.path)
    if not path:
        return None
    if path.startswith("/"):
        if base_path == "/":
            relative_url = path.removeprefix("/")
        else:
            prefix = base_path + "/"
            if path in (base_path, prefix):
                relative_url = ""
            elif path.startswith(prefix):
                relative_url = path.removeprefix(prefix)
            else:
                raise PagesError(f"root-relative URL escapes the Pages base path: {url}")
    else:
        relative_url = path.removeprefix("./")

    parts = PurePosixPath(relative_url).parts
    if ".." in parts:
        raise PagesError(f"artifact URL contains a parent traversal: {url}")
    return root.joinpath(*parts) if parts else root / "index.html"


def verify_static_resources(root: Path, base_path: str, index_text: str) -> None:
    for url in ASSET_PATTERN.findall(index_text):
        path = source_path(root, url, base_path)
        if path is not None and not path.is_file():
            raise PagesError(f"index.html references missing artifact {url!r} ({path})")

    manifest_path = root / "manifest.webmanifest"
    register_path = root / "register-pwa.js"
    worker_path = root / "service-worker.js"
    for path in (manifest_path, register_path, worker_path):
        if not path.is_file():
            raise PagesError(f"required PWA resource is missing: {path}")

    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    for field in ("start_url", "scope"):
        if manifest.get(field) != "./":
            raise PagesError(f"manifest {field} must be './', found {manifest.get(field)!r}")
    for icon in manifest.get("icons", []):
        path = source_path(root, icon.get("src", ""), base_path)
        if path is None or not path.is_file():
            raise PagesError(f"manifest references missing icon: {icon.get('src')!r}")

    register = register_path.read_text(encoding="utf-8")
    registration = re.compile(
        r"register\(\s*['\"]\./service-worker\.js['\"]\s*,\s*"
        r"\{\s*scope\s*:\s*['\"]\./['\"]\s*\}\s*\)"
    )
    if registration.search(register) is None:
        raise PagesError("service-worker registration is not relative to the project site")
    worker = worker_path.read_text(encoding="utf-8")
    for required in (
        '"./"',
        '"./manifest.webmanifest"',
        '"./icons/icon.svg"',
        '"./icons/icon-192.png"',
        '"./icons/icon-512.png"',
    ):
        if required not in worker:
            raise PagesError(f"service-worker shell omits {required}")


def verify_links_and_budget(root: Path, base_path: str) -> None:
    index = root / "index.html"
    if not index.is_file():
        raise PagesError(f"{index} is missing")
    index_text = index.read_text(encoding="utf-8")

    scripts = sorted(set(GLUE_PATTERN.findall(index_text)))
    if len(scripts) != 1:
        raise PagesError(f"index.html must reference one gallery glue script; found {scripts}")
    glue = root / "assets" / scripts[0]
    if not glue.is_file():
        raise PagesError(f"index.html references missing glue script: {glue}")

    wasm_names = sorted(set(WASM_PATTERN.findall(glue.read_text(errors="replace"))))
    if len(wasm_names) != 1:
        raise PagesError(f"the glue script must fetch one WASM file; found {wasm_names}")
    wasm = root / "assets" / wasm_names[0]
    brotli = root / "assets" / f"{wasm_names[0]}.br"
    if not wasm.is_file() or not brotli.is_file():
        raise PagesError(f"the current WASM or its Brotli sibling is missing: {wasm_names[0]}")

    disk_glue = sorted((root / "assets").glob("universal-ui-gallery-*.js"))
    disk_wasm = sorted((root / "assets").glob("universal-ui-gallery_bg-*.wasm"))
    if disk_glue != [glue] or disk_wasm != [wasm]:
        raise PagesError(
            "stale hashed bundles are present: "
            f"glue={[path.name for path in disk_glue]}, wasm={[path.name for path in disk_wasm]}"
        )

    hero = (ROOT / "apps/gallery/src/routes/hero.rs").read_text(encoding="utf-8")
    maximum_match = re.search(r"BUNDLE_KIB_MAX: f32 = ([0-9.]+)", hero)
    declared_match = re.search(r"pub const BUNDLE_KIB: f32 = ([0-9.]+)", hero)
    if maximum_match is None or declared_match is None:
        raise PagesError("hero.rs does not declare both bundle measurements")
    maximum_kib = float(maximum_match.group(1))
    declared_kib = float(declared_match.group(1))
    measured_kib = brotli.stat().st_size / 1024
    print(f"gallery initial wasm: {brotli.name}")
    print(
        f"                      {brotli.stat().st_size} bytes brotli "
        f"({measured_kib:.1f} KiB), budget {maximum_kib:.1f} KiB"
    )
    if measured_kib > maximum_kib:
        raise PagesError("gallery WASM is over the Brotli budget")
    if declared_kib > maximum_kib:
        raise PagesError("the hero's bundle claim is over the budget")
    if abs(measured_kib - declared_kib) > 0.03 * measured_kib:
        raise PagesError(
            f"hero claims {declared_kib:.1f} KiB but the artifact is {measured_kib:.1f} KiB"
        )
    print(f"hero payload claim ok: declared {declared_kib:.1f} KiB")

    verify_static_resources(root, base_path, index_text)


def verify(root: Path, base_path: str) -> None:
    if not root.is_dir():
        raise PagesError(f"Pages artifact does not exist: {root}")
    files = [path for path in root.rglob("*") if path.is_file() or path.is_symlink()]
    if not files:
        raise PagesError("Pages artifact is empty")
    for path in files:
        if path.is_symlink():
            raise PagesError(f"Pages artifact contains a symbolic link: {path}")
        if path.stat().st_nlink != 1:
            raise PagesError(f"Pages artifact contains a hard-linked file: {path}")
    verify_links_and_budget(root, base_path)
    print(f"Pages artifact verified: {root} ({len(files)} files, base {base_path})")


def build(base_path: str) -> None:
    base_path = normalize_base_path(base_path)
    BUILD.mkdir(parents=True, exist_ok=True)
    remove_generated(DX_PUBLIC)
    remove_generated(NEXT)
    remove_generated(PAGES)
    run(
        "dx",
        "bundle",
        "--release",
        "--package",
        "universal-ui-gallery",
        "--platform",
        "web",
        "--base-path",
        base_path,
        "--out-dir",
        str(NEXT),
    )
    bundle = locate_bundle_root(NEXT)
    verify(bundle, base_path)
    promote_bundle(NEXT, PAGES)
    print(f"Pages artifact ready: {PAGES}")


def bundle_web() -> None:
    destination = BUILD / "web"
    staging = BUILD / "web-next"
    internal = BUILD / "cargo/dx/universal-ui-web/release/web/public"
    BUILD.mkdir(parents=True, exist_ok=True)
    remove_generated(internal)
    remove_generated(staging)
    remove_generated(destination)
    run(
        "dx",
        "bundle",
        "--release",
        "--package",
        "universal-ui-web",
        "--platform",
        "web",
        "--out-dir",
        str(staging),
    )
    promote_bundle(staging, destination)
    print(f"Web/PWA bundle ready: {destination}")


class ProjectSiteHandler(http.server.SimpleHTTPRequestHandler):
    """Serve one directory below an arbitrary GitHub project-site prefix."""

    def __init__(self, *args: object, directory: str, base_path: str, **kwargs: object) -> None:
        self.base_path = base_path
        super().__init__(*args, directory=directory, **kwargs)

    def do_GET(self) -> None:
        request_path = urlsplit(self.path).path
        if request_path == "/" and self.base_path != "/":
            self.send_response(302)
            self.send_header("Location", self.base_path + "/")
            self.end_headers()
            return
        if self.base_path != "/":
            if request_path == self.base_path:
                self.send_response(302)
                self.send_header("Location", self.base_path + "/")
                self.end_headers()
                return
            prefix = self.base_path + "/"
            if not request_path.startswith(prefix):
                self.send_error(404)
                return
            suffix = request_path.removeprefix(self.base_path)
            split = urlsplit(self.path)
            self.path = suffix + (("?" + split.query) if split.query else "")
        super().do_GET()


def serve(base_path: str, port: int) -> None:
    base_path = normalize_base_path(base_path)
    verify(PAGES, base_path)
    mimetypes.add_type("application/wasm", ".wasm")
    handler = functools.partial(
        ProjectSiteHandler,
        directory=str(PAGES),
        base_path=base_path,
    )
    server = http.server.ThreadingHTTPServer(("127.0.0.1", port), handler)
    print(f"Serving {PAGES} at http://127.0.0.1:{port}{base_path}/", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()


def main() -> int:
    parser = argparse.ArgumentParser()
    subparsers = parser.add_subparsers(dest="command", required=True)

    build_parser = subparsers.add_parser("build")
    build_parser.add_argument("base_path", nargs="?", default="/universal-ui-kit")

    verify_parser = subparsers.add_parser("verify")
    verify_parser.add_argument("base_path", nargs="?", default="/universal-ui-kit")

    serve_parser = subparsers.add_parser("serve")
    serve_parser.add_argument("base_path", nargs="?", default="/universal-ui-kit")
    serve_parser.add_argument("--port", type=int, default=8091)

    subparsers.add_parser("bundle-web")
    args = parser.parse_args()

    try:
        if args.command == "build":
            build(args.base_path)
        elif args.command == "verify":
            verify(PAGES, normalize_base_path(args.base_path))
        elif args.command == "serve":
            serve(args.base_path, args.port)
        else:
            bundle_web()
    except (PagesError, subprocess.CalledProcessError, OSError) as error:
        print(f"FAIL: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
