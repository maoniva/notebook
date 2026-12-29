# Splitting the host crate

How `crates/host` becomes one crate per platform, and how the code that only test tools use leaves the programs
that ship. It was written before the move, as its design, and "How the move went" says where the code made the
move depart from it. Before the move `host` held about 20,200 lines (15,500 of source,
4,700 of tests), over the `source-size` limit of `docs/architecture.md`'s rule 8, which `exceptions.txt` excuses
until it is split (`docs/not-yet.md`, "Building").

The owner set three seams:

1. **One crate per platform**: what every host shares, what the two Apple hosts share, macOS, iOS and Linux.
2. **Diagnostics out of the hosts**: the Mac's scroll trace, its comparison and its native reference, and the
   iPhone's scenario hooks.
3. **The driven windows apart from the real ones**: the driven window of the Linux host and of the macOS host, which
   exist so that `apps/script-driver` can drive a real window.

The owner's wish for the second and third: "The diagnostic / comparison / driving code I feel should be with the
tests and not the source." A crate's tests are one program that sees only the crate's public interface, and another
program, the script driver, uses the driving and tracing code, so this note reads it as: **the programs that ship,
`apps/desktop` and `apps/ios`, neither compile nor contain that code; it lives in test-only crates, which only tests
and tools may depend on.** `layers.toml` already enforces that rule for every test-only crate, so the split needs no
new check to keep it.

Everything below is planned to be built and checked on Linux, the Mac being off limits since 21 November 2026. The
checks that need the Mac are gathered in one list at the end.

## What crosses a folder today

Read from the source on 21 November 2026 (head `9b75b13`):

- `macos/`, `ios/` and `desktop/` never use each other.
- `apple/` names `ios/` once, and only in a doc link: `StartingState::abilities` says "such as
  [`crate::ios::IOS_ABILITIES`]". The tests do more: four test files drive `apple::ScrollerHost` with
  `ios::IOS_ABILITIES` or `macos::MACOS_ABILITIES`.
- Every platform folder uses the shared files at the root: `frame_log`, `data_folder`, `fallback_preferences`,
  `platform_clipboard`, `platform_input` and `thread_wakes`.
- `macos/` and `ios/` use `apple/` throughout; `apple/` uses `platform_clipboard`, `thread_wakes` and `data_folder`.
- The driven windows use the real host's insides: on Linux the window's drawing, four helpers of the event loop and
  the input method's calls; on macOS the window, the host's views, their layout pass and drawing, and the routing
  of keys.
- The Mac's scroll tracing is called from four places in the real host (the window opening, each scroll event, each
  move of the scroll view, each frame drawn), and the native reference builds its window from the host's window and
  scroll view.
- The iPhone's scenario hooks reach into the host's two Objective-C classes, `HostScrollView` and `TextInputView`,
  through eleven methods, four of which (`show_start`, `show_content_at`, `hit_kinds_down_a_line`, `child_offsets`)
  exist only for them.
- `apps/desktop` uses `host::window`; `apps/ios` uses `host::ios`; `apps/script-driver` uses `host::driven` and
  `host::macos`'s tracing. `crates/host-test` and `crates/notebook-test-support` do not depend on `host` at all.

## The crates

The rows of `host-shared`, `host-apple` and `host-linux` are as #554 left the crates, on 8 December 2026; the
others are as read on 21 November.

| Crate | Purpose | Source lines | Depends on | In `layers.toml` |
|---|---|---|---|---|
| `host-shared` | What every host shares: the frame log, what a host does for a first use, the data folder rules, where each platform keeps its emoji font and its own font, the fallback preferences, the clipboard, haptics and key store traits, input method events and wheel deltas, the wakes from another thread, and the time a thread itself has worked, with the one offer of it to the time limit on derived values | about 1,110 | `host-contract`, `drawing`, `part-timing`, `reactive-values`, rustix | adapter, kit |
| `host-apple` | What the macOS and iOS hosts share: `ScrollerHost`, the UTF-16 document, the key rule, child scroll views, drawing onto a Metal layer, the main thread's wake, the wake timer and the pasteboard's types | about 2,580 | `host-shared`, `host-contract`, `geometry`, `drawing`, `drawing-skia` (`metal`), objc2 with Metal | adapter, kit |
| `host-linux` | The host for Linux, on winit: today's `desktop/` without its driven window | about 2,400 | `host-shared`, `host-contract`, `geometry`, `drawing`, `drawing-skia` (`vulkan`), `part-timing`, winit, clipboard-rs | adapter, kit |
| `host-macos` | The host for macOS, on AppKit, without driving or tracing | about 3,050 | `host-apple`, `host-shared`, `host-contract`, `geometry`, `drawing`, `drawing-skia`, objc2 with AppKit | adapter, kit |
| `host-ios` | The host for iOS, on UIKit, without the scenario hooks | about 4,560 | `host-apple`, `host-shared`, `host-contract`, `geometry`, `drawing`, `drawing-skia`, objc2 with UIKit | adapter, kit |
| `host` | The one window of a desktop program on its platform's host: `host::window` names `host-linux` on Linux and `host-macos` on macOS | about 40 | `host-linux` on Linux, `host-macos` on macOS | adapter, kit |
| `host-driving` | Driving a real host's window from a program: the driven windows of Linux and macOS, and on macOS recording, playing and comparing scroll traces, with the native reference | about 3,500 | `host-linux` on Linux, `host-macos` and `host-apple` on macOS, `host-shared`, `host-contract`, `drawing-skia`, winit, objc2 with AppKit | test-only, kit |
| `host-ios-scenarios` | The iPhone's text input scenarios: the hooks a scenario script drives, the recording of scrolling, the timing of touches and the platform's own `UITextView` to compare with | about 600 | `host-ios`, `host-apple`, `host-contract`, objc2 with UIKit | test-only, kit |
| `host-test-apps` | The small apps that hosts' tests run: an app that records what its host sends it, and an app with a text document | about 300 | `host-contract`, `drawing`, `geometry` | test-only, kit |

