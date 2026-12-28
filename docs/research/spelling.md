# Spelling on the iPhone and the Mac

Tried on 25 December 2026 for #711: in the iOS 26.5 simulator on an iPhone 17 Pro, with Notebook on a stand-in
library, and on macOS 26.6.2 with a small program and not with Notebook. The design it led to is
`docs/design/spelling.md`. The programs, the scripts and the patch are in `docs/research/spelling/`; the pictures are
on the Linux machine in `/var/tmp/notebook-rust/spelling/results/`.

**Verdict.**

- **iOS draws no red underline in Notebook's text view**, with any of five pairs of its
  spelling and correcting traits, so the app has to draw it.
- **iOS does offer suggestions there already.** A tap on a misspelled word selects it and shows iOS's own menu of
  suggestions. A choice in it needs the view to answer `replace:` ("The iPhone's checker in Notebook", below).
- **That menu can be kept away from a word**, with the keyboard still correcting, so the app's own menu, which has
  Ignore, opens there ("Keeping iOS's menu away", below).
- **No app can read iOS's Check Spelling switch** through UIKit, and Notebook's view behaves the same with it off.
- **The Mac's checker** takes a plain string, answers on another thread in 2 ms for 100 words, and needs no text view.
- **The Mac has no setting for checking while typing that covers every app.** Its typing switches are reported, but
  the checker does not follow most of them by itself, and it makes neither capitals nor full stops.

## The iPhone

`underlines.sh` played the same taps and keys into Notebook and into a `UITextView` with the same text (`note.txt`:
"recieve" in its fifth line, "anothr" in its sixth), for five pairs of `spellCheckingType` and `autocorrectionType`.
Notebook's traits today are yes and yes; `text-view-traits.patch`, over `6a4b4905`, let the run change them and wrote
down UIKit's calls. One run of each pair.

### Whether iOS underlines a misspelled word

| Traits: spelling, correcting | `UITextView` | Notebook's text view |
|---|---|---|
| yes, no | Red dots under "recieve" and "xqzvk" once a space ends each. The words that were there from the start get none until the caret has been in them. | No red underline |
| yes, yes | "recieve" becomes "receive" and "xqzvk" "Zack", each with a thin blue line | The same corrected words and blue lines. No red underline |
| no, yes | As yes, yes | As yes, yes |
| default, default | As yes, yes | As yes, yes |
| no, no | Nothing | Nothing |

- The blue line is iOS's mark of a word it has just corrected. iOS draws it in Notebook's view too, and it is gone
  from the pictures taken after taps elsewhere. Red dots never came in Notebook's view: not for the words there at the
  start, not for one typed, and not for one the caret had visited.
- `UITextView`'s dots are 8 device pixels across with 4 between them at 3 pixels a point, so 2.67 points and 1.33, in
  the colour 255, 56, 60 in the light appearance.

### What a tap on a misspelled word does

- **In Notebook's view** one tap on "recieve", with the caret elsewhere (`taps.sh`), selects the word with a highlight
  and no handles and shows a menu of iOS's with "receive" and "relieve" above it. A second tap puts the menu away and
  leaves the word selected with handles. The same two taps on a correct word place the caret and show the toolbar.
- On a word just typed or just corrected, the first tap placed the caret and the second showed the menu. `UITextView`
  showed it at the first.
- On a word iOS corrected, the menu also offers the word as it was typed, with an arrow.
- The menu comes with spelling yes or correcting yes, and not with both off. No way to refuse it alone was
  found: `editMenuForTextRange:suggestedActions:` was not called for it, and `canPerformAction:withSender:` was asked
  only about `copy:`, `paste:` and `select:` in the whole run. Refusing those three was not tried, and calls to the
  edit menu interaction's delegate were not logged. #961 found a way ("Keeping iOS's menu away", below).
- After the menu is put away the toolbar shows for the selected word. In three runs the next tap of the script fell on
  its Cut, which is why "receive" is missing from the later pictures of those runs.

### How a corrected word arrives

| What | Calls to the text view |
|---|---|
| A word the keyboard corrects, "recieve" and a space | `replaceRange:withText:` over the word with "receive", then `insertText:` with the space |
| A choice in the bar over the keyboard | `replaceRange:withText:` over the word, and nothing else |

One Undo after a choice brought "recieve" back, selected. #711 took that choice for one in the menu. #716 found that
the menu sends something else, below.

### The Check Spelling switch

`switch.sh` turned off Settings, General, Keyboard, Check Spelling in the simulator, typed "recieve " and tapped the
"recieve" of the fifth line, with spelling yes and correcting no.

