# Scripts

The format of a script, the text file of input and actions that is run against `notebook-app` on the test host
(`docs/architecture.md`, "Words this document uses"). Most of Phase 1's behaviour is tested as scripts, and every
ticket extends this one format with the steps and expectations it needs. The runner lives in
`notebook-test-support`.

## Where scripts live and how they run

- A script is a file `crates/notebook-test-support/scripts/<name>.script`. Its name says what it shows, in plain
  words joined by hyphens, such as `scroll-small-library`.
- The test program of `notebook-test-support` runs every script there as a test of its own, named after the file
  with hyphens turned into underscores (`scripts::scroll_small_library`). The crate's build script lists the folder,
  so a new script needs no Rust: `livetree task test -- scroll_small_library` runs one.
- A stored image of a frame is `scripts/stored-images/<name>.png`, and no two scripts share one, so that writing
  them anew never races between scripts (`tests/stored_images.rs` fails when two do). How a frame is compared with
  it, and how it is written anew, is under "Stored images" below, and what the script says in literals beside it is
  under "What the frame drew".
- Each run makes a new library file under `/var/tmp/notebook-rust/worktrees/<worktree>/scripts/`, so scripts never
  share a library. A run that passes removes it; one that fails keeps it and says where.
- The runner's own tests, in `tests/runner.rs`, run scripts written in the test and check how they fail.
- The same scripts run against the real program through the script driver, `notebook-script-driver`, which drives a
  real window of the Linux host (`docs/design/driving-a-host.md`); on macOS it runs none until the native host offers
  a driven window. `livetree task drive` runs every script on Linux under a virtual screen, and `livetree task drive
  -- <name> ...` runs the ones named. A script whose host abilities are another platform's is not run there, and nor
  is a script with a step only the test host can take, such as `appearance changes to dark`, `window grows never`,
  `window enters full screen` or `platform starts dragging the selection`, nor a script whose scene asks for `reduced
  motion` or names a `time zone` other than UTC, since a real window's platform decides those itself, nor one whose
  scene says `test host only`. A script on a page of the kit's controls and a script of several devices run only on
  the test host too; `run_script_on` says which of the two passed a script over, and `drive` reports a script of
  several devices with its own reason. A script that is not run says so in its scene: with another platform's `host`,
  `controls`, `devices`, `reduced motion`, a `time zone`, or, when only a step stands in the way, `test host only`.
  `drive` fails naming a script that is not run and does not say so, and `precheck` checks the same without running
  any when a script changes. Each script's saved frames, frame log and report go to
  `/var/tmp/notebook-rust/worktrees/<worktree>/driven/<time>-<process>/<name>/`, a folder of its own for each run of
  `drive`.

## Scripts that count instructions

A script `crates/notebook-test-support/instruction-counts/<interaction>.script` counts the instructions of one user
interaction, such as `typing-a-key`, for `cargo xtask instruction-counts` (`docs/tasks.md`). It is a script of this
format that sets up the interaction, marks where the count starts with `count instructions from here`, or with the
scene line `instructions counted from launch`, takes the interaction, and expects what shows it was taken. The count
starts a second after the setup and each counted step ends 100 ms after its work, so that what other threads go on to
do is always on the same side of it (ADR 0025). The runner takes each counted step inside `counted_step`, whose start
and end Callgrind dumps at, so a count holds what every thread did in those steps, the storage thread's work and the
test host's own work among them, such as laying out a frame's slots and checking the selection a typed key replaces. It
holds none of the setup before, of an `expect` step, of finding the control or the place a pointer step names, of
making the remote change a step sends, or of the runner's own checks of a frame a `refresh` or `force frame` drew,
which follow the count. A script that counts runs with the graph's check switch off from before its launch, so no frame
works its derived values out again to check them, as the app that ships does not; every other script runs with it on.
Each step after the mark is a step of its own there. A script on a page of the kit's controls counts the same way, from
a `count instructions from here`, such as `opening-an-overlay-of-views`. The test program and the script driver do not
run this folder; `instruction-counts` runs each script and fails when one does not pass.

## The shape of a script

A script is lines of words. A blank line is skipped, and so is a line whose first character, after any spaces, is
`#`: a script explains itself in such lines, because a script is not code. Spaces at the start of a line are
ignored, so the blocks of a note can be indented under it. Words are separated by spaces, and a comma is a word of
its own; text in double quotes is one word, in which `\"` is a quote, `\\` a backslash, `\n` a line break, `\r` a carriage return and `\t` a tab.

The first lines set the scene, and every other line is a step. The scene is complete at the first step, and the
host starts the app there, at host time zero:

| Line | Meaning |
|---|---|
| `library <recipe>` | Open a new copy of the generated library made from the recipe, such as `library small`, or `library notebooks` for three notebooks of short notes, "Journal", "Recipes" and "Work" |
| `library empty` | Open a new library file that holds no notebook, as on a first launch |
| `library file <name>` | Open a copy of a saved library file of an earlier version, `crates/notebook-store-sqlite/tests/library-files/<name>.sqlite`, such as `library file version-15`, which the app upgrades at launch as it would a person's. Its notes and blocks have their names once the app has read them, and the runner refuses `launch again with the viewport anchor saved at ...` on it and a scene of several devices (`docs/not-yet.md`). |
| `note`, then block lines | Open a library written in the script instead (below) |
| `notebook "<name>"` | Start a notebook of a library written in the script: the `note` lines after it are its notes (below) |
| `host linux desktop`, `host macos desktop`, `host ios`, `host ios without haptics`, `host ios leaving scrolling to the app`, `host macos desktop signed for the keychain` | The host abilities and preferences the test host reports, as that platform's host reports them; `ios without haptics` is iOS's with `haptics: NotPlayed`, as the iOS host reports so far; plain `ios` leaves the menus, the alerts and the day picker to the kit, where the iPhone's host reports them the platform's, which the `showing` lines below say, and it has a stand-in for the platform's segmented control; `ios leaving scrolling to the app` is iOS's with `scrolling: AppMomentum`, as a platform with a touch screen and no scrollers of its own would report, which no host is yet; `macos desktop signed for the keychain` is macOS's with `secrets: Shared`, as a Mac app signed with a profile reports them, since the unsigned one keeps no secrets and so syncs nothing. After any of them, `with a spell checker` reports `spell_checker: FindsAndReplaces`, as the Mac's does, and `that finds misspelled words` reports `FindsAndSuggests`, as iOS's does, such as `host linux desktop with a spell checker`; without either it is `None`. At the end, `showing the platform's menus` reports `menus: Platform`, as the Mac's does, or on `ios` `PlatformWithButtonRows` and `held_rows: LiftedByPlatform`, as the iPhone's does, such as `host macos desktop showing the platform's menus`. `showing the platform's menus and alerts` reports `alerts: Platform` beside it, so that the kit's dialogs are alerts of the platform's ("Alerts of the platform's"). `showing the platform's menus and alerts and day picker` reports `day_pickers: Platform` beside both ("The day picker of the platform's"). `looking text up`, the last of all, reports `text_look_up: Panel`, as the Mac's does; the driven window reports `None`. Without either `showing` the kit draws the menus, as in the driven window on the Mac ("Menus of the platform's"). Only the test host can. Several hosts separated by commas, such as `host linux desktop, macos desktop`, run the script once under each, in order, on a new library each time; a failure then names the host it failed under, as in `on macos desktop: expected ...`. A script whose values differ between hosts is a script for each host, the one for a host but Linux named after it, as `arrow-keys-by-line` and `arrow-keys-by-line-on-macos`, where the Mac's title bar band moves the viewport offsets. `macos desktop` reports the band of 66 the title bar covers at the top and the window's own buttons where the macOS host reports them for its window with an empty toolbar, at 19 19, 60 by 14, so the sidebars' buttons sit level with them, the notes sidebar's at 87 13 (`docs/design/sidebars.md`, "The buttons"); `linux desktop` and `ios` report no window buttons. |
| `reduced motion` | The host's preferences ask for less motion (`Preferences::reduce_motion`) from the launch, as the platform's accessibility setting does; without it they do not. Only the test host can set it: the script driver passes over a script with this line, since a real window's platform reports its own setting. |
| `settings in our panel` | On an iPhone the app shows its settings in the kit's panel in place of the platform's sheet (`docs/design/native-views.md`, "Where the platform has no lookalike"); without it the platform's sheet shows there. Only the test host has an iPhone's abilities, so the script driver, which runs no script with `host ios`, never meets it |
| `time zone <zone>` | The host's preferences give the zone (`Preferences::time_zone`) from the launch: `UTC`, or an IANA name such as `America/New_York` or `Asia/Tokyo`, read from the machine's zone file of that name under `/usr/share/zoneinfo` through `host-shared`'s reader. A name with no file fails the script and names the zone. Without it the zone is UTC. In a scene of several devices it is every device's. Only the test host can set it: the script driver passes over a script whose line names a zone other than UTC, since a driven window's zone is UTC. |
| `gesture value <pointer> drag distance <n>`, `gesture value <pointer> hold time <n> ms`, `gesture value <pointer> hold movement <n>`, `gesture value <pointer> double tap distance <n>` | The host gives this value for the pointer, `finger` or `mouse`, in place of its platform's (`docs/design/host-contract.md`, "`GestureValues`"), such as `gesture value finger double tap distance 20`. Distances are in pixels. A scene names each value of a pointer once. The contest on the page `gestures` takes them all but the mouse's hold, which it has none of, and a slider's double tap takes its own; no other gesture does yet (`docs/not-yet.md`). Only the test host can set it: the script driver passes over a script with this line. |
| `test host only` | Only the test host runs the script, and the script driver passes it over and says so: for a script with a step only the test host can take, such as a finger's touch, which has to have this line when its `host` is one the Linux window runs, and take it out once the driven window takes the step; and for a script that takes too long on a real window, such as `scroll-large-library-to-start`, whose 7,941 frames took 200 s of `drive` on the software driver. A script beside such a long one runs a part of the same on the real program, such as `scroll-large-library-part-way`, so `drive` still covers the behaviour. |
| `instructions counted from launch` | A script of `instruction-counts` (below) counts from the launch: making the app and opening its host, and every step after but the expectations. Other runs take the line as no line. |
| `app area <width> by <height>`, `app area <width> by <height> at scale <n>` | The size of the app area in pixels, at a scale of 1 or of `n` device pixels to a pixel, such as 3 for an iPhone |
| `launched at <yyyy-mm-dd> <hh:mm:ss>` | The wall clock time, in UTC, that the program passes to the app at launch |
| `default text size <n>`, `default text size of the app` | The platform's size of body text the settings read in place of the host's (`SettingsDeviceFacts::body_text_size`), which a library and a notebook with no text size of their own lay out at, and which the key for the default text size goes back to by clearing the value: `n` pixels, or the app's own default |
| `blocks laid out in a frame <n>`, `blocks laid out in a frame of the app` | How many blocks that came from storage the app lays out in one frame, nearest the viewport first: `n`, or the app's own amount |
| `sidebars at first launch of the app`, `sidebars at first launch closed` | Which sidebars open when the library file holds none the device kept: the app's own, the notes sidebar alone on the desktop, or none |
| `system font stand-in` | The host names files of the platform's own font (`docs/design/host-contract.md`, "The platform's own font"): copies of the bundled EB Garamond's two files, in the script's own folder, which stand in for it. Without the line the host names none, as on Linux, and the labels and text in the system's font are Inter |
| `devices <name> <name> ...` | Two to four devices, by name, such as `devices A B`, each its own app on the test host with a library file and key of its own, all syncing with one in-memory server (`docs/design/sync.md`, "Testing"). The devices' key stores share their library keys, as iCloud Keychain does. The first device's library is the one the scene names: before its app launches, it starts a library and pushes it there; each other device joins that library and pulls it into a new library file before its own app launches, so every device starts with the same library, synced. With `apart` after the names, as in `devices A B apart`, each device starts with the scene's library, a key store of its own and no library, and syncs nothing before its app launches, so each starts a library of its own at its first round, until `library keys reach every device`. Every step then names its device with `on`, or is a step of several devices below. The script runs on the test host only: the script driver passes it over. |
| `host of <device> <host>`, `app area of <device> <w> by <h>` | In a scene of several devices, that device reports another host, or has another app area, than the scene's `host` and `app area` lines give the rest, such as `host of Mac macos desktop signed for the keychain`. The app area takes `at scale <s>` as the scene's does. Each is given once for a device, and one for a device the scene does not name is refused |
| `sync engine scripted` | The app of a script of one device syncs through an engine the script plays, with no engine and no server behind it: the engine takes every message the app sends and sends only what `sync engine sends status` and `remote change puts note <n> block <m> text "<text>"` say. Without it, `devices` or a step that sends a remote change, the app holds no sync engine. Its steps run on the test host only |
| `setting <name> <value>`, `setting <name> <value> changed at <time>` | The library's value of a setting, stored in the library file before launch: a whole number, text in quotes, or `cleared`, such as `setting font "system"`. `<name>` is a setting's stored name (`docs/design/settings.md`, "The settings"). A synced value is given the time, or the launch time when the line names none, written `<yyyy-mm-dd> <hh:mm:ss>` in UTC, with `.mmm` after it for milliseconds. A setting on this device alone, such as `text_size`, gets a device value, which holds no time, so the runner refuses one there |
| `setting <name> of notebook "<notebook>" <value>`, `... changed at <time>` | The same for a notebook's own value, such as `setting text_size of notebook "Work" 24` |
| `setting <name> kept on this device` | The flag that keeps the setting on this device, over the values the lines before it stored; the lines after it store device values |

A `setting` line stores what `Settings::change` writes for the change it names, as the app would, so the runner holds
no rule of the settings. The lines are taken in order, as many as the scene needs, and one that stores nothing, such
as a value the file holds already, is refused. In a scene of several devices each names its device, `on <device>:
setting ...`, and writes that device's library file alone, after the devices synced before launch; its rows stay
queued until the device's first `sync`. In a scene of one device it names none.

Each scene line but `setting` is required once, except that a script names a library or writes notes, never both, and
the default text size, the system's font, the devices, `sync engine scripted`, `reduced motion` and `settings in our panel` may be left out, a script naming no devices being one app on one device. A script that names no default text size runs at a default text size of 17 px, the size every script was
written at before the app's own default became 13 px, so that a script's block tops, viewport offsets and stored
images stay the literals they were worked out at whatever the app's default is. A script about the app's own
default, such as `default-text-size`, names `default text size of the app`. A script that names no sidebars at first launch opens with them closed, as every script was written before the sidebars, so its text column is the whole app area's, up to 592 wide and centred. In the same way, a script that names no amount of blocks laid out in a frame has the app lay out in each frame every block storage brought it, as every script was written before the amount was bounded (`docs/design/storage.md`, "Reading ahead of a scroll"), and a script about the bound names it. The script driver runs each script at the
default text size its scene says, too; the real program run by `screenshot` and `speed` opens at the app's own.