And one program:

| Program | Purpose | Depends on | In `layers.toml` |
|---|---|---|---|
| `apps/ios-scenarios` (`notebook-ios-scenarios`) | The iPhone program the scenario scripts install, as `com.maoniva.notebook.scenarios`: the notebook with the scenario hooks | `host-ios`, `host-ios-scenarios`, `notebook-app`, `notebook-store-sqlite` | tool |

Every crate stays far under the limit: the largest, `host-ios`, holds about 4,560 lines of source and 1,050 of
tests.

`host-macos`, `host-ios` and `host-apple` are built on every platform, as their folders are today, so that their
logic is compiled and tested on Linux and only the parts that call AppKit or UIKit are built for their platform
alone. `host-driving` is built on every platform too: its scroll trace's data and comparison are plain Rust and
tested on Linux; its driven windows are built for Linux and macOS.

### The names

`host-linux` rather than `host-desktop`: "desktop" already names the program for Linux and macOS
(`notebook-desktop`), and the folder `desktop/` is the Linux host alone. `host-shared` is what the hosts share;
"common" or "support" would say less. `host-driving` follows `docs/design/driving-a-host.md`, whose subject it holds.
The open questions offer them for the owner's word.

### The thin `host`

`host` stays, as about 40 lines, for one reason that passes the deletion test: `apps/desktop` is one program on two
platforms, and without `host::window` its `main` would choose between `host-linux` and `host-macos` with a platform
check, which rule 5 keeps out of the programs. `apps/desktop` then changes not at all.

`host` holds `window` and nothing else. `apps/ios` runs on one platform and depends on `host-ios` directly
(`host_ios::{IosOptions, NotIos, bundle_folder, data_folder, run}`), since a re-export would add a name and no
meaning. `apps/script-driver` depends on `host-driving`, which holds its own `driven` module choosing between
Linux's driven window and the Mac's, as `host::driven` does today.

## The public interfaces

Each item that crosses a crate boundary after the split, with what to do about it. "Keep" means it becomes or stays
`pub` in its crate. "New" means it is private today and must become public for a test-only crate to live outside.

### `host-shared`

| Item | Today | Judgement |
|---|---|---|
| `FrameLog` and its methods | crate-private, used by all three hosts and both driven windows | Keep. It is the real programs' measurement (the speed budgets read it), not a diagnostic |
| `data_folder::{DataFolderEnvironment, apple_data_folder, apple_cache_folder, linux_data_folder, linux_cache_folder}` | public | Keep |
| `fallback_preferences` | crate-private, used by Linux, macOS, iOS and the Mac's driven window | Keep |
| `PlatformClipboard`, `PlatformHaptics`, `service_result` | the traits public, the function crate-private | Keep |
| `ThreadWakes` | crate-private, used by `ScrollerHost` and `WindowHost` | Keep |
| `thread_working_time`, `offer_thread_working_time_to_time_limit` | public; the offer is called by `ScrollerHost`, `WindowHost`, the test host and the kit's tests on their interface thread, as its clock for the time limit on derived values (#542, #554) | Keep |
| `InputMethodEvent`, `WheelDelta` | public through `host::desktop` and `host::driven` | Keep. `WindowHost` takes them, and so does the Mac's driven window, which cannot reach `host-linux` |

### `host-apple`

| Item | Judgement |
|---|---|
| `ScrollerHost`, `StartingState`, `ViewSize`, `ScrollViewPlace`, `ScrollerChange` | Keep: both Apple hosts and the Mac's driven window |
| `Utf16Document`, `Utf16Range`, `Utf16Rect`, `Utf16Clause`, `MarkedText`, `ParagraphLines` | Keep |
| `KeyFacts`, `KeyTaker`, `ChildScrollView`, `ChildScrollViews`, `LayerDrawing`, `data_folder` | Keep |
| `MainThreadWake`, `WakeTimer`, `pasteboard_type` | New: crate-private today, used by both Apple hosts |
| `release_arc`, `retain_arc` | Move to `host-ios`, their only user |
| The doc link to `ios::IOS_ABILITIES` | Remove: `StartingState::abilities` says "what the host does itself" without naming a host. This is the one place where `apple/` names `ios/`, and turning it around costs only that line |

