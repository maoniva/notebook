# The app's own views inside a native sheet on iOS

Tried for ticket #965 of spec #940 on 26 December 2026, in the iOS simulator on the Mac (iOS 26.5, 402 by 874 points,
60 refreshes a second), on a small generated library.

**Question.** Can a `UISheetPresentationController` hold the app's own drawing, scrolling, controls and text input, with
the notebook view still scrolling behind it?

**Verdict: yes.** With the keyboard down every point held, once the host refuses the sheet's own pan after a finger has
gone across. Typing works too, so nothing goes to the owner as a failure, but it costs the preview: while the keyboard
is up the sheet is taller, and the notebook view behind it is dimmed and does not scroll. The sheet need not be drawn by
the kit.

| Point | Answer |
|---|---|
| One custom height, no dimming, with a layer of our drawing and one of our scrollers | Yes |
| A slider dragged with no fight over the finger | Yes, with one rule the host must add |
| Its content scrolled | Yes, as a plain `UIScrollView` in the same sheet does |
| A drag down from the content's top closes it | Yes |
| The notebook view behind scrolls while it is open | Yes, while the keyboard is down |
| Text typed in a field inside it | Yes. The sheet grows and dims the notebook view while the keyboard is up |
| The app draws nothing while the sheet moves | Yes, but for the keyboard, which changes the sheet's size as it comes and goes |

## What was built

The prototype presents a second `HostScrollView` with an app of its own over the running app: the kit's form page,
with its slider first, on a Metal layer and renderer of its own. So the drawing, scrollers, touches, hit testing and
text input inside the sheet are the iOS host's real ones. The sheet has one custom detent of 336 points, which is also
its `largestUndimmedDetentIdentifier`. A recording reads, at each refresh, where the sheet is on screen, both scrollers
and how many frames and layout passes each app had. Fingers were played with `idb`.

## Fingers

- **The scroller must be a child scroll view.** With the host's outer scroll view as the sheet's scroller, a drag down
  in scrolled content closed the sheet, because the host's rule for pans outside the notebook view's region reads the wrong
  offset when the text input scrolls with none, and so refused the pan. With the outer one not scrolling and the form in
  a `HostChildScrollView`, a finger's drag of 260 points moved the content from 335 back to 75, and the sheet stayed
  (recording `41-back-slow-600`). A
  plain `UIScrollView` did the same.
- **A slider needs one more rule.** Dragged across, it kept the finger. Dragged across and then down in one movement,
  the sheet's pan took the finger and closed the sheet: the child scroll view refuses only its own pan for a drag
  across. The prototype refused the sheet's pan too, from the moment a finger went across until the next touch.
  Then dragging the slider across and then down, across and then up, and on a slant all left the sheet and the content
  where they were, and the slider followed. An up-and-down drag that starts on the slider still scrolls the content, or
  closes the sheet from its top.
- **Closing.** Drags of 225 points down from the top, straight and slanting, closed it every time, as did both flicks
  of 175. A flick of 135 did not, tried once and only with the outer scroll view as the scroller.
- **The notebook view** scrolled behind it as it does with no sheet: 149 refreshes alone and 148 behind the sheet, none
  missed in either.
- **A tap on the notebook view reaches it**: it placed a caret, raised the keyboard over the sheet and opened a spelling
  suggestion. The app itself has to refuse everything there but the scroll.
- `presentationControllerWillDismiss` comes when a drag that could close begins, even one that then lets the sheet go
  back. Only `presentationControllerDidDismiss` says it closed.

## Typing

A tap on the field placed the caret, raised the keyboard and typed "hello", which the text input document held.

- **The sheet grows.** Its top goes from 511 to 215 in about 0.4 s: UIKit keeps the height asked for above the
  keyboard, and the sheet reaches down behind it. The app area inside grows from 355 to 651 on screen. The field stayed
  in sight, and the content scrolled with the keyboard up.
- **The notebook view dims** while the sheet is that tall, and takes no touches: a drag on it did not scroll it. Naming the
  large detent as the largest undimmed one changed nothing. Allowing the large detent as well sent the sheet to the top
  of the screen.
- **A drag down** from the content's top put the keyboard away and brought the sheet back to its height, without closing.
- **The notebook view moved too**, by 167 points, since its own host also follows the keyboard. It must not follow one that
  belongs to the sheet.

## Drawing and frames

- **The app draws nothing while the platform moves the sheet.** In one drag that closed it (`43-drag-from-top-closes`)
  the sheet changed place on 75 of the 81 refreshes, and neither app drew a frame. UIKit changes the sheet's height by
  a few points under the finger, so the host's layout pass ran 34 times and found nothing to draw.
- **The keyboard is the exception**: it resizes the sheet, and the sheet's app drew 23 or 24 frames as it rose.
  A drag down with the keyboard up resizes the sheet all the way, so there the app does draw while a finger moves the
  sheet: 65 frames over 80 refreshes, and the app behind it drew 4.

| Movement | Refreshes missed by the main thread |
|---|---|
| Opening, the first time | 11 before it is seen, 2 on the way |
| Opening, five later times | 2 of 33 each: before it is seen, but for 1 in one opening |
| Dragged closed, 9 times | 0 of 81 to 85, but for 1 of 82 in one |
| Closed by the app, 5 times | 0 |
| Content scrolled, 7 times | 0 |
| Notebook view scrolled behind it | 0 of 148 |
| Keyboard up, the first time in the program | 33 in one stop, while UIKit loads the keyboard, and 2 more; 27 in another run |
| Keyboard up, later | 5 with the large detent named as the largest undimmed one, 4 with it allowed too; not measured in the sheet as described |
| Dragged down with the keyboard up | 2 of 80 |

The first opening's stop holds the making of a renderer and the first frame's shaders. An app that shares the notebook
view's renderer, or warms the sheet up, should not have it.

## What the design note should take from it

- The sheet's view is a drawing view with child scroll views over it, not a scroll view.
- A finger that has gone across a scroller's axis belongs to the app until it lifts, for the sheet's pan too.
- The app refuses every input to the notebook view but its scroll while the sheet is open.
- The notebook view's host does not follow a keyboard that belongs to the sheet.
- Only `presentationControllerDidDismiss` means the person closed the sheet; `WillDismiss` may be taken back.
- The app draws for the sheet when the keyboard resizes it, also under a finger, and at no other move of it.
- iOS 26 floats the sheet 8 points in from the sides and scales the whole of it by 0.96, our layer with it. Text drawn at
  the screen's scale is therefore resampled, and a touch must be read in the view's own points, as UIKit gives it.
- The platform adds the home indicator's 34 points below the height asked for: 336 became 370, 355 on screen.
- The layer is opaque, so our paper hides the sheet's glass, and an app that fills no paper shows black. Since
  #973 the layer is see-through and the app fills no paper, so the glass shows.
- A finger down on it makes the whole sheet grow by about 1% while it stays, with no work of ours.

## Limits

The simulator shows neither a phone's speed nor 120 refreshes a second, and the main thread's refreshes do not show a
frame Core Animation itself missed. Not tried: selection handles, the edit menu, dictation or a hardware keyboard inside
the sheet, dark appearance, landscape, and iOS 17 and 18.

The prototype, the scripts that drove it and their recordings are on the branch `prototype/native-sheet`
(`crates/host-ios/src/sheet_prototype.rs` and `docs/research/ios-native-sheet/`), which never goes into `main`.
