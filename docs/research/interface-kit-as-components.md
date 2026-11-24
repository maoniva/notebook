# How far the interface kit is from a component tree

Read for the grilling of Phase 2.2 (issue #265) on 23 November 2026, at commit `fdce08a7`. File and line numbers are
of that commit. Nothing was built, run or measured: every statement below is read from the code and the docs, and
the sizes in the last section are estimates.

The owner wants the app to deal only with components, and a component system in the kit that hides three things:
frame layers (drawn parts the host or the renderer moves without drawing them again), keeping a part's prepared
drawing until what it shows changes, and perhaps fine-grained reactivity. "Component", "part" and "frame layer" are
the issue's words and are not in `GLOSSARY.md` yet.

## Verdict

1. **There is no tree.** A control is a struct its user holds. `NotebookApp` holds every control in fields, and
   places, routes events to, advances and draws each one by hand, in a fixed order written out in code.
2. **Every control draws at places in the app area.** The display list has no item that moves a group of items, so
   a part that moves is a part whose items are all built again with new numbers. This is the largest single
   obstacle to layers and to keeping drawing, and it sits in `drawing`, not in the kit.
3. **Nothing records what changed.** There is no revision count and no dirty flag anywhere in the workspace. The
   only checks are equality of a whole value after the fact: a whole `Frame` in the Apple hosts, a whole `Scroller`
   in the scroll view, and a `redraw` flag on each control's response that the app turns into "ask for a frame".
4. **The kit already knows where its own motion is.** `ScrollView`, `List`, `SidebarStrip`, `Sidebars`, `Row`,
   `Menu` and `Dialog` each hold the offset, spring or fade that moves them. What they lack is a way to say "this
   content, moved by this much" in place of drawing the content at the moved place.
5. **The kit is close to usable by another app, with two exceptions**: `SidebarStrip` and `Sidebars` hold Notebook's
   own arrangement, and the kit speaks the host contract directly.
6. **The smallest change** is a display item that holds a group with an offset and a key, which the kit's moving
   controls emit and the renderer keeps and moves. It touches about six crates and leaves the app's code nearly as
   it is. **A real component tree** moves the placing, routing, advancing and drawing that `notebook-app` does by
   hand, about 3,000 to 4,000 lines of it, into the kit, and reverses a choice `docs/design/controls.md` made on
   purpose.

## 1. The unit of interface today

**A control is a struct with the same few calls, and no trait.** `docs/design/controls.md:20-21` says so: "The kit
grows no trait that every control implements and no tree that owns them: a control's user holds it, and calls the
same few things on each." The calls are `place`, `handle_pointer` or `handle_event`, `handle_key`, `advance`,
`is_still`, `draw` and `describe` (`controls.md:23-31`). The kit's only public traits are `DescribesControls` and
`MenuItemKey` (`crates/interface-kit/src/describing.rs:193`, `menu.rs:16`).

`docs/architecture.md:205` says the opposite, "A tree of controls with layout, hit testing, focus and animation".
The code follows `controls.md`. The architecture's line is out of date.

- **State.** Each control owns its own: `List` holds its scroll view, its built rows, the marked, hovered and held
  row, a reveal, a glide and a swipe (`crates/interface-kit/src/list.rs:118-135`); `ScrollView` holds its offset,
  motion and momentum (`scroll_view.rs:30-48`). What a rule of the interface reads is in the interface model
  instead (ADR 0014; `docs/design/interface-model.md`, "What stays outside", lines 420-436).
- **Events.** The user passes them in. A control answers a response that says whether the event was its own, what
  it activated and whether it looks different: `ListResponse { taken, redraw, activated, haptic }`
  (`list.rs:83-92`), `ScrollResponse { taken, moved }` (`scroll_view.rs:63-68`). A control never talks to the
  host: what it wants of the host is drained by its user (`ScrollView::drain_requests`, `scroll_view.rs:265`).
- **Layout.** There is none in the general sense. The user gives each control a rectangle of the app area:
  `ListPlace { region, shown, .. }` (`list.rs:29-40`), `ScrollPlace { region, .. }` (`scroll_view.rs:52-59`),
  `Toolbar::place_at(top_left, room)`. Only `Row` lays out children, its buttons, side by side (`row.rs:429`), and
  `Dialog` and `Menu` lay out their own contents.
- **Drawing.** `draw(&self, .., &mut DisplayList)` pushes items at places in the app area. `List::draw` builds each
  row at `region.origin + row top - scroll offset` (`list.rs:419-437`) and wraps the rows in one `Clip`
  (`list/drawing.rs:13-28`).
- **Nesting** is by owning: a `List` owns a `ScrollView`, a `Dialog` owns a `TextField` or a `Calendar`, a `Row`
  owns `Button`s. A `Button` is data that a `Row` draws, not a control that draws itself (`button.rs:10-17`).
- **The one thing that looks like a tree is data, made on demand.** `ControlDescriptions` lists every control with
  its id, its parent, its role and its rectangle, in drawing order (`controls.md:46-68`). The app gathers it by hand
  in `crates/notebook-app/src/notebook_app/describing.rs:11-43`. `controls.md:765-768` records that a trait and a
  tree were weighed and turned down, because "the kit would be the general framework ADR 0009 rules out".

**The Notebook crates above the kit have the same shape.** `Toolbar`, `NoteList`, `NotesSidebarHeader`,
`NotebookSwitcher`, `SearchField` and `InfoSidebar` are structs with `place`, `handle_event`, `advance`,
`drain_requests`, `draw` and `describe` (`crates/notebook-notes-sidebar/src/note_list.rs:125-437`,
`crates/notebook-toolbar/src/toolbar.rs:59-289`). They are components in all but name, each holding kit controls.

**`NotebookApp` is the tree, written as code.** It holds each of them in a field (`notebook_app.rs:160-203`,
`notebook_app/sidebars.rs:26-45`) and does four things by hand:

| Job | Where |
|---|---|
| Offers an event to each in a fixed order: a dialog, an open menu, the search field, the note list, then the strip, the toolbar, the sidebars, the new note control, the list drag and the notebook view | `notebook_app.rs:421-449`, `notebook_app/pointer.rs:20-99` |
| Advances each to the frame's time, and places most of them again | `notebook_app/advancing.rs:7-32` |
| Drains each one's requests | `notebook_app/sidebars.rs:378-398`, `notebook_app/toolbar.rs:274` |
| Draws each, back to front | `notebook_app/drawing.rs:66-159` |

Placing is done again for every frame, not only when something changed: `advance_note_list` ends in
`keep_note_list_in_place`, which works out the rows from the library and gives them to the list each time
(`notebook_app/note_list.rs:56-105`, `:157-177`), and `place_info_sidebar_for_frame` builds the info sidebar's
scene anew (`notebook_app/info_sidebar.rs:18-75`). Each control then decides for itself what to keep: the list
keeps a built row until it leaves the region (`list.rs:379-382`).

`host-test-apps`' `ControlsApp`, the kit's second user, has the same shape in small: a `draw_frame` that pushes the
paper and calls one page's `draw` (`crates/host-test-apps/src/controls_app.rs:297-339`).

## 2. How one frame's display list is put together

`App::draw_frame` (`crates/host-contract/src/app.rs:16`) gives a `Frame` with two display lists, `display_list` and
`over_selection` (`app.rs:115-131`). In `NotebookApp` it is `draw_frame_for`, which advances and then calls
`drawing`, a function that takes the app by shared reference (`notebook_app/drawing.rs:55-64`, `:66`).

In order, back to front:

| What | Drawn by | Into |
|---|---|---|
| The paper, the note separators, each block in the viewport, the selection and the found word | `notebook_drawing::draw_viewport_with_moved_blocks` (`crates/notebook-drawing/src/viewport.rs:109-172`), called at `drawing.rs:79` | `display_list` |
| Composing underlines, the caret | `notebook-drawing`, at `drawing.rs:92-98` | `display_list` |
| The new note control and the pull | A kit `Row` each (`notebook_app/new_note_control.rs:116`, `new_note_pull.rs:90`) | `display_list` |
| The fade at the strip's bottom | `notebook-app` itself (`notebook_app/sidebar_strip.rs:147-165`) | over the notes |
| The sidebars' panels and hairlines | The kit: `SidebarStrip::draw` (`crates/interface-kit/src/sidebar_strip.rs:197`) or `Sidebars::draw_panel` (`sidebars.rs:360`) | over the notes |
| The note list, its fades on the strip, the notebook switcher, the header, the search field | `notebook-notes-sidebar`, through `draw_note_list` (`notebook_app/note_list.rs:192-211`) | over the notes |
| The info sidebar | `notebook-info-sidebar` (`notebook_app/info_sidebar.rs:149`) | over the notes |
| The toolbar and its menu | `notebook-toolbar` (`crates/notebook-toolbar/src/toolbar_drawing.rs:25-56`) | over the notes |
| The focus ring, open menus, a dialog and its scrim, the fade under the covered top | The kit and `notebook-app` (`drawing.rs:150-157`) | over the notes |

"Over the notes" is `over_selection` on a host that draws the selection itself, and the end of `display_list` on any
other (`drawing.rs:141-146`). So **`Frame::over_selection` is already a frame layer that the app names by hand**:
the Apple hosts draw it onto a second `CAMetalLayer` (`crates/host-apple/src/layer_drawing.rs:113-126`). It is the
one precedent, and it shows the cost of the app naming layers: an ability check in the app's drawing code.

**The natural edges**, where a part could be kept or become a layer, are the calls of `draw_over_notes` and the one
call that draws the viewport. Each already has an owner that knows when it changes:

- the notebook view's band (blocks, separators, selection), moved by the notebook's scroll view;
- the notes sidebar's panel and what is on it, moved by the strip or the sidebar's spring;
- the note list's rows, moved inside that by the list's own scroll view;
- the info sidebar, moved by the strip, with headers that follow the notebook's scrolling;
- the toolbar, already built as one group and wrapped in `Faded` and `Scaled` (`toolbar_drawing.rs:35-48`);
- a menu, a dialog and its scrim, which fade as one.

Under the desktop's arrangement the sidebars are already gathered into a display list of their own before being
pushed, so that chrome can fade them as one picture (`notebook_app/sidebars.rs:360-375`,
`notebook_app/chrome_fading.rs:138-155`). That is a part's drawing held as a value, three lines from being kept.

**Three things cross those edges** and would have to be undone or carried:

- The notebook view is not drawn in its own coordinates. `ViewportPicture::text_left` carries the strip's offset
  into every block's place (`viewport.rs:18-20`, `crates/notebook-app/src/environment.rs:31-34`,
  `notebook_app/sidebars.rs:99-110`), and the paper is filled over the whole app area (`viewport.rs:60-67`).