### `host-linux`

Kept as they are: `run`, `WindowOptions`, `data_folder`, `cache_folder`, `HOST_ABILITIES`, `WindowHost` with
`SurfaceSize`, `KeyPress`, `InputMethodRequest`, `InputMethodState`, `SurroundingText`, `surrounding_text` and
`MOST_SURROUNDING_TEXT_BYTES`, and `WindowReport`. `DesktopError` is renamed `RunError`, as the Mac's is.

New, for the driven window, in a module `host_linux::parts`, "what the host's window is made of, for a window that
a program drives": `WindowDrawing`, `WindowDrawingPreparation`, `window_attributes`, `cursor_icon`, `surface_size`,
`log_frame_sizes`, `tell_input_method`, `winit_sends` and `RunError::from_platform`. `WindowDrawing` is a module with
depth of its own (draw a frame onto this window, on the graphics card or the software driver, and read the last
frame back); the rest are small helpers that both the event loop and the driven window call, which is what makes
them a seam with two adapters rather than a hole made for one caller. Folding them into one `HostWindow` that both
open would be deeper, and is a later change with a row in `docs/not-yet.md`, not part of the move.

### `host-macos`

Kept as they are, built on every platform: `MACOS_ABILITIES`, `run`, `WindowOptions`, `RunError`, `NotMacos`,
`data_folder`, `cache_folder`, `covered_by_title_bar`, `PlatformKey`, `key_code_of`, `key_event`, `modifier_flags`,
`modifiers_of_flags`, `standard_selector`, `text_command_for_selector`, `ScrollEventPhase`, `ScrollerMotionTracker`,
`AppKitWindowFrame`, `frame_top_left`, `window_place`, `ScreenRegion`, `WINDOW_REGION_VARIABLE`, and `Pasteboard`
on macOS. `KeyTaker` is no longer re-exported; callers take it from `host-apple`.

Moved to `host-driving`: `DrivenWindow`, `DrivenWindowOptions`, `DrivenWindowError`, `trace_scrolling`,
`trace_native_scrolling`, `ScrollTraceError`, `FrameContents`, `note_frame_contents`, `ScrollTrace`,
`ScrollTraceEntry`, `UnreadableTraceLine`, `ScrollComparison`, `ScrollTraceSummary`, `compare`, `summarize`,
`MacScrollingBudgets`, `ScrollInputStep`, `ScrollTraceOptions`, `SCROLL_NAMES`, `named_scroll`,
`SelectionDragHold`, `SAME_SELECTION_DRAG_WITHIN`, and the private `keep_in_sight`, whose only callers are the
driven window and the tracing.

New, the watcher, for the scroll trace (see "The hooks that stay"): `WindowWatcher` and `run_watched`.

New, in `host_macos::parts`, for the driven window and the native reference: `make_window`, `stop_application`,
`host_scroll_view` (makes the host's own `NSScrollView`, so that the native reference scrolls in the same scroll
view as the app), `phase_of`, `HostViews` with its layout pass, drawing and view size as methods in place of today's
free functions `lay_out_pass`, `draw_frame` and `view_size_of`, and the key routing of `host_input` (`KeysToApp`,
`KeyRoute`, `Typing`, `press_key`, `release_key`, `do_command`). `HostViews` and the key routing already have two
users in the host itself, the real content view and the driven window, so they are a real seam; this is the largest
growth of an interface in the split, about a dozen items.

### `host-ios`

Kept: `run`, `IOS_ABILITIES`, `NotIos`, `data_folder`, `bundle_folder`, `EdgeScrolling`, `SeenSpan` and the
handle constants, `OnePresentPerCommit`, `AfterCommit`, `PresentChoice`, `LayoutPassWork`, `RefreshRates`, `MOVING_REFRESH_RATES`.

Changed: `IosOptions` loses `scenario` and gains `scene_watcher: Option<Box<dyn SceneWatcher>>`; `Scenario` moves to
`host-ios-scenarios`. New: `SceneWatcher` and `AppScene` (see "The hooks that stay"), and `IOS_BODY_TEXT_SIZE`,
which the `UITextView` reference is shown at.

### `host-driving`

Its interface is what the script driver uses today, under its own names: `driven::{DrivenWindow,
DrivenWindowOptions, DrivenWindowError, HOST_ABILITIES, InputMethodEvent, WheelDelta}`, and
on macOS `scroll_trace::{trace_scrolling, trace_native_scrolling, note_frame_contents, FrameContents, compare,
named_scroll, ...}`, every item moved from `host-macos` above. The script driver's `use host::...` lines change and
nothing else of it.

### `host-ios-scenarios`

`Scenario`, and one function that makes the watcher: `scene_watcher(scenario) -> Box<dyn SceneWatcher>`.
`notebook-app`'s `TextInputScenario` and `text_input_scenario`, which read `NOTEBOOK_SCENARIO` and
`NOTEBOOK_TEXT_VIEW_REFERENCE`, move to `apps/ios-scenarios`, so the shipped app no longer reads either variable.

### `host-test-apps`

