# The window's width after a sidebar closes

**Comes up again when:** the owner finds the window left wider than they made it after closing a sidebar that had
grown it; or a platform can shrink a window in step with a sidebar's spring without the text moving.

**The idea:** when a sidebar that made the window grow closes, the window shrinks by as much, on the same side, so
that opening and closing a sidebar leaves the window as the person sized it.

**As designed** (`docs/design/sidebars.md`, "Where the text column lies"): the window grows when a sidebar opens
with no room beside the text, and never shrinks by itself. Closing a sidebar lowers the window's least width and
leaves the window and the text where they are, as the Swift app did. The text column is centred again when the
person next resizes the window.

**For it:**

- A window that only ever grows drifts wider over a day of opening and closing sidebars on a small screen.
- After a sidebar closes in a grown window, the text column sits off centre, with the sidebar's width of paper on
  one side, until the window is resized.

**Against it:**

- The app would have to remember how much of the window's width is its own doing, through resizes by the person,
  maximising and a relaunch.
- A person who widened the window on purpose while a sidebar was open would have it taken back.
- Shrinking moves a window edge that another window or the screen's edge may be lined up with.
- On Wayland the window can shrink only on the right, so closing the notes sidebar there would move the text.
