# Spelling

How the app finds misspelled words through the platform's checker, keeps and underlines them, offers suggestions, and
takes what the platform puts in place of typed text. It is the design note of the spelling spec (#685), written by
#711 before any of its code; #712 to #717 build it. What each platform does was tried first:
`docs/research/spelling.md`.

## The decisions in short

| The spec asks | Where it is settled |
|---|---|
| A checker as a host ability, and nothing on a host without one | "The host contract" |
| Only blocks on or near the screen, after a pause, never the word the caret is in | "What is asked, and when" |
| An answer about text that has changed is dropped | "Matching an answer to its text" |
| Misspelled words never stored, synced, copied or undone | "Where misspelled words are kept" |
| A red dotted line | "Drawing" |
| Suggestions, Learn Spelling and Ignore Spelling on a right-click | "The menu on the Mac" |
| Corrections, text replacements and smart punctuation, each undone by itself | "Platform replacements" |
| Two switches in the menu bar's Edit menu | "The two switches" |
| Underlines and suggestions on the iPhone | "The iPhone" |

**The app draws the underlines on every platform, the iPhone too.** iOS draws none in Notebook's text view, whatever
the view's traits say. **iOS shows the suggestions there**: it already does, at a tap, and the host has no way to
refuse that menu, so one of ours would come beside it.

## Decision records it touches

No record is contradicted.

| Record | How this note keeps it |
|---|---|
| ADR 0003, one way to change content | A suggestion and a platform replacement are each an edit, made by an action. A misspelled word is not content. |
| ADR 0005, own text layout and drawing | The app draws the underlines from its own layout. |
| ADR 0006, one host contract | What a host's checker can do is an ability. Shared code asks for it and never which platform it is on. |
| ADR 0007, the platform queries our text | A checker is given a string and never the text input document, since it is asked about blocks the document may not hold. |
| ADR 0008, no async runtime | A host answers by event, from a queue of its own. |

## The host contract

`host-contract` gains one ability, one preference and five services. They are host services like the clipboard's: each
request is a `HostRequest::Service { id, service }` and gets exactly one `HostEventKind::ServiceReply { id, result }`,
later and never from inside the call that drained it.

```
HostAbilities::spell_checker: SpellChecker
SpellChecker::None                   // no checker: the app asks nothing
            | FindsWords             // finds misspelled words; the platform itself suggests and replaces
            | FindsAndReplaces       // also suggests, learns, ignores and answers for typed text

Preferences::corrects_spelling: bool // the person has the platform correct words as they type

ServiceRequest::FindMisspelledWords { text: String }
    -> ServiceResult::MisspelledWordsFound(Vec<Range<usize>>)
ServiceRequest::SuggestSpellings { text: String, word: Range<usize> }
    -> ServiceResult::SpellingsSuggested(Vec<String>)
ServiceRequest::ReplaceTyped { text: String, typed: Range<usize>, correct_spelling: bool }
    -> ServiceResult::TypedReplaced(Vec<PlatformReplacement>)
ServiceRequest::LearnSpelling { word: String }
    -> ServiceResult::SpellingLearned
ServiceRequest::IgnoreSpelling { word: String }
    -> ServiceResult::SpellingIgnored

PlatformReplacement { range: Range<usize>, text: String }
```

- **The request #712 adds is `ServiceRequest::FindMisspelledWords`, and the event that answers it is
  `HostEventKind::ServiceReply` with `ServiceResult::MisspelledWordsFound`.** #713 adds the suggestions, learning and
  ignoring, and #714 `ReplaceTyped` and the preference.
- **Ranges are UTF-8 bytes of the `text` sent**, on character boundaries, in order and not overlapping (ADR 0004).
  Both platforms count in UTF-16 code units, and the host converts.
- **`text` is a whole block's.** The Mac's checker finds out the language from the text, and is lenient with a word
  alone.
- **A host with a lesser ability answers `Failed(Unavailable)`** to a service it lacks, though the app sends it none.
- **No preference says whether to check while typing.** The Mac has no such setting for every app and iOS tells an app
  of none. A field that no host fills is left out, so checking starts on, as the spec says for that case.
- **The other typing switches stay in the host**, which reads them at each `ReplaceTyped`, so a change of one is
  followed with no event. Spelling correction alone is reported, because the app has a switch of its own over it.
- A change of `corrects_spelling` comes as a `StateChanged`, like any other preference.

## What is asked, and when

The shell of `notebook-app` asks. A block is due when all of these hold:

- the ability is not `None`, and checking is on;
- the block is in the viewport or within one viewport's height above or below it;
- no answer is kept for its text as it is now, and no request about that text is unanswered;
- its text is not blank, and no composition is open in it;
- 300 ms have passed since its text last changed. A block that has just come near the screen has no such wait.

Due blocks are asked about at the end of a frame, from the viewport outwards, one request for a block and at most 16
requests unanswered at once. A pause's end is one more time among the app's wake-ups (`Wakes`). A fast scroll thus
asks about no block it has already left behind, and a block that stays near is asked about once.

**The word the caret is in** is not left out of the request, since the checker needs the whole block. It is left out
of the drawing: a misspelled word with the caret inside it or at either end is not underlined while the notebook view
has the keyboard's focus. The underline then comes as the caret leaves, with no request. A selection that holds
characters hides none.

## Matching an answer to its text

For each unanswered request the shell keeps the `RequestId`, the block and the text it sent. An answer is taken only
if the block is still loaded and its text equals that text. Otherwise it is dropped, and the block is due again by the
rules above. The comparison is of the text itself and not of a count of changes, so an edit undone before the answer
comes loses nothing. `Failed` keeps nothing, and the block is not asked about again until its text changes.

## Where misspelled words are kept

In `notebook-app`'s shell, by block: the text the answer was about, and the misspelled words in it as ranges. They go
when their block is let go of, when the notebook is switched, and when the app closes. They are not in the library,
not in a patch, not in a fragment and not in the interface model, since no action sets them: they are something
derived from the text, as a layout is. So nothing about them can be stored, synced, copied or undone.

**When a kept block's text changes**, by an edit, an Undo or a remote change, the kept words are carried over at once.
The old and the new text have a common start and a common end, and what lies between has changed:

- a word wholly in the common start stays where it is;
- a word wholly in the common end moves by the difference in length;
- a word that the change touches, also only at one of its ends, goes.

The underline therefore moves with its word and goes as soon as the word is edited, before any new answer. The kept
answer is then of an older text, so the block is due after its pause. This is one pure function over two texts and the
ranges, and needs to know nothing of edits. A block split or joined falls under the same rule: the part that keeps the
block's id keeps the words of its common start, and the other is a new block.

## Drawing

- `notebook-drawing` draws the underlines with their block, from the block's layout, in `ViewportContents` beside the
  selection and the found word, so that a list item being dragged takes its underlines along. A word that wraps has
  one on each of its lines.
- **Look.** A row of round dots, 2.67 across and 1.33 apart, as `UITextView` draws, their bottom where a composing
  underline's is. The row starts at the word's left edge and holds as many whole dots as fit. Their colour joins
  `Theme` as `misspelled_word`: 255, 56, 60 in the light appearance. The dark one was not measured, and #712 picks it
  against the dark paper. Its lengths join `theme.rs` beside `COMPOSING_UNDERLINES`.
- **Order.** Over the text and the selection's highlight, under the caret. On a host that draws the selection they are
  in the stretch under the platform's selection views.
- They change no layout and no height, so an answer asks for a frame and lays nothing out.

## The menu on the Mac

With `FindsAndReplaces`, a right-click with the pointer on an underlined word:

1. selects the word, and asks `SuggestSpellings` with the block's text;
2. opens the kit's menu at the word when the answer comes, with up to five suggestions, best first, or a disabled "No
   Suggestions", then a separator, Learn Spelling and Ignore Spelling.

The menu waits for its answer because its size depends on it. The Mac's suggestions took 45 ms at worst, which is
under three frames of 60 a second. Any event that presses a key or a button, scrolls or changes the text before then
drops the answer. `Failed` opens the menu with "No Suggestions".

- **A suggestion** replaces the word by the action below, and is an undo step of its own.
- **Learn Spelling and Ignore Spelling** send the word as it is written. The app takes the underline from every kept
  word with the same text at once. When the reply comes it marks every kept answer as old, drops the answers to
  requests sent before it, and asks again about the blocks near the screen; the old underlines stay until the new
  answers come, so nothing flashes. An ignored word is ignored in every notebook until the app closes.
- A word learned or forgotten in another app shows once a block is next asked about.
- **Anywhere else**, also on a misspelled word that is not underlined, a right-click shows the toolbar as
  `docs/design/toolbar.md` says.

## Platform replacements

A platform replacement is what the platform puts in place of text just typed. "Correction" alone is a word of
transcription (`GLOSSARY.md`).

- **On the iPhone** the keyboard makes them, through `replace_range` of the text input document, as it does now.
- **With `FindsAndReplaces`** the app asks. When text input adds a space, a line break, a quote or a closing mark such
  as `)`, the shell sends `ReplaceTyped` with the block's text and, as `typed`, the stretch from the start of the last
  run of characters other than spaces to the caret. That run holds the word that just ended, a quote, or the hyphens
  of a dash, and both spaces after it when a second one was typed. A line break asks about the block it ended.

The host answers with replacements inside `typed` only. The app takes them if the block's text still starts with the
sent text up to the end of `typed`, so typing on after it loses nothing, and drops them all otherwise. It asks nothing
while a composition is open, and nothing about text that was pasted, undone, synced or changed by an action.

**How one becomes an edit.** One action, `ReplaceKeepingSelection { over, text }`, serves a suggestion and a platform
replacement. It makes one edit that:

- gives the new text the formats of the first character it replaces. Text typed over a word takes the typing's formats
  instead, which is a row in `docs/not-yet.md`, so this is not `Action::Type`;
- keeps the caret where it was in the text after the replacement, so typing goes on, or puts it after the new word
  when the word was selected for the menu;
- is an undo step of its own: it ends the open step before and after.

All replacements of one answer are one edit and one step.

**Undone, a replacement stays undone.** After Undo reverses one, the shell keeps the block and the stretch, moved by
later changes as a misspelled word is. `ReplaceTyped` is not sent for a word that touches it, until the word is
edited. Redo works as for any step.

**A list comes first.** The marker typed at a block's start makes its list, as the polish spec (#684) built it,
in the same action as its space, before the shell looks at what ended. A block that has just become a list item asks
nothing, so "- " never becomes a dash.

**What the macOS host does with a request**:

| Replacement | Made by | Only while |
|---|---|---|
| Text replacement, quotes, dashes | `checkString:` over the block, with the types whose switches are on | each one's switch is on |
| A corrected word | `correctionForWordRange:` | `correct_spelling` is true |
| "i", and a capital at a sentence's start | the host: the first letter of a word that starts the block or follows `.`, `!` or `?` and a space | the switch for capitals is on |
| A full stop for two spaces | the host: a letter, a digit or a closing mark, then two spaces | its switch is on |

- The checker does not follow these switches itself, but for the capital in what it corrects, and gives no capital for
  a word spelled right and no full stop. So the host picks the types and makes those two, by pure functions in
  `host-shared` that Linux tests.
- Where two fall on the same word, a text replacement wins over a corrected word, and the capital goes over either.
- The host never sends `recordResponse:` or any other call that teaches the checker, except for Learn Spelling.

## The two switches

| Setting | On the menu | Values | Default | Reach |
|---|---|---|---|---|
| `check_spelling` | Check Spelling While Typing | 0, 1 | 1 | this device |
| `correct_spelling` | Correct Spelling Automatically | 0, 1 | the host's `corrects_spelling` | this device |

- They are settings of `docs/design/settings.md`, held by the library's device values and with no row in the settings
  pane. A default that comes from the host is what `text_size` has, so a switch a person never chose goes on following
  System Settings, and one they chose follows it no more.
- **`check_spelling`** at 0 forgets every kept word at once and asks nothing. At 1 the blocks near the screen are due.
- **`correct_spelling`** is the `correct_spelling` of `ReplaceTyped`, and governs corrected words alone.
- The menu bar's Edit menu gains a submenu Spelling with both, each checked while it is on. The contract gains
  `MenuBarEntry::Submenu(MenuBarMenu)` and `MenuBarItem::checked: bool`. The app sends the submenu only to a host with
  `FindsAndReplaces`. Each item names an action of the action table, with no key.

## The iPhone

- **Underlines**: the app's, by `FindMisspelledWords`, as on the Mac.
- **Suggestions**: iOS's menu. A tap on a misspelled word selects it and shows the menu above it, where the finger's
  toolbar would be. The app does nothing for the tap and opens no menu, and the text view's traits stay as they are.
  A choice arrives through `replace_range`, which makes it an undo step of its own already.
- **One tap or two.** On a word typed just before, iOS places the caret at the first tap and shows its menu at the
  second. That is left as it is.
- **Never twice.** iOS draws no red underline in this view, and its blue line lies under a word it has corrected,
  which the checker knows. If a later iOS draws red ones, the scenario of #716 shows both, and the host reports
  `None`.
- **The Check Spelling switch cannot be read**, so the underlines come whatever it says. The iPhone has no switch of
  Notebook's own, by the spec. #716 adds the row to `docs/not-yet.md`.
- **The keyboard's correction** goes on as now. The change rule under "Where misspelled words are kept" takes the
  underline off a word the keyboard replaces.

## What each host does

| | macOS | iOS | Linux desktop | Test host |
|---|---|---|---|---|
| `spell_checker` | `FindsAndReplaces` | `FindsWords` | `None` | what the script's host line says |
| Checker | `NSSpellChecker`'s shared one, with one document tag for the app's life | one `UITextChecker` | none | a fixed list, below |
| Finding | `requestCheckingOfString:` for spelling alone | `rangeOfMisspelledWordInString:`, word by word | | the list |
| Language | found out by the checker from the text | below | | English |
| `corrects_spelling` | `automaticSpellingCorrectionEnabled`, sent again on its notification | `false`, and nothing reads it | `false` | what the script says |

- **No checker's work is on the main thread.** A corrected word took up to 13.5 ms there and suggestions up to 45, and
  a frame has 16. Each Apple host runs its checker on one serial queue, so that answers come in the order asked, and
  hands each to the main thread, where it becomes a `ServiceReply`. The Mac's checker gave the same answers off the
  main thread in 1,000 tries, though Apple's documentation does not promise it. If it proves wrong, corrections go to
  the main thread between frames, never into a key's own turn.
- **The checker starts at the first request**, never on the launch path (`docs/architecture.md`).
- **iOS and languages.** `UITextChecker` has to be told a language. The host marks a word only if every one of the
  person's preferred languages that the checker has finds it misspelled, so a person who writes in two languages sees
  neither marked in full. Each language is one more pass, of 2 ms for 1,000 words.
- **iOS and addresses.** `UITextChecker` marks parts of links and mail addresses, and the Mac's does not. The iOS host
  drops what lies in a link that `NSDataDetector` finds. This was not tried; #716 tries it.
- **Nothing leaves the device.** Both checkers are the system's own, and the app sends a word to no service.
- **The test host's checker** knows a short list and nothing else: "recieve" (receive, relieve), "teh" (the, ten),
  "anothr" (another) and "xqzvk" (no suggestion). It corrects each to its first suggestion, holds "omw" as a text
  replacement for "on my way", and makes the same punctuation, capitals and full stops as the Mac through the
  functions of `host-shared`. It keeps the words learned and ignored for a script to read, and asks no dictionary of
  the system's.

## Speed

- A key adds no request before the pause but `ReplaceTyped` at a word's end, which copies one block's text. The kept
  words of the edited block alone are carried over.
- A frame that scrolls asks about the blocks that came near, at most 16 at once. Nothing is laid out again.
- The budgets are the ones there are. #712 and #714 run the typing and scrolling instruction counts and speed tasks
  with the test host's checker on.

## Testing

Scripts on the test host, in the format of `docs/design/scripts.md`, which #712 to #715 extend:

| Step or line | What it does |
|---|---|
| `host ... with a spell checker`, `host ... that finds misspelled words` | The ability, over any host line |
| `spell checker answers`, `spell checker holds answers` | Answers the oldest request, or keeps all until told |
| `expect spelling asked about "<text>" ...` | The texts of the requests since the last look, in order |
| `expect misspelled words underlined "<word>" at <x>,<y> width <w>, ...` | The rows of dots the frame drew, as literals |
| `expect spelling learned "<word>"` | What the test host's checker was taught |
| `system correction <switch> on`, `off` | One of the host's typing switches |

- The carrying over of kept words is tested through scripts that type, undo and sync before, in and after a word.
- `host-shared`'s capital and full stop are tested in its own test program against literal texts.
- **On the Mac and in the simulator** the checks run on stand-in libraries. No test learns a word or changes a setting
  there. Learn Spelling is sent only on the test host.

## What `docs/not-yet.md` gains

Each row comes with the ticket that leaves the thing out:

| Missing | Ticket |
|---|---|
| Following iOS's Check Spelling switch, which an app cannot read | #716 |
| A checker on Linux | #717 |
| Checking the search field, dialogs and the settings pane's field | #717 |

## Options weighed

- **iOS's underlines, by a trait of the text view.** Tried with every pair of traits: none came.
- **A hidden `UITextView` with the same text, its underlines read back.** It would find the switch out as well, but it
  lays every block out a second time and depends on a view nobody sees. `UITextChecker` answers directly.
- **The app's own menu on the iPhone.** iOS's comes at the same tap and cannot be refused, short of turning off the
  keyboard's correction or keeping the touch from UIKit, which would lose the double tap and the loupe on that word.
- **Misspelled words in the interface model.** Only actions change it (ADR 0014), and an answer is not something a
  person asked for.
- **A count of changes on each block to match answers by.** Comparing a block's text costs less than the request did,
  and needs nothing kept in step.
- **One request for all the blocks on screen.** An edit to any would drop the answer about all.
- **Following `NSAllowContinuousSpellChecking`.** It changed nothing on macOS 26 and no Apple document names it.
