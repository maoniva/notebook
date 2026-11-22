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

Undo in s4 went through the app's own undo command, as the platform's undo manager is not wired (`docs/not-yet.md`).
Every dump of s4 is the same, so the app's typing bursts match `UITextView`'s, including undoing an autocorrection.

## Every difference from `UITextView`

1. **Backspace over a family emoji and over flags (s1: `family`, `flags`, `emoji-tail` and `final`, which follow
   from them).** Backspace after 👨‍👩‍👧‍👦 deletes only 👦, and after a flag one regional indicator, where `UITextView`
   deletes the whole sequence. The app deletes one caret stop, a cluster of its layout, and with no emoji font
   (`docs/not-yet.md`, font fallback) the layout makes a cluster of each code point. The emoji are drawn as missing
   glyphs for the same reason.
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
   com.avinoam.notebook-rust.scenarios target/aarch64-apple-ios-sim/release/notebook-ios-scenarios <bundle.app>`.
   The scenarios need `notebook-ios-scenarios`, which holds the hooks they drive; `notebook-ios` holds none.
3. `livetree simulator run --wait -- bash tools/ios-scenarios/run-all.sh <bundle.app> <library>`. Each scenario's
   dumps, screenshots and `compare.txt` go to `/var/tmp/notebook-rust/ios-scenarios/<scenario>/`, and a line each to
   `summary.txt` there.