- The marked row of the list paints paper over a hairline that the list's user drew (`list/drawing.rs:120-133`,
  `controls.md:294-298`): two parts that only look right drawn in one pass, in order.
- The app reads its own display list back: `filled_with` finds the selection's and the found word's rectangles by
  their colour among the top-level items (`drawing.rs:83-84`, `:176-189`), for scripts. Wrapping the viewport's
  items in a group would hide them from it.

## 3. How motion is expressed today

**A scroll view holds its offset, and its user draws at it.** `ScrollView` keeps `offset: f64`
(`scroll_view.rs:36`). With `HostScroller` the host's scroller is the source: the platform moves its transparent
scroll view, the host sends `ScrollerMoved`, and the scroll view copies the offset (`scroll_view.rs:168-179`;
`crates/host-apple/src/scroller_host.rs:277-300`). With `AppMomentum` the scroll view makes the offset itself from
wheel, finger and momentum (`scroll_view.rs:180-185`, `:203-231`). Either way the offset reaches the display list
only because the user reads `offset()` or `content_origin()` (`scroll_view.rs:242-254`) and builds its content
there: "The user draws its content from `content_origin()`, clipped to the region with the display list's clip"
(`docs/design/scroll-view.md`, "The kit's scroll view", under "Drawing").

**`SetScroller` carries no content.** It carries a `Scroller`: name, axis, region, extent, offset, scroll bar and
how to apply a move (`crates/host-contract/src/scroller.rs:43-59`). The host learns where a region is and how long
it scrolls, and gives back an offset. It never learns what is drawn in the region. ADR 0015 says this in so many
words: the platform's scroller is "laid transparent over what the app draws", and "Everything it scrolls is still
drawn by our own code, in the same pass as the text." The scroll view sends a `SetScroller` only when the whole
`Scroller` differs from the one last told (`scroll_view.rs:301-311`).

