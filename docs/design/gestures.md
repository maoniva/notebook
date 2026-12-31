# Gestures: one contest for every touch

How a view says which gestures it takes and how one of them wins (ADR 0027). Settled with the owner on #1074, for the
spec #1159. **The contest is built and Notebook does not use it yet** (#1174). "What is built" says how far it goes. For
the gestures of Notebook, `docs/design/host-contract.md`, "What lies under a point", and `docs/design/components.md`,
"Events and the focus", say what the code does now. `docs/architecture.md` defines the words.

## What is built

A view declares its gestures with `View::gesture`: `Gesture::tap`, `double_tap`, `hold` and `drag`, whose `only_while`
names a condition and `goes_first` an exception with its reason. `crates/interface-kit/src/gestures/` holds the
recognizers and the contest, and `KitApp` runs one for each touch that goes down where a view declares a gesture. The
page `controls gestures` of the kit's test app shows them. What the design leaves open is settled so:

- **A tap is soon enough** while the hold's time has not passed, and near enough while the finger has not gone the drag
  distance.
- **A double tap** follows the tap before it by the time between their going down. The two need only a view in common
  whose gestures took part in both. A third tap begins anew.
- **A drag's direction** is the one the finger has gone farthest in once it has gone the drag distance that way. It is
  decided once.
- **A condition** is read as the gesture would win. One that does not hold then puts the gesture out of the contest.
- **One that goes first** wins over the others that would win at the same moment. It holds none of them up.
- **A mouse** holds nothing, and its tap has no time limit.
- **A view that goes** while its touch is undecided takes its gestures with it, and a modal overlay that opens over them
  does the same.
- **The older routing** takes part beside it. What a view that has not moved would take is a contestant at that view's
  place: a press that the lift would act on, a rest that opens a menu, a drag, a row's swipe and the panes' pan. A press
  sent as the finger goes down, and a view that follows the pointer, take the finger there and then. A declared gesture
  that wins cancels what the older routing had begun with that finger, and nothing of another finger's. A disabled
  button keeps its press, so the view around it does not take the tap.
- **A row's swipe and the panes' pan** win at the drag distance, so that a drag declared around them does not take the
  finger first, and begin at 12 points as before. A finger that lifts in between leaves them the winner though neither
  began, and a row's press still acts. That goes as they move to the contest (#1178, #1179).
- **The gesture values** are the host's, or the kit's own where it has none (`GestureValuesInEffect`). A scroller that the
  kit scrolls is given no move while a declared gesture may still win.

A host reads `App::contest_of_finger`, which says whether a gesture of the app's may still win, has won, or leaves the
finger to the platform, and `App::scroller_may_take_finger`, which says whether an overlay or the toolbar keeps a finger
from a scroller. It takes a finger away with `PointerPhase::Cancel`, as before. So far only the test host asks.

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
segmented control claims taps and drags sideways, and leaves up and down to the scroller. UIKit's own does not leave
them, so the host's subclass of it lets a scroll view's pan begin when the finger goes up or down, and no other pan.

**On iOS** the kit's contest is one `UIGestureRecognizer` of the host's. It is possible while the kit decides, begins
when a recognizer of ours claims, and fails when none is left. How each of the platform's gestures stands to it:

- **A scroller's pan waits for it to fail**, and so does the sheet's drag. Where nothing of ours wants the finger it
  fails as the finger goes down. Under the notebook view and the sidebars lies the panes' sideways drag, so there a
  scroll waits until the finger's direction rules that drag out, which must be no later than the pan would have begun
  anyway.
- **Holds, text selection, the lift of a held row and native controls do not wait.** Most of the screen has the panes'
  drag under it, which decides nothing while a finger rests, so a hold that waited would never begin. The first to begin
  wins: when one of the platform's does, ours is cancelled, and when ours claims, theirs are.

A prototype showed that this holds (`docs/research/ios-native-views-and-gestures.md`): scrolling began as soon as
without the contest, and holds that waited for it did not begin until the finger had lifted.

## Gesture values

The host provides them, since they are part of how a platform feels. The kit has a value for each that a platform lacks.

| Value | iOS |
|---|---|
| Drag distance | 10 points, where a scroll view's pan was measured to begin. A greater one delays scrolling |
| Hold's time, and how far the finger may move | 0.5 seconds and 10 points, the defaults of `UILongPressGestureRecognizer` |
| Double tap's time | `Preferences::double_click_interval`, which the host gives already and which stays where it is |
| Double tap's distance | 45 points, as measured: iOS takes two taps that far apart, and not 50 |

`HostState::gesture_values` holds them for a finger and for a mouse (`docs/design/host-contract.md`, "`GestureValues`"),
and the kit's `GestureValuesInEffect` puts its own in for each that the host lacks. The contest
and a slider's double tap take them. The gestures of the older routing take them as each moves to the contest.

A view that needs another value says why. The distances of 6, 8, 10 and 12 points that the code has for a finger become
the one, and the hold on a list item goes from 0.4 seconds to the platform's.

## Mouse and trackpad

A mouse uses the same declarations. A press goes straight to the innermost view that takes it, since a mouse seldom
leaves a doubt, and a drag starts by the mouse's own, shorter distance. Scrolling with a wheel or a trackpad stays as it
is.

## Testing

The test host has stand-ins for the platform's gestures: a scroller's pan, which waits for the app's contest, and a hold
and a sideways drag, which do not. A script can expect who won a touch and who was cancelled, which are all that were
still in the contest as the winning moment came (`docs/design/scripts.md`, `expect touch won by`).
Only UIKit's side of the contest needs the simulator.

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
