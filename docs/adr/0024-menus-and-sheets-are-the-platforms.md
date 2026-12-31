# Menus and sheets are the platform's on iOS and macOS

Where a platform has menus and sheets of its own, the app uses them: on iOS and macOS for the notebook switcher, the
note list filter menu, note rows, Note Actions, the date format and the Mac's context menu, which the spelling menu
became part of (#1094), and on the iPhone for a sheet that holds the app's own views. The owner decided this on 26
December 2026, because menus that open, look and feel like the platform's matter more to them than menus that are the
same everywhere. It narrows ADR 0009 and ADR 0021: the kit stays our own and goes on drawing every other control, the
toolbar and its more menu among them, and Linux's menus.

The Mac's menus (#966, #967) and iOS's (#968), the one a held note row opens among them (#969), are built, through the
host ability `menus` (`docs/design/host-contract.md`, "Menus the platform shows"). The iPhone's menu of a misspelled
word (#961), which came after the decision, is not iOS's: iOS opens a menu over what it opens from, which hid the word.
It is a bar that looks as the toolbar does (#1087). The sheet is built (`docs/design/platform-sheet.md`), and the
settings pane lies in it on the iPhone (#973). The prototypes both were built from are in
`docs/research/ios-native-menus.md` and `docs/research/ios-native-sheet.md`.

- **A menu** is already described as data. The app hands that to a host that says it shows menus (ADR 0006), and hears
  what was chosen. Items can be a row of buttons, each a picture over a short word, as New, Rename and Delete in the
  notebook switcher's menu are on the iPhone (#1105, the owner's wish of 29 December 2026). The host's ability says
  whether its menus have such rows. Every other host, the Mac's and the kit's menus among them, lists the same
  items, without one that is greyed only to keep the row's shape.
- **A dialog** is already described as data too. On 28 December 2026 the owner asked for the app's dialogs to be the
  platform's own alerts on both platforms, those that ask for a notebook's name among them. The app hands a dialog to a
  host that says it shows alerts, as it does a menu, and hears which button was pressed and the text typed
  (`docs/design/host-contract.md`, "Alerts the platform shows"). Linux's dialogs stay the kit's. The iPhone shows the
  alerts (#1107), and so does the Mac (#1108).
- **A note's written day** is set on the iPhone in iOS's own calendar, as the owner asked on 28 December 2026 (#1097).
  An alert holds no calendar, so it has a host ability of its own: the app hands the host the day to open on and hears
  the day set (`docs/design/host-contract.md`, "Day pickers the platform shows"). The iPhone shows a `UIDatePicker` in a
  small sheet, with Cancel and Done (#1152), and the kit has no calendar in a dialog any more. The Mac and Linux keep
  the kit's calendar beside the note, which the owner chose.
- **A sheet** is a native container for our own drawing. The host contract gains a second area with its own drawing,
  scrollers and input. The controls inside stay the kit's, so that they are the same as on the Mac.
  A prototype held with the keyboard down, given one rule: the sheet's own pan is refused once a finger has gone across.
  Typing in it works, but while the keyboard is up the sheet is taller, and the notebook view behind it is dimmed and
  does not scroll (`docs/research/ios-native-sheet.md`).
- **On iOS a button's menu opens by `performPrimaryAction`**, on an empty native button over the drawn one, so the app
  keeps taking its own presses.
- **On iOS a held note list row is lifted by the platform** (#1092, December 2026), as in iOS's own apps: a
  `UIContextMenuInteraction` times the hold, raises the row, dims the list behind it, plays its haptic and opens the
  menu beside the row. The first build (#969) had set that interaction aside because it dims the screen and opens later,
  and opened a held row's menu as a button's. The dimming is what shows which note the menu is for, so the owner chose
  the lift. The host shows the platform a picture of what the app drew for the row, and the app draws the row's place
  empty while it is lifted (`docs/design/host-contract.md`, "Rows the platform lifts").

## Considered options

- **The kit's menus everywhere**, as ADR 0009 chose. They are drawn in one pass with the text and can be tested without
  a screen. They do not open from their button as iOS's do.
- **A sheet drawn by the kit**, which needs no second area.
- **Native controls inside a native sheet.** Simpler to hold, but the settings would be built twice.

## Consequences

- In an alert of the platform's Return never deletes, while in the kit's dialog it presses a focused deletion.
- What a native menu or alert looks like cannot be checked in a script, only what it offers and what
  choosing does.
- The least iOS version is 17.4, the first with `performPrimaryAction`. The prototype ran on iOS 26.5. The app
  was tried once on iOS 18.6 in the simulator, on 30 December 2026 (#1202): its menus open from their buttons, a held
  note row lifts, and an alert, the day picker and the settings pane's sheet show. 17.4 itself is still to be tried.
- Later parts of the app, such as transcription's dialog and viewer, can use the sheet.
- The menus open slower than the kit's, on the Mac (`docs/speed-measurements.md`, "The platform's menus beside the
  kit's") and in the simulator (`docs/research/ios-native-menus.md`). The owner saw the Mac's first figures, and decided
  on 28 December 2026 to use native menus and to measure their speed no further (#1078).

## Changes

- **28 December 2026: the menus' speed is settled** (#1078). It was to be measured further and put to the owner, who
  decided on the first figures ("Consequences", above).
- **29 December 2026: the controls inside a sheet may be the platform's** (#1074, ADR 0026). This record keeps them the
  kit's, so as not to build the settings twice. An adaptive component builds them once, and iOS's own segmented control
  is the first. Nor does the kit draw every other control for good: any component may gain a platform version.
- **30 December 2026: a use may ask for the kit's menu on one platform** (#1168, ADR 0026). A host that says it shows
  menus is handed each one the app wants as the platform's there, which is every menu so far.
- **30 December 2026: so may a use ask for the kit's dialog** (#1169, ADR 0026), which every use of the app's leaves as
  the platform's.
- **30 December 2026: so may a use ask for the kit's calendar in place of the day picker** (#1170, ADR 0026). The kit now
  picks, by the owner's choice above: the platform's on the iPhone and the calendar on the Mac.
- **30 December 2026: so may a use ask for the kit's panel in place of the sheet** (#1171, ADR 0026). The kit picks the
  platform's on the iPhone and the panel on the Mac and on Linux. The app leaves it at that, and only a script or a
  scenario asks for the panel on the iPhone.
