# Apple host code checked from Linux

Verdict of the Phase 0 experiment in ticket #8, run on the Linux machine on 19 November 2026 with no Apple tools.

**Question.** Does Rust code that calls AppKit and UIKit, and a renderer using Metal, pass the compiler's checks and
the linter for the macOS and iOS targets on Linux?

**Verdict.**

| Target | `cargo check` | `cargo clippy -D warnings` | `cargo build` of a program |
|---|---|---|---|
| `aarch64-apple-darwin` | yes | yes | no |
| `x86_64-apple-darwin` | yes | yes | no |
| `aarch64-apple-ios` | yes | yes | no |
| `aarch64-apple-ios-sim` | yes | yes | no |

What has to be left out of the check:

1. **Linking.** A program fails at the link step: Linux's `cc` does not know `-framework`. So the check runs
   `cargo check` or `cargo clippy`, never `cargo build`, `cargo test` or `cargo run`. Libraries alone do build,
   because building a library does not link it.
2. **Dependencies whose build script compiles C or C++.** `libsqlite3-sys` with its `bundled` feature fails on both
   platforms: for iOS `cc-rs` asks for `xcrun`, and for macOS it passes `-arch` to Linux's `cc`. Without `bundled`,
   rusqlite checks fine for both, because its build script then only names the system library. So a crate that
   compiles C for Apple is excluded from the Apple check. The planned crates do not need to be: nothing in the
   objc2, wgpu, vello or winit trees compiles C for these targets.

What the check cannot catch, even when it passes:

- **Names of Objective-C methods in classes we define.** A selector misspelled inside `define_class!`
  (`hasMarkdText` in place of `hasMarkedText`) passes both `check` and `clippy`. objc2 verifies these when the class
  is registered at run time, on the Mac.
- **Whether an API exists on the oldest system we support.** The bindings carry no availability checks.
- **Anything about running:** behaviour, Metal shader compilation, and code signing.

Wrong argument types, missing imports and missing protocol traits are caught. The experiment hit all three:
`addInteraction` wanted a `ProtocolObject<dyn UIInteraction>`, and `retain` needed `objc2::Message` in scope. The
linter's pedantic lints fired inside the `cfg(target_os = "macos")` and `cfg(target_os = "ios")` modules, so it
reads the Apple-only code and does not skip it.

## Commands a check can run

Run them from the workspace root. The toolchain pinned in `rust-toolchain.toml` needs the four Apple targets.
On 19 November 2026 it had none, though the default `stable` toolchain did, and every crate failed with
`can't find crate for std`. Adding them fixed it:

```sh
rustup target add --toolchain 1.99.0 aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim
```

Listing them under `targets` in `rust-toolchain.toml`, or in `tools/setup-linux.sh`, would make rustup install them
for everyone. Then run one command per target:

```sh
livetree task --heavy -- cargo clippy --workspace --all-targets --locked --target aarch64-apple-darwin -- -D warnings
livetree task --heavy -- cargo clippy --workspace --all-targets --locked --target x86_64-apple-darwin -- -D warnings
livetree task --heavy -- cargo clippy --workspace --all-targets --locked --target aarch64-apple-ios -- -D warnings
livetree task --heavy -- cargo clippy --workspace --all-targets --locked --target aarch64-apple-ios-sim -- -D warnings
```

If a crate in the workspace compiles C in its build script, add `--exclude <crate>` and list the exclusion in the
exceptions file. The likely case is `notebook-store-sqlite`, if it bundles SQLite. Apple's systems ship
SQLite, so on Apple targets it can link the system library instead, and stay in the check.

All four commands passed on the `phase-0` workspace as it stood on 19 November 2026, with every crate still empty. `clippy` runs every check `cargo check` does, so a separate `cargo check` adds nothing.

`--all-targets` type-checks tests and examples for the Apple target as well, which works because nothing is linked.

Cost, measured from an empty target folder with the dependencies already downloaded: 36 to 44 seconds of build
time for each target on the 12-core machine, and 1.8 GB of build output for all four. After that, a run with no
change takes under a second. `aarch64-apple-ios-sim` and `aarch64-apple-ios` share no build output, and neither do
the two macOS targets, so each target pays its own cold cost. A check that runs on every change could cover
`aarch64-apple-darwin` and `aarch64-apple-ios` and leave the other two to a slower run, because the code paths are
the same and only the target triple differs. That is a choice for ticket #5.

## What was checked

Throwaway code under `/var/tmp/notebook-rust/ticket-8/`, never committed. It was a workspace of six crates, built
with Rust 1.99.0:

- `apple-host`: an AppKit `NSView` subclass implementing `NSTextInputClient` with a `CAMetalLayer`, an
  `NSApplicationDelegate` that opens a window, a UIKit `UIView` subclass whose `layerClass` is `CAMetalLayer`,
  implementing `UIKeyInput` and carrying a `UITextInteraction`, a Metal device from `MTLCreateSystemDefaultDevice`,
  and a Core Text font lookup. It used `objc2` 0.6.5 and `objc2-foundation`, `objc2-app-kit`, `objc2-ui-kit`,
  `objc2-quartz-core`, `objc2-metal`, `objc2-core-foundation` and `objc2-core-text`, all 0.3.2 with their default
  features.
- `apple-renderer`: vello 0.12.0 on wgpu 30.0.2 with only the Metal backend, a surface made from a
  `CAMetalLayer` pointer, and one scene rendered to a texture.
- `desktop-on-mac`: a winit 0.30.13 window with input methods allowed and a wgpu surface, which is the shared
  desktop code that macOS starts on.
- `apple-app`: a program that calls the host, used to show where linking fails.
- `c-build-script` and `c-system-lib`: rusqlite 0.43.0 with and without `bundled`.

The workspace denied `clippy::all` and warned on `clippy::pedantic`, and `-D warnings` turned the warnings into
errors.

## Sources

- objc2's framework crates are generated from Apple's SDK headers and ship as plain Rust, so no SDK is needed to
  type-check against them: [objc2 repository](https://github.com/madsmtm/objc2), and the generated files under
  `objc2-ui-kit-0.3.2/src/generated/` in the cargo registry.
- `UIApplication::main` replaces the deprecated `UIApplicationMain`: `objc2-ui-kit-0.3.2/src/application.rs`.
- cc-rs looks for `xcrun` to find the SDK for Apple targets: the build error above, from `cc` as a dependency of
  `libsqlite3-sys` 0.40.0.
- `docs/research/rust-stack.md` predicted this result without testing it. This experiment confirms it.
