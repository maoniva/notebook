# Notebook

The language of Notebook: an app for writing notes that read as one continuous scroll, built as one Rust codebase
behind a thin host per platform.

Each entry gives a term in bold, what it means, and under _Avoid_ the words it replaces. Under _Not in code_ are
the avoided words that are wrong in any identifier of this codebase, in any case form (`SearchMatch`,
`search_match`, `SEARCH_MATCH`) and with an `s` or `es` on a word. `cargo xtask check glossary-names` fails on an
identifier that holds them as whole words (rule 22 of `docs/architecture.md`). An avoided word that is right in
another sense, such as "offset" on its own, a library's or a platform's name, is left out of it; the check fails
a function named `offset` or `offsets` that gives a `TextOffset`.

## Language

### What you write

**Library**:
Everything a person keeps in Notebook: all their notebooks and the notes in them, its settings and its ignored words.
Each device holds a copy, and sync keeps the copies the same.
_Avoid_: Database, store, vault (the interface kit's store, a model beside one screen, is another thing: `docs/architecture.md`)
_Not in code_: vault

**Notebook**:
A named collection of notes that reads as one continuous scroll.
_Avoid_: Journal, book; "Notebook" for the app itself, which is "the app"

**Note**:
One piece of writing in a notebook: a flat sequence of blocks in order, always holding at least one. A note has no
title.
_Avoid_: Entry, document, page

**Block**:
One paragraph-sized piece of a note: text with a kind, an indent and formats. It is the smallest thing that is
saved, laid out, undone and synced on its own.
_Avoid_: Paragraph, line, item, node

**Kind**:
What sort of block a block is: body, large heading, small heading, bullet, dash, numbered or checkbox.
_Avoid_: Type; paragraph for body; title for heading; task, checklist item or to-do for checkbox
_Not in code_: checklist item

**List item**:
A block whose kind is bullet, dash, numbered or checkbox. One whose kind is checkbox is a checkbox list item.

**List**:
List items in one note that follow one another, with their child blocks between them. A numbered item's number
comes from its place in the list.
_Avoid_: Checklist
_Not in code_: checklist

**List marker**:
What is drawn before a list item's text: a bullet, a dash, a number or a checkbox. Typed as text at the start of a
body block, with a space after it, it starts a list.
_Avoid_: Bullet for all four

**Checked**:
Whether a checkbox list item has been ticked. It is checked or unchecked, and only a checkbox list item can be.
_Avoid_: Done, completed

**Indent**:
How deeply a block is nested: a whole number from 0 to 8, on a block of any kind. Indenting a list item, or dropping
one after a list drag, never puts it more than one deeper than the block before it, or above 0 when it is the first
block of its note. No edit changes the indent of a block it does not touch, other than the child blocks that move
with a list item.
_Avoid_: Level, depth

**Parent block**:
The nearest list item that a block sits under. A block sits under a list item when it comes later in the same note,
has a deeper indent, and every block between them is deeper than the item too. Only a list item can be a parent
block. It is read from the kinds and indents, never stored.
_Avoid_: Parent on its own

**Child block**:
A block whose parent block is the list item in question. It can be of any kind.
_Avoid_: Sub-block, sub-item; child on its own
_Not in code_: sub block, subblock, sub item, subitem

**Section break**:
A body block whose entire text is `***`, `...`, `•••` or `…`, drawn as a centred divider inside a note.
_Avoid_: Divider, rule, separator

**Format**:
Bold, italic, underline, strikethrough or highlight on a stretch of text. A stretch can carry several at once.
_Avoid_: Style, attribute, annotation

**Typing format**:
The formats the next typed character will take.

**Span**:
A stretch of a block's text that carries the same formats. A range, by contrast, is only a start and an end.
_Avoid_: Run, segment

**Text offset**:
A place between two characters of a block's text, counted from the block's start.
_Avoid_: Offset on its own, character offset, position, index
_Not in code_: character offset, char offset

**Order key**:
The value that fixes a block's place among the blocks of its note. A new key can always be made between two
neighbours without changing theirs.
_Avoid_: Position, index, rank

**Blank note**:
A note whose blocks hold nothing but whitespace. One that never held anything else is untouched: it is neither saved nor
synced, and goes when the person leaves it or the app closes. One the person emptied is kept until they delete it.
_Avoid_: Empty note
_Not in code_: empty note

**Created**:
When a person began a note.
_Avoid_: Started

**Modified**:
When a person last changed a note. On screen it reads "Edited".
_Avoid_: Updated; edited, except as the word shown on screen

**Written**:
The day a note was written, which can be long before it was created: the day a person set, else the day of its
written date annotation, else the day it was created. Every note has one.
_Avoid_: Written date for a date annotation in the note's text

**Note order**:
The order of a notebook's notes, earliest first, by written, created or modified as the person chooses. The
notebook view and the note list always show the same note order.
_Avoid_: Sort, sort field, sorting

### Editing

**Text position**:
A place in a notebook's text: a block, a text offset in it, and an affinity.
_Avoid_: Position on its own, notebook position, location, point, cursor
_Not in code_: notebook position

**Affinity**:
Which side of its text offset a text position keeps to, the character before or the one after. It matters only where
a line breaks inside a word, where one text offset is both the end of a line and the start of the next: a press past
the end of such a line, or the line end key, puts the caret there keeping to the character before, at the end of the
line. Every other text position keeps to the character after.
_Avoid_: Side, gravity, bias

**Selection**:
A stretch of a notebook between two selection ends, the selection anchor and the selection head. It can cross blocks
and notes but never notebooks, and a notebook has exactly one at a time. It holds the text between its ends, and each
note date that lies between them. An edit and the platform see its text alone, so a selection of a note date alone
holds no text and is not a caret.

**Selection end**:
One of a selection's two ends: a text position, or the start of a note's note date, which lies after every text
position of the note before and before every text position of its own note. A caret is always a text position.
_Avoid_: Endpoint, selection position

**Selection anchor**:
The selection end where a selection began.
_Avoid_: Anchor on its own

**Selection head**:
The selection end that moves. It can come before the selection anchor.
_Avoid_: Focus; head on its own

**Caret**:
A selection that begins and ends at the same text position; where typed text goes.
_Avoid_: Cursor, insertion point

**Caret goal**:
The horizontal place that moving the caret up or down tries to keep, set by the last move across a line or the last
click.
_Avoid_: Goal column, sticky x
_Not in code_: goal column, sticky x

**Floating caret**:
The caret that follows the finger while the person holds the on-screen keyboard's space bar and drags, drawn where
the finger has taken it, between characters, while the caret itself moves from character to character beneath it.
_Avoid_: Floating cursor, trackpad cursor
_Not in code_: trackpad cursor

**Edit**:
One change to a notebook's content, stated as data. The same edit on the same blocks always gives the same result.
_Avoid_: Command, operation, mutation

**Patch**:
The change an edit produces: blocks to put, blocks to remove, notes to remove or put back, and the selection
afterwards. Every patch has an inverse.
_Avoid_: Diff, delta, transaction

**Undo step**:
What one Undo reverses: one edit, or a burst of typing joined into one. Typed text joins the open undo step, and so does
deleting by a character or a word, until something ends it: a switch between typing and deleting, Return, the caret
moving by anything but the typing itself, a pause of half a second, or ten seconds of typing, where the step ends at the
start of the next word. A platform replacement, such as a corrected word, is an undo step of its own. So are starting a
list by typing its list marker, making a note and deleting one, but not the removal of an untouched blank note that was
left. An edit that changes nothing is no undo step, and a character typed and then deleted leaves none; of several
letters typed as steps of their own and then deleted, only the last leaves none. Undoing a step also restores the
selection from before it.
_Avoid_: History entry, undo group
_Not in code_: history entry, undo group

**Misspelled word**:
A word the platform's spell checker does not know, in the language it takes the text to be in, and that is neither
learned by the platform nor an ignored word. It is underlined and never stored: it is no part of a note's content.
_Avoid_: Typo, spelling error, misspelling
_Not in code_: typo, spelling error, misspelling

**Ignored word**:
A word the person told Notebook to ignore, as it is written. It is kept with the library and synced, so no device marks
it as a misspelled word. A word the platform was told to learn is in the platform's own dictionary and is not one.
_Avoid_: Allowed word, custom word, dictionary word

**Platform replacement**:
What the platform puts in place of text just typed: a corrected word, a text replacement the person set up, smart
quotes, a dash, a capital or a full stop for two spaces.
_Avoid_: Correction (a person's, of generated text), autocorrection, substitution

**Fragment**:
A piece of content lifted out of a notebook: a flat run of whole blocks with part-blocks at the ends, keeping kinds,
indents and formats but not the boundaries between notes. What cut, copy and paste carry.
_Avoid_: Clip, snippet

**Action**:
Something the app is asked to do, stated as data, such as bold, undo, new note, move the caret left, insert this
text or put the selection here. Applying an action changes the interface model, produces an edit, or both. Some
actions have a name, and keys, toolbar buttons, menus and scripts name those. Typed text and pointer gestures are
input; the interface turns input into actions.
_Avoid_: Command, shortcut

**Interface model**:
What the app holds about what the person is doing that is not content: the selection, whether it ended with the
text input and is not drawn, the typing format, composing text,
whether the toolbar shows, a list item being dragged, a drag of the selection by the platform, whether the keyboard is
floating the caret, whether the window has the keyboard's focus, whether the notebook view has it, which sidebars are
open and whether they lie beside the notebook view or on a phone's strip with it, whether the info sidebar's dates read
as relative or in full, whether typing or Escape hid the chrome, a scroll rested it and which sidebars show in full, the
current notebook, the note order, whether the note list shows the notebook's notes or Recently Deleted, whether search
mode is on, the search text, whether the settings pane is open, and the text in its field for a custom format of the
note date. It changes only when an action is applied.
_Avoid_: UI model, view model, session
_Not in code_: ui model, view model

**Time away**:
How long it is since the person left the app: on the iPhone since it left the screen, on the Mac since it was quit.
After five minutes the app opens at a new note, and before that where it was.
_Avoid_: Idle time, timeout, cold open (for this)

### On screen

**Notebook view**:
A notebook as laid out for display: its note views in order from top to bottom, with a note separator between each
two.
_Avoid_: Scroll (as a name for this), scroll view, canvas, document

**Note view**:
A note as laid out in a notebook view: its blocks, with a top margin above them and a bottom margin below. A note
shorter than the viewport gets margins large enough for it to be seen alone. At the widest note spacing, the default,
neither margin is less than the minimum the theme sets; a lower one takes both down towards one line.
_Avoid_: Note page, slot
_Not in code_: note page

**Top margin**:
The blank space in a note view above its first block.

**Bottom margin**:
The blank space in a note view below its last block.
_Avoid_: Gap, padding, spacing

**Note separator**:
The line drawn between two note views. It is not stored: it appears wherever one note ends and the next begins.
On screen its settings are labelled "Divider opacity" and "Divider width".
_Avoid_: Divider (in code), rule, notebook separator
_Not in code_: notebook separator

**Note spacing**:
How much of the room a note view's margins can take they do take, from none, where each margin is one line, to all
of it.
_Avoid_: Note gap, margin scale

**Note date**:
The written or the modified date of a note, drawn above its first block when a person asks for it. It is not part of
the note's text: it can be selected, alone or in a selection that runs over it, and copied, and no edit changes it.
_Avoid_: Note date header, date header, date line
_Not in code_: date header

**Viewport**:
The part of a notebook view that is on screen.
_Avoid_: Window, screen, visible area
_Not in code_: visible area

**Note height**:
The height of a note's blocks as laid out, and of its note date and the space below it when one shows, without its
margins.

**Estimated note height**:
A note height worked out from the note's block count and text bytes, and from its note date when one shows, used
until the note is laid out.
_Avoid_: Guess

**Notebook height**:
The height of a whole notebook view: every note view and note separator, any blank paper kept above the first
note, any room kept below the last note for an on-screen keyboard, a platform sheet, the last note info
header or the new note control, and any room past the end.
_Avoid_: Spine, height map
_Not in code_: spine, height map

**Room past the end**:
Blank paper a notebook view goes on by below its own end for a moment, so that the viewport stays where it is when the
on-screen keyboard goes. It is taken away as the text eases into place.

**Bare paper**:
A place in the app's window where nothing but paper is drawn: the paper beside the text and between notes, a sidebar's
own surface, and what a dialog dims around its panel. On the Mac the window is moved by a drag from it at the window's
top. A click there may still do something, as one beside the text places the caret.
_Avoid_: Background, empty space

**Viewport offset**:
How far the top edge of the viewport is from the top of the notebook view: how far a notebook is scrolled.
_Avoid_: Scroll offset, scroll position, viewport top
_Not in code_: scroll position

**Block top**:
How far the top of a block is from the top of the notebook view.
_Avoid_: Block offset, block position
_Not in code_: block offset, block position

**Viewport anchor**:
A block, and how far its top sits below the top of the viewport. When the layout changes, the viewport offset is set
so that the block keeps that distance. It is also what is saved so that a notebook reopens at the same place.
_Avoid_: Scroll anchor, pin; anchor on its own
_Not in code_: scroll anchor

**Note being read**:
The note whose row the note list marks: the one the person went to last, until they scroll the notebook view, and
otherwise the one at the reading line.
_Avoid_: Selected note, active note

**Reading line**:
The height in the notebook view that says which note a scrolled notebook is at: the first whose blocks end below it. It
is the top of the viewport. Where the last notes are too short for the last one to reach that, it goes down to the last
note's last line as the viewport nears the notebook's end.
_Avoid_: Scroll line, focus line

**Text size**:
The size of body text a person chooses; headings scale from it. It is part of the text layout environment. On screen
its setting is labelled "Font size".
_Avoid_: Zoom

**Text layout environment**:
Everything outside a notebook's content that changes where lines break and how tall blocks are: the width given to
text, the text size, the fonts, the weight, the line height, the space below body blocks and between list items,
the first line indent, whether a note date shows, its size and the space below it, and the narrow room beside the
text: what can be seen between the text and the screen's side, where that is narrower than the default side margin. The
same content in the same text layout environment always lays out the same way.
_Avoid_: Layout key, layout context, metrics
_Not in code_: layout key

**Toolbar**:
The bar of controls that floats over a notebook view beside the selection: one row, which scrolls sideways inside
the bar when it is wider than the bar.
_Avoid_: Pill, capsule, formatting bar
_Not in code_: formatting bar

**Spelling bar**:
The bar of choices beside a misspelled word tapped with a finger: the spellings suggested for it, and Ignore. It looks
and moves as the toolbar does, but is another bar, and as wide as its choices.
_Avoid_: Spelling menu, suggestion bar

**List control**:
The toolbar's one control for list kinds. It shows the list kind a press gives next, in the order bullet, dash,
numbered, checkbox, none.
_Avoid_: List button, list toggle
_Not in code_: list button, list toggle

**Edit menu**:
The platform's own menu of editing commands beside a selection, such as the one iOS shows. Notebook shows it only when
the person asks for it from the toolbar, but for a field in the platform sheet, beside which it shows by itself. The
Edit menu of the Mac's menu bar is always "the menu bar's Edit menu".
_Avoid_: Callout, context menu (for this menu)

**Context menu**:
The menu a right-click in the notebook view opens for the text under it or the selection. Notebook says what it holds, and
on the Mac it is the platform's own. The iPhone has none.
_Avoid_: Right-click menu, popup

**Menu bar**:
The platform's bar of menus at the top of the screen, which the Mac has. Notebook puts New Note, the items of the menu
bar's Edit menu and the items that show or hide each sidebar there, each naming an action. A menu opened inside the
window is a menu, not the menu bar.
_Avoid_: Main menu, app menu (for the whole bar), commands

**Chrome**:
The parts around the notebook view that fade while the person types, scrolls or moves the pointer away: the sidebars
with their controls, the buttons that open them, and the window chrome. The toolbar is not part of it.
_Avoid_: Interface, controls (for these parts)

**Window chrome**:
The window's own buttons, which the platform draws over the app area, and the window's bright edge. The buttons fade by
the rules of the buttons that open the sidebars. The edge is at full strength or, while typing or Escape has hidden the
chrome, not there at all. The Mac has both.
_Avoid_: Traffic lights, title bar, window controls

**New note control**:
The control at the end of a notebook view that makes a new note. Under a mouse it shows inside the last note's
bottom margin; with a finger it appears only when the person pulls past the end. It adds to the notebook height only
where a low note spacing leaves that margin shorter than the control's place.
_Avoid_: Plus button, add button
_Not in code_: plus button, add button

### Beside the notebook view

**Sidebar**:
A panel beside the notebook view that a person opens and closes. There are two, the notes sidebar and the info
sidebar.
_Avoid_: Pane (for a sidebar), drawer, panel

**Notes sidebar**:
The sidebar on the left, holding the note list, with the button of the note list filter menu above it and the notes
sidebar controls over its foot.
_Avoid_: Left sidebar, note list pane
_Not in code_: note list pane

**Info sidebar**:
The sidebar on the right, showing a note info header beside each note, with the info sidebar controls over its foot.
_Avoid_: Right sidebar, info pane, inspector
_Not in code_: info pane

**Notes sidebar controls**:
The three controls over the foot of the notes sidebar: the search button, the notebook switcher and the new note button.
That button is not the new note control, which is at the end of the notebook view.
_Avoid_: Bottom bar, tab bar

**Info sidebar controls**:
The round buttons over the foot of the info sidebar, some of which switch a setting on and off and are filled while it
is on.
_Avoid_: Control centre, quick settings

**Note info header**:
The lines beside a note in the info sidebar that give its created or written date and its modified date, with the button
of its menu.
_Avoid_: Note header, info header; header on its own

**Note list**:
The list of the current notebook's notes in the notes sidebar, one row for each note, or of its notes in Recently
Deleted while it shows them.
_Avoid_: Notes list, table of contents
_Not in code_: notes list, table of contents

**Note list heading**:
The words at the top of the note list on the iPhone, which scroll with its rows: the current notebook's name, or
"Recently Deleted" while the note list shows that.
_Avoid_: Title, header; heading on its own, which is a kind of block

**Note list filter menu**:
The menu that chooses what the note list shows and in which order: the note orders, Recently Deleted as a tick, and
Delete All… while deleted notes show.
_Avoid_: Note order menu, sort menu, filter on its own

**Recently Deleted**:
Where a deleted note goes, with its blocks as they were, until the person restores it to its notebook or deletes it
permanently; nothing removes it by its age. Each notebook has its own, which the note list shows in place of the
notebook's notes, in the note order. A note in Recently Deleted is in no notebook view, no search and no count of a
notebook's notes. A blank note is deleted permanently at once and never goes there.
_Avoid_: Trash, bin, archive

**Current notebook**:
The notebook the notebook view and the note list show. A device keeps it, and the app opens in it at launch.
_Avoid_: Active notebook, selected notebook, open notebook
_Not in code_: active notebook, selected notebook

**Notebook switcher**:
The control in the notes sidebar that shows the current notebook and changes it. It also makes, renames and deletes
notebooks.
_Avoid_: Notebook picker, notebook menu
_Not in code_: notebook picker, notebook menu

**Search mode**:
The notes sidebar while its search field shows in place of the search button and the notebook switcher: from a press of
the search button until the person leaves it, with or without search text.
_Avoid_: Searching, search state

**Search text**:
What the person typed into the notes sidebar's search field, which the current notebook's notes are searched for.
While there is any, the note list shows the search hits in place of every note.
_Avoid_: Query, search query, search term
_Not in code_: search query, search term

**Search hit**:
A note of the current notebook that holds every word of the search text, each as the start of a word, with the
first of its blocks that holds any of them and where the words are in that block.
_Avoid_: Result, match, search result
_Not in code_: search result

**Found word**:
A word of a search hit's block that a word of the search text starts. The note list cuts a hit's snippet around
its first found word, and opening the hit selects it and fills behind it in the notebook view until the search text
changes.
_Avoid_: Match, search match, highlight
_Not in code_: search match

**Note preview**:
The text that stands for a note in its note list row: the note's first line that is not blank, cut short. A note
has no title, so nothing but its own text is shown.
_Avoid_: Title, note title, first line
_Not in code_: note title

### Settings

**Setting**:
One choice a person makes about how the app looks or behaves, such as the font or the text width. A setting's value
belongs to the library or to one notebook, and a notebook's value is used in place of the library's. Each setting
has a reach.
_Avoid_: Preference, option, global setting
_Not in code_: global setting

**Reach**:
How far a setting's value travels: to every device, to the devices of each platform with a value for each, or
nowhere beyond this device. The app gives each setting a reach, and a device can narrow a setting's reach to this
device.
_Avoid_: Scope, sync flag
_Not in code_: sync flag

**Settings pane**:
The surface that shows the settings and changes them over the app: a floating panel on the Mac and on Linux, and on the
iPhone a sheet of the platform's, about as tall as its keyboard, with the notebook view in sight above it. Its page of
theme settings is titled "Appearance", a title the iPhone does not show.
_Avoid_: Settings sheet, settings window, preferences
_Not in code_: settings sheet, settings window

**Theme**:
Every design value the app draws with: fonts, sizes, spacing and the colours for both appearance modes. A person
chooses some of them through settings, and the rest are fixed.
_Avoid_: Appearance (for this), style, skin

**Appearance mode**:
Light or Dark. The appearance mode setting is System, Light or Dark, where System follows the platform, and is
labelled "Mode" on screen.
_Avoid_: Theme (for this), colour scheme, dark mode
_Not in code_: colour scheme

**Slider**:
A control for an amount: a rounded bar that holds its setting's name and value and fills from the leading side to
the value. A drag or a press sets it, and a double-click or double tap puts it back at its default.
_Avoid_: Adjuster, range input, stepper (for this)

**Text width**:
The widest a block's text is laid out, however wide the app area. It is part of the text layout environment, and on
screen its setting is labelled "Note width".
_Avoid_: Note width (in code), line width, column width
_Not in code_: note width

**Side margin**:
The least room between a note's text and each side of the screen, which a person chooses where the primary pointer is a
finger; elsewhere it is always the default. On screen its setting is labelled "Margin". With a finger, where the
platform covers more of a side, the text keeps clear of what is covered instead.
_Avoid_: Margin (on its own, in code), padding, gutter

### Sync

**Library key**:
The secret that encrypts a library. The device that starts the library makes it, and iCloud Keychain carries it to
the person's other devices. The server never sees it.
_Avoid_: Password, seed, master key
_Not in code_: master key

**Record**:
The encrypted copy of one notebook, note or block, or of the library's settings or ignored words, that the server
stores. The server can read a record's name, kind, size, when it changed and which device wrote it, and nothing else.
_Avoid_: Document, row, object

**Device**:
One install of the app that syncs a library, known to the server by an id the device makes itself.
_Avoid_: Client, member, peer

**Round**:
One pull of everything new on the server, followed by one push of everything this device changed and has not sent.
_Avoid_: Sync cycle, tick, pass
_Not in code_: sync cycle

**Remote change**:
What another device changed, as it reaches this device's library: whole notebooks, notes and blocks, and the library's
settings and ignored words, written between saves and never an undo step.
_Avoid_: Remote patch, incoming patch, server update
_Not in code_: remote patch, incoming patch, server update

**Sync status**:
How sync stands, as the engine tells the app: up to date, syncing, offline, sync unavailable, or some changes not
read.
_Avoid_: Sync state, connection
_Not in code_: sync state

**Joining**:
A device bringing the notes it holds into a library: the first time it syncs, and when it moves from a younger
library into the oldest one its keychain holds. Both sets of notes are kept.
_Avoid_: Linking, merging libraries, restoring
_Not in code_: merging libraries

### Transcription

**Transcription**:
Notes a model made from something a person recorded, together with what was recorded and its generation runs.
_Avoid_: Capture, scan, import

**Photo transcription**:
A transcription made from photos.

**Photo transcription page**:
One photo of a photo transcription, in its order. Only a photo transcription has pages.
_Avoid_: Image, shot, capture; page on its own

**Generation**:
One request to a model and what it sent back, kept unchanged forever. It is the original that generated text is
compared with.
_Avoid_: Reply, response, output, transcript

**Generation run**:
Generations that together read a transcription's pages once. A transcription has one or more, and one shows at a
time; each makes its own notes.
_Avoid_: Version, attempt, pass; run on its own

**Not started**:
A transcription that has what was recorded and no generation run yet. A photo transcription is not started from its
first page until the person starts it.
_Avoid_: Draft, pending

**Active**, **paused**, **finished**:
The three states of a generation run. An active run is sending requests or waiting its turn to. A paused run has
stopped before reading every page, with a reason, and goes on only when the person continues it. A finished run has
read every page.
_Avoid_: Stopped, failed, cancelled (as a state); running, done

**Generation run claim**:
A device's hold on a generation run while it sends the run's requests. One device at a time holds it; it ends when
that device pauses, finishes or cancels the run, and another device may take it over once the run has gone a while
with no new generation.
_Avoid_: Claim on its own, transcription run claim, lock, owner
_Not in code_: transcription run claim

**Transcription dialog**:
The dialog where a person chooses a photo transcription's pages and its options, and starts it.
_Avoid_: Capture sheet, options sheet, options panel
_Not in code_: capture sheet, options sheet, options panel

**Context page**:
The page before the first page of a request, sent for the model to see and not to transcribe.
_Avoid_: Context image
_Not in code_: context image

**Provider key**:
The secret a model's provider gives a person to use its models.
_Avoid_: API key, token

**Generated text**:
Text in a block that came from a generation, whether or not the person has edited it since. Text a person typed
never is.
_Avoid_: Model text, machine text
_Not in code_: model text, machine text

**Source**:
Where a stretch of generated text came from: its generation, and the stretch of that generation's text.
_Avoid_: Provenance, origin

**Annotation**:
Data on a stretch of text that is not a format: an alt or a written date annotation.
_Avoid_: Mark, tag

**Alt**:
An annotation on a stretch the model was unsure how to read, holding the readings it offered. It is unresolved,
resolved or auto-resolved.
_Avoid_: Uncertainty, suggestion, alternative

**Reading**:
One way an alt's stretch could read, with the model's confidence in it. An empty reading means the stretch should go.
_Avoid_: Option, candidate

**Resolved**:
Settled by the person: an alt whose reading the person chose or typed, or a date part the person set or confirmed.
_Avoid_: Addressed, confirmed

**Auto-resolved**:
Settled by the app on the person's behalf: an alt given a reading by a carried correction or a confident reading,
or a date part carried from a resolved one. It can be told apart from resolved.
_Avoid_: Applied, assumed, preselected

**Correction**:
A person's statement that a model misread generated text: what the generation says there should read otherwise. It
is kept as a resolved alt, and is carried to the other places in its generation run with the same text only when
the person asks.
_Avoid_: Replacement, fix, manual alt
_Not in code_: manual alt

**Written date annotation**:
An annotation on the date a note's text says it was written. A note holds at most one. Each of its parts, the day,
the month and the year, is shown, guessed, resolved or auto-resolved.
_Avoid_: Written date, date mark
_Not in code_: date mark

**Guessed**:
A part of a written date annotation that the text does not show and the model filled in.
_Avoid_: Inferred

**Alts mode**:
The mode of a notebook view in which annotations are drawn and every edit of generated text is a correction. A
person turns it on, and it ends when they turn it off or leave the notebook.
_Avoid_: Showing alts, review mode, Show Alts as a setting
_Not in code_: showing alts, review mode

**Alt popover**:
The popover that opens on an alt with its readings.
_Avoid_: Alt bar, suggestion bar
_Not in code_: alt bar, suggestion bar

**Date popover**:
The popover that opens on a written date annotation with its three parts.
_Avoid_: Date panel, date pill
_Not in code_: date panel, date pill

**Transcription viewer**:
The view of one generation run as its generations wrote it, beside the pages it read and the replies the model
sent. Nothing in it changes a note.
_Avoid_: Original transcript, original capture, capture viewer
_Not in code_: original transcript, original capture, capture viewer
