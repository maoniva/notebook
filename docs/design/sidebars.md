# The sidebars

How the app area is divided between the notes sidebar, the notebook view and the info sidebar, how the sidebars
move, what the host does for them, what joins the interface model, and when they fade. Ticket #122 of spec #121
wrote it, before any sidebar code. It makes the choices the tickets after it would otherwise make: #126 and #128
build the desktop's sidebars, #138 the fading, #139 the Mac's part and #140 the iPhone's. Spec #939 gave the sidebars a
new layout: #955 the note list filter button, #956 the notes sidebar controls, #957 search mode, #958 the info sidebar's
controls and #962 opening at a new note. Its other part, ignored words and capitals (#959 to #961), is in
`docs/design/spelling.md` ("Ignored words", "The capitals switch").

It leaves three things to the notes written beside it: the controls inside a sidebar, the keyboard's focus, roles
and the kit's animation types (`docs/design/components.md`), and the tables that keep what this note
says is saved (`docs/design/storage.md`, ticket #124).

`docs/research/old-app-library.md` says how the Swift app behaved, and where it is thin the Swift source was read
(`Sources/Notebook/Chrome` and `Root` in `~/code/notebook`, 22 November 2026). The Swift app is evidence of
behaviour (ADR 0001): where this note keeps one of its numbers it is because the owner asked for the same feel, and
where it departs it says so.

Every length is in pixels of the app area, which do not depend on the screen's density.

## Words this note uses

- **Text column**: the part of the app area the notebook view lays its text in, with the side margin on each side.
  It is the whole app area's width up to the text width in effect, 544 by default, and the side margin twice: 24 with
  a mouse, and with a finger the 4 to 48 a person chooses, or what the platform covers at a side where that is more
  (`docs/design/settings.md`, "How an amount becomes pixels", and `notebook-drawing`'s `TextColumn`).
- **Progress**: how far a sidebar is open, from 0, closed, to 1, open.
- **Chrome**: the sidebars, with their headers, the two buttons that open them, and the window chrome. The
  toolbar is not chrome: its own rules are in `docs/design/toolbar.md`.
- **Arrangement**: which of two ways the three parts are laid out, beside one another on the desktop or as the
  strip on a phone.

## Which crate owns what

| Crate | Owns |
|---|---|
| `interface-kit` | `SidePanelsPlace`, the place of a middle part between a left and a right sidebar: where each lies, how wide, how far open, the spring, the swipe, the drag of an edge, and what it asks of the host's window. `PanesPlace`, the place of panes side by side: their shares, room and shown pane, and the finger's pan between them. The two views those move, `panes` and `side_panels` ("The two views"). It holds no Notebook type, so it says left and right, or names no pane at all, never notes and info. |
| `notebook-notes-sidebar`, new, layer 4 | What the notes sidebar shows: its header, the notebook switcher, search and the note list, built from the kit's controls, each naming an action, and since #334 a function returning the kit's views ("The notes sidebar as views"). |
| `notebook-info-sidebar`, new, layer 4 | What the info sidebar shows: where each note's header sits beside its note, and the header's lines. |
| `notebook-editor` | The fields this note adds to the interface model and the actions that change them. |
| `notebook-app` | Keeps the `SidePanelsPlace`, tells it the room, the time, what is open and the swipe, and saves what a device keeps. |

Both new crates sit in layer 4 beside `notebook-toolbar`: like it they are made of kit controls that name actions,
so they need `interface-kit` and `notebook-editor` from layer 3, and only `notebook-app` uses them.

- **Why the division is the kit's.** Where three parts lie, a spring and a gesture that is locked to one side know
  nothing about notes. In the kit the division has scripts of its own on a small test app, as every kit control
  does, and the tests that give it widths and a time read back rectangles as literals.
- **Why one crate for each sidebar, and not one for both.** The two share no state and no control of their own: the
  notes sidebar is a list, a field and menus, and the info sidebar is headers placed by the notebook view's
  geometry. Two crates build side by side (`docs/architecture.md`, "Build speed"), and neither can reach into the
  other. What they share, the division and the fading, is not theirs.
- **Why not in `notebook-app`.** The shell would then hold the note list's rows and the headers' placing, which are
  rules with literals to test, and it is already the largest crate above the kit.

The side panels' `SidePanelsPlace` is deep in the sense of `mattpocock-skills:codebase-design`: the shell tells it the
room, the time and which sidebars the model has open, and reads three rectangles. The springs, the gesture rules, the
sticky place of the text column and the window requests stay behind that. It is a handle made with the root's values
by `side_panels_place(sizes)` (#606):

```rust
impl SidePanelsPlace {
    /// Starts the panels still, with some already open.
    pub fn start(self, start: &SidePanelsStart, time: HostTime);
    /// The room, sent again whenever any of it changes.
    pub fn lay_out(self, room: SidePanelsRoom, time: HostTime);
    /// Draws the panels' buttons in `theme` from now on, as when the platform's appearance changes.
    pub fn set_theme(self, theme: Theme);
    /// Follows the interface model: a change starts the spring toward it, and asks the host for room.
    pub fn set_open(self, open: OpenSidebars, time: HostTime);
    pub fn advance(self, time: HostTime);
    /// Takes a sideways swipe no scroll view took.
    pub fn take_swipe(self, scroll: &ScrollEvent, line_length: f32, time: HostTime) -> SidePanelsSwipe;
    /// Where each part lies now.
    pub fn places(self) -> SidebarPlaces;
    /// The widths the person set, for saving.
    pub fn widths(self) -> SidebarWidths;
    /// A frame while it moves, the window's least size and its growth.
    pub fn drain_requests(self, requests: &mut Vec<HostRequest>);
}

pub struct SidebarPlaces { pub left: SidebarPlace, pub middle: Rect, pub right: SidebarPlace }
/// `shown` is the part of the app area the sidebar covers now, `content` where its content is laid out, at its
/// whole width, and `progress` how far open it is. A closed sidebar has an empty `shown`.
pub struct SidebarPlace { pub shown: Rect, pub content: Rect, pub progress: f32 }
/// `settled_open` is what a swipe left open as it ended, which the shell applies as an action.
pub struct SidePanelsSwipe { pub taken: bool, pub settled_open: Option<OpenSidebars> }
```

The notes sidebar, its notebook switcher and the sidebars' buttons follow a change of the platform's appearance: the
shell gives each the new theme as it learns of the change (#686). A menu, calendar or dialog open at that moment
keeps the theme it opened with (`docs/not-yet.md`).

**As built.** #126 made the desktop's arrangement a control of the kit, which #606 moved into the side panels view's
`SidePanelsPlace`. #140 made the strip, which shares no state with it, and #336 and #605 made it the kit's panes
view with its `PanesPlace`, which knows no sidebar. Since #567 the strip's panes view takes the finger's pan itself, as
`View::panned_by_finger(may_pan, on_pan_started, on_settled)` (`docs/design/components.md`, "The panes"): the shell
writes whether a pan may start into a property, and hears a pan's start and the pane the strip settles on, with the
lift's time, as actions. Its shift is the kit's animated value (`docs/design/components.md`, "Animation"), kept in a
`PanesPlace` made with the root's values. The shell turns the panes' places into the same `SidebarPlaces` as
`SidePanelsPlace` gives, so the note list and the info sidebar are placed from either the same way. The model's arrangement is set as the model is made, from
`primary_pointer`, by `InterfaceModel::with_sidebar_arrangement`; a change of `primary_pointer` while the app runs is
not followed (`docs/not-yet.md`), so there is no `ArrangeSidebars` action.

## The two views

#336 (spec #308, the component kit) made the two arrangements two views of the kit that know nothing of what they
hold. `notebook-app`'s root shows one of them, as the arrangement is: each takes the notes sidebar's views and the info
sidebar's views, each a component in a scope of its own, and an empty part where the notebook view's leaf shows
through.

- **`panes(place, panes)`**, the strip: panes side by side over the whole app area, each `Pane { name, share, view }`
  as wide as its share of the width, laid out once at its place from the left edge, in a layer of the kind `Pane`. The
  app names its panes, "strip notes sidebar", "strip notebook view" and "strip info sidebar", with the shares 1, 1
  and 0.6. A pan and a settle change only the panes' group offset, the shift of `place`, so a pane that has shown once
  draws nothing again while the strip moves, and its rows keep their keys.
- **`side_panels(place, left, middle, right, on_edge)`**, the desktop: a left and a right panel beside a middle part,
  each laid out at its size from the view's corner and moved to where it lies by its group's offset, in a layer of the
  kind `Pane`. `place` is the `SidePanelsPlace`, whose three rectangles the view reads for each frame, so a sidebar
  sliding open or shut draws nothing again but what newly shows. Each sidebar's fill is a view under its contents, drawn
  at the sidebar's whole width in its own place, so it moves with them. Each sidebar button is its own view beside the
  kit's `side_panels`, inside the root's view named `side panels`; the button's view draws it, takes its press, brings
  it to full strength under the mouse, describes it and, for the notes sidebar's, takes its keys (#562); the chrome fade
  is each drawing view's group opacity, so it draws nothing again. Each sidebar's view takes the pointer over all of the
  sidebar, answers `HitKind::Control` there, so no press in a sidebar reaches the notebook view, and describes the
  sidebar as a group, `Notes Sidebar` or `Info Sidebar`, where it shows (`described_where_shown`). Each sidebar's inner
  edge is a view of `side_panels` over the sidebars that follows the pointer, drags the sidebar's width and sends the
  shell `on_edge` of each event (#606): the resize handle while the edge drags, and the same size just left of the app
  area while it does not, so that it keeps its size and draws nothing again as the sidebar slides (#563).
  `SidePanelsPlace` moves the sidebars, works out the widths from an edge's drag and gives each button its place, and
  the shell keeps the widths for saving and shapes the pointer. The strip's pan is its panes view's (#567), a sideways
  swipe reaches `SidePanelsPlace` from the notebook view's scroll, which its leaf takes (#571), and a mouse's move
  without a press over a desktop sidebar reaches the notebook view's leaf through the kit's hover, which passes over the
  sidebar's views, and over a sidebar pane of the strip the root's news of every pointer; each shapes the pointer from
  the sidebars' places (#573, #580).
- **Each sidebar is laid out in its own coordinates.** The shell gives the sidebars' views their looks with the
  content at the origin and all of it shown, and keeps the place on screen for whether a sidebar shows, its
  descriptions and the scripts. A menu the notes sidebar's header or switcher opens is placed from those own
  coordinates, which are the screen's while the sidebar is open (`docs/not-yet.md`).
- **What backs a pane** is the sidebar's own drawing: on the strip each sidebar fills its pane with the paper.
- **No sidebar has a line at its edge**, beside the notebook view or on the strip, so that the window reads as one sheet
  of paper (#686).

## The desktop: three parts side by side

A host whose `primary_pointer` is a mouse or a pen gets the `Beside` arrangement. Linux gets it from the same code
as the Mac.

| What | Value |
|---|---|
| The notes sidebar's width | 250 at first, from 230 to 400 |
| The info sidebar's width | 230 at first, from 230 to 500 |
| The text column | as wide as the room allows up to 592, and never asked to be under 440 |
| The window's least width | 440, and the width of each open sidebar |
| The window's least height | 360 |
| The resize handle | 16 wide, centred on the sidebar's inner edge, the whole height |
| The header band at the top of each sidebar, which what the sidebar scrolls runs under | 42 high |
| The buttons that open the sidebars | 28 by 26 each |

- **Which are open at a first launch.** The notes sidebar is open and the info sidebar closed. The Swift app opened
  both; one sidebar shows a person their notes without the window having to grow on most screens, and the info
  sidebar is one key away. After that, each is as the device last had it.
- **Each sidebar covers the app area's whole height**, the notes sidebar from the left edge and the info sidebar
  from the right, over the paper and above the notebook view. A sidebar is filled with the paper's colour, so what
  it covers does not show through at its full level.
- **What a sidebar scrolls runs the window's whole height** (#1093), from its top edge to its bottom edge, as the
  notebook view does, with no fade and no strip of paper at either end: the note list's rows, Recently Deleted's and
  the search hits, and the info sidebar's note info headers. It lies behind the buttons at the top, the window's own
  among them, and behind the controls at the foot:
  - **The header band** (`header_band` in the kit) lies over what scrolls and under the buttons. It draws nothing
    (#1154): the buttons at the top have no background, so a row or a note info header under them is seen whole up to
    the window's top edge.
  - **A press in the band** goes to its buttons or nowhere: none reaches a row or a note info header under it, a right
    click included. The band is bare paper to the host, so the Mac's window is moved by it whatever lies under it, and
    the wheel over it scrolls the sidebar.
  - **The controls at the foot** are set off by a fill of their own, the theme's `floating_control_fill`.
- **The buttons** sit at the top of the app area, the notes sidebar's 12 from the left edge and the info sidebar's
  12 from the right, each 12 from the top, and do not move with the sidebars. Where the platform draws the
  window's own buttons over the app area, the host reports their rectangle (`AppArea::window_buttons`, below), and
  both buttons sit level with them, centred on their height, the notes sidebar's 8 to the right of them (#139) and
  the info sidebar's as far from the right edge as the close button is from the left (#688): on the Mac at 87 13, and
  19 from the right. In full screen the window's buttons are gone, the host reports none, and the buttons go back to
  12 from the top and from each edge. Their labels are "Show Notes
  Sidebar" and "Show Info Sidebar", and the sidebars' own are "Notes Sidebar" and "Info Sidebar"; the roles are
  `docs/design/components.md`'s.
- **The window never shrinks by itself.** Closing a sidebar lowers the least width and leaves the window as it is
  (`docs/open-questions/0006-window-width-after-a-sidebar-closes.md`).

### Where the text column lies

`SidePanelsPlace` keeps the text column's left edge, `column_left`, as state, because the rule is about the screen and
not the app area: **a sidebar moves the text only as far as it must.** The column slides clear of an opening
sidebar while the window has room for both, and when it has none the window grows and the text stays where it is
on the screen. Below, W is the app area's width, `left_open` and `right_open` are the set widths of the sidebars
the model has open and 0 for a closed one, and C is the text column's width.

1. **When the app area's width changes by anything but a growth the app asked for**, which includes the first
   layout and a resize by the person: C is `W - left_open - right_open`, at most 592, and `column_left` is the place
   that centres the column in the whole app area, moved as little as it must to lie clear of both open sidebars:
   `clamp((W - C) / 2, left_open, W - right_open - C)`.
2. **When a sidebar opens**, the room it lacks beside the column is `left_open - column_left` for the notes sidebar
   and `right_open - (W - column_left - C)` for the info sidebar.
   - With none lacking, nothing else moves: the sidebar slides in over the paper beside the column.
   - With some lacking and room on the column's other side, the column slides clear: the sidebar's inner edge
     pushes it as it opens, frame by frame, as far as the other sidebar or the area's other edge. Only its place
     changes, so nothing is laid out again.
   - What is still lacking after that, the window has no room for, and the app asks the host for it
     (`GrowWindow`, below): on the sidebar's own side where the host can grow there, so that the text stays where
     it is on the screen, and on the right for the notes sidebar where the host can grow only on the right, where
     the text moves with the column. As the app area widens, `column_left` grows by as much when the room is for
     the notes sidebar and stays when it is for the info sidebar. Until the room arrives the sidebar may cover the
     column's edge.
   - Whatever room is still lacking when the sidebar's spring settles, the host could not give. Then the column
     takes the room there is by rule 1, narrowing below 440 if it must; its text is laid out once at the new width,
     with the viewport anchor's block kept where it was.
   - On a host that cannot grow its window, the column takes its width and place by rule 1 at once as the sidebar
     starts to open, so the text is laid out once, before the sidebar covers it.
3. **When a sidebar closes**, nothing else moves. The column keeps its width and its place until rule 1 next
   applies.
4. **While an edge is dragged**, the sidebar's width is the pointer's distance from the sidebar's outer edge, less
   where in the handle it was pressed, kept within the sidebar's limits. The column is pushed aside when the edge
   reaches it. When the column has nowhere left to go, the app asks the host to grow the window on the far side
   from the sidebar, at once, by what is lacking; the far side, because then the pointer and the edge under it stay
   together in the app area. The width follows as the room arrives, and the width it then has is the one kept. A
   drag of the info sidebar's edge therefore asks for growth on the left, and only of a host that can grow there.
   Where the host cannot grow, the drag narrows the column down to 440 and widens the sidebar no further.

The text width follows C: `C - 48`, at least 1. It changes only under rules 1 and 2, never frame by frame while a
sidebar moves, so a sidebar's motion never lays the notebook out again more than once.

What else reads the column: the toolbar floats within the room between the two sidebars as they are shown, the
new note control and the note separators are drawn in the column, and the paper covers the whole app area.

### A sidebar as it is drawn

A sidebar's content is laid out once, at its whole set width, whatever its progress. What shows is clipped:

- **The notes sidebar** shows the strip from the left edge that is `width × progress` wide, with the content's
  right edge at the strip's right edge, so the content slides in from beyond the left edge.
- **The info sidebar** shows the strip to the right edge that is `width × progress` wide, with the content's left
  edge at the strip's left edge, so it slides in from beyond the right edge.
- The resize handle takes presses only while progress is above 0.99, even while the sidebar's chrome is hidden
  (`docs/not-yet.md`), and the pointer over it takes the shape `PointerShape::ResizeSideways`.
- A sidebar that is closed and settled builds nothing: no rows, no headers, no reads from storage.

### The notes sidebar as views

Rewritten by #334 (spec #308, the component kit). `notebook-notes-sidebar`'s `notes_sidebar_beside(props)`, or
`notes_sidebar_on_strip(props)` on a phone's strip, so that neither mounts views only the other shows, is a function
that returns the kit's views (`docs/design/components.md`). `notebook-app` sets it up once, in its root's scope,
between the notebook view's leaf and the sidebars under it and the toolbar, the keyboard's focus ring, the menus and
the dialogs over it. The sections below say what each part shows; this one says how it is built.

- **What it holds**, in the order it draws: the paper that backs it on a phone's strip; the note list, which is the
  kit's list of rows by key with four lists of which one shows, the notebook's notes or the notes found, each for a
  mouse or a finger; the header band beside the notebook view, or the paper the list fades into at its foot on the
  strip, and the notes sidebar controls over it; and the Note List Filter button, which draws its own circle under it
  on the strip. The whole fades with the chrome through its group numbers.
- **Its props**, `NotesSidebarProps`: reactive values that `notebook-app` stamps after each action, event and frame's
  advance; the derived values it makes from such values, which are the looks (`NotesSidebarLook`, with the note list
  filter button, whether it sits in a circle, whether the note list shows Recently Deleted, whether the note list
  filter menu is open, the notes sidebar controls, the opacity and the strip's paper;
  `SwitcherLook`; `NoteListLook`) and the note list's rows; its marked, revealed and gliding rows, its scrolled place
  and the search text; the search's worker value; and plain functions that make the actions its presses, row actions
  and edits send.
- **The search field** is the kit's text field following the interface model's search text
  (`text_field_following`), with the magnifying glass, the placeholder "Search" and a clear button while it holds
  text. It is there only in search mode ("The notes sidebar controls"). Each edit sends the field's text, which the
  shell applies as `Search`. Escape empties the search, or leaves search mode while it is empty. When an action leaves
  search mode, as New Note does, the focus goes from the field or its Close Search button to the notebook view.
- **The search** is a worker value, made by `notebook-app` in the root's scope with `worker_on`, whose inputs are the
  search text, the current notebook, the note order, and a count the shell raises when the notes may have changed
  under the search, such as after a save. Its request waits until the shell, after the next stamp, sends the
  library's search to the storage thread (ADR 0008); when the reply comes the shell answers the request with the
  notes found in the note order, each with its note preview, its snippet and the place of its hit. The note list
  shows exactly the rows the worker value holds: its answer once ready, and while a newer request is pending the
  rows it held, so typing never waits for the search and the list keeps its last rows until the answer comes. An
  answer to a request a newer one overtook is dropped. An empty search text is answered at once with no search, and
  the list shows the notebook's notes.
- **Described** inside the group "Notes Sidebar", which the shell describes with the sidebar. The focus goes
  from the note list filter button to the note list and then to the controls from the leading side: the search button,
  or the search field in its place, the notebook switcher and New Note, or Close Search in its place. The kit's
  keyboard focus finds its stops and their order in what the views describe (#529), and the shell keeps no focus of
  its own: it follows the kit's through `ViewsSeen::focus`, such as after a press on the search field (#526).
- **Text input.** The search field holds its own text input document, which the kit lends the host while the field
  has the focus. The shell starts the notebook view's text input only while the notebook view has the focus. As the
  focus goes from the notebook view to the search field the shell sends no stop, since the field's start, which goes
  first, replaces the session. A dialog is a kit overlay: while one with a field shows, the
  shell hands the text input to the dialog's field, and while one without a field shows, it stops the text input.
- **What stays the shell's.** Where each part lies, the note list's rows, the easing of the controls and which menu or
  dialog is open. The menus the note list filter button, a row and the notebook switcher open, and the notebook and
  note dialogs, are kit overlays of their openers (#339), so each closes when its opener goes. Rename Notebook, Delete
  Notebook and Delete All close too once the notebook they ask about is no longer the current notebook, as when
  another device deletes it, so an answer never falls on the notebook that is current in its place (#1096). The views
  lay out at whole pixels, so each part lies at the whole pixel nearest the place the shell gives it.

### The header

Built by #135 in `notebook-notes-sidebar` as `NotesSidebarHeader`, in the header band at the top of the notes
sidebar. Since #334 `NotesSidebarHeader` places its button and holds the note list filter menu, and the button is a view
that draws the kit's header button, takes its press and describes it. Since #956 it is alone there, but for the
platform's and the sidebars' own buttons:

- **A Note List Filter button** at its trailing end (#131, #955), 8 in from the sidebar's inner edge, at the same height
  as the button that opens the sidebar, so 12 from the top, or level with the window's own buttons where the platform
  draws them. It is drawn as the kit's header button (`HeaderButtonDrawing`, `docs/design/components.md`, "A header
  button"), 28 by 26, showing three lines each shorter than the one above, described as `menu button "Note List
  Filter"`, expanded while its menu is open, and filled with the on fill and described as on while the note list shows
  Recently Deleted. It is part of the sidebar's content, so it slides in and out with it and takes presses only where
  it shows.
- **The note list filter menu**, labelled "Note List Filter", opens below that button by a press, or by Return, Space,
  Down or Up while it has the keyboard's focus. It reads the same whatever the note list shows: Written, Created and
  Edited with a tick at the note order in use, a section line, then Recently Deleted, ticked while it shows.
  Only while it shows and holds any note, a section line and Delete All…, destructive, follow. Choosing a note order
  sends `SetNoteOrder` and leaves what the note list shows as it is; Recently Deleted sends `ShowRecentlyDeleted`, or
  `ShowNotes` while it is ticked.

### The note list

Built by #127 in `notebook-notes-sidebar` as `NoteList`, on the kit's list (`docs/design/components.md`, "The list"). Since
#334 `NoteList` works out the rows and the places, and the views of `note_list` draw them and take their presses:

- **Where it lies.** Over the whole sidebar, from the window's top to its bottom, with its first row 4 below the header
  band at the list's start, so 46 down. Its rows scroll under the band and under the notes sidebar controls, and its
  last row can be scrolled to end 24 above the controls (`NOTE_LIST_ROOM_ABOVE_CONTROLS`), a search's last hit too. An
  empty notebook shows "No Notes" over "Press ⌘N to create one" (Ctrl+N under `ControlKey`), centred in the sidebar. A
  search that finds nothing shows "No Matches" in the same place, in the first line's type, as the Swift app did.
- **A row** reads the note preview, or "New Note" for a blank note, over the date of the note order: the created
  time under Written and Created, and the modified time under Edited, each as the time if it is today, "Nov 22" if
  it is this year, and "Nov 22, 2025" otherwise, counted in the person's time zone (`docs/design/settings.md`,
  "Dates"); under Written, a note with a written day shows that day, as "Nov 22" or "Nov 22, 2025", even when it is
  today. A row's key is a hash of its note's id, so its `ControlId` stays the same wherever the row is.
- **The marked row** is the row of the note being read, worked out each frame and after each event (#1083):
  - **The note the person went to**: by a press on its row, by opening a search hit, or by acting at the selection head
    in it, which is a click, a move or an extending of the selection, an edit there, or a format turned on or off for
    what is typed next. A selection that reaches over several notes goes to its head's, a dragged one as the button is
    let go too; letting go of a click that dragged nothing goes nowhere. So using the caret's note again after a scroll
    marks it again. Typing that is refused, as over a note date selected alone, goes to no note. An action by its name
    or its key goes there only when it did something and the viewport shows some of the note's text afterwards, since a
    few, such as selecting the whole note, bring nothing into view (`Action::goes_to_note_of_selection_head`). A paste
    goes there as the text arrives from the clipboard, and nowhere when there is nothing to put in. The note gone to
    stays the note being read until the person scrolls the notebook view, also when they only push it on past its end,
    and though the notebook cannot scroll its text to the top. A push past the start moves nothing and leaves it, since
    the note at the start can be reached by scrolling. What the app does by itself goes to no note and scrolls nothing
    in this sense: a reveal, a resize, a change of a setting, a correction of typed text, the caret placed at launch and
    the one moved out of a note another device deleted. The new note it opens after a time away is gone to, as one the
    person makes is.
  - **Otherwise the note the viewport is at**: the first note whose blocks end below the reading line
    (`NotebookView::note_at_reading_line`). The reading line is the top of the viewport, so that a note is read until
    its last line has left. Where the notes at the end are too short for the last one to be read there, the line goes
    evenly down the viewport over the last viewport height of scrolling, or over all there is where that is less, and
    reaches the last note's last line at the end. So the last note is the one being read at the notebook's end, and
    scrolling up from there crosses every note in turn, as far as pixels allow: a notebook that scrolls by fewer pixels
    than its last screen holds notes, being barely taller than the viewport, passes some over. Where the whole notebook
    shows and nothing scrolls, it is the last note.

  The viewport anchor stays the block at the viewport's top, for layout and saving alone. When the marked row changes
  the list reveals it over 180 ms; the first marking, as the sidebar opens, reveals it at once. The info sidebar names
  no note as the one being read: it shows the header of every note in view, level with its text, so that of the marked
  note is among them once its text is in view.
- **The row a menu was opened on** has an outline while the menu shows (#1095), so that the person sees which note the
  menu is for: the marked row's rounded rectangle, with no fill (`docs/design/components.md`, "The list"). It is there on
  the desktop, over the kit's menu and the platform's alike, on rows of the notebook's notes, of search hits and of
  Recently Deleted. The marked row keeps its fill under it, and the menu marks no other row and opens no note. It stays
  on its note as the list changes under the open menu, and goes with a row that goes. It goes as the menu closes, but
  for an item that opens a dialog over the row, such as Delete, where it stays until the dialog closes; a dialog that
  a row's button in Recently Deleted opened brings none. With a finger's sizes no row has it.
- **On the iPhone a held row lifts instead** (#1092), as in iOS's own apps, on rows of the notebook's notes, of search
  hits and of Recently Deleted. iOS raises the row over the dimmed list, with the marked row's rounded corners
  (`list_marked_corner_radius`) and a shadow, and opens the menu beside it. The lifted row is what the list showed, over
  the paper or, for the marked row, over its fill, and its place in the list is empty until it is back. It goes back as
  the menu closes: by a tap anywhere, the lifted row too, by a choice, or as the app goes to the background. The list
  shows it again at once, under what iOS still shows of it and under what a choice opens, such as Delete's dialog. A row whose note goes while its menu
  is open closes the menu and does not come back. Swiping the row, scrolling the list and panning the strip from a row
  are as they were, and a finger that began one of them lifts nothing.
- **A press on a row** sends `GoToNote` for its note. The note list takes the wheel and its scroller's moves over
  it, and a press on a row, before the sidebars and the notebook view.
- **Going to a note shows as much of it as fits** between what the platform covers at the top and at the foot (#1084;
  `docs/design/settings.md`, "Note spacing", has the rule), in every way of going to one. When the loaded blocks end inside the note's first screen, the app reads on and waits for the
  blocks, since it cannot tell from an estimated note height whether the note fits.
- **A new note's row glides into its place** (#135): a note a patch puts in the notebook, as New Note and an undo
  that brings a note back do, has its row start one row's pitch below its place and rise into it over 180 ms,
  easing out as a cubic (`View::glided_row`; its fade in is in `docs/not-yet.md`).

### Blank notes

Built by #135. Since #952 a note a person emptied stays, so that Undo can always bring its text back (#742), and since
#953 an untouched note is neither saved nor synced:

- **An untouched note is a blank note that never held anything but whitespace.** The open library keeps which notes
  are untouched, in memory (`OpenLibrary::note_is_untouched`): each blank note New Note makes, and the one a notebook
  with no note gets, until an edit puts text in it, whether typed or pasted. Deleting that text or undoing it does not
  make the note untouched again. A blank note read from the library file is not untouched: it held text once, or was
  saved before #953, so it stays.
- **No save holds an untouched note**, so nothing of it reaches the library file or the server, and nothing is left of
  it when the app closes. The open library keeps its blocks in memory and puts them among those each read gives
  (`put_blocks_not_stored_among_loaded`), so it is there when its place is read again. The first edit that puts text in
  it makes the note and each of its blocks unsaved, created at the time of that edit, since that is when the person began
  it, however long the blank note was there, and with any written day it had. Until then its row and the info sidebar
  read the time the blank note was made. A viewport anchor in an untouched note is not saved either, so the app opens
  again at the one saved before it.
  No edit moves a block from a saved note to an untouched one: an edit across notes leaves each block in its note, and
  two notes are never joined. So a save never has to take a saved block out for an untouched note's sake.
- **The first note of an empty library or notebook is untouched too.** The notebook is saved with no note, and gets
  another blank one each time it is opened until text is put in it.
- **New Note goes to an untouched note the notebook already ends with** in place of making another. After a last note
  the person emptied, it makes a new one. The New Note button and the keys are one path.
- **An untouched note vanishes when the person leaves it.** After any action that moves the selection out of a note into
  another with no edit but making a note, such as a press, a key that moves the caret, `GoToNote`, or a Redo that brings
  a note back, the interface model looks at the note it left. When that note is untouched, no edit changed it together
  with another note and its blocks are all loaded, it gives back `ContentChange::RemoveUntouchedNote` with an edit that
  removes the note. The note goes for good from the note list and the notebook view, never through Recently Deleted
  (`docs/design/storage.md`, "Deleted notes"), and with no undo step. A note stays when the move out of it reads blocks
  in place of the loaded ones, since its own are no longer loaded once the caret has left (`docs/not-yet.md`). Removing
  it there means planning the removal before the read, when the caret has no place to go to yet, and telling the undo
  steps after the read where it went. A note also stays when the selection is back in it by the time it would go, as
  when the same Undo puts the caret there again, since the caret would be left in a note that is gone (#694).
- **A note a person emptied stays** until they delete it, is saved as any note is, and keeps its undo steps.
- **A notebook's only note stays** while untouched, since the selection has no other note to go to.
- **The undo steps of an untouched note go with it** (`UndoSteps::leave_untouched_note`, #692), the step that made it
  among them. Every other step stays, so Undo after an untouched note vanishes goes on to the step before them.
- **An edit across an untouched note and another keeps the note when it is left** (`OpenLibrary::note_goes_when_left`),
  such as one that makes list items of both or deletes from one into the other. Were the note to go when it is left,
  that edit's undo step would go with it, with each older step that meets it, and text of the other note could not be
  brought back (#952). It is still untouched, so New Note goes to it when it is the last, no save holds it, and it goes
  when the app closes. What the edit did to the other note is saved without it, and so is what Undo and Redo of the
  edit do: Undo gives the other note its blocks back in the library file, and changes the untouched one in memory alone.
- **Leaving the notebook, moving and copying.** Opening another notebook lets the untouched notes go. Move to Notebook
  lets one go for good, as leaving it does, since the notebook it would go to is kept in the library file alone.
  Duplicate and Copy to Notebook make nothing of one, though the note's menu still offers all three (`docs/not-yet.md`).
- **Redo stays.** When something was undone in the note, such as spaces typed in it, one Redo brings the note back with
  the first step undone there. A note made and left with nothing typed in it leaves no step, and what could be redone
  before it was made can be redone again.
- **Scrolled away.** The Swift app also removed a blank note that held the caret once it was scrolled wholly out of
  view for 150 ms while the text had no keyboard focus. That is not built yet (`docs/not-yet.md`).

### Deleting and Recently Deleted

Built by #133, as the Swift app did (`docs/research/old-app-library.md`, "Delete, restore and purge"):

- **Where a note is deleted from.** A secondary press on a row of the note list, or a finger held on it, opens its
  menu, the `NoteRowMenu` of `notebook-notes-sidebar`, at the point: Delete on a note's row; Restore and Delete
  Permanently… on a row of Recently Deleted. A row of the notebook's notes has no button of its own, under the mouse or
  away from it: the × it had there went, and its room to the row's words, at the owner's word (#1095). A note header's
  Note Actions menu in the info sidebar (#132) holds Delete Note too. A row asks `NoteListAsk::Delete(note)` of the
  app; Note Actions asks the same question in a dialog of its own, in the info sidebar.
- **Asking first.** A note that holds text asks first, in a dialog over the note's row, a `NotesSidebarDialog` of
  `notebook-notes-sidebar`: “Delete “<note preview>”?”, "You can restore it from Recently Deleted.", Cancel and a
  destructive Delete, with the focus on Cancel. A blank note is deleted at once, without asking, and for good, as an
  untouched note left behind is (above): there is nothing in it to restore.
- **What deleting does.** The note leaves the notebook's notes, the loaded blocks and the notebook view at once, and the
  app saves at once, so the note leaves the file's reads
  before any later read is sent. When the selection is in the note, the caret goes first to the start of the next
  note, or the note before it when it is the last, as `GoToNote` goes. On a phone's strip the note list stays showing
  when the note was deleted there, and so it does through Undo and Redo, with the keyboard down
  (`GoFromNoteTakenOut`, #1085). A notebook's only note that holds text is
  deleted and the notebook gets a blank note for the caret, as an empty one does, with no undo step for it; its only
  note that is blank stays, as an untouched one does when it is left.
- **Deleting a note is an undo step** of its own (#693), wherever it was deleted from. Undo takes the note out of
  Recently Deleted, back to where the note order places it, with its id, its blocks, its dates and the selection from
  before, and Redo deletes it again. The undo steps of the note's text stay, since its blocks come back as they were, so
  a second Undo goes on to them. The open library keeps the note's summary for Undo (`OpenLibrary::undo_note_deletion`).
  The note list goes on showing what it showed. Undo works with the keyboard's focus on the note list too ("Undo and
  Redo off the notebook view" in `docs/design/interface-model.md`). The blank note a notebook got in place of its only
  note vanishes, while untouched, when Undo brings that note back, and Redo gives it another. Deleting a blank note is
  no step, and the undo steps that need it go as when a note is deleted permanently (below), since there is nothing in
  it to bring back. Deleting a note when there is no selection before or after it is no step either; no way to reach
  that is known (`docs/not-yet.md`).
- **Recently Deleted is a mode of the note list**, the interface model's `NoteListShows`, turned on and off by the
  tick at Recently Deleted in the note list filter menu ("The header"). Entering it saves what is unsaved and reads
  the notebook's deleted notes, waiting for storage (`OpenLibrary::read_deleted_notes`); the open library keeps that
  list in step with every note deleted, restored or deleted for good after it, and lets go of it when the notebook is
  switched. Its rows are the deleted notes in the note order, each reading the date of that order, with two actions
  that always show: Restore, an arrow turning back, and Delete Permanently, a trash can in the destructive colour. A
  press on a row itself does nothing. Nothing is marked. An empty Recently Deleted reads "No Recently Deleted Notes",
  and nothing counts them.
- **Leaving it.** Besides the tick, `SwitchNotebook`, `NewNote` and opening search go back to the notes. Choosing a note order
  does not.
- **Restoring** puts the note back among the notebook's notes where the note order places it, with its id, its blocks
  and its saved heights as they were, keeping the loaded blocks one run beside the block on screen, then goes back to
  the notes and goes to the note as `GoToNote` does; its row glides in. The undo step that deleted it goes, since there
  is nothing left for it to undo (`UndoSteps::forget_note_deletion`), and every other step stays, those of the note's
  text among them.
- **Deleting permanently** asks first, “Permanently Delete “<note preview>”?” or "Permanently Delete All?", with "This
  cannot be undone.", Cancel and a destructive Delete Permanently or Delete All, and removes the note's row, blocks and
  heights at the next save, which is at once. The undo steps that need the note go, its deletion among them, with each
  that meets a step let go of: both changed the same block, one puts a block where the other left one, or one added or
  removed a note the other changed. A step whose Undo would leave a note with no block goes too
  (`UndoSteps::forget_note`); every other stays. Neither restoring nor deleting permanently is an undo step.


### Moving, copying and duplicating

Built by #134, as the Swift app did (`docs/research/old-app-library.md`, "Move, copy, duplicate"), with the storage
that `docs/design/storage.md` gives it ("Moving, copying and duplicating a note"):

- **The row's menu** on a row of the notebook's notes holds Move to Notebook and Copy to Notebook, each a submenu
  of every other notebook by name, then Duplicate and Delete. With one notebook the two submenus are missing.
- **Moving** takes the note out of the notebook as deleting does, with the undo steps that need it and no others
  (`UndoSteps::forget_note`), and the person stays in this
  notebook: when the selection is in the note, the caret goes to the start of the note that took its place, and on a
  phone's strip the note list stays showing as it does for a deletion. The
  note keeps its id, its blocks and its created, modified and written times, and stands in the other notebook where
  the note order places it. A notebook whose only note is moved gets a blank note for the caret;
  its only note that is blank stays, as it does when it is deleted.
- **Copying** leaves the note and the person where they are and makes a note like it in the other notebook, with
  new ids for the note and each block. The app saves what is unsaved, reads the whole note, waiting for storage,
  and saves the copy at once.
- **Duplicating** is copying into this notebook; the app then goes to the copy as `GoToNote` does, and its row
  glides in marked.
- None of the three is an undo step.

### Opening a search hit

Built by #137, as the Swift app did (`docs/research/old-app-library.md`, "Opening a hit"):

- **A press on a hit's row**, or Return on it, sends `OpenSearchHit` with the hit's block, its place in its note
  and its first found word. The search text stays in the field, the note list keeps showing the hits, and the keyboard's
  focus stays where it was, as for `GoToNote`.
- **The block is read first** when it is not loaded: storage gives each hit its block's place in the note, and the
  app reads around that place, a screen of blocks before it and two after, as a read at a far place does, in place
  of the loaded blocks.
- **The block's top lands a third of the way down the viewport**, the viewport height divided by 3 in whole pixels,
  as the Swift app's top margin of a third did: the app sets the viewport anchor on the block there, and the notebook
  view's ends stop it where a block near the start or the end cannot go so far. The first found word in the block is
  selected; a hit whose words cannot be told apart in its block gives a caret at the block's start.
- **The found word is marked** by a fill behind its text, under the selection, in the system's yellow at 0.35 over the
  paper and 1 wider on each side than the text, as the Swift app filled it on the iPhone: `(255, 237, 164)` in light
  and `(101, 87, 15)` in dark. The mark is the shell's: it holds the block and the range, and lets go of them when
  the search text changes, as the ticket asks, and when an edit puts that block, whose range would then be stale.
- **Where it differs from the Swift app.** The Swift app let go of the mark as soon as the selection left the found word
  or the person scrolled, and drew it only on the iPhone while the text view had no focus; on the Mac the selection
  alone showed the hit. Here the mark shows on every platform until the search text changes, as ticket #137 asks.
  The Swift app rounded the mark's corners by 3; the kit's fills are square, so the mark is too.

### The notebook switcher

Built by #129 in `notebook-notes-sidebar` as `NotebookSwitcher`, the first user of the kit's menu:

- **Where it lies.** In the middle of the notes sidebar controls (below), which give its place. It keeps one size
  whatever it says, and has their look.
- **What it shows.** The current notebook's name alone (#1098), from 14 in and in the middle of its height, and two
  chevrons at its trailing end. The name is 13 on the desktop and 15 on the phone, weight 600, cut with an ellipsis to
  its room. It says no count, also not of the deleted notes while the note list shows Recently Deleted. The Swift app
  showed a book before the name, which is left out: the name says which notebook it is.
- **Described** as a `MenuButton` labelled with the name, with no value, `Expanded` while its menu is open,
  inside the group "Notes Sidebar". It is there only outside search mode.
- **Its menu** opens from it, above it since there is no room below, labelled with the name, and lists every notebook by
  name without regard to case, each a `MenuItem` labelled with its name, the current one checked. Its count of notes is
  its second line, "No notes", "1 note" or "<n> notes", which a screen reader reads after the name. A press of a mouse on
  it, or a finger lifted from it or, where the platform shows the menus, resting on it for 150 ms, opens the menu, as do
  Return, Space, Down and Up while it has the keyboard's focus.
  Choosing another notebook sends `SwitchNotebook`. A section line follows the notebooks, then New Notebook…, Rename
  Notebook… and, while there is more than one notebook, Delete Notebook…, each opening its dialog (#130, below).
- **On the iPhone the three are a row of buttons** (#1105) at the menu's top, with a line between them and the notebooks:
  New under a plus sign, Rename under a pencil and Delete under a trash can, in the platform's destructive look. Delete
  is greyed while there is one notebook, so that the row keeps its three. VoiceOver reads New Notebook, Rename Notebook
  and Delete Notebook. The switcher says once what the three are, each an item with a picture and a `MenuButton`, and
  the host's `menus` decides between the row and the list.
- **The counts in the menu** (#1098) are of the notes each notebook's note list shows, so never of Recently Deleted. An
  untouched note counts in the open notebook, as its row shows there, and in no other, since it is let go of as the
  person leaves. They are worked out from what the open library holds in memory (`OpenLibrary::notebooks`): the open
  notebook's from its notes, and the others' from the last read of the notebooks, which each switch and each change
  from another device makes anew, with a note moved or copied to a notebook added as it goes, also while it is unsaved.
  So opening the menu reads nothing from storage. An open menu keeps the counts it opened with, whoever draws it: the
  platform's cannot be told of new ones, and the kit's does as the platform's.
- **The notebook dialogs** (#130) are the kit's dialog, shown as an overlay of the notebook switcher from the
  `NotesSidebarDialog` of `notebook-notes-sidebar` that the shell keeps while one is open (#339). New Notebook… and
  Rename Notebook… hold a field labelled "Name", Rename's starting with the current name selected; Create or Rename is
  disabled while the name is not allowed, and the field's problem line says why once the name was changed or Return
  was pressed: "A notebook needs a name." or "There is already a notebook named “Work”." The rule is
  `notebook-model`'s `notebook_name`: the name is what was typed without the whitespace around it, refused when empty
  or when another notebook has it in any case (`docs/design/storage.md`, `notebooks`). The Swift app also refused a
  leading dot, a slash, a colon and its export folder's name, which kept a notebook usable as a folder of files; a
  notebook here is no folder, so none is kept. Delete Notebook… is titled “Delete “Work”?”, says how many notes go
  with it, for good, counting its notes in Recently Deleted, which go too (the app saves and reads them, waiting for
  storage, as showing Recently Deleted does), and starts with the focus on Cancel.
- **Switching** saves what is unsaved, reads the other notebook as at launch, waiting for storage, and opens the
  notebook view on it before the next frame, with the caret placed as at launch and the note list's marked row
  revealed at once. The undo steps of the notebook left are let go of. The current notebook is a field of the
  interface model, `Option<NotebookId>` until the read at launch names it, and is kept in `saved_choices`.

### The notes sidebar controls

Built by #956 (spec #939). Three controls float over the notes sidebar's foot, views of `notebook-notes-sidebar`
(`notes_sidebar_controls`) over the note list, which fade with the sidebar's chrome: the round search button at the
leading side, the notebook switcher and the round New Note button at the trailing side. `NotesSidebarControls` works out
their places from the sidebar's content, and the switcher takes the width the two buttons leave:

| What | With a finger | With a mouse or a pen |
|---|---|---|
| Their height, and the width of a round button | 46 | 36 |
| Between two controls | 12 | 8 |
| From the sidebar's sides | 16 | 16 |
| Above the foot, or what the platform covers of it | 14 | 10 |
| Above an on-screen keyboard | 12 | none shows |

- **Why 36 on the desktop**, where the info sidebar's are 28: the switcher held two lines, the notebook's name over
  its count, when #956 chose it, and the three are one height. Whether they go to 28 now is
  put off (`docs/open-questions/0031-height-of-the-notes-sidebar-controls-on-the-desktop.md`).
- **They look alike**, each with the shadow of a bar round a see-through fill and no hairline (`draw_floating_glass`;
  `docs/design/components.md`, "A floating control").
  The fill is a bar's, at 98% in place of 92%, since the rows under them are not faded and at 92% showed through the
  words of the switcher and the search field. The search
  button, New Note and Close Search are the kit's floating controls (`FloatingControlDrawing`), with the held fill
  while pressed. The notebook switcher is a capsule that draws itself (`SwitcherLook`), with the held fill while
  a finger presses it and the on fill while its menu is open, and the grown search field is the kit's text field, in a
  capsule.
- **They take every press on them**, a right click too, so a note row under one opens no menu through it.
- **The note list's rows show beside, between and under them**, and their own fill sets them off. Beside the notebook
  view the rows run on to the window's bottom with no fade. On a phone's strip they fade at the screen's bottom ("The
  iPhone: a strip of three", "The edges").
- **Search mode.** A press on the search button, or `StartSearch`, turns it on. The button grows into the search field
  over 250 ms, easing out as a cubic, until it ends where the switcher ended. The switcher is squeezed and fades out in
  front of it, and New Note's + turns by 45° into the X of Close Search. Close Search, Escape in an empty field, New
  Note, Recently Deleted and a change of notebook leave it, which empties the search text and plays the same back. With
  reduced motion both are at once there. The x in the field empties it and keeps the focus in it, and opening a search
  hit or closing the sidebar leaves the mode, the text and the hits as they were (#957).
- **Leaving search shows the current note's row** (#957), scrolled into view if it is not, wherever the list was left
  and whichever way search was left but two: a finger's scroll, and Recently Deleted, whose list marks no row.
- **A finger's scroll of the note list lowers the keyboard** (#957), as its first drag moves the list: the focus goes from
  the search field to the notebook view, whose text input asks for no keyboard. With search text the mode and the hits
  stay. With none the scroll leaves search, and then the list stays under the finger rather than going to the current
  note's row. A mouse or a trackpad on the desktop scrolls the list and changes nothing of the search, and neither does
  a scroll while a dialog or the settings pane is open.
- **Nothing over the field counts the search hits** (#1100), as the owner asked. Each hit is described with its place
  among them and their number (`docs/design/components.md`, "Describing"), so a screen reader can tell the number from
  the list once a host publishes the descriptions ("What publishing them would need" there). A search that finds nothing
  shows "No Matches" in the list.
- **While the sidebar is put away** nothing of them moves, so it comes back with them where they go.
- **They move with the on-screen keyboard** (#1090), with no easing of their own: in each frame they stand 12 above
  where the host says its top is, from where it reaches them at their place over the foot, as it rises, changes its
  height and sinks. The iOS host says where the keyboard will be when the frame is shown (`docs/design/host-contract.md`,
  "Settled by the iOS editor", "The keyboard"). The search button goes on growing into the field meanwhile.
- **The note list's last rows move with them.** At rest at its end, the list keeps its last row clear of them as the
  keyboard rises. Away from its end it stays where it is, and so does a list short enough to stand at its start: moving
  it would take its first rows out of sight, and a drag brings its last ones up.

## The motion

- **The spring.** A change of what is open moves progress on a spring of mass 1 with a response of 320 ms, damped
  to 85% of what would stop it overshooting: the kit's `SpringValue` with `Theme::panel_spring`
  (`docs/design/components.md`, "Animation"). It carries on from the progress and the speed it has when its goal
  changes, so a sidebar toggled while it moves turns round smoothly, and it has settled once the sidebar's edge is
  still within half a pixel of its goal, about 0.4 s after it set off from rest. Progress is kept within 0 and 1,
  so the half a percent the spring overshoots is not drawn.
- **With `Preferences::reduce_motion`** progress goes to its goal at once.
- **Frames.** `SidePanelsPlace` asks for a frame while a spring runs and for none once it settles.

### A sideways swipe on a trackpad

A swipe arrives as `ScrollEvent`s that no scroll view took (the host's part is below). The side panels are the last to be
offered a scroll event, after every scroll view, and take only these. Below, travel is how far the fingers moved
to the right, which is the event's `delta.x` negated.

- **Claiming.** From `FingerStart` it adds up the travel along both axes and decides once, as soon as either sum
  passes 8: the gesture is a swipe when the sideways sum is more than 1.2 times the up-and-down sum. Until it
  decides it moves nothing, and a gesture that is not a swipe is left alone to its end.
- **Locked to one sidebar.** As the swipe is claimed, if its travel would close a sidebar that shows at all, travel
  to the right the info sidebar and to the left the notes sidebar, the swipe is locked to that sidebar: only its
  progress changes until the fingers lift, by the travel over its width, within 0 and 1. Otherwise the swipe is
  free: travel to the right opens the notes sidebar and to the left the info sidebar, and travel back closes the
  one it opened and, once that is shut, carries on into opening the other.
- **Letting go.** At `FingerEnd` each sidebar that is part way goes to open when the last event's travel was more
  than 3 towards opening it, to closed when more than 3 towards closing it, and otherwise to whichever is nearer,
  open from one half. `SidePanelsPlace` gives that as `settled_open`, the shell applies it as the action `SettleSidebars`,
  and the spring and the request for room follow as for any change. No room is asked for while the fingers are
  down.
- **As built (#139)**, `SidePanelsPlace::take_swipe` takes these, with the wheel's line length, and the shell offers it
  every scroll that the toolbar's row, the note list and the notebook's kit scroller leave. A scroll more sideways
  than up and down, and the fingers lifting from a swipe, neither rest the chrome nor hide the toolbar. While the
  fingers move, a sidebar's travel is kept within 0 and 1 at each move, so travel back moves it at once; as they
  lift, it sends each part-way sidebar on its spring to where it settles, so a sidebar that snaps back to
  where it was, with no change to apply, still settles.
- **A wheel that clicks, and a trackpad on X11**, whose scrolling arrives as `Wheel` with no gesture. Sideways
  travel is added up while each event comes within 300 ms of the one before, counting only events that are more
  sideways than up-and-down. At 70 it steps once and then waits for 300 ms of quiet: travel to the right closes
  the info sidebar when it is open and otherwise opens the notes sidebar; to the left closes the notes sidebar
  when it is open and otherwise opens the info sidebar. The Swift app stepped again at every further 70, so one
  long swipe could close one sidebar and open the other; one step for a burst is what a person means by one swipe.

### A drag of an edge

A primary press on a resize handle starts the drag of rule 4, and every move of the pointer sets the width. The
release ends it, and the width is saved with the next save, as the window's place is. Escape during the drag does
not put the width back.

## The iPhone: a strip of three

A host whose `primary_pointer` is a finger gets the `Strip` arrangement. With w the app area's width, the three
parts lie side by side on one strip: the notes sidebar w wide, the notebook view w wide, and the info sidebar
0.6 × w wide. One number places the strip, `strip_offset`:

| `strip_offset` | What fills the screen |
|---|---|
| w | The notes sidebar |
| 0 | The notebook view |
| -0.6 × w | The info sidebar over the right 0.6 of the screen, and the right 0.4 of the notebook view left of it |

The notes sidebar lies from `strip_offset - w`, the notebook view from `strip_offset`, and the info sidebar from
`strip_offset + w`. The notebook view keeps its width, so nothing is laid out again as the strip moves; it is drawn
moved sideways, and so are the rectangles the text input document gives the platform.

- **The model** has at most one sidebar open in this arrangement: opening one closes the other. The strip rests
  with the notes sidebar open at w, the info sidebar open at -0.6 × w, and neither at 0. It starts at 0,
  or at w when the app was closed from the note list (#1085): the first frame shows the note list there, with no
  slide and the keyboard down. The device keeps this as it keeps an open notes sidebar beside the notebook view, in
  `saved_sidebars`. Closed from the info sidebar it starts at 0. A search and Recently Deleted are not kept.
  The iPhone tells what it covers from the first frame on (#1201). Under a host that tells it only later, of which none
  is left (#1213), a list opened there brings the marked row back into view, at once, when the first covered parts come,
  unless the person dragged it before then, and never for later ones.
- **The spring** is not the desktop's, because it must carry on from the finger's speed and never pass its goal. It is
  the kit's `Motion::Settle(SettleSpring::new(16, 88))`, which the panes' animated value moves on: a spring with a
  frequency of 16 a second, damped 0.88 of critically, that stops as it first reaches the goal, and that starts from
  rest where the strip moved away from the goal. Let go by a finger's pan, it sets off towards the goal at 0.63 of the
  finger's speed and 3.5 a second more for each pixel still to go. All four numbers are those of a paged
  `UIScrollView`'s motion (#946, from `docs/research/ios-paged-scroll-view.md`, "The settle"), so the strip rests sooner
  the faster the swipe. A flick is let go somewhat faster than the scroll view would be, whose own speed after a flick
  is lower than the finger's over 54 ms; that is meant, since a faster swipe is to rest sooner. Let go of without a pan,
  or taken from a pan by the app, the strip sets off from rest, and shown by a button at the speed it has toward the
  goal, if any. It never leaves `-0.6 × w` to w.
- **The pan** is a finger's `PointerEvent`s, which the host leaves to the app when no scroller takes them (below). It
  starts once the finger has moved 12 from where it went down and has moved further sideways than up or down. The 12 is
  not played back: the strip follows the finger from where the pan started. When it starts, the app drops whatever else
  the press had begun, and stops text input, which lowers the on-screen keyboard and, where the platform runs the
  selection gestures, ends the selection (#948), also when the pan then springs back.
- **How far a pan may go** depends on where the strip rested when it began. From the notes sidebar it goes between
  0 and w, from the info sidebar between -0.6 × w and 0, and from the notebook view anywhere; a pan that begins
  while the strip is still settling may also go back to where the strip then is.
- **Letting go** takes Apple's formula for projecting a flick, from its talk on fluid interfaces (#513); a paged scroll
  view was measured not to project (`docs/research/ios-paged-scroll-view.md`, #945). The finger's sideways speed is
  measured over its places in the last 54 ms, between whole steps of a touch screen read 60 or 120 times a second so
  that the same swipe is always measured over as many, or its last two when it had fewer, by when it moved and not when
  the host was told (`PointerEvent::done_at`, #989); a lift where its last move left it keeps that speed, and a finger
  that rested over 54 ms before lifting is let go at rest. The strip goes to the resting place nearest where a scroll's
  momentum would bring it to rest, which keeps 0.998 of its speed each millisecond and so carries it about 0.4995 s
  times the speed further, among the panes next to the one the pan began on and within its reach. So a slow drag changes
  pane only past halfway, a moderate swipe changes it from well short of halfway, and a flick never goes past the next
  pane, even one that begins while the strip settles. How fast it sets off is under "The spring" above; let go against
  an end, or by a pan the host cancels, the finger's speed counts as none. A flick too short for the platform to tell
  from a tap is no such pan: the iOS host ends the platform's tap once the strip has the finger, so the lift arrives as
  one (#988). The panes view sends `on_settled` of the pane it settles on and the lift's time, which the shell hears as
  `AppNews::StripSettled` and applies as `SettleSidebars`.
- **A pan may not start**:
  - while the notebook's kit scroller is dragged or decelerating;
  - where the finger went down on the toolbar, which is where `hit_kind` answers `Toolbar`;
  - where the finger went down on a selection handle or near one, which is where `hit_kind` answers
    `SelectionHandle` (#947). The caret is no such place, by the owner's decision (#1008): a quick sideways flick
    that starts on it changes pane, as anywhere else, and a slow drag moves the caret;
  - while a row of the note list is being swiped;
  - while the model holds the platform's selection drag, the keyboard's caret float or a dragged list item, so
    where a selection owns the drag. A platform's selection drag that starts once the finger is down takes the finger
    from the strip, which goes back to the pane it showed if the finger had moved it (#947). A list item that lifts once
    the finger is down does not yet: a finger that then goes sideways first pans the strip (#1249);
  - while a menu, a dialog or the calendar of the kit shows;
  - where the finger went down on a view's press that took it, which sends its action as the touch goes
    down (#567). New Note, the note list filter button and the info sidebar's buttons send
    theirs on the lift, so a pan may start on them, and since #956 so does the switcher with a finger, as it fills most
    of the sidebar's foot. Where the platform shows the menus, a finger that rests on a menu's button opens the menu, and
    the strip lets go of it then (#1086).

  As #140 built it, the shell asks `InterfaceModel::selection_owns_the_drag` for the fifth. For the fourth, the
  strip's panes view lets go of the finger before it becomes a pan once the list's `finger_leans_into_swipe` says the
  finger holds a row and has moved to the right more than up or down, so a pan to the left from a row still moves the
  strip (#567). A row does not swipe for a finger that goes down while the strip is leaving the note list, whichever
  way the finger moves, so opening the list again as it slides away pans the strip and asks to delete no note
  (#1201). A row is held, not pressed, as the touch goes down, and sends its press on the lift, so it does not refuse
  a pan as the seventh does. A finger held on a row until the row's menu opens is the menu's: the kit's panes let go
  of its touch as the menu opens, so its later moves pan nothing, as the sixth says (#564). On the iPhone, iOS lifts
  the row and takes the touch itself, so the app gets a cancel (#1092). A menu and a dialog take every press first
  while they show (#129, #130). A pan that starts also hides the toolbar, and on the strip a sidebar that opens hides
  it in the model, since the toolbar belongs to the notebook view sliding aside. Text input starts again with the
  action that settles the pan, without raising the keyboard.
- **A touch while the strip settles holds it** where it is. A finger lifted without a pan lets it settle on to
  where it was going, and so does a finger held on a note row until the row's menu opens: the strip settles on under
  the menu with the finger still down (#564). It does so too when iOS lifts the row (#1092).
- **What moves the strip without a finger.** A press on a note list row goes to the notebook view. Changing the
  notebook goes to the notes sidebar at once, with no spring, unless the info sidebar is open, which stays. A
  change of the app area's width puts the strip at its resting place for the new width at once.
- **The edges.** The note list, the notebook view and the info sidebar's headers fade into the paper at the
  screen's bottom by one rule (`strip_bottom_fade`, drawn by the kit's `BottomFade`): over the bottom safe area and
  10 more, in rows of one pixel, each more opaque than the one above it. The controls over a sidebar's foot stand above
  it, and it stays at the screen's bottom while an on-screen keyboard shows. At the top all three fade under Phase 1's
  fade below the covered top, which the Swift app made 8 deep (`docs/not-yet.md`). Neither sidebar draws a line at its
  edge.
- **No resize, no chrome fading and no buttons** in this arrangement.

### The notes sidebar on the strip

Built by #141 from the Swift app's iPhone sidebar (`NoteListPane/iOS/PhoneSidebarView.swift`), with T and B the
covered top and bottom of the app area and K how far up an on-screen keyboard reaches, 0 while none shows. Every
control of the notes sidebar takes a finger's sizes, and so do its menus:

- **The note list** fills the sidebar, with its rows 12 in from each side, so the marked row's fill is as far from the
  right of the screen as from the left. A gutter of 9 on its trailing side went with the line it was kept for (#686).
  Its first row starts T + 54 down, 8 below the note list filter button, and its last ends B + 84 up, or K + 82 while
  the keyboard shows. Its rows scroll under the button and the controls, and fade behind the status bar and at the
  screen's bottom as the notebook view does.
- **The note list filter button** is a floating circle 44 across, with New Note's shadow and fill and no hairline
  (`draw_floating_glass`), and with the on fill over them while Recently Deleted shows. It lies with its trailing edge
  12 in from the sidebar's, at T + 2, and stays there as the list scrolls.
- **The current notebook's name heads the list** (#1099), in the room the button leaves empty above the first row, so no
  row lies lower for it. It is on the button's line and level with it, starts where the rows' words do, 24 in, and is 22
  on 28 at weight 700 in the ink. A name too long for the line is cut with an ellipsis, 12 or more before the button,
  and described in full, as a heading. It is part of what scrolls: it goes with the rows, under the status bar's fade,
  and comes back with them, a pull past the top too, and fades in no other way. At rest the top of its letters lies in
  the last part of that fade, which reaches 1.5 × T and is faint there. While the list shows Recently Deleted it says
  that. While searching it keeps the notebook's name, since the search is of that notebook, and an empty list shows it
  as any other. It takes no press, so a tap, a scroll and a pan that start on it do what they do on the bare list. The
  switcher at the foot shows the name as well.
- **The foot** holds the notes sidebar controls, their foot B + 14 above the sidebar's, or K + 12 while the keyboard
  shows.

Scrolling up and down in the info sidebar is under "The info sidebar follows the notebook view" below.

## Opening at a new note

Built by #962 (spec #939). After a time away of five minutes the app opens the current notebook at a new note, or at an
untouched one the notebook already ends with, with the caret in it and the notebook view focused. A library nothing was
ever typed in opens at its one untouched note. Otherwise the app opens where it was. What this means for the sidebars:

- **With a finger** any return counts, whether or not the platform had closed the app. The notebook view fills the
  screen, also when the app was closed from the note list, the keyboard is asked for in the first layout, and whatever
  was open closes: search, Recently Deleted, the settings pane, a menu, a dialog and the info sidebar.
- **With a mouse or a pen** only a launch counts, and the sidebars open as the device last had them. The running app
  moves nobody, however long they were in another one.

What the time away is counted from is in `docs/design/storage.md` ("Reading when the library was last in use"), the
clock it goes by, and one set back, in `docs/design/host-contract.md` ("Lifecycle and time", "Time"), and what becomes
of a new note left untouched under "Blank notes".

## What the host does

Three things cross the host contract, each described call by call in `docs/design/host-contract.md` ("The window's
least size and growing it", "What no scroller takes reaches the app", and the rows added to `AppArea` and
`PointerShape`). In short:

| | Linux | macOS | iOS | Test host |
|---|---|---|---|---|
| `HostRequest::SetMinimumWindowSize(Size)` | winit's least inner size; a window under it is widened at once, on the right | `contentMinSize`, widened likewise | ignored | kept for a script to read, without keeping its area to it |
| `HostAbilities::window_growth` | `EitherSide` on X11, `RightSide` on Wayland, where a program cannot move its window, and `Never` while maximised or full screen | `EitherSide`, and `Never` in full screen | `Never` | what the test says |
| `HostRequest::GrowWindow { left, right, motion }` | resizes at once, moving the window left by `left` on X11; `motion` is ignored (`docs/not-yet.md`) | sets the window's frame, stepped along the spring `motion` names (#139), within the screen's visible frame | never sent | widens its area at once, up to a width the test may set |
| A sideways trackpad gesture or wheel click that no scroller takes | already sent as `ScrollEvent`s | sent as `ScrollEvent`s, without its momentum (#139) | none: no trackpad | sent on to the app, by the nesting rule it already plays, for a wheel and for the fingers alike |
| `HostRequest::SetMenuBar` | ignored (`docs/not-yet.md`) | the menus after the application menu (#139), and items at the top of that menu (#199) | ignored | kept for a script |
| `ServiceRequest::ShowMenu` (#966) | never sent: the kit draws the menus | the notebook switcher's and the note list filter's menu, and every other menu of the kit's, each an `NSMenu` | the same menus, each a `UIMenu` (#968) | held for a script when its host line says so |
| A finger's pan across the axis of the scroller under it, with no parent to take it | no fingers yet (`docs/not-yet.md`) | none | the scroller's pan does not begin, so the touch goes on as `PointerEvent`s | as iOS |
| `AppArea::window_buttons` | `None` | the rectangle of the three window buttons; `None` in full screen | `None` | under `macos desktop`, the macOS host's for its window with an empty toolbar, 19 19, 60 by 14; otherwise `None` |
| `PointerShape::ResizeSideways` | winit's `EwResize` | `NSCursor`'s left and right resize cursor | ignored | recorded |

- **Why the swipe is not a host event of its own.** With one rule in the contract, that scrolling input no
  scroller takes reaches the app, the swipe is recognised once, in the kit, for every host, and a sideways gesture
  over the toolbar's row still scrolls the row, because the row's scroll view takes it first. A host that
  recognised the swipe itself would need to know about the row on Linux, where the host has no scrollers.
- **Why growth is a request and an ability, not a service with a reply.** The room arrives as an ordinary
  `StateChanged`, which the app must follow anyway, step by step when the host animates. A reply could only say
  "no", and the app learns that soon enough: an ability of `Never` says it before asking, and a request the
  platform ignored shows as room still lacking when the spring settles (rule 2).
- **Why the host is not asked to grow on the other side** when a screen's edge is in the way. During a drag of an
  edge that would run away: the pointer would move in the app area with each growth, and the width with it. The
  Swift app did it when a sidebar opened; that is a row in `docs/not-yet.md`.

## What joins the interface model

Each is a field of `InterfaceModel` in `notebook-editor`, private as the others are, changed only by `apply`
(ADR 0014). The shell follows a changed field by comparing the model before and after an action. The ticket that adds a
field adds it to the glossary's **Interface model**.

| Field | Type | What it holds | Changed by | The shell follows a change by |
|---|---|---|---|---|
| The open sidebars | `OpenSidebars { notes: bool, info: bool }` | Which sidebars are open: the goal, not the progress | `ToggleSidebar`, `SettleSidebars`, `GoToNote` and `SwitchNotebook` under the strip | `SidePanelsPlace::set_open` under `Beside`; `PanesPlace::show`, or `PanesPlace::jump_to` on a change of notebook, under `Strip`; and saving it, under `Strip` the notes sidebar's alone |
| The sidebar arrangement | `SidebarArrangement` | `Beside` or `Strip`, so that `apply` knows whether one sidebar closes the other | Nothing: it is set as the model is made at `Started`, from `primary_pointer`; under `Strip` the notes sidebar is open when the app was closed from it, and the info sidebar closed | starting its `SidePanelsPlace` or laying out its `PanesPlace` |
| The current notebook | `NotebookId` | Which notebook the notebook view and the note list show | `SwitchNotebook`, and the actions that make and delete a notebook | reading that notebook in place of the loaded one, and saving it |
| The note order | `NoteOrder`: `Written`, `Created`, `Modified` | The chosen note order | `SetNoteOrder` | saving what is unsaved and the choice, then sorting the notes it holds into the new order with no read, keeping the viewport anchor's block on screen (`docs/design/storage.md`, "The note order in every read") |
| Search mode | `SearchMode`: `Off`, `On` | Whether the search field shows in place of the search button and the notebook switcher | `StartSearch` and a `Search` for any text turn it on; `LeaveSearch`, `NewNote`, `ShowRecentlyDeleted` and `SwitchNotebook` turn it off | easing the notes sidebar controls, and moving the keyboard's focus from the search field or Close Search to the notebook view |
| The search text | `String` | What the note list is searched for; empty when it is not | `Search`; `LeaveSearch`, `NewNote`, `ShowRecentlyDeleted` and `SwitchNotebook` empty it. With the switcher hidden in search mode, only another device deleting the open notebook switches during a search | asking storage for the hits after saving what is unsaved, searching again after each save, and dropping an answer to an older text |
| What the note list shows | `NoteListShows`: `Notes`, `RecentlyDeleted` | Whether the note list shows the notebook's notes or its deleted ones | `ShowRecentlyDeleted`, `ShowNotes`; `StartSearch`, `NewNote` and `SwitchNotebook` go back to `Notes` | reading the rows |
| How dates read | `DatesRead`: `Full`, `Relative` | Whether the info sidebar's dates read as "3 days ago" | `ToggleRelativeDates` | saving it |
| The notebook view's focus | `bool` | Whether the notebook view has the keyboard's focus, beside window focus; `true` at launch. The kit's `KeyboardFocus` decides it, and the shell follows it through `ViewsSeen::focus` (`docs/design/components.md`, "The keyboard's focus") | `FocusNotebookView(bool)`, which the shell sends when the focus moves onto the notebook view or off it (#129) | nothing: drawing leaves out the caret while it is `false`, as for an unfocused window |
| The chrome | `ChromeShowing` | Whether typing or Escape hid the chrome, whether it rests after a scroll, and which sidebars show in full ("When chrome fades") | `Type`, `Compose`, `Cancel`, `ToggleSidebar`, `ShowChrome`, `RestChrome`, `KeepSidebarInFull` | nothing: drawing reads it |
| Whether the settings pane is open | `SettingsPaneShowing`: `Closed`, `Open` | Whether the Appearance panel shows (#199); `Closed` at launch, and no device keeps it | `ToggleSettingsPane`, `CloseSettingsPane` | nothing: the root shows the pane as an overlay while it is `Open`. `toolbar()` answers `Hidden` meanwhile, typing hides no chrome, and drawing leaves out the caret |

A device keeps the open sidebars, the current notebook, the note order and how dates read, and the sidebars'
widths, which are not in the model; none of them syncs (`docs/design/storage.md`). Dates read `Full` until the
person presses one.

### What stays private to a control

| State | Owner | Why it is not in the model |
|---|---|---|
| Each sidebar's progress and spring, `column_left`, a swipe or pan under way, a drag of an edge | `SidePanelsPlace` | Motion and gestures; what they mean reaches the model as `SettleSidebars` |
| The sidebars' widths | `SidePanelsPlace`, saved by the shell | No rule reads them but the layout, as with the window's place |
| The note list's scrolled place, its row under the pointer, the row the keyboard is on, a row being swiped, a reveal of the marked row not yet made | The note list | Private to a control |
| The search field's caret, selection and composing text | The kit's text field, whose edits the shell applies as `Search` | The field is a text input document of its own (ADR 0007); the model holds only what is searched for |
| An open menu, an open dialog and the name typed in it, the calendar and the month it shows | The kit's controls | They end in an action or in nothing |
| The notes found, the rows read for the note list | The search's worker value, made by `notebook-app` ("The notes sidebar as views"), and the shell | Caches of what storage answered |
| The found word of the search hit opened last, marked in the notebook view | The shell | A mark drawn over the content, let go of when the search text changes ("Opening a search hit") |
| Which note is being read, whose row is marked | The shell keeps the note the person went to until they scroll; otherwise worked out from the notebook view each frame | It follows the viewport, which is outside the model |
| The opacity each chrome region is drawn at, and which region the pointer is over | The shell's chrome fading | Animation, and hover |
| The minute at which relative dates were last worked out | The info sidebar | A timer |

Which control has the keyboard's focus is `docs/design/components.md`'s to place, in the kit's `KeyboardFocus`, which
`notebook-app` follows through `ViewsSeen::focus`. The model holds only the one fact about it that a rule reads, the
notebook view's focus, in the table above. This note needs one more thing of it: typing into a field of the kit is not
the model's `Type`, so it never hides the chrome.

## The actions the sidebars add

Named actions join the action table in `notebook-editor`, so keys, controls, the Mac's menu bar (#139) and scripts
name them. Keys are given as on the Mac and, after the stroke, as on Linux.

**The menu bar** (#139, `docs/design/host-contract.md`, "The menu bar") holds "Appearance…" (⌘, , `"appearance"`, #199)
at the top of the application menu and, after the application menu, File with New
Note (⌘N, `"new note"`), Edit (#700) and View with Show Notes List or Hide Notes List (⌘1) and Show Note Info or Hide
Note Info (⌘2), naming `ToggleSidebar`. An item reads Hide while its sidebar is open and shown in full, which is when
the action closes it, as in the Swift app, and Show otherwise; the app sends the menu bar again when a label changes.
The spec's "Show or Hide Notes List" is this pair of labels.

| Action | Name | Keys | What applying it does |
|---|---|---|---|
| `ToggleSidebar(Notes)` | "show or hide notes sidebar" | Cmd+1 / Ctrl+1 | Opens the sidebar or closes it. Under `Beside`, an open sidebar that is not shown in full is shown in full instead, and stays open. Under `Strip`, opening one closes the other. |
| `ToggleSidebar(Info)` | "show or hide info sidebar" | Cmd+2 / Ctrl+2 | The same |
| `SetNoteOrder(order)` | "order notes by written", "order notes by created", "order notes by edited" | none | Sets the note order |
| `ShowRecentlyDeleted`, `ShowNotes` | "show recently deleted", "show notes" | none | Sets what the note list shows; `ShowRecentlyDeleted` leaves search mode |
| `StartSearch` | "search" | Cmd+F / Ctrl+F | Opens the notes sidebar, shown in full, turns search mode on, goes back to `Notes`, and asks for the keyboard's focus in the search field. The Swift app had no key for search; without one the field cannot be reached by the keyboard alone (user story 22). Like New Note's key, it does nothing while a dialog or the settings pane is open. |
| `ToggleRelativeDates` | "relative or full dates" | none | Switches how dates read |
| `ToggleSettingsPane` | "appearance" | Cmd+, / Ctrl+, | Opens the settings pane or closes it (`docs/design/settings.md`, "The settings pane"). Opening it brings back hidden chrome and puts back a dragged list item. |
| `NewNotebook`, `RenameNotebook`, `DeleteNotebook` | "new notebook", "rename notebook", "delete notebook" | none | Asks for the dialog. `DeleteNotebook` is taken only while the library holds more than one notebook. Not built: the switcher's menu opens the dialogs itself (`docs/not-yet.md`). |
| `NewNote` | "new note" | Cmd+N / Ctrl+N, as now, and the New Note button | As now, and leaves search mode and goes back to `Notes`, and the keyboard's focus leaves the search field for the notebook view; under `Strip` it goes to the notebook view |
| `Cancel` | "cancel" | Escape, as now | The order below |

Actions without a name carry what a control or a gesture made:

| Action | Sent by | What applying it does |
|---|---|---|
| `SettleSidebars(OpenSidebars)` | The shell, when `SidePanelsPlace` gives `settled_open` | Sets the open sidebars |
| `ShowChrome`, `RestChrome`, `KeepSidebarInFull(sidebar)` | The shell, for a pointer move, a scroll by the person and the pointer entering a sidebar, each only when it would change the model | "When chrome fades" |
| `SwitchNotebook(NotebookId)` | The notebook switcher's menu, and a sync that brings the open notebook's deletion by another device | Reads that notebook first. Sets the current notebook, lets go of the selection, the typing format and a dragged list item, hides the toolbar, goes back to `Notes` and leaves search mode (#957); a caret is placed as at launch. Under `Strip` it opens the notes sidebar unless the info sidebar is open. |
| `MakeNotebook { name }`, `RenameCurrentNotebook { name }`, `DeleteCurrentNotebook` | A dialog's confirming button | Makes the change as an edit with no undo step, and `MakeNotebook` and `DeleteCurrentNotebook` then switch as `SwitchNotebook` does. A name that is not allowed never becomes an action: the dialog says what is wrong with it. As built (#130), these are not actions of the interface model: the loaded run holds no notebook for a patch to change, so the app makes each change on `OpenLibrary` (`make_notebook`, `rename_current_notebook`, `remove_notebook`), saved as an edit is, and then applies `SwitchNotebook` for a new notebook, with the keyboard's focus on the notebook view and the caret in its blank note, and for a deleted one, to the first other notebook by name. |
| `GoToNote(NoteId)` | A press on a note list row, Return on the row the keyboard is on | Reads the note's first screen first, when the loaded blocks do not hold its start (`ReadFirst::NoteStart`). A caret at the start of its first block, the toolbar hidden; asks `JumpToNoteView`. Under `Strip` it closes the notes sidebar, and for a blank note asks `RaiseKeyboard`. |
| `GoFromNoteTakenOut(NoteId)` | Deleting or moving a note that holds the caret, or a notebook's only note, and Redo of the only note's deletion; any other Redo places the caret by the undo step | As `GoToNote`, but under `Strip` with the notes sidebar open leaves it open and asks for no keyboard (#1085). |
| `OpenSearchHit(SearchHitPlace)` | A press on a row while searching, Return on it | Reads around the block first when it is not loaded (`ReadFirst::AroundBlock`). Selects the found word, hides the toolbar and asks `ShowSearchHit`, which puts the block's top a third of the way down the viewport and marks the match (#137, "Opening a search hit"). Under `Strip` it closes the notes sidebar. |
| `Search(String)` | The search field, as its text changes | Sets the search text, turning search mode on when there is any, and goes back to `Notes` |
| `LeaveSearch` | Close Search, Escape in an empty search field, and a finger's scroll of the note list while the field is empty | Turns search mode off and empties the search text |
| `DeleteNote(NoteId)`, `RestoreNote(NoteId)`, `DeleteNotePermanently(NoteId)`, `DeleteEveryDeletedNote` | A row's menu, its swipe, its buttons in Recently Deleted, and the dialogs that ask first | `DeleteNote` is an undo step, and the others are edits with none. `RestoreNote` then goes to the note as `GoToNote` does. As built (#133), these are not actions of the interface model, for the reason the notebook's are not: a deleted note need not be loaded, so no patch of the loaded run can carry it. The note list answers a `NoteListAsk`, and the app makes the change on `OpenLibrary` (`delete_note`, `restore_note`, `delete_notes_for_good`), moving the selection first with `GoToNote` ("Deleting and Recently Deleted"). |
| `MoveNote { note, to }`, `CopyNote { note, to }`, `DuplicateNote(NoteId)` | A row's menu | Each an edit with no undo step. `DuplicateNote` goes to the copy. As built (#134), these are not actions of the interface model, as #130's are not: the row's menu asks `NoteListAsk::Move`, `Copy` or `Duplicate` of the app, which makes the change on `OpenLibrary` (`move_note`, `copy_note`) and saves at once ("Moving, copying and duplicating"). |
| `SetWrittenDay { note, day }` | The calendar's Set, and Clear Written Date, with no day | An edit with no undo step that changes no block and keeps the note's modified time |

- **Every change to notebooks and notes is an edit** (ADR 0003), planned inside `apply` and given back as a
  `ContentChange` with no undo step, apart from adding a note (#692) and deleting one (#693), which are undo steps. The
  edits' own shapes are `notebook-editing`'s, in the tickets that build them.
- **A dialog that asks first is the control's**, opened by the row or the menu and private to it; the action is
  sent only when the person confirms.
- **The actions that go to a note end an open composition first**, as every named action does.

## When chrome fades

Chrome fades only under the `Beside` arrangement. It has six regions, each drawn at one of three levels.

| Region | What it holds |
|---|---|
| The notes sidebar | The sidebar and its header |
| The info sidebar | The sidebar |
| The notes sidebar's button | |
| The info sidebar's button | |
| The window's own buttons | The group the platform draws over the app area, such as the Mac's three |
| The window's edge | The bright edge the platform draws around the window |

| Level | Opacity | Takes the pointer's presses |
|---|---|---|
| Hidden | 0 | no |
| Resting | 0.3 | yes |
| Full | 1 | yes |

A region goes from the level it is drawn at to its new one over 400 ms, easing in and out, from the opacity it is
drawn at when the level changes again part way. It starts at the event that changed its level, however long the app
was at rest before.

The window's own buttons follow the rules of the sidebars' buttons (#689), and are under the pointer anywhere in the
rectangle the host reports for the group. The window's edge is hidden while the chrome is `hidden` and full otherwise,
and never rests, since at 0.3 it can hardly be seen in the dark (#950). The platform draws both, so the app asks the
host for the opacity of each at each frame of its fade, with `SetWindowButtonsOpacity` and `SetWindowEdgeOpacity`.
Where the host reports no such buttons both regions are full: in full screen the Mac shows its buttons only at the
screen's top under the pointer. Going into full screen they are full at once, and coming out each fades to its level.

`ChromeShowing` in the model holds three things: `hidden`, `resting`, and the set of sidebars shown in full. A
region's level is the first of these that holds:

1. A sidebar in the set shown in full is **full**.
2. While `hidden`, a region is **hidden**.
3. The window's edge is **full**.
4. While `resting`, a region is **resting**.
5. A region under the pointer is **full**, and any other **resting**.

| What happens | What it does to `ChromeShowing` | So that |
|---|---|---|
| A sidebar opens, by its key, its button or a swipe | The sidebar joins the set | It shows in full |
| The key or the button of an open sidebar that is not in the set | The sidebar joins the set, and stays open | The first press brings a faded sidebar back, the second closes it |
| Typing into the notebook view: `Type` and `Compose` | `hidden`, not `resting`, and the set is emptied | The page is calm while a person writes |
| The pointer moves while `hidden` or `resting`: `ShowChrome` | Neither `hidden` nor `resting` | The chrome comes back at 0.3, and in full under the pointer; the window's edge comes back at 1 |
| The pointer enters a sidebar that is not in the set: `KeepSidebarInFull` | The sidebar joins the set | A sidebar a person has pointed at stays in full after the pointer leaves, until they type |
| A scroll of the notebook view by the person: `RestChrome` | `resting`, not `hidden` | Buttons rest at 0.3, and so do sidebars that are not in the set; a scroll after typing brings the chrome back that far, but the window's edge back to 1 |
| Escape with a sidebar open | The order below | |

- **The buttons never stay in full**: they are full only under the pointer. A sidebar is something a person reads;
  a button is something they reach for.
- **A pointer move, a scroll and the pointer entering a sidebar are not actions each time**: the shell sends one
  only when it would change the model, as it sends `ShowToolbar` for a mouse move today.
- **What the Swift app did differently.** It kept a sidebar in full until its fade to hidden had finished, so a
  pointer moved within 400 ms of a key brought it back in full, and it remembered whether Escape or typing had
  hidden the chrome, so Escape after typing changed nothing on screen. Applying an action reads no clock, and an
  Escape that shows nothing is of no use, so here typing empties the set at once and Escape has one rule.

- **As ticket #138 built it.** `ChromeShowing`, `ChromeRegion` and `ChromeLevel` are in `notebook-editor`
  (`interface_model/chrome.rs`), and the shell's fading in `notebook-app` (`chrome_fading.rs`) heads one `Eased`
  number for each region for its level, with the kit's `Easing::CubicInOut`. Closing a sidebar leaves it in the set
  shown in full, so it slides away in full rather than fading to 0.3 as it goes. A region that does not show, a
  closed sidebar or a missing button, takes its level at once, so a sidebar that opens is drawn at its level from its
  first frame. A press is taken at every level: with a mouse, the move that brings the pointer to a region shows the
  chrome first (`docs/not-yet.md`). Under the strip, Escape skips step 3 and the sidebar keys open one sidebar and
  close the other as the strip has them; the shell draws no fading there, since only the side panels have the regions.

### The order of Escape

`Cancel` does the first of these that applies:

1. A menu, a dialog, the calendar or a focused field of the kit takes Escape before it is an action at all
   (`docs/design/components.md`).
   With the keyboard's focus on a control other than the notebook view, Escape gives it back to the notebook view,
   also before it is an action (#129, `escape-closes-a-menu-and-gives-back-the-focus-before-the-chrome`).
2. A dragged list item is put back, as now.
3. Under `Beside`, with a sidebar open: when the chrome is `hidden` and no open sidebar is in the set shown in
   full, every open sidebar joins the set, so the sidebars come back in full. Otherwise the chrome becomes
   `hidden`, the set is emptied, and a toolbar that shows is hidden in the same press.
4. With no sidebar open, a toolbar that shows is hidden, as now.
5. Otherwise it is not taken, and the key goes back to the platform, which on the Mac leaves full screen.

Hiding the toolbar together with the sidebars is this note's choice. The Swift app's Escape, with a sidebar open,
only ever hid and showed the sidebars, so its toolbar could not be dismissed by the keyboard then. One press that
clears everything beside and over the text is the calm page the key is for, and the second press brings back the
sidebars only.

## The info sidebar follows the notebook view

The info sidebar has no scroll view of its own. Its headers are part of what the notebook's scroll view scrolls,
drawn in a second column: `notebook-app` gives `notebook-info-sidebar` where each note's content lies on screen, from
the notebook view, and it places a header for each. Both are worked out for the same frame from the same viewport
offset and the same bounce, so a header never lags its note. The headers lie at whole pixels, as every view does, so
while a host's scroller moves the notebook view by a fraction of a pixel a header may lie that fraction from its note.

### The info sidebar as views

Rewritten by #335 (spec #308, the component kit). `notebook-info-sidebar`'s `info_sidebar_beside(props)`, or
`info_sidebar_on_strip(props)` on a phone's strip, is a function that returns the kit's views
(`docs/design/components.md`). `notebook-app` sets it up once, in its root's scope, after the notes sidebar's views and
under the toolbar, the keyboard's focus, the menus and the dialogs.

- **Its props**, `InfoSidebarProps`: two reactive values that `notebook-app` stamps after each action, event and
  frame's advance, `InfoSidebarLook` (where the content is laid out, what of the sidebar shows, the pin top, the wall
  clock's time now, how dates read, the theme, the opacity the chrome fades it to and how the controls over its foot
  show) and the notes whose headers may show, each where its content lies on screen, its place in the notebook and its
  dates; and the plain functions that make the actions a press on a date line and on a Note Actions button send.
- **The headers are a derived value** of the look and the notes, `shown_headers`: where each header lies, by the rule
  below, and its two lines in words, worked out against the look's time now, so dates read as they did. As the notebook
  view scrolls the shell stamps the notes' new places, the derived value moves the headers, and only a header that
  comes into view or whose words change draws again; a header that moves, also under the header band, draws
  nothing again (`info-sidebar-draws-again-only-the-headers-that-change`). The label of a pressed switch, while it
  shows, draws again as another part of it comes to lie over a header.
- **What it holds**: the kit's `views_by_key` of the headers, by a key hashed from the note's id, inside a view cut to
  the part of the sidebar that shows. Each header holds its two date lines, each a view drawing its
  label and its date and sending the dates' action on a press, and its Note Actions button, which draws the kit's
  header button, filled only while a press holds it, and sends the note actions' action with the header's note. The
  whole fades with the info sidebar's chrome through its group numbers, as a group of its own over the panel and the
  sidebars' buttons rather than inside the panel's faded drawing.
- **What stays the shell's.** The shell keeps the same headers, worked out by the same function, as `InfoSidebar`: it
  opens the Note Actions menu and calendar of a pressed header's note from the button's place, and closes them once the
  header goes. Since #565 the views describe the headers, a group with its note's place in the notebook holding a button
  for each date line and the Note Actions menu button, which takes the keys that open its menu, and the kit moves the
  keyboard's focus among them. The menu, the calendar and the note dialogs are kit overlays of the Note
  Actions button (#339), so they close when its header goes.

**Placing a note info header**, here a header for short. For a note whose content lies from `top`, the top of its note
date when one shows, else of its first block, to `bottom`, the bottom of its last block, on screen:

- A header is 44 high and its top is level with its note's, at `top`, however short the note is.
- It is pinned: it never rises above `pin_top` while its note's text runs on below it. `pin_top` is 12 below the header
  band beside the notebook view, so 54, and 12 below the covered top on a phone's strip.
- It leaves with its note: a pinned header's bottom never passes the note's `bottom`. No header's bottom passes the top
  of the next note's header, so no two overlap.
- So its top is `min(max(top, min(pin_top, bottom - 44)), next_header_top - 44)`.
- As it leaves it goes on up to the top of the app area with no cut before it. Beside the notebook view it goes under
  the header band and the info sidebar's button there, and on a phone's strip the paper fades it out under the status
  bar with the notes (`CoveredTopFade`).
- It is drawn while any of it lies between the top and the bottom of the app area, which it leaves as the page does.

At the default note spacing the margins of a note view are at least 200 each, so the next header's top never binds: a
pinned header goes up with its note's last line, and the next arrives level with its own note's top. At a low note
spacing it binds where notes start closer together than headers are tall
(`docs/design/settings.md`, "How an amount becomes pixels"). A note whose first or last block is
not laid out is far outside the viewport on that side, where the estimated place is enough for the rule. Rows placed
beneath a header, as #253 plans, count from its bottom, `44` below its top, and are held and leave by the same rule.

**A header's lines**, as ticket #128 built them. Two lines of 16, 2 apart, centred in the header's 44, 16 in from
the content's left edge: CREATED and EDITED, upper case at 10 in the ink at 26 in 100, each followed 6 beyond a
48-wide label by its date at 11 in the ink at 50 in 100. A date reads in full, as "Nov 22, 9:00 AM" with the year
when it is not this year's, or as how long ago in its largest whole unit, as "Just now", "5m ago", "3h ago" or
"2 weeks ago", the Swift app's words. A press on either line switches every date, and while dates read as how long
ago the app wakes each minute to work them out again. The headers are drawn clipped to the sidebar as it
shows.

**The written day** (#132). A note with a written day reads WRITTEN in place of CREATED, with the day alone, as
"Dec 20" or "Dec 20, 2025" when it is not this year's. At a header's trailing side, 8 in from the sidebar's edge and
centred in its 44, is a button of three dots labelled "Note Actions", a menu button inside the header's group. Its
menu holds Set Written Date, Clear Written Date while a written day is set, a section line, and then, disabled, the
note's Created, Written and Edited as full dates with the year on their second lines, Written reading "None" while
unset. Set Written Date opens the kit's calendar titled "Written Date" at the written day, or the day the note was
created, with today on, in its panel beside the button. On the iPhone the kit's `day_picker` view shows the platform's
instead (#1097, #1152, #1170), on the same day, whose Done is Set; the shell does not choose. Set applies
`SetWrittenDay { note, day }` and Clear Written Date the same with no day; the app saves at once, so under the
written order the note moves in the note list and the notebook view as soon as the save is answered. The header's
group is one stop of the keyboard's focus, and Left and Right move into it, to its date lines and its Note Actions
button, where Return, Space or Down opens the menu with its first item highlighted.

**Which scroll view owns what** (ADR 0015):

| Scroll view | Name | Region | Its bar |
|---|---|---|---|
| The notebook's | `notebook` | The whole app area under `Beside`, as today. Under `Strip`, a screen's width and height from the notebook view's left edge, or from the screen's once the info sidebar pushes the notebook view past it. | Shown |
| The note list's | `note list` | The list's rectangle inside the notes sidebar, while the sidebar shows at all | Shown |
| The toolbar's row | `toolbar row` | As today | Hidden |

- The note list's and the row's regions lie inside the notebook's, so they are its children by the nesting rule,
  and a wheel or a pan over either goes to it first.
- **A wheel or a trackpad over the info sidebar scrolls the notebook view**, with the platform's own momentum,
  because the info sidebar lies in the notebook scroller's region and has no scroller of its own. So does a
  finger's drag up and down in it under `Strip`.
- Under `Beside` the note list covers the whole notes sidebar, so a wheel anywhere over it, its header band too, goes to
  the list first.
- **The platform's scroll bar** for the notebook is therefore at the app area's right edge, which is the far edge
  of the info sidebar when it is open and not the edge of the text
  (`docs/open-questions/0005-notebook-scroll-bar-beside-the-info-sidebar.md`).
- **Under `Strip` the bar moves with the notebook view towards the note list** (#1088): the region keeps its width and
  reaches past the screen's right edge by as much as the strip has moved, and the bar with it, so none of it shows over
  the note list. With the info sidebar open the region is the screen, and the bar is at the screen's right edge while
  the notebook or the info sidebar is scrolled, as the owner chose on 28 December 2026.
- Under `Strip` the notebook's region must leave out the notes sidebar, where an up-and-down pan belongs to the
  note list or to nothing. With the notes sidebar filling the screen the region lies beside it, and the scroller is kept
  with nothing to take (#140), so that its offset survives and nothing is set again when the strip comes back. The
  iOS host refuses the notebook's pan where it starts outside that region.

### The info sidebar controls

Built by #958 and #959 (spec #939). Round buttons float over the info sidebar's foot, in the order Spell Check,
Auto-Caps and Appearance, views of `notebook-info-sidebar` (`info_sidebar_controls`) over the headers, which fade with
the sidebar's chrome:

| What | With a finger | With a mouse or a pen |
|---|---|---|
| A button | 46 across, its picture 20 | 28 across, its picture 16 |
| Between two buttons, and from the buttons up to the label | 12 | 8 |
| From the sidebar's leading side | 16 | 16 |
| Above the foot, or what the platform covers of it | 14 | 10 |

- **They are mounted only while the sidebar shows**, so that a closed one adds one view to a frame's walks and not one
  for each control. The switches are mounted together, and on a host with no checker of spelling they too add one view.
- **They are the kit's floating controls** (`FloatingControlDrawing`, with the theme's `FloatingControlSizes`): the
  shadow and see-through fill of the notes sidebar's, with no hairline, filled with the on fill while a switch is on
  and with the held fill while pressed.
- **The note info headers show beside, between and under them**, down to the window's bottom with no fade beside the
  notebook view.
  On a phone's strip they fade at the screen's bottom as the notebook view does ("The edges").
- **The last note info header scrolls clear above them** on a phone's strip, however close the notes are (#1091). While
  the info sidebar is open, the notebook view keeps room below the last note from the foot to a note info header's
  height above the buttons, since a note of one small line is less tall than its note info header. The last note's
  bottom margin is taller at most note spacings, and nothing is added there. Opening the sidebar moves no text, and as
  it closes the room goes as it does for a platform sheet (`docs/design/scroll-view.md`).
- **Spell Check** shows on a host with a checker of spelling (`HostAbilities::spell_checker`), so Linux shows Appearance
  alone. It is a button whose state is on while spelling is checked, and names the menu bar's action, `"check
  spelling"`, so the button and the Edit menu's item are one setting, `check_spelling`
  (`docs/design/spelling.md`, "The two switches").
- **Auto-Caps** shows beside it on the same hosts, with a large and a small letter as its picture. It is on while the
  start of a sentence gets a capital, and names `"capitalize sentences"`, the setting `capitalize_sentences`
  (`docs/design/spelling.md`, "The capitals switch").
- **The label.** A press on a switch shows its new state, "Spell check on" or "Auto-caps off", in a capsule above the
  buttons, fading in over 120 ms. Two seconds after the press it fades out over 300 ms. Another press puts its words in
  and starts the two seconds again. A choice in the menu bar shows none, and takes away one that shows, since its words
  no longer hold; the label goes with the sidebar too. The shell keeps what it says and wakes to start its fade; the
  fade is the kit's animated value.
- **The label looks like plain words of the sidebar** (#1100). They are in the ink of the headers' dates, and the
  capsule is filled with the paper at 90% (`PRESSED_SWITCH_LABEL_FILL_PERCENT`), with no hairline and no shadow, so over
  a note's header it sets the words off and the header shows through only faintly. The headers neither move nor fade for
  it.
- **The capsule is drawn only where a header lies under it.** Paper laid see-through over paper gives the paper back
  only to within one step of 255 in a channel, since a renderer rounds, so over bare paper nothing is drawn but the
  words. A header here is its whole band, 44 tall and as wide as the sidebar, its empty parts too. The label lies
  under the buttons, so that it cuts nothing off their shadows.
- **Appearance** toggles the settings pane as its key does. On the strip it first closes the info sidebar, and the pane
  opens once the strip rests on the notebook view, so closing it stays there. A pan that starts meanwhile, or another
  sidebar that opens, leaves the pane closed, and so do opening the pane by its key and closing it again, and coming
  back to the app after a time away of five minutes or more.

## Scripts

The steps a script needs for the sidebars, which #126 wrote into `docs/design/scripts.md` ("The sidebars") for the
notes sidebar, the text column, the window's least size and its growths; #128 and #138 add the rest:

- reading a sidebar's shown rectangle and progress, and the text column's rectangle, as literals;
- reading the window's least size and each growth the app asked for, and setting the widest the test host's area
  may grow to;
- a sideways scroll at a place on a host with scrollers, which the test host passes on by the nesting rule;
- reading a chrome region's opacity.

Finding and pressing a control by its role and label is `docs/design/components.md`'s.

## Options weighed

- **The text column's place as a pure function of the app area's width.** It needs no state, but then a sidebar
  that opens with the window growing to the left moves the text across the screen and back: the function sees a
  wider area and centres the column in it, while the window's left edge has moved out by the whole growth.
- **The app driving the window's growth frame by frame**, as the Swift app did from its display link. A frame for
  a time would then need the window's size for that time, which the host learns only after the request that the
  same frame makes. The host animates, and the app follows the sizes it reports.
- **Narrowing the text column frame by frame as a sidebar opens** where the window cannot grow. Every frame would
  be a new text layout environment, with every note height on screen worked out again.
- **Chrome fading outside the model**, as a control the shell feeds. Escape's order and the rule that typing hides
  the chrome would then live in the shell, beside the rules for the toolbar that ADR 0014 moved out of it.
- **The whole fading state in the model, hover and opacity too.** Every pointer move would be an action, which
  ADR 0014 weighed and refused for hover.
- **A scroll view for the info sidebar, kept in step with the notebook's.** Two platform scrollers cannot be moved
  in one commit by a finger on one of them, so the headers would trail the text by a frame.
