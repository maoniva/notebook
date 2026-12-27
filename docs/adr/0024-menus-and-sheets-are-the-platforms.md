# Menus and sheets are the platform's on iOS and macOS

Where a platform has menus and sheets of its own, the app uses them: on iOS and macOS for the notebook switcher, the note
list filter menu, note rows, Note Actions, the date format and the Mac's spelling menu, and on the iPhone for a sheet that
holds the app's own views. The owner decided this on 26 December 2026, because menus that open, look and feel like the
platform's matter more to them than menus that are the same everywhere. It narrows ADR 0009 and ADR 0021: the kit stays
our own and goes on drawing every other control, the toolbar and its more menu among them, and Linux's menus.

None of it is built yet. Both prototypes the iOS half waited on are done: iOS opens its own menus from our drawn
buttons and rows (`docs/research/ios-native-menus.md`), and the sheet's findings are in
`docs/research/ios-native-sheet.md`.

- **A menu** is already described as data. The app hands that to a host that says it shows menus (ADR 0006), and hears
  what was chosen.
- **A sheet** is a native container for our own drawing. The host contract gains a second area with its own drawing,
  scrollers and input. The controls inside stay the kit's, so that they are the same as on the Mac.
  A prototype held with the keyboard down, given one rule: the sheet's own pan is refused once a finger has gone across.
  Typing in it works, but while the keyboard is up the sheet is taller, and the notebook view behind it is dimmed and
  does not scroll (`docs/research/ios-native-sheet.md`).
- **If the menus' prototype fails**, iOS keeps the kit's menus while the Mac's still go native.

## Considered options

- **The kit's menus everywhere**, as ADR 0009 chose. They are drawn in one pass with the text and can be tested without
  a screen. They do not open from their button as iOS's do.
- **A sheet drawn by the kit**, which needs no second area.
- **Native controls inside a native sheet.** Simpler to hold, but the settings would be built twice.

## Consequences

- What a native menu looks like cannot be checked in a script, only what it offers and what choosing does.
- The least iOS version becomes 17.4 if menus open by the call that does so from a press the app takes itself.
- Later parts of the app, such as transcription's dialog and viewer, can use the sheet.
- The menus' speed is measured against the kit's, and goes to the owner if it is noticeably worse.
