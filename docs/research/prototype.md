# Rust iOS prototype ("Rust Proto 2"): what it proved and what carries over

Source: `/home/avinoam/.t3/worktrees/notebook2/spike-rust-ios-2-618b12f67075c3ba/spikes/rust-ios/` (branch
`spike/rust-ios-prototype`, 26 commits, all dated 2026-11-18). Paths below are relative to that folder. All measurements
were taken on the **iPhone 13 mini simulator (iOS 26.5) on a shared, loaded M1**. None were taken on a device. Items
marked *(inferred)* are my reading, not something the README states.

## 1. Steps, the question each answered, and the numbers

**Step 1 (skeleton, `f1ac1351`..`12a6da58`). Can parley + vello draw a 5,000-paragraph note into a `CAMetalLayer`
under a `UIScrollView` and keep up?**
- Cold open, median of 10: **405.5 ms** from process start to the first presented frame (range 379-464). About 215 ms
  of that is before `main`. Fonts took 50 ms warm. **The first launch after install took 1,475 ms, 905 ms of it in
  fontique's system font scan.**
- Fling (about 1,650 frames): main-thread time per frame p50 4.2 / p95 6.7 / p99 7.9 ms. 10 frames over 8.3 ms, 3
  over 16.7 ms. vello's CPU encode is about 1.7 ms and `waitUntilScheduled` about 2.4 ms. Layout and scene build are
  about 0.01 ms in steady state. The per-paragraph `Scene` cache made **no measurable difference**. GPU time p50 3.0 /
  p95 6.3 / max 8.1 ms for a full 1125x2436 frame.
- Crispness: SF must get `opsz` = 17 and tracking 0. With that, Latin, CJK and Arabic lines break where UIKit's do,
  glyphs land within 1 device pixel, and ink coverage is 99.8% of Core Text's with hinting off.
- Sync probe (native square vs Rust square): 94.0% of frames within 1 px with `presentsWithTransaction` on, 89.8% off.

**Step 2 (`be842a07`..`c21411ec`). Can a Rust document drive `UITextInput` and match `UITextView`?**
- Rendering once per Core Animation commit from `EditorScrollView.layoutSubviews`: 96.5% of probe frames within 1 px
  (UIKit-vs-UIKit baseline 92.5%), at most 2 renders per display-link interval (was up to 20), display-link gaps over
  25 ms down from 30 to 5.
- Scenarios s1-s6 (typing, emoji deletion, autocorrect, suggestion bar and revert, undo/redo, Japanese Romaji and
  Kana, Pinyin): text, selection and marked range **identical to `UITextView` at every dump**. s7 (hardware keys) is
  identical except Cmd-Z after arrow keys.
- Latency (190 keystrokes at offset 300,000): `insertText` to present p50 **17.6 ms**, p95 20.2, max 43. Render 4.7 ms.
  `insertText` to the next run-loop wait: Rust 10.1 ms vs `UITextView` 12.9 ms. Glyph and caret change in the same
  recorded frame on every keystroke.

**Step 3 (`50d9f48e`..`bf9a3969`). Selection, menus and a Rust-drawn pill with a `UIPasteControl`.**
- Double, triple, long-press (loupe) and handle-drag selections give the same result as `UITextView`. The one
  exception is a Hebrew handle drag across a direction boundary, fixed in 4a. Edge autoscroll is slower in the Rust
  view.
- Menus: Look Up and Translate come from UIKit for free. Replace… had to be built (`promptForReplace:` answers false for
  a custom view). Search Web does not appear.
- Pill sync: `UIPasteControl` vs Rust pill 76.6% within 1 px and 99.8% within 2 px. The 2 px steps come from the
  2.88 px/pt recording.

**Step 4a (`ddedfc2d`..`d08f0f7c`). Keyboard, pill vs menu, fonts, bidi.**
- After every Return the caret bottom sits exactly 76.0 pt above the keyboard (`CARET_ROOM`). Interactive dismissal:
  100% of 292 frames within 1 px.
