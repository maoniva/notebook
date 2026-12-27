# A drag of the caret on iOS

Measured on 22 November 2026 in the iOS 26.5 simulator (an iPhone 17 Pro) for issue #165, which follows #87. It
covers why a quick drag of the caret in the app puts the caret back when the finger lifts, where `UITextView` leaves
it where the drag took it. The scenario is `tools/ios-scenarios/s21-caret-drag.sh`.

## What the drags show

Each drag starts on a caret placed mid-line, moves in steps of a sixtieth of a second and lifts. The places are in
the window's points: `UITextView` at its 17-point text, with its caret 311 points down, and the app at 13 points,
with its caret 210 down. "Back" means the caret ended where it started.

| Drag | `UITextView` | The app |
|---|---|---|
| 5 points right in 0.05 s | moved 4 | back |
| 10 right in 0.08 s | moved 14 | back |
| 15 right in 0.1 s | moved 14 | back |
| 20 right in 0.1 s | moved 23 | back |
| 20 right in 0.5 s | moved 23 | moved 22 |
| 40 right in 0.15 s | moved 4 | back |
| 40 right in 1 s | moved 42 | moved 42 |
| 15 left in 0.1 s | moved 18 | back |
| 30 left in 0.6 s | moved 34 | moved 27 |
| 18 down in 0.1 s | back | back |
| 12 right and 18 down in 0.12 s | moved 14 along its line | back |
| 20 right and 36 down in 0.8 s | moved 23 along its line | moved 22 along its line |
| 18 right, wavering a point up and down, in 0.2 s | moved 4 | back |
| 12 right in 0.1 s after a rest of 0.3 s | back | back |

`UITextView` keeps the caret on its own line for a drag of one or two lines down, and once in a while it also
leaves a quick drag short or puts the caret back. The app puts the caret back after every quick drag, and keeps it
after every slow one.

## Who puts the caret back

The frame log and the call stacks of `setSelectedTextRange:` show it. Here a drag 15 points to the left in 0.1 s,
from offset 404 of the input text:

1. UIKit's loupe gesture, `UIVariableDelayLoupeGesture`, begins. Through
   `-[UITextRefinementTouchBehavior textLoupeInteraction:gestureChangedWithState:…]` and
   `-[_UIKeyboardTextSelectionController selectPositionAtPoint:…]` it sets the caret to 402. The host takes it.
2. The finger lifts. The loupe gesture has ended, while UIKit's tap recognizer of the text,
   `UITextMultiTapRecognizer`, is still in Possible.
3. About 3 ms later the tap recognizer's action runs: `-[UITextSelectionInteraction _handleMultiTapGesture:]`,
   `_checkForRepeatedTap:gestureLocationOut:` and
   `tappedToPositionCursorWithGesture:atPoint:granularity:completionHandler:`. It sets the caret to 404, where the
   finger touched down.

On a slow drag the tap recognizer has already left the touch by the lift, and nothing comes after the loupe. The
host refuses nothing in a drag. Its refusal for a tap on the caret (`host_ios::CaretTap`) applies only for the first
4 points of movement, before the drag's own moves. So the platform, not the host, puts the caret back: UIKit's tap
recognizer takes the end of a quick drag for a tap.

## What was tried

The text input view returned no from `gestureRecognizerShouldBegin:` for its own gestures once the platform had moved
the selection while the finger was down. The caret still went back. The tap recognizer never leaves Possible and
sends its action from `-[UITextMultiTapRecognizer onStateUpdate:]`, so UIKit never asks the view. The owner said on
22 November 2026 that the snap back is not important and can be noted for later, so the work stopped there.

## What is left to try

- Refusing the selection that UIKit sets just after a lift, once the platform moved the selection while that finger
  was down, through the path that keeps the caret for a tap on the caret.
- Finding what fails `UITextMultiTapRecognizer` in `UITextView` and not over the host's text input view: a failure
  requirement against the loupe, perhaps, that UIKit sets up only for its own text views.
- Turning the tap recognizer off and on while the finger is down, which ends it for that touch. #988 does so for a
  flick that the strip of sidebars takes (`docs/research/ios-paged-scroll-view.md`, "Short flicks"), and the lift
  then arrives as a lift. Not tried on a drag of the caret.

## Steps to repeat

1. On Linux, make the library: `cargo run -p notebook-test-support --bin generate-library -- --text
   tools/ios-scenarios/long-note.txt --path <library>`.
2. On the Mac, build `notebook-ios-scenarios` for `aarch64-apple-ios-sim` in release and bundle it with
   `tools/bundle-ios.sh --identifier com.maoniva.notebook.scenarios`, as `ios-text-input.md` says.
3. Inside `livetree simulator run --light --wait`, with `SCENARIO_LIBRARY` set to the library, `SCENARIO_NOTE` to
   `tools/ios-scenarios/long-note.txt`, and `SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1` and `SCENARIO_STDERR` set for the
   frame log, install the bundle with `tools/ios-scenarios/scenario.sh install` and run
   `tools/ios-scenarios/s21-caret-drag.sh`. Uninstall the bundle afterwards.

The call stacks came from a temporary `eprintln!` of `+[NSThread callStackSymbols]` in the text input view's
`setSelectedTextRange:`, and the gestures' states from one in the tap watch's `touchesEnded:withEvent:`. Neither was
kept.