**The sidebar strip holds its offset in a spring and uses no scroller.** `SidebarStrip` keeps a `StripSpring`, moves
it from a finger's events and lets it settle (`sidebar_strip.rs:49-56`, `:271-339`). Its offset reaches the display
list three ways, all through `places()` (`sidebar_strip.rs:175-192`):

1. `SidebarStrip::draw` fills the panels and hairlines at the moved places (`sidebar_strip.rs:197-224`).
2. The app reads `places().left` and `.right` and places the note list, header, switcher, search field and info
   sidebar there every frame (`notebook_app/note_list.rs:56-105`).
3. The app reads `places().middle` as the text column, so the notebook view's `text_left` moves
   (`notebook_app/sidebars.rs:99-110`, `:206-224`), and as the notebook scroller's region
   (`notebook_app/sidebar_strip.rs:95-107`), which is why a pan sends `SetScroller` each frame.

So during a pan the kit holds the one number that changes, and every part reads it and builds its items again. The
diagnosis on #265 measured that at about 0.5 ms a frame for the app, with the frames lost in presenting.

**The notebook view** has one more step: `notebook-view` keeps a whole-pixel viewport offset, and `notebook-app`
turns the scroll view's offset into it and draws the notes further up by the fraction left
(`notebook_app/notebook_view_scrolling.rs:103-113`, `viewport.rs:25-31`, `:323-333`).

