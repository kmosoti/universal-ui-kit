# Performance model

## Budget before optimization

These are engineering budgets, not framework benchmark claims.

| Metric | Initial budget |
|---|---:|
| Idle CPU after quiescence | approximately 0% |
| Idle GPU after quiescence | approximately 0% |
| 60 Hz frame budget | 16.7 ms |
| 120 Hz frame budget | 8.3 ms |
| Main-thread work for routine interaction | under 8 ms |
| Typical visible DOM population | hundreds, not thousands |
| Background-tab rendering | zero application-driven frames |
| Long-session memory trend | approximately flat after warm-up |
| Python-to-Rust calls | command/batch granularity |
| CPU-to-GPU uploads | changed contiguous ranges only |

## Renderer selection

| UI shape | Renderer |
|---|---|
| Text, buttons, forms, navigation | DOM through Dioxus |
| Responsive layout | CSS |
| Fades, slides, panel transitions | CSS compositor or Web Animations API |
| Large lists/tables/trees | Virtualized DOM projection |
| Dense graphs, plots, timelines | wgpu/WebGPU |
| Native inspection and diagnostic controls | egui/eframe |

## Common failure modes

### State duplication

Bad:

```text
Python objects -> serialized copy -> Rust objects -> component copy -> DOM copy
```

Preferred:

```text
Rust kernel -> small semantic projection
            -> packed GPU buffers
Python      -> commands and bulk handles
```

### Per-primitive boundary calls

Do not issue one Python, JS, or GPU call per node, row, point, or edge. Batch commands and transfer contiguous buffers.

### Layout-driven animation

Prefer `transform` and `opacity`. Animating width, height, top, left, margin, or padding can repeatedly trigger style, layout, and paint.

### Permanent animation loops

Ambient motion must be finite by default and stop under any of these conditions:

- reduced-motion preference,
- application motion toggle,
- hidden tab/window,
- unchanged scene,
- battery-saving mode when exposed by the platform.

The egui example does not call `request_repaint` on a timer. A future wgpu surface must use an on-demand frame policy by default.

### Large DOM/SVG graphs

A domain object is not automatically a component. Graph nodes and edges should become packed GPU data once their count or update frequency exceeds a measured DOM budget.

## WASM considerations

- Minimize WASM/JS crossings.
- Keep browser APIs at the adapter edge.
- Split optional heavy surfaces from the initial shell.
- Serve compressed WASM; Dioxus pre-compression is enabled for release bundles.
- Measure cold load, compile, initialization, and first useful interaction separately.
- Do not turn on WASM SIMD or threads globally until Safari/WebKit and deployment headers are validated.

## Measurement plan

Use real workloads in all three browser engines:

1. 100,000-row virtualized table.
2. 100,000-node packed graph surface.
3. Navigation while CPU work runs in a worker.
4. Four-hour idle memory test.
5. Repeated mount/unmount and route transitions.
6. 60 Hz and 120 Hz frame-time distributions.
7. Background/foreground recovery on mobile Safari.
8. WebGPU device loss and software-fallback behavior.

Track p50, p95, and p99 frame time. Average FPS alone hides stalls.
