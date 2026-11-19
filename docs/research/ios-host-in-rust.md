# The iOS host in Rust

Verdict of the Phase 0 experiment in ticket #10, run on the Mac in the iOS simulator on 19 November 2026.

**Question.** Can the iOS host be written in Rust and pass the prototype's text input scenarios, or does a small
Swift layer have to stay?

## Verdict

**The host can be written in Rust. No Swift has to stay.** The whole app, from `main` through the scene delegate,
the view controller, the scroll view, the `CAMetalLayer` view and the view that conforms to `UITextInput`, was
written in Rust with objc2. It was built by `cargo` alone, with no Xcode project, no Swift file and no
Objective-C file, and it passed the prototype's text input scenarios exactly as the prototype's Swift host did:

| Scenario | Dumps equal to `UITextView` | The prototype's Swift host (step 4b) |
|---|---|---|
| s1 typing, Return, joins, emoji and flag deletion | 9 of 9 | 9 of 9 |
| s2 autocorrect, double space, capitals, smart quotes | 6 of 6 | 6 of 6 |
| s3 suggestion bar and the revert offer | 5 of 5 | 5 of 5 |
| s4 undo and redo, including an autocorrection | 10 of 10 | 10 of 10 |
| s5 Japanese Romaji | 6 of 6 | 6 of 6 |
| s5 Japanese Kana | 3 of 3 | 3 of 3 |
| s6 Chinese Pinyin, with a segment chosen at a time | 7 of 7 | 7 of 7 |
| s7 hardware keys, with Shift, Option and Command chords | 15 of 16 | 15 of 16 |

A dump compares the whole text, the selection and the marked range against the `UITextView` reference at that step.
The one difference in s7 is `cmd-undo`, the prototype's known difference: `UITextView` keeps one undo step across
arrow keys, and the prototype's core ends a typing step on any change of a collapsed selection
(`docs/research/prototype.md`, step 2). The Rust host gives the same wrong result, dump for dump, as the Swift host,
because the rule lives in the shared core and not in the host. It is a question for the editor in Phase 1, not for
the host's language.

So the platform layer the architecture already names, "AppKit and UIKit through objc2, written in Rust" in `host`
(`docs/architecture.md`), holds for iOS as far as text input goes.

## What was built

Throwaway code under `/var/tmp/notebook-rust/ticket-10/`, never merged. The owner asked for it to be kept for Phase 1
to read, so the host, the copied core and the scenario scripts are on the branch `experiments/ios-host-in-rust`. It is a port of the prototype's Swift
host, limited to what the text input scenarios use, linked against the prototype's own core (`nb_core`, copied
unchanged except for its manifest) so that the only thing that differs from the prototype is the host's language.

| File | Lines | What it ports |
|---|---|---|
| `content_view.rs` | 684 | `EditorContentView`: `UIView` + `UIKeyInput` + `UITextInput`, `UITextInteraction(.editable)`, the selection display fix on focus, the `inputDelegate` brackets, an `NSUndoManager` mirroring the core's undo groups, cut, copy, paste, select all, bold |
| `positions.rs` | 189 | `UITextPosition`, `UITextRange` and `UITextSelectionRect` subclasses, with value equality and hashes |
| `tokenizer.rs` | 191 | `UITextInputStringTokenizer` subclass with the line rules that must advance at soft line ends |
| `controller.rs` | 342 | the view controller, a `CAMetalLayer` view with `presentsWithTransaction`, a `UIScrollView` subclass that renders from `layoutSubviews`, the keyboard spacer on `keyboardLayoutGuide`, caret reveal |
| `reference.rs` | 122 | the `UITextView` reference, with the same note as an attributed string |
| `inspection.rs` | 223 | the scenario hooks: Darwin notifications (`notify_register_dispatch` on the main queue) and `state.json` |
| `main.rs`, `core.rs`, `strings.rs` | 237 | `UIApplication::main`, the app and scene delegates, a thin wrapper over the core's functions |

