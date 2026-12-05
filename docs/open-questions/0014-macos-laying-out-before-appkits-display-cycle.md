# Laying out on macOS before AppKit's display cycle

**Comes up again when:** the owner types or scrolls in the Mac app on a display other than the main one, at another
rate, and minds a stutter; or the macOS host takes a wheel's scroll from `NSScrollView` and moves the scroll view
itself.

**What was found** (#501, 5 December 2026, `docs/speed-measurements.md`, "The Mac's frame budgets and cold opens with
Skia", and "A key press to its frame without the read-back, and the trace's wheel clicks"): on the owner's Mac the main
display, the owner's own, runs at 75 Hz and the display marked for agents at 60 Hz. A display link made for a window on
the 60 Hz display reports that display's refreshes, 16.67 ms apart, but its callbacks come on the 75 Hz display's beat,
13.33 ms apart, from 0 to 13 ms after their refresh. AppKit's display cycle, in which the macOS host's layout pass draws
the app's frame and in which `NSScrollView` applies a wheel's scroll, runs on the same beat. A key or a wheel click that
arrives between two beats waits for the next one, as shown by a timer standing in for a person's input, not by a
person's own: played from a timer 1 ms after each refresh, a key's frame was drawn 3 to 16 ms after the key, and 109 to
124 of 334 to 348 refreshes that wanted a frame got none scrolling the notebook view, against 1 to 25 of about 310 with
the input played at the display link's callback, inside the cycle. On a Mac with one display, or with the window on the
main display, the beat and the refresh are one.

**The idea:** after the app has taken a key, lay the content view out at once (`layoutSubtreeIfNeeded`), or from a run
loop observer just before Core Animation's commit, as `host_ios::TypingTurn` does on iOS, so the key's frame does not
wait for the display cycle.

**For it:**

- A key's frame would be drawn in the key's turn, up to 13 ms sooner on a window off the main display.
- The iOS host does the same and keeps the frame and the scroll view's move in one commit.

**Against it:**

- It helps typing alone: `NSScrollView` applies a wheel's or a trackpad's scroll in the display cycle, and the frame
  follows the scroll view's move, so scrolling keeps the wait unless the host moves the scroll view itself.
- In November 2026, on the same Mac, AppKit laid a key's frame out in the key's turn and laying out at once changed
  nothing (`docs/research/key-to-glass.md`); what changed since, macOS 26 or the second display, is not known.
- The window server shows the frame at a 60 Hz refresh at the soonest 16 ms after the present, so a frame drawn sooner
  can still reach the glass at the same refresh.
