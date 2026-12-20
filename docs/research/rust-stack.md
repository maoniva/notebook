# Rust rewrite: stack research (18 November 2026)

Versions come from the crates.io API on 18 Nov 2026 unless marked otherwise. "Unverified" means I found no primary source. The iOS spike (`spikes/rust-ios`) already uses the newest releases: parley 0.13.0 (6 Nov), vello 0.12.0 (11 Nov), wgpu 30.0.2, objc2 0.6.5. It has already settled the hardest iOS questions. UIKit's `UITextInput` and `UITextInteraction` over a Rust-drawn `CAMetalLayer` behave the same as `UITextView` for typing, autocorrect, CJK input, selection, handles, the loupe and VoiceOver rotor moves. Warm cold open is about 406 ms on the simulator, about 223 ms of which happens before `main`. The first launch after an install pays 1.2 to 1.5 s of Metal shader compilation. The plan below builds on that model instead of replacing it.

## 1. Windowing and shell per platform

**winit status.** The stable release is 0.30.13 (2 Mar 2026). 0.31 is still in beta: beta.4 came out on 24 Oct 2026 ([releases](https://github.com/rust-windowing/winit/releases)). 0.31 adds `request_ime_update`, `ImeHints`, more `ImePurpose` values, `Ime::DeleteSurrounding` and a surrounding-text API (`ImeSurroundingTextError`).

| Platform | winit IME status |
|---|---|
| Wayland | text-input-v3, with fixes landing (for example, text input was destroyed whenever seat capabilities changed) |
| X11 | Uses XIM. An IBus/libpinyin commit can still be lost ([#4839](https://github.com/rust-windowing/winit/issues/4839), open) |
| macOS | Basic `NSTextInputClient` support. Fixes are still landing for Character Viewer, Kotoeri and input-source changes (#4807, #4808, #4844 open) |
| Windows | IMM32 only. TSF support is an open PR ([#4843](https://github.com/rust-windowing/winit/pull/4843)) |
| iOS | No `UITextInput`. Multi-stage IMEs drop keypresses. The fix is an open PR ([#4595](https://github.com/rust-windowing/winit/pull/4595)) |
| Android | IME events are only in open PRs ([#4451](https://github.com/rust-windowing/winit/pull/4451), #4736, #4837). The #4451 author calls basic input "pretty janky" |

On every platform, winit's model is preedit and commit plus, in 0.31, deletion of surrounding text. It has no queryable document model. The platform cannot ask for text in a range, a rect for a range, or the position nearest a point. That missing model is what powers iOS autocorrect, selection handles, the macOS press-and-hold accent picker, dictation, Writing Tools and Android's `InputConnection`.

**Other frameworks:**

| Framework | Text input and platform status, late 2026 |
|---|---|
| **GPUI (Zed)** | Upstream now has `gpui_linux` (Wayland text-input-v3 plus XIM), `gpui_macos`, `gpui_windows`, `gpui_web` (a hidden-`<textarea>` "IME mirror", WebGPU or WebGL) and an *experimental* `gpui_ios` (merged 14 Oct 2026, [PR #63068](https://github.com/zed-industries/zed/pull/63068)). `gpui_ios` has a real `UITextInput` bridge, but no `UITextInteraction` (no native handles or loupe), no edit menus, and Return is not delivered yet. There is no Android backend upstream; the community `gpui-mobile` 0.1 is early. GPUI owns text layout: Core Text on Apple, cosmic-text in `gpui_wgpu`. |
| **Xilem/Masonry** | Masonry routes IME through `ui-events` ([Linebender Q1 2026](https://linebender.org/blog/tmil-25/)). It has Android examples and `xilem_web` (a DOM backend), and nothing on iOS. The last release is 0.4.0 (Oct 2025). Main pins parley 0.8, wgpu 28 and accesskit 0.24 ([Cargo.toml](https://github.com/linebender/xilem/blob/main/Cargo.toml)), five parley releases behind. |
| **Makepad** | Its own platform layer covers iOS, Android, web and desktop. Mobile IME was reworked in May 2026 ([#1085](https://github.com/makepad/makepad/pull/1085)). It has its own text stack and renderer, and the IME model is still the soft-keyboard kind, not a full `UITextInput` document. Unverified whether autocorrect and handles are native. |
| **Slint 1.19** | Uses parley and fontique since 1.14 ([blog](https://slint.dev/blog/slint-1.14-released)). It has iOS and Android, and a mobile IME controller merged in Oct 2026 (#10557), but still reshows the keyboard between inputs (#14968). It is a declarative widget toolkit, not a canvas for a custom editor. |
| **Dioxus Native/Blitz** | 0.3.0-beta.4. Text inputs are still being fixed (DeleteSurrounding #1590, soft-keyboard reshow #1633). It renders HTML/CSS, so it is the wrong level for this editor. |
| **egui 0.37, Iced 0.14, Floem 0.2** | Desktop-first, with winit-level IME. Floem has no release since Nov 2024. All three are dead ends for native-quality mobile text input. |
| **`ui-events` 0.3 / `anymore` 1.0 / `understory_*` 0.1** | Headless pieces, not shells. `ui-events` has W3C-style pointer and keyboard types plus `ui-events-winit`. `understory_virtual_list`, `_anchor`, `_overlay` and `_timing` (May to Aug 2026) cover virtualization and anchored popover geometry. All are reusable whatever shell you choose. |

**Recommendation: a hybrid, but split by text input, not by mobile versus desktop.** Define one Rust `TextInputClient` contract: text in a range, marked range, selection, rect for a range, closest position, replace, and tokenizer queries. The spike's FFI already does most of this. Implement it once in the core. Then write a thin host per platform that speaks the native protocol:

- **iOS:** UIKit `UITextInput` plus `UITextInteraction`. This is proven.
- **macOS:** An AppKit `NSView` implementing `NSTextInputClient`.
- **Android:** A Kotlin `View` with a custom `InputConnection`. GameActivity's GameTextInput owns its own buffer and cannot be swapped out ([Android docs](https://developer.android.com/games/agdk/add-support-for-text-input)).
- **Linux and Windows:** winit 0.31 for windows, event loop and IME. Move to 0.31 when it is final; pin a beta behind your own trait until then.

Write the macOS and iOS hosts in Rust with objc2, as `gpui_ios` and winit do, rather than in Swift. You can then `cargo check` and `clippy` them on Linux with `--target aarch64-apple-ios` or `aarch64-apple-darwin`. Keep Swift only for SwiftUI-only APIs. This is my opinion, not a measured result. On Linux, keep a GTK4 host (`GtkIMContext`, with full surrounding text) as a fallback in case winit's XIM path stays lossy.

**Which can serve as the base for an editor that owns its layout:** your own shell over winit plus native hosts (recommended), or Masonry once it catches up with parley. GPUI works only if you accept its text system.

**Dead ends for mobile text input:** winit alone on iOS and Android (today), egui, Iced, Floem and Blitz.

## 2. Rendering

**Options:**

- **vello 0.12** (compute). It is proven in the spike. Warm cost is device 4 ms plus renderer 7 ms; a fresh install pays 0.6 s for the renderer and 0.9 s for the device on the simulator. It needs compute shaders, so it has no WebGL2 path. On the simulator it also needs a wgpu-hal patch. `RendererOptions` has `antialiasing_support` (compile only the AA modes you use), `num_init_threads` and a `pipeline_cache` field ([docs](https://docs.rs/vello/0.12.0/vello/struct.RendererOptions.html)). wgpu's `PipelineCache` only works on Vulkan ([wgpu docs](https://wgpu.rs/doc/wgpu/struct.PipelineCache.html)). Metal and Mesa keep their own driver caches: that is why warm iOS launches pay 7 ms.
- **vello_gpu 0.4** (renamed from vello_hybrid in Oct 2026). CPU preprocessing feeds a simple GPU raster pipeline. It has a WebGL2 backend that can start shader compilation from JavaScript before the wasm module loads (`begin_with_precompiled`), `with_pipeline_cache`, and renderer probing ([sparse-strips v0.4.0](https://github.com/linebender/vello/releases/tag/sparse-strips-v0.4.0)). Linebender still calls it beta quality without feature parity.
- **vello_cpu 0.4.** It is "broadly usable" with competitive performance, multithreaded and uses SIMD. It has Gaussian blur filters, while classic vello has only blurred rounded rects. It is deterministic, which makes it the right engine for golden tests and for the no-GPU case (Xvfb, VMs).
- **tiny-skia 0.12.** A CPU-only, smaller, older imaging model; no reason to use it over vello_cpu.
- **skia-safe 0.157.** The mature fallback. It adds C++ builds and several MB of binary.

**WebGPU in browsers** ([web.dev](https://web.dev/blog/webgpu-supported-major-browsers), [implementation status](https://github.com/gpuweb/gpuweb/wiki/implementation-status)):

- Chrome has it on desktop and Android, but the Linux rollout depends on the GPU (unverified for Nov 2026).
- Safari 26 has it on macOS and iOS.
- Firefox has it on Windows since 141 and on Apple Silicon macOS since 145 or 147 (sources disagree). On Linux it is not on by default (unverified).

Headless Chromium under Playwright on Linux has no dependable WebGPU, so wasm tests should use the WebGL2 or CPU paths.

**What cold-start-sensitive apps do:**

- Precompile shaders at build time (GPUI compiles Metal libraries).
- Ship a shader or pipeline cache.
- Compile asynchronously while presenting something cheap first.

**Recommendation:**

1. Hide the renderer behind your own small paint trait. `imaging` 0.0.x (Masonry) and `anyrender` 0.15 exist, but are too young to depend on.
2. Keep vello classic on Apple first, where it is proven.
3. Benchmark vello_gpu on Linux (Vulkan and GL), Android and web. It is the likely long-term default for cold start and WebGL2.
4. Use vello_cpu for golden tests, the GPU-less fallback, and optionally the *first frame*: render the first viewport on the CPU into the surface while the GPU pipelines compile on a thread. This is unverified as a measured win; measure it on a fresh install.

## 3. Text

**parley 0.13** (6 Nov 2026) adds `Layout::primary_caret` and inline objects as U+FFFC. That helps with annotations and images. 0.12 split out `parley_engine` (analysis and shaping without parley's line breaking) and added CSS-like vertical alignment ([CHANGELOG](https://github.com/linebender/parley/blob/main/CHANGELOG.md)). On editing:

- `PlainEditor` and `PlainEditorDriver` cover navigation, selection, preedit, IME cursor area, shift-click, triple-click paragraph selection, base direction, and the editor features Android IME needs.
- `PlainEditor` is single-buffer, plain-text and single-paragraph-oriented. Keep the spike's own `Document`/`Flow` model and use parley's `Cursor`/`Selection` for geometry, as the spike already does.
- The built-in AccessKit integration was removed in 0.12. It now lives in the `editor` example, to copy.

parley handles bidi, has an optional `complex-scripts` feature (CJK and Thai dictionary breaks), and accepts dictionaries at runtime (`set_dictionary_provider`). The spike's Thai mismatch should go away with `complex-scripts`; this is unverified.

**icu_segmenter 2.3** (ICU4X, added 20 Dec 2026) finds grapheme clusters in plain text with no layout. `parley_engine` 0.13 already builds it for the same job, so it adds nothing to the build and agrees with parley; `unicode-segmentation` would be a second set of Unicode tables.

**fontique** uses fontconfig on Linux (dlopen is optional since 0.7) and Core Text enumeration on macOS. Its Android backend status is unverified. On wasm there is no system enumeration, so bundle fonts. Keep the spike's pattern on every OS: no system scan at startup; ask the OS cascade for the fallback file per uncovered run (Core Text on Apple, fontconfig `FcFontSort` on Linux, `AFontMatcher` on Android) and register it lazily.

**cosmic-text 0.19** (Apr 2026) is the alternative. It has a mature editor, but shaping is via rustybuzz and its layout model is coarser. It is the fallback, not the choice.

**Emoji.** glifo (vello's glyph layer) renders COLR, with fixes in 0.5, and sbix, with placement fixes in 0.11 and 0.12 ([glifo v0.5.0](https://github.com/linebender/vello/releases/tag/glifo-v0.5.0)). CBDT (Noto Color Emoji on Linux and Android) is unverified. Apple Color Emoji's `emjc` compression is still not decodable, so keep the spike's Core Text sprite path on Apple.

**Spell checking.** On Linux, use [spellbook](https://github.com/helix-editor/spellbook) 0.4.2, a pure-Rust Nuspell port that reads Hunspell dictionaries. It describes itself as alpha but passes almost all of Nuspell's tests, and it also works on wasm and Android with bundled dictionaries. Enchant bindings have not been updated since 2021. On Apple, use `NSSpellChecker`/`UITextChecker`, as the spike does. On Android, use `SpellCheckerSession`. Put all of them behind one `SpellPort`.

## 4. UI framework crate

| | Mobile | wasm | AccessKit | Startup/size | Maturity | Custom editor plus native IME |
|---|---|---|---|---|---|---|
| Own kit on vello+parley | Yes (spike) | Yes | You wire it | Smallest | You own it | Native, by design |
| Masonry/Xilem | Android only | `xilem_web` is DOM | Built in | Moderate | Pins old parley/wgpu, no 2026 release | IME through ui-events, but no document model for UIKit |
| GPUI | iOS experimental, no Android | Yes (`gpui_web`) | No AccessKit (unverified) | Heavy | Ships Zed on desktop | Must use GPUI's text system, not parley/vello |
| Makepad | Yes | Yes | Unverified | Light | 1.0 (May 2025) | Own text stack; not `UITextInput`-grade |
| Slint | Yes | Yes | Yes | Light | 1.19, commercial | Fixed TextInput widget |

**Recommendation: build a small retained kit on vello and parley.** Put it in its own workspace crate (`nb-ui`) with no app types. Borrow the reusable headless pieces:

- `ui-events` for events
- `understory_virtual_list` and `_anchor` for the infinite scroll and popover placement
- `accesskit` for the tree
- `kittest` 0.5 for AccessKit-driven tests

Use Masonry's widget and pass design as reference code. Keep the widget set to what the app needs: button, segmented picker, list row, menu, popover, sheet and sidebar. Do *glass and blur* with native compositor views on Apple (`UIVisualEffectView`/`NSVisualEffectView`) layered with the Metal layer, which the spike's two-layer pill already proves. Elsewhere, use a custom wgpu blur pass.

**Fallback:** Masonry, once main catches up to parley 0.13 and wgpu 30, embedding the editor as a widget. Second fallback: GPUI on desktop and iOS only, if you give up Android and parley.

## 5. Accessibility

AccessKit 0.25.2 (Oct 2026) has released adapters for:

- Windows (UIA, `accesskit_windows` 0.35)
- macOS (0.27)
- Unix (AT-SPI over zbus, 0.24)
- Android (0.9)
- iOS (`accesskit_ios` 0.2.2, new in May 2026, NLnet-funded)

A web adapter is only "planned" ([README](https://github.com/AccessKit/accesskit)). The README says the adapters support single-line and multi-line text inputs but not rich text. The iOS adapter's node code implements the `UIAccessibility` element protocol (label, value, traits, frame, activate, scroll). I saw no `UITextInput` or `UIAccessibilityReadingContent` in it ([source](https://github.com/AccessKit/accesskit/tree/main/adapters/ios)).

**How the editor exposes its text:**

- **Desktop and Android:** Expose the editor as an AccessKit multiline text input whose text-run children cover the visible paragraphs, plus or minus a margin. Character positions come from parley; the code to copy is parley's `editor` example. Sync it on idle, never on each keystroke.
- **iOS:** Keep the spike's hand-written path (`UITextInput` with a windowed `accessibilityValue`, plus `UIAccessibilityReadingContent`). Use AccessKit for the rest of the UI.
- **Web:** Expose a hidden DOM mirror: the same `<textarea>` the IME uses, plus ARIA for widgets.

## 6. Storage and threading

- **Native:** rusqlite 0.43 (15 Nov) with `bundled` on desktop, iOS and Android. The bundled build enables FTS5.
- **wasm:** rusqlite 0.43 now builds on `wasm32-unknown-unknown` on its own, through an optional `sqlite-wasm-rs` 0.6.3 dependency ([deps](https://crates.io/crates/rusqlite/0.43.0/dependencies)). sqlite-wasm-rs compiles with FTS5 and `SQLITE_THREADSAFE=0`. For persistence, `sqlite-wasm-vfs` 0.3 provides `sahpool` (OPFS) ([README](https://github.com/Spxg/sqlite-wasm-rs)). OPFS sync access handles exist only in dedicated Workers, so on the web the database lives in a worker.
- **Storage port:** Make it a *message* interface: commands in, results and events out, with no `async` in the trait. Native backs it with a database thread and a channel, with an optional synchronous fast path for the first note's read at launch. Web backs it with `postMessage` to the worker. The editor already treats saves as fire-and-forget, so nothing on the UI path waits.
- **Threading:** One UI thread owns layout and rendering. A database thread owns the connection. A sync thread runs later. Use std threads and channels; no tokio. The runtime's start cost is small (unverified), but tokio does not work on wasm, adds binary size, and nothing needs it if Convex goes through its base client (section 7).

## 7. Sync through Convex

The official `convex` crate is at 0.10.4 (Apr 2026, [docs](https://docs.rs/convex/0.10.4/convex/)). It covers queries, subscriptions, mutations and actions, with auth through an `AuthTokenFetcher` callback. `ConvexClient` needs tokio and tokio-tungstenite, so it does not support wasm. The crate also exports **`base_client::BaseConvexClient`**: the sync protocol as a runtime-free state machine "for non-tokio frameworks". File storage is not in the crate. It follows the documented flow instead: a mutation returns `generateUploadUrl`, the client POSTs the bytes, and a second mutation saves the `storageId` ([docs](https://docs.convex.dev/file-storage/upload-files)). There is also an HTTP API: `POST /api/query|mutation|action|run` with `Authorization: Bearer` ([docs](https://docs.convex.dev/http-api/)), without subscriptions.

**Recommendation:**

- Define a `SyncTransport` trait with `connect`, `send(ClientMessage)`, an incoming `ServerMessage` stream, and `close`.
- Drive `BaseConvexClient` from your sync thread.
- Native: tungstenite 0.30 (blocking) plus rustls.
- wasm: a `web_sys::WebSocket`.
- Uploads go through the HTTP port.
- Test with a scripted fake transport.

Keep Convex types out of the engine. The engine sees `RemoteChange`/`LocalChange`. The crate's last release was in April, so pin it, and accept that you may have to vendor it.

## 8. Native bridges

- **Apple:** objc2 0.6.5 with `objc2-ui-kit` and `objc2-app-kit` 0.3.2. These are typed, pure Rust and checkable on Linux.
- **Android:** jni 0.22.4 against your own Kotlin Activity and View (preferred, for `InputConnection`), or `android-activity` 0.6.1 for a NativeActivity or GameActivity shell. Use UniFFI 0.32.2 only where Kotlin or Swift app code must call Rust with rich types. swift-bridge (0.1.59) is slower moving.
- **robius:** `robius-open`, `-share`, `-file-picker`, `-authentication`, `-location`, `-directories`, `-theme` (0.3.x, Jul to Nov 2026) are toolkit-agnostic. On Android they need `robius-android-env` to find the JavaVM and Activity. Reuse them where they fit.
- **Secrets:** keyring 4 is now a façade; apps should depend on `keyring-core` 1.0.1 with `apple-native-keyring-store` (iOS protected keychain) and `android-native-keyring-store` ([docs](https://docs.rs/crate/keyring/4.0.0)).
- **Clipboard and dialogs:** `arboard` 3.7 for the desktop clipboard and `rfd` 0.18 for dialogs.
- **Tauri 3:** Still alpha (3.0.0-alpha.6), and its plugins assume the Tauri runtime. Not reusable here.
- **Crux 0.20:** The "effects as data" capability model is the right *pattern* for asynchronous features. The core emits `Effect::PickPhoto` and the shell answers later, which makes tests deterministic. Don't use it for synchronous text-input queries.

**Recommendation:** Use the shape the question proposes. A `platform-api` crate holds traits plus effect enums: Clipboard, OpenUrl, Share, PhotoPicker, Camera, Secrets, Haptics, FileDialog, Notifications, Spell, TextInputHost and Accessibility. Then one adapter crate per OS: `platform-apple` (shared iOS and macOS), `platform-android`, `platform-linux`, `platform-web`, `platform-windows`, plus `platform-virtual` for tests. Adapters depend on robius, keyring-core or arboard internally. Nothing above `platform-api` sees them.

## 9. Testing on Linux for platforms you can't run

- **Type checks for Apple targets.** `rustup target add aarch64-apple-ios aarch64-apple-darwin` makes `cargo check` and clippy work for pure-Rust crates, objc2 and wgpu's Metal backend included. Crates with C build scripts (bundled SQLite, ring) need the SDK headers, so check those with system-linking features or exclude them. I believe this works but have not verified it here. Linking needs the SDK.
- **cargo-zigbuild** documents macOS targets, not iOS.
- **osxcross** needs the Xcode SDK. Apple's license limits it to Apple-branded hardware ([forum](https://developer.apple.com/forums/thread/114179)). Avoid it.
- **Deterministic layout tests:** bundled fonts, fixed fontique collection, assertions on line breaks and caret rects as literal values.
- **Golden images:** vello_cpu with a pixel tolerance. Use the GPU only in a smoke test, through lavapipe or llvmpipe under Xvfb.
- **Virtual platform:** a `platform-virtual` adapter that replays scripted `TextInputClient` call sequences. Record the real call sequences on iOS from the spike's `NB_CALLS` traces and on Android, then replay them in Linux CI against the core. This is the highest-value item.
- **kittest** drives AccessKit trees headlessly.
- **wasm in headless Chromium via Playwright** reuses the current harness, with WebGL2 or CPU rendering.
- **The Android emulator** runs headless on Linux and exercises touch, soft keyboard, composing regions and TalkBack.

**Does early wasm or Android de-risk iOS?** Partly. The spike has already retired the UIKit-specific risks, and neither wasm nor Android reproduces `UITextInteraction`. What they do de-risk is the *abstraction*. Android's `InputConnection` is a third, very different IME model; if the `TextInputClient` contract serves UIKit, `InputConnection` and text-input-v3, it is right. Do Android early, as a thin host, mainly for that reason. Add wasm early only if the Playwright harness is the cheapest place to run the editor end to end. Its IME (a textarea mirror) teaches little about iOS.

## 10. Transcription phase

- **HTTP:** an `HttpPort` trait. Native: `ureq` 3.5 (sync, rustls, no tokio) on the sync thread. wasm: `fetch` through `web-sys` or `gloo-net` 0.8. reqwest 0.13 covers both but pulls tokio natively. On iOS, consider `NSURLSession` for background uploads.
- **Images:** `image` 0.25 with `zune-jpeg`, `fast_image_resize` 6.1 and `imagesize` for probing. iPhone photos are HEIC, which these crates don't decode, so transcode with ImageIO on Apple and `ImageDecoder` on Android before Rust sees them.
- **Camera:** the native pickers (`PHPickerViewController` or `UIImagePickerController`, Android Photo Picker or CameraX intent) behind `PhotoPicker`/`Camera` effects. `robius-file-picker` may cover the picker (unverified for camera).

## 11. Top risks

1. **Linux IME (X11 XIM, IBus, fcitx).** winit still loses commits (#4839). *Mitigation:* scripted IBus/fcitx tests in the headless gnome-shell Wayland and Xvfb sessions you already run; a GTK4 `GtkIMContext` host as a fallback.
2. **Mobile selection UI on Android.** Android has no `UITextInteraction` equivalent, so handles, magnifier and the action mode are yours to draw. *Mitigation:* prototype Android's custom `InputConnection` plus handles early; reuse the pill and handle geometry from the spike.
3. **Accessibility of a large owned-text document.** AccessKit has no rich text, and its iOS adapter has no text protocol. *Mitigation:* windowed text exposure, hand-written `UITextInput` and ReadingContent on iOS, and VoiceOver, TalkBack and Orca checklists per release.
4. **Emoji and font fallback.** `emjc` sbix, `hvgl` PingFang, CBDT unverified, no system scan. *Mitigation:* OS cascade per run, sprite fallback through the OS rasterizer, and golden tests per script.
5. **GPU cold start.** Fresh installs pay 1.2 to 1.5 s for shader compilation on iOS (spike). *Mitigation:* restricted AA modes, a pipeline cache on Vulkan, vello_gpu evaluation, a CPU first frame, and a "first launch after install" gate per platform.
6. **Binary size on mobile and wasm.** The iOS binary is already 10 MB; wgpu, naga and vello add to wasm size (unverified figure). *Mitigation:* a size budget in CI, the WebGL path dropping naga on web where possible, and `opt-level="z"` builds for wasm.
7. **wgpu patching.** The simulator needs a patched wgpu-hal for indirect dispatch. *Mitigation:* upstream the patch; vello_gpu may not need indirect dispatch (unverified); isolate the patch in one script.
8. **Upstream churn before 1.0.** parley had three breaking releases between Oct and Nov 2026, Masonry lags five, and winit 0.31 has been in beta for a year. *Mitigation:* pin exactly, wrap parley and vello behind your own `text` and `paint` modules, upgrade on a schedule, and expect to fork or vendor `convex` and winit patches.

## Recommended stack

| Layer | Crate(s) | Version | Why | Fallback |
|---|---|---|---|---|
| Shell (Linux, Windows) | winit | 0.31 (beta.4 → final) | Wayland text-input-v3, XIM, surrounding text | GTK4 host (Linux), own Win32 host with TSF |
| Shell (macOS, iOS) | objc2, objc2-app-kit, objc2-ui-kit | 0.6.5 / 0.3.2 | Full NSTextInputClient and UITextInput; Linux-checkable | Swift host (spike) |
| Shell (Android) | jni + Kotlin View | 0.22.4 | Own InputConnection | android-activity 0.6.1 GameActivity |
| GPU | wgpu | 30.0.2 | Required by vello; Metal, Vulkan, GL, WebGPU | — |
| Renderer | vello / vello_gpu / vello_cpu | 0.12 / 0.4 / 0.4 | Proven / cold start and WebGL2 / tests and no-GPU | skia-safe 0.157 |
| Text layout | parley, fontique | 0.13.0 | Bidi, inline objects, caret API, proven on iOS | cosmic-text 0.19 |
| Glyphs and emoji | glifo, skrifa + OS sprite path | 0.5 / 0.50 | COLR and sbix; Core Text for emjc and hvgl | OS rasterizer everywhere |
| UI kit | own `nb-ui` + ui-events, understory_* | 0.3 / 0.1 | Small, consistent, embeds the editor | Masonry (when current), GPUI |
| Accessibility | accesskit + adapters; hand-written iOS text | 0.25.2 | All desktop OSes, Android, iOS chrome | Native per platform |
| Storage | rusqlite (bundled; wasm through sqlite-wasm-rs) + sqlite-wasm-vfs sahpool | 0.43.0 / 0.6.3 / 0.3 | One SQL code path everywhere, FTS5 | Raw sqlite-wasm-rs FFI on web |
| Threads | std threads + channels | — | No tokio on any target | tokio current-thread |
| Sync | convex `BaseConvexClient` + tungstenite / web-sys WebSocket | 0.10.4 / 0.30 | Runtime-free, wasm-capable | Convex HTTP API (polling) |
| HTTP | ureq / web-sys fetch | 3.5.2 | Sync, no tokio | reqwest 0.13 |
| Platform features | own `platform-api` + robius-*, keyring-core, arboard, rfd | 0.3 / 1.0 / 3.7 / 0.18 | Reusable adapters | UniFFI 0.32 to hand-written Swift/Kotlin |
| Spelling | spellbook / NSSpellChecker / SpellCheckerSession | 0.4.2 | Pure Rust on Linux and wasm | Hunspell over FFI |
| Images | image, zune-jpeg, fast_image_resize | 0.25.10 / 0.5 / 6.1 | Pure Rust; HEIC through OS | OS codecs |
| Tests | vello_cpu goldens, kittest, platform-virtual, Playwright, Android emulator | 0.4 / 0.5 | Proves most behaviour on Linux | Mac CI windows for Apple |