### A library written in the script

Each `note` line starts a note, and the block lines after it are its blocks, in order:

```
note
  large heading "Groceries"
  checkbox unchecked "Eggs"
  checkbox checked indent 1 "From the market"
  body "***"
```

A block line is a kind (`body`, `large heading`, `small heading`, `bullet`, `dash`, `numbered`, `checkbox checked` or
`checkbox unchecked`), then optionally `indent <0 to 8>`, then the block's text in quotes, then its spans, if any, in
order. A span is its formats (`bold`, `italic`, `underline`, `strikethrough` and `highlight`, as many as it carries),
then where it starts and ends in UTF-8 bytes, as in `body "Milk and bread" bold 0 to 4 bold italic 9 to 14`. The notes
are created an hour apart, in the order written, from 2026-01-01 00:00:00 in UTC, and every id and order key is fixed,
so a written library is the same on every run. A note is modified when it was created, and has no written day, unless
its line says otherwise: `note written <yyyy-mm-dd>` gives it that written day, and `note modified at <yyyy-mm-dd>
<hh:mm:ss>` that modified time, in UTC, and both may follow `note` in that order, as in `note written 2025-12-20
modified at 2026-01-05 09:00:00`.

The notes belong to one notebook named "Notebook written in a script" unless the script names notebooks: each
`notebook "<name>"` line starts a notebook, and the notes after it, up to the next, are its own. Notes before the
first `notebook` line go into the unnamed one, and a notebook line with no notes after it makes an empty notebook.
The app opens the first notebook by name, so `note 1` and the other names of notes and blocks count the notes of
the notebook open at the time: after a step switches notebooks, they name the other notebook's.

## Steps

A step is input to the app or an expectation of what the app did. Expectations start with `expect`. A step that is
not met stops the script, and the runner prints the file's path, the line and what differed:

```
.../crates/notebook-test-support/scripts/scroll-small-library.script:14: expected the viewport offset 4180, but it is 4125
```

A step the app panics on is reported the same way, with the panic's message.

### Input

| Step | Meaning |
|---|---|
| `refresh` | The screen refreshes: the app draws a frame if it asked for one |
| `force frame` | The app draws a frame whether or not it asked for one, as when the platform needs the window's content |
| `count instructions from here` | A script of `instruction-counts` (below) counts every step after this one but the expectations. Other runs take the step as no step. |
| `scroll <n> lines up` or `down`, `left` or `right` | A wheel that clicks turns by `n` lines, which may be a fraction, at the middle of the app area, or at `x`, `y` with `at <x> <y>` after it. On a host that owns its scrollers the platform's scrollers take it: the test host moves the last set of the scrollers under it when the wheel turns mostly along its axis, and its parent otherwise, by 10 pixels a line, and reports the move settled; the Mac's driven window sends the scroll view under the mouse a wheel event of AppKit's. |
| `scroll <n> pixels up` or `down`, `left` or `right` | A smooth wheel moves `n` pixels, at the middle of the app area or `at <x> <y>`, taken as `scroll <n> lines` is |
| `fingers down` | Fingers touch the trackpad, at the middle of the app area, or at `x`, `y` with `at <x> <y>` after it: a `FingerStart` with no movement. The moves and the lift that follow are at the same place. On a host that owns its scrollers the platform's scrollers take the gesture as they take a wheel, deciding once, at its first move: the test host moves the scroller under it dragging, and settled as the fingers lift, and passes a gesture across the axis of every scroller it could go to on to the app as it came, with its `FingerStart` sent at that first move (`docs/design/host-contract.md`, "What no scroller takes reaches the app"); the Mac's driven window sends the scroll view under the mouse `AppKit`'s scroll events with the gesture's phases. |
| `fingers move <n> pixels up` or `down`, `left` or `right` | The fingers on the trackpad move `n` pixels: a `FingerMove`. The direction is the scroll's, as for `scroll`, so `fingers move 20 pixels left` is fingers moving right with natural scrolling, which travel right in the sidebars' swipe (`docs/design/sidebars.md`). |
| `fingers up` | The fingers lift from the trackpad: a `FingerEnd` with no movement |
| `move scroller <name> to <offset> dragging` | The host's scroller named `name`, as the app named it and in quotes when the name holds a space, such as `notebook` or `"toolbar row"`, moves; `decelerating`, `animating` and `settled` say why, as `ScrollerMotion` does. Only a host that owns its scrollers has them, and only one the app set and has not removed can move. |
| `move scroller <name> by <distance> dragging` | The scroller named `name` moves on by `distance` from where it is, as a platform scroller's motion carries on from where the app's last `SetScroller` put it; the motion words are as in `move scroller to`. The test host plays the platform's scrollers: it keeps each `SetScroller` by its name, nests them by region, and fails the step when the app sets two that overlap without one holding the other. |
| `app area <width> by <height>` | The app area takes a new size, as when the window is resized |
| `wait <n> ms` | The host's clock moves on by `n` milliseconds, waking the app at each time it asked for on the way |
| `move pointer to <x> <y>` | The mouse moves to the point `x`, `y` of the app area, in pixels |
| `pointer leaves at <x> <y>`, `pointer cancelled at <x> <y>` | The mouse leaves the window at the point `x`, `y`, which may lie outside the app area (`PointerPhase::Leave`), or the platform takes it away there (`PointerPhase::Cancel`), with no button; only the test host can send them ("On the script driver") |
| `press at <x> <y>`, `release at <x> <y>` | The mouse moves to the point, and its primary button goes down or up there |
| `click at <x> <y>` | A press and a release at the point; `expect handled` and `expect ignored` look at the press |
| `shift click at <x> <y>` | The same with Shift held down |
| `right click at <x> <y>` | A press and a release of the secondary button at the point; `expect handled` and `expect ignored` look at the press |
| `right press at <x> <y>`, `right release at <x> <y>` | The mouse's secondary button goes down or up at the point, alone, as during another button's hold |
| `middle press at <x> <y>`, `middle release at <x> <y>` | The mouse's middle button goes down or up at the point |
| `press control for <action>`, `click control for <action>` | `press at` or `click at` the middle of the control the last frame drew that names the action, such as `bold`, or of the toolbar's `list` or `more` control, or the more menu's `open edit menu`. The runner finds the control where the app says it drew it, since a script presses a control by what it does; a frame that drew no control for the action fails the step, and so does a toolbar control scrolled so far that its middle is outside the bar. |
| `press keys for <action>` | The first keys the action table gives the action named, such as `move word left`, under the host's key conventions, are pressed and released, with exactly their modifier keys held; `expect handled` and `expect ignored` look at the press. An action the table does not name fails the step. Since the keys come from the table the app reads, a wrong key in the table fails no script that presses keys this way; `format-and-heading-keys-with-control` and `format-and-heading-keys-with-command` press the formatting and heading keys of each key convention by `press key` instead, so a wrong key fails them. |
| `type "<text>"` | Each character of the text is typed with a key of its own, pressed and released with its text: the app ignores the key, so the host types its text over the selection through the text input document. `expect handled` and `expect ignored` look at the last press. |
| `input method commits "<text>"` | An input method commits the text over the composing text if there is any and the selection otherwise, through the text input document; the text may hold line breaks, written `\n` |
| `input method composes "<text>"` | An input method composes the text over the composing text if there is any and the selection otherwise, with the caret at its end and no clauses; `with caret at <n>` after it puts the caret `n` bytes into the composing text, and `in clauses <start> to <end>, <start> to <end> active, ...` gives its clauses, in bytes from its start, with the one being converted marked `active`. Empty text takes the composition away. |
| `input method ends composing` | The input method ends the composition, keeping its text, as macOS's `unmarkText` does |
| `input method deletes <n> bytes before and <n> bytes after` | An input method deletes text before and after the selection, measured from the composing text's ends while there is any, as Wayland's do |
| `input method replaces <start> to <end> with "<text>"` | An input method replaces that range of the input text, in bytes, wherever the selection is, as macOS's may |
| `keyboard corrects <start> to <end> with "<text>"` | iOS's keyboard puts another word over that range of the input text, in bytes, as an undo step of its own (`replace_range_as_own_step`). Only the test host can. |
| `platform suggests "<text>" for the selection` | The person chooses that spelling in iOS's menu for the word selected, which is put over it the same way. Only the test host can. |
| `platform selects <anchor> to <head>` | The platform moves the selection to that selection anchor and head, in bytes of the input text, through the text input document, as its selection gestures do |
| `platform sends select all` | The platform sends its command to select everything: the `SelectAll` text command, as macOS does for a key it binds to `selectAll:`. `expect handled` and `expect ignored` look at it. Only the test host can. |
| `platform asks for edit menu`, `platform asks for edit menu after a tap in place` | The platform would show its own edit menu now, as iOS does when the person selects text or taps the caret where it already is: an `EditMenuWanted` event, with `after_tap_in_place` when a short tap left the selection as it was |
| `platform starts dragging the selection`, `platform stops dragging the selection` | A finger begins dragging the selection by a gesture of the platform's, such as a selection handle, or lifts or is taken away: a `PlatformSelectionDragStarted` or `PlatformSelectionDragEnded` event. The selection itself moves with `platform selects`. Only the test host can. |
| `keyboard starts floating the caret`, `keyboard stops floating the caret` | The keyboard begins floating the caret, as the person holds its space bar and drags, or the finger lifts: a `KeyboardCaretFloatStarted` or `KeyboardCaretFloatEnded` event. The keyboard moves the selection with `platform selects`. |
| `platform ends text input` | The platform ends the text input the app started, as iOS does when the person dismisses the on-screen keyboard wholly: a `TextInputEnded` event. The keyboard itself goes with `keyboard hides`. Only the test host can. |
| `covered insets <top> <right> <bottom> <left>` | The platform covers the app area that far in from each edge, as a phone's status bar and home indicator do |
| `finger down at <x> <y>`, `finger moves to <x> <y>`, `finger up at <x> <y>` | A finger touches the app area at the point, moves there or lifts there: a pointer of its own, with `PointerKind::Finger`, as a host whose platform runs its own gestures passes a touch it leaves to the app. `finger cancelled at <x> <y>` is the platform taking the finger away (`Cancel`). With `told <n> ms late` after the point of any of these, the finger did it `n` ms before the host tells the app of it, as when a platform keeps a touch until the screen refreshes (`PointerEvent::told_late_by`). |
| `finger pans <n> pixels up` or `down`, `left` or `right` `at <x> <y>` | A finger starting at the point pans `n` pixels that way, on a host that owns its scrollers, as the platform's pan takes it, and the content under it follows the finger: the test host moves the last set of the scrollers under the point when the pan is mostly along its axis, and its parent otherwise, kept between its ends, and reports the move dragging and then settled. A pan that starts where the app answers `HitKind::Toolbar` goes to no parent, so it moves only the toolbar's row, along its axis, and never the notebook. One that starts where it answers `HitKind::KeepsPans` begins no scroller's pan, and its touch goes to the app. So does one that starts where it answers `HitKind::Control` over the first scroller alone, when the app takes the finger as it goes down. When the app does not take it, or answers `HitKind::ControlLettingPans`, the app is sent the finger's `Down` and its `Cancel`, and the scroller moves unless it is already at the end the pan goes towards. One that starts where it answers `HitKind::SelectionHandle`, or while the platform drags the selection, is the platform's: it moves nothing, reaches no one and is ignored. The touch of any other pan some scroller's pan begins for does not reach the app (`docs/not-yet.md`); `expect ignored` follows such a pan that moved nothing. A pan across the axis of every scroller it could go to, or where no scroller lies, begins no scroller's pan, and its touch goes on to the app as a finger: down at the point, moved 12 along the pan and then to its end, and lifted there, all at once, so the strip takes it as let go at rest. A pan whose whole touch goes to the app is handled when the app handles any of it, and ignored otherwise. |
| `second finger down at <x> <y>`, `second finger moves to <x> <y>`, `second finger up at <x> <y>` | A second finger, with a pointer of its own, touches, moves or lifts while the first is down, `told <n> ms late` as the first may be |
| `tap at <x> <y>` | The finger touches the point and lifts there at once; `expect handled` and `expect ignored` look at the touch |
| `keyboard shows <n> pixels tall`, `keyboard hides` | An on-screen keyboard covers the bottom `n` pixels of the app area, across its width, or goes away |
| `window gains focus`, `window loses focus` | The window gains or loses the keyboard's focus. A script's window has none until it gains it, and draws no caret without it: a script that expects a caret drawn gains the focus first. |
| `appearance changes to light`, `appearance changes to dark` | The platform's appearance changes, as when the person changes it in the platform's settings; only the test host can |
| `time zone <zone>` | The platform's time zone changes to the zone, named as the scene line names it, as when the person travels or sets another: the host sends a new state with it. In a script of several devices it changes every device's zone, and fails under a device prefix. Only the test host can |
| `launch again` | The app is quit and a new one launched on the same library file with the host's state unchanged. The host's clock and the wall clock run on from where they were |
| `launch again with the viewport anchor saved at note <n> block <n>, <d> pixels below the viewport top` | The same, with that viewport anchor written into the library file first, as a save before quitting would, for a script that wants an anchor it did not scroll to |
| `window placed <w> by <h>`, `window placed <w> by <h> at <x> <y>` | The host reports the window's place: a `WindowPlaced` with its inside `w` by `h` pixels and its frame's top left corner at `x`, `y` of the screen, or with no position, as on Wayland. The app area takes the size first, as a resize does. With `maximised` after it, the place is one the window returns to and the app area is left as it is. |
| `app goes to background`, `app comes to foreground` | The app leaves the screen or comes back: a `Lifecycle(Background)` or `Lifecycle(Foreground)` |
| `system font files are taken away` | The files that stand in for the system's font are removed, so that the app can open them no longer; one it opened before it still draws from. It needs the scene line `system font stand-in` |
| `system font is updated` | The files that stand in for the system's font are replaced by longer ones that hold the same letters, as an update of the system replaces its fonts, or such files are put back once they were taken away |
| `device sleeps for <n> ms` | The device sleeps: the wall clock runs on by `n` milliseconds while the host's clock stands still. The app sees it at the next launch or lifecycle event, when it reads the wall clock. |
| `wall clock is set back <n> ms` | The wall clock is set back by `n` milliseconds, seen as the step above is |
| `close window` | The person asks to close the window: a `Lifecycle(CloseRequested)`. The test host closes it once the app asks to close, and `launch again` opens it again. |
| `storage refuses saves`, `storage accepts saves` | From now on, storage answers every save as failed without writing it, or writes them again. Every other request is answered as before. |
| `storage refuses reads of blocks` | From now on, storage answers every read of blocks, at launch, at an end of the loaded blocks, of a note or around a place, as failed without reading, as a library file it cannot read would. Every other request is answered as before. |
| `storage holds replies back` | From now on, storage keeps each reply the app does not wait for until the script lets it through, as a slow storage thread would. A reply the app waits for, such as a save's, comes when it waits, with every reply held before it, in the order they were sent. Until then storage answers at once: each reply is ready by the time the app next looks for one, which is what a script that says nothing gets. |
| `storage lets replies through` | Every reply held back is ready, in order, and storage wakes the app through the host, as the storage thread does when it sends a reply; replies to later requests are still held. |
| `storage lets replies through to the search for "<text>"` | As `storage lets replies through`, but only the replies held back up to and including the reply to the first search for `text` held back, so that a search's answer can come while a later search is still out. It fails, naming the searches held back, when no reply to a search for `text` is held. |
| `storage answers at once` | Lets every held reply through as `storage lets replies through` does, and stops holding replies back. |
| `storage takes <n> ms over each save` | From now on, storage takes `n` more milliseconds of the wall clock over each save, not of the host's clock. An app that waits for a save is then seen waiting, and one that does not is seen asking for more before the save is answered. |
| `spell checker answers` | The checker of spelling answers the oldest request about spelling that is not answered yet: with the words of a fixed short list it finds in a text, "recieve", "teh", "anothr", "somethign", "dosen't" and "xqzvk", with the spellings it suggests for one of them, none for "xqzvk", by learning a word, or with what the platform puts in place of the text just typed, of the kinds switched on (`host_test::TestSpellChecker`). `launch again` keeps the learned words. It fails when no request waits. |
| `spell checker refuses` | The checker answers the oldest unanswered request about spelling as failed, as one that is not available would. It fails when no request waits. |
| `spell checker holds answers` | The checker keeps every answer from now on until `spell checker answers`. Until this step it answers each request as soon as the step that made it is over. While the platform's switch for every kind of replacement is off, a request about text just typed that asks for no capitals is still answered at once, with nothing, so `spell checker answers` passes it over. |
| `platform replacement <kind> on`, `platform replacement <kind> off` | The platform's own switch for one kind of replacement of text just typed: `corrected words`, `text replacements`, `quotes`, `dashes`, `capitals` or `full stops`. All are off until a script turns them on, but that under `host ios` the preference `capitalizes_sentences` is true until then. The ones for corrected words and capitals go to the app, as the preferences `replaces_misspelled_words` and `capitalizes_sentences`, and the checker does as the app's request says; the others are the checker's alone, which reads them as it answers. |
| `clipboard answers` | The clipboard answers the oldest request the app made of it that is not answered yet, as a clipboard would: a write is kept and answered as written, and a read is answered with what the clipboard holds in the formats the read asks for, in its order, which is nothing until something is written, and a check with whether it holds any of them. The clipboard is the script's, so what it holds lasts over `launch again`, as the platform's does, and requests the app made before are forgotten. |
| `clipboard refuses` | The clipboard refuses the oldest unanswered request the app made of it: `Failed(Refused)` |
| `clipboard holds a fragment of <n> body blocks counting "<text>"` | The clipboard holds a fragment in the app's own format of `n` body blocks, each the text, a space and its number from 1, with their plain text beside it, as a copy in another window of the app would leave it |
| `clipboard holds plain text "<text>"` | The clipboard holds plain text alone, as a copy in another app would leave it; with `beside "<format>" holding "<text>"` after it, it also holds that text in a second format of that name |
| `repeat until no frame, <step>, <step>, ...` | Takes the steps after it in turn, again and again, until a `refresh` among them draws no frame, which ends the repeat at once. The steps must hold a `refresh`, and cannot hold another repeat. A step that is not met fails the line, naming the round. It fails after 100,000 rounds. |
| `repeat <n> times, <step>, <step>, ...` | Takes the steps after it in turn, `n` rounds, as `repeat until no frame` does but with no refresh needed: for a loop whose end is a place, such as the start of the notebook, past which a host's scroller would go on drawing frames as it bounces. |

