# The first line under the status bar at a low note spacing

On the iPhone the notebook view lies under the status bar, and the first note's top margin is what brings its first
line clear of it. Since #704 that margin goes down to one line of body text, 26 pixels at the default text size, which
is less than the status bar covers. The Mac's window has the same at its top, where the title bar covers the app area.

## The question

Should the notebook view keep room above its first note, as it does below its last note for the new note control, where
the host covers the top of the app area?

At a low note spacing, and scrolled to the start of the notebook, the first line of the oldest note lies under the
status bar and its fade, or on the Mac beside the window's buttons in the title bar's band, and only a pull past the
start brings it clear.

## What was weighed

- **Leave each margin as the spec says.** It asks for one line at 0%, of every margin. Going to a note stops
  early enough to clear the covered part, and every note but the first can be scrolled clear of it, so what is left is
  the first note at the start of the notebook, the end a person seldom scrolls to. Chosen for now.
- **Room above the first note of what the host covers.** The first line would always be clear. The notebook view would
  gain blank paper at its start whose height differs by device and by how the phone is held, beside the blank paper it
  keeps already where blocks turn out shorter than their estimate.
- **Never less than the covered top in the first note's margin alone.** The first note would then stand apart from the
  others at the settings that are there to bring them together.

## Comes up again when

The owner sets a low note spacing on the iPhone and minds the oldest note's first line, or a library of one short note
is seen with its text under the status bar.
