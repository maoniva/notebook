# Native menus from the app's own buttons and rows, on iOS

A throwaway prototype, run on 26 December 2026 for ticket #964, to answer whether iOS can open its own menu from a
button the app draws and takes the press of itself, and from a held row (#940, ADR 0024).

## Verdict

| Question | Answer |
|---|---|
| **Buttons:** does `performPrimaryAction` open a menu from a press the app takes itself? | **Yes.** An empty `UIButton` that takes no touches lies over the drawn button and holds the menu. The app calls `performPrimaryAction` on it, when the finger goes down or when it lifts. No native button has to take the press. |
| **Rows:** does `UIContextMenuInteraction` work beside the swipe and the list's scroll? | **Yes, but it dims the whole screen** and, after the first opening, shows its menu about 220 ms later than the kit does. |
| **Rows, another way:** can the app time the hold itself and open the menu as a button's? | **Yes, and this is the better one.** Nothing dims, and after the first opening it comes 15 to 35 ms later than the kit's at the same hold. The menu opens to the right of the finger and mostly above it. |
| Is it as fast as the kit's menu? | **No.** After the finger lifts, the menu is first seen about 140 ms later against the kit's 45 ms, and the main thread misses 3 refreshes at each opening against the kit's none. The first opening in a launch takes longer with either. Opening as the finger goes down, as `UIButton` does, hands the menu over 59 to 70 ms after that, about when a quick tap lifts. |

Buttons are built so. Rows are not since #1092: a held row is lifted by `UIContextMenuInteraction`, dimming and all, as the
owner wished ("The row lifted by iOS", below).

The owner decided on 28 December 2026 to use native menus and to measure their speed no further (#1078).

## What ran

The real app, not a copy of it: the scenarios app built from `spec-interface-fixes`, on a generated library of 24
notes, in the iPhone 17 Pro simulator on iOS 26.5 (Xcode 26.6, 60 Hz) on the Mac (macOS 26.6.2). A library loaded into
it with `DYLD_INSERT_LIBRARIES` puts itself in front of the touches the host's views take, so the drawing, the press,
the swipe and the list are the app's own. Touches were sent with `tools/ios-scenarios/hid.sh`. The menus opened from:

- **kit**: the app as it is.
- **action**: the drawn button of the note list filter menu. The app gets the press and shows it held. When the finger
  lifts, the probe cancels the app's press and calls `performPrimaryAction` on a `UIButton` over the drawn one, whose
  `pointInside:` answers no.
- **native**: the same `UIButton` taking the touch itself, as in a platform view slot.
- **rows**: a `UIContextMenuInteraction` on the note list's scroll view, with a clear preview 2 points wide at the
  finger.
- **hold**: a finger still for 450 ms, just ahead of the kit's own 500, then `performPrimaryAction` on a button 2
  points wide put where the finger is.
- **action, down**: as **action**, but as the finger goes down.

The native menus held stand-in items: three to tick, a submenu, a greyed one and a deletion. The kit's were the app's
own. The code is on the branch `prototype/native-menus`, not merged.

## Buttons

![The kit's menu, then the native one from the drawn button, then the native one from a button with a glyph of its own](ios-native-menus/buttons.png)

The rows of the picture are the kit's menu, **action**, and **action** with a glyph in the `UIButton` in place of the
drawn one.

- **Where it opens.** From the button: it appears just under it, grows, and settles over it, with its top and right
  edges on the button's (the button at 346, 74, 44 × 44; the menu from 140 to 390 across, 74 to 367 down). The kit's
  opens below its button and leaves it in sight.
- **How it looks beside the drawn button.** The menu is iOS 26's glass, in the system font. The drawn glyph stays
  where it is and shows blurred through the menu's top edge, as the notebook's title does. With a glyph of its own in
  the `UIButton`, the glyph melts into the menu, as a native button's does. To look the same, the app would leave out
  its drawn glyph while the menu is open, or give the host the glyph.
- **Ticks, the submenu, the greyed item and the deletion in red** are as the platform draws them. Choosing an item, in
  the submenu too, answers which. A tap outside closes the menu and does not reach the app.
- **Hearing that it closed**: `contextMenuInteraction:willEndForConfiguration:animator:`, overridden in a subclass of
  `UIButton` for a button's menu and answered by the interaction's delegate for a row's, comes each time a menu
  closes. After a choice it comes just after the item's own handler, so when no handler ran before it, nothing was
  chosen.
- **Pressing and sliding to an item in one go works**, also when the app calls `performPrimaryAction` as the finger
  goes down: UIKit cancels the app's touch and follows the finger itself. In the log of a finger held for 0.7 s and
  slid to Created, the app's view gets `touchesCancelled:` 93 ms after the finger went down, and Created is chosen
  when it lifts. The app must take that cancel as the end of its press.

## Rows

![The kit's menu on a held row, UIContextMenuInteraction, and performPrimaryAction at the finger](ios-native-menus/rows.png)

The picture shows **kit**, **rows** and **hold**, with a ring added where the finger was held, at 150, 320.

| | kit | rows | hold |
|---|---|---|---|
| A quick swipe right on a row | asks to delete | asks to delete | asks to delete |
| A swipe after 0.3 s of holding still | asks to delete | asks to delete, and no menu opens | asks to delete |
| A scroll that starts after 0.3 s of holding still | scrolls | scrolls, and no menu opens | scrolls |
| A drag once the menu is open | scrolls the list under the menu | goes to the menu, and the list stays | goes to the menu, and the list stays |
| Sliding to an item and letting go | not tried | chooses it | chooses it |
| What it does to the screen | nothing | dims all of it | nothing |
| Where the menu opens | at the finger | below the finger, to its right | to the right of the finger, mostly above it |

- The clear preview kept any large preview away but not the dimming. We found no public setting for the dimming.
- The interaction asks for its menu about 150 ms after the finger goes down, before it is known to be a hold, and
  cancels the app's touch at about 430 ms, before the kit's 500 ms are up. The app's own hold never fires beside it.
- The interaction knows nothing of what the app has over the list: it opened a menu over the app's delete dialog. The
  host would have to ask the app at each press. With **hold** the app decides, as it does now.

## Speed

Six openings one after another in one launch. From the finger to the menu handed to the system: for the native menus,
the end of the run loop's turn that committed the menu, and for the kit's the second frame presented, the first in
which its menu is not clear. A button's time is from the finger lifting, except those of **native** and **action,
down**, which open as the finger goes down and are timed from there. A row's is from the finger going down.

| | First opening | The next five | Refreshes missed, first | Refreshes missed, next five |
|---|---|---|---|---|
| Button, kit | 92 ms | 22 to 29 ms | 4 | 0 |
| Button, action | 209 ms | 50 to 61 ms | 12 | 3 each |
| Button, action, down | 163 ms | 59 to 70 ms | 9 | 3 or 4 |
| Button, native | 178 ms | 93 to 104 ms | 7 | 2 or 3 |
| Row, kit | 574 ms | 546 to 553 ms | 2 | 0 or 1 |
| Row, rows | 869 ms | 761 to 783 ms | 11 | 1 to 4 |
| Row, hold | 594 ms | 512 to 537 ms | 6 | 1 to 3 |

- **hold** fired 50 ms before the kit's hold does, so at the same hold it is about 15 to 35 ms later than the kit
  after the first opening.
- The refreshes are those a `CADisplayLink` on the main thread missed in the 700 ms after the finger's event, or after
  450 ms of a held row. The system draws the native menu's animation outside the app, so a missed one stops the app's
  own drawing and not the menu: a film of six openings has no gap over 22 ms while the menu grows, for either menu.
- **The first opening varies a lot** from launch to launch. A second run of the kit's took 443 ms and missed 25
  refreshes, and a second of **action** 113 ms and 7, so one launch says only that a first opening is slower. The next
  five were 32 to 38 ms and 48 to 57 ms in those runs.
- `performPrimaryAction` itself takes 35 to 39 ms, and 166 ms the first time. An earlier run on the same code had 20
  to 25 ms and 127 ms, with 2 refreshes missed, so the Mac's other work moves these numbers.
- Closing missed no refreshes for **action**, **native** and **hold**, 1 or 2 for **rows**, and 0 or 1 for the kit's.
- **On film**, in a run of its own in which the menus of **action** were handed over 60 to 98 ms after the finger
  lifted, from the finger lifting (300 ms after the held look appears) to the first sight of the menu: 127 to 155 ms
  for **action** and 23 to 68 ms for the kit's. The native menu takes until about 610 ms to settle whole, and the
  kit's 160 to 300 ms. Its items can be read well before it settles.

## What the build should take from it

- The host makes an empty `UIButton` for each opening, puts it over the anchor the app gives, sets its menu, calls
  `performPrimaryAction`, and takes it away once the menu has left the screen: one kept for every menu let a menu fly in
  from the last one (#1086, below). The app keeps its own press.
- Open a button's menu under the finger still down, once it has rested as long as `UIButton` waits: 150 ms, or 300 ms
  on a button that scrolls (#1086, below). It gives pressing and sliding, and the finger's own time on the glass covers
  part of the wait.
- The first opening in a launch costs more, about 60 to 160 ms for **action**. Whether that can be paid ahead of time
  is not known.

## How long iOS's own buttons wait

Measured on 29 December 2026 for #1086, in the iPhone 17 Pro simulator on iOS 26.5, with a small app of its own that holds
three plain `UIButton`s with a menu as their primary action: one on a plain view, one in a scroll view, and one in a
scroll view with `delaysContentTouches` off. From the finger's touch to `willDisplayMenu`, two runs each:

| | On a plain view | In a scroll view | In a scroll view that delays no touches |
|---|---|---|---|
| Looks pressed | 5, 16 ms | 160, 167 ms | 3, 10 ms |
| Held still, the menu displays | 177, 168 ms | 311, 318 ms | 307, 311 ms |
| Tapped, lifted after 54 to 75 ms | 1 ms after the lift | 1 to 3 ms after it | 2 to 3 ms after it |
| Dragged after 30 ms | no menu | no menu | no menu |
| Dragged after 150 ms | a menu | no menu | no menu |

So iOS waits 150 ms, and 300 ms where the finger may be about to scroll, and not at all for a tap. The app does the same with
its own press and `performPrimaryAction` (`docs/design/components.md`, "The menu row"), and the finger slides on into the
menu and chooses by lifting. No native button takes the touch, so the strip's pan and the scrollers keep theirs. On
films of the screen, from the button looking pressed until its menu was seen, with a finger held still:

| Waits 150 ms | | Waits 300 ms | |
|---|---|---|---|
| plain `UIButton` | 397, 323 ms | plain `UIButton`, in a scroll view | 495, 510 ms |
| note list filter button | 343 ms | Note Actions | 487 ms |
| notebook switcher | 270 ms | | |

`tools/ios-scenarios/s55-menu-button-held.sh` films the app's. It also slides the finger on from each of the four buttons to an
item, which lifting there chooses; a slide from Note Actions scrolls no notebook.

## A menu that flew in from the last one

The host first kept one empty button for every menu, as this note advised. Filmed on 29 December 2026 for #1086, the
switcher's menu opened 0.1 s after a tap closed the filter's came out of the filter's, shrinking in the top right corner, and
crossed the screen to the foot, and the filter's likewise from the foot. Opened once the other had wholly gone, each grew from its own
button. With a button for each opening, taken away once its menu has gone, each grows from its own either way
(`tools/ios-scenarios/s53-menus-grow-from-their-buttons.sh`).

## The row lifted by iOS

Found on 28 and 29 December 2026 while building #1092, in the iPhone 17 Pro simulator on iOS 26.5, from films of the
screen and a log of the interaction's calls.

![A row, the marked row, both in dark, a row of Recently Deleted and a search hit, each lifted](ios-native-menus/lifted-rows.png)

- **The order of the calls.** The configuration is asked for about 150 ms after the finger goes down, and the highlight
  preview some 20 ms later. The action provider is called about 570 ms after the configuration, as the menu opens. As it
  closes come `willEndForConfiguration`, the dismissal preview in the same moment, and the animator's completion about
  1 s later. For a finger lifted before the menu, `willEndForConfiguration` comes with an animator whose completion runs
  at once, and neither the action provider nor the dismissal preview is asked for.
  When the action provider gives no menu, `willEndForConfiguration` and its completion come at once too, within 2 ms,
  and the row is back in the list as it was.
- **What UIKit can lift.** A preview over a view with a Metal layer lifts blank: UIKit copies nothing of it. A view outside
  the hierarchy fades in place of rising. Until the menu opens UIKit raises the view itself, so one behind the app's drawing does
  not show rising. An image view that lies over the row in the hierarchy lifts as it looks.
- **What UIKit shows follows the view's container.** Moving the superview of the previewed view moves the lifted row on its way
  back, so it lands on its row while the strip or the list still moves.
- **The way back.** On a tap outside, UIKit empties the lifted row in the first frame of the way back, whether the dismissal preview
  is the first preview, a new one of the same view, or one of another view, and the new preview fades in from nothing. So the row was
  without its text for a frame or two. An empty view as the target, over the row that the app draws again at once, never loses the text.
- **After a choice** the source view, once it is over the app's drawing, covers a dialog the choice opened for up to 1 s. Put behind
  the app's drawing as the menu closes, it does not show, and UIKit's copy fades in about 0.1 s.
- **A tap on the lifted row** closes the menu, and so does a tap beside it. **Going to another app** closes nothing: the
  menu and the row were still up on the way back, so the host closes them as the app goes to the background.

`tools/ios-scenarios/s51-held-note-list-row.sh` checks and films the app's.

## What it did not test

- A real phone, whose speed and haptics differ. The simulator's numbers compare the ways with each other and are not
  the phone's.
- iOS 17.4 to 18. Every run was on iOS 26.5, and the menu's look and its growing out of the button are that version's.
- An Appearance mode that is dark while the system's is light, which the menu would have to be told of.
- **action, down** on film, so when its menu is first seen is not known.
- A menu opened from inside the host's own call into the app.
