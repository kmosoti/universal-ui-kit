# Development setup

## Common tools

- Rustup with Rust `1.98.0`
- WASM target `wasm32-unknown-unknown`
- Python `3.14.7`
- uv `0.12.5`
- Dioxus CLI `0.7.10`
- Just `1.57.0`

Install the pinned Just release, then run `just bootstrap` to install and align the rest.

## Linux and WSL

Dioxus desktop uses WebKitGTK. On Ubuntu, install the current Dioxus prerequisites:

```bash
sudo apt update
sudo apt install -y \
  libwebkit2gtk-4.1-dev \
  build-essential \
  curl \
  wget \
  file \
  libxdo-dev \
  libssl-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  lld
```

For WSL2, web development is straightforward. Desktop windows rely on WSLg/display integration and may emit harmless `libEGL` warnings. Build the Windows desktop artifact from Windows when Windows-native behavior is the actual target.

## Windows

Dioxus desktop uses WebView2. Modern Windows installations normally have it through Edge. Use a native PowerShell terminal for installer/bundle verification even when most development occurs in WSL.

## macOS

Install Xcode Command Line Tools. Dioxus desktop uses the system WebView. Safari is also the required browser for validating the WebKit execution path and iOS PWA behavior.

## Commands

Core only:

```bash
cargo check-core
cargo test-core
```

Gallery (run `dx` from the workspace root; `dx` 0.7.10 resolves workspace
`default_members` against the current directory and panics from inside an app
directory on some setups, observed under WSL2):

```bash
cargo check -p universal-ui-gallery --target wasm32-unknown-unknown
just gallery-dev
just pages-build
```

Web target:

```bash
cargo check -p universal-ui-web --target wasm32-unknown-unknown
just bundle-web
```

Dioxus desktop:

```bash
cd apps/desktop && dx serve --desktop
```

Native egui:

```bash
cargo run -p universal-ui-devtools
```

GPU adapter contract only, then the concrete backend:

```bash
cargo check -p ui-gpu-surface
cargo check -p ui-gpu-surface --features backend
```

Python extension:

```bash
just check-quality
just check-native
```

The first command exercises the pure-Python fallback from `python/`. The second
builds a wheel into `.build/wheels`, installs it into the isolated environment,
and proves that the native backend is selected. No extension is written beside
the source package.

## Feature policy

Keep default features disabled on major UI crates and enable the intended path explicitly. This prevents an accidental second renderer or platform backend from quietly entering the binary.

- Dioxus shared components use `minimal`.
- Web executable adds `document` + `web` for PWA metadata and DOM rendering.
- Desktop executable adds `desktop` without inheriting web-only head metadata.
- eframe enables wgpu, accessibility, fonts, links, Wayland, and X11. Glow is excluded.
- `ui-gpu-surface` keeps its direct wgpu backend optional so protocol/kernel checks remain cheap.

## Lock discipline

After dependency changes:

```bash
just lock
just check
```

Review the transitive diff rather than treating a green resolver as evidence of compatibility.

## This machine / WSL quirks (moved from AGENTS.md)

- `cargo` and `dx` may be **off the default PATH** in WSL shells. Add the
  Rustup Cargo bin directory before running Just.
- Run `dx` from the **workspace root**, never from `apps/*`: dx 0.7.10
  canonicalizes workspace `default_members` relative to the cwd and panics
  from a subdirectory.
- Stop a dev server with `pgrep -f "dx serve" | xargs -r kill` — there is no
  `lsof` on this box.
- No Linux-side browser is installed. For a rendered check from WSL, run
  `just pages-serve /universal-ui-kit 8123` and drive the
  Windows-side Chrome headlessly:
  `"/mnt/c/Program Files/Google/Chrome/Application/chrome.exe" --headless=new
  --screenshot=C:\\...\\shot.png
  "http://localhost:8123/universal-ui-kit/#/node-plane"`.