## 4. How state reaches drawing, and where "what changed" is known

Two models, each changed in one way: content by edits that make patches (ADR 0003), and the interface model by
applying an action (ADR 0014). Drawing reads both and changes neither (ADR 0014, rule 5). Between them and the
frame sit the controls' own state and the app's caches: block layouts in a map (`notebook_app.rs:172`), the built
rows of a list, a button's laid out label.

**There is no revision count, dirty flag or generation anywhere.** A search of every crate's source for those words
finds nothing. What exists:

| What | Where | What it knows |
|---|---|---|
| A frame equal to the last one presented is not drawn | `crates/host-ios/src/frame_drawing.rs:148`, `crates/host-macos/src/host_views.rs:259` | The whole frame is the same, after it was built. Linux and the test host have no such check. |
| The frame kept while a far place is read | `notebook_app/kept_frame.rs`, `drawing.rs:68-70` (ADR 0013) | A whole `Frame` held and handed out again, for one reason only |
| `redraw` or `moved` on a control's response | `list.rs:87`, `row.rs:88`, `menu.rs:168`, `scroll_view.rs:67` and the rest | That this control looks different after this event. The app turns it into `HostRequest::Frame` and forgets which control it was. |
| `is_still` on a control | `controls.md:29` | Whether it moves with time, so its user asks for frames |
| The `Scroller` last told | `scroll_view.rs:39`, `:301-311` | Whether the host needs telling |
| The text column last laid out | `notebook_app/sidebars.rs:206-224` | Whether the width changed (lay out again) or only the place (a frame) |
| A list's looks | `list.rs:368-377` | A tuple of what a row's fill and border depend on, compared before and after an event to set `redraw` |
| The blocks an edit put | `notebook_app/search.rs:300` (`put: &HashSet<BlockId>`) | Which blocks a patch changed, used to lay those out again |
| Applying an action | `docs/design/interface-model.md:217` | "It asks for no frame. The shell asks for one whenever an action changed the model" |

So the knowledge of what changed exists at the moment of an event, per control, and is thrown away: every signal
collapses into "draw a frame", and a frame is the whole app area. Per part, the cheapest signal that already exists
is the control's own `redraw` and `is_still`. `List::looks` is the nearest thing to a declared dependency: a value
that names everything a part's drawing reads.

`docs/not-yet.md:110` already has the row "Redrawing only the part of a frame that changed", and names comparing a
display list with the last one as the means; `:265` has the strip's pan, naming frame layers in the host contract.

## 5. What a display list holds, and whether it compares cheaply

`DisplayList` is a `Vec<DisplayItem>` (`crates/drawing/src/display_list.rs:6-9`). An item is a filled rectangle
(plain, fading down or up, rounded), a shadow, a glyph run, a stroked path, or one of three groups that hold a
display list: `Clip`, `Faded` and `Scaled` (`display_list.rs:32-104`). Every place is in pixels of the app area.