That is 1,988 lines of Rust against about 2,000 lines of Swift product host in the prototype, which also covered
the pill, spelling, menus and accessibility.

The app was assembled by a short shell script: the `cargo` binary, a hand-written `Info.plist` (with
`UILaunchScreen` and a scene manifest naming the Rust class `NBSceneDelegate`) and `codesign --sign -`. The bundle
was 9.2 MB and links only system frameworks.

### What was not ported

The scenarios do not touch these, so this experiment does not prove them. Each one is an Objective-C API that
objc2-ui-kit 0.3.2 binds (checked in its generated sources):

- the pill with a real `UIPasteControl` (`UIPasteControl.rs`)
- the long-press menu and the custom edit menu: `UIEditMenuInteraction`, `UIEditMenuConfiguration`,
  `editMenuForTextRange:suggestedActions:` and `UIAction` with a handler block (`UIEditMenuInteraction.rs`,
  `UITextInput.rs`, `UIAction.rs`)
- spelling through `UITextChecker` (`UITextChecker.rs`)
- `UIAccessibilityReadingContent` and the cheap `accessibilityValue` (`UIAccessibility.rs`)
- the animated caret reveal and the `CADisplayLink` frame clock (`CADisplayLink.rs` in objc2-quartz-core)

One API the prototype used is missing from the bindings: `registerForTraitChanges:withHandler:`, which the Swift
host used to follow dark mode. It can still be called through `msg_send!`, or replaced by overriding
`traitCollectionDidChange:`.

## Why Swift is not needed

Everything the Swift host did is Objective-C runtime work: subclassing UIKit classes, conforming to protocols,
overriding methods and calling `super`, passing blocks, and weak references. objc2's `define_class!` does all of
these:

- `#[unsafe(super(UIView, UIResponder, NSObject))]` with `unsafe impl UITextInput for …` registers a class that
  UIKit treats as a text input. `UITextInteraction` attached to it gave the caret, selection, loupe and keyboard
  exactly as with the Swift class.
- Subclasses of `UITextPosition`, `UITextRange`, `UITextSelectionRect` and `UITextInputStringTokenizer` carry Rust
  data as ivars and override `isEqual:`, `hash`, `start`, `end` and the tokenizer methods, calling `super` through
  `msg_send![super(self), …]`.
- `NSUndoManager::registerUndoWithTarget_handler` takes a `block2::RcBlock` that holds a `Weak` of the view.
- `UIApplication::main(None, Some(delegate class name), mtm)` starts the app. The scene delegate is found by its
  Objective-C class name in `Info.plist`.

Rust keeps one thing Swift checks for you at compile time and objc2 checks at run time: the selector names and
type encodings of overridden methods. objc2 verifies them when the class is registered, so a wrong one stops the
app at launch rather than misbehaving later (`docs/research/apple-check-from-linux.md` found the same).

## Traps hit, for whoever writes the real host

1. **Methods inside `define_class!` are not ordinary Rust methods.** A method that returns `Retained` has its body
   wrapped, so `?` and an early `return` fail to compile, and one method cannot call another as `self.other()`.
   The pattern that works: each Objective-C method is one line that calls a plain Rust method in a separate
   `impl` block.
2. **A subclass must restate `NSObjectProtocol`** (`unsafe impl NSObjectProtocol for X {}`) before it can declare a
   protocol that extends it, such as `UITextInputTokenizer`, even when the superclass already conforms.
3. **Some UIKit calls are `unsafe` in the bindings** for no visible reason: `UIPasteboard` `string`, `setString`
   and `hasStrings`, `UITraitCollection::userInterfaceStyle`, `UITextInteraction::setTextInput`,
   `UITextView::setTypingAttributes`. The real host needs a `// SAFETY:` note for each.
4. **objc2-ui-kit's default features link frameworks the app does not use**: CloudKit, CoreData, CoreLocation,
   UserNotifications, CoreImage and CoreVideo appeared in `otool -L`. The real host should turn default features off
   and name the ones it needs, since every linked framework costs launch time.
