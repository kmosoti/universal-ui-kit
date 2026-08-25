//! The asset library, rendered from `crates/theme/assets/tokens.json`.
//!
//! Nothing here hardcodes a colour or a duration. Every swatch, every
//! specimen, every number on the page is read out of the token document at
//! render time, so the library cannot drift from the tokens: if a token
//! changes, the page changes, and if a token is deleted the page loses a row.
//!
//! Both pages are DOM-only. There is no canvas and no animation loop, so an
//! idle library page costs exactly one composited CSS animation per visible
//! specimen and no Rust work at all.

pub mod color;
pub mod motion;
/// The DOM primitives the composites are assembled from.
pub mod parts;
/// The scene vocabulary, drawn by the observatory's own painter.
pub mod parts_canvas;
/// The typed shape of one inventory entry, shared by every parts inventory.
pub mod spec;

/// Styles for the two library pages. Every value is a `var(--token)`
/// reference into `base.css`; there is not a hex literal in this string.
pub const LIBRARY_CSS: &str = r#"
.lib { display: grid; gap: var(--space-4); align-content: start; }
.lib-head { display: grid; gap: var(--space-2); }
.lib-split { display: grid; grid-template-columns: minmax(0, 1fr) minmax(280px, 358px); gap: var(--space-4); align-items: start; }
.lib-families { display: grid; gap: var(--space-3); }
.family { display: grid; gap: var(--space-2); padding: var(--space-3); border: 1px solid var(--line); border-radius: var(--radius-panel); background: linear-gradient(145deg, var(--surface-1), var(--surface-0)); }
.fhead { display: flex; align-items: baseline; gap: var(--space-2); flex-wrap: wrap; }
.fname { font-weight: 600; letter-spacing: -0.01em; }
.frole { font-family: var(--mono); font-size: 0.65rem; color: var(--muted); letter-spacing: 0.05em; }
.chips { display: flex; gap: var(--space-2); flex-wrap: wrap; }
.chip { flex: 1 1 8rem; min-width: 8rem; display: grid; grid-template-rows: 2.6rem auto; padding: 0; overflow: hidden; text-align: left; cursor: pointer; border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface-2); transition: transform var(--motion-fast) cubic-bezier(0.22, 1, 0.36, 1), border-color var(--motion-fast) ease; }
.chip:hover { transform: translateY(-3px); border-color: var(--accent); }
.chip[aria-pressed="true"] { border-color: var(--accent); transform: translateY(-3px); }
.chip:focus-visible { box-shadow: 0 0 0 3px var(--accent); outline: none; }
.chip .fill { display: block; }
.chip .cap { display: grid; gap: 1px; padding: var(--space-1) 0.5rem; }
.chip .cn, .chip .cv { font-family: var(--mono); font-size: 0.6rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.chip .cv { color: var(--muted); }
.detail { display: grid; gap: var(--space-3); align-content: start; padding: var(--space-4); border: 1px solid var(--line); border-radius: var(--radius-panel); background: linear-gradient(145deg, var(--surface-1), var(--surface-0)); box-shadow: var(--shadow); position: sticky; top: var(--space-3); }
.preview { position: relative; height: 6rem; overflow: hidden; border: 1px solid var(--line); border-radius: var(--radius-control); }
.preview .swatch { position: absolute; inset: 0; transition: background-color var(--motion-normal) cubic-bezier(0.22, 1, 0.36, 1); }
.preview .onlight, .preview .ondark { position: absolute; bottom: 0.5rem; padding: 3px 7px; border-radius: 6px; font-family: var(--mono); font-size: 0.62rem; }
.preview .onlight { left: 0.5rem; background: var(--text); color: var(--surface-0); }
.preview .ondark { right: 0.5rem; background: var(--surface-0); color: var(--text); }
.dtitle { margin: 0; font-family: var(--mono); font-size: 0.9rem; word-break: break-all; }
.dval { margin: 0; font-family: var(--mono); font-size: 0.7rem; color: var(--accent-2); word-break: break-all; }
.sect { display: grid; gap: var(--space-1); }
.slabel { font-family: var(--mono); font-size: 0.6rem; letter-spacing: 0.11em; text-transform: uppercase; color: var(--muted); }
.stext { margin: 0; font-size: 0.82rem; line-height: 1.62; }
.uses { margin: 0; padding-left: 1rem; display: grid; gap: 4px; }
.uses li { font-size: 0.78rem; line-height: 1.5; color: var(--muted); }
.uses li::marker { color: var(--positive); }
.uses.avoid li::marker { color: var(--invariant); }
.metrics { display: flex; flex-wrap: wrap; gap: var(--space-1); }
.metric-chip { font-family: var(--mono); font-size: 0.62rem; padding: 4px 8px; border-radius: 7px; border: 1px solid var(--line); color: var(--muted); }
.metric-chip.pass { color: var(--positive); border-color: var(--positive); }
.metric-chip.fail { color: var(--claim); border-color: var(--claim); }
.mgrid { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: var(--space-2); }
.spec { display: grid; gap: var(--space-2); padding: var(--space-3); border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface-2); cursor: pointer; text-align: left; transition: border-color var(--motion-fast) ease, transform var(--motion-fast) ease; }
.spec:hover { transform: translateY(-2px); border-color: var(--accent); }
.spec[aria-pressed="true"] { border-color: var(--accent); }
.spec:focus-visible { box-shadow: 0 0 0 3px var(--accent); outline: none; }
.stage { position: relative; height: 3.4rem; overflow: hidden; border-radius: 10px; background: var(--surface-0); }
.mname { font-family: var(--mono); font-size: 0.66rem; }
.mspec { font-family: var(--mono); font-size: 0.6rem; color: var(--muted); }
.mover { position: absolute; left: 12%; top: 50%; width: 14px; height: 14px; margin-top: -7px; border-radius: 50%; background: var(--accent); will-change: transform, opacity; }
.mover.bar { left: 10%; right: 10%; width: auto; height: 6px; margin-top: -3px; border-radius: var(--radius-chip); transform-origin: left center; background: linear-gradient(90deg, var(--accent), var(--accent-2)); }
@keyframes lib-travel { from { transform: translateX(0); opacity: 0.35; } to { transform: translateX(320%); opacity: 1; } }
@keyframes lib-breathe { 0%, 100% { transform: scale(0.82); opacity: 0.62; } 50% { transform: scale(1.16); opacity: 1; } }
@keyframes lib-fill { from { transform: scaleX(0.02); } to { transform: scaleX(1); } }
@keyframes lib-shake { 0%, 100% { transform: translateX(0); } 20% { transform: translateX(-9px); } 45% { transform: translateX(7px); } 70% { transform: translateX(-4px); } }
@keyframes lib-rise { from { transform: translateY(14px); opacity: 0; } to { transform: translateY(-14px); opacity: 1; } }
.parts { display: grid; grid-template-columns: repeat(auto-fill, minmax(288px, 1fr)); gap: var(--space-3); }
.part { display: grid; gap: var(--space-2); align-content: start; padding: var(--space-3); border: 1px solid var(--line); border-radius: var(--radius-panel); background: linear-gradient(145deg, var(--surface-1), var(--surface-0)); }
.pstage { display: grid; justify-items: start; align-content: center; gap: var(--space-2); min-height: 8rem; padding: var(--space-3); border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface-0); }
.pcanvas { display: block; width: 100%; height: 8rem; border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface-0); }
.phead { display: flex; align-items: baseline; gap: var(--space-2); }
.pname { font-family: var(--mono); font-size: 0.72rem; color: var(--accent); }
.prole { margin: 0; font-size: 0.8rem; line-height: 1.55; color: var(--muted); }
.plines { display: grid; gap: var(--space-2); }
.plines .metric-chip { text-decoration: none; }
.lib-rule { height: 1px; border: 0; margin: var(--space-2) 0; background: var(--line); }
.replay { justify-self: start; }
@media (max-width: 900px) { .lib-split { grid-template-columns: 1fr; } .detail { position: static; } }
"#;