- **Equality is derived and deep**: `#[derive(Clone, Debug, Default, PartialEq)]`. Comparing two lists walks every
  item, every glyph of every run (`Glyph { id, place }`, `display_list.rs:176-182`) and every step of every path.
  A font compares by pointer (`crates/drawing/src/font_data.rs:67-72`), which is cheap. For a screen of text that
  is a few thousand glyphs: linear, with no early answer when the lists are equal. The Apple hosts do exactly this
  once a frame already.
- **It cannot be hashed.** No type in it derives `Hash`, and its numbers are `f32`, which has none. A hash would
  need the bits of each float written by hand. `Eq` is missing for the same reason.
- **There is no item that moves a group.** `Scaled` scales about a point (`display_list.rs:96-103`); nothing
  translates. A glyph run has an `origin` its glyphs are measured from (`display_list.rs:169-170`), so text can move
  by one number, and `ParagraphLayout::draw` uses that (`crates/text-layout/src/paragraph.rs:195-214`), but it
  clones the run's glyphs into the list each frame. Rectangles and paths have no such origin.
- **Because places are absolute, two drawings of the same part at two offsets are unequal in every item.** Equality
  therefore finds "nothing changed" but never "only moved", which is the case a pan and a scroll are.
- **No item has a name or a key.** The renderer walks the list anew each frame into one scene
  (`crates/drawing-vello/src/graphics_card.rs:133-140`, `display_list_drawing.rs:125-137`) and keeps only fonts and
  glyph pictures between frames (`graphics_card.rs:78-91`).

## 6. What is specific to Notebook in the kit

The kit holds no Notebook type and depends on `drawing`, `geometry`, `host-contract` and `text-layout`
(`crates/interface-kit/Cargo.toml`); a check enforces that (`docs/architecture.md`, rule 2). The only mentions of
notes in its source are three doc comments. What would still get in another app's way:

- **`SidebarStrip` is Notebook's phone layout.** Three parts, the left one the screen's width, the right one 0.6 of
  it (`sidebar_strip.rs:58`), a hairline 9 in from the left part's right edge that fades in below the covered top
  (`sidebar_strip.rs:218-255`, theme sizes `strip_hairline_*`, `theme.rs:137-141`). `Sidebars` is likewise one
  arrangement, a sidebar on each side with buttons that open them. A general kit would have a strip of any parts,
  or a pager, and leave the hairline to its user.
- **The theme is one struct of every control's values**, with `LIGHT` and `DARK` holding Notebook's paper and ink
  (`theme.rs:328`, `:398`). Another app can make its own `Theme`, but must fill every field.
- **The kit speaks the host contract**: controls take `HostEvent` and push `HostRequest`. Another app must be an
  `App` on these hosts. That is by design (ADR 0006), not a fault, but it means "usable by other apps" is "usable by
  other apps on this host contract".