### Expectations

| Expectation | What it checks |
|---|---|
| `expect frame` | The last `refresh` drew a frame |
| `expect drawn again <view>, <view> ...` | The views whose drawing ran for the last frame, in tree order, each named as its screen named it with `.named(...)`, or after its builder, such as `column`, when it has no name, and a list's row as its list's name, `row` and its key, such as `note list row 1310953775213783673`. |
| `expect nothing drawn again` | No view's drawing ran for the last frame, as after `force frame` with nothing changed |
| `expect no block drawn again` | Every block the last frame shows was drawn from the layout that drew it before, with the same selection and colours, so none was laid out again: a new layout has no kept drawing. A block that came into the viewport for the first time counts as drawn again, so the step goes where none does (#704) |
| `expect layer groups covering <x> <y> <w> by <h>, ...` | The layer groups of the last frame's display list, in drawing order, each written as the rectangle its layer covers, placed in the app area: the root's first, then each other, such as an animation view's while it runs, as the toolbar's while it fades (#337). |
| `expect actions applied "<action>", "<action>" ...` | The actions applied for the last frame, since the frame before it, in the order they were applied, each in quotes as the kit records it: the store it went to, or `app` for the app's own, a colon, and the action as Rust writes it for debugging, with each `"` in it written `\"`, such as `"form: Done", "app: FormDone { name: \"Ann\", step: 2 }"` (`docs/design/components.md`, "Stores"). A store's action changes nothing a frame shows when no view reads what it changed, so this record, which `KitApp::actions_applied` keeps only for a page of controls and the notebook a script runs, is how a script sees the order of the actions; a renamed variant of an action type changes what it reads. On the notebook every action is the app's own, and a host's event the app's other events took reads as `app: Event(HostEvent { .. })` with its time and kind, as a move of a host's scroller does; the time is fixed only by the test host's clock, so such a line is for a script under a host only the test host plays, such as `host ios`. |
| `expect no actions applied` | No action was applied for the last frame. |
| `expect no frame` | The last `refresh` drew none, because the app asked for none |
| `expect handled`, `expect ignored` | What the app answered to the last input it was sent |
| `expect viewport offset <n>` | The viewport offset now, in whole pixels |
| `expect blocks drawn` | The last frame drew at least one block |
| `expect block tops <n> <n> ...` | The block tops of the blocks the last frame drew, top to bottom; `expect block tops none` when it drew none |
| `expect text size <n>` | The text size blocks are laid out in now, in whole pixels |
| `expect setting <name> <value>` | The value of the setting in effect in the current notebook, a whole number or text in quotes, such as `expect setting font "system"` |
| `expect library setting <name> <value>` | The library's own value of the setting, whatever the current notebook holds; `cleared` when it holds none |
| `expect synced settings library: <name> <value> at <time>, ...`, `expect synced settings notebook "<name>": ...` | Every synced value the library file holds now of the library or that notebook, read through storage, by the settings' names and then platforms: each its name, `on <platform>` when it is a platform's, its value or `cleared`, and when it changed, always with milliseconds. What is not saved yet is not in the file |
| `expect no synced settings library`, `expect no synced settings notebook "<name>"` | The library file holds no synced value of it; the notebook may be one the scene made and a step deleted since |
| `expect drawn note dates "<words>" at <x> <y>, ...` | The note dates the last frame drew, top to bottom: the characters of each and the top left corner of its line in the app area, cut words ending in `…` as drawn; `expect no drawn note dates` when it drew none |
| `expect list numbers <n> <n> ...` | The numbers the last frame drew before its numbered items, top to bottom; `expect list numbers none` when it drew none |
| `expect frame like <name>` | The last frame, drawn into pixels at scale 1, one image pixel per pixel, is the stored image `<name>` by the rule under "Stored images"; it fails at a scene's other scale, where the device pixel expectations are the check |
| `expect drawing again gives the same frame` | The app draws a frame again, as `force frame` does, and it is the same as the frame drawn before it, pixel for pixel: with nothing changed between them, drawing only reads (#97). It compares the two frames' images, on the test host and on the script driver, so a change in the display list that draws the same pixels passes it. |
| `expect over the selection like <name>` | What the last frame draws after its slot for the platform's selection views, whether or not it meets them, drawn alone into pixels that are clear everywhere else, is the stored image `<name>`; clear for a frame with no such slot, and it fails on a host that draws its frames on one surface |
| `expect slots <view> at <x> <y> <w> by <h>, ...`, `expect no slot`, `expect slots in sheet ...`, `expect no slot in sheet` | The platform view slots the last frame's display list of the app area holds, or with `in sheet` that of the platform sheet, as the host recorded them, in drawing order: each by its view, `selection views`, `paste control` or `segmented control`, and the rectangle it gives the view at its whole size, in the app area or from the sheet's own corner; or that it holds none. A view of a kind the area has had several slots of is told apart by its slot's key: `segmented control 2` is the second slot to come, and stays 2 once the first is gone, and the first has no number. So a number depends on which slots the area had in every frame before, such as at another scroll offset; the sheet's are counted anew once the sheet has closed. The script driver reads them from the display list of the frame its Linux host presented, drawn onto one surface |
| `expect surfaces main alone`, `expect surfaces main, upper at <x> <y> <w> by <h> over <view>, ...`, `expect surfaces in sheet ...` | The surfaces the last frame's drawing of the app area, or with `in sheet` of the platform sheet, is split onto around the platform's views (`docs/design/native-views.md`, "Surfaces"): the main surface, then the upper ones from back to front, each by its place and size in pixels and the view it lies right over, named as in `expect slots`. The iPhone draws by it. The script driver always answers the main surface alone, as its Linux host draws every frame onto one surface |
| `expect caret at note <n> block <n> offset <n>` | The selection is a caret, and no note date selected alone, at that text position: the block named by the number of its note in the notebook and its number in the note, both from 1, and the text offset in UTF-8 bytes |
| `expect selection from <position> to <position>` | The selection runs from that selection anchor to that selection head, each written as `note <n> block <n> offset <n>` as in `expect caret at`. An end at the start of a note date is written as its note's first text position, so a note date selected alone runs from that position to itself; `expect selection drawn` tells whether the date is held |
| `expect blocks loaded from note <n> block <n> to note <n> block <n>` | Every block of the library from the first named through the second, in notebook order, is loaded; with `and no others` after it, no other block is loaded either |
| `expect no block loaded twice` | No block is loaded at two places at once |
| `expect caret drawn at <x> <y>` | The last frame drew the caret with its top left corner at that point of the app area |
| `expect no caret drawn` | The last frame drew no caret: it is off screen, hidden by its blink, or the host draws it |
| `expect note <n> block <n> drawn at <y>` | How far below the top of the app area the last frame drew that block, in pixels to a hundredth; it fails when the frame did not draw it |
| `expect blocks drawn at <y> <y> ...` | How far below the top of the app area the last frame drew each block it drew, in notebook order, in pixels to a hundredth: a list drag draws blocks away from their block tops, and a host's scroller between whole pixels draws them at its device pixel |
| `expect lifted item drawn at <x> <y>` | The last frame drew a list item lifted by a list drag with its first block's top left corner at that point of the app area; `expect no lifted item` when it drew none |
| `expect pointer shape <shape>` | The last pointer shape the app asked for is `arrow`, `text`, `hand`, `grab`, `grabbing` or `resize sideways` |
| `expect scroller moves <name> <offset> of <extent> for <how>, ...` | The changes of the scroller named `name` the app asked for since the last such expectation of it, each with its offset, its extent and how the host applies it (`jump`, `animate` or `keep motion`); `expect scroller moves <name> none` when there were none. A change of its region alone counts too. |
| `expect note <n> blocks <block line>, <block line>, ...` | The blocks of the note numbered `n`, from 1, are these, in order, each written as a block line of the scene is: a kind, an indent if it is not 0, the text in quotes and its spans. A note's blocks are named again after every step, so block numbers count the blocks an edit made and skip those it removed. |
| `expect note <n> block ids "<id>", "<id>", ...` | The ids of the blocks of the note numbered `n`, in order, each written as a UUID. An edit's new block takes its id from the launch time plus the host's time, and from a random seed the runner fixes. |
| `expect note <n> holds <count> blocks` | The note numbered `n` holds that many blocks |
| `expect clipboard plain text "<text>"` | The plain text the clipboard holds, beside the app's own format or, from Copy as Markdown, alone; a line break is written `\n` and a tab `\t` |
| `expect unanswered clipboard requests <n>` | How many requests the app made of the clipboard that are not answered yet |
| `expect note count <n>` | The notebook holds `n` notes. Notes are named again after every step too, so once an edit removes a note, the notes after it take the numbers before. |
| `expect scroller <name> at <offset> of <extent>` | Where the host's scroller named `name` is now, with the extent the app last gave it |
| `expect scroller region <name> <x> <y> <width> <height>` | The region the app last gave the host's scroller named `name`, in the app area; `expect no scroller <name>` when no scroller of that name lives |
| `expect scroller <name> shows a scroll bar`, `expect scroller <name> shows none` | Whether the app last asked the host to show a scroll bar on the scroller named `name` (`Scroller::scroll_bar`) |
| `expect composing range <start> to <end>` | The text input document's composing range, in bytes of the input text; `expect no composing range` when there is no composition |
| `expect input text "<text>"` | The whole input text the text input document gives, composing text included |
| `expect caret rect at <offset> answered at <x> <y> <w> by <h>` | The caret rectangle the text input document answers at that offset, in bytes of the input text, in the app area, as a host that draws the caret is given it; on the Mac the script driver asks as `AppKit` does to place an input method's window, and on Linux it reads the lent document |
| `expect selection rects answered <x> <y> <w> by <h>, ...` | The rectangles the text input document answers for the lines of the selection, top to bottom, as a host that draws the selection is given them; a caret gives its caret rectangle |
| `expect selection drawn <x> <y> <w> by <h>, ...` | The rectangles the last frame filled behind the note dates and then the text the selection covers, in the app area, in the order it drew them, exactly as the frame holds them; `expect no selection drawn` when it filled none, as on a host that draws the selection, which reads the display list (below), so it finds a fill of the selection's colour inside a clip, a fade or a scaling too |
| `expect found word drawn <x> <y> <w> by <h>, ...` | The rectangles the last frame filled behind the found word of the search hit opened last, in the app area, in the order it drew them, exactly as the frame holds them; `expect no found word drawn` when it filled none, which reads the display list as `expect no selection drawn` does |
| `expect bounce <n>` | How far past an end of the notebook view the last frame was drawn while the host's scroller bounced there, in whole pixels: below the end when positive, above the start when negative, and 0 otherwise |
| `expect block reads <read>, ...` | The reads of blocks the app sent storage since the last such expectation, in order, each `at launch`, `forward`, `backward`, `of a note` or `around a place`, and each written with a count before it, as in `20 around a place`, when it comes that many times in a row, and with `of <n> blocks` after it, as in `forward of 37 blocks`, to say how many blocks a read asked for; `expect block reads none` when it sent none |
| `expect spelling asked about "<text>" ...` | The texts the app asked the checker about since the last such expectation, in the order it asked, or `none` |
| `expect keyboard asked to capitalize sentences`, `expect keyboard asked to capitalize nothing` | What the content type of the text input the app started last asks of the platform's keyboard |
| `expect spelling learned "<word>" ...` | The words the checker was taught, in order, since the script began, or `none` |
| `expect misspelled words underlined "<word>" at <x>,<y> width <w>, ...` | The rows of dots the last frame drew in the theme's colour for misspelled words, in the order it drew them, or `none`: each with the word whose glyphs the frame drew over it, or the part of a word that breaks on that line, the left end of its first dot, the top of its dots, and the width from the first dot's left to the last dot's right, to hundredths of a pixel. A row is read from the display list as dots 4 pixels apart. |
| `expect haptics <haptic> at <t> ms, ...` | The haptics the app asked the host to play since the last such expectation, each `armed`, `disarmed`, `lifted`, `place changed` or `caught`, with the host's time when it asked, counted from the start in the script's waits; `expect haptics none` when there were none. Under a host that plays no haptics it expects none whatever it lists, since such a host gets no request, so one script checks both. |
| `expect saves <answer>, ...` | Storage's answers to the saves the app sent since the last such expectation, in order, each `saved` or `refused`; `expect saves none` when it sent none. Every save the app sends is answered before the step that sent it ends. |
| `expect window closes`, `expect window stays open` | Whether the app has asked the host to close the window since it was launched |
| `expect note <n> modified at <yyyy-mm-dd> <hh:mm:ss.mmm>` | When the note numbered `n`, from 1, was last modified, as the app holds it, in UTC with milliseconds |
| `expect note <n> created at <yyyy-mm-dd> <hh:mm:ss.mmm>` | When the note numbered `n` was created, as the app holds it, in the same form |
| `expect notebook named "<name>"` | The name of the open notebook, as the app holds it |
| `expect viewport anchor at note <n> block <n>, <d> pixels below the viewport top` | The viewport anchor now: its block, and how far its top sits below the top of the viewport, negative when above it |
| `expect toolbar at <x> <y> <width> by <height>` | The last frame drew the toolbar with its top left corner at that point of the app area and that size; `expect no toolbar` when it drew none |
| `expect toolbar opacity <n>` | How opaque the last frame drew the toolbar as it comes and goes, from 0 for not drawn to 255 for drawn whole |
| `expect toolbar scale <f> about <x> <y>` | How the last frame scaled the toolbar as it grows in or shrinks away with a finger: by `f`, to four decimal places, 1 at its whole size, about that point of the app area; it fails on a frame that draws no toolbar |
| `expect toolbar controls <action>, <action> ...` | The controls in the row of the toolbar the last frame drew, scrolled into the bar or not, from the leading end, each by its name (the name of its action, `list next <kind>` for the list control with the kind a press gives next, or `more`), with `on` after it when it was shown on and `disabled` when it could not be pressed, as in `cut, bold on, list next numbered, undo disabled` |
| `expect paste control at <x> <y> <w> by <h> clipped to <x> <y> <w> by <h> rounded <r>`, `... unclipped`, `expect no paste control` | Where the last frame lays the platform's paste control in the app area, the topmost where it lays several: its whole rectangle, and the rectangle that clips it with the radius of its corners, then `and` and the next where more than one cuts it, the outermost first; or that it lays none. This step and the other four about the paste control read the platform sheet's with `in sheet` after `paste control`, or after `pressed` |
| `expect paste control opacity <n> taking presses`, `... taking no presses` | How opaque the views around the platform's paste control leave it, from 0 to 255, and whether it takes presses |
| `expect paste control scale <f> about <x> <y>` | How the views around the platform's paste control scale it: by `f`, to four decimal places, about that point of the area. At a scale of 1 any point will do |
| `expect paste control ink <r> <g> <b> <a> on <r> <g> <b> <a>` | The colours the last frame named for the platform's paste control's word and for behind it, each as red, green, blue and alpha from 0 to 255 |
| `platform paste control pressed` | The person presses the platform's own paste control in the middle of what shows of it, which comes to the app as `PlatformPasteControlPressed`; it fails on a host without one, when the last frame laid none, when it laid one taking no presses, or when a view of the app's own takes the finger there |
| `expect platform segmented control "<label>" at <x> <y> <w> by <h> showing "<words>", "<words>" chosen, ...` | The last frame lays a segmented control of the platform's with that label in the app area, or with `in sheet` before the label in the platform sheet, at that rectangle, showing those segments in order, with `chosen` after the one that is. It fails where two there have that label. The test host's stand-in is 200 by 32 whatever it shows |
| `platform segmented control "<label>" chooses "<words>"` | The person chooses that segment in it, which comes to the app as `PlatformSegmentChosen` with the key of the control's slot, with `in sheet` before the label for one of the platform sheet; it fails where the last frame lays no such control or two with that label, when it takes no presses, or when a view of the app's own takes the finger there |
| `expect finger at <x> <y> left to platform view`, `expect finger at <x> <y> taken by app` | What the app answers a host that asks whose a finger going down on a platform's view at that point is (`App::leaves_finger_to_platform_view`), with `in sheet` after the point for one of the platform sheet |
| `expect edit menus shown <n>` | How many times the app asked the host to show the platform's edit menu (`ShowEditMenu`) |
| `expect looked up "<text>" at <x> <y> size <s>`, `expect nothing looked up` | The one text the app asked the host to look up (`LookUp`) since the last such expectation, where its first line's baseline starts to the nearest pixel, and the size it is drawn at; or that it asked for none |
| `expect control for <action> at <x> <y>, <w> by <h>` | The app describes the control that names the action, such as `new note`, as showing with its top left corner at that point of the app area and that size, cut to the toolbar's bar; `expect no control for <action>` when none of it shows (below) |
| `expect control for <action> ink at <x> <y>, <w> by <h> device pixels` | The last frame, drawn as a screen of its scale shows it, put the ink of the control that names the action in that rectangle of device pixels, counted from the app area's top left corner: the device pixels inside the circle of the control's fill that differ by more than 16 in a channel from the colour most of that circle is. It holds where a label or picture sits in its control at each scale; the control should be drawn with no fill, or with one fill across the circle |
| `expect device pixels at <x> <y> <r> <g> <b>, <r> <g> <b>, ...` | The last frame, drawn as a screen of its scale shows it, gave the device pixels from that one rightwards, counted from the app area's top left corner, these colours, each as red, green and blue from 0 to 255: it shows how lines a fraction of a pixel apart fall on a screen's pixels |
| `expect hit kind at <x> <y> <kind>` | What the app says lies under the point when a host asks before letting one of the platform's gestures begin: `text`, `text-taking-taps`, `selection-handle`, `control`, `control-letting-pans`, `toolbar`, `keeps-pans` or `background` |
| `expect bare paper at <x> <y>` | The app says only paper lies under the point when a host asks whether a press there may move the window, beside the text and on a sidebar's own surface too; `expect no bare paper at <x> <y>` where it says more does |
| `expect text input requests <request>, ...` | The text input requests the app made since the last such expectation, in order, each `start`, `stop`, `end composing`, `raise keyboard`, or `changed` and what changed, `text`, `selection` and `geometry` joined by `and`, as in `changed text and selection`; `expect text input requests none` when it made none |
| `expect notebook height <n>` | The notebook height now, in whole pixels |
| `expect window opens <w> by <h>`, `... at <x> <y>`, `... maximised` | What the app answered when the host last asked where to open the window, at launch or `launch again`, written as in `window placed`; `expect window opens where the host chooses` when it answered none |
| `expect saved window place <w> by <h>`, `... at <x> <y>`, `... maximised` | The window's place in the library file now, read through storage, written as in `window placed`; `expect no saved window place` when the file holds none |
| `expect library notebooks "<name>" with <n> notes, ...` | Every notebook the library file holds now, read through storage as the launch read lists them, by name without regard to case, each with how many notes it holds that are not deleted (`with 1 note` for one). What is not saved yet is not in the file, so a script waits for the save first (#130) |
| `expect paper in place of blocks <n> pixels` | How much of the viewport's height the last frame drew as paper where blocks belong that were not laid out yet: between the viewport's edge and the laid out blocks on a side where the notebook has blocks that are not, or the whole viewport when none is laid out there |
| `expect no drift` | Every block drawn in both of the last two frames moved on screen by how far scrolling moved the viewport between them, as the app counts it, to within a pixel, so keeping the viewport anchor or putting blank paper right moved nothing on screen; it reads where the frames drew the blocks' glyphs (below) |
| `expect drawn in <x> <y> <w> by <h> <item>, <item>, ...` | The items the last frame drew whose bounds share part of that rectangle of the app area include these, in the order it drew them, each written as below; with `and no others` after the list, they are all of them, and `expect drawn in <x> <y> <w> by <h> nothing` says it drew none there. It reads the display list (below), and a failure writes the whole line as what the frame drew there would make it pass, to copy |

### What the frame drew

The expectations of what the last frame drew read the frame the app gave the host (`ScriptHost::last_frame`), not
the records the app keeps of what it meant to draw. These read the display list, as below: `expect drawn in`,
`expect block tops`, `expect blocks drawn at`, `expect note … drawn at`, `expect lifted item drawn at`, `expect no
drift`, `expect drawn note dates`, `expect list numbers`, `expect caret drawn at`, `expect no caret drawn`, `expect
selection drawn` and `expect no selection drawn`, `expect found word drawn` and `expect no found word drawn`, `expect misspelled words underlined`, `expect focus on <control> drawn`
and `expect focus on <control> not drawn`, and `expect toolbar at`. `expect frame like`, `expect over the selection
like` and the device pixel expectations draw it into pixels. `expect blocks drawn` passes when the frame drew a glyph
run labelled with a block.
`expect paper in place of blocks` still read the app's records (`docs/not-yet.md`), and those
that say a state rather than a drawing stay on the app: `expect viewport offset`, `expect bounce`, `expect no toolbar` (the toolbar is not shown
taking presses, though it may still be drawn fading out), `expect
toolbar controls` and the sidebars' places. `expect control for`, its `ink at` form, and `press control for` and
`click control for` find the control through the app's control descriptions (below).

**Blocks.** The notebook's drawing labels each glyph run of a block, its list marker's among them, with the block's
id (`GlyphRun::label`), and a block's runs are all placed from the top left corner of its text. So a block's place on
screen is read from its runs: their origin, the rightmost for a list item, less where its text sits in it (its indent
and list marker across, the space above it down, `NotebookApp::block_text_offset`). A label is needed because place
alone is ambiguous: the runs of the sidebars, a menu, the toolbar or a dialog lie over the notebook view's, and a list
drag draws a lifted item over other blocks. The runs a clip hides count, as the lines of a block partly out of the
viewport are. The blocks checked are those the app records it drew and placed in the frame, in notebook order; a
block the frame drew no run of fails as not drawn, except one that draws no glyphs (blank, or an untouched section
break), whose place is the app's record.

- `expect block tops` is each block's place on screen plus the viewport offset and the bounce the frame was drawn
  with, up to the whole pixel, since a scroller's fraction of a pixel draws the notes up by under one. A block a list
  drag draws away from its place shows no block top, so its block top is the app's record.
- `expect blocks drawn at`, `expect note … drawn at` and `expect lifted item drawn at` are each block's place on
  screen as read.
- `expect no drift` compares where the runs of each block drawn in both of the last two frames lie with how far
  scrolling and the bounce moved the notes between them, as the app counts the scroll
  (`NotebookApp::drawn_scrolled_distance`); a move of a pixel or more beside them is drift. The viewport offset alone
  would not do, since keeping the viewport anchor changes it without moving what is on screen.
- `expect drawn note dates` reads the characters of the runs labelled with each note's id, through the font's `cmap`
  table, and the point they are placed from.
- `expect list numbers` reads, for each block, the characters of its run left of its text, through the font's `cmap`
  table, and takes the number before a full stop.

**The caret** is a fill in the theme's ink, as wide as the caret at the text size and taller than wide. `expect caret
drawn at` passes when one lies at that point, and `expect no caret drawn` when none is drawn.

**The selection and the found word** are the fills in the theme's colour for them, at any opacity.

**The toolbar** is a rounded rectangle in the kit's row fill drawn just after the shadow it casts in the row shadow,
read where the display list lays them out before the fade and the scaling the toolbar comes and goes with.
`expect toolbar opacity` reads the opacity the fades of the groups around that rectangle leave it at, 0 when the
frame draws no toolbar, and `expect toolbar scale` the innermost scaling around it, with its fixed point placed in the
app area; a frame that draws no toolbar has no scale to check. A toolbar placed but faded to nothing is not in the
display list, so while the toolbar's opacity is 0 `expect toolbar at` reads the app's record.

**Controls** are found by their descriptions (`DescribesControls`): the new note control by its name, the more menu's
item that opens the edit menu as the more menu's part, and a control of the toolbar's row as the toolbar's part with
the label the toolbar's tables give its action. The rectangle is what shows of the control, cut to the toolbar's bar;
a control none of which shows is none. The new note control a pull draws has no description and is found where the
app records it drew it.

**The check after every frame.** After each `refresh` and `force frame` that drew, the runner checks the app's records
of that frame against the display list and fails the step that drew when they disagree, naming both, whatever the
script expects after it. The state expectations (`expect viewport offset`, `expect strip offset`, the sidebars'
places) stay on the app, tied to the list by this check. It reads the items where the list lays
them out, before clips, fades and scalings, and checks:

- each block the app records it drew (`NotebookApp::drawn_blocks`) against its glyph runs, read as `expect block tops`
  reads them: the block top they give is the recorded one. A block a list drag draws away from its place and one that
  draws no glyphs are left out, as there; so is a block the frame drew no run of while the notes are drawn with a
  bounce, since the app's record still names the blocks a bounce moves out of the viewport (#374);
- the caret the app records (`NotebookApp::drawn_caret`) against a caret filled in the ink at that rectangle;
- the toolbar the app records shown, while its opacity is above 0, against a rounded rectangle in the row fill with
  its shadow at that rectangle, and each control the app describes wholly inside it against
  an item laid out inside the control's rectangle, but for the platform's paste control, which the host draws;
- each sidebar that shows beside the notebook view, while its chrome is not faded to nothing, against a fill of the
  paper at the rectangle it shows, to a hundredth of a pixel; and each sidebar that shows on the strip against a fill
  of the paper over the whole pane it is laid out in, to half a pixel, since the kit rounds a pane's offset to whole
  device pixels; there the failure names the strip's offset.

The check reads the frame `ScriptHost::last_frame` gives, so it runs on the script driver too, and not on a host that
keeps no frame.

**Keeping it so.** `cargo xtask check drawn-expectations` (rule 23 of `docs/architecture.md`) fails when a function of
the runner other than the check after every frame calls one of the app's records of a drawing, a public method of
`notebook-app` with `drawn` in its name, such as `NotebookApp::drawn_blocks` or `selection_rects_drawn`, or
`block_text_offset`, naming the file, the function, the record and the line. The expectations that still read one,
each for a reason `docs/not-yet.md` gives, and those that read a record of a state, are listed in `exceptions.txt` by
function and record.

The reading, `notebook_test_support::drawn_items`, turns the frame into a flat list of drawn items in drawing order:
the display list, slots and all, which draw nothing. It goes down into every clip,
fade and scaling, and each item comes out as a host would show it: in the app area's coordinates, scaled by every
scaling around it, cut to every clip around it (an item wholly outside one is left out), and with the opacity of
every fade around it multiplied into its colour's alpha (an item that ends up clear is left out). Each item is one of
these, written in `expect drawn in` as shown:

| Item | Written | Its rectangle |
|---|---|---|
| A fill | `fill <colour> <x> <y> <w> by <h>` | The rectangle filled |
| A fill fading to clear downwards | `fill fading down <colour> ...` | The rectangle filled |
| A rounded rectangle | `rounded rect <colour> <x> <y> <w> by <h> radius <r>` | The rectangle, corners and all |
| A rounded rectangle's shadow | `shadow <colour> <x> <y> <w> by <h> radius <r> drop <d> blur <b>` | The rectangle that casts it |
| A stroke | `stroke <colour> <x> <y> <w> by <h> width <w>` | The box of its path's points, control points included, widened by half the pen |
| A filled path | `filled path <colour> <x> <y> <w> by <h>` | The box of its path's points, control points included |
| A glyph run | `text <colour> <x> <y> <w> by <h> "<font's full name>" <axis> <value> ... size <s> baseline <b>` | Its ink: the boxes of its glyphs' outlines |

A colour is written by its name in the notebook's theme or the kit's, for the appearance the app draws in now, which
is what it last asked the host for, or the platform's own where it asked for that (`paper`, `ink`, `checked ink`, `highlight`, `separator`, `selection`, `found word`, `misspelled word`, `row edge`, `row fill`, `floating control
fill`, which is a finger's, `row shadow`,
`menu highlight fill`, `on fill`, `held fill`, `divider`, `segment track`, `segment on fill`, `form control track`, `form
control fill`, `slider fill`, `focus ring`, `disabled ink`, `label highlight`, `marked row fill`, `list row outline`, `secondary ink`, `panel fill`, `destructive`, `on destructive`, `field
fill`, `text selection`, `scrim`, `panel shadow`; a failure writes the first of these that has the colour), and as
`#rrggbbaa` otherwise, as a faded item's is. A script that pins a named colour's own value, as
`settings-pane-sliders-and-segmented-controls-in-ios-s-colours` does, writes it as `#rrggbbaa` too. A glyph run's font is its full name from the font's `name` table, such as
`"Inter Italic"`, followed by each variation axis the run sets, by its tag, at its value in the axis's units to a tenth,
as in `"Inter Regular" opsz 14 wght 700`; none when the run leaves every axis at its default. Its baseline is the first
glyph's, and its size is in pixels per em. Numbers are pixels, written and compared to a hundredth.

A stored image does not stand alone. A script that compares a frame with one also says in `expect drawn in` lines,
or another literal expectation, what the image is there to show, such as the divider of a section break, the font an
emoji is drawn in, the fade under the status bar, the new note control's fade and armed look, or a dialog's
scrim. A change to that behaviour then fails on a line that names it and not only on a picture, and
drawing every image again leaves each behaviour checked.


### The sidebars

| Step | Meaning |
|---|---|
| `window grows on either side`, `window grows on the right only`, `window grows never` | The host reports from now on that it can widen its window on either side, only on the right, as on Wayland, or not at all, as while maximised: a `StateChanged` with `window_growth` changed. Only the test host can. |
| `window enters full screen`, `window leaves full screen` | The window of `host macos desktop` goes into full screen, where its title bar covers nothing, its own buttons are gone from the app area and it cannot grow, or comes out and has them again: a `StateChanged`. The app area keeps its size, which `app area` changes. Only the test host can. |
| `widest app area <w>` | From now on the test host widens its app area for a growth the app asks for only up to `w` pixels, as a screen's width bounds a window's. Only the test host can. |

| Expectation | What it checks |
|---|---|
| `expect notes sidebar shown <x> <y> <w> by <h> progress <p>` | The part of the app area the notes sidebar covers now, and how far open it is from 0 to 1, each to a hundredth; a closed sidebar is `0 0 0 by <h> progress 0`. With a finger it is the part of the screen the notes sidebar covers on the strip, and its progress is how far the strip has moved towards it. |
| `expect info sidebar shown <x> <y> <w> by <h> progress <p>` | The same for the info sidebar, which a closed one gives as `<area width> 0 0 by <h> progress 0` |
| `expect text column <x> <y> <w> by <h>` | Where the text column lies now: the part of the app area the notebook view lays its text in, with the side margin on each side, to a hundredth of a pixel |
| `expect strip offset <x>` | With a finger, how far right the strip of the notes sidebar, the notebook view and the info sidebar lies of where the notebook view fills the screen, to a hundredth: the width with the notes sidebar open, 0 with neither and -0.6 of the width with the info sidebar open. It fails where the sidebars lie beside the notebook view. |
| `expect least window size <w> by <h>` | The least size of the window's inside the app last asked for (`SetMinimumWindowSize`). The test host and the script driver keep it without keeping the window to it, so a script may use any app area. |
| `expect window growths <left> left <right> right, ...` | The growths of the window the app asked for since the last such expectation (`GrowWindow`), each how far on the left and on the right, to a hundredth; `expect window growths none` when there were none. The test host makes each at once, up to the widest app area. |
| `expect window buttons opacities <o>, ...`, `expect window edge opacities <o>, ...` | The opacities of the window's own buttons, or of its bright edge, the app asked the host for since the last such expectation (`SetWindowButtonsOpacity`, `SetWindowEdgeOpacity`), in order, each from 0 to 1 to a hundredth; `none` in place of the list when there were none. The host draws both, so no frame shows them. |
| `expect opacity of <region> <o>, ...` | How opaque each chrome region named is drawn now, from 0 to 1 to a hundredth: `notes sidebar`, `info sidebar`, `notes sidebar button` or `info sidebar button` (`docs/design/sidebars.md`, "When chrome fades"). A closed sidebar reads the level it would show at. It fails on a host whose pointer is a finger, which has no sidebars yet. |

### Menus of the platform's

On a host `showing the platform's menus`, the steps and expectations of controls read and choose from the open menu as
they do from one the kit draws, so a script may name a host of each kind. The test host holds the menu the app asked for:

- `click`, `tap` or `release on` an item chooses it. On a greyed item, or on a line that opens a submenu, it does nothing.
- `press key escape`, or a press anywhere else, closes the menu, and the app sees neither. Any other key does nothing,
  since which item the platform highlights is its own (`docs/not-yet.md`).
- A submenu's items are always there, inside the line that opens it, and are named with it where two would read the
  same, such as `menu item "Work" in menu item "Move to Notebook"`.
- A row of buttons is a `group "Button Row"` in the place where the app lists it, though the iPhone shows it at the top.
  Its buttons are menu items named by their whole label, and each reads its picture and its short word, as in
  `expect menu item "New Notebook…" reads "plus over New"`.
- An item has no place. The menu is described with no size at the point it opens at, or at the top left corner of the
  control it opens from, as in `expect menu "recieve" at 160 262, 0 by 0`. Where the platform then puts it is not checked.

The spelling bar (`docs/design/spelling.md`, "The iPhone") is the app's own on such a host too, and is described as a
menu whose items have places, so these steps and expectations read it and choose from it with its place and size, as in
`expect menu "recieve" at 16 285, 241 by 50`, and its keys move among its items.

### Alerts of the platform's

On a host `showing the platform's menus and alerts`, the steps and expectations of controls read and answer the open
alert as they do a dialog the kit draws. The test host holds the alert the app asked for:

- It reads as a modal `dialog` with its `text`, its `text field`, with the problem the app last told of, and its buttons.
  None has a place, and only the field is `focused`: the platform's focus among the buttons is its own. So an expectation
  with `button "Cancel" focused` is for the kit's dialog alone.
- `click`, `tap` or `release on` a button presses it, and does nothing on a disabled one.
- `press key escape` presses Cancel. `press key return` presses the default button that is not disabled, and never a
  destructive one.
- `type`, `press key backspace`, select all and `input method commits` change the field's text, whose caret stays at its
  end, and `expect field selection` reads its selection. Any other key, and a press anywhere else, does nothing.

### The day picker of the platform's

On a host `showing the platform's menus and alerts and day picker`, Set Written Date opens on iOS a day picker the test host
holds as state. It has no controls to name, since the platform draws it. Any key and any press does nothing while it is
open. Only the test host can take the steps, which fail while no day picker is open.

| Step | Meaning |
|---|---|
| `person picks day <yyyy-mm-dd>` | The person picks the day in the open day picker, in whatever month it is. The app hears nothing yet. |
| `person presses done in day picker` | The picker closes and the app is answered with the day picked |
| `person cancels day picker`, `person drags day picker away` | The picker closes and the app is answered with no day |

| Expectation | What it checks |
|---|---|
| `expect day picker "<label>" on <yyyy-mm-dd>` | A day picker with this label is open, with this day picked |
| `expect no day picker` | None is open |

### The menu bar

| Step | Meaning |
|---|---|
| `choose menu bar item "<label>"` | The person chooses the item of the menu bar that reads `label`, by the pointer or its key: a `MenuBarItemChosen` with the action the app gave the item. It fails while the item is disabled. Only the test host can (`docs/not-yet.md`). |

| Expectation | What it checks |
|---|---|
| `expect menu bar items enabled "<label>", ...`, `expect menu bar items disabled "<label>", ...` | Whether the person could choose each item now, where an item that turns on the clipboard is looked up in what the script's clipboard holds |
| `expect menu bar items checked "<label>", ...`, `expect menu bar items unchecked "<label>", ...` | Whether each item has a check mark |
| `expect menu bar asked for`, `expect menu bar not asked for` | Whether the app asked for a menu bar (`SetMenuBar`) since the last such expectation, or since the start |
| `expect menu bar application menu holds "<label>" key <k> for "<action>", ...` | The items the app last asked for at the top of the application menu, in order, each written as below |
| `expect appearance asked light`, `expect appearance asked dark`, `expect appearance asked platform's` | What the app last asked the host to draw in (`SetAppearance`): always light, always dark, or the platform's own, as the mode in effect says |
| `expect menu bar menu "<title>" holds "<label>" key <k> for "<action>", ...` | The menu of that title in the menu bar the app last asked for (`SetMenuBar`), with every item in order: what it reads, its key with the command modifier, or `none`, and the name of the action it sends. `alt`, `shift` or both stand before a key held with them. After the action, `disabled` is an item that cannot be chosen, and `while clipboard holds "<format>" or "<format>"` one that can while the clipboard holds one of those formats. `checked` after that is an item with a check mark. `separator` in place of an item is a separator, and `submenu "<title>" holds <items> end` a submenu |

The notes sidebar is described as `group "Notes Sidebar"` while any of it shows, and its button as
`button "Show Notes Sidebar"`, shown `on` while the sidebar is open. Inside the group, the note list is
`list "Note List"`, a row for each note whose label is its note preview, or "New Note" for a blank note, and whose value
is its date, `marked` for the note being read; under it, `text "<n> notes"`, or `text "No Notes"` and the hint for an
empty notebook. The info sidebar is described likewise as `group "Info Sidebar"` and `button "Show Info Sidebar"`.
Inside it, each header that shows is `group <n> "Note Dates"`, numbered by its note's place in the notebook from 1, at
the part of it in view, up to the window's top on the desktop, and holds `button "Created"` and `button "Edited"`, each
reading its date in words, as in `expect button "Edited" in group 2 "Note Dates" reads "5m ago"`. A press on either
switches every date between how long ago and in full.

### The platform sheet

The steps about a platform sheet (`docs/design/platform-sheet.md`) are for a scene whose host shows them, `host ios`.

| Step | Meaning |
|---|---|
| `finger pans <n> pixels up` or `down` `at <x> <y> in sheet` | The step of the scrollers' section, from a place in the sheet area. Mostly down, it dismisses the sheet as `person dismisses sheet` does, unless a scroller under the place can go back, which moves instead. Where the app answers `HitKind::Toolbar` or `HitKind::KeepsPans`, or `HitKind::Control` with no scroller under the place, no pan begins and the touch goes to the app. When a pan begins, the app is sent the finger's `Down` and then its `Cancel`, whatever lies under the finger. |
| `person dismisses sheet` | The person drags the platform sheet down until it is gone: a `StateChanged` without it and then a `SheetDismissed`. It fails while no sheet shows. Only the test host can. |
| `keyboard covers <n> pixels of sheet`, `keyboard covers <n> pixels of sheet and makes it <m> pixels taller`, `keyboard uncovers sheet` | An on-screen keyboard raised for a field of the sheet covers the bottom `n` pixels of the sheet area, which the platform makes `m` pixels taller than the app asked while the keyboard is up, or goes away: a `StateChanged` with another `HostState::sheet`. `AppArea::keyboard` is `None` after it. The keyboard goes with the sheet. It fails while no sheet shows. Only the test host can. |

| Expectation | What it checks |
|---|---|
| `expect sheet <w> by <h>` | The host shows a platform sheet whose area is this large |
| `expect no sheet` | The host shows no platform sheet |
| `expect sheet drawn`, `expect no sheet drawn` | Whether the last frame holds a display list for the sheet area that draws something |
| `expect sheet draws no background` | The last frame draws something in the sheet area and fills no rectangle as large as the area, so that the platform's own background shows |

A point or a rectangle followed by `in sheet` is one of the sheet area, counted from its top left corner, in every step
that takes a point and in `expect <control> at`, such as `finger down at 100 40 in sheet` and `expect button "First" at 20
20, 80 by 28 in sheet`. Without it the place is in the app area.

### A control by its role and label

Every control carries a role and a label (`docs/design/components.md`, "Roles and labels"), and a script names a
control by them. The steps below come with the tickets that build the controls (#127, #129, #142); until a control
is described, a step that names it fails as for any control that is not there. Built so far (#142): the control
names, with a number and `in`; `click`, `press`, `release on`, `right click`, `move pointer to`, `tap` and `finger
down on` a control; and the expectations `at`, `no`, `is` and `holds`. A control described with no width or no height,
such as a toolbar control scrolled wholly out of the bar, cannot be pressed: the step fails, saying so. After every
step the runner reads the descriptions, and a control described with an empty label fails the step. Built by #127:
the scene line `controls <page>` with the page `list`, `press key`, `reads` and `counts`. Built by #132: the page `calendar`. Built by #130: the pages
`field` and `dialog`, `has problem`, `expect focus on` (without `drawn`), `expect field selection`, the rule for a
dialog, and on a page of controls `type`, the input method's steps, `expect composing range` and `expect clipboard
plain text`. Built by #360: `expect focus on <control> drawn`. Built by #573: `expect focus on <control> not drawn`.
Built by #198: on a page of controls `expect frame like`. Built by #703: `expect <control> steps`, and on a page of
controls `appearance changes to`.
`finger moves` and `finger up` come with the tickets that need them.

A control is written `<role> "<label>"`:

- The role is one of `button`, `menu button`, `segment`, `group`, `list`, `list row`, `menu`, `menu item`, `text field`,
  `slider`, `dialog`, `calendar`, `day`, `heading`, `text` and `text area`. The label is the control's whole label, in
  quotes, compared exactly.
- A number after the role, as in `list row 3 "Groceries"`, names the third control of that role and label, in the
  order the app describes them. A list row's number is its place in its list, from 1, so a row keeps its number
  whichever rows are built, and `list row 3` with no label names the third row whatever it says.
- `in <role> "<label>"` after it, as in `button "Restore" in list row "Groceries"`, names the one inside that
  control, at any depth.
- A step fails when no control matches, saying which controls of that role the app describes, and when more than
  one matches, saying where each is. While a dialog shows, only the dialog's own controls match.

The runner finds the control in what the app describes after the step before
(`interface_kit::DescribesControls`), and sends the app input at the middle of the control's rectangle, through the
host, as `click at` does. On the script driver it gives the real program the same input.

| Step | Meaning |
|---|---|
| `controls <page>` | A scene line, in place of `library` or `note`: run against the kit's test app, `ControlsApp` in `host-test-apps`, showing that page of controls, such as `controls list` or `controls menu`. It needs a host and an app area and no launch time. The page `list` is a list labelled "Rows" of 40 rows down the left of the app area, 260 wide, with the keyboard's focus: row n reads "Row n" over "Second line n", and a press or Return on a row marks it and reveals it. The page `menu` is a menu button labelled "Fruit" at 20 20, 120 by 28, whose menu, labelled "Fruit" too, holds "Apples" checked, "Apricots" with the second line "Dried or fresh", a section line, "Bananas" disabled, "Berries" with a submenu of "Blackberries" and "Blueberries", another section line and "Throw Away", destructive; a press on the button, or Down, Return or Space, opens the menu, a secondary press anywhere else opens the same items at the pointer, and a text says "Nothing Chosen" or "Chose" and the item chosen last; a second menu button, "Low Fruit", as large and as far left, lies 20 above the bottom of the app area and opens the same items in a menu labelled "Low Fruit"; a third, "Our Fruit", as large, at 260 20, opens them in a menu labelled "Our Fruit", which is the kit's on `host ios showing the platform's menus` too (#1168). Such a script takes the screen's, time's, the app area's, the mouse's, the wheel's, the fingers' and the keys' steps, `move scroller` and `expect scroller <name> at` on a host that owns its scrollers, the steps that name a control, and `expect frame`, `expect no frame`, `expect frame like`, `expect handled` and `expect ignored`; every other step fails there. It runs on the test host only: the script driver passes it over. The page `field` (#130) is a rounded text field labelled "Name" at 20 20, 240 wide and as tall as the theme's field, with the placeholder "Untitled" and the keyboard's focus, and a text that says "Nothing Submitted", "Submitted" and the text after Return, or "Cancelled" after Escape; it is the kit's views (#333), the field named `name field` and the text `finish words`; its scripts also take `type`, the input method's steps, `expect composing range`, `expect clipboard plain text`, the clipboard being one the run keeps, which answers every write and read at once, `expect drawn again` and `expect nothing drawn again`. The page `dialog` (#130) has a text "Fruit: Apples", a button "Rename…" at 20 20 that asks "Rename Fruit" for a name in a dialog with a field labelled "Name", refusing an empty name and "Pears" in any case once the name changed or Return was pressed, and a button "Throw Away…" at 160 20 that asks "Throw Away Apples?" with a destructive button. Two more, "Our Rename…" at 20 100 and "Our Throw Away…" at 160 100, ask the same in dialogs that are the kit's on `host ios showing the platform's menus and alerts` too (#1169). The page `calendar` (#132) is a button "Choose Day" at 20 20, 120 by 28, whose press, Return or Space opens a calendar's panel labelled "Day" below it, with 10 November 2026 chosen and 22 November 2026 as today, in English with weeks from Sunday, and a text that says "Day" and the day set last, as "Day 10 November 2026". Another button "Our Choose Day" at 20 60, as large, opens the same, and on `host ios showing the platform's menus and alerts and day picker`, where "Choose Day" opens the platform's, it still opens the calendar (#1170). Its scripts also take the steps of the platform's day picker. The page `views` (#327) is the kit's views alone, with the check for missed reads on: two buttons "First" and "Second", 100 by 28 at 20 20 and 128 20, named `first button` and `second button`, and below them a text named `pressed words` that says "Nothing Pressed", or "Pressed" and the button pressed last; its scripts also take `expect drawn again` and `expect nothing drawn again`. The page `layer` (#329) is the kit's views alone too, with the check for missed reads and the item check on: a button "Move", 100 by 28 at 20 20, named `move button`, and a pane 160 by 80 at 20 60, named `pane`, filled with the row fill, which declares a layer and holds the words "Pane", named `pane words`; each press of the button moves the pane 40 right through its group's offset alone, and its scripts take the same steps as the page `views` and `expect drawn in`. The page `animation` (#345) is the kit's views alone too, with both checks on: buttons 64 by 28 at 20 20, 92 20, 164 20, 236 20 and 308 20, "Ease", "Spring", "Coast", "Level" and "Grow", named `ease button` and so on, the first three moving a box 60 by 40 at 20 70, named `box` inside a view named `box animation`, 200 right or back by an eased move of 300 ms slow at both ends, the theme's spring or the theme's coast; a drag moves the box across, and its release springs it to whichever end is nearer where a coast from there would rest; a coasting box 60 by 40 at 20 130, named `coasting box` inside `coasting box animation`, moves with a drag and coasts on when let go; a meter 200 by 12 at 20 190, named `meter`, fills from its left by its level, a quarter or three quarters, moving between them over 200 ms at each press of "Level"; and a panel 200 wide at 20 220, named `panel` inside `panel and glider`, holds "Panel" and, after a press of "Grow", "Grown", named `grown words`, with a box 60 by 20 below it, named `glider`, that glides on the theme's spring to where layout puts it. Its scripts take the steps of the page `layer`, `expect layer groups covering`, `repeat`, and `finger down at`, `finger moves to`, `finger up at`, `finger cancelled at`, `second finger down at`, `second finger moves to`, `second finger up at` and `right click at`. The page `store` (#346) is the kit's views alone too, with the check for missed reads on: a button 100 by 28 at 20 20, named `form button`, labelled "Close Form" while the form shows and "Open Form" while it does not; below it the form, open at the start, whose draft and step are a store in its scope, named `form` in the record of actions: a rounded text field labelled "Name", named `name field`, whose text is the draft; a text named `draft words`, "No Draft" or "Draft" and the draft; buttons "Back" and "Next", 60 by 28, named `back button` and `next button`, of a stepper with an action type of its own, around a text named `step words`, "Step 1 of 3" to "Step 3 of 3"; and a button "Done", 100 by 28, named `done button`, which, as Return in the field does, sends the page one action, which a text below the form, named `done words`, shows as "Done", the name, "at step" and the step, and "Nothing Done" before; Escape in the field empties the draft, and closing the form drops its store. Its scripts take the steps of the page `field` and `expect actions applied` and `expect no actions applied`. The page `bar` (#601) is the kit's bar of views: a bar of glass at 20 20 holding the buttons "Bold" and "Italic", 26 by 26, showing "B" and "I", a divider, the worded button "Clear", a segmented control (#617) of the segments "Large Heading", "Small Heading" and "Body", 30 by 26, showing "T1", "T2" and "Aa", and the buttons "Undo", showing "U", and "Add", showing a plus (#615), or the word "Added" and so labelled while "Undo" is enabled (#652), named `bold button`, `italic button`, `large heading segment` and so on, each sending its press when let go over it, "Bold" shown on after an odd number of its presses, "Undo" disabled until an odd number of presses of "Add" and a segment, "Large Heading" at the start, chosen by its press; below it a text named `pressed words`, "Nothing Pressed" or "Pressed" and the button or segment pressed last; at 20 104 a button "Fade", 100 by 28, named `fade button`, which fades the bar after an odd number of its presses, and beside it, as large (#652), at 128 104 "Show Paste", named `show paste button`, which shows or hides a divider and the worded button "Paste" before "Select All" on the narrow bar, and at 236 104 "Dark", named `dark button`, which shows both bars in the dark theme or the light; and at 20 140 a narrow bar 100 wide (#616), which scrolls its buttons "Underline" and "Strikethrough", showing "U" and "S", "Select All" and "Cut" sideways, named `underline button` and so on, a group labelled "Narrow Bar" (#653); beside it, as large as "Fade" (#653), at 236 144 "Jump Back", which has the narrow bar jump back to its leading end, and at 236 172 "Hide", which hides that bar after an odd number of its presses, though it is drawn still, faded. Its scripts take the steps of the page `views`, `expect drawn in`, `finger down at`, `finger moves to` and `finger up at`. The page `form` (#753) is the kit's form across the app area: a group "Profile" holding a row "Name" with a rounded text field labelled "Name", 200 wide, marked while it is empty, as at the start, with the problem "A name is needed." and while it holds the word "Nobody" with "Nobody is not a name." (#756), and a row "More" with a button "Show Nickname", which shows the row "Nickname", with a text field labelled "Nickname", below it and then reads "Hide Nickname", and hides it again; and a group "Layout" holding a row "Wide" with a button "Wide", 300 by 28, which goes below its label in a narrow room, and a button "Across", 28 tall, across the whole width; and a group "Choice" (#754) holding a row "Size" with a segmented control of the segments "Small", "Medium" and "Large", "Medium" chosen at the start, each chosen by its press or by Left and Right from the one beside it, and a row "Colour" (#755) with a menu button "Colour" that reads the colour chosen, "Green" at the start, and opens a menu of "Red", "Orange", "Yellow", "Green", "Blue" and "Purple"; and a group "Slider" (#703) holding a slider "Amount", across the whole width, from 0 to 100 with a default of 40, at 60 at the start, reading as "60%". The page scrolls where the app area is lower than it. Below the form a text says "Chosen" and the size chosen, as "Chosen Medium", and another "Colour" and the colour chosen, as "Colour Green". Below them a group "Date" (#830) holds a row "Pattern" with a rounded text field labelled "Pattern", 200 wide, which follows the pattern last typed or put by a button, "d MMMM" at the start, and is marked while its text is empty with "A pattern is needed." and while it holds a "Q" with "Q is not a code.", neither of which it stores as typed, and the buttons "Usual Pattern", which stores "d MMMM", and "No Pattern", which stores an empty one, each 28 tall across the whole width; a text below says "Stored" and the pattern stored, as "Stored d MMMM". It is the kit's form (`form.rs`), not the page `store`'s view named `form`. Its views are named `name field`, `nickname field`, `more button`, `wide button`, `across button`, `size segmented control`, `small segment`, `medium segment`, `large segment`, `colour menu row`, `amount slider`, `chosen size words`, `chosen colour words`, `pattern field`, `usual pattern button`, `no pattern button` and `stored pattern words`, and its scripts take the steps of the page `field`, `expect drawn in`, `repeat`, and the wheel's, the finger's and the host scroller's steps, which scroll it. The page `overlay` (#757) is a button "Open Overlay" at 20 20, 120 by 28, which opens an overlay of views, and under where the overlay's panel lies a list labelled "Rows" at 180 20, 200 by 260, of the rows of the page `list`; the overlay's panel at 180 20, 200 by 240, holds the buttons "First" and "Second", 80 by 28, at 190 30 and 278 30, each on the on fill, or the held fill while pressed, a scroll view named `overlay lines`, 180 by 100 at 190 66, of ten texts "Line 1" to "Line 10", named `overlay line 1` to `overlay line 10`, each 20 tall, a button "Close" at 190 174, which shuts the overlay, as Escape and a press outside the panel do (#782), and a handle 40 by 28 at 190 210, named `overlay handle`, on the on fill, which a drag moves across and which rests where it is let go, up to 140 right. Beside them the texts "Pressed" and the overlay's button pressed last, or "Pressed Nothing", "Over" and the overlay's button the mouse is over, or "Over Nothing", "Scrolled" and how far the scroll view has scrolled, and "Handle at" and how far right the handle rests. The page has a text field of its own, "Page Word" at 20 230, 120 by 28, named `page field` (#759), first of its Tab stops. A second button, "Open With Field" at 20 160, 120 by 28, opens the same panel with a text field labelled "Word" in it, 92 by 28 at 278 174, beside "Close", its handle at 190 218, and under the handle, at 290 218, 60 by 28, a view named `overlay paste place`, which the platform's paste control lies over on a host that has one (#1162), and a text at 20 200 reads "Typed" and the field's text, "Submitted" and its text after Return, or "Cancelled" after Escape; the panel "Open Overlay" opens holds no field, so Tab goes round its three buttons (#796); the button, the field and the text are named `open with field button`, `overlay field` and `overlay field words`. A third button, "Open With Menu" at 20 264, 120 by 28, named `open with menu button` (#760), opens that panel with the field and, in place of the handle, the page `menu`'s menu button "Fruit", 80 by 28 at 190 210, named `overlay menu button`, whose menu opens with its first item highlighted by a key, and the page `dialog`'s button "Rename…", 80 by 28 at 278 210, named `overlay rename button`; the texts at 20 304 and 20 328 say what those pages' texts do, as "Nothing Chosen" and "Fruit: Apples", below an app area 300 tall. Its scripts take the steps of the page `views`, `expect drawn in`, `repeat`, the finger's steps and the wheel's, `type`, the input method's steps, `expect composing range`, `expect no composing range`, `expect field selection`, `platform sends select all`, `expect text input requests`, `expect caret rect at`, the steps about slots, the paste control and `expect finger at`, and in `instruction-counts` `count instructions from here`. The page `panel` (#197) is a button "Open Panel" at 20 16, 120 by 28, named `open panel button`, whose press opens the kit's panel, titled "Panel" and named `panel`, over the page `list`'s list of rows, which spans the app area from 46 down. The panel's body, 420 tall, holds a button "First", 80 by 28, named `first button`, a text field "Word", 160 by 28, named `panel field`, fourteen texts "Line 1" to "Line 14", each 20 tall, and a button "Last", 80 by 28, named `last button`; with a finger, as under `host ios`, the panel is a sheet, whose header holds "Done", named `panel done`; the text at 160 21 reads "Pressed" and the panel's button pressed last, or "Pressed Nothing". Its scripts take the steps of the page `views`, `expect drawn in`, `finger down at`, `finger moves to`, `finger cancelled at`, `expect actions applied`, `finger up at`, the wheel's, `type`, `force frame`, `expect no actions applied`, `expect nothing drawn again`, `appearance changes to`, `app area`, `covered insets`, `keyboard shows`, `keyboard hides` and `expect frame like`. The page `sheet` (#971) is a button "Open Sheet" at 20 66, 120 by 28, named `open sheet button`, whose press asks for a platform sheet 200 tall, over the page `list`'s list of rows, which spans the app area from 104 down; the text at 160 71 reads "First", how often the sheet's button was pressed, "Amount" and the slider's amount. The sheet holds a button "First" at 20 24, 100 by 40, named `first button`, a button "Close" at 140 24, as large, named `close button`, which closes it, a slider "Amount" at 20 96, 240 wide, named `sheet slider`, from 0 to 100 and at 60 at first, and a rounded text field "Word" (#1059) at 20 156, 240 wide, named `sheet field`, beside which, at 280 156, 80 by 36, lies the platform's paste control on a host that has one, under a view named `sheet place over paste`, 24 by 36 at 336 156 and filled green, whose press counts as one of "First". They lie in a scroller "page sheet", 420 tall, which ends with the words "The End" at 20 382, named `sheet end words`. The page has a text field of its own, "Page Word" at 20 20, as wide, named `sheet page field`. Its scripts take the platform sheet's steps, the fingers', `finger pans`, `platform selects`, `platform ends text input`, `expect text input requests`, `expect caret rect at`, `expect selection rects answered`, `expect field selection`, the steps of the page `field`, `expect scroller`, the keys', the steps about slots, the paste control and `expect finger at`, and those of the page `list`. The page `gestures` (#1174) is made of views that declare gestures (`docs/design/gestures.md`): the page itself, a drag to the left and the right; `card` at 20 20, 160 by 60, a tap, a double tap, a hold and a drag to the right, with a view that only draws over its lowest 20 points; `pull` at 20 100, 160 by 120, a drag down that goes first while the scroll view `lines` in it is at its top; `badge` at 120 180, 40 by 40, over the lines and beside them in the tree, a tap; and `tile` at 200 100, 160 by 120, a tap, holding at 220 120, 80 by 28, a button "Older" of the older routing. A button "Cover" at 200 20, 80 by 28, opens an overlay whose panel `cover`, at 20 20, 160 by 180, takes a tap. `photo` at 270 232, 110 by 60, has a pinch and a drag to the right that run together; `chip` at 300 20, 80 by 28, a hold that goes on as a drag; `grip` at 300 56, as large, everything; and `scratch` at 20 264, 160 by 28, `there and back`, down and back up, by a recognizer of the page's own (#1177). Its scripts take the steps about touches that follow. |
| `expect touch won by "<gesture>"`, `expect touch won by none` | Which gesture won the last finger's or mouse press's contest, by its view's name and its own, such as `"card double tap"`, `"lines scroll"` for a scroller the kit scrolls, `"older button press"` for a press of the older routing that the lift acts on, with `hold`, `drag`, `swipe` or `pan` in place of `press` for its other gestures, `"older routing"` for one of its views that took the finger as it went down, or the name of one of the platform's below. `cancelling "<gesture>", ...` after it names every other that was still in the contest as that moment came, from the innermost view's out and the platform's last; without it there was none. `beside "<gesture>"` before that names one declared to run together with the winner that won too, and `leaving "<gesture>", ...` at the end those that may still win beside it. Only on the page `gestures`, as the next two |
| `expect touch undecided between "<gesture>", ...` | The gestures that may still win the touch |
| `platform takes part with scrolls`, `platform takes part with a hold in <x> <y> <w> by <h>`, `platform takes part with sideways drags in <x> <y> <w> by <h>` | From here on the test host has a stand-in for that gesture of the platform's take part in each touch of a finger, but for one that goes down while another is down: the pan of each scroller under it, unless an overlay or the toolbar keeps the finger from it, `"platform scroll of <scroller>"`, on a host that owns its scrollers, which begins once the finger has gone 10 points along its axis and no gesture of the app's may still win; `"platform hold"`, after half a second; and `"platform sideways drag"`, after 10 points. The last two wait for nothing. The one that begins takes the finger from the app, which is sent a `Cancel` |
| `click <control>`, `press <control>`, `release on <control>`, `right click <control>`, `move pointer to <control>` | As `click at`, `press at`, `release at`, `right click at` and `move pointer to`, at the middle of the control |
| `tap <control>`, `finger down on <control>` | As `tap at` and `finger down at`, at the middle of the control |
| `finger moves <n> pixels up` or `down`, `left` or `right` | The finger that is down moves that far from where it is |
| `finger up` | The finger lifts where it is |
| `press key <key>`, `press key <modifiers> <key>` | A key is pressed and released, with exactly those modifier keys held: `tab`, `return`, `space`, `escape`, `backspace`, `delete`, `up`, `down`, `left`, `right`, `home`, `end`, `page up`, `page down`, or one character in quotes, after any of `shift`, `control`, `alt` and `command`. `expect handled` and `expect ignored` look at the press. It is for the keys of the keyboard's focus and of a control; a key that names an action is pressed with `press keys for`, except in a script that checks the keys themselves. |
| `type "<text>"` | As before: the text goes through the text input document, which is the focused text field's while one has the focus |

| Expectation | What it checks |
|---|---|
| `expect <control> at <x> <y>, <w> by <h>` | The app describes the control with its top left corner at that point of the app area and that size |
| `expect no <control>` | The app describes no such control |
| `expect <control> is <state>, <state>, ...` | The control's states are exactly these, in this order when it has them: `disabled`, `on`, `marked`, `focused`, `expanded`, `destructive`, `modal`; `expect <control> is plain` when it has none |
| `expect <control> reads "<text>"` | The control's value: a text field's text, a list row's or a menu item's second line; `expect <control> reads nothing` when it has none |
| `expect <control> steps up and down`, `steps up`, `steps down` | Which way a control's value can go a step, as a slider's |
| `expect <control> has problem "<text>"`, `expect <control> has no problem` | What a text field says is wrong with what is typed |
| `expect <control> holds <control> <state> ..., <control>, ...` | The controls directly inside the control, in order, each with its states after it; `holds nothing` when it has none. For a list these are the rows that are built. |
| `expect list "<label>" counts <n> rows` | How many rows the list has, built or not |
| `expect focus on <control>`, `expect focus on <control> drawn`, `expect focus on <control> not drawn` | Which control has the keyboard's focus, and with `drawn`, also that the last frame drew the focus ring around it: a stroke in the kit's `focus ring` colour, read from the display list ("What the frame drew"), that of the platform sheet for a control that lies there, each edge of whose rectangle lies within the pen's width of the control's edge, inside or out. A list's ring is around the row its keys are on, so `drawn` names the row. A failure says where the frame drew rings of that colour, or that it drew none. With `not drawn`, the last frame drew no such ring around the control in either appearance's colour, as after a press hides it, and a list's names the row as `drawn` does; a failure says the frame drew one |
| `expect field selection <anchor> to <head>` | The selection of the focused text field, in UTF-8 bytes of its text: a dialog's field in the notebook, the page's field on a page of controls |

`press control for <action>`, `click control for <action>` and `expect control for <action>` stay: they name a
toolbar control by what it does, and a control named either way is the same control.

### A script's window starts without focus

A script's window has no keyboard focus until a `window gains focus` step, and the app draws the caret only in a
focused window, so each script that expects a caret drawn, or stores an image of one, gains the focus itself. The
app a `launch again` starts has not been told of any focus either, so the script gains it again after one. The
window does not start with focus, for three reasons:

- A focused window blinks its caret and asks for a wake every interval, so starting with focus would add frames to
  every script that waits, and an `expect no frame` after a wait would fail in scripts that have nothing to do with
  the caret.
- Whether a caret shows at a step would depend on how long the script had waited since the caret last moved, in
  every script; with the focus gained by name, only the scripts about the caret meet the blink.
- The script driver's window passes on none of the platform's focus (`docs/design/driving-a-host.md`), so a window
  that starts without it is the same on the test host and on the real program.

### Several devices

A script whose scene names `sync engine scripted` takes `sync engine sends status <status>`: the engine sends the
app that `Status`, `up to date`, `syncing`, `offline`, `unavailable`, `some unreadable` or `newer format`, and wakes it
as an engine's thread does. The app keeps it as its newest status, which `expect sync status` reads. It also takes
`expect saves told to the sync engine <n>`: how many saves the app told the engine of since the last such expectation,
each of which asks the engine to push at once.

A script whose scene names `devices` takes these steps, and every other step through `on`. Each device's sync engine
is stepped by the runner with no thread: a round runs only at a `sync` step, and takes no host time. Its clock stays
at the server's time and the device's place in the scene in milliseconds, so the first device's library is the
oldest.

| Step | Meaning |
|---|---|
| `on <name>: <step>` | The step, taken on that device, such as `on A: type "Milk"` or `on B: expect note 1 blocks body "Milk"` |
| `time zone <zone>` | The platform's time zone changes to the zone on every device, in the scene's order |
| `sync <name>` | One round on that device: it first joins, when it is on no library yet or was asked to read the key store again, signing in to the oldest library whose key its key store holds, joining it, or starting one; it pulls every page and takes each remote change in, as the engine sends them, then pushes what its change queue holds, until it rests |
| `sync <name> and crash before its bases are stored` | The same until the server has saved the device's push, when the device crashes before it stores the bases: its app and engine end without saving, and it is launched again on its library file at the same wall clock time, with an engine that knows nothing of the round |
| `sync <name> losing its push reply` | The same, the reply to the device's first push of the round lost after the server has saved it |
| `sync <name> with each request taking <n> ms` | The same, each request the device sends moving its clock on by that many milliseconds, as a slow connection would |
| `expect sync statuses told in the last round <status>, <status>` | Each status the device's engine told its app in its last round, in order, by the names `sync engine sends status` takes, such as `syncing, up to date`; `none` when it told none |
| `sync all` | A round on each device in the scene's order, again and again until a turn in which no device took in a remote change or pushed a record; it fails after 4 turns |
| `expect sync status <status>` | The newest sync status the app was told, by the names `sync engine sends status` takes, such as `expect sync status up to date`; `expect sync status none` when the app syncs nothing or was told no status. It needs no devices |
| `remote change puts note <n> block <m> text "<text>"` | A remote change from the scripted sync engine, such as `remote change puts note 1 block 2 text "Milk"`: the block as the library file holds it now, with the text and no formats, against the change number the change queue holds for it now. A script with such a step runs one app that syncs through the scripted engine, whether or not its scene names `sync engine scripted`. It needs no devices, and runs on the test host only |
| `server loses the next reply` | The reply to the next request any device sends is lost after the server has done its work, as a dropped connection loses it; the engine says it is offline |
| `server is full` | The library is counted as holding as many bytes as the server's quota, so a push that adds any is refused and the engine says sync is unavailable |
| `server has room` | The library is counted as holding no bytes, so pushes fit again |
| `server deletes every library` | The server deletes every library it holds, as the owner emptying it by hand would, so every route of each answers `notFound` |
| `server loses the reply to the next pull` | The reply to the next pull any device sends is lost after the server has done its work, whatever requests of joining or signing in come before it; the engine says it is offline. It needs the in-memory server |
| `server starts the next generation of every library` | The server moves every library it holds to its next generation and keeps its records, as the owner resetting it by hand would, so every cursor and push of the generation before is refused with `generationMismatch`. It needs the in-memory server |
| `server clock is <n> days on` | The server's clock is that many days after the scene's server time, such as `server clock is 91 days on`, so the next push forgets the deletions older than the 90 days tombstones are kept, and a pull from before them is refused with `cursorExpired` |
| `library keys reach every device` | From now on every device's key store shares its library keys with every other's, as when each device is signed in to one account, and each device reads its key store again at its next round |
| `expect libraries on the server <count>` | How many libraries the server holds, those deleted left out |
| `expect every library ignores "<word>"` | Every device's library file holds the word, as it is written, among its ignored words |
| `expect every device on the oldest library` | Every device is signed in to one library, the oldest any device was signed in to during the run |
| `on <name>: expect library keys <count>` | How many library keys that device's key store holds |
| `expect library writes <write>, ...` | The writes the app sent storage since the last such expectation, in order, each `save` or `remote change writing <n> refusing <m>` with how many of its items storage wrote and refused; `expect library writes none` when there were none. It needs no devices |

## On the script driver

Every step means what it means on the test host, with these differences:

- `refresh` and `force frame` present the frame through the host's presenting path, and save the image presented.
- `scroll` gives the host a wheel turned by lines or by device pixels at its place, in the units the platform
  reports. On the Mac it goes to the scroll view under the mouse, a child scroll view handing a turn across its axis
  to the window's, and the app hears of the move at the next `refresh`.
- `press keys for` gives the host the modifier keys held and the key going down and then up, as the platform reports
  them, and `type` gives it each character's key going down with its text and then up.
- `input method commits` gives the host an input method's commit, which it applies through the text input document.
- `input method composes` and `input method deletes` give the Linux host winit's `Preedit` and `DeleteSurrounding`.
  winit gives no clauses, no end to a composition but a commit, and no range away from the caret, so composing in
  clauses, `input method ends composing` and `input method replaces` fail the step there. The macOS host takes them
  as `AppKit`'s calls of `NSTextInputClient`: `setMarkedText:selectedRange:replacementRange:` with the clauses,
  `unmarkText` and `insertText:replacementRange:` with the range; `input method deletes` fails the step there, since
  `AppKit` has no call for it.
- On the Mac, `type` and `press keys for` give the content view's key handling each key, and a key the text input
  system takes is turned into text or a command as `AppKit`'s standard key bindings do for a keyboard layout that
  composes nothing, not through the input source the person chose (`docs/not-yet.md`).
- `move pointer to`, `press at`, `release at`, `click at`, `shift click at`, `press control for` and `click control
  for` give the host the modifier keys held, the pointer's place in device pixels and the primary button going down
  or up there, and `right click at`, `right press at`, `right release at`, `middle press at` and `middle release at`
  the secondary or the middle button, each after moving the mouse to the point, which the test host does not do: it
  sends the button's press or release alone at the point; `window gains focus` and `window loses focus` give it the
  focus. The Mac's content view passes the app no middle button, so on the Mac the middle button's steps send what no
  window of the real program there would.
- `launch again` starts the new app in the same window, since a process keeps one event loop.
- `app goes to background` and `app comes to foreground` give the host the window hidden and shown again, and
  `close window` the platform's request to close it; the window stays open for a `launch again`. The storage steps
  and `expect saves` are the runner's own, between the app and the storage thread, and mean the same there.
- `clipboard answers`, `clipboard refuses` and `clipboard holds` are the runner's own, as the storage steps are: a
  driven window answers no host service itself and passes the runner's replies to the app as its service would.
- `spell checker answers` and `spell checker holds answers` are the runner's own in the same way: a driven window tells
  the app of the checker the script's host line names, and the runner plays it, so no script asks the system's.
- `platform replacement <kind> on` and `off` switch the runner's checker too. Those for `corrected words` and `capitals`
  are preferences the platform reports, which a driven window cannot make it change, so a script with either step is not
  run.
- `app area` asks the platform for a window of that size.
- `window placed` asks the platform to move the window and to give its inside that size, or to maximise it, and
  gives the host the place as the platform's report of it would. `launch again` asks the new app where to open but
  leaves the window where it is, since it is the same window.
- A script with a `finger` or `second finger` step, `tap at`, `tap <control>` or `finger down on <control>` is not run,
  as one with a step only the test host can take: no driven window passes touches (`docs/not-yet.md`). Every script
  with `finger pans` runs under `host ios`, so its host abilities keep it from running on a desktop driven window
  before any step. The step fails rather than going unrun, so that a driven window that comes to run such a script
  shows the missing pan as a failure and does not skip it quietly.
- A script with `pointer leaves at` or `pointer cancelled at` is not run, as one with a step only the test host can
  take: the Linux host does not pass on winit's `CursorLeft`, and neither driven window has a call for a mouse's leave
  or cancel (`docs/not-yet.md`).
- `platform selects`, `platform asks for edit menu`, `covered insets` and `keyboard shows` fail the step: the Linux desktop runs the selection
  gestures itself and has no covered parts and no on-screen keyboard.
- `expect frame like` compares the image the host presented, and fails at a scale other than 1. The driven window
  on the Mac draws at the scale the scene names, 1, in place of its screen's 2, so its frames compare with the stored
  images; the Linux host draws at its screen's.
- `app area` cannot be taller or wider than the display the driven window opens on: the agent display on the Mac is
  1440 × 900 points, and `AppKit` keeps a window inside it, so a script that asks for more fails there
  (`docs/not-yet.md`).
- Which renderer drew a frame: on Linux, `drawing-skia`'s graphics card target, Skia's Ganesh on Vulkan, under Xvfb
  on the software driver; on the Mac, Skia's Ganesh on Metal, on its graphics card,
  with glyphs by Core Text, so its frames are compared with no stored image ("Skipped on the Mac", below).
  The driven window on Linux reads each frame back from the graphics card after drawing it and before presenting
  it. On the Mac it keeps a copy of each frame on the graphics card after drawing it and before presenting it, and
  reads that copy back after presenting, when the driver asks for the image. The stored images and the test host are drawn by
  Skia's processor target (`drawing-skia`), with no graphics card and no driver. A frame from the graphics card is
  compared with its stored image by the counted pixel rule, under "Stored images", and one drawn on the processor
  exactly. `livetree task graphics-card-pixels` holds `drawing-skia`'s own drawing to the same rule,
  `stored_images::compare_pixels`, on the Intel card and on the software driver in one test, after checking the frame
  read back is the size it was drawn at. A stored image is drawn on the processor and never stored from the graphics
  card.
- After the last step the driver waits 100 ms with nothing happening and fails if a frame is presented, so
  a script ends with the app at rest. The test host fails too when, after the last step, the app asks for a frame
  that differs from the one it last drew, so that a script whose last step changes what is drawn ends with a
  `refresh` under `verify` as well as under `drive`.

## Stored images

`stored-images`, a kit test crate, holds the one rule for comparing a frame with its stored image, and the script
runner, the script driver, `graphics-card-pixels` and the end-to-end check all take it from there.

- **The rule.** A stored image is drawn by Skia's processor target, as the test host draws its frames. A frame drawn
  on the processor, as the test host draws it, matches it only exactly. A frame drawn on the graphics card or its
  software driver, as the driven windows and the real program draw it, matches it by **the counted pixel rule**: at
  most `stored_images::GRAPHICS_CARD_PIXELS_DIFFERING`, 995, of its pixels may differ by more than
  `stored_images::COUNTED_CHANNEL_DIFFERENCE`, 4, in a channel. The sizes and colour types are the same in both. A
  script host says which renderer drew its frames (`ScriptHost::frames_drawn_on`), not how far they may differ. It
  replaced the earlier renderer's rule (ADR 0010) of at most 4 in any channel of any pixel, which Skia cannot meet: its processor and graphics
  card targets draw the edges of shapes and glyphs a little differently, by up to tens in a channel at a few hundred
  edge pixels.
- **Skipped on the Mac.** A stored image holds FreeType's glyphs, and on the Mac Core Text draws them, so no frame of
  the macOS host's driven window can match one. There `drive` skips the comparison of every `expect frame like` and
  `expect over the selection like` (`ScriptHost::skip_stored_image`), which still fails when no frame has been drawn,
  keeps every other expectation, writes each
  skip in the script's report, and counts the skips in its last line: `stored images skipped, since Core Text draws
  the glyphs: <n>`.
- **How the number was set.** It is the largest count measured over every frame compared, on the Intel card and on
  the software driver, with half again added, the top of the margin the speed budgets use, since the software
  driver's counts run higher than the card's. One number serves every frame size: the pixels that differ sit on
  edges, so their count follows what is drawn, not the frame's area. Measured on 4 December 2026 with skia-safe
  0.157.0, Mesa's Intel driver on an Intel UHD Graphics 630 and Mesa's lavapipe on LLVM 21:

  | Frames compared | Intel card | Software driver |
  |---|---|---|
  | `graphics-card-pixels`' page, scale 1 | 367 | 448 |
  | `graphics-card-pixels`' page, scale 2 | 126 | 311 |
  | `graphics-card-pixels`' two lines of colour emoji, against the stored image `emoji` | 0 | 0 |
  | `input-method`'s `emoji-are-whole-characters` in a window, `emoji-in-a-note`, on X11 and on Wayland | 0 and 0 | not run |
  | `drive`, 36 frames of the 35 stored images that the 246 scripts that ran name | not run | 663 at most, `written-date-calendar` |
  | `end-to-end`, its 23 stored images | not run | 556 at most |

  The Intel card column holds every frame compared on the card: `drive` and `end-to-end` run under Xvfb, where
  the card cannot present, and `speed` compares no stored image (`docs/not-yet.md`, the graphics card under a real
  X.org server). The scripts name 66 stored images; the other 31 are named only by scripts of another platform's
  host or of several devices, which the Linux program does not run. The largest, 663, with half again, is 995. Each
  compare of a graphics card's frame that matches writes its count, `frame like <name>: <count> of the 995 pixels
  allowed differ by more than 4 in a channel`, on the error output of the test or the script driver, and
  `end-to-end` prints its own, so the table can be taken again from any run. A frame that passes the rule may
  still hide a change of a few hundred pixels; every step whose frame is compared also checks a literal value, and
  the stored images themselves are compared exactly on the processor.
- **The numbers outside Rust.** `cargo run -p stored-images --bin graphics-card-pixel-rule` prints both, the
  channel difference and the count, for a tool in another language that compares a screen with a stored image:
  `tools/end-to-end-linux.py` reads them at start and holds no number of its own.
- **Writing them anew.** `UPDATE_STORED_IMAGES` names the scripts whose stored images are written in place of
  compared, separated by commas: `UPDATE_STORED_IMAGES=toolbar-shadow,toolbar-bold livetree task test --
  --no-capture toolbar_shadow toolbar_bold`. Each image written prints a line, `wrote the stored image <path>`, on
  the test's error output, which `--no-capture` shows. A script it does not name compares as always. A value that
  names nothing, or anything that is not a script in the scripts folder, such as `UPDATE_STORED_IMAGES=1`, is
  refused: every image expectation fails saying so, so a variable left set cannot pass every script. A frame the
  graphics card drew is never written, so a named script fails under `drive`.
- **A renderer's own stored images.** A renderer's tests, such as `drawing-skia`'s, keep stored images of their own
  in `tests/stored-images/` and compare them by the same rule (`StoredImages::of_renderer_tests`). For those,
  `UPDATE_STORED_IMAGES` names the images themselves, not a script: `UPDATE_STORED_IMAGES=paragraph,emoji livetree
  task test -- -p drawing-skia`. Run it on that crate's tests alone: a name that is not a script makes every script's
  image expectation fail as naming no script, as above.
- A frame unlike its stored image is written to `/var/tmp/notebook-rust/worktrees/<worktree>/drawn-images/<name>.png`,
  or to the folder `NOTEBOOK_DRAWN_IMAGES_FOLDER` names, such as the run's own `drawn-images/` under `drive`, and the
  failure names both and the variable's value that would store it.

## Generated undo runs

`GeneratedUndoRun` acts out, from a seed, what reaches a notebook while a person writes in it
(`tests/generated_undo_runs.rs`, a fixed list of seeds, part of `livetree task test`). It runs two devices, "A" and "B",
that sync through the in-memory server, and takes every step as a line of a script.

**The library.** In two seeds of three it has three notes of nine blocks in an app area 2,400 high, where every block
stays loaded, so what the notebook holds is read after every step. In the third it has six notes in an app area 360
high, so that scrolling lets blocks go and Undo reads them back, and what the notebook holds is read from the library
file, once the app has saved, around each Undo and Redo.

**What is done on A**, each a number of times that its weight sets (`generated_undo_run/schedule.rs`):

- typing words and letters, words for longer than the ten seconds after which a step ends at the next word, Return,
  Backspace and deleting a word;
- pauses of 100, 499, 500, 800, 1,500 and 3,000 ms, on both sides of the 500 ms that end a step;
- moving the caret, selecting, clicks, taps, scrolls, and presses of rows of the note list;
- moving, indenting and formatting blocks, and deletions across blocks and notes;
- New Note, and deleting a note from the note list;
- letters typed with pauses between them and then all deleted, after which Undo must bring back all but the last;
- a block added to a note and everything before it deleted, on A or, synced, on B, so that the step that added the
  note's only block must go, and Undo leaves the note that block;
- a word the platform replaces, and a composition that commits or ends;
- Undo and Redo, up to four at a time, and an Undo followed by something that changes nothing, such as a character
  typed and deleted, after which Redo must still make the step again;
- A's own push coming back to it after its reply was lost;
- in half the seeds, a change made on B and synced: typing in a note, deleting blocks, a new note, or a deleted one.

**What is checked:**

- Each Undo and Redo the app takes changes what the notebook holds: the text, kind, indent or formats of a block, or
  which blocks there are and in what order. A change of the order alone counts, as when two blocks that read the same
  swap places, and so does a new blank note in place of another. A step that only moves the caret or the selection
  fails. One the app does not take changes nothing, and comes only with nothing left to undo or redo.
- In the libraries that stay loaded, each leads to a state the notebook was in before, with what was selected in it
  then, and an Undo takes back no more than one step.
- At the end, undoing everything gives the library as it was at the start, and redoing everything leads back through
  the same states to the end. Both are done twice, and select the same both times.
- No note that once held text goes when the caret is moved out of it or New Note is pressed.
- The caret is in a loaded block after each Undo and Redo, and at the end it takes typing, once with everything redone
  and once with everything undone. The library file holds what was typed each time, and the app shows it when it is
  launched again after the second. Only an untouched note may be missing from the file, since no save holds one: one
  that is blank and that the run, by its own record, never saw text in. One missing is gone after that launch.

In the third of the seeds whose library is not loaded whole, the second check is left out (`docs/not-yet.md`). What the
notebook holds can be read there only from the library file, after the 800 ms that bring a save, and that wait would end
the undo step under way, so the runs do not see the states between their steps. The other checks are all made there, but
any untouched note that goes when the caret leaves it ends those that need every step, since the runs cannot see which
states its going leads back to.

Where undo steps are let go of, or lead to states the runs have not seen, the checks that need every step are left out
for the rest of the run: after a change from B, after an untouched note goes whose notebook was never seen without it,
and after Undo brings a deleted note back beside the notebook's only blank one, which then stays (`docs/not-yet.md`).
What each Undo and Redo selects is not checked once a note went with no undo step, since its caret cannot come back; the
end still checks that undoing and redoing everything twice selects the same both times. A blank note is compared by its
blocks and not its id, since the app makes a new one each time the last note goes.

**A failure** prints its seed, what is wrong and the steps of the shortest run that still fails, found by leaving out
what was done a part at a time. Those steps are a script, which is kept in `scripts/`, reduced, once the fault is fixed.

## Extending the format

A ticket that needs a new step or expectation adds it here and to the runner in the same change, with what it
does on the script driver if it needs more of the script host than the steps before it, phrased in glossary
terms and plain words as the ones above are. An expectation compares against literal values written in the script,
never against values the runner works out the way the app does.
