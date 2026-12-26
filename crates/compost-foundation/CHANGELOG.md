# Changelog

## [v0.3.1] - 2026-12-26

- A press stays a click however far it moves within what it presses, as in Compose. It ends as it leaves that, or as something scrolls or drags with it. Before, 8 pixels ended it, and 5 for a finger. `TapGestureConfig::slop_px` has no limit unless set. A handler that scrolls with a finger tells so with `PointerChange::claim_scroll`, also where it is at its end.

[v0.3.1]: https://github.com/isycat/compost/releases/tag/compost-ui-foundation-v0.3.1

## [v0.3.0] - 2026-12-25

- Two corners of one side share the length of the shortest edge at most, so that a low shape with large corners is round and not pointed.
- Key and focus handling closer to Compose: key events by modifier, focus groups with exits, and focus on every press.
- Gestures for several touches and double taps, and semantics that several modifiers add to one node.

[v0.3.0]: https://github.com/isycat/compost/releases/tag/compost-ui-foundation-v0.3.0

# Upstream release history

This is the historical changelog imported from upstream. See the [Compost changelog](../../CHANGELOG.md) for Compost releases.

## [v0.1.1] - 2026-11-24

- Update interaction modifiers for Tessera 4 focus handling. Pointer activation preserves the focus of the control that handled the press.

[v0.1.1]: https://github.com/tessera-ui/tessera/compare/tessera-foundation-v0.1.0...tessera-foundation-v0.1.1

## [v0.1.0] - 2026-11-16

### Added

- First release. Provides design-system-independent building blocks for
  Tessera components: alignment and shape definitions, scroll physics, and
  layout, window inset, semantics, and visual modifiers.
- Complete generic interaction modifiers (`clickable`, `combined_clickable`,
  `toggleable`, `selectable`, and `draggable`) and `InteractionState`, including
  keyboard, focus, and accessibility behavior without design-system visuals.
- Asynchronous tap, long-press, drag, and scroll detectors in `pointer_gestures`,
  with shared movement thresholds, sampled events, and cancellation callbacks.
