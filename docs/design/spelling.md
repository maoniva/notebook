# Spelling

How the app finds misspelled words through the platform's checker, keeps and underlines them, offers suggestions, and
takes what the platform puts in place of typed text. It is the design note of the spelling spec (#685), written by
#711 before any of its code; #712 to #717 build it. What each platform does was tried first:
`docs/research/spelling.md`.

## The decisions in short

| The spec asks | Where it is settled |
|---|---|
| A checker as a host ability, and nothing on a host without one | "The host contract" |
| Only blocks in or near the viewport, after a pause, never the word the caret is in (left out of the drawing, not of the request) | "What is asked, and when" |
| An answer about text that has changed is dropped | "Matching an answer to its text" |
| Misspelled words never stored, synced, copied or undone | "Where misspelled words are kept" |
| A red dotted line | "Drawing" |
| Suggestions, Learn Spelling and Ignore Spelling on a right-click | "The menu on the Mac" |
| Corrected words, text replacements and smart punctuation, each undone by itself | "Platform replacements" |
| Two switches in the menu bar's Edit menu | "The two switches" |
| Capitals at a sentence's start on and off, on the Mac and the iPhone (#959) | "The capitals switch" |
| Underlines, suggestions and Ignore on the iPhone (#961) | "The iPhone" |

**The app draws the underlines on every platform, the iPhone too.** iOS draws none in Notebook's text view, with any of
the five pairs of traits tried. **The app shows its own choices there too** (#961), in a bar that looks
as the toolbar does (#1087), since iOS's menu cannot hold Ignore: the host refuses iOS's tap on a word the app finds misspelled, which keeps iOS's menu away and leaves the keyboard
correcting.

## Decision records it touches

No record is contradicted.

| Record | How this note keeps it |
|---|---|
| ADR 0003, one way to change content | A suggestion and a platform replacement are each an edit, made by an action. A misspelled word is not content. |
| ADR 0005, own text layout and drawing | The app draws the underlines from its own layout. |
| ADR 0006, one host contract | What a host's checker can do is an ability. Shared code asks for it and never which platform it is on. |
| ADR 0007, the platform queries our text | A checker is given a string and never the text input document, since it is asked about blocks the document may not hold. |
| ADR 0008, no async runtime | A host answers by event, from a thread of its own. |
| ADR 0014, actions change the interface model | A right-click on an underlined word is an action. The misspelled words themselves stay outside the model ("The menu on the Mac"). |

## The host contract

`host-contract` gains one ability, two preferences and four services, below. It also gains a submenu and a check mark in
the menu bar ("The two switches", #715) and one call of the text input document ("The iPhone"). The services are
like the clipboard's: each request is a `HostRequest::Service { id, service }` and gets exactly one
`HostEventKind::ServiceReply { id, result }`, later and never from inside the call that drained it.

```
HostAbilities::spell_checker: SpellChecker
SpellChecker::None                   // no checker: the app asks nothing
            | FindsAndSuggests       // finds misspelled words and suggests; the keyboard replaces typed text
            | FindsAndReplaces       // also learns and answers for typed text

Preferences::replaces_misspelled_words: bool // the platform's own switch for corrected words
Preferences::capitalizes_sentences: bool     // and for a capital at a sentence's start

ServiceRequest::FindMisspelledWords { text: String }
    -> ServiceResult::MisspelledWordsFound(Vec<Range<usize>>)
ServiceRequest::SuggestSpellings { text: String, word: Range<usize> }
    -> ServiceResult::SpellingsSuggested(Vec<String>)
ServiceRequest::ReplaceTyped { text: String, replaceable: Range<usize>, corrected_words: CorrectedWords,
                               with_capitals: bool }
    -> ServiceResult::TypedReplaced(Vec<PlatformReplacement>)
ServiceRequest::LearnSpelling { word: String }
    -> ServiceResult::SpellingLearned

CorrectedWords = NoWord | AllBut(Vec<String>)      // which misspelled words may be corrected
PlatformReplacement { range: Range<usize>, text: String }
```

- **The request #712 adds is `ServiceRequest::FindMisspelledWords`, and the event that answers it is
  `HostEventKind::ServiceReply` with `ServiceResult::MisspelledWordsFound`.** #713 added the suggestions and learning,
  and #714 `ReplaceTyped` and the preference. Only `ReplaceTyped` names ignored words, and only those
  written in the text it asks about ("Ignored words").
- **Ranges are UTF-8 bytes of the `text` sent**, on character boundaries, in order and not overlapping (ADR 0004).
  Both platforms count in UTF-16 code units, and the host converts.
- **`text` is a whole block's.** The Mac's checker finds out the language from the text, and is lenient with a word
  alone.
- **A host with a lesser ability answers `Failed(Unavailable)`** to a service it lacks, though the app sends it none. A
  host with `FindsAndSuggests` answers one thing more, `ReplaceTyped` `with_capitals`, with the capital at a sentence's
  start alone ("The capitals switch"), since its keyboard makes every other replacement.
- **No preference says whether to check while typing.** The Mac has no such setting for every app and iOS tells an app
  of none. A field that no host fills is left out, so checking starts on, as the spec says for that case.
- **The other typing switches stay in the host**, which reads them at each `ReplaceTyped`, so a change of one is
  followed with no event. Those for corrected words and for capitals are reported, because the app has a switch of its
  own over each, and the host then does as the request says and not as they do.
- A change of `replaces_misspelled_words` or `capitalizes_sentences` comes as a `StateChanged`, like any other
  preference.

## What is asked, and when

The shell of `notebook-app` asks. A block is due when all of these hold:

- the ability is not `None`, and checking is on;
- the block is in the viewport or within one viewport's height above or below it;
- it has no answer kept, or an old one, and no request about its text as it is now is unanswered;
- its text is not blank, and no composition is open in it;
- 300 ms have passed since its text last changed. A block that has just come near the viewport has no such wait.

Due blocks are asked about at the end of a frame, from the viewport outwards, one request for a block and at most 16
requests unanswered at once. A pause's end is one more time among the app's wake-ups (`Wakes`). A fast scroll thus
asks about no block it has already left behind, and a block that stays near is asked about once.

**The word the caret is in** is left out of the drawing and not of the request. This departs from the letter of the spec
("never the word the caret is in") and keeps what it is for: the checker needs the whole block to tell the language, and
the person sees no line under what they are typing. So a misspelled word with the caret inside it or at either end is
not underlined while the notebook view has the keyboard's focus. The underline then comes as the caret leaves, with no
request. A selection that holds characters hides none.

## Matching an answer to its text

This section is about requests to find words; "Platform replacements" has the rule for `ReplaceTyped`. For each
unanswered request the shell keeps the `RequestId`, the block and the text it sent. An answer is taken only if the block
is still loaded and its text equals that text, and is then **fresh**. Otherwise it is dropped, and the block is due
again by the rules above. The comparison is of the text itself and not of a count of changes, so an edit undone before
the answer comes loses nothing. `Failed` is kept as a fresh answer with no misspelled words, so the block is not asked
about again until its text changes.

## Where misspelled words are kept

In `notebook-app`'s shell, by block, as `MisspelledWords` of `notebook-editor`: the block's text, the misspelled words in
it as ranges, and whether the answer is fresh or old. They go when their block is let go of, when the notebook is
switched, and when the app closes. They are not in the library, not in a patch, not in a fragment and not in the
interface model, since no action sets them: they are something derived from the text, as a layout is. So nothing about
them can be stored, synced, copied or undone.

**When a kept block's text changes**, by an edit, an Undo or a remote change, the kept words are carried over at once
and the answer is old from then on. The old and the new text have a common start and a common end, and what lies between
has changed:

- a word wholly in the common start stays where it is;
- a word wholly in the common end moves by the difference in length;
- a word that the change touches, also only at one of its ends, goes.

The underline therefore moves with its word and goes as soon as the word is edited, before any new answer. The block is
due after its pause because its answer is old, also when an Undo has brought back the very text the answer was about: a
word that went as it was edited gets its underline back with the new answer. This is one pure function over two texts
and the ranges, and needs to know nothing of edits. A block split or joined falls under the same rule: the part that
keeps the block's id keeps the words of its common start, and the other is a new block.

## Ignored words

The words the person ignored are kept with the library and synced (#960; `docs/design/storage.md`, "`ignored_words`";
`docs/design/sync.md`, "Ignored words: both sides' words are kept"). The app holds them, and no host
keeps any, so they count alike on every platform.

- **They are left out of every answer** as it is taken in: a misspelled word whose text is an ignored word, byte for
  byte, is not kept. So "Teh" stays underlined after "teh" is ignored.
- **A word ignored, here or on another device, leaves the kept words at once.** The answers stay fresh, since the rest of
  them holds, and nothing is asked again.
- **An ignored word is not corrected as it is typed.** `ReplaceTyped` carries, as `CorrectedWords::AllBut`, the
  ignored words whose letters stand in `replaceable`, and the host leaves out a corrected word only when the whole of the
  text it would replace is one of them, byte for byte. The host decides it, since its checker alone knows where a word ends:
  with "teh" ignored, "teh/recieve" becomes "teh/receive", and with "dosen" ignored, "dosen't" is still corrected. Text
  replacements, quotes, dashes and capitals come all the same.

## Drawing

- `notebook-drawing` draws the underlines with their block, from the block's layout, in `ViewportContents` beside the
  selection and the found word, so that a list item being dragged takes its underlines along. A word that wraps has
  one on each of its lines.
- **Look.** A row of round dots, 2.67 across and 1.33 apart, as `UITextView` draws, their bottom where a composing
  underline's is. The row starts at the word's left edge and holds as many whole dots as fit. Their colour joins
  `Theme` as `misspelled_word`: 255, 56, 60 in the light appearance and 255, 66, 69 in the dark one, a little
  lighter, which #712 picked against the dark paper. Its lengths join `theme.rs` beside `COMPOSING_UNDERLINES`.
- **Order.** Over the text and the selection's highlight, under the caret. On a host that draws the selection they are
  in the stretch under the platform's selection views.
- They change no layout and no height, so an answer lays nothing out. It asks for a frame when it changes the underlines
  of a block in the viewport or of one a list drag moves, whose home may lie elsewhere, and when 16 requests were
  unanswered, since the frame then asks about the blocks that waited.

## The menu on the Mac

With `FindsAndReplaces`, a right-click with the pointer on an underlined word:

1. opens the context menu, which these choices lead (`docs/design/toolbar.md`, "The context menu"): it selects the word and hides the toolbar, by an action of its own, `SelectMisspelledWord`, and asks
   `SuggestSpellings` with the block's text;
2. opens the menu when the answer comes, with up to five suggestions, best first, or a disabled "No Suggestions", then a
   separator, Learn Spelling and Ignore Spelling, and after them the rest of the context menu. On a host whose menus are
   the platform's, as the Mac's are, it is the
   platform's own and opens where the pointer was pressed, as the Mac's context menus do, also when the word
   has moved while the answer was awaited. The kit's opens at the word.

On a host with `FindsAndSuggests` a finger's tap opens the choices instead, in a bar that looks as the toolbar does
("The iPhone").

The menu waits for its answer because its size depends on it. The Mac's suggestions took 45 ms at worst, which is
under three frames of 60 a second. Before then the answer is dropped by a press of a key or a button, a text
command, a choice in the menu bar, the window losing the keyboard's focus, and a change to the text of the word's block.
A scroll drops it too: input that scrolls by some distance, or a move of the notebook's scroller, whatever motion a host
reports for it and also where the app itself glides it on. On a host with scrollers of its own, one that scrolls
something else, such as the note list, drops nothing. Fingers resting on a trackpad scroll nothing and drop nothing. An
answer that comes when the word is no longer laid out opens no menu.

While the menu is open, a change of that text from another device carries the word over as "Where misspelled words are
kept" says, and the selection with it, its anchor at the end it was at, so the word stays selected and a suggestion
goes over it. The menu closes when the word goes, and at any action that moves the selection elsewhere. `Failed` opens
the menu with "No Suggestions".

**The shell holds the toolbar back** from that right-click until the menu has closed or been dropped, and afterwards
for as long as the word stays selected, as for any word a right-click selected. The model holds nothing for it: the
action only hides the toolbar. `docs/design/toolbar.md`, "The context menu", has the rule.

- **The keys go to the menu while it is open.** On a host whose menus are the platform's they are the platform's, and those
  the menu takes are not sent (`docs/design/host-contract.md`, "Menus the platform shows"). The rest of this bullet is of
  the kit's menu, which the Mac's driven window draws. An arrow, a letter and Return choose in it and type nothing over
  the word. The macOS host gives a key that types to the text input system first, so it asks the app whether something
  over the text takes it (`docs/design/host-contract.md`, "Keys"). A key the menu has no use for, such as a full stop
  or Backspace, still goes on to the text and changes the word (`docs/not-yet.md`, "A modal menu and calendar").
- **A suggestion** replaces the word by the action below, and is an undo step of its own.
- **Learn Spelling** sends the word as it is written. The app takes the underline from every kept
  word with the same text at once, marks every kept answer as old, and forgets the unanswered requests to find words,
  whose answers are then dropped. The blocks near the viewport are therefore due, and their other underlines stay until
  the new answers come, so nothing flashes. A host carries out requests in the order they were sent, so every answer
  asked for after the choice knows of it, and nothing waits for the reply.
- **Ignore Spelling** adds the word, as it is written, to the library's ignored words ("Ignored words"), in every notebook
  and for good. It is saved as an edit is and is no undo step.
- A word learned or forgotten in another app shows once a block is next asked about.
- **Anywhere else**, also on a misspelled word that is not underlined, a right-click opens the context menu without these
  choices.
- **ADR 0014.** The shell looks in the kept words to choose the action, as it looks in the layouts to find the text
  under a press. What the press does to the model is in the action alone. "What stays outside" of
  `docs/design/interface-model.md` has a row for the kept words and the menu.

## Platform replacements

A platform replacement is what the platform puts in place of text just typed. "Correction" alone is a word of
transcription (`GLOSSARY.md`).

- **On the iPhone** the keyboard makes them, through the text input document ("The iPhone").
- **With `FindsAndReplaces`** the app asks. When text input adds a space, a line break, a quote or a closing bracket
  (`)`, `]`, `}`), the shell sends `ReplaceTyped` with the block's text and `replaceable`, a stretch of it that ends at
  the caret. A line break asks about the block it ended, with that block's typed stretch as it was before the break, and
  `replaceable` then ends at that block's end. Other marks ask nothing until the space after them, since the `.` of
  `a.com` ends no word.

**Only text just typed.** Every replacement, of any kind, lies wholly in `replaceable`. The host gives no other, and the
app drops one that does not. The host still reads the whole text: to tell the language, to find where words start, and
to give a quote its direction.

The shell keeps the **typed stretch**: the text that text input has put in one block, in one piece, ending at the caret.
Backspace at its end shortens it. Text that a composition leaves there joins it, and so does what text input puts in
place of its last characters, as press and hold does with "é": that is typing here, though it is an undo step of its own
(`docs/design/interface-model.md`, the paragraph on `Type`). It starts again, empty, when the caret moves by anything
but typing, and at a paste, an Undo, a Redo, any other action that changes the text, a line break, or a remote change to
the block. A platform replacement does not empty it: the stretch then holds the new text in place of the old.
`replaceable` starts at the later of two places: the start of the typed stretch, and the start of the last run of
characters other than spaces. When what was just typed is an apostrophe after a letter, it is the apostrophe alone, as
below.

- In a block just typed, `replaceable` holds the word that just ended, a quote, or the hyphens of a dash, and both
  spaces after it when a second one was typed.
- With the caret put after an old or a pasted "recieve", a space makes `replaceable` that space alone, and the word
  stays.
- With "eve " typed after an old "reci", the word "recieve" starts before `replaceable` and stays.
- An old or a pasted `"` or `--` earlier in the block stays, though `checkString:` over the block returns it.
- **Two spaces** become a full stop only when both lie in `replaceable`. With the caret put after an old "word ", one
  more space changes nothing, since the first is not text just typed. After a corrected word they do, as the typed
  stretch goes on over it.

**A word put in is final.** Where a platform replacement put in text with a letter in it, a text replacement, a
corrected word or a capital, no later answer replaces that text again. The shell keeps where such text lies for as long
as the typed stretch or an unanswered request holds it, and drops a replacement that overlaps it. The host therefore
gives each word, mark or pair of spaces as a replacement of its own, never two as one.

The text is typed text again, and no longer final, once the person goes on writing the word: when Backspace takes a
character of it, or when a letter or a digit follows it with no space between.

- With "hl" as a text replacement for "hello", a first space at a block's start gives "hello ", and a second gives
  "hello. ": the full stop is taken, and the capital and any corrected word for "hello" are dropped.
- "some " at a block's start becomes "Some ". Backspace takes the space alone, and "Some" is still final: a space or a
  comma typed there changes nothing in it. With "thign " typed there instead, letters follow it, so "Somethign" is typed
  text and becomes "Something".
- Quotes and dashes hold no letter, so "dosen’t" is still corrected after its apostrophe was made smart.
- **Accepted:** a text replacement made of marks alone is not final either, since an answer does not say of what kind a
  replacement is. With "sh" as a text replacement for "--", a second space after it makes the hyphens a dash. One Undo
  gives them back.

**An apostrophe does not end a word.** `'` or `’` after a letter asks with the apostrophe alone as `replaceable`, so
only the smart quote can come back, and "doesn'" is not taken for a finished word. The rest waits for the character that
ends it.

**Taking an answer.** For each unanswered `ReplaceTyped` the shell keeps the `RequestId` and the place where its
`replaceable` lies in the block. It takes an answer only while it keeps the request, and drops any other. It does not
go by whether the block holds the same text at that place, since that can be other text that reads the same. What
happens to the block since the request was sent decides:

- **Typing straight on keeps it**: text that text input or a composition adds at the end of the typed stretch, or puts
  in place of characters that lie after the request's place, and a line break typed at the stretch's end. So does a move
  of the caret by itself.
- **A platform replacement sends the requests after it again.** The unanswered requests of the block whose places end
  where the replaced text ends, or after it, are forgotten and sent again in the same order, each with the text as it is
  now and its place moved, or grown, with that text. The answers to the first sending are dropped. All of them are sent
  again, also where the replaced text lies before the place, because a capital depends on the text before it.
  One whose place ends inside the replaced text is forgotten and not sent again, since the word it asked about is gone.
- **Any other change to the block's text forgets all its unanswered requests**:
  - every deletion, by Backspace too, though Backspace leaves the typed stretch standing, and also one that takes out
    the line break at either end of the block, by joining it with another or, on another device, by removing the block
    before or after it in the note;
  - typing, a line break too, once the caret has moved by anything but typing since the request was sent;
  - an Undo, a Redo, a paste, a remote change, a suggestion chosen in the menu, and any other action that changes the
    text.
- **Letting go of the block forgets them too**, and so does switching the notebook.

Typed faster than the checker answers, with every switch on:

| Typed, before any answer comes | What happens |
|---|---|
| After an old "a ": "recieve teh ", or `dosen't ` and one more space | "a receive the " and "a doesn’t. " come out, as when typed slowly: the later requests are sent again after each platform replacement. |
| After an old "a ": "foo", two spaces, "bar " | The full stop is put in and the request about "bar " is sent again, so "foo. Bar " comes out. "word", two spaces and "teh " give "word. The " in the same way. |
| "teh " at the start of a block that holds an old "teh x", then Backspace four times | The first Backspace forgets the request. The old "teh " now lies where the typed one was, and stays. |
| "teh" at the start of the block "def", Return, Backspace | Taking out the line break forgets the request about the block it ended, so "tehdef" stays, and so does "tehmdef" with an "m" typed next. |
| "teh " after an old "teh " in a block, then the caret moved to the block's start and "teh " | The typing after the move forgets the first request, so its answer cannot fall on the old word. The second word is asked about by itself, and "The teh teh " comes out. |

**Accepted:** a word whose answer had not come yet at a deletion, or at typing elsewhere in its block, stays as typed.
The Mac answers in a few milliseconds, so a person seldom gets there first.

The app asks nothing about typed text while a composition is open, and drops an answer that comes during one, so none
interrupts it. Only corrected words turning off and capitals turning on or off send the unanswered requests again during
one ("The two switches", "The capitals switch"). A request the checker fails to answer is forgotten, and its word stays
as typed.

**The selection stays where it is in the text**, wherever it was put before the answer came: an end at a note date
stays there, and the caret goal that moving up and down keeps is kept.

**How one becomes an edit.** #713 built it for a suggestion alone, as `MakeReplacement { over, text }`, one replacement
with the caret after it. #714 widened it to `MakeReplacements { replacements, caret }`, as follows, and #716 added
`known_to_text_input`. One action, `MakeReplacements { replacements, caret, known_to_text_input }`, serves a suggestion
and a platform replacement. It takes a list, each with its own range and text, and makes
them as edits joined in one undo step, that:

- gives each new text the formats of the first character it replaces, so no range is empty and no text holds a line
  break. Text typed over a word takes the typing's formats instead, which is a row in `docs/not-yet.md`, so this is not
  `Action::Type`;
- puts the caret as `caret` says: `KeptInText`, where it was in the text around the replacements, so typing goes on, and
  at the end of the new text when it lay inside what was replaced; or `AfterNewText`, for a word that was selected,
  which also hides the toolbar and asks `Reveal` as `Type` does;
- is an undo step of its own: it ends the open step before and after. All replacements of one answer are one step;
- asks `TellTextInput` unless `known_to_text_input` is true, which it is only on the iPhone ("The iPhone"): there the
  change came through the text input document, as with `Type`.

**Undone, a replacement stays undone**, with nothing kept for it but where a capital was and the text around it. Undo
empties the typed stretch, so what it gave back lies before every later `replaceable`, where nothing is replaced. Type
`"`, which becomes `“`; Undo; type "hello" and a space: `replaceable` is "hello " and the straight quote stays. After Undo of a corrected word, a space typed again after
it asks about that space alone, and changes nothing. A word deleted and typed anew is new text, and is asked about, but
gets no capital the person took out ("The capitals switch").

**A list comes first.** The marker typed at a block's start makes its list, as the polish spec (#684) built it, in the
same action as its space, before the shell looks at what ended. That empties the typed stretch and asks nothing, so "- "
never becomes a dash.

**What the macOS host does with a request**:

| Replacement | Made by | Only while |
|---|---|---|
| Text replacement, quotes, dashes | `checkString:` over the block, with the types whose switches are on | each one's switch is on |
| A corrected word | `correctionForWordRange:` | `corrected_words` allow the word |
| "i" to "I", in "i'm" too | `checkString:` with `NSTextCheckingTypeCorrection`, of whose results the host takes only this one, and not for one letter in brackets | `with_capitals` is true |
| A capital at a sentence's start | the host, by the rule below | `with_capitals` is true |
| A full stop for two spaces | the host: a letter, a digit, a closing quote or a closing bracket, then two spaces. A quote closes when its opening partner is still open before it, as in « so » and “But I—”. Any other closes unless a space, an opening bracket, a dash or nothing comes before it and the quotes beside it, whatever its shape, since „so“ and »so« close with marks that open elsewhere. | its switch is on |

- The checker does not follow these switches itself, but for the capital in what it corrects, and gives no capital for a
  word spelled right and no full stop. So the host picks the types and makes the capital at a sentence's start and the
  full stop itself, by pure functions in `host-shared` that Linux tests.
- **The capital.** The host looks at each whole run between spaces, as the other replacements leave it, and leaves it
  alone unless it is lowercase letters, with apostrophes and hyphens between them, and with opening marks before them
  and closing marks after them. So `https://a.com`, `joe@a.com`, `a.com`, `foo_bar`, "iPhone" and "i.e." stay as typed.
  So does a run of one letter between an opening and a closing bracket of any of the three kinds, as `[x]`, `(a)` and
  `{a}`, since `[x] ` at a block's start makes a checked checkbox and "(a)" counts items. The checker's "I" for such a
  run is dropped too, so "(i)" stays, by a function in `host-shared` that every host that replaces uses.
  - Opening marks are `(`, `[`, `{` and quotes. Closing marks are `.`, `,`, `:`, `;`, `!`, `?`, `)`, `]`, `}`, `…` and
    quotes.
  - Such a run gets a capital when it starts the block, or follows a run that ends a sentence: one that ends in `.`, `!`
    or `?`, once closing quotes and brackets after it are taken off, as in `.”` or `.)`. A run with another full stop
    inside, as "e.g.", or of one letter and a full stop ends none.
  - "i" is left to the checker, which finds the language itself, since "i" is a word of other languages.
    #714 tried it on the Mac: with the switch for capitals on, the checker gives "I" for "i", "i'm", "i'll", "i've" and
    "i'd", with either apostrophe, and nothing for "im" and "i.e.", nor for the "i" of a sentence it knows to be Italian
    or Norwegian. It gives these only when it is asked for misspelled words as well. An "i" alone in its block, before
    there is text to tell the language by, becomes "I" in any language. The host takes the letter alone, since the
    checker also turns the apostrophe to the kind its own switch asks for. Where the checker gives no capital, or a
    wrong one, the host does nothing about it, which is a row in `docs/not-yet.md`.
  - The checker gives "I" only while the platform's own switch for capitals is on. With that one off and
    `with_capitals` true, the macOS host makes it itself, by `host-shared`'s `capitals_for_each_i`, where the checker
    takes the text for English or cannot tell its language.
  - After "etc." or "vs." the capital is wrong, and one Undo takes it back.
- Where two fall on the same word, a text replacement wins over a corrected word. The capital goes over a corrected word
  and never over a text replacement, which the person wrote as they want it: "eml" for `joe@a.com` stays so at a block's
  start.
- **A corrected word is one the checker finds misspelled** in the block as it is. With too little text to tell the
  language it is lenient, as it is with the underline: "teh " alone in a block stays, and in "We saw teh " it becomes
  "the". `correctionForWordRange:` is given the language the checker found for the word.
- What the checker would put in with a line break is dropped, since a block holds none.
- The host never sends `recordResponse:` or any other call that teaches the checker, except for Learn Spelling.

## The two switches

| Setting | On the menu | Values | Default | Reach |
|---|---|---|---|---|
| `check_spelling` | Check Spelling While Typing | 0, 1 | 1 | this device |
| `correct_spelling` | Correct Spelling Automatically | 0, 1 | the host's `replaces_misspelled_words` | this device |

#715 built this section.

- They are settings of `docs/design/settings.md`, held by the library's device values and with no row in the settings
  pane. A default that comes from the host is what `text_size` has, so a switch a person never chose goes on following
  System Settings, and one they chose follows it no more.
- **`check_spelling`** at 0 forgets every kept word and every unanswered request to find words at once, and asks
  nothing. At 1 the blocks near the viewport are due.
- **A notebook holds no value of either**, as of `appearance_mode`: they say how this device behaves, not how a notebook
  looks.
- **`correct_spelling`** is what the app sends as `corrected_words` in `ReplaceTyped`, and governs corrected words
  alone. When it turns off, the unanswered `ReplaceTyped` requests are forgotten and sent again in the same order with
  `CorrectedWords::NoWord`, so a text replacement, a quote, a dash, a capital or a full stop they asked for still
  comes.
- The menu bar's Edit menu ends with a submenu Spelling that holds both, each checked while it is on. The contract has
  `MenuBarEntry::Submenu(MenuBarMenu)` and `MenuBarItem::checked: bool`. The app sends the submenu only to a host with
  `FindsAndReplaces`. Each item names an action of the action table, `"check spelling"` or `"correct spelling"`, with no
  key, and acts wherever the keyboard's focus is. The action stores the other of on and off as the library's value, so
  a person who chooses twice has chosen what they see, and follows System Settings no more.
- The info sidebar's Spell Check button (#958) runs `"check spelling"` too, on every host with a checker, the iPhone
  among them. No platform tells an app whether to check, so checking is on until the button or the menu is used.

## The capitals switch

Built by #959 (spec #939). The info sidebar's Auto-Caps button (`docs/design/sidebars.md`, "The info sidebar controls")
turns capitals at the start of a sentence on and off. It shows on every host with a checker, so not on Linux. No menu
item and no key names its action, `"capitalize sentences"`.

| Setting | On the button | Values | Default | Reach |
|---|---|---|---|---|
| `capitalize_sentences` | "Auto-caps on", "Auto-caps off" | 0, 1 | the host's `capitalizes_sentences` | this device |

It is a setting of the kind the two above are: until it is pressed it follows the platform, and once pressed it holds
whatever the platform says. No notebook holds a value of it.

| | Untouched | Off | On |
|---|---|---|---|
| Mac | `with_capitals` follows System Settings | `with_capitals` is false | `with_capitals` is true |
| iPhone | the keyboard is asked for capitals, iOS's own switch decides, and the app adds none | the keyboard is asked for none | the keyboard is asked for them, and the app puts in the one it did not give |

- **On the iPhone** the keyboard is asked through `InputContentType::capitalize`, `Sentences` or `None`. When a press
  changes it while text input is started, the app sends `Start` again with the new content type.
- **The app's capital there** is a platform replacement like the Mac's: at a word's end the app sends `ReplaceTyped`
  `with_capitals`, only while the person has chosen on, and the host answers by `host-shared`'s
  `capital_at_sentence_start`. So it is an undo step of its own, and it goes over a word the keyboard has just
  corrected too. The host that finds words has no language to go by, so an "i" gets a capital from it only where a
  sentence starts, and there in any language.
- **iOS's own switch**, Auto-Capitalization, is what the button shows until it is pressed (#1036). UIKit tells an app
  nothing of it, and the app's own defaults never hold it, but the keyboard's, the suite
  `com.apple.keyboard.preferences`, hold `KeyboardAutocapitalization` as `false` once it is off. The iOS host reads them
  at launch and each time the app comes back to the screen. With the switch on or never touched there is no such key, so
  nothing read there means on. The scenario s39 showed it in the simulator on 27 December 2026 (iOS 26.5). A real iPhone
  may refuse the read, which gives nothing too, so the button then shows on until it is pressed.
- **A letter put back in lower case stays.** `CapitalsTakenOut` of `notebook-editor` remembers where a word's first
  letter was a capital that the person took out: by Backspace, by typing over it, or by an Undo that gave the word back
  in lower case. A word that ends there, starting with the same letter in lower case, is asked about with
  `with_capitals` false, through a corrected word and further writing in it too. No other letter of a word counts. The
  text before the letter has to read as it did, so another sentence typed over the place gets its capital. A capital
  taken out of that text, or given back to it by an Undo, counts as no difference. That is judged each time the request
  is made, so a word typed before the answer about an earlier one came is judged again once the earlier one is
  corrected.
  - A place is forgotten when an Undo gives the capital back, when another capital is taken out in the same place, or
    when one is taken out after text that reads otherwise before the place. All are forgotten when the caret moves by
    anything but typing, a platform replacement and an Undo, or when anything but those three changes the text. A
    request already made keeps what was remembered when its word was typed.
  - It goes by the letter and not by the word, nor by who put the capital in. So "Thier" deleted and typed as "their"
    stays "their", since the person has just seen the capital and typed the letter without it.
- **Turning it either way** forgets the unanswered `ReplaceTyped` requests and sends them again by the switches as they
  are now, as turning `correct_spelling` off does. So a capital asked for before does not come after the button says off,
  one comes for a word typed just before it says on, and the rest of what was asked for comes either way. On the iPhone,
  where nothing is asked until the person chooses on, turning it off forgets the requests.

## The iPhone

- **Underlines**: the app's, by `FindMisspelledWords`, as on the Mac.
- **Suggestions**: the app's spelling bar, with `FindsAndSuggests`. A finger's tap on a misspelled word selects it by
  `SelectMisspelledWord`, raises the keyboard and opens the bar ("The spelling bar" below): up to five suggestions, best
  first, or "No Suggestions", which cannot be pressed, and then Ignore, which does what Ignore Spelling does. There is
  no Learn Spelling, as iOS's menu has none. A suggestion chosen is an undo step of its own, by the same action as on
  the Mac.
  - **A tap** is a finger up within 10 pixels of where it went down on the word, however long it rested, unless the
    platform took it first, of which `Cancel` tells: for the loupe, which begins after half a second, or for a pan. So
    every press that the refused tap of iOS's would have answered is answered by the app. Where the finger went down
    decides which word it taps and whose tap it is, for the app and the host alike, so one that drifts off the word
    before it lifts still taps it.
  - **Also the word the caret is in**, which has no underline.
  - **The keyboard corrects first.** It holds the correction of a word typed with no space after it, and makes it over
    what is selected when it is told that the selection changes. So the iOS host tells it so before the lift of a finger
    that went down on such a word goes to the app, while the caret is still where the word was typed. The correction may
    move the tapped word along its line, so the app carries the word over the change. Where the word tapped is the one
    corrected, it is misspelled no more and no bar opens.
  - **Not at the caret**: a tap close beside the caret in such a word is a tap on the caret, which shows the toolbar
    (`docs/design/toolbar.md`, "A tap on the caret"), a row in `docs/not-yet.md`.
  - **Not a word selected already**, whose tap is the platform's, nor one in a block with an open composition.
  - **The bar waits for the keyboard.** Where the keyboard was down, the bar opens 100 ms after its last move, or 400
    ms after the tap where it never moves, as with a hardware keyboard. A keyboard that starts to rise later puts the
    open bar away until it stands still, and one that is still waited for goes on waiting. Once its
    suggestions have come, a remote change carries a bar that waits for the keyboard over it, as it does an open one.
    Before that, a change to the block's text drops the bar. The notebook scrolls to keep the word in sight meanwhile,
    and that scroll drops no answer.
- **The spelling bar** is `notebook_toolbar::SpellingBar`, one row of choices side by side with a divider between each
  two and Ignore last:
  - **It looks as the toolbar does** and comes and goes as it does with a finger: height, fill, corners, shadow, type,
    growing in and shrinking away are the toolbar's own (`docs/design/toolbar.md`). It is as wide as its choices, up to
    the toolbar's room, and lies centred on the word as far as that room allows.
  - **Its place** is the toolbar's with a finger ("Where it floats" there), worked out by the same function in each
    frame: above the word, or below it where there is no room above, never over the word and never under the keyboard.
  - **A row wider than the room scrolls sideways** inside the bar, and a press on it takes the choice nearest the finger,
    both as in the toolbar.
  - **It closes** at a choice, at a press of any button beside it, at Escape and at Tab, whenever the word goes or is no
    longer selected, and whenever the bar has no place, as where the word is scrolled off the screen; it does not come
    back with the word. Where that press is a tap on the word, which stays selected, iOS then asks for the toolbar, as
    at any tap on a selection.
  - **A hardware keyboard's keys go to it**, as they go to a menu, and change nothing in the note. The arrows, Home and
    End move among the choices, the one the keys are on filled as a control shown on is, and Return and Space choose it.
    Letters and digits do nothing. A key it has no use for, such as Backspace, goes on to the text. On the iPhone itself
    UIKit gives letters, Return and Space to the text (`docs/not-yet.md`).
  - **Every button of a mouse** does what its primary one does: beside the bar its press closes it, and on a choice it
    chooses when it is let go on the choice it was pressed on. A button pressed while the bar is open is let go as the
    primary one too, also where the bar has closed meanwhile. A mouse holds one press at a time: a second button that
    goes down or up during the primary button's press leaves that press going.
  - **For VoiceOver** it is described as a menu labelled with the word, each choice an item of it, "No Suggestions" as
    one that is disabled. No host gives the platform's screen reader the kit's descriptions yet (`docs/not-yet.md`).
  - **To the host** all of the bar is `HitKind::Toolbar`.
  - **What it offers** comes from the description the kit's menu and the Mac's are made from too, `spelling_menu_items`
    in `notebook-toolbar`, so the hosts differ in how the choices look and not in which there are.
- **iOS's menu is kept away** by the hit kind `TextTakingTaps` (`docs/design/host-contract.md`), which the app answers
  over such a word. There the iOS host refuses `UITextInteraction`'s single tap, by the recognizer's public name
  `UITextInteractionNameSingleTap`, in `gestureRecognizerShouldBegin:`. The loupe still begins there. The traits of the
  text view stay as they are, so the keyboard goes on correcting. While the host tells UIKit that the app changed the
  selection, it takes no selection from it, since the keyboard may collapse the app's new one then
  (`docs/research/spelling.md`, "Keeping iOS's menu away"). Where a later iOS names the recognizer otherwise, its menu
  comes beside the app's bar, and s41 fails, since it looks for the row iOS's menu shows for a word with no suggestion.
- **iOS's own menu still comes** for a word the app does not take the tap of: part of an address, a word right in one of
  the person's languages, an ignored word, and every word while checking is off. It has no Ignore.
- **How a choice in iOS's menu arrives.** It comes as the action `replace:`, with a private `UITextReplacement` that
  holds the range and the text. `UITextView` answers it and `UITextInput` does not name it, so a view of our own that
  lacks it closes the menu and changes nothing. The host answers it, but reads only a sender whose class is named
  `UITextReplacement` and which answers `range`, `originalText` and `replacementText`. It does nothing for any other,
  nor where the text in `range` is no longer `originalText`, the word the menu opened for. It tells UIKit before and
  after that the text changes, since the view makes the change and not the keyboard. One in the bar over the keyboard
  comes as `replaceRange:withText:`.
- **A choice as an undo step.** `replace_range` does not make it one: it takes a replacement of exactly the selection
  for typing over it, and what is typed next joins it. So #716 added a call to `TextInputDocument`,
  `replace_range_as_own_step(range, text)`. The iOS host makes it for `replace:` and `replaceRange:withText:`, and goes
  on calling `replace_range` for `insertText:`. A choice and a word the keyboard corrected are then each a step of their
  own and keep the word's formats, as on the Mac.
  - The shell answers it with `MakeReplacements`, `AfterNewText` and `known_to_text_input`. It does what `replace_range`
    does instead for an empty range, a range across blocks, empty text, text with a line break, and while a composition
    is open.
  - A format turned on or off for what is typed next stays when the caret was after the word replaced, as it is when
    the keyboard corrects one, though the new word keeps the old one's formats.
  - Its default calls `replace_range`, which is right for a document with no undo steps, such as a text field's. The
    documents that pass calls on, `LeafDocument` and the two of `notebook-app`, pass this one on too.
- **The underline and the menu can disagree.** The underline follows `UITextChecker` and the two rules for languages and
  addresses under "What each host does". iOS's menu is iOS's own judgement, so a
  word with no underline may offer something. Tried in the simulator (`docs/research/spelling.md`):

  | Word | Underline | What iOS's menu offers, which the app's stands in for where there is an underline |
  |---|---|---|
  | "recieve" in a sentence | Yes | "receive" and "relieve" |
  | "xqzvk" | Yes | "No Replacements Found", which cannot be chosen |
  | "exampel" in `https://exampel.com/recieve` | No | "example" |
  | "gelesen", for a person who prefers English and German | No | "No Replacements Found", with the word selected |
- **Never twice.** iOS draws no red underline in this view, and its blue line lies under a word it has corrected,
  which the checker knows. If a later iOS draws red ones, the scenario s29 fails, since it counts the rows of dots and
  the uneven ones, and the host then reports `None`.
- **The Check Spelling switch cannot be read**, so the underlines come whatever it says, until the info sidebar's Spell
  Check button turns them off. It is a row in `docs/not-yet.md`.
- **The words the keyboard corrects** come through the new call too, with no request of the app's. The change rule
  under "Where misspelled words are kept" takes the underline off a word the keyboard replaces.

## What each host does

| | macOS | iOS | Linux desktop | Test host |
|---|---|---|---|---|
| `spell_checker` | `FindsAndReplaces` | `FindsAndSuggests` | `None` | what the script's host line says |
| Checker | `NSSpellChecker`'s shared one, with one document tag for the app's life | one `UITextChecker` | none | a fixed list, below |
| Finding | `requestCheckingOfString:` for spelling alone | `rangeOfMisspelledWordInString:`, word by word | | the list |
| Suggesting | `guessesForWordRange:`, given the language the checker finds for the word in its own text: with none named, macOS uses the language of the text it checked last | `guessesForWordRange:` in each of the person's languages: the best of each, then the second of each, each spelling once | | the list |
| Language | found out by the checker from the text | below | | English |
| `replaces_misspelled_words` | `automaticSpellingCorrectionEnabled`, sent again on its notification | `false`, and nothing reads it | `false` | what the script says |
| `capitalizes_sentences` | `automaticCapitalizationEnabled`, sent again on its notification | from the keyboard's own defaults, at launch and on each return to the screen; `true` where nothing can be read | `false` | what the script says; under `host ios`, `true` until it does |

- **No checker's work is on the main thread.** A corrected word took up to 13.5 ms there and suggestions up to 45, and a
  frame has 16. Each Apple host asks its checker from one thread of its own, one text at a time, and
  hands each answer to the main thread, where it becomes a `ServiceReply`. The Mac's checker gave the same answers off
  the main thread in 1,000 tries, though Apple's documentation does not promise it
  (`docs/open-questions/0024-apples-spell-checkers-off-the-main-thread.md`).
  `requestCheckingOfString:` is called in the order asked, after any word learned before it, and answers on a
  thread of its own, in no promised order. None is needed: the app matches the answers to requests to find words by
  `RequestId` and text, and those to `ReplaceTyped` by `RequestId` alone.
- **The checker starts at the first request**, never on the launch path (`docs/architecture.md`).
- **iOS and languages.** `UITextChecker` has to be told a language. The host marks a word only if every one of the
  person's preferred languages that the checker has finds it misspelled, so a person who writes in two languages sees
  neither marked in full. Each language is one more pass, of 2 ms for 1,000 words.
  - A language the checker has for another region alone is checked as that region writes it, and one it has for none is
    left out.
  - The checker names languages in which it marks nothing, such as Hebrew and Arabic. Such a language would find every
    word right and take every underline away, so the host asks each language once about "xqzvk" and leaves out those
    that find it right. A person who prefers only such languages sees no underlines, a row in `docs/not-yet.md`.
- **iOS and addresses.** `UITextChecker` marks parts of links and mail addresses, and the Mac's does not. The iOS host
  drops what lies in a link that `NSDataDetector` finds: web addresses with and without `https://` and mail addresses.
  It also takes a full stop with no space after it for an address where the next word is the name of a domain, so
  "recieve.it" gets no underline, a row in `docs/not-yet.md`.
- **Nothing leaves the device.** Both checkers are the system's own, and the app sends a word to no service.
- **The test host's checker** knows a short list and nothing else: "recieve" (receive, relieve), "teh" (the, ten),
  "anothr" (another), "somethign" (something), "dosen't" (doesn't, with either apostrophe) and "xqzvk" (no suggestion).
  It finds each also with a capital first letter, and its answer then has one too, as "Something" for "Somethign". An
  answer for "dosen't" keeps the apostrophe that is in the text. It corrects each to its first suggestion, holds "omw"
  as a text replacement for "on my way" and "hl" for "hello", gives "I" for "i", and makes the same punctuation,
  capitals and full stops as the Mac through the functions of `host-shared`. It keeps the words learned for
  a script to read, and asks no dictionary of the system's.

## Speed

- A key adds no request before the pause but `ReplaceTyped` at a word's end, which copies one block's text. A platform
  replacement sends again only what was typed on before its answer came, which is seldom more than one request. The kept
  words of the edited block alone are carried over.
- A frame that scrolls asks about the blocks that came near, at most 16 at once. Nothing is laid out again.
- The budgets are the ones there are. #712 and #714 run the typing and scrolling instruction counts and speed tasks
  with the test host's checker on.

## Testing

Scripts on the test host, in the format of `docs/design/scripts.md`, which #712 to #715 extend:

| Step or line | What it does |
|---|---|
| `host ... with a spell checker`, `host ... that finds misspelled words` | The ability, over any host line |
| `spell checker answers`, `spell checker refuses`, `spell checker holds answers` | Answers the oldest request, or answers it as failed, or keeps all until told |
| `expect spelling asked about "<text>" ...` | The texts of the requests since the last look, in order |
| `expect misspelled words underlined "<word>" at <x>,<y> width <w>, ...` | The rows of dots the frame drew, as literals |
| `expect spelling learned "<word>"` | What the test host's checker was taught |
| `platform replacement <kind> on`, `off` | The host's switch for one kind: `corrected words`, `text replacements`, `quotes`, `dashes`, `capitals`, `full stops`. While every one is off, a request about text just typed that asks for no capitals is answered at once, also when answers are held. |
| `expect hit kind at <x> <y> text-taking-taps` | Whether a tap there is the app's and not iOS's |
| `platform suggests "<text>" for the selection` | A choice in iOS's menu: `replace_range_as_own_step` over the selected word |
| `keyboard corrects <start> to <end> with "<text>"` | A word iOS's keyboard corrects: the same call over that range |
| `expect keyboard asked to capitalize sentences`, `nothing` | What the content type sent last asks of the platform's keyboard |

- The carrying over of kept words is tested through scripts that type, undo and sync before, in and after a word.
- #712's scripts edit inside an underlined word, undo it, and see the underline come back after the pause.
- #714's scripts type a space after an old and after a pasted misspelled word, undo a smart quote and type on, type a
  word after an old straight quote, type one space after an old space, start a composition while one is held, type two
  misspelled words, `dosen't ` and two spaces while answers are held, type before the stretch while an answer is held,
  type two spaces after a text replacement at a block's start, make a checked checkbox with `[x] ` while capitals are
  on, and start blocks with an address and with "iPhone".
- #714's scripts also go through these, each with the text it ends as:
  - every row of the table under "Taking an answer", with answers held until the last key, the two Backspace cases
    among them: "teh " and four Backspaces before an old "teh x", and "teh", Return and Backspace before "def";
  - "some ", Backspace, "thign " at a block's start, which ends as "Something ";
  - "omw ", after a "teh " that stays, with their answers held while the switch for corrected words turns off, which
    still ends as "on my way ";
  - "(a) " and "(i) " at a block's start with capitals on, which stay;
  - "teh " whose answer the checker fails to give, which stays, and "recieve " after it, which ends as "receive ";
  - "teh" with its space typed once another device added a block elsewhere, which ends as "the ", and "recieve " with its
    answer held while another device removes a block elsewhere, which ends as "receive ";
  - "teh " with its answer held while another device removes the block after or before it, which stays;
  - "teh " with its answer held while the note and its date are selected, or between two presses of Down, which ends as
    "the " with the date still selected and the caret in the column it started from.
- #713's scripts release the right button and move the mouse after the right-click: no toolbar shows before the menu
  opens, while it is open or after it has closed with the word still selected.
- #1087's scripts look at the spelling bar beside the toolbar's size, fill and type and see it grow in and shrink away
  (`the-spelling-bar-looks-and-moves-as-the-toolbar`), scroll a row wider than the screen
  (`the-spelling-bar-scrolls-sideways`), and tap words at the top of the screen and just above the keyboard
  (`the-spelling-bar-keeps-clear-of-its-word`). They press the keys of a hardware keyboard
  (`the-spelling-bar-takes-the-keys-of-a-hardware-keyboard`) and a mouse's secondary and middle buttons
  (`the-spelling-bar-takes-any-button-of-a-mouse-as-the-primary-one`), slide a finger off a choice
  (`a-finger-that-leaves-a-choice-of-the-spelling-bar-chooses-nothing`), scroll the word away
  (`the-spelling-bar-closes-when-its-word-leaves-the-screen`) and turn the platform dark
  (`the-spelling-bar-changes-with-the-appearance`).
- #716's scripts tap an underlined word on iOS's host, choose each suggestion and undo it, and have the keyboard
  correct a word, which leaves no underline and is undone in one step.
- #961's scripts tap a misspelled word on iOS's host, choose a suggestion and Ignore
  (`a-tap-on-a-misspelled-word-on-the-iphone-offers-to-ignore-it`), move off it or have the platform take the finger
  (`a-finger-on-a-misspelled-word-that-taps-nothing`), and tap one with the keyboard down
  (`a-tap-on-a-misspelled-word-raises-the-keyboard-before-its-menu`). One has the keyboard correct a word as the finger
  lifts (`a-tap-on-a-misspelled-word-comes-after-the-keyboard-s-correction`). s41 in `tools/ios-scenarios/` sees in the
  simulator that iOS's menu stays away, that an ignored word loses its underline and that the keyboard still corrects.
- s29 in `tools/ios-scenarios/` taps an underlined word, chooses in the menu, types a space and has the keyboard
  correct a word, and undoes each by itself. It counts the underlines in its pictures, with one and with two preferred
  languages.
- #715's scripts choose each switch both ways, turn both off while answers are held, change the platform's switch before
  and after a choice, launch again, and sync with a second device.
- #959's scripts press the Auto-Caps button both ways against the Mac's switch
  (`info-sidebar-auto-caps-button-holds-against-the-mac-s-switch`), read what the iPhone's keyboard is asked for and undo
  the app's own capital (`auto-caps-on-the-iphone-is-the-keyboard-s-until-chosen`), put letters back in lower case
  (`a-letter-put-back-in-lower-case-stays`, `a-letter-put-back-in-lower-case-stays-through-a-corrected-word`,
  `a-capital-undone-stays-in-lower-case-when-its-word-is-typed-again`,
  `a-letter-put-back-in-lower-case-stays-through-an-undo`, `a-letter-put-back-in-lower-case-stays-over-a-longer-deletion`,
  `a-letter-put-back-in-lower-case-stays-through-a-composition`,
  `a-letter-put-back-in-lower-case-stays-through-a-late-answer`, `a-turkish-capital-put-back-in-lower-case-stays`,
  `a-capital-given-back-by-an-undo-comes-again`,
  `a-capital-undone-stays-out-once-an-undo-gives-another-back`,
  `a-capital-undone-stays-out-once-an-undo-gives-a-turkish-one-back`,
  `two-capitals-undone-one-after-the-other-both-stay-out`, `two-capitals-given-back-by-one-undo-both-come-again`,
  `a-capital-corrected-inside-a-word-leaves-its-sentence-s-capital`,
  `a-capital-taken-out-leaves-another-sentence-its-capital`), switch the platform's capitals
  (`capitals-come-only-while-their-switch-is-on`), turn capitals off and on while answers are held
  (`capitals-asked-for-before-they-turn-off-do-not-come`, `capitals-turned-on-come-in-what-was-already-asked`,
  `capitals-turned-off-and-on-again-come-in-what-was-already-asked`) and sync with a second device
  (`auto-caps-stays-on-its-device`). s39 in `tools/ios-scenarios/` types with iOS's switch on and off, under each state
  of the button.
- `host-shared`'s capital and full stop are tested in its own test program against literal texts.
- **On the Mac and in the simulator** the checks run on stand-in libraries. No test learns a word or changes a setting
  there. Learn Spelling is sent only on the test host.

## The stories, and what shows each

Read against what was built by #717, on 25 December 2026. A script is one of
`crates/notebook-test-support/scripts/`. "In the program's window" is `docs/research/spelling/program-in-its-window.sh`,
which looks at the real program on the Mac with the system's checker (`docs/research/spelling.md`), and s2 and s29 are
scenarios of `tools/ios-scenarios/`, in the simulator.

| Story of #685 | Shown by |
|---|---|
| 1. A red dotted line under a word the Mac does not know | `misspelled-words-are-underlined-on-macos`, `misspelled-words-are-underlined-in-the-dark`; in the program's window |
| 2. The word being typed left alone | `misspelled-word-being-typed-is-not-underlined`, `misspelled-words-are-underlined-on-macos` |
| 3. Suggestions, Learn Spelling and Ignore Spelling on a right-click | `right-click-on-a-misspelled-word-offers-suggestions`, `learn-spelling-takes-the-underline-from-every-place`, `an-ignored-word-stays-ignored-after-a-relaunch`, `keys-choose-in-the-menu-of-a-misspelled-word-on-macos`; in the program's window, but for learning and ignoring |
| 4. The toolbar on a right-click anywhere else | Replaced by the context menu (#1094): `right-click-beside-a-misspelled-word-offers-no-spellings`, `right-click-opens-the-context-menu` |
| 5. Corrected words, text replacements, quotes and dashes, as System Settings say | `a-corrected-word-keeps-its-formats`, `typed-text-is-replaced-on-macos`, `typed-text-is-replaced-only-by-the-kinds-switched-on`; in the program's window, but for text replacements, which are the person's own; `host-macos`'s `macos_spell_checker` tests |
| 6. One Undo gives back what was typed | `a-corrected-word-undone-is-left-as-typed`, `a-smart-quote-undone-stays-straight`; in the program's window |
| 7. Checking and correcting switched in the Edit menu | `spelling-is-checked-and-corrected-by-the-switches-in-the-edit-menu`, `a-spelling-switch-follows-the-platforms-until-chosen`; in the program's window |
| 8. Underlines on the iPhone, and suggestions on a tap | `a-tap-on-a-misspelled-word-on-the-iphone-offers-to-ignore-it`, `the-spelling-bar-looks-and-moves-as-the-toolbar`; s29 and s41 |
| 9. The iPhone's keyboard goes on correcting | `a-word-the-iphone-keyboard-corrects-loses-its-underline`, `undo-a-corrected-word-on-ios`; s2 and s29 |
| 10. Typing and scrolling as quick as before | The instruction counts `typing-a-key-with-a-spell-checker`, `ending-a-corrected-word` and `scrolling-the-notebook-view-with-a-spell-checker`; `spelling-requests-wait-for-room`; on the Mac, `docs/speed-measurements.md`, "At the end of the spelling spec" |
| 11. Words checked on the device and sent nowhere, but for the words ignored, which sync since #960 | `misspelled-and-learned-words-stay-on-their-device-and-ignored-words-sync`, `spelling-switches-stay-on-their-device`. That the system's own checkers send nothing is Apple's word and was not tried. |

## What `docs/not-yet.md` gains

Each row comes with the ticket that leaves the thing out:

| Missing | Ticket |
|---|---|
| Following iOS's Check Spelling switch, which an app cannot read | #716 |
| Ignore on a word whose tap iOS's menu takes, such as one in an address | #961 |
| A tap on another misspelled word while the spelling bar is open, which only closes it | #961 |
| Underlines on the iPhone for a person all of whose languages iOS's checker marks nothing in, such as Hebrew | #716 |
| An underline on the iPhone for a misspelled word that a full stop joins to the next, such as "recieve.it" | #716 |
| Taking a choice in iOS's menu in a way the App Store accepts | #716 |
| The right capital for "i", "i'm" and the like where the checker gives none, or gives one that is wrong, as "I" for the Italian "i" | #714 |
| A platform replacement for a word whose answer had not come when something in its block was deleted, or typed elsewhere in it | #714 |
| Keeping a text replacement made of marks alone, such as "--", from being made a dash after a second space | #714 |
| A checker on Linux | #717 |
| Checking the search field, dialogs and the settings pane's field | #717 |
| A menu taking letters and digits, Space and Return, of a hardware keyboard on the iPhone | #717 |

## Options weighed

- **iOS's underlines, by a trait of the text view.** Tried with five pairs of the two traits that govern it: none came.
- **A hidden `UITextView` with the same text, its underlines read back.** It would find the switch out as well, but it
  lays every block out a second time and depends on a view nobody sees. `UITextChecker` answers directly.
- **iOS's menu on the iPhone, with an Ignore button of ours beside it.** #716 left the suggestions to iOS's menu, since
  no way to refuse it alone had been found. #961 found one, so one menu holds both.
- **The kit's menu on the iPhone, below the word.** #961 built it, since iOS opens a menu over what it opens from, so
  its own hid the word (seen in the simulator, 28 December 2026). #1087 put the bar in its place, which is what a
  person sees above a selection anywhere else in a note.
- **Turning off the traits for spelling and correcting to keep iOS's menu away.** The keyboard would correct nothing.
- **Misspelled words in the interface model.** Only actions change it (ADR 0014), and an answer is not something a
  person asked for.
- **A count of changes on each block to match answers by.** Comparing a block's text costs less than the request did,
  and needs nothing kept in step.
- **One request for all the blocks in the viewport.** An edit to any would drop the answer about all.
- **Following `NSAllowContinuousSpellChecking`.** It changed nothing on macOS 26 and no Apple document names it.
