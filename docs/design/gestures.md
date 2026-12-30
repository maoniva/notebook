# Gestures: one contest for every touch

How a view says which gestures it takes and how one of them wins (ADR 0027). Settled with the owner on #1074, for the
spec #1159. **Nothing here is built**: `docs/design/host-contract.md`, "What lies under a point", and
`docs/design/components.md`, "Events and the focus", say what the code does now. `docs/architecture.md` defines the
words.

## A recognizer

Every gesture is a recognizer behind one small interface. It is given the raw touch, as it goes down, moves, lifts and
as time passes, and answers one of three:

- **Still deciding.**
- **Mine**, which is its gesture claim.
- **Not mine**, after which it hears no more of this touch.

The kit supplies those below. A view may bring its own, written against the same interface, for what they cannot say.

| Recognizer | Claims when |
|---|---|
| Tap | The finger lifts, near enough and soon enough |
| Double tap | A second tap follows on the same view, near enough and soon enough |
| Hold | The finger rests for the hold's time |
| Drag, in the directions it names | The finger has gone the drag distance in one of them |
| Hold, then drag | The hold's time has passed, and the drag follows |
| Pinch | Two fingers move apart or together |
| Everything here | The finger goes down |

- **Directions and not only an axis.** A swipe of a note row one way is the row's, and the other way moves the panes.
- **Only while there is room.** A drag may name a condition, such as that the sheet's content is at its top.

## The contest

When a finger goes down, the kit finds the topmost view at that point that takes a finger, passing over one that only
draws or only lays out, such as the fade under the status bar. It gathers that view's recognizers and those of the views
around it, from the innermost out. A view that merely lies behind takes no part, so a menu, a dialog or the toolbar
keeps a finger from the rows and the notebook under it.

A **scroller** takes part wherever its region holds the point, around the topmost view or not. An overlay or the
toolbar keeps the finger from the scrollers under it, and not from its own. The info sidebar lies beside the notebook
view in the tree and scrolls it all the same.

1. A drag beats a tap or a hold once the finger has gone far enough.
2. A hold wins if its time passes first.
3. Between two drags that claim at once, the innermost view's wins.
4. The winner keeps the finger until it lifts, unless the platform takes the touch away. Every other recognizer is
   cancelled when it wins.
5. A contest is one touch. A double tap is a second contest, in which the recognizer is told that the touch before it
   was a tap on the same view. So a single tap acts at once and never waits to see whether another follows. In the
   second contest the double tap beats that view's tap. It claims as the finger lifts, and under a mouse as the second
   press goes down.

Two exceptions can be declared, each with its reason: **this one goes first**, and **these two run together**, as a
pinch and a pan do.

So on a list marker, a finger that moves at once scrolls and one that rests first drags the item, which is what #1041
asks for.

## The platform's gestures

The platform keeps scrolling with its momentum and bounce, text selection, the sheet's drag, the lift of a held row and
whatever a native control does with a finger. Each is in the contest as a recognizer the host answers for. A native
segmented control claims taps and drags sideways, and leaves up and down to the scroller.

**On iOS** the kit's contest is one `UIGestureRecognizer` of the host's. It is possible while the kit decides, begins
when a recognizer of ours claims, and fails when none is left. How each of the platform's gestures stands to it:

- **A scroller's pan waits for it to fail**, and so does the sheet's drag. Where nothing of ours wants the finger it
  fails as the finger goes down. Under the notebook view and the sidebars lies the panes' sideways drag, so there a
  scroll waits until the finger's direction rules that drag out, which must be no later than the pan would have begun
  anyway.
- **Holds, text selection, the lift of a held row and native controls do not wait.** Most of the screen has the panes'
  drag under it, which decides nothing while a finger rests, so a hold that waited would never begin. The first to begin
  wins: when one of the platform's does, ours is cancelled, and when ours claims, theirs are.

If the prototype shows that this does not hold, the host goes on answering `gestureRecognizerShouldBegin:` by asking the
kit, which answers from the same contest. UIKit asks once, so the kit must have decided by then.

## Gesture values

The host provides them, since they are part of how a platform feels. The kit has a value for each that a platform lacks.

| Value | iOS |
|---|---|
| Drag distance | Not published by Apple. The prototype measures when a scroll view's pan begins, and ours is no greater |
| Hold's time, and how far the finger may move | 0.5 seconds and 10 points, the defaults of `UILongPressGestureRecognizer` |
| Double tap's time | `Preferences::double_click_interval`, which the host gives already and which stays where it is |
| Double tap's distance | The kit's 40 points, until the prototype has measured iOS's |

A view that needs another value says why. The distances of 6, 8, 10 and 12 points that the code has for a finger become
the one, and the hold on a list item goes from 0.4 seconds to the platform's.

## Mouse and trackpad

A mouse uses the same declarations. A press goes straight to the innermost view that takes it, since a mouse seldom
leaves a doubt, and a drag starts by the mouse's own, shorter distance. Scrolling with a wheel or a trackpad stays as it
is.

## Testing

The test host has stand-ins for the platform's gestures, and a script can expect who won a touch and who was cancelled.
Only UIKit's side of the contest needs the simulator.

## What the prototype shows first

| Test, in the iPhone's simulator | If it fails |
|---|---|
| A drag sideways on the native segmented control moves it, and one up or down that starts on it scrolls the settings | The host asks the kit whether a gesture may begin |
| Scrolling starts with no delay a person notices, over the panes too, where the sideways drag has to be ruled out first | The same |
| Over the panes, a hold on text selects and a held note row lifts | The same |

## How the gestures move

After the native views' spec. A script first records what each gesture does today, where none does. Then one group moves
at a time, with the old routing beside it:

1. Note rows and the panes.
2. Sliders and lists, the drag of a list item among them.
3. The platform sheet.
4. Text.

Last, `HitKind`, the fixed order in `KitApp::route` and `SheetFingers` are deleted. `App::is_bare_paper`, by which the
Mac tells whether a press may move the window, is no gesture's question: it stays, with an answer that needs no
`HitKind`. Behaviour changes only where this note says so: #1041, the shared distances and the list item's hold.
