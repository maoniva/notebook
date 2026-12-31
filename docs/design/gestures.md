# Gestures: one contest for every touch

How a view says which gestures it takes and how one of them wins (ADR 0027). Settled with the owner on #1074, for the
spec #1159. **The contest is built and Notebook does not use it yet** (#1174). "What is built" says how far it goes. For
the gestures of Notebook, `docs/design/host-contract.md`, "What lies under a point", and `docs/design/components.md`,
"Events and the focus", say what the code does now. `docs/architecture.md` defines the words.

## What is built

A view declares its gestures with `View::gesture`: `Gesture::tap`, `double_tap`, `hold`, `drag`, `hold_then_drag`,
`everything`, `pinch`, and `recognized_by` for a recognizer of its own. A gesture's `only_while` names a condition and
`goes_first` an exception with its reason, and `View::gestures_together` declares two that run together, with theirs.
`crates/interface-kit/src/gestures/` holds the recognizers and the contest, and `KitApp` runs one for each touch that
goes down where a view declares a gesture. The page `controls gestures` of the kit's test app shows them. What the
design leaves open is settled so:

- **A tap is soon enough** while the hold's time has not passed, and near enough while the finger has not gone the drag
  distance.
- **A double tap** follows the tap before it by the time between their going down. The two need only a view in common
  whose gestures took part in both. A third tap begins anew.
- **A drag's direction** is the one the finger has gone farthest in once it has gone the drag distance that way. It is
  decided once.
- **A condition** is read as the gesture would win. One that does not hold then puts the gesture out of the contest.
- **One that goes first** wins over the others that would win at the same moment. It holds none of them up.
- **A mouse** holds nothing, and its tap has no time limit.
- **A hold that goes on as a drag** wins as the hold's time passes and not as the drag begins, so that what it lifts
  shows at once and keeps the finger whichever way that goes first.
- **A gesture follows one touch at a time.** A second finger that a drag wins while it follows the first is kept, and
  nothing is sent of it.
- **A pinch** is in the contest of each of its two fingers, which stay two contests. It measures how much farther apart
  or closer they are than when the second went down. As it wins one finger it wins the other. It ends when either lifts,
  and the finger left begins no other pinch. A finger that another gesture won is none of a pinch's.
- **A pinch holds a scroller up** only until its finger has gone the drag distance, since a second finger may never
  come. The pinch can still win after that, unless something else took the finger.
- **Of two that run together**, one that wins cancels the rest and leaves the other deciding. Both win at once where
  both claim at once.
- **A view that goes** while its touch is undecided takes its gestures with it, and a modal overlay that opens over them
  does the same. Under the overlay a gesture that had won goes on to its end, and one that runs together with it wins no
  more.
- **The older routing** takes part beside it. What a view that has not moved would take is a contestant at that view's
  place: a press that the lift would act on, a rest that opens a menu, a drag, a row's swipe and the panes' pan. A press
  sent as the finger goes down, and a view that follows the pointer, take the finger there and then. A declared gesture
  that wins cancels what the older routing had begun with that finger, and nothing of another finger's. A disabled
  button keeps its press, so the view around it does not take the tap.