- In all seven gesture cases the pill and the system menu are fully visible and apart.
- With the Core Text cascade, line breaks match `UITextView` for emoji, flags, Japanese, Chinese, Hebrew, Arabic,
  Korean and Devanagari. Widths are within 0.1 pt, except Devanagari at +1%. **Thai still breaks differently**: parley
  has no dictionary breaks.
- Bidi hit-testing: 452 `closestPosition` points went from 8 mismatches to 0.

**Step 4b (`e63a8f19`..`f4a64940`). Startup fonts, spelling, VoiceOver, GPU clock, device build.**

| Measure | Result |
|---|---|
| Cold open, warm (10 runs) | median **406.5 ms** (pre-`main` about 223 ms; fonts 0.5 ms; GPU attach +17; first frame +45) |
| First launch after shutdown and boot | 859 ms |
| First launch after a fresh install | **2,187 / 1,685 / 1,685 ms**: wgpu device 643-903 ms + vello renderer 568-603 ms of Metal shader compilation |
| Fling, spelling off (1,408 frames) | main p50 5.37 / p95 6.45 / max 17.0 ms; GPU p50 2.46 / p95 3.17; 4 frames > 8.3 ms |
| Fling, spelling on | main 5.18 / 6.93 / 13.9 ms; 0 frames > 16.7 ms |
| Keystrokes (202, spelling on) | input to present p50 **17.75** / p95 19.84 / max 27.0 ms; `insertText` to wait 11.3 ms (`UITextView` 14.0) |
| Pill sync | 100% within 1 px vertically |

- Fonts dropped from 50 ms warm and 905 ms cold to 0.5-7 ms once the system scan was removed.
- Binary: **10 MB, 7 MB of it `__TEXT`**. It has no static initializers and links only system frameworks.
- An idb accessibility flag added about 410 ms to every simulator launch. This matches your existing memory note.
- Spelling: the first `UITextChecker` call takes 114-338 ms because it loads the dictionary. Later checks are p50
  0.1 ms, p95 3.5 ms, max 15.6 ms.
- VoiceOver: 15 out of 15 rotor-style moves land on the same offsets as `UITextView`. This was checked through idb only,
  not with VoiceOver on a phone.

**Step 5 (`aeafdea5`..`1012b0dd`). The pill moves to its own non-opaque `CAMetalLayer`.**
- Fling p50 5.13 / p95 6.62 ms. A pill render costs 5.7-8.1 ms and runs only when the pill's look changes.
- Memory: the simulator does not charge IOSurfaces to the app (+1 MB footprint). On a device the README expects about
  4.7 MB for the pill. **No total app memory figure was ever measured.**

**Budgets.** The README states no numeric pass/fail budgets. Every comparison is against the `UITextView` reference,
the 8.3 and 16.7 ms frame lines, and the sync probe. There is no empty-app cold-open baseline either.

## 2. Architecture as built

**Rust (`core/`, staticlib `nb_core`, edition 2024).** 5,702 lines, of which 1,192 are tests (91 `#[test]`s across
text, editing, geometry, cascade, pill and spelling). Dependencies: parley 0.13, vello 0.12 (wgpu 30), skrifa 0.49,
unicode-segmentation, memmap2, pollster. On Apple targets it adds objc2 core-foundation, core-graphics, core-text and
metal.

Layer order, lower never imports higher (`README.md` l.69):
`text` < `history` < `editing` < `layout` < `geometry` < `glyphs`/`emoji` < `paint` < `gpu` < `editor` < `ffi`/`ffi_text`/`ffi_access`.
`pill`, `pill_paint`, `pill_layer`, `spelling`, `underline`, `reading`, `cascade`/`cascade_apple`, `gpu_clock`,
`note` and `font_report` hang off these layers.

`Editor` (`editor.rs`) holds every piece of state:
- `Text`, which is `Document` plus `History`
- `Typesetter` (parley contexts and `Style`)
- `Flow`
- `Painter`
- `Option<Gpu>`
- `PillState`
- `Spelling`
- the visible range