- `UITextView` drew no red dots and offered no suggestions, although its trait said yes.
- Notebook's view offered iOS's menu as before.
- The switch is kept as `KeyboardCheckSpelling` among the keyboard's own preferences. UIKit's headers name no way to
  read it: they hold the trait and `UITextChecker`, nothing of the switch.

### `UITextChecker`

`ios-checker.m`, run in the simulator, asked it off the main thread.

- It answers one misspelled word at a time, in UTF-16 code units: "recieve" after an emoji is at 3.
- It has to be told a language and does not find one out: "Ich habe das Buch gelesen" as `en_US` has three misspelled
  words. It names its languages as `en_US` where the person's preferred languages say `en-US`.
- It marks parts of an address: "exampel.com" and "recieve" of `https://exampel.com/recieve`, and all of
  `joe@exampel.com`. The Mac's checker marks neither.
- A block of 10 words took 0.03 ms, of 100 words 0.21 ms and of 1,000 words 2.11 ms (medians of 20 blocks, the slowest
  2.59 ms), on the Mac's processor. An iPhone was not timed.
- A word ignored in one `UITextChecker` is still misspelled in another.

### The iPhone's checker in Notebook

#716 tried its build on 25 December 2026, in the same simulator, on a stand-in library of
`tools/ios-scenarios/misspelled-note.txt`. s29 is the scenario, and all its checks were as expected.

- **A choice in the menu sends `replace:`** to the view, after asking it `canPerformAction:withSender:`. The sender is
  a private `UITextReplacement`, which answers `range`, `originalText`, `replacementText` and `menuTitle`. The first
  gave the view's own `UITextRange`, and the next two an `NSString` each. The view did not answer
  `replace:`, so the menu closed and nothing changed, while the same tap in a `UITextView` replaced the word. Once the
  host answered it, the choice came in, one Undo took it back, and a space typed after it was a step of its own.
