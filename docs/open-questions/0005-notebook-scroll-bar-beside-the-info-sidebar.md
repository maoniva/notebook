# The notebook's scroll bar beside the info sidebar

**Comes up again when:** the owner sees the platform's scroll bar at the far edge of the open info sidebar on the
Mac and wants it beside the text; or the interface kit draws scroll bars of its own, which
`docs/design/scroll-view.md` leaves to the platform.

**Settled for the iPhone:** on 28 December 2026 the owner chose the screen's right edge for the bar with the info sidebar
open, shown while the notebook or the info sidebar is scrolled, and a bar that slides away to the right with the notebook
view as the note list comes in (#1088, `docs/design/sidebars.md`). The question is open for the Mac alone.

**The idea:** the notebook's scroller covers only the text column, or the column and what lies left of the info
sidebar, so that the platform draws its scroll bar where the text ends and not at the window's right edge.

**As designed** (`docs/design/sidebars.md`, "The info sidebar follows the notebook view"): the notebook's scroller
covers the whole app area, as it has since Phase 1. The info sidebar has no scroller of its own, so a wheel, a
trackpad or a finger over it scrolls the notebook with the platform's own momentum, and its headers are drawn from
the same offset in the same frame. The scroll bar is the platform's, drawn at the right edge of the scroller's
region, which is the right edge of the window.

**For it:**

- A scroll bar belongs beside what it scrolls. With the info sidebar open it is up to 500 pixels from the text.
- The Swift app's editor had its scroll bar at the edge of its own column.

**Against it:**

- A scroller that stops at the info sidebar no longer takes a wheel over the sidebar. The app would get those
  events as scrolling no scroller took, and would have to move the notebook's scroller itself, event by event,
  without the platform's momentum or bounce, which ADR 0015 chose to keep.
- The headers scroll with the notes, so the sidebar is part of the same scrolled surface, and a bar at its far edge
  is at the edge of what moves.
- On macOS the bar shows only while scrolling, for most people's settings.
- On the iPhone the owner asked for the bar at the far edge.
