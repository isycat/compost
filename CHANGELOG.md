# Changelog

## Unreleased

- **Breaking:** `CompostConfig::sample_count` is 4 unless set, so that clips and slanted shapes have smooth edges.
- **Breaking:** `FileDrag::files` holds `DraggedFile`s, which a browser gives without a path. `LayoutCoordinates` and `TextStyle` have new fields.
- **Breaking:** compute filters get the scene in the encoding of `GraphicsDevice::scene_blend_space`, so blurs average encoded color as Compose does. `AlphaMask` has a new `Kept` variant, and `viewport_end_offset` tells the offered room.
- Basic text fields whose caller holds the value, with undo, transformations that style what is typed, and styled spans.
- Scroll, list and grid states that tell what shows and can be scrolled, bringing nodes into view, and edge fades.
- Canvases draw past their node, take painters, outlined letters and slanted drawing, and keep text sharp at any place.
- Key and focus handling closer to Compose: key events by modifier, focus groups with exits, and focus on every press.
- File drops, backdrop blur, outer shadows, gradients with transparency, graphics layers, animated values, and gestures for several touches and double taps.
- Text wraps, truncates and falls back to other fonts where Compose does.
- Imported the native Rust UI framework and pinned source dependencies documented in [UPSTREAM.md](UPSTREAM.md).
- Established Compost package identities, the `#[compost]` macro, the `cargo compost` CLI and Material 3 as the default design system.
- Added local-source scaffolding through `cargo compost new --framework-path`.
- Documented initial capability and platform verification. Per-crate changelogs from the import record upstream releases.