**FFI.** `core/include/nb.h` is written by hand (no cbindgen) and declares **53 functions**: 22 in `ffi.rs`, 22 in
`ffi_text.rs` and 10 in `ffi_access.rs`. The shape:
- An opaque `NbEditor*` is created by `nb_editor_open(paragraphs, scale, width, dark)`. The note is *generated* in Rust.
  There is no load or save.
- `#[repr(C)]` structs go by value (`NbViewport`, `NbKnobs`, `NbRange`, `NbCaret`, `NbSelection`). Times and the pill
  come back through out-pointers.
- **Every text position is a UTF-16 document offset, with paragraphs joined by one `\n` unit.** Every geometry value is
  in points, and Rust multiplies by the scale it got at open. Rust content coordinates equal `UIScrollView` content
  coordinates.
- Edits return `NbChange { changed, new_group }`, so Swift can mirror each new Rust undo group as one `UndoManager`
  registration.
- `nb_editor_attach(layer: void*)` hands Rust the raw `CAMetalLayer`, and wgpu builds the surface from it with
  `SurfaceTargetUnsafe::CoreAnimationLayer`. A second surface for the pill shares the same device.
- **Threading: everything runs on the main thread.** `ffi::editor()` dereferences the raw pointer with no locking and
  no `catch_unwind` (a Rust panic aborts the app). The one cross-thread path is `GpuClock`: Metal's completed handler
  pushes into an `Arc<Mutex<VecDeque>>`.
- Rendering is on demand: `nb_editor_render(viewport)` runs once per CA commit. It returns the content height plus the
  pill placement. There is no render loop.

**Swift (`ios/Sources/`, 28 files, 3,006 lines).** About 1,000 of those lines are instrumentation: Inspection, Probes,
Stats, StatsOverlay, Trace, KeystrokeClock and ReferenceViewController. **About 2,000 lines are product host.**

Swift owns:
- scroll physics (`UIScrollView`)
- `UITextInput` conformance (`EditorContentView*.swift`, with **no text state of its own**)
- `UITextInteraction(.editable)`, which provides the caret, the selection highlight, handles, the loupe and the
  autocorrect UI
- `UndoManager`, mirrored from Rust's groups
- the edit menu and the pasteboard
- `UIPasteControl`
- keyboard tracking (`KeyboardSpacer`, `CaretReveal`) and `MenuWatch`
- `SpellPass`, which runs `UITextChecker` in 3 ms idle slices
- the accessibility element and the line tokenizer (`TextPositions.swift`)

Rust owns:
- the document, undo grouping and grapheme clamping
- layout, every geometry query (caret rect, selection rects, closest position, arrow moves, line bounds)
- painting the text, the marked-text underline, the spelling dots and the pill
- pill placement and the caret-reveal rule
- spelling ranges carried across edits
- accessibility line numbering

## 3. Text input integration, and every hack

- **UITextInput and UITextInteraction.** These are public APIs. The prototype had to learn these rules:
  - `inputDelegate` rules (README l.184): never notify inside the system's own calls, and bracket your own changes
    with will/did pairs. With those rules, autocorrect, suggestions, revert, marked text and undo match `UITextView`.
  - The line tokenizer must *advance* at soft line ends. Otherwise UIKit loops forever in `selectionRects`, which hung
    the app after every autocorrection.
  - Text positions need value equality (`5c13a3a1`). Without it the autocorrect underline walk did not stop.
- **Marked text (IME).** `nb_editor_set_marked(text, selected)` and `unmark`. Rust draws a 2 pt system-blue underline.
  Japanese and Chinese composition matched `UITextView`.
- **Autocorrect and the suggestion bar.** These come from UIKit through `replace(_:withText:)`. An autocorrection joins
  the open typing run, as in `UITextView`.
