# Research

Evidence gathered before the plan was written. These reports describe other code, in that code's own words, so
their terms differ from `GLOSSARY.md`: "command" here is an edit, and "spine" is the list of note heights. A report
is a record of how something behaved or what was available. It is never a reason for a design (ADR 0001).

| Report | What it describes |
|---|---|
| `ts-editor.md` | The TypeScript editor: its data, edits, undo, geometry, input and tests. The behaviour Phase 1 matches. |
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
| `iphone-builds-without-the-mac.md` | Ticket #81: building the iPhone app on Linux with the SDK copied from the Mac, compiling on Linux and finishing in Xcode Cloud, what iOS lets a development build load, and Apple's licence words |
| `undo-steps-in-uitextview.md` | What ends an undo step in `UITextView`, read from the Phase 0 iOS experiment's reference dumps, and the rule Phase 1 takes from it |

The reports were written on 18 November 2026 and are not kept up to date. Each Phase 0 experiment adds its verdict
here.
