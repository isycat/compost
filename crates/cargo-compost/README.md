# cargo-compost-ui

CLI tool for the Compost UI framework - streamline project scaffolding, development, and building.

## Installation

Requires Rust 1.98 or newer.

```bash
cargo install --locked cargo-compost-ui --version 0.1.0
```

## Usage

### Create a new project

Create an application using the published framework crates.

```bash
cargo compost-ui new my-app --template basic
cd my-app
cargo check
```

Pass `--framework-path <checkout>` to use local framework sources.

App and plugin scaffolds include an `AGENTS.md` explaining how to install the
optional `compost-good-taste` skill.

### Install the agent skill

Run this command in a project when you want Compost application guidance:

```bash
cargo compost-ui skill
```

An interactive selector chooses the scope (Local by default).

- Local: `<project>/.agents/skills/compost-good-taste/` (current directory by default).
- Global: `~/.agents/skills/compost-good-taste/`, using your operating-system home directory.

For scripts or non-interactive terminals, explicitly select one scope:

```bash
cargo compost-ui skill --local
cargo compost-ui skill --local --path my-app
cargo compost-ui skill --global
```

`--local`/`--global` skip the selector and need no TTY; `--path` applies only to
local installs.

Existing files are kept; `--force` replaces modified bundled skill files. Invoke the installed skill as `$compost-good-taste` in an
agent that supports its installation location, or read its `SKILL.md` directly.

### Start development server

```bash
cargo compost-ui dev
```
`cargo compost-ui dev` rebuilds and restarts the app when sources, manifests, app config, or resources change. Pass `--verbose` to see the underlying `cargo` commands.

Record profiler output or show the visual update overlay; both flags also work
with `build` and `android dev` (Android takes a sandbox path such as
`files/compost-profiler.jsonl`):

```bash
cargo compost-ui dev -p example --profiling-output profiles/dev.jsonl
cargo compost-ui dev -p example --debug-dirty-overlay
```

Run `cargo compost-ui dev -p example --top` for the live profiler. Component timings
show average self time per recorded frame, excluding nested work. Draw is the
renderer stage's wall time; the chart adds it to component self time. Press `s`
to sort by total or phase, `Enter` to inspect instance call sites, and `Esc` to go back.
`Tab` switches to CPU encoding costs by render command type; `c` copies the
selected full Rust path.
Use a runtime and CLI that both support profiler trace version 2.

### Build for release

```bash
cargo compost-ui build --release
```

Cross-compile for a specific target:

```bash
cargo compost-ui build --release --target x86_64-pc-windows-msvc
```

### Package a desktop application

```sh
cargo install cargo-packager --locked
cargo compost-ui package -p my-app --release
```

