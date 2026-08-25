# Compatibility and pin policy

## Verified set

Verified on **2026-08-24** against official release pages, package indexes, and crate metadata.

| Component | Exact pin | Compatibility role |
|---|---:|---|
| Rust toolchain | `1.98.0` | Build toolchain |
| Project Rust floor | `1.98` | Deliberately aligned with the pinned build toolchain |
| Python development runtime | `3.14.7` | Local and CI interpreter |
| Python package floor | `3.12` | Source and `abi3-py312` wheel floor |
| uv | `0.12.5` | Python environment and lock resolver |
| Just | `1.57.0` | Developer and CI command runner |
| Dioxus | `0.7.10` | Shared semantic UI |
| Dioxus CLI | `0.7.10` | Matching web/desktop bundler |
| egui/eframe | `0.36.1` | Native diagnostic UI |
| wgpu | `30.0.0` | Native and WebGPU abstraction |
| bytemuck | `1.25.2` | Checked POD buffer projection |
| wasm-bindgen | `0.2.127` | WASM/JS ABI layer |
| web-sys | `0.3.104` | Generated Web API bindings |
| PyO3 | `0.29.2` | Rust/Python binding |
| maturin | `1.14.1` | Python extension builder |
| Serde | `1.0.229` | Protocol serialization |
| serde_json | `1.0.151` | JSON diagnostics/interchange |
| Ruff | `0.16.4` | Python lint and format |
| pytest | `9.1.1` | Python tests |
| ty | `0.0.74` | Python type checks |

## Decisive compatibility facts

- `egui-wgpu 0.36.1` declares `wgpu ^30.0`, so `wgpu 30.0.0` is the aligned direct pin. egui itself documents Rust 1.95 as its floor, but this scaffold intentionally uses Rust 1.98 for both development and the manifest floor.
- Dioxus framework and CLI are pinned to the same `0.7.10` release line.
- Dioxus `0.8.0-alpha.1` exists but is a pre-release and is not selected for a stable scaffold.
- PyO3 `0.29.2` supports `abi3-py312`; development is pinned to Python `3.14.7`, while built wheels can target CPython 3.12 and later non-free-threaded interpreters.
- eframe's default renderer is wgpu. This project selects that renderer explicitly and does not enable Glow.

## Exact pins versus lockfiles

`Cargo.toml` and `pyproject.toml` use exact direct pins. Exact direct pins prevent an unreviewed minor upgrade from changing a framework API, but they do not freeze every transitive dependency.

`Cargo.lock` and `uv.lock` provide the second layer. Generate both on a networked development machine:

```bash
just lock
```

Commit them for applications. Library publishers may choose a different Cargo lock policy, but this repository is an application workspace, so committing `Cargo.lock` is recommended.

## Update procedure

1. Read upstream release notes and migration guides.
2. Update one compatibility cluster at a time:
   - Dioxus + `dx`,
   - egui/eframe + wgpu,
   - PyO3 + maturin + Python,
   - wasm-bindgen + web-sys.
3. Regenerate lockfiles.
4. Run all core, web, native, and Python checks.
5. Exercise Chrome/Chromium, Firefox, and Safari/WebKit manually.
6. Record a new verification date in this file and `versions.toml`.

Do not let an automated updater merge a major framework or graphics upgrade without a compatibility branch.