- **Spelling.** `UITextChecker` runs on the main actor, on visible paragraphs ±6. A word is flagged only if en_US,
  en_GB, en_AU and en_CA all reject it. Rust stores the ranges and draws dots (3 pt every 4 pt). Replace… is a custom
  menu built from the checker's guesses. VoiceOver does not hear a "misspelled" attribute.
- **Edit menu.** `editMenu(for:suggestedActions:)` adds Replace… and Share…. A `UIEditMenuInteraction` handles long
  press on a caret. Bold comes in through `toggleBoldface`, which also makes the system show "Format".
- **Pill.** Rust places and draws it. Transparent `UIButton`s for B, Cut and Copy and a real `UIPasteControl` sit on
  top of it, inside a passthrough container that is a sibling of the content view. A pan recognizer swallows drags,
  because a drag that started on the paste control raised "Allow Paste".
- **Hardware keyboard.** UIKit routes it through `UITextInput`. It matches except for Cmd-Z after arrow keys.
- **Accessibility.**
  - `accessibilityValue` returns a 1,000-unit window around the caret. The default copies the whole document on every
    keystroke, which cost 55 ms.
  - The view implements `UIAccessibilityReadingContent`, with line numbers coming from `Flow`'s per-paragraph line
    counts (`reading.rs`).
  - The frame and traits match `UITextView`.

**Hacks and patches:**
1. **Patched wgpu-hal 30.0.2** (`scripts/patch-wgpu-hal.sh`). A `sed` forces `indirect_draw_dispatch` on for
   `target_env = "sim"`, because the simulator's `MTLDevice` fails the legacy feature-set check and vello needs
   indirect dispatch. `Cargo.toml` adds `[patch.crates-io] wgpu-hal = { path = "target/patched/wgpu-hal" }`. The
   README says this is not needed on a device. In the device build the patch is a no-op, but it is still compiled in.
2. **`required_limits: adapter.limits()`**: the simulator reports 15 inter-stage variables, which is below wgpu's
   default.
3. **Emoji through Core Text sprites** (`emoji.rs`). Apple Color Emoji on iOS 26 stores `sbix` glyphs as `emjc`, a
   private compressed format that skrifa and vello cannot decode. Core Text rasterizes those glyphs into cached RGBA
   images, which are then unpremultiplied. Emoji still draw slightly smaller than UIKit's.
4. **PingFang `hvgl` table rename** (`cascade.rs::rename_hidden_outlines`). The font file is memory-mapped
   copy-on-write and the `hvgl` tag is renamed to `hvgm`, so fontique accepts the font for shaping. Its glyphs are then
   drawn by Core Text sprites, at integer pixel positions.
5. **Core Text font cascade** (`cascade_apple.rs`). Any paragraph with text above U+024F gets a `CTLine`. Each run's
   font file, variation coords, `trak` value and emoji advance are copied into parley styles. Font files are registered
   with fontique on demand, and fontique runs with `system_fonts: false`.
6. **`presentsWithTransaction = true`**, plus rendering from the scroll view's `layoutSubviews`, keeps frames
   in lockstep with UIKit. This is public API, but it makes the result depend on how UIKit times its commits.
7. **`MenuWatch`**. It walks every window for views whose class name contains `EditMenu` to find the system menu's
   frame. That depends on a private class name, not a private call. It is the same heuristic the shipping app uses. If
   the name changes, the pill falls back to a predicted spot.
8. **Undocumented behaviour that had to be matched:**
   - announcing a range selection (`NB_RANGENOTIFY`) restores double-tap replacements but dismisses the menu, so it is
     off by default
   - `UITextSelectionDisplayInteraction.isActivated = true` is needed on programmatic focus
   - a private accessibility trait bit (0x2000000000) appears once `UIAccessibilityReadingContent` is implemented
9. **Premultiplying blit** for the pill layer. wgpu 30's Metal backend has no premultiplied alpha mode and vello
   stores straight alpha.

## 4. Gaps, risks, deferred items

- **Device vs simulator.** A signed device build exists (`device-build.sh`), but no number in the README comes from
  the A15. GPU times are the M1's. Thermal behaviour and memory are not measured. The ProMotion path is not exercised
  because the 13 mini runs at 60 Hz.
