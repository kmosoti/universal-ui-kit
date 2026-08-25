# Release process

## Before release

1. Run `just lock` after dependency changes.
2. Run `just check`.
3. Exercise web behavior in Chromium, Firefox, and Safari/WebKit.
4. Exercise the Dioxus desktop app on every target OS being shipped.
5. Run an idle CPU/GPU and memory-growth check.
6. Verify PWA install, offline fallback, and service-worker upgrade.

## Web/PWA

```bash
just pages-build /universal-ui-kit
```

The verified GitHub Pages artifact is `.build/pages`. It is rebuilt from a
fresh Dioxus staging directory, so an earlier hash cannot leak into the
deployment. Upload that directory through the Pages artifact action; do not
commit it or publish Dioxus's internal output.

## Dioxus desktop

Build on each native operating system:

```bash
cd apps/desktop
dx bundle --desktop --release --features bundle
```

Cross-compiling a GUI binary is not equivalent to validating the host WebView and installer.

## Native egui devtools

```bash
cargo build -p universal-ui-devtools --release
```

## Python wheels

Local wheel:

```bash
just check-native
```

The extension targets `abi3-py312`. The recipe builds the wheel under
`.build/wheels`, installs it without editing the source tree, and runs the
native contract. Build and test wheel artifacts per operating system and
architecture. Free-threaded Python has a separate ABI story; do not label this
wheel free-threaded compatible without a dedicated PyO3 `abi3t` release path
and tests.

## Versioning

- Protocol-breaking changes require a protocol version change.
- Renderer-only changes do not automatically change the protocol.
- Python public API changes follow semantic versioning independently of internal crate refactors.
