set dotenv-load := false
set positional-arguments

workspace := justfile_directory()

export CARGO_TARGET_DIR := workspace / ".build/cargo"
export PYTHONPYCACHEPREFIX := workspace / ".build/cache/python"
export RUFF_CACHE_DIR := workspace / ".build/cache/ruff"
export UV_CACHE_DIR := workspace / ".build/cache/uv"
export UV_PROJECT_ENVIRONMENT := workspace / ".build/venv"

python := if os_family() == "windows" { "python" } else { "python3" }

default:
    @just --list

# Install and align the pinned developer toolchain. Just itself is the prerequisite.
bootstrap:
    {{ python }} scripts/bootstrap.py

# Bootstrap without the web bundler, for the native-only CI lane.
bootstrap-native:
    {{ python }} scripts/bootstrap.py --skip-dioxus

# Regenerate both dependency locks after an intentional pin change.
lock:
    cargo generate-lockfile
    uv lock

# Run every local quality and native gate.
check base-path="/universal-ui-kit":
    just check-quality {{ quote(base-path) }}
    just check-native

# Run portable source, Rust, WASM, fallback-Python, prose, and Pages checks.
check-quality base-path="/universal-ui-kit":
    uv sync --all-groups --no-install-project
    {{ python }} scripts/verify_versions.py
    {{ python }} scripts/repo_checks.py static
    cargo fmt --all --check
    cargo clippy --workspace --exclude universal-ui-web --exclude universal-ui-desktop --exclude universal-ui-devtools --all-targets -- -D warnings
    cargo test-core
    cargo test -p ui-dioxus
    cargo test -p universal-ui-gallery
    cargo check -p universal-ui-web --target wasm32-unknown-unknown
    cargo check -p universal-ui-gallery --target wasm32-unknown-unknown
    cargo check -p universal-ui-gallery --no-default-features
    cargo check -p ui-gpu-surface --features backend --target wasm32-unknown-unknown
    uv run --no-sync ruff check python tests/python examples/python scripts
    uv run --no-sync ruff format --check python tests/python examples/python scripts
    uv run --no-sync ty check python tests/python examples/python
    uv run --no-sync python scripts/repo_checks.py python-fallback
    {{ python }} scripts/repo_checks.py pdf
    just prose
    just pages-build {{ quote(base-path) }}

# Run native UI checks and exercise the installed wheel rather than the source tree.
check-native:
    uv sync --all-groups --no-install-project
    cargo check -p universal-ui-desktop
    cargo check -p universal-ui-devtools
    cargo check -p ui-gpu-surface --features backend
    uv run --no-sync python scripts/repo_checks.py python-native

# Lint repository prose and extracted gallery copy. Warnings fail when Vale is installed.
prose:
    {{ python }} scripts/repo_checks.py prose

# Build and verify the exact artifact uploaded to GitHub Pages.
pages-build base-path="/universal-ui-kit":
    {{ python }} scripts/pages.py build {{ quote(base-path) }}

# Build, verify, and serve the Pages artifact at its project-site base path.
pages-serve base-path="/universal-ui-kit" port="8091":
    just pages-build {{ quote(base-path) }}
    {{ python }} scripts/pages.py serve {{ quote(base-path) }} --port {{ port }}

# Serve the gallery with Dioxus live reload from the workspace root.
gallery-dev:
    dx serve --web --package universal-ui-gallery --port 8091

# Bundle the older web/PWA surface into the canonical build tree.
bundle-web:
    {{ python }} scripts/pages.py bundle-web

# Distill the tracked portable skills into an ignored local Codex plugin.
agent-plugin:
    {{ python }} scripts/agent_plugin.py

# Remove only the canonical generated build root.
clean:
    {{ python }} scripts/repo_checks.py clean

# GitHub Actions entrypoint for the quality and Pages lane.
ci-quality base-path="/universal-ui-kit":
    just bootstrap
    just check-quality {{ quote(base-path) }}

# GitHub Actions entrypoint for native libraries, UI checks, and wheel tests.
ci-native:
    sudo apt-get update
    sudo apt-get install -y build-essential file libayatana-appindicator3-dev librsvg2-dev libssl-dev libwebkit2gtk-4.1-dev libxdo-dev lld
    just bootstrap-native
    just check-native
