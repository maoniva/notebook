# iOS text input against `UITextView`

Phase 1, ticket #54, run in the iOS simulator on 19 November 2026: the real editor, through the iOS host's
`UITextInput` view, against the platform's own `UITextView` holding the same text, step by step.

## How it was run

The iOS experiment's scenarios (`docs/research/ios-host-in-rust.md`) were ported to `tools/ios-scenarios/`. Each
scenario launches the program twice on one note, the first 45 paragraphs of the experiment's text
(`tools/ios-scenarios/note.txt`): once showing it in a `UITextView` (`NOTEBOOK_TEXT_VIEW_REFERENCE`), once in the
notebook from a library made of the same text (`generate-library --text`). The same keyboard taps, hardware keys and
touches are played into each with `idb`, and after each step the program writes its text, selection and composing
range in UTF-16 code units. The offsets are the experiment's, unchanged.

The app's dump holds its input text, a stretch of whole blocks around the selection, not the whole note, so
`compare.sh` lines the stretch up with the reference's text by the selection and compares that part: the same text
there, the same selection and the same composing range make a step "same". Scenario s8, selecting with UIKit's own
gestures, is new.

## Results

| Scenario | Same as `UITextView` |
|---|---|
| s1 typing, Return, joins, emoji and flag deletion | 5 of 9 |
| s2 autocorrect, double space, capitals, smart quotes | 6 of 6 |
| s3 suggestion bar and the revert offer | 5 of 5 |
| s4 undo and redo, including an autocorrection | 10 of 10 |
| s5 Japanese Romaji | 6 of 6 |
| s5 Japanese Kana | 3 of 3 |
| s6 Chinese Pinyin, with a segment chosen at a time | 7 of 7 |
| s7 hardware keys, with Shift, Option and Command chords | 13 of 16 |
| s8 double tap, tap, triple tap and long press, then typing over the selection | 6 of 6 |

Every scenario was run again on 20 November 2026, after the fixes of tickets #55 and #86, which brought `shift-left`
in s7 and the last two steps of s8 into agreement; the other counts did not change.

