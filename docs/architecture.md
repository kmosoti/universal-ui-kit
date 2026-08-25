# Architecture

## Objective

Provide one durable application core that can be projected into four distinct environments without pretending those environments have identical rendering economics:

- semantic browser/PWA UI,
- WebView desktop UI,
- native engineering tools,
- high-density GPU surfaces.

## Layer model

```mermaid
flowchart TB
    subgraph External
      PY[Python callers]
      USER[Browser or desktop user]
    end

    subgraph Adapters
      PYO3[PyO3 binding]
      DX[Dioxus adapter]
      EG[egui adapter]
      WG[wgpu adapter]
    end

    subgraph Core
      K[Kernel]
      PR[Protocol]
    end

    PY --> PYO3 --> K
    USER --> DX --> K
    USER --> EG --> K
    K --> WG
    K --> PR
    DX --> PR
    EG --> PR
    PYO3 --> PR
```

### `ui-protocol`

Owns serializable commands, events, snapshots, and protocol versioning. This is the only representation allowed to cross process, language, or persistent boundaries without an explicit adapter.

### `ui-kernel`

Owns deterministic state transitions. A command plus a prior state yields the next state and event. It has no renderer, browser, GPU, or Python dependencies.

### `ui-dioxus`

Projects a kernel into semantic HTML/CSS components, and carries the kit's canvas layer: `iso.rs` (the frozen isometric camera), `surface.rs` (listeners, frame loops, backing-store sizing, the halo sprite; the only place a canvas may be attached), `pdf.rs` (a dependency-free PDF 1.4 emitter), the two scene composites (`node_plane`, `observatory`), and the parts library. Composites are testable on the host because rendering is split from painting. It may compose browser-native controls and CSS animation, but must not turn large datasets into one DOM node per record.

### `universal-ui-gallery`

The shippable surface: a hash-routed shell over nine routes. Routes load and validate fixtures at the edge and hand composites their props; a composite never fetches. The gallery is also the proof of the boundaries above, and `just check` gates its claims (tokens contract, optics, one implementation per problem, size budget, prose).

### `ui-gpu-surface`

Defines GPU-safe data and frame policies. Its direct wgpu dependency is behind the `backend` feature, and it does not initialize a device merely because the application starts. A concrete graph or plot renderer should be added as a vertical slice when the first real surface exists.

### `universal-ui-devtools`

Uses egui for native inspection and engineering workflows. It is not the public web shell and therefore does not constrain web semantics or accessibility.

### Python binding

Provides a command-oriented facade. Python does not own a duplicate reactive state tree. Bulk data should eventually cross through a dedicated buffer protocol or Arrow adapter, but that dependency is intentionally absent until measured data volumes justify it.

## Black-box contracts

Each module exposes outcomes rather than implementation details:

| Boundary | Input | Output | Hidden implementation |
|---|---|---|---|
| Kernel | `Command` | `Event` + snapshot | state mutation strategy |
| Dioxus adapter | snapshot/events | semantic UI | reconciliation details |
| GPU adapter | packed vertices + policy | rendered surface | backend and shader pipeline |
| Python adapter | Python methods | primitive values/JSON | PyO3 and Rust ownership |

## State ownership

There is one authoritative mutable state per running kernel. UI-local ephemeral state is permitted for concerns that do not change domain truth, such as hover, focus, an open popover, or an unfinished text edit.

## Adding a feature

Example: add graph selection.

1. Add `Command::Select { id }` and its event semantics.
2. Implement and test the transition in `ui-kernel`.
3. Render selection in Dioxus and egui.
4. Pack selected-node metadata for the GPU adapter if a GPU surface exists.
5. Expose `Kernel.select()` in Python only when automation needs it.

No renderer reaches around the kernel to mutate shared state.
