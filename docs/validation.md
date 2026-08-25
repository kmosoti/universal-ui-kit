# Validation status

The repository gate was last run on **2026-08-24** with the pinned toolchain.

## Full local gate

```bash
just bootstrap
just check
```

`just check` covers the portable and native lanes: version consistency, Rust
formatting and Clippy, every Rust test suite, host and WASM checks, architecture
scans, the ATS PDF offset walk, pure-Python fallback tests, an installed native
wheel, prose, and the production Pages bundle.

Generated files are constrained to `.build`. The production artifact is
`.build/pages`; the gate follows `index.html` to the current glue script and
WASM, rejects stale hash siblings, then checks the Brotli ceiling and the hero's
published measurement.

The clean local run passed 84 core, protocol, theme, and GPU tests; 140
renderer tests; 72 gallery tests; and both eight-test Python contracts. The
Pages verifier found 11 deployable files and measured the initial WASM at
316,047 Brotli bytes (308.6 KiB) against a 325 KiB ceiling. Building the Pages
artifact twice produced the same single current JS/WASM pair with no stale
siblings.

## CI lanes

The GitHub workflow runs two independent gates before deployment:

```bash
just ci-quality /universal-ui-kit
just ci-native
```

The first produces and uploads `.build/pages`. The second installs the Linux UI
system libraries and checks desktop, devtools, the GPU backend, and the native
Python wheel. GitHub Pages deploys only after both jobs pass.

## Browser acceptance

The project-prefix preview returned `200` for the document, manifest, and WASM,
served WASM as `application/wasm`, and returned `404` for a URL outside
`/universal-ui-kit/`.

Before a public release, validate the project-site URL in current Chromium,
Firefox, and Safari/WebKit. Exercise all nine hash routes, PWA installation,
offline navigation, service-worker upgrade, route switching, and an idle
CPU/GPU and memory-growth check.

Do not tag a release until both lockfiles are committed, CI is green from a
clean checkout, and the live Pages artifact has passed those browser checks.