`RecordingApp` and `DocumentApp`, today `crates/host/tests/recording_app.rs` and `document_app.rs`. After the split
four test programs use them (`host-apple`, `host-linux`, `host-macos`, `host-ios`); a copy in each would be about
1,200 lines of the same code, so they become a crate of their own.

## The hooks that stay in the real hosts

### The Mac's scroll trace

Today `host-macos`'s `application`, `scroll_view` and `host_views` call `scroll_tracing` directly. After the split
they call a watcher the caller hands in, and the tracing implements it in `host-driving`:

```rust
pub trait WindowWatcher {
    fn window_opened(&self, window: &NSWindow, scroll_view: &NSScrollView);
    fn scroll_event(&self, event: &NSEvent);
    fn scroller_moved(&self);
    fn frame_drawn(&self, took: Duration);
}

pub fn run_watched<A: App + 'static>(
    app: A,
    options: WindowOptions,
    watcher: Rc<dyn WindowWatcher>,
) -> Result<(), RunError>;
```

`run` is `run_watched` with no watcher. What stays in the shipped Mac app is the trait, an optional watcher in the
host's views, and the four calls, which are there today as calls to `scroll_tracing`: about 40 lines. The 1,500
lines that record, play and compare leave it.

`note_frame_contents` needs no hook: the script driver's frame watch, which `notebook_test_support::WatchedApp`
tells of each frame drawn, calls it, and it goes straight to the tracing in `host-driving`.

### The iPhone's scenarios

The scenario hooks act on the app's scroll view and its text input view, or show the platform's own `UITextView` in
place of the app. After the split, `host-ios` calls a watcher once, when the scene connects:

```rust
pub trait SceneWatcher {
    /// Called once the scene's views exist. Returning a view shows it in place of the app.
    fn scene_connected(&mut self, scene: AppScene) -> Option<Retained<UIView>>;
}
```

`AppScene` is a weak handle on the scene's views with the calls that need the host's own state: the input text's
contents, selection and marked range; selecting a range as the platform would; the caret's rectangle on the screen; the
text offset at a point on the screen; undo and redo; the hit kinds down a line of the view, its middle unless told; and
the child scroll views' offsets; with the `UIScrollView` itself. About seven calls. What a scenario can do on the
`UIScrollView` alone, such as `show_start` and `show_content_at`, which set its offset, moves into `host-ios-scenarios`
and leaves the host. What stays in the shipped iPhone app is the trait, `AppScene` and the one call, about 80 lines.

This is the seam least worth its cost. The 600 lines that leave are matched by a public `AppScene` that exists only
for them, a second iPhone program, and a bundle that changes which binary it takes, all of which can only be
compiled on Linux while the Mac is off limits, and the scenarios are the owner's checks of the iPhone's text input
against `UITextView`. The open questions offer to keep the hooks in `host-ios` behind a feature that only the
scenario program turns on.

### What stays and is not a hook

- **The frame log** (`NOTEBOOK_FRAME_LOG`): it measures the real program, which the speed budgets of
  `xtask/src/speed_budgets.rs` are set on, so it belongs to the shipped apps. Beside the times it writes what a run of the
  real program checks against literal values: the caret and selection told to the input method, each frame's drift,
  the sync status, and where a list drag's lifted item is drawn (`DriftLog`).
- **The control log** (`NOTEBOOK_CONTROL_LOG`): beside the frame log, it writes each control's role, label and
  place after a frame that changed them, so `livetree task end-to-end` presses the real program's controls by their
  labels, as a script does, and finds no place from the screen. It is a variable of its own because describing every
  control after each frame would weigh on the frames the speed budgets measure.
- **The launch time** (`NOTEBOOK_LAUNCH_TIME`): `livetree task end-to-end` compares the real program's screens with
  stored frames, and the note list shows a new note's time from the clock; the variable stands the app's clock still
  at the time it gives (`NotebookApp::with_clock_standing_still`), so every time the app reads, as when a note is
  made or edited, is that time however long the run takes, and changes nothing else. Saves still wait for a pause in
  typing, since that wait is counted in the host's time.
- **`HOST_WINDOW_REGION`**: the Mac's tools place the real program on the display they lease with it
  (`tools/speed-mac.sh`, `tools/first-frame-mac.sh`), so it stays in `host-macos`.
- **`WindowHost` on Linux and `ScrollerHost` on Apple**: the driven windows feed them as the platform does. They are
  the hosts' rules, not test code.

### Whether moving the driven windows copies code

It does not, with the `parts` modules above. Each driven window keeps calling the very code the real host runs:
Linux's `WindowDrawing`, `WindowHost` and the event loop's helpers, the Mac's `HostViews`, its layout pass and
drawing, its key routing and `ScrollerHost`. Only the visibility of those items changes. What the two windows have
of their own today, such as turning the caller's calls into the host's input in place of the platform's events,
moves with them and is not needed by the real host.

Two small copies exist already and are not made by the split: presenting a frame is written once in Linux's event
loop and once in its driven window (about 15 lines each, differing in what they do with a frame not presented), and
the Mac's `unmark` is a one-line function in both input files. Each can become one `parts` item during step 8.

