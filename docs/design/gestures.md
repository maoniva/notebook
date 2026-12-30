# Gestures: one contest for every touch

How a view says which gestures it takes and how one of them wins (ADR 0027). Settled with the owner on #1074. **Nothing
here is built**: `docs/design/host-contract.md`, "What lies under a point", and `docs/design/components.md`, "Events and
the focus", say what the code does now. `docs/architecture.md` defines the words.

## A recognizer

Every gesture is a recognizer behind one small interface. It is given the raw touch, as it goes down, moves, lifts and
as time passes, and answers one of three:

- **Still deciding.**
- **Mine**, which is its claim.
- **Not mine**, after which it hears no more of this touch.

The kit supplies those below. A view may bring its own, written against the same interface, for what they cannot say.

| Recognizer | Claims when |
|---|---|
| Tap, double tap | The finger lifts, near enough and soon enough |
| Hold | The finger rests for the hold's time |
| Drag, in the directions it names | The finger has gone the drag distance in one of them |
| Hold, then drag | The hold's time has passed, and the drag follows |
| Pinch | Two fingers move apart or together |
| Everything here | The finger goes down |

- **Directions and not only an axis.** A swipe of a note row one way is the row's, and the other way moves the panes.
- **Only while there is room.** A drag may name a condition, such as that the sheet's content is at its top.

## The contest

When a finger goes down, the kit gathers the recognizers of every view under it, from the innermost out.

1. A drag beats a tap or a hold once the finger has gone far enough.
2. A hold wins if its time passes first.
3. Between two drags that claim at once, the innermost view's wins.
4. The winner keeps the finger until it lifts, unless the platform takes the touch away. Every other recognizer is
   cancelled when it wins.

Two exceptions can be declared, each with its reason: **this one goes first**, and **these two run together**, as a
pinch and a pan do.

So on a list marker, a finger that moves at once scrolls and one that rests first drags the item, which is what #1041
asks for.

## The platform's gestures

The platform keeps scrolling with its momentum and bounce, text selection, the sheet's drag, the lift of a held row and
whatever a native control does with a finger. Each is in the contest as a recognizer the host answers for. A native
segmented control claims taps and drags sideways, and leaves up and down to the scroller.

**On iOS** the kit's contest is one `UIGestureRecognizer` of the host's. It is possible while the kit decides, begins
when a recognizer of ours claims, and fails when none is left. The platform's recognizers wait for it to fail. Where
nothing of ours lies under the finger it fails as the finger goes down, so plain scrolling waits for nothing.

If the prototype shows that this does not hold, the host goes on answering `gestureRecognizerShouldBegin:` by asking the
kit, which answers from the same contest. UIKit asks once, so the kit must have decided by then.

## Gesture values

The host provides them, since they are part of how a platform feels. The kit has a value for each that a platform lacks.

| Value | iOS |
|---|---|
| Drag distance | Not published by Apple. The prototype measures when a scroll view's pan begins, and ours is no greater |
| Hold's time, and how far the finger may move | 0.5 seconds and 10 points, the defaults of `UILongPressGestureRecognizer` |
| Double tap's time and distance | Measured with the prototype |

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
| Scrolling and text selection start with no delay a person notices | The same |

## How the gestures move

After the native views' spec. A script first records what each gesture does today, where none does. Then one group moves
at a time, with the old routing beside it:

1. Note rows and the panes.
2. Sliders and lists, the drag of a list item among them.
3. The platform sheet.
4. Text.

Last, `HitKind`, the fixed order in `KitApp::route` and `SheetFingers` are deleted. Behaviour changes only where this
note says so: #1041, the shared distances and the list item's hold.
