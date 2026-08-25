# ADR 0001: Specialized rendering boundaries

- Status: Accepted
- Date: 2026-08-22

## Context

The product must span semantic web/PWA UI, desktop UI, native engineering tools, and dense visualizations. A single rendering abstraction would reduce visible duplication but force incompatible workloads into one cost model.

## Decision

- Dioxus/DOM/CSS handles semantic web and WebView UI.
- egui/eframe handles native engineering tools.
- wgpu handles dense graphics.
- The kernel and protocol are shared; render trees are not treated as universal domain objects.

## Consequences

Positive:

- Browser accessibility and layout remain native.
- Dense scenes can use packed GPU buffers.
- Engineering tools remain quick to build.
- Renderer churn cannot infect the kernel.

Costs:

- Some visual components will have two adapters.
- Pixel identity across surfaces is not guaranteed.
- Interaction contracts require deliberate testing.

The duplication is accepted because shared behavior is more valuable than shared pixels.
