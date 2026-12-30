# Research

Evidence gathered before the plan was written. These reports describe other code, in that code's own words, so
their terms differ from `GLOSSARY.md`: "command" here is an edit, and "spine" is the list of note heights. A report
is a record of how something behaved or what was available. It is never a reason for a design (ADR 0001).

| Report | What it describes |
|---|---|
| `ts-editor.md` | The TypeScript editor: its data, edits, undo, geometry, input and tests. The behaviour Phase 1 matches. |
| `ts-editor-test-cases.md` | Each case of the TypeScript editor's tests a Phase 1 ticket names, and the script or test that covers it here, or why it was not ported. |
| `old-app-library.md` | The Swift app around its editor: notes list, notebooks, search and settings |
| `old-app-sync-transcription.md` | How the old apps synced and turned photographs into notes |
| `prototype.md` | The Rust prototype for iOS: what it proved about layout, drawing and text input |
| `rust-stack.md` | A survey of Rust libraries for text, drawing, windows and storage, with versions, on 18 November 2026 |
| `wordcraft-style-build.md` | How two large Rust apps are structured, and what keeps Rust builds fast |
| `fonts-without-system-scan.md` | Phase 0 verdict: laying out with only the bundled Inter files, what launch costs, and where a fallback font plugs in |
| `linux-text-input.md` | Phase 0 verdict: what winit delivers from an input method on Wayland and X11, and what it cannot express of a document the platform queries |
| `apple-check-from-linux.md` | Verdict: Apple host code passes `cargo check` and clippy for macOS and iOS on Linux, without linking |
| `renderer-cold-open.md` | Phase 0 verdict: where the time goes from process start to the first frame on Linux for vello, vello_gpu and vello_cpu, and a cold open budget |
| `ios-host-in-rust.md` | Phase 0 verdict: the iOS host written in Rust with objc2 passes the prototype's text input scenarios, and no Swift has to stay |
| `macos-scrolling.md` | Phase 1, ticket #74: scroll traces of the macOS host beside `NSTextView`, and what makes its frames late |
| `ios-text-input.md` | Phase 1, ticket #54: the editor's text input in the iOS simulator against `UITextView`, scenario by scenario, and every difference |
| `iphone-builds-without-the-mac.md` | Ticket #81: the two paths to iPhone builds without the Mac building them: everything on Linux, or compiling on Linux and finishing in Xcode Cloud |
| `undo-steps-in-uitextview.md` | What ends an undo step in `UITextView`, read from the Phase 0 iOS experiment's reference dumps, and the rule Phase 1 took from it, since replaced |
| `scroll-view-prototype.md` | Ticket #102: a sideways scroller over the notebook's on iOS and macOS, which pans each takes, whether its moves draw in the same commit, and moving its region every frame |
| `edge-scrolling.md` | Ticket #105: how fast `NSTextView` and `UITextView` scroll while a selection is dragged past an edge, who scrolls on the iPhone, and how the app compares |
| `iphone-scroll-smoothness.md` | Why the iPhone's scrolling jumped as it slowed down: the notes drawn at whole points, measured against `UITextView` per refresh and on video, before and after drawing them at device pixels |
| `macos-context-menu-fade.md` | How an AppKit context menu appears (whole at once) and fades out (240 ms, a cubic ease-out), measured for the toolbar's fade |
| `key-to-glass.md` | Issue #87: where the time goes from a key to the refresh its frame reaches the glass on, on the Mac, in the iOS simulator and on Linux, and what was tried to bring it to the very next refresh |
| `ios-edit-menu-animation.md` | How iOS's edit menu grows in and shrinks away (springs from and to a scale of 0.2 about the edge facing the selection, 380 and 450 ms), measured for the toolbar's motion with a finger |
| `ios-edit-menu-placement.md` | How far iOS's edit menu floats from the selection (15 points, above or below, over a word, several lines or a caret) and which side it takes, measured for the toolbar's place with a finger |
| `ios-space-bar-caret.md` | Issue #87: what the keyboard calls while the space bar is held and dragged, the floating caret `UITextView` draws in reply, and why the app's caret jumps |
| `cloudflare-free-plan.md` | Ticket #144: yes, the sync Worker runs within Cloudflare's free plan, with the rows each request reads and writes, a first upload and an ordinary day worked out, the owner's deploying steps, and the Rust crates for HTTPS and the WebSocket without an async runtime |
| `apple-synced-keychain.md` | Ticket #145: whether the Mac and iPhone apps can share the library key through iCloud Keychain with the signing they have (iPhone yes, ad hoc Mac no), what the Mac would need, and the host ability's calls |

The reports were written on 18 November 2026 and are not kept up to date. Each Phase 0 experiment adds its verdict
here.
| `emoji.md` | Issue #87: how emoji looked before, how Core Text sizes Apple Color Emoji beside text (measured at 341 sizes), the rule the app takes from it, and every difference left against `NSTextView` and `UITextView` |
| `ios-caret-drag.md` | Issue #165: why a quick drag of the caret on the iPhone puts it back when the finger lifts (UIKit's tap recognizer takes the lift for a tap), measured against `UITextView` |
| `ios-native-menus.md` | Ticket #964: yes, iOS opens its own menu from a button the app draws and takes the press of itself, and from a held row, with how each looks, what a swipe and a scroll do beside it, its speed against the kit's, and what UIKit does as it lifts a row |
| `ios-paged-scroll-view.md` | Issues #513 and #945: how a paged `UIScrollView` chooses its page on letting go and how it settles, as read and then as measured beside the strip: a next page from about 300 points a second, one spring at every speed, and why a short flick springs the strip back |
| `ios-keyboard-dismissal-selection.md` | Issue #945: what `UITextView` does with a caret, a range, its handles and its menu when a scroll dismisses the keyboard wholly, or part way and back |
| `appearance-settings-in-text-layout.md` | Which of the Swift app's appearance settings this app's text layout and drawing can honour, and at what cost, read on 22 November 2026 |
| `macos-window-edge-and-system-font.md` | How an empty toolbar changes a Mac window's corners and moves its buttons, how its bright edge and buttons fade, and where the system font's files are, tried on macOS 26.6 |
| `ios-selection-handles.md` | Issue #947: how far around each end of a selection `UITextView` lets a finger take hold of its handle, for the place where the app leaves the finger to it |
| `spelling.md` | Issue #711: iOS draws no red underline in the app's text view but offers suggestions at a tap, what the Mac's and the iPhone's spell checkers answer and how fast, and which of the person's settings they report |
| `ios-native-views-and-gestures.md` | Ticket #1160: yes, iOS's segmented control lies among our drawing in the scrolling settings and one gesture contest settles with UIKit's gestures, with the override the control needs, the distances of a pan and a double tap, and how many surfaces a frame can have |
| `ios-native-sheet.md` | Ticket #965: yes, a native sheet on iOS holds the app's own drawing, scroller, slider and text field with the notebook view scrolling behind it, if the host refuses the sheet's own pan once a finger has gone across; and how the keyboard makes it taller and dims what is behind |
