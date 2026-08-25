# Browser support

## Policy

Support the latest two stable releases of Chromium-family browsers, Firefox, and Safari/WebKit, but choose behavior through feature detection rather than user-agent strings.

The baseline shell requires:

- WebAssembly,
- ES modules as produced by the Dioxus toolchain,
- modern CSS custom properties,
- service workers for PWA/offline behavior.

WebGPU is an enhancement tier, not a requirement for navigation, settings, or ordinary data presentation.

## Capability tiers

### Tier A: WebGPU

- Dioxus DOM shell
- full wgpu surface
- high-density visualization
- monitor-matched interaction frames

### Tier B: WebGL or reduced GPU path

- same semantic shell
- reduced visual density/effects
- optional simplified canvas surface

### Tier C: DOM-only

- all essential workflows
- virtualized semantic collections
- no ambient GPU surface
- reduced or disabled motion

## Chromium

Treat Chromium as a useful performance reference, not the specification. Watch for oversized DOM trees, forced synchronous layout, too many compositor layers, excessive texture allocation, and unnecessary WASM/JS transitions.

## Firefox

Test WebGPU and WebGL independently. Canvas-heavy designs expose graphics-backend differences more sharply than DOM-centric shells. Keep essential controls and text outside the canvas.

## Safari and WebKit

Safari's current WebGPU implementation makes wgpu a credible target, but WebKit remains the browser engine most likely to expose differences in frame pacing, memory pressure, PWA lifecycle, and mobile background behavior. Validate on physical iPhone/iPad hardware before calling a PWA release complete.

## Required manual checks

- keyboard and screen-reader navigation,
- `prefers-reduced-motion`,
- page zoom and text scaling,
- install and update of the PWA,
- offline navigation and stale-cache recovery,
- hidden-tab suspension,
- WebGPU adapter/device loss,
- high-DPI canvas sizing,
- touch, trackpad, mouse, and pen input where relevant.

## Service-worker rule

Navigation plus executable CSS, JavaScript, workers, and WASM use network-first behavior with cached fallback. Non-critical same-origin assets use stale-while-revalidate. Do not cache opaque cross-origin responses or pin `index.html` indefinitely.
