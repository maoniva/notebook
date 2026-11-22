# Presenting on macOS without display sync

**Comes up again when:** a camera, or a slow-motion video of the Mac's screen with the key, can show when a frame
reaches the glass; or the scroll bar and the notes are drawn by one party, so that a frame no longer has to share a
commit with the scroll view's move.

**The idea:** the macOS host's `CAMetalLayer` presents each frame through the command buffer, with
`displaySyncEnabled` off (wgpu's `Immediate` present mode), and no longer with Core Animation's transaction.

**Measured** (`docs/research/key-to-glass.md`, 22 November 2026): with display sync on, a key reaches the glass at
the third or fourth refresh after it, and no variant of the commit made it sooner. With display sync off and no
transaction, the drawable's `presentedTime` came 4.6 ms after the submit and at any point of the refresh. On the grid
that would be the first or second refresh after the key. But a time off the grid is when the window server took the
drawable, not when the glass showed it, so the gain is not known.

**For it:**

- It may save one or two refreshes, the only lever on the Mac that might.
- The host's code changes in one place, where it makes the layer.

**Against it:**

- A frame would no longer reach the screen in the same commit as the scroll view's move, which ADR 0010 chose. The
  scroll bar and the notes could then part for a refresh while scrolling.
- It may tear, and whether it tears in a window cannot be seen without a camera either.
- The gain is unmeasured: the one clock there is says something else in this mode.