What would copy code is moving the driven windows out without the `parts` modules, by rewriting the window, the
views and the layout pass in `host-driving`: about 600 lines on the Mac, and a driven window that no longer proves
the real host's code. This note rules that out; if exposing `parts` is not wanted, the feature below is the better
way, not a copy.

### The other way: a feature

Each test-only piece could instead stay in its platform crate behind a Cargo feature, `driven` or `scenarios`, that
only the script driver or the scenario program turns on. It needs no new public items and no seam. The shipped
programs are built with `-p notebook-desktop` and `-p notebook-ios` (`tools/build-apple-linux.sh`,
`tools/share-iphone.sh`), so they would not compile it; but `cargo build --workspace` unifies features and builds
the platform crate once with the feature for every program, the code stays in the platform's source, and a check
would have to read Cargo's features to keep it out. This note recommends crates, which `layers.toml` already
polices, for the driving and tracing, and offers the feature for the iPhone's scenarios in the open questions.

## Where the tests go

| Test file | Lines | To |
|---|---|---|
| `data_folder.rs` | 142 | `host-shared` |
| `apple_child_scroll_views.rs`, `apple_key_rule.rs`, `utf16_document.rs` | 417 | `host-apple` |
| `clipboard.rs`, `input_method.rs`, `typing.rs`, `window_host.rs`, `window_place.rs` | 1,566 | `host-linux` |
| `macos_host.rs`, `macos_keys.rs`, `macos_pasteboard.rs` (macOS only), `scroller_host_requests.rs` | 819 | `host-macos` |
| `handle_edge_scrolling.rs`, `one_present_per_commit.rs`, `refresh_rates.rs`, `scroller_host.rs`, `scroller_host_keyboard.rs`, `scroller_host_text_input.rs` | 1,047 | `host-ios` |
| `scroll_comparison.rs` | 347 | `host-driving` |
| `recording_app.rs`, `document_app.rs` | 298 | `host-test-apps`'s source |

Each crate keeps one test program, `tests/main.rs`, holding its files as modules. `host` and `host-test-apps` have
no tests: one re-exports, the other is the tests' own fixtures. `host-ios-scenarios` tests `AppBehindSheet`, which runs
on every platform, on `ScrollerHost`. The rest of it runs on iOS alone, and the `platforms` check compiles it.

The four `scroller_host*` files test `host-apple`'s `ScrollerHost` with a platform's abilities. They go to the
platform whose abilities they use, `host-ios` or `host-macos`, rather than staying in `host-apple`'s tests with a
dependency on a crate above it: they test the rules as that host runs them, through the highest seam that shows it.

## What else changes

- **`layers.toml`**: the new crates under `adapters`, `test-only` and `kit`; `notebook-ios-scenarios` under
  `tools` and in layer 6; `unsafe-folders` become `crates/host-apple/src`, `crates/host-macos/src`,
  `crates/host-ios/src`, `crates/host-driving/src/macos` and `crates/host-ios-scenarios/src`; the heavy library
  lists name `host-linux` and `host-driving` for winit, and `host-apple`, `host-macos`, `host-ios`, `host-driving`
  and `host-ios-scenarios` for the Apple bindings. A new list, `platform-crates`, names the crates where a platform
  check may appear.
- **`xtask` checks**: `platform-checks` reads `platform-crates` in place of its one constant `HOST_CRATE`;
  `platforms` also lints, for the Apple targets, the test-only crates in `platform-crates` (`host-driving`,
  `host-ios-scenarios`), which it leaves out today as it leaves out every test-only crate, so that their Apple code
  is still checked from Linux; `layers-file` reads the new list; `layer-picture` follows the new picture. xtask's
  own tests of these checks are updated with them.
- **`exceptions.txt`**: the `source-size | crates/host` line goes.
- **`docs/not-yet.md`**: the row "The `host` crate split along a concept" goes. A row is added for folding Linux's
  window parts into one `HostWindow` (above), and one for the iPhone's scenarios if the owner keeps them behind a
  feature.
- **`docs/architecture.md`**: the crate table gets a row for each new crate and `host` becomes the thin one; the
  layer picture lists them under the adapters and under "used only by tests and tools"; rules 3, 5 and 7 name the
  platform crates in place of `host`; the libraries table says "the platform crates" where it says `host`. An ADR
  records the rule behind the second and third seams: code that only test tools run lives in test-only crates, so
  the programs that ship cannot compile it.
- **Other design notes**: `driving-a-host.md`, `drawing-on-linux.md`, `scripts.md` and `host-contract.md` name the
  new crates where they name `host` or its folders. The research notes describe what was, and stay.
- **`tools/`**: `build-apple-linux.sh` gains two programs beside `ios` and `macos`: the script driver for macOS
  and the scenario program for iOS, so that both are cross-built on Linux. `bundle-ios.sh`'s usage and
  `tools/ios-scenarios/run-all.sh` and `env.sh` say the scenarios' bundle is made from `notebook-ios-scenarios`.
  `drive-mac.sh`, `compare-scrolling-mac.sh` and `speed-mac.sh` already build `-p notebook-script-driver` and do
  not change.