5. **`UITextView::selectedRange` is deprecated in the iOS 26 SDK bindings.** It still works.
6. **The simulator needs the patched wgpu-hal**, as in the prototype (`docs/research/prototype.md`, hack 1). It is a
   renderer matter, not a host one.
7. **`livetree task` on the Mac needs a git work tree**, so the throwaway folder was made one with `git init`
   and nothing was committed in it.

## Versions

| Part | Version |
|---|---|
| macOS | 26.6.2 (25G83), on an M1 |
| Xcode | 26.6 (17F113), used only for its SDK, linker and `simctl` |
| Simulator | `nb2-rustproto2`, iPhone 13 mini, iOS 26.5 (23F77) |
| Rust | 1.98.0 (88d9e12ae 2026-08-18), the Mac's installed toolchain, target `aarch64-apple-ios-sim` |
| objc2 | 0.6.5, with block2 0.6.2, dispatch2 0.3.1 |
| objc2-ui-kit, objc2-foundation, objc2-quartz-core, objc2-core-foundation | 0.3.2, default features |
| Renderer (from the prototype's core) | vello 0.12.0, wgpu 30.0.2 with the patched wgpu-hal, parley 0.13.0 |
| Scenario driver | the prototype's scripts (`drive.sh`, `hid.sh`, `scenario.sh`, `compare.sh`, `s1`…`s7`) with idb |

The release build from an empty target folder took 60 seconds and 1.0 GB of build output.

## Steps to repeat

1. Copy the prototype's core into a new folder beside a `host` crate, in one workspace with
   `[patch.crates-io] wgpu-hal = { path = "patched-wgpu-hal" }`. The patch is the prototype's `sed` on
   `src/metal/adapter.rs` of wgpu-hal 30.0.2. The type check also runs on Linux:
   `livetree task --heavy -- cargo check --manifest-path …/Cargo.toml --target aarch64-apple-ios-sim`.
2. On the Mac: `IPHONEOS_DEPLOYMENT_TARGET=17.0 livetree task --heavy -- cargo build --release --target
   aarch64-apple-ios-sim`, then the bundle script (binary, `Info.plist`, `codesign --force --sign -`).
3. Copy the prototype's scenario scripts, change the bundle identifier, the app path and the notification prefix,
   and run `s1-typing.sh` … `s7-hardware.sh` under `livetree task --requires-display`. Each scenario runs the
   `UITextView` reference and then the Rust host, and `compare.sh` prints a line per dump.

The scenario offsets are the prototype's unchanged, including those that land inside a word (offset 983 falls in
"own|ed"). The prototype's step 4b ran the same offsets, so the two runs compare like with like.

The app used the identifier `com.avinoam.notebook-rust.ios-host-experiment` and was removed from the simulator
afterwards.

## Sources

- The prototype's Swift host, which the Rust host ports: `ios/Sources/*.swift` in the prototype folder named in
  `docs/research/prototype.md`, and its step 4b scenario results in `/var/tmp/nb2-rust-ios-2/step4b/` on Linux.
- objc2's `define_class!` rules: `objc2-0.6.5/src/macros/define_class.rs` and `examples/hello_world_app.rs` in the
  cargo registry.
- The UIKit bindings: `objc2-ui-kit-0.3.2/src/generated/` (`UITextInput.rs` for the protocol and the tokenizer,
  `UIInteraction.rs`, `UITextInteraction.rs`, `UITextSelectionDisplayInteraction.rs`), and `src/application.rs`
  for `UIApplication::main`.
- `NSUndoManager::registerUndoWithTarget_handler`: `objc2-foundation-0.3.2/src/generated/NSUndoManager.rs`.
- The results of this run: `compare.txt` in each scenario folder under `/var/tmp/notebook-rust/ticket-10/results/`
  on Linux.
