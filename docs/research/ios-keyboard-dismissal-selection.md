# What dismissing the keyboard does to a selection on iOS

Measured for #945 on 26 December 2026, in the iOS simulator on the Mac (iOS 26.5, iPhone 17 Pro, the keyboard's top at
539 of 874 points), for the ticket that ends the selection as the keyboard goes (#948).

**Question.** What do `UITextView` and Notes do with a caret, and with a selected range, its handles and its menu, when
a scroll dismisses the keyboard wholly, and part way and back?

**Verdict.**

- **Dismissed wholly, the text view stops being first responder.** That is what ends the drawing of the selection:
  caret, highlight and both handles go within a refresh of `textViewDidEndEditing`. A program that calls
  `resignFirstResponder` gets the same.
- **The selection itself is kept.** `selectedRange` still says what it said, a range as a range and a caret as a caret,
  and `textViewDidChangeSelection` is not called. It is only not drawn.
- **A tap on the text then places a caret where it falls**, makes the text view first responder and raises the
  keyboard. The kept range is not shown again.
- **A menu that was showing comes back, over nothing.** The edit menu hides while the text is dragged, and returns once
  the scrolling has stopped, though the keyboard, the highlight and the handles are gone by then. The next tap only
  closes it: the caret is not placed and the keyboard stays down. This looks like a fault of UIKit's.
- **Part way and back, the selection does not change**, whether the finger goes back up before it lifts or lets go
  while moving up: the text view stays first responder, and the range, the highlight, the handles and the caret stay
  drawn throughout. A menu that was showing hides during the drag and comes back after it. The next tap then placed a
  caret in the first case and only closed the menu in the second; each was run once, so which is usual is not known.
- **The keyboard's calls do not tell the two apart until the end.** A drag part way and back gives `WillShow` and
  `DidShow`; one that dismisses it gives `WillHide` as the finger takes it off the screen, about 30 ms before
  `DidHide` and the end of editing. Losing first responder is the clear sign.
- **`keyboardDismissMode` does not matter**: dragged off the screen, `.onDrag` leaves the same state as `.interactive`.
- **Notes could not be measured.** The simulator does not have it: the iOS 26.5 runtime holds a `MobileNotes.app` of
  translations with no program in it, and `simctl launch com.apple.mobilenotes` fails. It is left to a person with an
  iPhone (#990).

**Against the spec.** Spec #938 asks that no caret, handles, highlight or toolbar be left, and that a tap place the
caret and raise the keyboard: `UITextView` agrees, but for its menu's return. The spec turns a range into a caret that is not
drawn, where `UITextView` keeps the range undrawn. A person cannot tell these apart, as the next tap replaces either.

## Results

Each case was run once with each selection: a caret, a word selected with no menu showing, and a word double tapped,
which shows its menu.

| Keyboard | Selection | First responder | `selectedRange` | Drawn after | A tap then |
|---|---|---|---|---|---|
| Dragged off, `.interactive` | caret | no | kept | nothing | caret, keyboard up |
| | range | no | kept | nothing | caret, keyboard up |
| | range with menu | no | kept | the menu alone, once the scrolling stops | closes the menu |
| Part way and back up | caret | yes | kept | caret | moves the caret |
| | range | yes | kept | highlight and handles | places a caret |
| | range with menu | yes | kept | highlight, handles, and the menu again | places a caret |
| Let go part way, moving up | caret | yes | kept | caret | moves the caret |
| | range | yes | kept | highlight and handles | places a caret |
| | range with menu | yes | kept | highlight, handles, and the menu again | closes the menu |
| `resignFirstResponder` | caret, range, range with menu | no | kept | nothing | caret, keyboard up |
| Dragged off, `.onDrag` | caret, range | no | kept | nothing | caret, keyboard up |
| | range with menu | no | kept | the menu alone, once the scrolling stops | closes the menu |

## Method

`ios-keyboard-dismissal-selection/dismissal.m` is a `UITextView` of 80 lines that logs, whenever any of it changes at a
refresh, whether it is first responder, its selection, the keyboard's top and each caret, highlight, handle and menu
that shows, with the delegate's and the keyboard's calls. `run.sh` drives it with `idb`. On the Mac, from a checkout:

```sh
docs/research/ios-keyboard-dismissal-selection/build.sh <folder>
livetree simulator run --light --wait -- bash docs/research/ios-keyboard-dismissal-selection/run.sh <folder> \
  interactive wholly part-back part-let-go resign
livetree simulator run --light --wait -- bash docs/research/ios-keyboard-dismissal-selection/run.sh <folder> \
  onDrag wholly
```
