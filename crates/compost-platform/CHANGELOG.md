# Changelog

## [v0.3.1] - 2026-12-29

- `clipboard::read_text` reads the clipboard on every platform, the web included, and `clipboard::may_have_text` says whether there may be something to paste.

[v0.3.1]: https://github.com/isycat/compost/releases/tag/compost-ui-platform-v0.3.1

## [v0.3.0] - 2026-12-25

- Built against compost-ui 0.3.

[v0.3.0]: https://github.com/isycat/compost/releases/tag/compost-ui-platform-v0.3.0

# Upstream release history

This is the historical changelog imported from upstream. See the [Compost changelog](../../CHANGELOG.md) for Compost releases.

## [v0.1.1] - 2026-11-24

- Register platform services with the Tessera 4 runtime.

[v0.1.1]: https://github.com/tessera-ui/tessera/compare/tessera-platform-v0.1.0...tessera-platform-v0.1.1

## [v0.1.0] - 2026-11-16

### Added

- First release. Platform services for Tessera applications: a `Clipboard`
  with native, Android, iOS, and web backends registered through
  `ClipboardPlugin`, and desktop window services for minimizing, maximizing,
  and closing windows from custom title bars.
