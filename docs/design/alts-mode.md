# Alts mode

How a person reviews a transcription: alts mode and what it draws, the alt popover and the date popover, moving
between the places left to settle, Apply To All with its count, Preselect Obvious Alts, and undo and sync for each.
It is the design note Phase 4.5's spec (#191) asks for, written before any of its code.

The owner's decisions of 22 and 23 November 2026 in #191 govern it, with the prototype's resolution (#176) as #191
changed it. This note does not repeat their reasons. It settles what the spec lists under "Left to the design note
and the tickets" and everything else the interface needs decided, and says where it narrows the spec.

It is the interface over `docs/design/generated-text.md` (4.2, on the branch `phase-4-model-text-design-note`), and
uses that note's sources, annotations, edits and reads as written. That note was amended to hold the five things
review needed of it, and "What the note on generated text holds for this one" says where each is. The note on
transcribing, `docs/design/transcribing.md` (4.3, on the branch `phase-4-transcribing-design-note`), makes the
runs that are reviewed; "What the note on transcribing decides" lists what this note takes from it.

The design is fresh (ADR 0001). The reading report "the Swift app's review side" on #169 says how the Swift app
behaved. The owner wants the main interface to look like the Swift app, as a soft requirement; where this note
agrees with it, the reason given here is the reason.

**What this note assumes of Phases 2 and 3**, as specs #121 and #147 deliver them: the interface model and its one
function that applies an action (ADR 0014, `docs/design/interface-model.md`); the kit's row, menu, header button,
roles and labels and `KeyboardFocus` (`docs/design/controls.md`); the info sidebar's Note Actions menu
(`docs/design/sidebars.md`); the toolbar's room and motion (`docs/design/toolbar.md`); the Mac's menu bar naming
actions (#139); remote changes taken in between saves (`docs/design/sync.md`); and the multi-device harness.

**What it assumes of 4.1**: both themes made from an ink and a paper, and the kit's `Stepper`
(`docs/design/settings.md`, on the branch `phase-4-settings-design-note`). Review has no setting.

**No decision record.** Nothing here contradicts one. Every change to content is an edit (ADR 0003), nothing asks
which platform it runs on (ADR 0006), every control is the kit's (ADR 0009), the mode and the open popover change
only by an action (ADR 0014), and the one new region that scrolls is a kit scroll view (ADR 0015).

## The decisions in one table

| Question | Answer | Where |
|---|---|---|
| The colours and sizes of the underlines | Orange 255, 149, 0, a grey mixed from the ink, blue 89, 173, 255; 2 thick, 1 for a resolved alt, 1 above the line's bottom | "How annotations are drawn" |
| The gap mark's shape | A wedge pointing up over an underline 8 wide, between the two characters | "The gap mark" |
| How an annotation is found | A press or a tap on its drawn stretch; the keys Next Alt, Up and Down; each drawn annotation is described as a button | "Finding an annotation" |
| The kit's popover | A panel with a beak that points at a stretch, takes no focus and lets a press outside it through | "The kit's popover" |
| Where a popover goes when its stretch wraps or scrolls away | Above the first line or below the last; it closes once no part of the stretch is in the viewport | "Where it lies" |
| The three date controls | Three of the kit's steppers, upright, whose buttons repeat while held and which answer once when let go | "The date popover" |
| How the count is kept fast | One read of the run's blocks that hold the words, not waited for, with the loaded blocks laid over the answer | "The count" |
| How the next stop is found | In the loaded blocks when it is there; else one read of a rebuildable table, `block_stops` | "Stops" |
| The menu the Show Alts item sits in | A note's Note Actions menu on every platform, and the Mac's View menu | "Turning the mode on and off" |
| What is stored | Nothing but `block_stops`, which is rebuilt from blocks and never synced | "What is kept where" |
| Where the code lives | One new crate, `notebook-alts-mode`, in layer 4; the rest in the crates that own each concern | "Which crate owns what" |

**Where the design narrows the spec.** #191 says that choosing the current reading of a resolved alt again leaves it
unresolved with its text unchanged. That holds only when the text is the generation's. When the text is another
reading the press changes nothing, and Reset is the way back. The narrowing is the note on generated text's, in
the fourth row of the table of its "Choosing a reading", with its reason; "What a choice does" shows it.

## Words this note uses

`GLOSSARY.md` holds alts mode, alt popover, date popover, alt, reading, resolved, auto-resolved, correction, written
date annotation and guessed. These are for how the code is built:

- **Stop**: an unresolved alt, or a written date annotation with a guessed part (#191).
- **Stretch**: the text an annotation covers, as the note on generated text uses the word. An alt with an empty
  text has an empty stretch.
- **Keys to the popover**, **keys to the text**: the two ways a popover is open (#191's "opened by the person" and
  "opened by itself"), named for what a key does in each.
- **Room**: the part of the app area a popover may lie in, which is the toolbar's (`docs/design/toolbar.md`,
  "Sizes"): the app area less its covered parts, an on-screen keyboard and the sidebars as they show, less 12 / 16
  on each side.
- **Other instance**: as the note on generated text defines it, under "Carrying a correction".

Sizes are in pixels, written "mouse / finger" as `docs/design/controls.md` writes them.

## Which crate owns what

| Crate | What it gains |
|---|---|
| `drawing`, `drawing-vello` | A filled path in the display list, for the popover's beak |
| `interface-kit` | `Popover`; words that cannot be pressed as an item of a `Row`; the `Stepper`'s upright arrangement, its repeat while held and its answer when let go |
| `notebook-editing` | The edits `ResetAlt`, `ResolveGuessedDateParts`, `ResetDate` and `PreselectObviousAlts`, the last over 4.3's `preselect_alts`; the stops of a block |
| `notebook-store` | `block_stops`; the reads of the block that holds the next stop and of a run's blocks that hold a stop |
| `notebook-library` | Laying the loaded blocks over a read of a run's blocks; the count of other instances |
| `notebook-drawing` | The underlines and the gap mark of a laid out block, and the rectangles a press finds an annotation by |
| `notebook-editor` | The fields of the interface model, the actions and the rules below; the press on an annotation as a gesture |
| `notebook-alts-mode`, new, layer 4 | What alts mode puts over the notebook view: the alt popover, the date popover and the Hide Alts button, built from the kit's controls |
| `notebook-info-sidebar` | The Show Alts item of the Note Actions menu |
| `notebook-app` | Holds the popover and the button, places them, routes input, asks for the count and carries out the reads |
| `host-macos` | Two items of the View menu, as #139 builds the menu bar |
| `notebook-test-support` | The steps and expectations of "Scripts", and a generated transcription with alts and dates |

- **Why a crate of its own.** The popovers are a part of the app as the toolbar is: kit controls that answer what
  was asked of them, with rules about what they show that have literals to test. Beside `notebook-toolbar` in
  layer 4 the crate builds in parallel with it and with the sidebars, and only `notebook-app` sees it. Phase 4.6's
  transcription viewer opens the same two popovers read only, through `notebook-app`, with no crate of layer 4
  depending on another.
- **Why not in `notebook-toolbar`.** The toolbar and a popover share no state and are never shown together.
- **Why the drawing is `notebook-drawing`'s.** An underline is part of how a block is drawn, placed from its layout
  like the underline of composing text, and the viewer of 4.6 draws the same underlines over a generation's blocks.

The interface of the new crate is small, in the sense of `mattpocock-skills:codebase-design`: the shell gives a
popover the alt or the date as the block holds it, the count, and events, and reads back what the person asked.
Which readings show, in which order, which is highlighted, the layout and the keys stay behind it.

```rust
pub enum PopoverUse { Review, ReadOnly }

impl AltPopover {
    /// The popover for `alt`, whose text now is `text`, with `other_instances` when Apply To All is offered.
    pub fn show(content: AltPopoverContent<'_>, used: PopoverUse, theme: Theme, fonts: &mut Fonts) -> Self;
    /// The same popover over the alt as it is now, keeping the highlight where it can.
    pub fn follow(&mut self, content: AltPopoverContent<'_>, fonts: &mut Fonts);
    pub fn handle_event(&mut self, event: &HostEvent, keys: PopoverKeys) -> PopoverResponse<AltPopoverAsk>;
    // place, close, contains, advance, is_still, drain_requests, draw, describe
}

pub enum AltPopoverAsk {
    Choose { reading: ReadingChosen, then: AfterChoice },   // ReadingChosen: Numbered(u8) or TextAsItStands
    GoToStop(StopDirection),                                // Previous or Next
    ApplyToAll,
    Reset,
}

pub enum DatePopoverAsk {
    SetPart { part: DatePart, value: u16 },
    ResolveGuessedParts { then: AfterChoice },              // AfterChoice: Stay or GoToNextStop
    GoToStop(StopDirection),
    Reset,
}
```

`DatePopover` has the same calls. The names are a starting point for the tickets; what is behind the interface and
what the shell is told is the decision.

## Alts mode in the interface model

Three fields join `InterfaceModel` in `notebook-editor`, private as the others are and changed only by `apply`
(ADR 0014). None is saved and none syncs.

| Field | Type | What it holds | Changed by |
|---|---|---|---|
| Alts mode | `bool` | Whether the mode is on. `false` when the model is made. | `ToggleAltsMode`, `NextAlt`, `ShowAltsIn`; `SwitchNotebook` turns it off |
| The open popover | `Option<OpenPopover>` | The annotation a popover is open on, where its keys go, and for an alt the count of other instances once it is known | The actions of "The actions", and the rules of "When a popover closes" |
| The dismissed annotation | `Option<AnnotationAt>` | The alt whose popover Escape closed while the keys went to the text, so that the count does not open it again | `Cancel`; let go of when the selection leaves the alt's stretch |

```rust
/// An annotation, named as the edits of `notebook-editing` name one: annotations have no ids.
pub struct AnnotationAt { pub block: BlockId, pub kind: AnnotationKind, pub start: TextOffset }

pub struct OpenPopover {
    annotation: AnnotationAt,
    keys: PopoverKeys,                  // ToPopover or ToText
    other_instances: Option<u32>,       // an alt's, once counted; `None` for a date
}
```

- **The mode is one input to every edit of text.** While it is on, `apply` plans each text edit with corrections
  made, which is the input the note on generated text gives a plan ("Corrections"). That is the whole of "every
  edit of generated text is a correction": typing, deleting, a paste, a cut and the end of a composition.
- **`AnnotationAt::start` follows the text.** An edit inside a stretch leaves its start where it was. After every
  action that made an edit, `apply` finds the open annotation again: the annotation of that kind in that block
  whose stretch holds the selection, the one at the old start when two touch there. When there is none the popover
  closes.
- **The shell follows the fields** as it follows the others, by comparing the model before and after an action
  (`docs/design/interface-model.md`, "Applying an action"): a changed mode shows or hides the Hide Alts button and
  draws the underlines or leaves them out; a changed open popover builds, follows or closes the control and asks
  for the count.

### What is kept where

| What | Where | Why |
|---|---|---|
| An alt's state, readings and source, a date's parts | The block's `annotations`, saved and synced (the note on generated text) | Content |
| Which blocks hold a stop | `block_stops`, rebuilt from blocks, never synced ("Stops") | A question asked of the whole run |
| The mode, the open popover, the dismissed annotation | The interface model, never saved | #191: off whenever a notebook opens |
| The highlighted reading, the part of a date the keys are on, a stepper's value while it is held, a press, hover, the side a popover took | The popover's control | Private to a control: no rule outside it reads them |
| The underlines' rectangles of each laid out block | Beside the block's layout, in the shell | A cache, made again with the layout |
| The count that was asked for and not answered yet | The shell | Pending work |
| The Hide Alts button's fade | The button | Animation |

## How annotations are drawn

Only in alts mode. Outside it the notebook view draws no annotation and nothing in this section runs.

| What | Look | Colour |
|---|---|---|
| Unresolved alt | A solid underline, 2 thick | `unresolved_alt_underline`: 255, 149, 0 on a light paper and 255, 159, 10 on a dark one |
| Auto-resolved alt | Dots 2 long and 2 thick, 2 apart, starting at the left end of each line's part | The same |
| Resolved alt | A solid underline, 1 thick | `resolved_alt_underline`: the ink mixed into the paper at 25% |
| Written date annotation | A solid underline, 2 thick | `written_date_underline`: 89, 173, 255 on either paper |

- **Where an underline lies.** One for each line the stretch runs over, from the stretch's left end on that line to
  1 short of its right end, so that two annotations that touch read apart, and at least 3 long. Its bottom is 1
  above the bottom of its line. The underline of composing text is 3 above it (`COMPOSING_UNDERLINES`), so the two
  never share a pixel when an input method composes inside an alt.
- **The values** are `notebook_drawing::ANNOTATION_UNDERLINES`, beside the composing underlines', and the three
  colours are fields of `notebook_drawing::Theme`. They follow the two forms `docs/design/settings.md` gives a
  colour: the ink mixed into the paper, or a fixed hue for a light paper and a dark one. A paper is dark by that
  note's rule, so a person who sets their own colours still sees the orange.
- **No confidence is drawn**, and no fill behind the text: the selection's fill and a highlight format keep theirs.
- **The order in a frame**: the selection's fill, the text, the annotations' underlines, the composing underlines,
  the caret. On a host that draws the selection they are in the frame's display list, under the platform's
  selection, as the text is.
- **Dots are filled rectangles.** The display list has no dashed line (`docs/not-yet.md`), and a line of dots is at
  most a few dozen rectangles.
- **Worked out once for each layout.** When a block is laid out while the mode is on, or first drawn after the
  mode turns on, `notebook-drawing` gives its underlines as rectangles measured from the block's top left corner,
  from the rectangles of a stretch on each line, as the selection's are found. The shell keeps them beside the
  layout and lets go of them with it. A frame only moves them by the block's place, so a scroll works nothing out
  again. A patch that changes a block's annotations puts the block, which lays it out again.

### The gap mark

An alt with an empty text has nothing to underline. It is drawn between the two characters it lies between, at
the place a caret there would be drawn, keeping to the character after:

- an underline 8 long, centred on that place, in its state's look and colour, so two dots when auto-resolved;
- over it a wedge pointing up, from 3 left of the place and 1 above the underline's top, to the place 5 above it,
  to 3 right and 1 above: a stroked path 1.25 wide with a round pen, solid in every state.

It takes no room in the line, so nothing is laid out again when an alt's text becomes empty or comes back. A
chosen empty reading leaves the spaces on both sides of the stretch (`docs/not-yet.md`), so the mark stands in the
room of two spaces.

### The rectangles a press finds

For each line of a stretch, the rectangle from the stretch's ends across the whole height of the line; for a gap
mark, 8 wide across the height of its line. With a finger each is grown by 6 on every side, and where two overlap
the one whose middle is nearer the touch takes it. They are worked out and kept with the underlines.

## Finding an annotation

**By pointer.** In alts mode a primary press that goes down inside an annotation's rectangle opens its popover
(`OpenAnnotation`), and is not a press on text: it starts no drag of the selection and counts toward no double
click. A press with Shift, and a secondary press, are the presses they are outside the mode. The pointer over such
a rectangle takes the shape `hand`.

**By finger.** `App::hit_kind` answers `Control` over an annotation's rectangle while the mode is on, so the
platform begins no text gesture there, and a pan that starts there still scrolls
(`docs/design/host-contract.md`, "What lies under a point"). A finger that goes down inside the rectangle and lifts
within 10 of where it went down opens the popover. The app asks for no keyboard, so the tap does not raise it, and
text input stays as it was, so a keyboard that is up stays up.

**The annotation a popover is open on is text again.** Over its rectangles the press is an ordinary press on
text, `hit_kind` answers `Text` and the pointer's shape is `text`. So a second press or tap on the stretch places
the caret there, and on an iPhone the platform's own tap raises the keyboard, as #191 asks.

**By keys.** Next Alt, and Up and Down in a popover ("Stops"). Moving the caret into a stretch opens nothing.

**As a control.** Each annotation the last frame drew is described, inside the notebook view's `TextArea`, as a
`Button`: its label is the stretch's text, or "Deleted Text" for a gap mark, and its value is `unresolved`,
`resolved` or `auto-resolved` for an alt, and `guessed` or `settled` for a written date annotation with and without
a guessed part. Scripts find and press an annotation by them, and a screen reader could later
(`docs/design/controls.md`, "Roles and labels"). Two alts over the same word share a role and a label, as list
rows may, and a script tells them apart by number. Outside alts mode none is described.

## The kit's popover

`Popover` is a panel that floats over the notebook view and points at something in it. It holds what its user
draws in it and knows nothing of what that is.

```rust
impl Popover {
    pub fn open(id: ControlId, label: &str, opening: PopoverOpening, theme: Theme) -> Self;  // by_key, time
    /// Lies where the rules below put a panel of `content` size that points at `target`, and answers the
    /// rectangle its content is drawn in.
    pub fn place(&mut self, content: Size, target: PopoverTarget, within: Rect) -> Rect;
    pub fn contains(&self, point: Point) -> bool;
    pub fn close(&mut self, time: HostTime);
    /// Draws the panel with `content`, the display list of what it holds, as it comes and goes.
    pub fn draw(&self, content: &DisplayList, display_list: &mut DisplayList);
    // points_at, side, advance, is_still, is_gone, wake_at, describe
}

/// What a popover points at: the rectangle of its first line and of its last, which are one for a single line.
pub struct PopoverTarget { pub first_line: Rect, pub last_line: Rect }
```

- **The panel** is `panel_fill`, opaque, with the menu's hairline and shadow and corners of radius 18 / 25, so
  that a popover one row tall has the toolbar's rounded ends. It is as large as its content.
- **The beak** is a triangle 12 wide and 6 tall / 16 wide and 8 tall on the edge that faces the target, filled with
  `panel_fill` over the panel's hairline, its two slanted sides stroked in the hairline's colour. Its tip is 2 / 4
  from the target. The display list gains a filled path for it, `DisplayItem::FillPath`, of the `Path` a stroke
  already takes.
- **It does not take the keyboard's focus**, as a menu does not, so text input and an on-screen keyboard stay as
  they are under it. Its user is offered keys by the order below.
- **A press outside it is not its own**, unlike a menu: it goes on to whatever lies there. A press inside it is
  taken. The app answers `HitKind::Toolbar` over it, so no gesture of the platform's begins there and a pan that
  starts there scrolls nothing under it.
- **On a host that draws the selection** it is drawn into `Frame::over_selection`, as the toolbar and a menu are.
- **How it comes and goes** is the toolbar's (`Theme::bar_motion`): with a mouse it shows whole at once and fades
  out over 240 ms; with a finger it grows from a fifth of its size about the beak's tip, and shrinks back into it.
- **Described** as a `Group` with the label its user gives, holding what its user describes inside it.

### Where it lies

In the step before drawing, from the stretch's rectangles as the frame about to be drawn has them, a bounce
included, the first of these that holds:

1. **Above the first line** of the stretch: the beak's tip 2 / 4 above that line's rectangle, when that line is in
   the viewport and the panel fits below the room's top.
2. **Below the last line**: the tip 2 / 4 below it, when that line is in the viewport and the panel fits above the
   room's bottom.
3. **At the room's top**, with no beak, when neither fits: a stretch taller than the room.

- **Sideways** the panel is centred on the middle of the line it points at, then moved by as little as keeps it
  inside the room. The beak stays over that middle, kept at least 26 / 33 from the panel's ends, so that it never
  sits on a rounded corner.
- **It keeps its side** while it stays open on one annotation and that side still fits, so typing that moves the
  line does not flip it.
- **It follows its stretch** as the notebook view scrolls, in the same frame.
- **When no part of the stretch is in the viewport** the popover closes: the shell applies `ClosePopover`, as it
  applies `HideToolbar` for a scroll. A popover that took the keys while its alt was out of sight would let Space
  choose a reading nobody can see. Alts mode stays on, and the selection stays where it was.

### The order a key is offered in

`docs/design/controls.md` gives the order in `notebook-app`. An open popover joins it: an open dialog or panel;
else the topmost open menu or the calendar's panel; else the focus's own keys; else, **while the notebook view has
the keyboard's focus, an open popover**; else the focused control; else the app's actions.

What the popover takes of the keys it is offered depends on where its keys go:

| Where the keys go | The alt popover takes | The date popover takes |
|---|---|---|
| To the popover | Left, Right, Space, Return, Up, Down, and Cmd+Return while Apply To All shows | Tab, Shift+Tab, Left, Right, Return, Up, Down |
| To the text | Cmd+Return while Apply To All shows | nothing |

Escape is the action `Cancel`, whose order gains a step ("The order of Escape"). Every other key goes on, so a key
with text is typed.

## The alt popover

One row in a `Popover` labelled "Alt Popover", with the toolbar's sizes (`docs/design/toolbar.md`, "Sizes"): 36 /
50 tall, controls 26 / 38, words at 13 on 18 / 15 on 20 with 10 on each side, 2 between items and 5 / 6 inside the
panel's edge. A divider stands between the groups below. Left to right:

| Item | What it is | Described as |
|---|---|---|
| The generation's text | Reading 0 in curly quotes, in the secondary ink, cut with an ellipsis at 140 wide. It cannot be pressed. | `text "“quick”"` |
| The readings | A worded control each, cut at 180 wide. An empty reading is a picture of a delete key. | `segment "quiet"`, `segment "Delete"`; `on` for the one that is the text now when the alt is not unresolved, `focused` for the highlighted one |
| Apply To All | A worded control reading "Apply To All 12", drawn on. Only while it is offered. | `button "Apply To All"` whose value is "12" |
| Previous, Next | Two square controls, a chevron up and a chevron down | `button "Previous"`, `button "Next"` |
| Reset | A square control, an arrow turning back. Only while there is something to reset. | `button "Reset"` |

- **Which readings show.** The alt's readings by confidence, the most confident first, those with none after them
  in the order the alt holds them; then the text as it stands, when it is none of them. So an unreadable stretch
  shows the generation's text alone, and an alt a correction made shows the generation's text and the text now,
  as #191 asks.
- **The highlight** starts on the first reading shown, which is the most confident; when no reading has a
  confidence, on the one that is the text now. It is the control's own. `follow` keeps it on the same reading
  while the alt changes under the popover.
- **Wider than the room.** The row scrolls sideways inside the popover, as the toolbar's row does, in a kit scroll
  view named `popover row` (ADR 0015), and is drawn with the leading end in view. An alt with three readings fits
  an iPhone's room; with Apply To All it does not, and the button is then in view and the arrows a swipe away.
- **The kit's `Row` gains one kind of item** for the generation's text: words that are drawn and described and
  cannot be pressed (`RowItem::Words`).
- **Reset shows** when the text differs from the generation's or the alt is not unresolved (#191).

### Where the keys go

- **To the popover** when the person opened it: by a press or a tap on the alt, by Next Alt, or by Previous, Next
  or Return in another popover. `apply` makes the alt's stretch the selection, with the selection anchor at its
  start; for an empty stretch that is a caret.
- **To the text** when a correction opened it ("The count"), and from then on in a popover the person opened as
  soon as anything but the popover moves the selection or changes the text while the selection stays inside the
  stretch: typed text, which replaces the selection and so resolves the alt with a typed reading, Backspace, or a
  press that places the caret in the stretch.

| Key | What it does |
|---|---|
| Left, Right | Moves the highlight between the readings, stopping at the ends |
| Space | Chooses the highlighted reading and stays. A key's repeat does not choose again. |
| Return | Chooses it and goes to the next stop |
| Up, Down | The previous and the next stop, choosing nothing |
| Cmd+Return, Ctrl+Return on Linux | Apply To All, wherever the keys go |

- **A press on a reading** chooses it and stays, as Space does, and a press on Previous or Next is Up or Down.
  Return has no control: it is a reading and then Next
  (`docs/open-questions/0009-a-press-on-a-reading-that-moves-on.md`).
- **Cmd+Return is the popover's key and no action's.** The action table gives that key to "check or uncheck". While
  an alt popover shows Apply To All, the popover is offered the key first and takes it; at any other time the key
  checks a checkbox as before.
- **Backspace and Delete** go to the text. Over the selected stretch they remove all of the alt's text, which by
  the note on generated text leaves the alt with an empty text, resolved: the same as choosing an empty reading.

### What a choice does

A choice is the edit `ChooseReading` of the note on generated text, planned in `apply` as one `Alone` edit. What
it does to the alt and the selection it leaves are that note's ("Choosing a reading"): the selection afterwards is
the alt's stretch as the edit leaves it, or a caret at its start where the stretch is empty or the alt was
dropped. The table is that note's, in the words of what the person presses:

| The alt | The reading chosen | Afterwards |
|---|---|---|
| Unresolved | The generation's text, which is the text | Resolved. No correction. |
| Unresolved | Another reading | Resolved, with that reading as its text. A correction. |
| Resolved, its text the generation's | The generation's text | Unresolved |
| Resolved, its text another reading or typed | The text as it stands | Nothing changes |
| Resolved | A reading that is not the text | Resolved, with that reading as its text. When that reading is the generation's text, an alt a correction made is dropped instead, and the popover closes. |
| Auto-resolved | The text as it stands | Resolved, its text unchanged |
| Auto-resolved | A reading that is not the text | As for a resolved alt |

- **The fourth row departs from #191's wording,** which has that press leave the alt unresolved with its text
  unchanged. The note on generated text narrows it there and gives the reason: an unresolved alt's text is the
  generation's. The stops read that rule too. Reset says what the person means there: put the model's text back
  and look again.
- **Reset** is the edit `ResetAlt { block, alt's start }`, new in `notebook-editing`: the alt's reading 0 becomes
  the stretch's text again with the alt's own source over it. An alt the model offered becomes unresolved and
  loses its time. An alt a correction made is dropped, and the popover closes with it. It needs no read: the note
  on generated text keeps the generation's text and the source in the alt for this. It is not `ChooseReading`,
  which never leaves an alt unresolved over text it changed, and the selection it leaves is that edit's.

## Apply To All

**When it is offered**: on an alt that is resolved, whose text is not the generation's, while its count of other
instances is known and above 0. An auto-resolved alt is the app's reading and offers nothing until the person
chooses on it.

**What it does.** `ApplyToAll` plans the edit `CarryCorrection { block, alt's start }` of the note on generated
text as one `Alone` edit. `apply` first asks for that note's read of the run's blocks (`ReadFirst::RunBlocks`);
the shell saves what is unsaved, reads and waits, as it does for any read an action asks for, and applies the
action again. The selection stays, the popover stays on the alt, and the count that follows the edit is 0, so the
button goes.

### The count

The count is the number of other instances the edit would reach now: the instances the pure function of
`notebook-editing` finds for the alt, less the alt itself.

1. **The shell asks** when the model, after an action, has an alt that needs a count and the shell has no answer
   for it: the alt of the open popover when Apply To All could be offered on it; or, with no popover open, the
   resolved alt whose stretch holds the caret after an edit that typed or deleted in it, when its text is not the
   generation's and it is not the dismissed annotation.
2. **The question** is the read of the note on generated text, `ReadRunBlocks`: the run's blocks that hold the
   alt's reading 0 as words, asked by the generation of the alt's own source, and answering that run's generation
   ids with the blocks. The app does not wait for it, as it does not wait for a
   search: a keystroke that makes a correction costs what any keystroke costs.
3. **The loaded blocks are laid over the answer.** The read sees the file, and the block just typed in is not
   saved yet. `notebook-library` takes the answer's blocks that are not loaded, and every loaded block that has a
   source or an alt in one of the run's generations, whether the answer named it or not. So the count is exact for
   what the person sees, with no save forced by a key.
4. **The answer is an action**, `InstancesCounted { alt, count }`. An answer to a question that is no longer the
   newest, or for an alt that is gone or no longer a correction, is dropped.
   - A popover open on that alt takes the count.
   - With no popover open, a count above 0 opens one on the alt with its keys to the text, when the mode is on,
     the caret is still inside the stretch and the alt is not the dismissed annotation. This is #176's popover
     that opens by itself.
5. **The shell asks again** while such a popover is open: after any edit that put a block other than the alt's
   own, after a remote change is taken in, and after a generation is committed (4.3). So when later pages bring
   new instances the button is offered again (#191), and when another device corrected an instance it counts one
   fewer. Typing on inside the alt asks nothing: the count depends on the generation's text there, which typing
   does not change.

- **Escape on a popover whose keys go to the text** closes it and makes its alt the dismissed annotation, so the
  next letter typed in the word does not open it again. A press on the alt still opens it.
- **A device that does not hold the run's generations** finds no run for the alt and counts 0, so Apply To All is
  never offered there (`docs/not-yet.md`, until 4.4 brings the generations).

## The date popover

A `Popover` labelled "Date Popover" holding three steppers and two columns of controls. Left to right:

| Item | What it is | Described as |
|---|---|---|
| Month, Day, Year | Three of the kit's steppers, upright | `stepper "Month"` reading "Jun", `stepper "Day"` reading "17", `stepper "Year"` reading "2024"; `marked` while the part is guessed |
| The tick over Reset | Two square controls, one above the other | `button "Resolve"`, disabled when no part is guessed; `button "Reset"`, only while there is something to reset |
| Previous over Next | A chevron up above a chevron down | `button "Previous"`, `button "Next"` |

- **Sizes.** A stepper is 44 / 56 wide. A button that grows the value is above it and one that lessens it below,
  each as wide as the stepper and 16 / 30 tall with a chevron of 8 / 12. Between them the value, at 13 on 18 / 17
  on 22, centred, with 4 / 6 below it for the part's underline, which lies 2 below the value's line. So a stepper
  is 54 / 88 tall, the two columns of square controls, 26 / 38 with 2 / 12 between the pair, are as tall, and the
  popover is 64 / 100 tall with 5 / 6 inside its edge, 2 between the steppers and a divider, 7 wide, before each
  column: 212 / 274 wide, which fits the room of an iPhone 375 wide.
- **The order is month, day, year**, the order the app writes a date in everywhere, as "Nov 22, 2025". #191 names
  the three parts and no order.
- **A part's value** is the month's short name, the day's number or the year's. A guessed part with no value reads
  "–". Only a note converted from the Swift app holds such a part (#184); 4.3's grammar fills every part it
  leaves guessed. The words are its user's, as the calendar's are.
- **A part's underline** is as wide as the value: solid in `unresolved_alt_underline` for a guessed part,
  the same in dots for an auto-resolved part, solid in `resolved_alt_underline` for a resolved one and none for a
  shown one. Those are #191's "a guessed part is orange and an auto-resolved part is dotted", with a resolved part
  drawn as a resolved alt is.
- **When the three parts name no real day**, such as 31 June, the day's value is drawn in the destructive colour.
  The note then has no day from its annotation (the note on generated text, `annotation_written_day`).
- **Opening it** puts a caret at the end of the date's stretch, and its keys go to the popover. The stretch is not
  selected, because typed text over a written date annotation drops it. A letter typed goes into the text after
  the date, the caret leaves the stretch and the popover closes.

| Key | What it does |
|---|---|
| Tab, Shift+Tab | The next and the previous part, going round. The keys start on the first guessed part, or on the month. |
| Left, Right | Lessens and grows the part the keys are on |
| Return | The tick, and then the next stop |
| Up, Down | The previous and the next stop, changing nothing |

**The kit's stepper gains three things** over `docs/design/settings.md`'s:

- an **upright** arrangement, as above, beside the one a form's row uses;
- **a button repeats while it is held**: after 400 ms, every 60 ms; and a key's own repeat steps it;
- **it answers once when it is let go**, with the value it reached, beside its answer for each step. A stepper
  whose user wants every step, as the text size does, reads the steps; the date popover reads only the last.

**Changing a part.** Day runs from 1 to 31 and month from 1 to 12, each going round; year from 1 to 9999. From no
value, the first step gives the value of the day the note was created. While a button or a key is held the stepper
shows each value and the block does not change. When it is let go the popover asks `SetPart`, and `apply` plans
the edit `ResolveDatePart { block, part, value }` of the note on generated text: one `Alone` edit, one undo step,
with its carry. So a year stepped from 2026 to 1987 is one edit and one carry, not thirty-nine.

- For the month and the year `apply` first asks for that note's read of the run's dates (`ReadFirst::RunDates`),
  for the run the note's summary names; the shell saves, reads and waits. A day needs no read.
- A note whose run this device does not know has its part resolved and nothing carried (`docs/not-yet.md`).

**The tick** is the edit `ResolveGuessedDateParts { block }`, new in `notebook-editing`: every guessed part of the
annotation that has a value becomes resolved with that value, and the month and the year are carried when they
were among them, each by the carry of the note on generated text, in one patch and one undo step. A press on the
tick stays on the date; Return goes on to the next stop.

**Reset** is the edit `ResetDate { block }`, new in `notebook-editing`: every part that is resolved or
auto-resolved takes back the state and the value the generation gave it. It shows while any part is one of those.
It carries nothing and takes back no carry; Undo does that. #191 says Reset drops what the person resolved; it
drops an auto-resolved part too, as an alt's Reset does, so that Reset always means "as the model wrote it". The
generation's states and values are kept in the annotation for this, in its bytes 14 to 18 (the note on generated
text, "A written date annotation"), so Reset needs no read and works on a device without the generation. The
selection stays as it was.

The Swift app's calendar and its "Set as Written Date" are not built (#191).

## Stops

A stop is an unresolved alt, or a written date annotation with a guessed part. `notebook-editing` gives the stops
of a block, in the order of their starts, as a pure function of its annotations.

**The order** is the notebook view's: the note order, then a note's blocks, then the starts in a block.

**Which stops a walk goes through.** #191 says the stops of the run. The run of a stop is the run of its note,
which the note's summary names from `notes.generation_run_row`. Each run makes its own notes, so a note's stops
are its run's but for a block a person moved between notes. Previous and Next keep to the notes whose run is the
run of the note the popover is in. Notes whose run this device does not know are walked as one group, so review
works on a device that has the blocks and not the generations. Two transcriptions whose notes lie between each
other in the note order are therefore two walks, each of which loops inside itself.

**Next Alt** (`NextAlt`) starts a walk: it turns alts mode on when it is off, and opens the popover on the first
stop that starts at or after the selection's start, of any run, going round to the notebook's start. When a
popover is open it is Next. With no selection, or no stop in the notebook, it only turns the mode on.

**Previous and Next** (`GoToStop`) go to the stop before or after the open annotation's start among its walk's
stops, going round at the ends. The annotation the popover is on counts when it is itself a stop, so with one
stop left Next stays on it. **Return** in the alt popover chooses and then goes to the next stop, and in the date
popover resolves and then goes; when the choice settled the last stop of the walk, none remains and the popover
closes (#191).

**Arriving at a stop** opens its popover with the keys to the popover, sets the selection as opening does, and
asks `Reveal` of the stretch's start, so the viewport moves as little as it must.

### Finding the next one

1. `apply` looks in the loaded blocks, from the place it starts at towards the end it is going to, for a stop in
   a note of the walk. The next alt is usually a few words on, so this is the whole of most moves and reads
   nothing.
2. When the loaded blocks end first, `apply` changes nothing and asks `ReadFirst::StopBlock { from, direction,
   walk }`. The shell saves what is unsaved, so that the file knows of the choices just made, and asks storage,
   waiting, for **the block that holds the next stop**: the first block after `from` in the notebook's order that
   has a row in `block_stops` and whose note is in the walk, not deleted and not hidden, going round to the
   notebook's other end and at last to `from` itself; or none.
3. With a block answered that is not loaded, the shell reads around it, as it does for a search hit, and applies
   the action again; `apply` then takes the first stop in that block, or its last going backwards. With none
   answered the popover closes.
4. **Return** asks before it changes anything, since a refused action changes nothing. The file then still holds
   the alt being chosen as a stop, so an answer of `from`'s own block with no other stop in it means none remains.

```sql
CREATE TABLE block_stops (
    block_row INTEGER PRIMARY KEY REFERENCES blocks (block_row) ON DELETE CASCADE,
    stops INTEGER NOT NULL CHECK (stops > 0)
) STRICT;
```

- **`block_stops` is rebuildable**: one row for each block that holds a stop, with how many. `notebook-store`
  keeps it in the transaction that puts or removes a block, where it already keeps `block_generations`, and a
  block with no annotations before and after costs the write nothing. It never syncs, and "Rebuilding" in
  `docs/design/storage.md` gains it.
- **Why a table and not a scan.** A run that has been reviewed holds thousands of annotations and few stops, and
  "none remains" must be answered exactly, by a read that touches no row. A table of its own also leaves `blocks`
  as 4.2 makes it: the upgrade step makes one table and fills it from the blocks that hold annotations.
- **The read's order** is the note order of every other read of a notebook
  (`docs/design/storage.md`, "The note order in every read"). The blocks with stops are few, so the read takes the
  notes that have any, in the walk, and orders those.

## Turning the mode on and off

| Way | Where | What it does |
|---|---|---|
| The key | Cmd+Shift+A, Ctrl+Shift+A on Linux | `ToggleAltsMode` |
| Show Alts | A note's Note Actions menu in the info sidebar, on every platform, in a section of its own after the written date's items | `ShowAltsIn(note)`: turns the mode on and opens the popover on the note's first stop, when it has one |
| Hide Alts | The same item, which reads so while the mode is on | `ToggleAltsMode` |
| Show or Hide Alts, Next Alt | The Mac's View menu, as #139 names its items | `ToggleAltsMode`, `NextAlt` |
| The Hide Alts button | Below | `ToggleAltsMode` |

- **Why the Note Actions menu.** #191 leaves the menu to this note. Linux and the iPhone have no menu bar, and on
  an iPhone there is no key, so the item has to sit in a menu the app draws, and Note Actions is the one a person
  opens beside the note they are reading. The item does what 4.6's item of the same name is specified to do
  (#193), so 4.6 names the same action from its transcription row and says whether this item stays.
- **It ends** when the person presses Hide Alts or the key, and when `SwitchNotebook` is applied. Closing the
  window ends it because the model is never saved. Scrolling, `GoToNote` and the sidebars leave it on (#191).
- **Turning it off** closes an open popover and lets go of the dismissed annotation. The selection stays.

**The Hide Alts button** is a worded button of the kit, "Hide Alts", with the toolbar's fill, hairline and shadow
and fully rounded ends: 28 / 36 tall, its word at 13 on 18 / 15 on 20 with 12 / 14 on each side. Its right edge is
16 from the right edge of the notebook view's part of the app area, the middle part between the sidebars as they
show, and its bottom 16 above the bottom of the app area less its covered part and an on-screen keyboard. It fades
in over 150 ms and out over 200 ms (`Theme::control_fade`), does not fade with the chrome, is described as
`button "Hide Alts"`, and is drawn over the selection on a host that draws it. The app answers `HitKind::Control`
over it. A popover is drawn over it where they meet.

## The actions

Named actions join the action table in `notebook-editor`:

| Action | Name | Keys | What applying it does |
|---|---|---|---|
| `ToggleAltsMode` | "show or hide alts" | Cmd+Shift+A / Ctrl+Shift+A | Turns the mode on or off. It applies wherever the keyboard's focus is. |
| `NextAlt` | "next alt" | Cmd+' / Ctrl+' | "Stops" |

Actions without a name carry what a control, a gesture or a reply made:

| Action | Sent by | What applying it does |
|---|---|---|
| `OpenAnnotation(AnnotationAt)` | A press or a tap on an annotation | Ends the open undo step, opens the popover with its keys to the popover, sets the selection as "Where the keys go" and "The date popover" say, hides the toolbar; asks `TellTextInput` |
| `ChooseReading { reading, then }` | The alt popover | "What a choice does", and then the next stop when `then` says so |
| `ResetOpenAnnotation` | Either popover's Reset | `ResetAlt` or `ResetDate`, as one `Alone` edit |
| `ApplyToAll` | The alt popover's button and its key | "Apply To All". Taken only while it is offered. |
| `SetDatePart { part, value }`, `ResolveGuessedDateParts { then }` | The date popover | "The date popover" |
| `GoToStop(direction)` | Previous and Next, Up and Down | "Stops" |
| `ShowAltsIn(NoteId)` | The Note Actions menu; 4.6's transcription row | Reads the note first. Turns the mode on and goes to the note's first stop. |
| `PreselectObviousAlts(GenerationRunId)` | 4.6's menu; a script | "Preselect Obvious Alts" |
| `InstancesCounted { alt, count }` | The shell, when a count is answered | "The count" |
| `ClosePopover` | The shell, when the stretch leaves the viewport and when a pan of the strip begins | Closes the popover |
| `CheckPopover` | The shell, after a remote change or a generation's commit changed a loaded block | Finds the open annotation again, and closes the popover when it is gone or the selection is no longer in its stretch |

Every one of them that makes an edit asks `Reveal` and `TellTextInput(TextAndSelection)`, as the other edits do.

### When a popover closes

After every action `apply` keeps one rule: **a popover is open only on an annotation that is still there, while
the selection lies inside its stretch**, both ends counted. So a press elsewhere, an arrow key that takes the caret
out, typing on past the end of a corrected word, and an edit that drops the alt each close it, with no rule of its
own. It also closes on:

- `Undo` and `Redo`, wherever they leave the selection: Undo never opens or keeps a popover (#191);
- `Cancel`, by the order below;
- the mode turning off, and `SwitchNotebook`;
- `FocusNotebookView(false)`: a text field, a dialog, the settings pane or the transcription dialog took the
  keyboard's focus;
- `ClosePopover`, and a walk that finds no stop.

### The order of Escape

`docs/design/sidebars.md`, "The order of Escape", gains a step between its steps 2 and 3, after a dragged list item
is put back: **an open popover closes, and alts mode stays on.** The steps after it are for the next press.

### The toolbar

The toolbar never shows while a popover is open: opening one hides it, and `ShowToolbar`, `ReleasePress` and
`EditMenuWanted` show nothing until it closes. Otherwise the stretch the popover selected would bring the toolbar
up over it at the next move of the mouse. Outside a popover the toolbar's rules are as they were, in the mode and
out of it.

## Preselect Obvious Alts

`PreselectObviousAlts(run)` makes the edit of the same name, new in `notebook-editing`, as one `Alone` edit: every
unresolved alt in the blocks of the run's notes whose most confident reading has a confidence of at least 95
becomes auto-resolved with that reading as its text. The edit is 4.3's `preselect_alts` over each of those
blocks, the function 4.3's commit passes each block of a generation through (`docs/design/transcribing.md`, "From
a generation to notes", rule 6). That note defines the rule, which is #191's: the most confident reading, the
earlier of two equally confident, and an alt whose most confident reading is the generation's text auto-resolved
with its text unchanged.

- `apply` first asks `ReadFirst::RunStopBlocks(run)`: the shell saves, and reads, waiting, the blocks of the run's
  notes that have a row in `block_stops`. The patch puts those that changed, most of them not loaded, which the
  open library saves and leaves unloaded, as it does for a carried correction.
- It is not taken for a run that is not the one its transcription shows, whose notes are hidden.
- It works with the mode on or off. 4.5 builds the action, and 4.6 places its menu item (#191).
- More than 400 blocks in one edit are more than one push batch; the sync engine sends them in as many batches
  as it takes, as it does after any large change.

## Undo

Nothing here is special to undo: every step is an edit's patch and its inverse, which put whole blocks, so
annotations come back with their text.

| What the person did | The undo step |
|---|---|
| Chose a reading, with Space, Return or a press | One step. After Return, undoing it puts the selection back on that alt's stretch. |
| Reset an alt or a date | One step |
| Apply To All | One step, over every block it changed. Undoing it reads the notes it changed first, as any step that changed blocks that are not loaded (`ReadFirst::UndoStep`). |
| Preselect Obvious Alts | One step, read the same way |
| Changed a part of a date, or pressed the tick, with its carry | One step |
| Typed a correction in the mode | The alt is part of the typing's patch, so it joins the typing's step, and one Undo takes back the typing and the alt (#191) |

- Turning the mode on or off, opening and closing a popover and moving between stops are not undo steps. Opening a
  popover and arriving at a stop end the open step, as a press does.
- Undo and Redo close an open popover and open none. They restore annotations in the mode and outside it.
- A remote change cuts the undo steps it meets, as for any edit (#156).

## Sync

Review adds no record and no payload. Every choice, Reset, carry and resolved part is a block put by a patch, which
syncs in the block's record with its sources and annotations, and merges by the rules of the note on generated
text ("Merging between devices"). The mode and the popover are a device's own and never leave it.

| What happens | What the person sees |
|---|---|
| A remote change changes a block under an open popover | `CheckPopover`: the popover follows the alt as it now is, with its new state and text, or closes when the alt is gone or the selection has left it |
| A remote change changes other blocks of the run | The count is asked again, so Apply To All shows what it would reach now |
| Two devices choose different readings of one alt | The merge's: the texts overlap, so both blocks are kept. Nothing of review's. |
| Apply To All on one device while another resolves one of the instances itself | The merge's: an alt's data is one field and the server's copy wins. The person's own resolution is kept where it reached the server first. |
| A device has a note's blocks and not its generations: every other device until 4.4, and a device the records have not reached yet after it | Annotations are drawn, chosen and reset, and stops are walked, from the block alone. Apply To All is not offered, a date part is resolved and not carried, and Preselect Obvious Alts cannot be asked for. |
| A generation is committed while the person reviews its run | It arrives as the model wrote it (#191). `CheckPopover` and a new count follow, and its stops join the walk. |

## What the note on generated text holds for this one

This note asked five additions of `docs/design/generated-text.md` when it was first written. That note was amended
before any of its code and holds all five, and 4.2's tickets build them.

| What review needs | Where it is in that note | 4.2's ticket |
|---|---|---|
| A written date annotation keeps what the generation gave: the states and the values, in five bytes after the year that no edit changes | "A written date annotation", bytes 14 to 18; the record is 19 bytes, the worked block's `annotations` 79 and its payload 170 | 1; 9 leaves them as they are |
| A note's summary names its generation run, by id, or none | "What `notes` gains" | 5 |
| The read of a run's blocks is asked by a generation's id and answers the run's generation ids with the blocks | "Carrying a correction", `ReadRunBlocks { generation, phrase }` | 8 |
| `ChooseReading` takes a reading by its number or the text as it stands | "Choosing a reading", with the table "What a choice does" shows | 7 |
| The selection each edit leaves: `ChooseReading` the alt's stretch, or a caret where the alt was dropped or its text is empty; `CarryCorrection` and `ResolveDatePart` the selection as it was | "Under editing", and under each of the three edits | 7, 8, 9 |

- **The edits that are this note's own say their selection here**, since that note names them and does not define
  them: `ResetAlt` leaves what `ChooseReading` leaves, and `ResetDate`, `ResolveGuessedDateParts` and
  `PreselectObviousAlts` leave the selection as it was.
- **Reset and preselecting are not `ChooseReading`** (that note, "Choosing a reading"): each puts a reading's text
  in as that edit does and sets a state of its own.
- **The script form** of a block's sources and annotations, and of a transcription in the scene, is that note's
  "In scripts", which "Scripts" below uses.
- One thing that note leaves as a row of `docs/not-yet.md` shows here: a reading the person typed is gone once
  another reading is chosen, so the popover shows a typed reading only while it is the text.

## What the note on transcribing decides

`docs/design/transcribing.md` (4.3) was written beside this note. This is what review takes from it, each checked
against that note as it stands.

1. **Preselecting is one pure function over a block**, `preselect_alts` in `notebook-editing`, which 4.3 defines
   and its ticket for the commit builds ("From a generation to notes", rule 6). 4.3's commit passes each block of
   a generation through it when the run asks for that, and Preselect Obvious Alts passes each block of a run
   through it. #187 says "first reading" and #191 "most confident reading"; they are two rules, and 4.3 takes
   #191's.
2. **A reading's confidence** is a whole per cent or none ("An alt's readings"). Reading 0 has one only when the
   model listed the text itself among its readings. The popover orders the readings by it and needs nothing else.
3. **A guessed part of a date never arrives with no value from 4.3**: its grammar fills a part the model left open
   from today's date, guessed ("Dates"). A part with no value comes only from the conversion of the Swift app's
   transcriptions (#184, 4.2's ticket 10). The date popover's "–", and its first step from the day the note was
   created, are for those notes.
4. **A generation's commit reaches the open library as a remote change does** ("Writing it"): between saves, with
   every unsaved edit saved first, as a patch that is not an undo step, answering the notes made and the blocks
   changed. The shell applies `CheckPopover` and asks for the count again from that answer. The history is cut at
   a step that names the block the model's next words joined, so an undo of a choice made in that one block may
   be gone after a commit.
5. **The previous text of a continuation is the run's last note as it reads now** ("A request"), read after a save
   when the request is made: a resolved or auto-resolved alt as its text alone, an unresolved alt as the grammar
   writes one. Review does nothing for it but test it.
6. **A recorded provider and the steps of a run are 4.3's** ("Scripts"): `provider answers "<file>"`, the dialog's
   and the strip's buttons to start and continue, and `expect provider request "<file>"`, which reads the request
   a continuation sent. The scene that holds a photo transcription is 4.2's `transcription pages`, `generation
   run` and `generation pages`, with 4.3's `photos` and `paused`. The script of ticket 8 below stands on them.
7. **The transcription dialog is a `Panel`** that `notebook-app` keeps as it keeps the settings pane ("The
   transcription dialog"). That note does not say in words that the panel takes the keyboard's focus from the
   notebook view; this note takes it to, as the settings pane does, so that an open popover closes under it by
   `FocusNotebookView(false)`. Ticket 8 has a script for it.

## What 4.6 is left

Phase 4.6 (#193) leans on 4.5 for four things, each built here and placed there:

- `ShowAltsIn(note)`, for its Show Alts item;
- `PreselectObviousAlts(run)`, for its menu item;
- both popovers with `PopoverUse::ReadOnly`, which show the readings and the parts and leave out every control
  that changes anything, for a press on an annotation in the transcription viewer;
- `notebook-drawing`'s underlines and rectangles for any laid out block, with the look given, so the viewer draws
  a generation's annotations in the unresolved look.

## What the host contract gains

Nothing. A popover is drawn by the app in the app area, `hit_kind` answers with the kinds it has, the pointer takes
the shape `hand` it already has, keys arrive as they do, and no service is asked for. The Mac's two menu items
name actions as #139's do.

## Speed

The budgets of `docs/architecture.md` hold with the mode on, and the mode off costs nothing: no underline is worked
out, no annotation is described and no rectangle is kept.

| What | Budget | Why it should hold |
|---|---|---|
| The work for one keystroke, typing a correction in the mode | 95 in 100 within 3 ms, the budget there is | The plan rounds one stretch out to whole words and reads the sources under it. The count is asked for and not waited for. |
| Scrolling fast with the mode on, through the generated transcription | The budgets there are: at most 12 frames in 100 over 16.7 ms, 24 ms for the app's part, no drift | Underlines are worked out with the layout and only moved in a frame |
| Taking a count in: laying the loaded blocks over the answer and finding the instances, for the commonest word of a run of 2,000 blocks | Provisional: 95 in 100 within 4 ms | One pass over the texts the search index already narrowed. If it does not hold, the read answers texts and sources alone. |
| Going to a stop that is not loaded: the save, the read of its block, the read around it and the frame, the app's part on the test host | Provisional: 95 in 100 within 12 ms, the budget for going to a note | One read of a few rows, then what going to a search hit costs |
| Apply To All over 40 instances, with its read and its save | Provisional: 95 in 100 within 50 ms, the budget for switching notebooks | 4.2 measures the read and the plan; this adds the action around them |
| Preselect Obvious Alts over a run of 180 pages | None: measured and written down, as Select All is | Pressed once for a run |

A provisional budget is set from its first measurement, leaving room above the slowest run, as the others were.
`livetree task large-library` gains the generated transcription the note on generated text measures with, with
alts and dates in its blocks, and `livetree task speed` a measurement for each row.

## Scripts

`docs/design/scripts.md` gains these with the tickets that need them. A block's sources and annotations, and a
transcription in the scene, are written as the note on generated text says ("In scripts"), which 4.2's tickets 2
and 4 build. A scene of this note's scripts, with one page, one run and that note's worked block as a note of the
run:

```
transcription pages 1
generation run
generation pages 1 to 1 starting at 0
  starts note body "June 17th: the quick fox" date 0 to 9 month shown 6 day shown 17 year guessed 2024 alt 15 to 20 unresolved generation 1 15 to 20 reading "quick" reading "quiet" 87 reading "quirk" 10
notes of generation 1
```

and what a script expects after Space on `quiet`, with the clock at 23 November 2026, 00:00:00:

```
expect note 1 blocks body "June 17th: the quiet fox" source 0 to 15 generation 1 at 0 source 20 to 24 generation 1 at 20 date 0 to 9 month shown 6 day shown 17 year guessed 2024 alt 15 to 20 resolved at 2026-11-23 00:00:00.000 generation 1 15 to 20 reading "quick" reading "quiet" 87 reading "quirk" 10
```

| Step or expectation | Meaning |
|---|---|
| `press keys for show or hide alts`, `press keys for next alt` | As for any named action |
| `click button "quick"`, `tap button 2 "quick"` | A press or a tap on a drawn annotation, found by its description |
| `expect button "quick" reads "unresolved"` | An annotation's state, as described; `expect no button "quick"` outside the mode |
| `press key space`, `press key command return` and the other keys | The popover's keys, as for any control |
| `click segment "quiet" in group "Alt Popover"`, `expect button "Apply To All" reads "12"`, `expect stepper "Year" in group "Date Popover" is marked` | The popovers' controls, found by role and label |
| `press button "Later" in stepper "Year"`, `wait 1000 ms`, `release on button "Later" in stepper "Year"` | A stepper's button held and let go |
| `expect popover points at <x> <y> from above`, `from below`, `expect popover points at nothing` | Where the open popover's beak ends and which side of its target it lies on; its rectangle is `expect group "Alt Popover" at ...` |
| `expect underlines drawn <look> <x> <y> <w> by <h>, ...` | The annotations' underlines the last frame drew, in order, each `unresolved`, `auto-resolved`, `resolved`, `date` or `gap`, as one rectangle from its left end to its right, in the app area; `expect no underlines drawn` |
| `preselect obvious alts of generation run <n>` | Applies `PreselectObviousAlts`, since 4.6 places its menu item. Only the test host takes it. |
| `expect note <n> blocks ...` | As the note on generated text has it: a block's sources and annotations as literal words, a date part that was resolved followed by what the generation gave |

- A stored image holds every look of #191's table in one frame, in light and in dark, and `livetree task
  screenshot` gains that frame.
- `ControlsApp` gains the page `popover`: a text of three lines with three pressable stretches, one in each of the
  placings of "Where it lies", and a panel of a fixed size.
- On the script driver the steps are the ones it already takes. The finger steps fail there, as they do now.

## Testing

By #191's testing decisions, through the highest seam that shows each:

- **`notebook-editing`'s test program**: `ResetAlt`, `ResolveGuessedDateParts`, `ResetDate`, `PreselectObviousAlts`
  at 95 and at 94, and the stops of a block, over literal blocks, with each inverse restoring the blocks.
- **`notebook-editor`'s test program**: each action over a fixed notebook, with the model, the changes and the
  asks as literals: every row of "What a choice does", where the keys go after each kind of input, the rule of
  "When a popover closes", and the walk inside the loaded blocks.
- **Storage tests**: `block_stops` kept through put and remove and rebuilt; the read of the next stop's block in
  each note order, across notes, over hidden and deleted notes, by run and going round; the upgrade step.
- **`interface-kit`'s test program and the page `popover`**: the placing rules as literal rectangles, the beak
  kept off the corners, a press outside going through, the stepper held and let go.
- **Scripts on the test host**, under `linux desktop`, `macos desktop` and `ios`: the mode on and off by its key,
  its item and its button, and off after a switch of notebooks; the same edit making an alt in the mode and none
  outside it; the keys of both tables in both ways of being open; typing over an alt the person opened; the stops
  across notes, the loop, a date as a stop and the popover closing after the last; Apply To All's count, the
  instances afterwards and its undo; a part of a date changed, carried and undone, the tick and Reset; a tap that
  opens a popover with no keyboard raised, and a second tap that places the caret.
- **The multi-device harness**: a choice made on A shows on B; a remote change that drops the alt under B's open
  popover closes it; a device without the generations offers no Apply To All.
- **With 4.3's recorded provider**: a later generation arriving uncorrected and the button offered again; the
  previous text of a continuation holding the corrected text.
- **`livetree task end-to-end`** gains turning the mode on, choosing a reading and applying a correction to all,
  with the library's rows afterwards.

## Options weighed

- **The popover private to its control, with no field in the model.** A menu is. But where the keys go, what
  Escape does, whether the toolbar may show and whether an edit keeps the popover open are rules about the
  interface, and ADR 0014 keeps those in `apply`. The model holds which annotation and where the keys go; the
  highlight, which no rule reads, stays with the control.
- **The count worked out after a save that the keystroke waits for.** Simple, and exact. It adds a save's
  millisecond to the first key of every correction, and the budget for a keystroke has less than that to spare.
- **The count from the file alone.** The block being corrected is never saved yet when the question is asked, so
  the file still shows it as an instance.
- **A column on `blocks` for stops.** One table fewer, and `blocks` made again in an upgrade step for a value only
  review reads.
- **Stops found by reading every annotated block of the run.** No table; and the question asked last, "is
  anything left", then costs the most.
- **A calendar for a date, or a menu for each part.** #191 rules the calendar out. A menu of 31 days is taller than
  an iPhone's room, and the kit's menu does not scroll yet.
- **Typing a year's digits into its stepper.** Fast with a keyboard, but with an on-screen keyboard typed text
  goes through the text input document into the note, and a held button reaches any year in a few seconds.
- **An edit for every step of a stepper.** Thirty-nine undo steps and thirty-nine carries over the run's notes to
  change a year once.
- **A press on an alt that first places the caret and opens on release.** It would let a drag of the selection
  start on an alt. Two actions for one press, and the caret flashes in the word before the stretch is selected.
- **A popover that stays at the room's edge when its stretch scrolls away.** It would then take keys for a word
  nobody can see.
- **No beak.** The toolbar has none. But #191 has the popover point at its stretch, and two alts on one line are
  told apart only by it once the keys have gone to the text and nothing is selected.
- **The Show Alts item in the note order's menu.** It is the one menu of the notebook as a whole, but it is
  labelled "Note Order", and 4.6 moves the item beside a note anyway.

## What 4.5 builds from this

Each row is a ticket: a vertical slice, built test first on Linux, that leaves `livetree task verify` passing. A
ticket of 4.2 is named by its number in `docs/design/generated-text.md`, "What 4.2 builds from this". Every ticket
also takes the blockers of its spec (#191: #181 and #187).

| Ticket | What it takes from this note | Blocked by | What it measures |
|---|---|---|---|
| 1. Alts mode and its underlines | The model's mode, `ToggleAltsMode` and its key, the Hide Alts button, the mode ending on a switch of notebooks; corrections made only in the mode; "How annotations are drawn" with the gap mark and the date; annotations described as buttons; the script steps for them and the stored image of every look | 4.2's tickets 2 and 7 | The work for one keystroke typing a correction; scrolling fast with the mode on |
| 2. The kit's popover | `Popover`, the filled path, "Where it lies", words in a `Row`, the page `popover` | none | Nothing: no budget reads it |
| 3. The alt popover | `notebook-alts-mode`; `OpenAnnotation` by press and by tap, `hit_kind` and the pointer's shape; the readings shown; both ways the keys go; "What a choice does"; `ResetAlt`; "When a popover closes", the order of Escape and the toolbar; undo of each | 1, 2 | A press to the frame that shows the popover, within the budget of a key press to its frame |
| 4. Stops | `block_stops` and its upgrade step, the read of the next stop's block, `NextAlt`, `GoToStop`, Return, the walk by run, the loop and the last stop; `ShowAltsIn`, the Note Actions item and the Mac's two menu items | 3; 4.2's ticket 5, with the run in a note's summary | Going to a stop that is not loaded |
| 5. Apply To All | "The count" with the loaded blocks laid over the read, `InstancesCounted` and the popover it opens, the dismissed annotation, `ApplyToAll` and its key, counting again | 3; 4.2's ticket 8 | Taking a count in; Apply To All over 40 instances |
| 6. The date popover | The stepper upright, held and let go; the date popover; `SetDatePart` with the read of the run's dates; `ResolveGuessedDateParts`; `ResetDate`; a date as a stop | 3, 4; 4.2's ticket 9, over the annotation of 19 bytes its ticket 1 stores; 4.1's ticket for the kit's form and its controls | A part changed and carried over 200 notes, against the time 4.2's ticket 9 states |
| 7. Preselect Obvious Alts | The edit over 4.3's `preselect_alts`, the action, the read of a run's blocks that hold a stop, the script step | 4; 4.3's ticket that commits a generation, which builds `preselect_alts` | The edit over a run of 180 pages, written down |
| 8. Review beside a run and across devices | `CheckPopover`; the scripts with 4.3's recorded provider; the scripts on the multi-device harness; the read only use of both popovers for 4.6 | 5, 6; 4.3's tickets for the run and the recorded provider | Nothing new |
| 9. Closing checks | `livetree task end-to-end` and `speed` with their new steps and rows; the Mac and the iPhone, for the owner; the other notes brought in step | 1 to 8 | Every row of "Speed", with each provisional budget set |

Tickets 1 and 2 can be built side by side, and so can 5, 6 and 7 once 4 has landed.

**Rows this note adds to `docs/not-yet.md`**, each by the ticket that leaves the thing out:

| Row | Ticket |
|---|---|
| Apply To All on a device that does not hold the run's generations, until 4.4 | 5 |
| A resolved part of a date carried from a note whose run this device does not know, until 4.4 | 6 |
| A chosen empty reading leaves the spaces on both sides of the stretch | 3 |
| A press on a reading that also moves on, and Return's control for a finger (open question 0009) | 3 |
| A drag of the selection that starts on an annotation, in alts mode | 3 |
| The arrows of the alt popover in view while Apply To All shows on a narrow screen: the row scrolls instead | 5 |
| Typing a part of a date; a stepper for a day that knows its month's length | 6 |
| How many stops are left, shown anywhere | 4 |
| An annotation's rectangle and its popover published to a screen reader, with the rest of "Screen reader support" | 1 |
| A walk that crosses from one generation run to the next | 4 |

**The other notes, brought in step by the ticket that changes what they describe**: `docs/architecture.md` gains
`notebook-alts-mode` in its table, its picture and `layers.toml` (3), and `block_stops` under "Storage" with the
rows of "Speed" (4, 9); `GLOSSARY.md`'s **Interface model** gains the mode and the open popover (1, 3);
`docs/design/controls.md` gains the popover, the order a key is offered in and the stepper's three additions (2,
6); `docs/design/interface-model.md` and `docs/design/sidebars.md` each gain a pointer here, the latter at the
order of Escape and the Note Actions menu (3, 4); `docs/design/storage.md` gains `block_stops` under "Rebuilding"
(4); `docs/design/scripts.md` gains the steps of "Scripts".