- **First launch after install costs 1.2-1.5 s of Metal shader compilation.** No pipeline cache is used
  (`pipeline_cache: None`).
- **The phone VoiceOver checklist (8 items) has not been run.** Read All past the first screen is called out as the open
  risk.
- **Open items (README l.504-518):**
  - double-tap replacements vs keeping the menu
  - Indic backspace deletes the whole grapheme, while `UITextView` deletes only the vowel sign
  - the menu can land on the other side because of the 76 pt reserve
  - Cmd-Z after arrow keys
  - the autocorrect marker at a paragraph end runs from the line start, and every fix tried made UIKit loop
- **Text gaps:**
  - Thai line breaking
  - Devanagari widths +1%
  - Hebrew mixed-direction edge cases
  - emoji drawn smaller than UIKit's
  - no font fallback outside Apple: `core_text_runs` returns empty on other platforms
- **Selection handles, loupe and highlight are entirely UIKit's.** Rust never draws them.
- **Robustness:** no panic boundary, raw-pointer FFI, a hand-synced header. The patched dependency lives in `target/`.

## 5. Reuse assessment per module

| Module | Verdict |
|---|---|
| `text`, `history`, `editing` | **Portable as is.** Pure Rust with tests. The UTF-16 offset API is shaped for iOS. Keep byte or char positions internally and convert at each platform edge (macOS `NSTextInputClient` and the web are also UTF-16; Wayland `text-input-v3` and Android are not). |
| `layout` (`Typesetter`, `Flow`) | **Portable with a `FontCascade` seam.** `with_core_text_cascade` is the Apple implementation. Linux needs a fontconfig or fontique-system-scan implementation (fontique's own fallback, `NB_CASCADE=0`, already works). |
| `cascade` (table parsing, `trak`, `byte_ranges`) | Portable. `cascade_apple` is **Apple only**. |
| `geometry`, `geometry/runs` | **Portable as is.** The TextKit edge rules (paragraph direction on rects, boundary carets) are platform *conventions*. Make them a policy value if macOS or Android expect something else *(inferred)*. |
| `glyphs` | **Portable with a `GlyphRasterizer` seam** for fonts vello can't draw (sbix `emjc`, `hvgl`). On Linux, Noto Color Emoji is CBDT or COLRv1, and vello 0.12 draws COLR and bitmaps *(inferred, check)*. |
| `emoji` | **Apple only** (Core Text and Core Graphics). |
| `paint`, `underline`, `pill_paint` | Portable. The palette is hard-coded to iOS colours. |
| `gpu` | **Portable with a `GpuSurface` seam.** It hardcodes `Backends::METAL` and `SurfaceTargetUnsafe::CoreAnimationLayer`. On Linux, use a winit or raw-window-handle surface (Vulkan or GL). On wasm, use WebGPU on a canvas, which vello supports, with the CPU fallback where WebGPU is absent *(inferred)*. |
| `gpu_clock` | **Apple only** (`MTLCommandBuffer.GPUEndTime`). Behind a `GpuClock` trait, use wgpu timestamp queries or a no-op. |
| `pill_layer` | Apple-shaped: it exists because UIKit's selection UI is a separate layer. It is not needed where Rust draws the selection. |
| `pill` (placement, latch, `CARET_ROOM`, reveal) | **Portable as is** (pure, 21 tests). The menu and keyboard inputs come from the platform. |
| `spelling`, `underline` | **Portable with a `SpellChecker` seam.** Rust holds ranges and Swift checks. On Linux: hunspell, nuspell or enchant. On the web: none, or a wasm hunspell. |
| `reading` | Portable. It is AccessKit-ready in shape *(inferred)*. |
| `editor` | Portable, but it mixes in pill and probe concerns. It reads one env var (`NB_CASCADE`). |
| `ffi*` | **iOS only in shape.** Replace with per-platform shells. |

**What UIKit currently provides that a Linux build must write itself:**
- inertial scroll physics, rubber-banding, edge autoscroll during a selection drag, and a smooth-scroll animation for
  reveals (`CaretReveal`)
- tap, double tap, triple tap and drag selection gestures, drag-to-extend, and word and paragraph granularity
- **drawing the caret and its blink**, the selection highlight and (on touch) the handles and loupe. Rust draws none of
  these today.
- IME: Wayland `zwp_text_input_v3` or X11 XIM/IBus, probably through winit's `Ime` events. The preedit, commit and
  cursor-area protocol replaces `setMarkedText`.
- autocorrect and suggestions (Linux desktop has none, so this drops out)
- clipboard (`arboard`, or Wayland and X11 directly) and primary selection
- context menus and the menu bar, plus keyboard shortcuts and key repeat
- undo stack UI integration, which is trivial because Rust already owns grouping
- accessibility through AccessKit (AT-SPI on Linux, NSAccessibility on macOS)
- frame pacing: no `presentsWithTransaction` or CA commit, so you need your own vsync-driven present (winit
  `request_redraw`, `PresentMode::Fifo` or Mailbox)

**macOS.** `NSTextInputClient` covers marked text and insertion. AppKit gives you no caret, selection or gesture layer
the way `UITextInteraction` does, so macOS is architecturally closer to Linux than to iOS. Font cascade and emoji
sprites carry over from `cascade_apple` and `emoji`, because both use Core Text. NSScrollView could supply scroll
physics *(inferred)*.

**wasm.** WebGPU through vello, or CPU fallback. Input through a hidden `contenteditable` or `EditContext` (Chrome),
which is UTF-16 like iOS. Fonts must be shipped or loaded, since there is no system cascade. Emoji need a bundled
COLRv1 font.

## 6. Document model vs a real note editor; does `Flow` scale?

**The model.** `Document` is `Vec<Paragraph { text: String, bold: Vec<Range<usize>> }>` plus a `starts`
vector, a selection, the marked range and the typing-bold flag. One note, generated in memory.

**What it lacks:**
- block kinds: headings, list items, nesting and indent, checklists
- any attribute beyond bold, and no attributed-run structure that generalises (`bold` is a bare list of byte ranges)
- annotations and inline objects
- block identity (stable ids, needed for SQLite rows, dedup and undo across reloads)
- many notes, note boundaries and per-note page spacing
- persistence or dirty tracking
- any notion of loading paragraphs that are not in memory

`history` stores `Fragment`s (paragraph slices) and would need structural ops for block-type and attribute changes.

**`Flow`** (`layout.rs`) keeps, for every paragraph, a `heights: Vec<f32>`, `lines: Vec<u32>` and
`tops: Vec<f64>`, a single **measured frontier** `[0, measured)`, and a `HashMap<usize, Layout>` cache that keeps
paragraphs within 48 of the visible window.

**How it would scale to a windowed many-note notebook:**
- **The frontier is a prefix.** `window()` synchronously measures every paragraph from the frontier down to the
  viewport bottom. A jump deep into an unmeasured notebook therefore lays out everything above it in one frame. The
  idle pass at 4 ms per chunk is what hides this for 5,000 paragraphs. At 3,001 notes and hundreds of thousands of
  blocks, a jump or launch-anchor placement would stall *(inferred)*. Your plan's rule (exact heights from a
  content-hash-keyed cache, read at launch, plus a spine of note heights) replaces this frontier rather than extending
  it.
