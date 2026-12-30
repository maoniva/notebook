# One contest decides which gesture wins

A view declares the gestures it takes, each a **recognizer**. While a finger is down, the kit asks the recognizers of
the view it is on and of those around it, and one wins: the **gesture contest**. The platform keeps its own gestures,
and its scrolling, text selection and native controls take part in the same contest. The owner decided this on 29
December 2026 (#1074). `docs/design/gestures.md` has the design, and nothing of it is built yet.

- **Why.** Today the order is written out in the kit's routing, iOS asks for one of eight kinds of place under a finger,
  and the iPhone's sheet has rules of its own. Each new pair of gestures that met needed a new case, as #988, #1010 and
  #1039 did, and #1041 is still open.
- **Why the kit's own contest and not UIKit's recognizers.** UIKit sees views, and what the kit draws is not one. Linux
  has no such recognizers, and the Mac's are others, so the same touch would end differently on each platform, and the
  test host could check none of it.
- **What stays the platform's.** Scrolling, its momentum and its bounce (ADR 0015), text selection, the sheet's drag,
  and what a native control does with a finger.

## Considered options

- **A priority number for each gesture.** Easy to write, but the numbers mean something only beside every other number,
  so each new gesture has to be placed among them all.
- **Rules between named pairs**, one waiting for another to fail, as UIKit has. Two views that know nothing of each
  other would have to name each other. It stays as the rare exception.
- **Going on with a fixed order.** It is how the faults above came about.

## Consequences

- `HitKind`, the order in `KitApp::route` and `SheetFingers` go once every gesture has moved. Whether a point is bare
  paper, which the Mac asks to move the window, stays a question of its own.
- How our contest meets UIKit's is to be shown by a prototype first. The plan is one recognizer of ours that the
  platform's scrollers wait for, and that its holds, selection and native controls compete with. If that delays
  scrolling or breaks text selection, the host goes on asking the kit whether a gesture of the platform's may begin.
  The rest of the decision holds either way.