- **The host now takes a choice only from that class**, and only where the text in `range` is still `originalText`. The
  scenario ran the same with both checks. When a Redo changed the word under the open menu, the menu closed and nothing
  else changed (#717).
- **"No Replacements Found"** is the menu's one row for a word with no suggestion, such as "xqzvk". It is drawn grey and
  a tap on it changed nothing.
- **In the dark** the app's own underlines looked right in the simulator (#717).
- **iOS drew no second underline** under any word the app underlined.
- **Links.** `NSDataDetector` found `https://exampel.com/recieve`, `joe@exampel.com` and `exampel.com` alone, and also
  "recieve.it", but not "recieve.So". The menu still offered "example" for "exampel" in the address.
- **Languages.** `UITextChecker` took `en`, `en-US` and `en_US` alike. Asked in Hebrew, Arabic, Japanese or a language
  that does not exist, it marked nothing, Latin letters among them. The other way round, English marked no word of a
  Hebrew sentence, so a person who prefers English and Hebrew sees none underlined in it. German, French and Russian marked "xqzvk". With
  English and German preferred, no German word was underlined but "Buhc", which is wrong in both.
- **"teh " at the very start of a note** was not corrected by the keyboard. At its end it became "The ".
- s2, s3, s27 and s28 came out as before, and so did s4, with the 4 of 10 that `docs/research/ios-text-input.md` gives.
- **s28 is not steady.** Once the keyboard was not up when the script typed, and twice in 14 runs its last check found
  no "1. " after two Undos, against none in 10 of `phase-spelling` without #716. In 14 more runs, none of which failed,
  the calls were written down: iOS never made `replaceRange:withText:`, the call #716 changed. The keys came about 310 ms
  apart, and a pause of 500 ms ends an undo step, so a late key would split "Eggs" in two and leave what was found. The
  two failing runs were not written down, so that is inferred. #717 ran it 10 times more and none failed.
  So nothing seen shows that #716 changed anything there.

The pictures are on the Linux machine in `/var/tmp/notebook-rust/iphone-spelling/pictures/`.

### Keeping iOS's menu away

#961 tried it on 27 December 2026, in the same simulator on a stand-in library of
`tools/ios-scenarios/misspelled-note.txt`, first by writing down what UIKit asks and then by refusing it.

- **What makes the menu.** A tap on "recieve" asks the view's `gestureRecognizerShouldBegin:` about a
  `UITextMultiTapRecognizer`, whose public `name` is `UITextInteractionNameSingleTap`. Once it begins, iOS selects the
  word and shows its menu. With the keyboard down the same tap also raises the keyboard, and the menu shows at the first
  tap.
- **Refused there, iOS does nothing for the tap**: the selection stayed as it was and no menu came. A finger held 0.9 s
  still placed the caret by the loupe, whose recognizer is another. The traits for spelling and correcting stayed on,
  and the keyboard still made "teh " into "The ". So an Ignore button beside iOS's menu, the ticket's second choice, was
  not tried.
- **The app's own menu**, in the build of #961: a tap on "recieve" selected it and opened "receive", "relieve" and
  Ignore, with nothing of iOS's; the bar over the keyboard offered the same two words. Ignore took the underline at
  once. With the keyboard down, a tap on "xqzvk" raised it, and "No Suggestions" and Ignore opened above the word once
  it was up. A tap on the word selected before showed the toolbar. A double tap selected the word and opened no menu.
- **The lift of a refused tap is told about 0.3 s late**, once no second tap can follow, with the touch's own time in
  `timestamp`.
- **How long a tap may last.** A finger held for 0.4 and 0.45 s lifted as a tap, and for 0.5, 0.55, 0.6 and 0.8 s the
  loupe took it and the view was told `touchesCancelled:`. So the app needs no limit of its own: with one of 0.35 s, a
  press between the two did nothing.
- **The keyboard can undo the app's selection.** After a tap on "plain", the first build's tap on "xqzvk" left the caret
  at the word's end and no menu. Told by `selectionWillChange:` that the app had changed the selection, the keyboard
  accepted the word it held for "plain" and collapsed the selection, which was the app's new one by then
  (`acceptAutocorrection:`, `collapseSelection`). The host now leaves out what is selected during that call.
- **The same call puts a held correction over the app's selection.** With " teh" typed and no space after it, a tap on
  "xqzvk" gave "An The is no word at all. Teh". Told of a change of the selection before the app makes its own, the
  keyboard corrected "Teh" where it stood, and the tapped word was selected with its menu, in the same block and in
  another. A "Recieve" just typed became "Receive" by a tap on itself, with no menu. A tap in the margin beside a note,
  which moves the caret by the app too, had the right word corrected without any such call.
- **A finger drifts.** One that went down on "xqzvk" and lifted a few points under it still corrupted the text, while
  the host went by where it lifted and the app by where it went down. Both now go by where it went down.
- **UIKit asks for the tap before or after the lift.** Of 19 times it asked `gestureRecognizerShouldBegin:` for the
  single tap in a run of s41, 10 came after the host's own recognizer, `TapWatch`, was told that the finger had lifted.
  So the host keeps where the finger went down until the next one does.

s41 is the scenario, and s29 taps a right word before a misspelled one. Both were as expected, and s2, s3, s8, s11 and
s18 came out as before, as did s4, with the 4 of 10 it had for #716.

## The Mac

`checker.sh` builds and runs `checker.m`: with the person's own switches, with every switch on and with every switch
off. A switch was changed by naming it on the program's command line, which reaches that process alone.

### What it answers for a string

- A misspelled word is a range in UTF-16 code units. "teh", "recieve", "iPhnoe", "isn’tt" and the whole of
  "well-knwon" are misspelled; addresses, words in capitals, words with digits and a word written twice are not.
- **It finds out the language from the text**: a German sentence has no misspelled word, and a French one its own
  slip. With too little text to tell, it is lenient: "teh" alone was misspelled in the first run, and passed in every
  run after the system's language service had started. Within "I recieve teh letter" it was always misspelled. So a
  checker is asked about a whole block, never a word.
- `ignoreWord:` holds for one document tag and for the word as it is written: "Recieve" stays misspelled after
  "recieve" is ignored, and "recieve" does under another tag.
- `guessesForWordRange:` gives the best first: "receive, relieve", 15 for "teh", none for "xqzvkjw".
  `correctionForWordRange:` gives one word or none: "receive", "the", "another", "word".

### How long it takes

| Block | `checkString:`, median and slowest | `requestCheckingOfString:`: the call | its answer |
|---|---|---|---|
| 10 words | 0.47 and 0.91 ms | 0.003 ms | 0.56 and 0.75 ms |
| 100 words | 1.71 and 2.01 ms | 0.005 ms | 1.76 and 2.20 ms |
| 1,000 words | 11.94 and 12.21 ms | 0.004 ms | 11.79 and 12.16 ms |

- 40 different blocks each, in one process of the last run. In an earlier run one `checkString:` took 39 ms.
- `requestCheckingOfString:` answers on a thread that is not the main one.
- **Suggestions are slow**: over 8 words, `guessesForWordRange:` took 14.7 ms on average and 32.5 at most, and in the
  run before 19.8 and 44.9. `correctionForWordRange:` took 3.5 ms on average and 13.5 at most.
- 1,000 corrected words asked on a queue off the main thread, while the main thread checked blocks, all gave the answers
  the main thread had given.

### Which platform replacements it returns

| Platform replacement | What gives it | Whether the checker follows the switch |
|---|---|---|
| Smart quotes, `"` and `'` | `checkString:` with the type for quotes, each quote by the text before it | No: they come with the switch off |
| Dashes, `--` and `---` to `—`, and `...` to `…` | The type for dashes | No |
| The person's text replacements | The type for replacements. The one the owner has was found; it was counted and not printed | The switch stayed on in every run, so not seen |
| A corrected word | `correctionForWordRange:` | No |
| "dont" to "don’t" | `NSTextCheckingTypeCorrection`, which gave nothing for "teh" and "recieve" | No |
| "i" to "I", and "dont" to "Don’t" at a sentence's start | `NSTextCheckingTypeCorrection` | Yes, the one for capitals |
| A capital for any other word at a sentence's start | Nothing: "hello. world " came back unchanged with every type | |
| A full stop for two spaces | Nothing | |

`NSTextView`, sent the same letters by `insertText:` in a window never shown, made quotes and dashes smart, and "dont"
"Don’t", by the switches. It corrected no misspelled word, capitalised no "world" and made no full stop.

### Which settings it reports

- `NSSpellChecker` reports six switches of System Settings: text replacements, corrected words, quotes, dashes,
  capitals and the full stop. Each but text replacement followed the switch named on the command line; that one stayed
  on.
- **There is none for checking while typing.** The class has no such property. A new `NSTextView` starts with it off,
  and still does with `NSAllowContinuousSpellChecking` or `CheckSpellingWhileTyping` named on the command line, on or
  off; neither is set for every app on the owner's Mac.

### What a run leaves behind

- The program learned no word and sets nothing for the person. What was compared before and after each run is every
  setting for every app and the sizes and times of the files in `~/Library/Spelling`. They were the same in every run
  but the first, whose difference was not printed, so for that run it is inferred. The program's own settings, where
  AppKit could keep that a text view checks while typing, were looked at once, after a run that set it: there were none.
- macOS itself keeps, among the settings for every app, which languages the checker last asked for and when
  (`NSLinguisticDataAssetsRequested`). The first run fell at the time written there, which is its likely difference.
- A process that asked for suggestions and corrected words left an empty language model named by its process number in
  `~/Library/LanguageModeling`, some seconds after it ended. `checker.sh` removes the ones its own runs left.

### In the program's own window

#717 ran `program-in-its-window.sh` on 25 December 2026. It loads `program-in-its-window.m` into `notebook-desktop` on a
library of two lines, which types, right-clicks and chooses menu bar items through the calls AppKit makes. The switches it
tries are set for that process alone. The settings and the dictionary were the same after each run.

- "recieve" had its red dots. A right-click on it opened the menu with "receive", "relieve", Learn Spelling and Ignore
  Spelling, and one on "word" the toolbar.
- Edit ended with Spelling, which held "Check Spelling While Typing" and "Correct Spelling Automatically", each with its
  check mark while on. Each did what it says when chosen.
- The notification AppKit posts of a changed switch turned "Correct Spelling Automatically" on, and changed nothing once
  the person had chosen it. The switch itself was not touched in System Settings.
- With every switch on, what was typed became this, and one Undo gave each back:

  | Typed | Became |
  |---|---|
  | "We saw teh " | "We saw the " |
  | "so i'm " | "So I’m " |
  | "He said \"" | "He said “" |
  | "One -- " | "One — " |
  | "The end  " | "The end. " |

- **Return and letters typed over the word while its menu was open**, since AppKit's text input had the keys that type
  first. #717 gives them to the menu (`docs/design/host-contract.md`, "Keys").

The pictures of #717 are on the Linux machine in `/var/tmp/notebook-rust/spelling-closing-checks/`.

## Not seen

The other four pairs of the spelling and correcting traits; the text view's trait for capitals, which stayed as Notebook
has it, and those for smart quotes, smart dashes and inline predictions, which Notebook does not set; iOS's menu with
actions refused; an iPhone; an iPad's hardware keyboard; `UITextView`'s red in the dark; a checker's answers while an
input method composes; a switch changed in System Settings while the program runs.

## Steps to repeat

1. The Mac's checker: copy `docs/research/spelling/checker.m` and `checker.sh` to a folder there and run
   `bash checker.sh <that folder>`. The program's window: build `notebook-desktop` and `generate-library` in release in a
   checkout there and run `docs/research/spelling/program-in-its-window.sh <results folder>`.
2. The iPhone: apply `text-view-traits.patch`, build `notebook-ios-scenarios` and bundle it as
   `docs/research/ios-text-input.md` says, and make the library with `generate-library --text
   docs/research/spelling/note.txt`. Then run `underlines.sh`, `taps.sh` and `switch.sh`, each as its first lines say.