Choose formats with `--formats nsis,wix` (Windows), `app,dmg` (macOS), or
`deb,appimage,pacman` (Linux). Use `--bin` for packages with multiple executables.
Packages are written to `target/packages/<package>`. Use
`[package.metadata.packager]` in `Cargo.toml` for
[signing, installer settings, and additional resources](https://docs.crabnebula.dev/packager/configuration/);
the application name, identifier, version, and icon come from `compost.toml`
and Cargo.

### Configuration

Each package may have a `compost.toml` next to its `Cargo.toml`:

```toml
[app]                       # read only from the package being built
name = "My App"             # default: the Cargo package name
identifier = "com.example.myapp"
icon = "icon.svg"

[assets]                    # enables assets for this package
dir = "assets"              # default: "assets"
embed = ["fonts/*.ttf"]     # always embedded in the binary
keep = ["licenses/**"]      # delivered even without a reference in the binary

[i18n]
dir = "locales"             # default: "locales"
fallback = "en"

[plugin.android]            # plugin packages only
module = "my_plugin"        # Gradle library in the package's android directory
```

Unknown keys are errors. `identifier` is a reverse-domain name with ASCII
alphanumeric segments starting with letters. Patterns are globs relative to the
asset directory; `*` does not cross directories, `**` does. Without `icon`, the Compost logo is used. Icons must be
square: SVG is recommended (convert text to paths and embed external
resources); PNG should be at least 1024 × 1024 pixels. Compost generates every
platform icon format from it, and `res::application()` applies the name, icon,
and identifier to the desktop window.

Versions come from Cargo. Android `versionCode` is
`major * 1_000_000 + minor * 1_000 + patch + 1`.

Platform settings such as permissions, SDK versions, entitlements, and signing
are written in each platform's own files: the generated Gradle and Xcode
projects, or `[package.metadata.packager]` for desktop packages.

### Fix diagnostics

```bash
cargo compost-ui fix -p my-app
```

Applies machine-applicable Compost suggestions, runs `cargo fix`, and checks the
result. Review uncertain suggestions manually. Cargo fix options such as
`--allow-dirty`, `--allow-staged`, and `--allow-no-vcs` are supported.

### Analyze profiler output

The analyzer streams records up to 64 MiB each, including the line ending, and accepts up to 256 nested JSON containers. The headless supervisor applies the same limits to worker responses. An oversized line ends that input stream.


```bash
cargo compost-ui profiling analyze profiles/dev.jsonl --top 30
```

Optional CSV export:

```bash
cargo compost-ui profiling analyze profiles/dev.jsonl --csv profiles/components.csv
```

Android pull + analyze in one step (the application ID defaults to
`[app] identifier`; pass `--app-id` to override it):

```bash
cargo compost-ui profiling analyze-android \
  --device 8cd1353b \
  --remote-path files/compost-profiler.jsonl \
  --pull-to profiles/android.jsonl
```

### Headless profiling

```bash
cargo compost-ui headless -p example --profiling-output target/headless-profile.jsonl
```

The JSONL session renders frames, takes snapshots, resizes the viewport, and
injects input without a window. Profiles report CPU time for build, layout,
render preparation, encoding, and submission. `COMPOST_GPU_TIMING=1` adds GPU
timestamps and waits for readback after each frame.
`COMPOST_HEADLESS_SCALE_FACTOR` sets the scale factor (default 1).

### Build for iOS and macOS with Xcode

On macOS with Xcode and [XcodeGen](https://github.com/yonaskolb/XcodeGen)
(`brew install xcodegen`):

```sh
# Generate the Xcode project in gen/apple (once)
cargo compost-ui apple init -p my-app

# Build a simulator app, or a device IPA
cargo compost-ui ios build -p my-app
cargo compost-ui ios build -p my-app --release --device
```

`gen/apple` belongs to your project: commit it and open the `.xcodeproj` in
Xcode. It contains an iOS and a macOS target. Set the signing team,
capabilities, and entitlements in Xcode, and add usage descriptions and other
keys to `iOS/Info.plist` or `macOS/Info.plist`. Device IPAs use
`ExportOptions.plist`. Both targets run `cargo compost-ui apple rust-build` as a
build phase, so building in Xcode also builds the Rust executable and its
assets.

cargo-compost-ui rewrites `compost.xcconfig` (bundle identifier, display name,
version) and `Compost.xcassets` (app icon) on every Apple command; both are
excluded by the generated `.gitignore` and referenced by the project. Run any
Apple command once after a fresh clone. `cargo compost-ui apple init --force`
regenerates the editable files, replacing local changes.

Distribute macOS apps outside the App Store with `cargo compost-ui package`
(`--formats app,dmg`). For the Mac App Store, archive the macOS target in
Xcode (Product → Archive).

### Build for Android

Install the Android SDK and NDK, a JDK supported by Gradle 8.14 (17 or 21), and
make `adb` available in your PATH.

```bash
# Generate the Gradle project in gen/android (once)
cargo compost-ui android init

# Build an APK or AAB
cargo compost-ui android build --release --format apk

# Install and run on a device, redeploying when sources change
cargo compost-ui android dev --device 8cd1353b
```

`gen/android` belongs to your project: commit it and edit it like any Android
project. Declare permissions in `app/src/main/AndroidManifest.xml`, and set
`minSdk`, Gradle plugins, and dependencies in `app/build.gradle.kts`.
cargo-compost-ui does not modify these files after `init`.

On every Android command, cargo-compost-ui rewrites the files it maintains, which
the generated `.gitignore` excludes:

| File | Contents | Referenced from |
| --- | --- | --- |
| `compost.properties` | Application ID, version, library name, Rust project path | `app/build.gradle.kts` |
| `compost.settings.gradle` | Plugin modules from Cargo dependencies | `settings.gradle` |
| `compost.build.gradle.kts` | Plugin module dependencies | `app/build.gradle.kts` |
| `buildSrc/`, `compost-plugins/` | Rust build integration and plugin sources | Gradle |
| `app/src/main/compost-res/` | Application name and icons | `AndroidManifest.xml` |
| `app/src/main/assets/compost/` | Platform assets | APK assets |

A fresh clone needs one cargo-compost-ui Android command before Android Studio
can sync. `cargo compost-ui android init --force` regenerates the editable files,
replacing local changes, for example after a template update.

## License

Licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE) at your option.