- **`.ltconf`**: `graphics-card-pixels` runs the renderer's crate with `-p host`; no test of `host` is in that
  profile, so `-p host` goes. Since ticket #300 it runs `-p drawing-skia`.

## The order of the moves

Each step is one commit or a few, builds and passes on its own, and is checked on Linux alone: `livetree task
verify`, which runs every check, the `platforms` check among them, that lints the Apple code for
`aarch64-apple-darwin` and `aarch64-apple-ios`; and, where a step touches Apple code, the shipped Apple programs
cross-built with `livetree task --heavy -- tools/build-apple-linux.sh macos` and `... ios`. The platform crates move
first, with the test-only code still inside them, so the `source-size` exception goes early and each later step
moves test code into its final place at once.

1. **`host-test-apps`.** Move `RecordingApp` and `DocumentApp` into it; `host`'s tests depend on it. Check: verify.
2. **`host-shared`.** Move the six shared files; `host` depends on it and re-exports what it exports today. Check:
   verify, both cross-builds.
3. **`host-apple`.** Move `apple/`; drop the doc link to `IOS_ABILITIES`; move `release_arc` and `retain_arc` into
   `ios/`; move its three test files. Check: verify, both cross-builds.
4. **`host-linux`.** Move `desktop/`, still with its driven window; `host::window` and `host::driven` re-export from
   it on Linux; move its five test files. Check: verify, and the tasks that run the real Linux program
   (`screenshot`, `drive`, `input-method`, `window-place`, `clipboard`, `end-to-end`).
5. **`host-macos`.** Move `macos/`, still with its driven window and tracing; move its four test files. Check:
   verify, the macOS cross-build, and the script driver cross-built for macOS (the new `build-apple-linux.sh`
   program).
6. **`host-ios`.** Move `ios/`, still with its scenario hooks; `apps/ios` depends on it directly; move its six test
   files. Check: verify, the iOS cross-build. After this step `host` is the thin crate, and the `source-size`
   exception and its `docs/not-yet.md` row go.
7. **The Mac's watcher.** Inside `host-macos`, turn the four tracing calls into `WindowWatcher`, implemented by the
   tracing in the same crate. Behaviour is unchanged. Check: verify, the macOS cross-builds of the app and the
   script driver.
8. **`host-driving`.** Move both driven windows, the tracing, the playing, the native reference and the trace's
   data and comparison into it; add `host_linux::parts` and `host_macos::parts`; the script driver uses
   `host-driving`; move `scroll_comparison.rs`. Check: verify, `drive` and `end-to-end` on Linux, the macOS
   cross-builds, and that the macOS app's binary holds none of the tracing's Objective-C classes
   (`HostTraceRefreshTarget`, `HostNativeReferenceDelegate`) and `cargo tree -p notebook-desktop` reaches no
   `host-driving`.
9. **`host-ios-scenarios` and `apps/ios-scenarios`.** Add `SceneWatcher` and `AppScene`; move the hooks, the
   recording and the text view reference out; move `text_input_scenario` out of `notebook-app`; `apps/ios` loses
   the scenario. Check: verify, both iOS programs cross-built, and the shipped iOS binary holds none of the
   scenario's strings, such as its verbs.
10. **The documents.** `docs/architecture.md`, the ADR, the other design notes, `tools/` and `.ltconf`, where an
    earlier step did not already need them. Check: verify.

Steps 7 to 9 change Apple code that Linux can compile but not run. Each keeps the behaviour the same by construction
(moving code, and calls through a trait in place of direct calls), and each waits for the checks on the Mac below
before it is called done.

## How the move went

Steps 1 to 8 and 10 are on the branch `phase-1-fixes-host-crate-split`, each checked on Linux as the order of the
moves says: `livetree task verify`, the tasks that run the real Linux program, and the Apple programs cross-built.
Step 9, the iPhone's scenarios, is on `phase-1-fixes-host-ios-scenarios` on top of it, kept until the scenarios
pass in the simulator; on that branch the documents describe the tree with it. Where the code made the move depart
from the note:

- **`release_arc` and `retain_arc` stay in `host-apple`**, public: `MainThreadWake` uses them as well as the iOS
  host's commit ends, so they have two users and not one.
- **The `source-size` exception went in step 1**, not step 6: once the test apps left, `host` was under 20,000
  lines, and an exception that matches nothing fails. Its row in `docs/not-yet.md` went in step 6, once the crate was
  split.
