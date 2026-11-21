# Scroll views take the platform's scrolling

The interface kit's scroll view takes its gestures, momentum and bounce from the platform's own scroller where the
host has one, `UIScrollView` on iOS and `NSScrollView` on macOS, laid transparent over what the app draws, and makes
its own momentum where the host has none. Everything it scrolls is still drawn by our own code, in the same pass as
the text. The owner chose this on 20 November 2026 (spec #87), and ticket #102 settled how
(`docs/design/scroll-view.md`).

This refines ADR 0009, which rejected each platform's native controls. A scroller is not a control a person sees:
it is how the platform turns a finger, a trackpad or a wheel into motion, and the app reads only where it is. What
ADR 0009 kept for our own drawing stays ours: how the row and the notebook look, drawn in one pass, and tested
without a screen against the test host's scrollers.

- **Why.** Scrolling that does not feel like the platform's is the first thing a person notices, and the platform's
  momentum on macOS is a stream of events only the system makes, so it cannot be copied. The notebook view has used
  the platform's scroller this way since Phase 0; the toolbar's row, with a drag of our own, had no momentum and
  no bounce.
- **Why one control.** With the two ways behind one scroll view, the row and the notebook each scroll the same way
  on a host, and no other part of the app talks to the host about scrolling.

## Considered options

- **Our own momentum everywhere.** One way to scroll and no host work, but not the platform's feel, and the Mac's
  momentum cannot be made from inside the app.
- **Native controls for the whole toolbar**, which ADR 0009 leaves room for. The toolbar would look different on
  each platform and could not be tested without a screen; only its scrolling needed the platform.
