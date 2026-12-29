# Going to a note with the keyboard up

Going to a note shows as much of it as fits between what the platform covers at the top and at the foot of the viewport
(#1084, `docs/design/settings.md`, "Note spacing"). An on-screen keyboard is not counted as covering the foot.

## The question

Should the room a note is shown in end at the top of the on-screen keyboard while it is up?

A note opened with the keyboard up and staying up can end under it, though more of the note would show if the viewport
went further.

## What was weighed

- **Leave the keyboard out.** A pan to the note list lowers the keyboard on the iPhone, so a note is mostly gone to
  with none showing. Counting a keyboard that is about to go would scroll a note's top margin away for nothing. Chosen
  for now.
- **Count the keyboard.** The note would show better where the keyboard stays. The app would have to know whether it is
  staying, or move the viewport again once it goes.

## Comes up again when

The owner opens a note with the keyboard up and minds its end lying under it, or a touch screen shows the note list and
the keyboard together, as an iPad's could.