- **`platform-crates` came in step 3**, with `host-apple`, the first crate besides `host` with a platform check.
- **`host-shared` took no crate of a host's renderer.** The frame log took the renderer crate's `PreparationTimes`,
  which existed only with the graphics card feature that a host turns on, so `host-shared` built alone failed; it
  takes the two durations instead. At the split it depended on `host-contract` alone; it has since taken `drawing`,
  `part-timing`, `reactive-values` for the offer of the time a thread itself has worked (#554) and `rustix`.
- **`host-shared` has no platform check.** The two methods of the frame log that were built for Linux or macOS
  alone are built everywhere. It calls no platform library but the thread's processor clock, read through `rustix`
  on every platform a host runs on, so the crate is built and tested on every platform.
- **`host-linux` is built for Linux alone** (`#![cfg(target_os = "linux")]` on the crate), as its folder was, and
  `layers.toml` lists it among the crates that may see the Apple bindings: Cargo's graph has winit and clipboard-rs
  reach them through their code for Apple targets, which Linux never builds.
- **The watcher is set with `watch_windows`, not passed to a `run_watched`.** The native reference opens a window of
  its own in the host's own scroll view, whose scroll events and moves must reach the tracer too, so the watcher is
  set for the main thread and `run` tells it when its window opens.
- **`host_macos::parts`** holds `make_window`, `stop_application`, `host_scroll_view` (which gives the host's scroll
  view as a plain `NSScrollView`), `phase_of`, `HostViews` with its fields public and the free functions
  `lay_out_pass`, `draw_frame` and `view_size_of` as they were, and the key routing with `mouse_event` beside the
  others. The key routing needs no `AppKit`, so since #717 it alone of `parts` is built on every platform, and its
  tests run on Linux. Folding the three functions into methods of `HostViews` would have been a change of design, not
  a move.
- **`host_linux::parts`** holds the four window helpers, which moved from `event_loop.rs` into a file of their own,
  `window_parts.rs`, to keep `event_loop.rs` under 500 lines; `RunError::from_platform` is public on `RunError`.
- **`ScrollTracer`**, the watcher that records a trace, is a file of its own in `host-driving`, since
  `scroll_tracing.rs` passed 500 lines with it.
- **`host_driving::scroll_trace` re-exports `RunError`, `WindowOptions` and `ScrollEventPhase`** of `host-macos`,
  which its calls take and its entries hold, so the script driver depends on `host-driving` alone and not on `host`.
- **`host` has no test program.** Its last test file went to `host-driving`.
- **`tools/build-apple-linux.sh` takes a second argument**, the program to build, such as
  `tools/build-apple-linux.sh macos notebook-script-driver`, in place of new platform names.
- **The two small copies stay.** Presenting a frame on Linux and the Mac's `unmark` are still written twice; merging
  them is a change of the driven windows' code, which the move did not need.
- **The scene watcher has two calls, not one.** The `UITextView` reference takes the scene's place before the app's
  views are made, so the host asks `root_in_place_of_app` first and tells `app_shown` only when it shows the app.
  The trait's calls are built for iOS alone, so on every other platform it is empty and `IosOptions` still names
  it; `IosOptions` is no longer `Clone` or `PartialEq`.
- **`AppScene` has ten calls**: the scroll view, the text input document, focus, select, the caret's rectangle, the
  text offset at a point, undo or redo, the hit kinds down a line, the child scroll views' offsets and the
  window's bounds. `show_start` and `show_content_at` moved into `host-ios-scenarios`, acting on the
  `UIScrollView` and the scene's root, and left `host-ios`.
- **`IOS_BODY_TEXT_SIZE` is public on every platform**, for the `UITextView` reference.
- **`notebook-ios-scenarios` reads the scenario's three variables itself**; `notebook-app` lost
  `TextInputScenario`, `text_input_scenario` and the variables' names. `tools/bundle-ios.sh` is unchanged but for
  its comment: it puts whichever binary it is given into the bundle as `notebook-ios`.

The shipped programs were checked on Linux after step 8: `notebook-desktop` cross-built for macOS holds neither
`HostTraceRefreshTarget` nor `HostNativeReferenceDelegate`, which the script driver cross-built for macOS holds, and
`cargo tree` reaches no test-only crate from `notebook-desktop` or `notebook-ios`.

## Checks that need the Mac

Run on 21 November 2026 on the owner's M1 Mac, on the display marked for agents (the built-in display, 60 Hz, a
scale of 2), and in the simulator `livetree` leases. Each check of the split ran on `phase-1-fixes` at `b5359b8`, the
merged split. Where a result needed one to judge it, the same check ran on `d9787d8`, `phase-1-fixes` just before the
split, at the same sitting.

- **The tests on the Mac:** `cargo nextest run -p host-shared -p host-apple -p host-macos -p host-ios -p
  host-driving` ran 114 tests, every one passed, `macos_pasteboard.rs` among them.
- **`tools/drive-mac.sh`:** 115 scripts passed, 2 failed and 109 were not run, being for another host. The two
  that failed, `host-scroller-bounce` (line 15, the last input ignored) and `storage-reply-wakes-the-app` (line 20,
  the viewport offset 5339 where 5505 is expected), failed before the split too.
- **`tools/compare-scrolling-mac.sh`:** every scroll as before the split. No frame drew no blocks, the notes were
  drawn within 0.5 points of the bounce, and the frames late after input, the app's against `NSTextView`'s, were:

  | Scroll | After the split | Before the split |
  |---|---|---|
  | A trackpad drag | 17, 16 against 1 to 2 | 14 against 1 |
  | A wheel | 1 against 1 | 1 against 1 (an earlier run) |
  | Past the start | 11 against 12 | 12 against 11 (an earlier run) |
  | Past the end | 13, 13, 14 against 11 | 13, 12, 13 against 11 |
  | A drag of the scroll bar | 30 against 25 | 35 against 24 (an earlier run) |

  The trackpad drag's 14 to 17 late frames are over the budget on both sides of the split, where
  `docs/speed-measurements.md` records 1 on 19 November. The commit of 19 November measured as badly at a later sitting
  (15 to 20 against 2), so the Mac changed, not the code (`docs/speed-measurements.md`, "Scrolling on the Mac").