- **Edits are O(n).** `retop_from(first)` recomputes prefix sums from the edit point to the end on every splice, and so
  does `Document::recount_from` for UTF-16 starts. That is cheap at 5,000 paragraphs. A Fenwick tree, or a two-level
  note → block structure with per-note totals, would keep it O(log n).
- **Everything is in memory.** The `Vec`s span the whole document and all text is resident. A windowed model needs
  paged block loading, with heights available for unloaded blocks.
- **The cache is keyed by index.** A splice remaps the whole map (`Splice::remap`), and the `Painter` fragment map does
  the same. Keying by block id would remove the remaps.
- **Offsets are global UTF-16.** A document-wide UTF-16 offset across a whole notebook is fragile. Use (block id,
  offset) internally and synthesise global offsets only at the iOS boundary, scoped to a window *(inferred)*.

The ideas worth keeping: estimates for the tail, everything above the viewport exact, rendering that measures
synchronously only up to the viewport bottom, an idle measuring budget, and an LRU of parley `Layout`s near the
viewport.

## 7. Recommended crates and top lessons

**Crate boundaries** *(my recommendation)*:
1. `nb-doc`: blocks, attributes, selection, the edit and undo model. It is `text` + `history` + `editing`,
   generalised. No parley.
2. `nb-store`: SQLite schema and queries (rusqlite native, a wasm driver on the web). It depends on `nb-doc`.
3. `nb-layout`: `Typesetter`, a windowed spine and measure cache, `geometry`, and `reading`. It depends on parley and
   defines the `FontCascade` trait.
