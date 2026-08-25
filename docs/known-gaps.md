# Known gaps

These omissions are deliberate and tested around, not lost agent-run context.

- Canvas backing stores are fitted at mount and through the existing drift
  check; there is no independent resize listener.
- Touch has no pinch-zoom gesture.
- Visibility dormancy uses the stage rectangle rather than an
  `IntersectionObserver`.
- `RunStatus` has no failure member.
- A stage narrower than `surface::MIN_SIDE` draws at the floor and squashes.
  Repairing that coherently requires the same change in both scene drivers and
  waits for evidence from a device that needs it.

The shared `hashchange` listener already provides back-button navigation. The
known gaps do not justify a second listener registry, a new state framework, or
a replacement canvas abstraction.