- **`tools/speed-mac.sh`:** within every budget, and the same as before the split. The work for one keystroke 95
  in 100 within 1.49 ms (1.48 before), a key press to its frame 99 in 100 within 18.48 ms (18.85), every key in one
  frame, saving 95 in 100 within 0.97 ms (1.40), and a later launch's cold open a median of 176.4 ms (171.4). The
  keystroke and key-to-frame numbers are higher than `docs/speed-measurements.md`'s of 19 November (0.45 and 5.99 ms) on
  both sides of the split, because the driven window's read-back of each frame became fast enough for the Mac to
  idle between keys (`docs/speed-measurements.md`, "On the Mac").
- **`tools/first-frame-mac.sh`:** not run. It refuses while a `notebook-desktop` runs, so that it never stops one
  of the owner's, and the owner's `Notebook Rust.app` was open throughout.
- **The shipped apps installed and opened** are for the owner to try by hand.

The text input scenarios ran on `phase-1-fixes-host-ios-scenarios`, with a bundle made from `notebook-ios-scenarios`,
each on the library it names, and on a bundle made from `notebook-ios` at `d9787d8`, where the hooks were still in
the app. Every result was the same on both but s17's, which the scenario's own fix changed:

- s2 to s6, s8, s9 (whose shots are looked at), s12 and s16 as expected or the same as `UITextView`.
- s1 and s7 differ from `UITextView`, the same on both: deleting by a character inside an emoji family deletes half of
  it (s1), and the hardware keyboard's moves differ (s7).
- s10 fails two checks, the same on both: a pan below the last note does not scroll, and the pull there makes no new
  note. s11 fails two, the same on both: a tap on the paper takes the selection away. Both follow from the tap on
  the top of the screen that each launch makes, which since #87 is a tap beside a note. Run again after, only s10 followed from that
  tap; s11 checked what a tap beside a note no longer does. Both scenarios were fixed, and every scenario's result
  is in `docs/research/ios-text-input.md`, "Every scenario, 21 November 2026".
- s13 to s15 the same on both: s13's handle never moved the scroll view, s14's edge scrolling went 9.6 lines a
  second against `UITextView`'s 116.2, and s15's momentum moved 1,099.7 points against 1,106.3.
- s17 failed on both as written, and passes once the scenario is fixed: the failure was the scenario's. The launch's
  tap had raised the keyboard before its own tap, so a tap below the last note showed the toolbar, as a tap beside a
  note does while editing, and left the caret; and after a full stop with no space the keyboard typed "eggs" where
  the check asked for "Eggs". Its launches now leave the keyboard down (`SCENARIO_KEYBOARD_DOWN` in `drive.sh`) and
  its check takes the letters in either case.

## Open questions

The owner decided all six as recommended on 21 November 2026.

1. **The names.** `host-shared`, `host-apple`, `host-linux`, `host-macos`, `host-ios`, `host-driving`,
   `host-ios-scenarios`, `host-test-apps` and `notebook-ios-scenarios`. Recommended as they stand; `host-linux`
   in particular over `host-desktop`, which would collide with `notebook-desktop`.
2. **The driven windows: crates or a feature.** Crates make `host_linux::parts` (about nine items) and
   `host_macos::parts` (about a dozen) public, as the seam the real host and the driven window both stand on. A
   feature makes nothing public but leaves the code in the platform's source and needs a check on features.
   Recommended: crates, which meet the owner's wish and which `layers.toml` already keeps out of the shipped apps.
3. **The iPhone's scenarios: a crate now, a feature, or later.** A crate costs a public `AppScene` of about seven
   calls, a second iPhone program and a change to how the scenario bundle is built, and cannot be run until the Mac
   is back. Recommended: the crate, as the last step (9), kept on its branch until `tools/ios-scenarios/run-all.sh`
   passes on the Mac; if the owner would rather not hold the branch, keep the hooks in `host-ios` behind a feature
   that only `apps/ios-scenarios` turns on, with a row in `docs/not-yet.md`.
4. **`apps/ios` on `host-ios` directly.** Recommended, so that `host` is only the desktop program's window. The
   other way, `host::ios` re-exporting `host-ios`, saves one line in `apps/ios` and adds a name.
5. **An ADR for test-only code.** Recommended: one record, written with step 8, that code only test tools run lives
   in test-only crates and the programs that ship cannot compile it, so that the next diagnostic is put there from
   the start.
6. **The `ScrollerHost` tests that use a platform's abilities.** Recommended: they move to `host-ios` and
   `host-macos`, whose abilities they use. The other way keeps them in `host-apple` with the abilities written out
   as literal values, which copies `IOS_ABILITIES` and `MACOS_ABILITIES` into the tests and lets them drift from
   the hosts.