4. `nb-render`: `paint`, `glyphs`, `underline`, chrome painting (caret, selection, pill). It depends on vello and
   defines the `GlyphRasterizer` and `GpuSurface` traits.
5. `nb-editor`: the platform-neutral controller. It covers input events (insert, compose, delete, select, commands),
   pill and reveal policy, the scroll model, and frame scheduling hooks. It defines the `SpellChecker`, `Clipboard`
   and `Clock` traits.
6. Platform crates:
   - `nb-apple-text` (`cascade_apple`, `emoji`, the Metal GPU clock)
   - `nb-ios` (a C ABI or `uniffi` plus the Swift host)
   - `nb-macos` (`NSTextInputClient`)
   - `nb-desktop` (winit, Wayland and X11, AccessKit, arboard)
   - `nb-web` (wasm-bindgen, `EditContext`)

**Top 5 lessons:**
1. **Native-feel parity is reachable on iOS with public APIs.** `UITextInput` + `UITextInteraction` over a Rust
   document matched `UITextView` in every scripted scenario. The cost was learning about 10 undocumented call-order
   rules (the `inputDelegate` bracket, an advancing tokenizer, value-equal positions, a cheap `accessibilityValue`).
   Write them down as executable scenario tests against a reference view, as the prototype did.
2. **Frame lock comes from presenting inside the host's commit.** On iOS that meant `presentsWithTransaction` and
   rendering in the scroll view's layout pass, once per commit. Each platform shell needs its own equivalent. Treat
   that as a first-class seam, not an afterthought.
3. **Fonts are the hardest platform dependency.** Scanning system fonts cost 905 ms cold. Matching native line breaks
   needed the OS cascade (Core Text), optical size and `trak`. Apple's private glyph formats (`emjc`, `hvgl`) needed
   Core Text rasterization. Budget a `FontCascade` and `GlyphRasterizer` per platform, and never scan at startup.
4. **GPU cold start is a shader-compilation problem.** It costs 1.2-1.5 s on first launch after install, against a
   ~406 ms warm open. Use wgpu/vello pipeline caches, or precompile, from day one, and measure on a device.
   Steady-state CPU (~5 ms per frame) and GPU (~2.5 ms) leave headroom at 60 Hz but are tight for 120 Hz *(inferred)*.
5. **Keep everything above the viewport exact, and redesign the frontier.** The prototype never jumped because
   everything above the viewport was exact, but its prefix frontier and O(n) prefix sums won't survive a windowed,
   many-note SQLite notebook. Build the spine (persisted per-content heights, per-note totals, O(log n) tops) before
   the editor.

Also: on Linux and macOS, Rust will have to own the caret, selection, gestures and scroll physics that UIKit supplied
for free here. That is the biggest body of new work, and the prototype de-risks none of it.

Unrelated but in the worktree: `docs/spikes/ios-keyboard.md` and `android-keyboard.md` cover the web toolbar spikes
(Tauri/WKWebView), not this Rust prototype.
