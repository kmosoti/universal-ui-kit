# Customization and motion

## Design tokens

`crates/theme/assets/base.css` is the shared skin. Start by changing variables under `:root`:

```css
:root {
  --surface-0: #070b14;
  --accent: #8be9fd;
  --radius-panel: 22px;
  --motion-fast: 160ms;
}
```

Keep semantic names. A token called `--surface-raised` survives a palette change; `--dark-blue-2` becomes sediment.

## Motion tiers

### Tier 1: compositor motion

Use CSS transitions/animations for panels, hover, fades, and node pulses. Prefer transform and opacity, and make ambient loops finite so the interface eventually returns to idle.

### Tier 2: timeline motion

Use the Web Animations API for interruptible or scroll-linked sequences that still operate on semantic DOM elements.

### Tier 3: scene motion

Use wgpu when the animation is the visualization itself: graphs, particles, spatial fields, waveforms, and large timelines.

Do not drive CSS-capable animation by updating a Dioxus signal every frame.

## Reduced motion

The sample honors both:

- the operating-system/browser `prefers-reduced-motion` preference,
- an application-level motion toggle stored in the Rust kernel.

A production preference should be persisted through a platform adapter rather than embedded in the kernel's storage implementation.

## Themes

Recommended path:

1. Keep CSS variables as the render-level source of truth for the Dioxus shell.
2. Define serializable theme intent in the protocol only when themes must cross Python/process boundaries.
3. Translate the same semantic tokens into egui visuals and GPU uniforms at adapter boundaries.
4. Avoid claiming pixel-identical rendering across browser engines and native egui. Preserve hierarchy, intent, and interaction semantics instead.