- **A row's swipe and the panes' pan** win at the drag distance, so that a drag declared around them does not take the
  finger first, and begin at 12 points. The panes' pan is held back while a declared gesture may still win, so there it
  can begin later than 12, as where the finger goes at a slant. One for two fingers holds it back only until the finger
  has gone the drag distance. A finger that lifts in between leaves them the winner though neither began, and a row's
  press still acts. That goes as they move to the contest (#1178, #1179).
- **The gesture values** are the host's, or the kit's own where it has none (`GestureValuesInEffect`). A scroller that
  the kit scrolls is given no move while a declared gesture may still win. One for two fingers keeps moves
  from it only until the finger has gone the drag distance.

A host reads `App::contest_of_finger`, which says whether a gesture of the app's may still win, has won, or leaves the
finger to the platform. A pinch leaves the finger to it once that has gone the drag distance, and can still win while
the platform begins nothing. The host also reads `App::scroller_may_take_finger`, which says whether an overlay or the
toolbar keeps a finger from a scroller. It takes a finger away with `PointerPhase::Cancel`, as before. So far only the
test host asks.

## A recognizer

Every gesture is a recognizer behind one small interface. It is given the raw touch, as it goes down, moves, lifts and
as time passes, and answers one of three:

- **Still deciding.**
- **Mine**, which is its gesture claim.
- **Not mine**, after which it hears no more of this touch.

The kit supplies those below. A view may bring its own, written against the same interface, for what they cannot say
("Writing a recognizer").

| Recognizer | Claims when |
|---|---|
| Tap | The finger lifts, near enough and soon enough |
| Double tap | A second tap follows on the same view, near enough and soon enough |
| Hold | The finger rests for the hold's time |
| Drag, in the directions it names | The finger has gone the drag distance in one of them |
| Hold, then drag | The finger rests for the hold's time. The drag follows |
| Pinch | Two fingers have gone the drag distance apart or together |
| Everything here | The finger goes down |

- **Directions and not only an axis.** A swipe of a note row one way is the row's, and the other way moves the panes.
- **Only while there is room.** A drag may name a condition, such as that the sheet's content is at its top.

### Writing a recognizer

A recognizer is a type that implements the kit's `Recognizer`. `ThereAndBack` on the kit's page
(`crates/host-test-apps/src/gestures_page.rs`) is one: it knows a finger that goes down and comes back.

1. **Keep what the touch does not say.** `answer` is given a `Touch`: what it just did, where and when it went down,
   where it is now, and the gesture values. Anything else, such as that the finger has been somewhere, is a field of the
   type. Each touch gets a new recognizer, so nothing has to be reset.
2. **Answer** `StillDeciding`, `Mine` or `NotMine`. Say `NotMine` as soon as it is sure, since a scroller waits as long
   as the recognizer decides. Say it at `TouchPhase::Lifted` at the latest, where it does not claim.
3. **Take distances and times from `Touch::values`**, so that they are the platform's.
4. **If time alone can decide it**, say in `asks_again_at` when it wants to be asked though the finger rests.
5. **If it takes two fingers**, say so in `waits_for_a_second_finger`. Each finger has a recognizer, which is given the
   other as `Touch::second_finger`. The first to claim wins both.
6. **Declare it** with `Gesture::recognized_by(words, recognizer, sends)`: what a script calls it, what makes a new one,
   and the action for each moment, from `Began` as it claims to `Ended` or `Cancelled`. `only_while`, `goes_first` and
   `View::gestures_together` work on it as on the kit's.

It knows nothing of the other gestures: the contest alone settles who wins.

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
   cancelled when it wins, but for one declared to run together with it.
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

## What each gesture does today

Recorded on the test host before any gesture moved (#1173). Each row is a gesture, what can want the same finger, and
the script that shows who wins. The scripts lie in `crates/notebook-test-support/scripts/`. What only UIKit decides,
such as when its own pan begins or its loupe opens, is in the simulator's scenarios, which #1248 records. No view of
Notebook's takes a pinch.

Two rows are **to change**: a drag from a list marker (#1041), and a lifted list item that goes sideways first (#1249).
The rest stay as they are, but for the shared distances and the list item's hold.

### A finger on the notebook view

| Gesture | Can meet | Who wins | Script |
|---|---|---|---|
| The panes' sideways drag | Scrolling the notebook view | The way the finger went first, decided once at 12 | `a-finger-that-went-up-or-down-first-never-pans-the-strip` |
| The panes' sideways drag | The notebook view still scrolling, a drag from the toolbar, the keyboard floating the caret | They do, and the panes stay | `strip-refuses-a-pan-where-something-else-owns-the-finger` |
| The panes' sideways drag | A second finger | The first finger | `a-second-finger-during-a-pan-of-the-strip-leaves-it-to-the-first` |
| The panes settling | A touch | The touch holds them, and they settle on once it lifts | `strip-held-by-a-touch-and-moved-by-a-pan-no-scroller-takes` |
| The text easing down as the keyboard goes | A touch | The touch holds it, and it eases on once it lifts | `text-stays-under-the-finger-that-stops-its-easing` |
| Scrolling the notebook view | A pull past its end, which makes a note | The pull, let go 140 or more past the end | `pull-past-end-makes-note` |
| Scrolling the notebook view | A pull past its end that goes back before it is let go | Scrolling, and no note is made | `pull-back-disarms` |
| A tap on text, the platform's | A short sideways flick (#988) | The flick: it changes pane and places no caret | `a-short-flick-over-the-text-changes-pane-and-one-cancelled-part-way-does-not` |
| A drag of the selection, the platform's | The panes, scrolling | The selection, from when the platform says it drags, also after the panes moved | `a-selection-drag-reported-after-the-finger-moved-sideways-moves-no-pane` |
| A drag of the caret, the platform's | The panes (#1008) | The panes in a quick flick, the caret in a slow drag. When UIKit begins its drag is #1248's to record | `a-quick-drag-from-the-caret-pans-the-strip-and-a-slow-one-is-the-platform-s` |
| A selection handle | The panes, scrolling, a checkbox under it | The handle | `a-touch-on-a-selection-handle-moves-no-pane-and-scrolls-nothing` |
| A tap on the paper beside a note | Scrolling | Scrolling, and the selection stays | `tap-beside-notes-removes-the-selection` |
| A tap on the paper beside a note | The panes | The panes | `a-pan-of-the-strip-from-the-paper-places-no-caret` |
| A tap on the paper beside a note | A second finger | The finger that went down last | `a-second-finger-on-the-paper-takes-the-tap-from-the-first` |
| A tap on a misspelled word | Scrolling | Scrolling | `a-drag-up-or-down-from-a-misspelled-word-scrolls-the-notebook` |
| A tap on a misspelled word | The panes, the platform's hold | The panes, the platform's hold | `a-finger-on-a-misspelled-word-that-taps-nothing` |
| A hold on a note date | A tap, a finger that moves away | They do, before 500 ms | `note-date-held-with-a-finger-is-selected-and-copied` |
| A hold on a note date | Scrolling, the panes | They do, the panes also once the date is selected | `a-finger-from-a-note-date-scrolls-or-pans-the-strip` |
| **A list marker's hold and drag** | Scrolling (#1041) | **No one: the app keeps the finger and nothing scrolls. To change: the drag scrolls** | `a-quick-drag-from-a-list-marker-scrolls-nothing-on-the-iphone` |
| **A list marker's hold and drag** | The panes | The panes before the hold is up. **Once the item has lifted, the panes too if the finger goes sideways first (#1249). To change: the item keeps the finger** | `a-finger-that-goes-sideways-from-a-list-marker-pans-the-strip-even-once-its-item-lifted` |
| A list marker's hold and drag | A tap, a second finger, the platform taking the finger | They do, and a lifted item goes back | `finger-drags-list-item` |
| A tap on a checkbox | The hold of its list item | The hold, after 400 ms, and nothing is checked | `a-checkbox-tapped-with-a-finger-is-checked-and-held-lifts-its-item` |

### A finger on the toolbar and the spelling bar

| Gesture | Can meet | Who wins | Script |
|---|---|---|---|
| The toolbar row's sideways drag | A tap on a control | The drag, and nothing is pressed | `a-drag-of-the-toolbar-row-from-a-control-presses-nothing` |
| The toolbar row's sideways drag | The panes | The row | `strip-refuses-a-pan-where-something-else-owns-the-finger` |
| A drag up or down from the toolbar | Scrolling the notebook view | No one | `toolbar-pan-keeps-the-notebook-still` |
| The spelling bar's sideways drag | A tap on a choice | The drag | `the-spelling-bar-scrolls-sideways` |
| A drag from the spelling bar | The panes, scrolling the notebook view | No one but the bar's row | `a-finger-on-the-spelling-bar-scrolls-no-notebook-and-pans-no-strip` |
| A tap on a choice of the spelling bar | A finger that leaves it or is taken away | Nothing is chosen | `a-finger-that-leaves-a-choice-of-the-spelling-bar-chooses-nothing` |

### A finger on the notes sidebar

| Gesture | Can meet | Who wins | Script |
|---|---|---|---|
| A tap or a hold on a note row | Scrolling the note list | Scrolling | `a-drag-up-or-down-from-a-note-list-row-scrolls-the-list` |
| A note row's swipe to the right | Scrolling the note list | The way the finger went further | `a-drag-up-or-down-from-a-note-list-row-scrolls-the-list` |
| A note row's swipe to the right | The panes | The row | `note-list-row-swiped-past-92-deletes-its-note` |
| A drag to the left from a note row | A tap on the row | The panes, and the row is not pressed | `strip-pans-left-from-a-note-row` |
| A note row's swipe | The row's hold | Whichever began first | `a-row-s-swipe-and-its-hold-each-end-the-other-on-the-iphone` |
| A note row's swipe | A second finger | The first finger | `a-second-finger-on-the-note-list-leaves-a-swiped-row-to-the-first` |
| A hold on a note row | A tap, a finger that moves more than 10 | They do, before 500 ms | `note-list-row-held-opens-its-menu-with-a-finger` |
| A hold on a note row | The panes | The hold, once the menu is open | `strip-stays-put-under-a-row-menu-opened-by-a-held-finger` |
| A hold on a note row | Another finger resting on a menu button | Each opens in its own time, unless a menu is open | `menu-button-and-row-held-by-two-fingers-each-open-in-their-own-time-on-the-iphone` |
| A tap on a control over the note list | The row under it | The control | `sidebar-controls-of-the-iphone-take-the-taps-over-what-shows-under-them` |
| A tap on a control over the note list | Scrolling the list, the panes | Scrolling, the panes | `a-drag-from-a-control-over-the-note-list-scrolls-the-list-or-pans-the-strip` |
| A tap on New Note or the notebook switcher | The panes | The panes | `strip-new-note-and-switcher-wait-for-the-finger-to-lift` |
| A finger resting on a menu button | A tap, the panes | The rest after 150 ms, or 300 ms where the button scrolls. The panes if the finger moves first | `menu-button-held-with-a-finger-opens-the-platforms-menu-on-the-iphone` |
| A tap or a selection handle in the search field (#1010) | The kit's own press, the panes, scrolling | The platform, with the notebook scrolled too. Beside the handles a sideways drag is the panes' | `a-finger-in-the-search-field-is-the-platform-s-for-its-text-and-handles` |

### A finger on the info sidebar

| Gesture | Can meet | Who wins | Script |
|---|---|---|---|
| A tap on a header's date lines or Note Actions | Scrolling the notebook view (#1039) | Scrolling, and nothing is pressed | `strip-info-sidebar-drag-from-a-note-info-header-s-buttons-scrolls-the-notebook-view` |
| A tap on a header's date lines | The panes | The panes | `strip-date-line-pans-and-waits-for-the-finger-to-lift` |
| A tap on a control at the sidebar's foot | Scrolling the notebook view | The control keeps the finger, and nothing scrolls | `a-pan-from-an-info-sidebar-control-keeps-the-notebook-view-still-on-the-phone` |

### A finger on the platform sheet

| Gesture | Can meet | Who wins | Script |
|---|---|---|---|
| The sheet's drag down | Scrolling what it holds | Scrolling, until the content is at its top | `platform-sheet-scrolls-and-closes-by-a-drag-down-from-its-top` |
| A slider's sideways drag | Scrolling, the sheet's drag | The slider, also once the finger turns down | `platform-sheet-scrolls-and-closes-by-a-drag-down-from-its-top` |
| A drag up or down from a slider | The slider's drag | Scrolling, also once the finger turns sideways | `slider-passes-a-finger-s-upward-drag-to-the-scroll-view`, on a page of the kit's where the app makes the scrolling |
| A slider's double tap | Two single taps, by time | The double tap within the platform's time | `slider-put-at-its-default-by-a-double-tap` |
| A slider's double tap | Two single taps, by distance | The double tap up to 45 apart, where it was 40 before #1175 | `slider-put-at-its-default-by-taps-as-far-apart-as-ios-lets-a-double-tap-be` |
| A slider's double tap | Its sideways drag | The drag, if the second touch goes sideways | `slider-dragged-by-the-second-touch-of-a-double-tap` |
| A tap on a button | Scrolling | Scrolling | `platform-sheet-scrolls-and-closes-by-a-drag-down-from-its-top` |
| A tap on a menu row | Scrolling | Scrolling | `settings-pane-format-row-panned-and-tapped-with-a-finger` |
| A segmented control's tap and sideways drag, the platform's | Scrolling | Scrolling, up or down | `a-drag-from-a-segmented-control-scrolls-the-sheet-and-one-down-from-the-tick-closes-it` |
| A tap on the tick | Scrolling, the sheet's drag | They do | `a-drag-from-a-segmented-control-scrolls-the-sheet-and-one-down-from-the-tick-closes-it` |
| A sideways drag on the sheet or the note list above it | The panes, a row's swipe, tap and hold | No one | `settings-pane-in-the-iphone-s-sheet-leaves-the-note-list-only-its-scrolling` |
| A tap or a hold on the notebook view above the sheet | Scrolling the notebook view | Scrolling alone works there | `settings-pane-in-the-iphone-s-sheet-leaves-the-notebook-only-its-scrolling` |

### A finger and what lies over the page

| Gesture | Can meet | Who wins | Script |
|---|---|---|---|
| A press beside an open menu of the platform's | What lies under it | The menu closes, and nothing else happens | `menus-of-the-platforms-on-the-iphone-choose-and-close` |
| A press beside an alert of the platform's | What lies under it | The alert, which stays | `settings-pane-in-the-iphone-s-sheet-asks-before-a-reset-in-an-alert` |
| A press beside an overlay of views | What lies under it | The overlay closes, and nothing else happens | `overlay-of-views-shuts-by-a-press-outside-its-panel` |
| Scrolling in an overlay of views | The list under it | The overlay, also once the finger leaves it | `overlay-of-views-keeps-a-finger-that-leaves-its-panel` |
| A drag of a handle in an overlay of views | The list under it | The handle | `overlay-of-views-drags-a-view-inside-it` |
| A drag down from the body of the kit's panel | Scrolling the body | Scrolling, until the body is at its top | `panel-as-a-sheet-scrolls-its-body-by-a-finger` |
| A tap on Done in the kit's panel | The panel's drag | The drag, past 10 | `panel-as-a-sheet-dragged-from-done-presses-nothing` |

### The mouse and the trackpad

| Gesture | Can meet | Who wins | Script |
|---|---|---|---|
| A click on text | A drag that selects | The drag | `drag-selects` |
| A double click on text | Two clicks, a drag that selects | The double click if near and soon enough, and a drag after it selects by words | `double-click-selects-word` |
| A triple click on text | A double click, a drag that selects | The triple click if near and soon enough, and a drag after it selects by blocks | `triple-click-selects-block` |
| A Shift-click on text | A click, a double click | The Shift-click, which extends the selection each time | `shift-click-extends` |
| A click on a list marker | A drag of its list item | The drag, from 4 | `click-on-list-marker`, and `drag-list-item` for the 4 |
| A click on a checkbox | A drag of its list item | The drag, from 4, and nothing is checked | `a-mouse-dragged-from-a-checkbox-moves-its-item-and-checks-nothing` |
| A click on a note date | A double click, a drag that selects | They do, and a single click does nothing | `note-date-dragged-and-double-clicked-is-selected-and-copied` |
| A drag that selects | The other button | The drag | `a-right-click-during-a-selection-drag-leaves-the-drag-to-the-primary-button` |
| A drag of a sidebar's edge | The other button | The drag | `a-right-click-during-a-sidebar-edge-drag-leaves-the-drag-to-the-primary-button` |
| A press on a note row | The other button | The press | `a-right-click-during-a-row-press-reaches-nothing` |
| A press on a toolbar control | Leaving it before the release | Nothing is pressed | `toolbar-press-and-cancel` |
| A press on a slider | Its drag | Both: the press sets it and the drag follows, also off the bar | `slider-set-by-a-press-and-a-drag` |
| A slider's double click | Its drag | The double click, at the second press | `slider-put-at-its-default-by-a-double-click` |
| A press on a menu button | A drag onto an item | The item the button is let go over | `menu-chooses-an-item-by-a-drag-from-its-button` |
| A sideways swipe of two fingers | Scrolling the notebook view | The way the gesture went first | `sidebars-follow-a-sideways-swipe` |
| A scroll over the toolbar's row | Scrolling the notebook view | The row sideways, the notebook view up and down | `toolbar-row-scroller` |

## How the gestures move

After the native views' spec. The scripts under "What each gesture does today" came first. Now one group moves at a
time, with the old routing beside it:

1. Note rows and the panes.
2. Sliders and lists, the drag of a list item among them.
3. The platform sheet.
4. Text.

Last, `HitKind`, the fixed order in `KitApp::route` and `SheetFingers` are deleted. `App::is_bare_paper`, by which the
Mac tells whether a press may move the window, is no gesture's question: it stays, with an answer that needs no
`HitKind`. Behaviour changes only where this note says so: #1041, #1249, the shared distances and the list item's hold.