Undo in s4 went through the app's own undo command, as the platform's undo manager was not wired then (#695 did it).
Every dump of s4 is the same, so the app's typing bursts match `UITextView`'s, including undoing an autocorrection.
That was the rule of the time: the owner has since replaced what ends an undo step (#690,
`undo-steps-in-uitextview.md`), so the app's steps are now shorter than `UITextView`'s.

The platform's own undo, s27, ran on 20 December 2026 in the iOS 26.5 simulator, three times in a row, all as expected.
It has no reference run. The runs came before composing text counted as a step to undo, which s27 does not try. Its
checks:

- both words are typed: `alpha beta `
- one Command-Z takes back one step: `alpha `
- Shift-Command-Z makes it again: `alpha beta `
- a shake's Undo takes back the last step: `alpha `
- Command-Z takes back the first step: nothing is left

A shake with nothing to undo asked nothing.

## Every difference from `UITextView`

1. **Backspace over a family emoji and over flags (s1: `family`, `flags`, `emoji-tail` and `final`, which follow
   from them).** Backspace after 👨‍👩‍👧‍👦 deletes only 👦, and after a flag one regional indicator, where `UITextView`
   deletes the whole sequence. It was put down to the missing emoji font, with which the layout made a cluster of each
   code point; since 22 November 2026 the app draws Apple Color Emoji and its layout keeps each sequence as one
   character, yet the simulator still shows the same deletion, so the keyboard deletes there by another route than
   `deleteBackward` (issue #117, `docs/research/emoji.md`).
2. **Moving down a line and to a line's end (s7: `down`, `line-end`, `shift-down`).** The app moves by its own lines,
   laid out in its own font and width, which break in other places than `UITextView`'s 17 point system font. The
   caret lands 3 or 4 characters from where `UITextView` puts it. The moves themselves agree: the same keys move
   by a line and to the line's end in both.
3. **Shift with the left arrow, twice (s7: `shift-left`).** The app extends the selection backwards by two characters,
   and then UIKit sets the selection to a caret at the selection anchor through `setSelectedTextRange:`, so the
   dump shows a caret where `UITextView` keeps two characters selected. A selection extended forwards (shift with
   the down arrow) is kept. Neither keeping the Shift press from UIKit nor answering `selectionAffinity` from the
   selection's direction stopped it. It is a bug in the host, not yet understood; the steps after it in s7 agree.
   Ticket #55 traced it: UIKit sets the caret about 10 ms after the host's `selectionDidChange:` for the first ⇧←,
   while ⇧ is held. It now hands an arrow with ⇧ and no other modifier to UIKit, which extends the selection itself
   through the text input view, and s7's `shift-left` agrees with `UITextView` (20 November 2026).

Everything else agreed: typing with autocorrection, double space to a full stop, capitals after a full stop, smart
quotes, the suggestion bar and its revert offer, undo and redo, Return and joins, composing in Japanese and Chinese
with their composing ranges at every step, the hardware arrow keys with Option and Command, Backspace, Return, ⌘Z
and ⇧⌘Z, and UIKit's double tap, tap, triple tap and long press, then typing a capital over the selected paragraph.

## What the run showed of the contract

- Telling UIKit of the app's own changes after them, `textWillChange:` and `textDidChange:` sent together, was
  enough in every scenario: undo, the app's arrow keys and its edits all reached the keyboard's state, as the
  suggestion bar and the capitals show.
- A selection UIKit sets itself, through `setSelectedTextRange:`, must still be told to the input delegate, as
  `selectionWillChange:` and `selectionDidChange:` around it. The keyboard works out whether to offer a capital
  only when told: without it, a paragraph selected by a triple tap was typed over in lowercase, as the keyboard
  kept the state of the word selected before (issue #86). With the calls, s7's Shift selections still agree.
- `textInRange:` must answer exactly the code units asked for, even when an end falls between the two halves of an
  emoji. UIKit's sentence tokenizer reads a window of 600 units around the selection and counts in the string it is
  given: one unit more, from moving the end onto the character's start, put every sentence boundary it found one
  unit late. The capital in s8 did not depend on it, but the sentence boundaries did.
- Positions that hold UTF-16 counts from the start of the input text held while the stretch moved between steps;
  no scenario drives a handle drag that scrolls the stretch, so that case is unshown.
- The keyboard rises on the tap that the scenarios start with, not at launch.

## Every scenario, 21 November 2026

Every scenario in `tools/ios-scenarios/` was run once at `76f7489` on `phase-1-fixes`, with a bundle made from
`notebook-ios-scenarios`, each on the library its header names: `note.txt` for s1 to s8 and s12, `short-note.txt` for
s9 and s11, the two short notes for s10, s16 and s17, and `long-note.txt` for s13 to s15. "Same" counts the steps
whose dump is the same as `UITextView`'s; a check scenario's line is its own last line.

The results of s16 here and below, up to 27 December 2026, show nothing about a new note: its pull began with the
keyboard already up, and its checks passed with no new note made. #954 put it right, and it passed then.

| Scenario | Result |
|---|---|
| s1 typing, Return, joins, emoji and flag deletion | 5 of 9 the same; difference 1 below, issue #117 |
| s2 autocorrect, double space, capitals, smart quotes | 6 of 6 |
| s3 suggestion bar and the revert offer | 5 of 5 |
| s4 undo and redo | 10 of 10 |
| s5 Japanese Romaji and Kana | 6 of 6 and 3 of 3 |
| s6 Chinese Pinyin | 7 of 7 |
| s7 hardware keys | 14 of 16 the same; `down` and `shift-down` differ, difference 2 below |
| s8 UIKit's own selection gestures | 6 of 6 |
| s9 scrolling with a caret and a selection | all the same (the shots are for looking at) |
| s10 pans that start on blank paper | as expected |
| s11 the toolbar with a finger | as expected |
| s12 a pan on the toolbar's row | as expected |
| s13 a handle held at the edge | neither `UITextView` nor the app moved |
| s14 edge scrolling | 9.6 lines a second against `UITextView`'s 120.6 (`docs/research/edge-scrolling.md`) |
| s15 momentum's tail | moved 1,078.0 points against `UITextView`'s 1,106.0 |
| s16 a new note raises the keyboard | as expected |
| s17 a tap beside a note raises the keyboard | as expected |

What the run before it found, and what changed:

- **s10 and s11 failed, from the scenarios.** s10's pan on the paper below the last note found that paper down the
  middle of the screen, where the keyboard lay over it: the launch's tap on the top of the screen and the scenario's
  double tap on the margin are taps beside a note, which raise the keyboard since #87. The pan fell on the keyboard,
  so the notebook did not scroll and the pull made no note. s10 now runs as two launches with the keyboard down
  (`SCENARIO_KEYBOARD_DOWN`): the hold and the double tap, then the pans. s11 checked that a tap on the paper above
  the note keeps the selection and hides the toolbar; since #87 that tap puts the caret at the note's start and,
  with the keyboard up, shows the toolbar (`docs/design/toolbar.md`), and s11 now checks that. The launch's tap
  stays for every other scenario: it focuses the text, of `UITextView` as of the app, and raises the keyboard.
- **s1's differences are difference 1**, the same four steps, now issue #117.
- **s7's one new difference was the driver's.** In the run before, every step after `typed` differed, as the app
  typed "Hello" and `UITextView` "hello"; in this run both typed "hello", and on 20 November both typed "Hello". The
  Shift of the first capital `hid.sh` sends after `select` is sometimes lost, on either side, so a `typed` that
  differs only in that letter's case says nothing of the app. `line-end` was the same in this run; `down` and
  `shift-down` still differ as difference 2 says.

## After the sidebars, the strip and the toolbar moved to the component kit, 7 December 2026

#338 ran the scenarios at `f9d23e8a` of `phase-3.2-component-kit`, with a bundle made from `notebook-ios-scenarios`,
each on the library its header names, and again with its fix of a tap on the caret (below) for those it touches and
those a lease that ran out cut off. s24, typing into the notes sidebar's search field, is new with it.

| Scenario | Result |
|---|---|
| s1 | 5 of 9 the same; difference 1, as before |
| s2 to s6, s8 and s9 | all the same |
| s7 | the app typed "Hello", `UITextView` "hello", in both runs, so every step after `typed` differs in that letter; the driver's lost Shift, as above |
| s10 | its checks of the pans passed in every run, with the fix and without it; in 4 runs of 5, with and without the fix alike, the dump after them, the scenario's last step, found no state, so the scenario reported a failure; the same steps without the reading in the background left every dump whole, which points at the scenario's timing, not the app |
| s11 and s18 | a second tap on the caret in place left the toolbar shown; as expected with the fix |
| s12, s16, s17, s22 and s23 | as expected |
| s13 to s15 and s19 to s21 | not run: measurements of edge scrolling, momentum and the caret's drags against `UITextView`, which no screen that moved draws |
| s24 | as expected in 4 runs of 5: the field takes the letters uncapitalised, as iOS's own search field does, and a Delete; in the fifth the tap on the field raised no keyboard; nothing says yet whether the tap came before the sidebar settled or missed the field, so a run that fails there is run again before it is read as the app's fault (#525) |

- **A finger on the text hid the toolbar as it touched down.** Since #140 the host passes the app a touch on the text,
  as a finger going down, and a finger going down hid the toolbar; the platform's ask for its edit menu after a
  second tap on the caret in place then found it hidden and showed it. The app now leaves the toolbar to what the
  platform says the touch did (`finger-on-the-text-leaves-the-toolbar-to-the-platform`, `docs/design/toolbar.md`).
  The scenarios last checked it on 21 November, before #140.

## With every screen on the component kit and the old controls deleted, 10 December 2026

#344 ran the scenarios with the platform's views as slots in one display list, at `afb04b9e` with a log of each frame's
stretches, and s24 to s26 again at `ffa5e9ac`, whose fix (below) touches them. s25, typing into a dialog's field, and
s26, a press of the paste control and a pan of the strip with a word selected, are new with it. The frame log kept
from the first batch says 1126 frames were drawn in two stretches, under the platform's selection views
and over them, and 24 in one, when no view of the platform's was placed.

| Scenario | Result |
|---|---|
| s1 | 5 of 9 the same; difference 1, as before |
| s2 to s6, s8 and s9 | all the same |
| s7 | `typed` differs in its first letter's case, so every step after it does; the driver's lost Shift, as above |
| s10 | as expected, with `scenario.sh dump` asking again when no state came back |
| s11, s12, s16, s17, s18, s22 and s23 | as expected |
| s13 | neither `UITextView` nor the app moved, as before |
| s14 | 9.4 lines a second against `UITextView`'s 116.2, as before; run after the fix below |
| s15 | moved 1,155.7 points against the 1,078.0 of the run before |
| s19 | 63 places to `UITextView`'s 65, each with steps of at most 2.3 and the ghost caret faded in alike |
| s20 | at the bottom 56 points in the first second against `UITextView`'s 75, at the top 86 against 138 |
| s21 | the drags that failed on 22 November fail still (issue #165, `docs/research/ios-caret-drag.md`) |
| s24, s25 and s26 | as expected |

- **A dialog's caret stayed where the dialog was before the keyboard rose.** The dialog's field raises the keyboard as
  it opens, which moves the dialog up, and nothing told the platform that the caret's place had changed, so its caret
  showed below the dialog until a letter was typed; the app also drew a caret of its own in the field. The kit now
  tells the platform when the field that takes text moves, whatever moves it, and the dialog's field leaves the caret
  to a host that draws it (`dialog-field-moved-by-the-keyboard-takes-the-platform-caret-with-it`).
- Dictation cannot be spoken to the simulator, so it was not run.

## After the cut of the kit's walks, 10 December 2026

#678 ran every scenario at `6be6e8cc`, which holds #675's cut of the views the kit's walks visit.

| Scenario | Result |
|---|---|
| s1 | 5 of 9 the same; difference 1, as before |
| s2 to s6, s8 and s9 | all the same |
| s7 | `typed` differs in its first letter's case, so every step after it does; the driver's lost Shift, as above |
| s10 | one run ended with no state in its last dump, as `scenario.sh` asked five times (#525); the 3 runs after it as expected |
| s11, s12, s16 to s18 and s22 to s26 | as expected |
| s13 | neither `UITextView` nor the app moved, as before |
| s14 | 9.6 lines a second against `UITextView`'s 117.8, about the 9.4 and 116.2 of #344's run |
| s15 | moved 1,116.7 points against the 1,155.7 of #344's run |
| s19 | 63 places to `UITextView`'s 66, each with steps of at most 2.3 |
| s20 | at the bottom 61 points in the first second against `UITextView`'s 69, at the top 86 against 134 |
| s21 | the drags that failed on 22 November fail still (issue #165, `docs/research/ios-caret-drag.md`) |

- **A long notebook name's chevron lay under the note order button**, as s25's screenshot of the notes sidebar shows.
  The name is now cut to end before the button
  (`long-notebook-name-on-the-strip-stops-before-the-appearance-button`); s24 to s26 ran again at `32afc962`, which
  holds the fix, as expected.

## After the polish spec's undo steps and typed lists, 20 December 2026

#701 ran the scenarios that touch what the polish spec (#684) changed, at `7c106b2a` of `phase-polish`, with a bundle
made from `notebook-ios-scenarios`, each on the library its header names. s28, a list marker typed on the on-screen
keyboard, is new with it.

| Scenario | Result |
|---|---|
| s1 | 5 of 9 the same; difference 1, as before |
| s2, s3, s5, s6 and s8 | all the same |
| s4 | 4 of 10 the same: the steps after an autocorrection differ, as the owner's rule asks (#690) |
| s7 | 14 of 16 the same; difference 2, as before |
| s11, s16, s17, s24, s26 and s27 | as expected |
| s28 | as expected |

- **s4 differs from `UITextView` on purpose now.** After "teh " became "the ", `UITextView` takes the whole word away in
  one Undo. The app takes back the space, then the correction, so that "teh" is there again, then the word.
- **s28** types "- " and "1. " at the start of a paragraph. It checks that each marker leaves the text,
  that letters typed next go in the paragraph, and that Undo gives the marker and its space back. It reads no block's
  kind and no letter's case: that the paragraph is a list item, and that the keyboard goes on with a capital and its
  suggestions, was seen in its pictures, `dash.png` and `numbered.png`.

## A pan that starts on Paste, 26 December 2026

#1000 found s12 failing where the clipboard held text. Paste is then in the toolbar's row, down the middle of the
screen, where s12's pans start. `main` at `968d804c8` and `spec-interface-fixes` at `174c2e4cc` and `aaa5fe63f` all
passed s12 with no text on the clipboard. With a word the app itself had copied, `main` pasted it as the sideways pan
lifted, which hid the toolbar; with text from another program, `main` and `174c2e4cc` asked "Notebook would like to
paste". The earlier runs here passed because their clipboards held nothing to paste. s12 now puts text on the clipboard
and starts its first two pans on Paste.

| Scenario | Result with the fix |
|---|---|
| s11, s12, s26, s30 with the keyboard swiped away, and s31 | as expected |
| s36, a tap on a short selected word closes the More menu, new with it | as expected |

## A short flick over the text, 27 December 2026

#988 ends the platform's gestures over the text once the app has taken the finger, so these ran again.

| Scenario | Result |
|---|---|
| s8 | all the same |
| s12, s18, s26, s31, s35 and s36 | as expected |
| s37, flicks of 40 points change pane and place no caret, a tap and a double tap still work, new with it | as expected |

## With the sidebars' new layout, 27 December 2026

#1014 ran every scenario at `39cd512e2` of `spec-sidebars` in the iOS 26.5 simulator, each on the library its header
names, with a bundle made from `notebook-ios-scenarios`.

| Scenario | Result |
|---|---|
| s1 | 5 of 9 the same; difference 1, as before (#117) |
| s2, s3, s5, s6, s8 and s9 | all the same |
| s4 | 4 of 10 the same, as #690 asks. It now checks the app's own undo steps, with no reference run |
| s7 | 14 of 16 the same; difference 2, as before |
| s10 to s12, s16 to s18, s22 to s32, s35 to s39 | as expected (there is no s33) |
| s13 | neither `UITextView` nor the app moved, as before |
| s14 | 9.6 lines a second against `UITextView`'s 116.2, as before |
| s15 | moved 907.7, 1,053.3 and 925.7 points in three runs, against `UITextView`'s 1,222.0, 983.0 and 1,013.3 |
| s19 | 65 places to `UITextView`'s 66, each with steps of at most 2.3 |
| s20 | at the bottom 58 points in the first second against `UITextView`'s 75, at the top 83 against 104 |
| s21 | the quick drags still fail (#165); the slow drags right still pass |
| s34 | of its 22 swipes, each that changed pane was at rest within 332 ms, as before |
| s40 | as expected. The word it typed was in no note, so it now types one that every note holds |

- **s39** presses Auto-Caps by its place, since the app's own controls have no accessibility labels in the simulator.

## The search field on the keyboard's top, 29 December 2026

#1090 recorded the keyboard's moves with the notes sidebar open, on 40 notes of `note.txt`. The distances are from the
field's foot to the keyboard's top, 13 points at rest with the field's edge.

| Scenario | Result |
|---|---|
| s58 at a tenth of the speed, also with Reduce Motion | never covered; the middle distance of each move at rest's, the farthest within 10 points of it |
| s58, the emoji keyboard and back | at its place in the first frame |
| s58 at full speed, rising | 6.0 to 24.3, within a point in about 16 of 23 frames. Read as never covered, but the measure could not see a covered foot: #1121 found up to 27 points covered (#1144) |
| s58 at full speed, a scroll of the list | 1.0 to 30.7, by the same measure |
| s58 at full speed, the first Close Search | up to 175.7, as drawing one frame took 389 ms. #1121 took that wait away (`docs/speed-measurements.md`, "The first Close Search as the keyboard sinks") |

Two losses of the app's own were found in its frame log and mended. UIKit laid the view out in a refresh before the
keyboard's display link called and then left the link out of it, so a frame showed the field where the keyboard was a
refresh ago. And a height that changes with no animation was reported a refresh late. What is left is the simulator's:
two recorded frames 5 ms apart hold the same frame of the app's while the keyboard went 22 points between them.

## Versions

| Part | Version |
|---|---|
| macOS | 26.6.2, on an M1 |
| Simulator | `alizarin`, an iPhone 17 Pro, iOS 26.5, leased with `livetree simulator run` |
| Program | `notebook-ios`, release, built for `aarch64-apple-ios-sim`, bundled as `com.avinoam.notebook-rust.scenarios` |
| Scenario driver | `tools/ios-scenarios/`, with `idb` |

## Steps to repeat

1. On Linux: `cargo run -p notebook-test-support --bin generate-library -- --text tools/ios-scenarios/note.txt
   --path <library>`, and copy the library to the Mac.
2. On the Mac: `IPHONEOS_DEPLOYMENT_TARGET=17.0 livetree task --medium -- cargo build --locked --release -p
   notebook-ios-scenarios --target aarch64-apple-ios-sim -j 2`, then `tools/bundle-ios.sh --identifier
   com.maoniva.notebook.scenarios target/aarch64-apple-ios-sim/release/notebook-ios-scenarios <bundle.app>`.
   The scenarios need `notebook-ios-scenarios`, which holds the hooks they drive; `notebook-ios` holds none.
3. `livetree simulator run --wait -- bash tools/ios-scenarios/run-all.sh <bundle.app> <library>`. Each scenario's
   dumps, screenshots and `compare.txt` go to `/var/tmp/notebook-rust/ios-scenarios/<scenario>/`, and a line each to
   `summary.txt` there.
