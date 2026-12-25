# Changelog

## [v0.3.0] - 2026-12-25

- Built against compost-ui 0.3.

[v0.3.0]: https://github.com/isycat/compost/releases/tag/compost-ui-i18n-v0.3.0

# Upstream release history

This is the historical changelog imported from upstream. See the [Compost changelog](../../CHANGELOG.md) for Compost releases.

## [v0.1.1] - 2026-11-24

- Build localization catalogs against Tessera 4.

[v0.1.1]: https://github.com/tessera-ui/tessera/compare/tessera-i18n-v0.1.0...tessera-i18n-v0.1.1

## [v0.1.0] - 2026-11-16

### Added

- First release. Reactive Fluent localization for Tessera applications:
  `tessera-build` embeds catalogs configured in `tessera.toml`, the generated
  `res::i18n()` package registers the language at the entry, and messages
  resolved through `res::I18N` update when the language changes.