- **Scroller names and control ids are `&'static str`** (`controls.md:62`, `scroll-view.md` "A name as a string the
  app makes at run time"). A component made from data, such as one per document, cannot name a scroller.
- **There is no layout to reuse.** Every size comes from `ControlSizes` and every place from the user. An app with
  a different arrangement writes its own placing code, as `notebook-app` does.
- **The glue is Notebook's.** Focus order, the order events are offered in, which menu is on top, when text input
  starts and stops: all in `notebook-app` (`controls.md:206-207`). Another app writes these again.

## 7. Judgment

### The smallest change: a moved group in the display list, emitted by the kit

Add one display item, a group with a key, an offset and a clip, whose items are in the group's own coordinates.
The kit's moving controls emit it; nothing above them names a layer.

| Crate | Change |
|---|---|
| `drawing` | The new item. Small. |
| `drawing-vello` | Draw it translated on the processor, so stored test images stay as they are. On the graphics card, keep a group's scene or texture by its key while its items are equal, and compose it at its offset. This is the real work, and the diagnosis on #265 lists what vello_gpu 0.4.0 allows. |
| `interface-kit` | `List::draw` builds rows from 0 and wraps them in a group at `content_origin()`. `SidebarStrip` gains a way to draw each part as a group at its place: its user hands it the part's content, as `draw_faded_chrome` is handed a display list today. `Row`, `Menu` and `Dialog` wrap themselves likewise. A few hundred lines. |
| `notebook-drawing`, `notebook-app` | The viewport drawn in the text column's coordinates, with `text_left` and the scroller's fraction moved out to the group's offset; the paper split from the notes; `filled_with` reading inside the group. Perhaps 200 lines, but it touches the code scripts read. |
| `host-contract`, `host-apple`, `host-ios` | Only if the platform is to move a group as a `CALayer` with no frame from the app. Then `Frame` or `SetScroller` must name the group, and this stops being the smallest change. |

Equality of a group's items is then the test for "drawn again": it is the check the Apple hosts already make, done
per group, and it works because a group's items no longer hold the offset. No dirty flags are needed for this
step, and a stale part cannot happen, since nothing is trusted to say it changed. Its cost is that every part's
items are still built each frame, which the diagnosis measured at well under a millisecond.

What this does not give: the app still calls each control by hand; the kit decides layers only for what its own
controls move; the notebook view becomes a group only because `notebook-app` wraps it.

### The larger change: a component tree

A trait, a tree the kit owns or walks, and a frame the kit assembles. It would move out of `notebook-app`:

- the order events are offered in, and hit testing (`notebook_app.rs:421-449`, `pointer.rs:20-99`, `kind_of_hit` at `pointer.rs:177`);
- the step before drawing, as far as it advances and places controls (`advancing.rs`);
- draining requests and gathering wakes (`sidebars.rs:378-398`, `wakes.rs`);
- the drawing order and the choice of `over_selection` (`drawing.rs:135-159`);
- gathering the descriptions and marking the focus (`describing.rs`, `keyboard_focus.rs`).

That is the glue among the 46 files of `notebook_app/`, by a rough count 3,000 to 4,000 of the crate's 9,300
lines, rewritten against a new kit interface. It also rewrites the four crates of layer 4 as components, the kit's
controls behind the trait, `host-test-apps`, and every test in `interface-kit` that calls a control directly. And
it needs three decisions that the current design made the other way:

- **A component reaches app state somehow.** Today the app passes each control exactly what it needs at `place`.
  A tree needs either a context every component can read, messages back up, or downcasting, which
  `controls.md:765-768` names as the reason the tree was turned down.
- **ADR 0009 says the kit "is not a general framework and will not grow into one".** A tree with layout and change
  tracking is one. The record would need to be replaced, not amended.
- **ADR 0014 keeps the interface model's fields private and changed only by actions.** Fine-grained reactivity
  wants to know which field a part read. That needs either the model split into watched values, or a coarse
  revision per field group that `apply` raises. The second fits ADR 0014 as it stands; the first changes its type.

### A middle step worth naming

Between the two: keep controls as structs, and give each layer 4 crate's top struct (`NoteList` with its header,
`InfoSidebar`, `Toolbar`) and the notebook view one shared small trait, "draw yourself in your own coordinates, and
say whether you look different since last asked". The app still holds and places them, but hands the kit a list of
`(part, place)` each frame, and the kit builds the frame, the groups and the `over_selection` split. This removes
the ability check from the app's drawing and gives the kit the naming of layers, at perhaps a quarter of the tree's
cost. It is the smallest step at which "the kit, not the app, decides what is a frame layer" is true of the whole
frame and not only of the kit's own controls.

### What could not be determined

- Whether equality per group is fast enough on the phone. It was not measured, and this task ran nothing.
- Whether vello_gpu can keep and move a group cheaply enough, or whether each group must be a texture, and what
  that costs in memory. The diagnosis on #265 read the library's source; no code here tried it.
- How many stored images and scripts would change if groups were drawn on the processor by translating. In
  principle none; anti-aliasing at a fractional offset could differ from today's absolute places.
- How the platform's selection views and the text input view on iOS, which sit between the two layers today, fit
  with more than two layers. Not read in depth.
- Whether the info sidebar, whose headers follow the notebook's scrolling while the panel follows the strip
  (`notebook_app/info_sidebar.rs:27-54`), is one part or two.
- What the owner means by a component in detail: a retained object with identity, or a function of state run each
  frame. The code today is the first kind, placed every frame as if it were the second.
