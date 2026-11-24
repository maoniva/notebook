# Prototype: the notes sidebar with search as a component tree

For issue 287, feeding the grilling in issue 288. Built and measured on Linux on 24 November 2026, on the branch
`prototype/component-tree-sidebar` from `phase-3-sync`. The code is throwaway and is never merged.

**The question.** Is a component tree with Taffy and reactive values pleasant to write and fast enough?

**The answer.** Fast enough by a wide margin, and mostly pleasant. On the large generated library a key press in the
search field becomes a frame in about 40 µs of the app's time, with one component drawn again. Typing never waits for
the search. Scrolling one step draws only the row that comes into view, in about 90 µs. Hovering draws one or two rows.
The awkward parts are small and have clear fixes; they are the questions at the end.

## What was built

All of it is in `apps/prototype-component-tree-sidebar/` (about 2,200 lines with the measuring driver and the second shape).

| File | What it is |
|---|---|
| `src/reactive.rs` | The pull-only graph of issue 286: reactive value, derived value, worker value, the check switch, and a panic for a write while a derived value runs. About 200 lines of code for the first three parts and 160 for worker values. |
| `src/tree.rs` | The component tree: the `Component` trait, a `Node` the kit keeps for each component, layout with Taffy 0.15.1, events routed by hit testing, hover and focus. |
| `src/group.rs` | The `Group` of issue 284 in its smallest form (offset, opacity, key, content number, shared items) and drawing it straight through into today's display list. |
| `src/sidebar.rs` | The screen as the app would write it: the interface model with one reactive value per field, the search field, the note list, the note row and a text leaf. |
| `src/library.rs` | A storage thread of the app's own that reads the library file and answers worker values. |
| `src/description.rs` | The second shape tried: a function that rebuilds a light description every frame. |
| `src/main.rs` | The app on the host contract, a window mode, and a driver with no window that measures. |
| `run-window-linux.sh` | Runs the window under Xvfb, drives it with `xdotool` and takes screenshots. |

How it fits together:

- **A component** implements `Component`: its Taffy `Style`, its children, a `measure` for a leaf, `draw` into a list
  of display items in its own coordinates, and `pointer`, `scroll` and `key`. The kit wraps it in a `Node`, which holds
  its size as a reactive value, whether it is hovered or focused as reactive values, and its drawing as a derived value.
- **Drawing is a derived value.** A component's drawing runs again only when something it read changed: its size, a
  value of the model, its own data, or whether it is hovered. Whether a component is hovered is read through the draw
  context, so a component that never asks never draws again on hover.
- **The frame** is a tree of groups, one per component, keyed by the node and carrying the revision at which its
  drawing last changed as its content number. Its own items are shared with the kept drawing, not copied. The groups are
  then drawn straight through into today's display list, as a renderer without layers would.
- **The note list places its rows itself.** It shows only the rows in view, keeps a row's node by its note while it
  stays in view, and gives each row a rectangle. Taffy lays out each row's inside as a root of its own. A scroll changes
  only the rectangles, so a row that moves is not drawn again.
- **The search is a worker value.** Its inputs are the search text (a reactive value of the model) and the notebook's
  notes (another worker value). It runs on the storage thread. While pending, the list shows its last value. An answer
  to a request that is no longer the latest is dropped, and work that sees it was overtaken stops before it starts.
- **The interface model** is a plain struct; applying an action gives a new one, and the shell stamps one reactive
  value per field by comparing, taking the struct apart with no field left out (issue 286).

## How to run it

From the worktree's root, after `livetree task large-library`:

```sh
livetree task --heavy -- cargo build --release -p prototype-component-tree-sidebar
L=/var/tmp/notebook-rust/generated-libraries/version-14-0c091073/large.sqlite
target/release/prototype-component-tree-sidebar measure $L                      # the table below, and rendered images
target/release/prototype-component-tree-sidebar measure $L --repeat 100         # the notes repeated: 24,000 rows
target/release/prototype-component-tree-sidebar measure $L --search-delay-ms 300  # a slow search
target/release/prototype-component-tree-sidebar measure-description $L          # the second shape
PROTOTYPE_CHECK_READS=1 target/release/prototype-component-tree-sidebar measure $L  # with the check switch
livetree task -- apps/prototype-component-tree-sidebar/run-window-linux.sh $L   # the real window under Xvfb
```

The measuring driver writes images to `/var/tmp/notebook-rust/component-tree-sidebar/`, and the window script writes
screenshots and its log to `.../window/`. Three images are kept beside this file:

![The real window under Xvfb, after typing "quiet"](prototype-component-tree-sidebar/window-searched.png)
![The real window after scrolling, with a marked row and a hovered row](prototype-component-tree-sidebar/window-scrolled-marked-hovered.png)

`prototype-component-tree-sidebar/rendered-hovered-and-marked.png` is the same screen from the driver with no window,
drawn by vello on the processor at scale 2.

## The numbers

Release build, the large generated library (240 notes, 20,152 blocks), a sidebar 300 by 760 pixels, about 14 rows in
view. Load average about 1 on 12 cores; no quiet lease. Times are the app's own work: handling the event, starting
worker values, layout, building the groups and drawing them straight through into a display list. They leave out the
renderer.

**What draws again, and how long a frame takes** (one run; other runs agree within tens of microseconds):

| Step | Drew again | By component | Layout µs | Build µs | Event to frame µs |
|---|---|---|---|---|---|
| First frame, notes pending | 3 | sidebar, search field, note list | 27 | 311 | 349 |
| Notes arrive: first full frame | 40 | note list 1, note row 13, text 26 | 961 | 37 | 1015 |
| Nothing changed | 0 | | 36 | 5 | 72 |
| Type one letter | 1 | search field | 16 | 47 | 78 |
| A result arrives | 13 | text 13 (each row's second line becomes the words found) | 1272 | 16 | 1307 |
| Clear the search | 14 | search field 1, text 13 | 818 | 23 | 854 |
| Scroll one step (40 px) | 3 | note row 1, text 2 (the row coming into view) | 90 | 7 | 106 |
| Pointer onto a row | 1 | note row | 22 | 4 | 33 |
| Pointer to the next row | 2 | note row 2 | 16 | 4 | 26 |
| Pointer moves within a row | 0 | | 14 | 2 | 23 |
| Click a row | 2 | note row 1 (marked), search field 1 (loses focus) | 14 | 5 | 25 |

Drawing the groups straight through into a display list takes 4 to 15 µs; 45 groups make 78 display items.

**Repeated:**

| | Large library | Notes repeated to 24,000 rows | Search slowed by 300 ms |
|---|---|---|---|
| Typing, 40 letters, key to frame, median (slowest) | 39 µs (136) | 40 µs (121) | 55 µs (117) |
| Layout while typing, median | 15 µs | 15 µs | 30 µs |
| A result arriving, median | 1309 µs | 1312 µs | 1444 µs |
| Scrolling, 60 steps, event to frame, median (slowest) | 87 µs (179) | 88 µs (125) | 83 µs (136) |
| Components drawn again per scroll step, median (most) | 3 (3) | 3 (3) | 3 (3) |

- **Typing never waits for the search.** With the search slowed by 300 ms, a key still becomes a frame in 55 µs; the
  list keeps the last rows until the answer comes. Two letters typed before an answer: the first request is overtaken,
  and its answer, or its work, is dropped (`answers dropped as stale: 1`).
- **The cost that remains is text layout.** A frame where rows show new text costs about 1 to 1.3 ms, nearly all of it
  laying out 13 to 26 paragraphs with parley, about 45 µs each. Layout by Taffy itself is tens of microseconds.
- **On the real host** (the window under Xvfb, drawn by the software driver), a key press reached the screen in 5.5 to
  18 ms, of which the app took 0.1 to 0.5 ms for a letter (1.5 ms for Escape, which lays out 13 rows' text again) and the software renderer the rest. The frame showing the search's answer
  followed 15 ms after the letter's frame. The frame log is `.../window/run.log`.
- **The check switch** works out every derived value again each frame. It costs about 0.75 ms a frame on this screen,
  mostly text layout again. With a planted mistake (a row reads whether it is marked without tracking it,
  `PROTOTYPE_MISS_A_READ=1`), the switch fails on the click that marks the row: `the derived value 'note row' kept a
  value that differs from working it out again`. Without the switch, the same mistake leaves the row unmarked.

**The second shape** (`measure-description`): a function builds a light description of the sidebar each frame, Taffy
lays out a new tree each frame, and a drawing is kept per key while what it draws from compares equal. Typing median
57 µs, scrolling median 102 µs, nothing changed 62 µs: about 1.2 to 1.5 times the kept tree, still far inside a frame.

**Lines of code.** The counts below are lines that are not blank and not comments.

| | Lines |
|---|---|
| Prototype, the screen as components (`sidebar.rs`) | 407 |
| Prototype, the kit (`reactive.rs`, `tree.rs`, `group.rs`) | 737 |
| Today, the notes sidebar crate for this screen (`note_list.rs` and `note_list/`, `search_field.rs`, `note_list_rows.rs`, `search_snippet.rs`, `row_date.rs`) | 806 |
| Today, `notebook-app`'s glue for it (`notebook_app/note_list.rs`, `notebook_app/search.rs`) | 722 |
| Today, the kit controls it uses (`list.rs` and `list/`, `text_field.rs` and `text_field/`, `scroll_view.rs`) | 2,940 |

The numbers do not compare like for like. Today's screen does much more: swiping, revealing and row actions, the
platform's text input, a selection and the clipboard in the field, describing controls for scripts, keyboard focus
order, deleted notes and the host's scroller. What does compare: the 722 lines of glue in `notebook-app` that place,
route events to and draw these controls in order have no counterpart in the prototype, because the tree does that. A
component's own drawing is about as long as today's.

## What was pleasant

A component reads values and draws; nothing tells it to draw again. The hover rule, the marked row and the list that
keeps its last rows each needed no code beyond the read:

```rust
fn draw(&self, cx: &DrawContext<'_>, items: &mut Vec<DisplayItem>) {
    let fill = if self.marked.get() {
        Some(MARKED)
    } else if cx.hovered() {
        Some(THEME.hovered_fill)
    } else {
        None
    };
    // ... a rounded fill and the divider, in the row's own coordinates
}
```

A worker value reads like a derived value whose work runs elsewhere:

```rust
let shown: Rc<Worker<ShownRows>> = Rc::new(Worker::new(
    "search input",
    move || (search_text.get(), notes.with(|notes| notes.latest().cloned())),
    move |(text, notes), request| match notes {
        None => request.answer(ShownRows::Nothing),
        Some(notes) if text.is_empty() => request.answer(ShownRows::Notes(notes)),
        Some(notes) => library.search(text, notes, request),
    },
));
```

- Taffy laid out the panel, the field, the list and a row's two lines with a few styles and no arithmetic of our own.
- Drawing in a component's own coordinates removed every "place in the app area" sum.
- The check switch found a planted missed read at once, on the first frame where it mattered.
- Keying rows by note made scrolling and new search results draw only what changed with no work in the list.

## What was awkward

- **Cloning values into closures.** Every derived value and text leaf needs its own clones of what it reads:

  ```rust
  let marked = {
      let (data, marked_note) = (data.clone(), marked_note.clone());
      Derived::new("row marked", move || marked_note.get() == Some(data.with(|data| data.note_row)))
  };
  let title = {
      let data = data.clone();
      Text::new(TITLE, THEME.ink, move || data.with(|data| data.title.clone()))
  };
  ```

  About a third of `NoteRow::new` is this. It is the price of `Rc` handles with no arena (issue 286 chose them).
- **Telling Taffy a leaf must be measured again** needed a method of its own, `measure_stamp`, which the text leaf
  answers with its layout's revision. Forgetting it gives a stale size, and the check switch does not catch it, since
  it checks only derived values.
- **A worker value must hold exactly what the component shows.** The first try had one worker for the search hits and
  a derived value choosing between hits and all notes. When the text went from empty to one letter, the hits' last
  value was the empty answer for no text, so the list went blank while the search ran. One worker value for "the rows
  the list shows" fixed it. The rule "pending shows the last value" holds only if the last value is the last thing
  shown.
- **An answer that can be given at once** (no text: all notes) went through the channel and the wake like any other,
  which cost a whole extra frame with the old rows. The kit now takes in answers that are already there right after
  starting work, within the same frame.
- **The virtual list** had to keep its row nodes in a map by note, and make each row a Taffy root of its own. It is
  about 40 lines and every scrolled list would need the same: a kit component for it is wanted.
- **Taffy's style type** is long to write (`taffy::Size { width: length(0.0), height: auto() }`), and its API changed
  between 0.9 and 0.15 (alignment became constants, measuring goes through `compute_leaf_layout`).
- **Actions** reached the shell through an `Rc<RefCell<Vec<Action>>>` handed to each component that sends one.
- **The second shape** was shorter for a row (no clones, no derived values), but its kept drawing compares a value per
  component (`Look`) that the app must write out by hand, which is the tracked reads done again by hand; a component's
  own state (the list's scroll offset, a worker value) has nowhere to live between frames without a keyed store that is
  the kept tree again; and it lays out the whole tree every frame. The kept tree was kept.

## What was not verified

- The Mac and the iPhone: Linux only, and the window only on the software driver under Xvfb.
- The platform's text input. The field takes keys with text straight from key events; no text input document, no
  input method, no selection, no clipboard.
- The host's scroller and momentum: the list scrolls by wheel lines only, and sends no `SetScroller`.
- A renderer that keeps layer groups: the groups are drawn straight through. The content numbers were not checked
  against the items.
- Keyboard focus order, describing controls for scripts, accessibility.
- Memory, and how values are dropped when a component goes away, beyond rows leaving the view.
- Speed under a quiet lease, and on the Mac. The search here is a simpler query than the store's: it needs every word
  in one block, not anywhere in the note.

## Questions for the owner (issue 288)

1. **The shape of a component.** (a) A tree of components kept between frames, each a trait object with its kept
   drawing; (b) a function that rebuilds a light description each frame, with drawings kept by key. *I would pick (a)*:
   it is where reactive values, worker values and content numbers have an owner, and it was faster.
2. **How a component reaches the graph.** (a) One graph per interface thread, reached without a handle (the
   prototype); (b) a handle passed to every component. *I would pick (a)*: there is one interface thread, and it keeps
   component code short.
3. **Who owns a value.** (a) The component that made it, in an `Rc`, dropped with it (the prototype); (b) an arena
   with an owner per component and `Copy` handles, which removes the clones but needs disposal. *I would pick (a)* for
   now, and look again at (b) if the clones grow tiresome across the whole app.
4. **How Taffy learns a leaf must be measured again.** (a) A stamp the component gives (the prototype); (b) the kit runs
   `measure` as a tracked read, like drawing, and marks the leaf dirty when a read changes. *I would pick (b)*: it cannot
   be forgotten, and the check switch would cover it.
5. **Whether components see Taffy's types.** (a) Taffy's `Style` directly (the prototype); (b) a small style type of
   the kit's own that maps onto Taffy. *I would pick (b)*: Taffy changed its API between minor versions, and the app
   needs few of its options.
6. **Scrolled lists.** (a) Each list places its rows itself, as here; (b) a kit component for a list of rows by key
   that shows only what is in view and lays out each row with Taffy. *I would pick (b)*, built from the prototype's
   note list.
7. **How a component sends an action.** (a) A queue the app hands to each component (the prototype); (b) the kit's
   context sends an action of the app's type, with the tree generic over that type. *I would pick (b)*.
8. **Hover and focus.** (a) The kit holds a reactive value per component, read through the draw context only by
   components that ask (the prototype); (b) one reactive value for the hovered component, which every component
   compares with itself. *I would pick (a)*: one stamp per change, and only the two rows involved draw again.
9. **Which components are groups.** (a) Every component emits a keyed group with its content number (the prototype:
   45 groups, 5 µs to draw straight through); (b) only components that declare a layer. *I would pick (a)* for the
   display list, with the renderer keeping only the groups that declare a layer (issue 284 leaves that to the kit).
10. **A worker value's value.** Should the kit's spec state the rule found here, that a worker value holds exactly what
    its component shows, so that pending shows the last thing shown? *I would say yes*, and also that answers already
    there are taken in within the frame that started the work.
11. **The check switch's reach.** It covers derived values only. Should it also lay out every leaf again (with question
    4's (b)) and compare each frame's groups with their content numbers (issue 284's check)? *I would extend it to
    both*, in the test host only; it costs about 0.75 ms a frame here.
12. **Text input in the field.** The prototype skipped it. The kit component for a text field must own a text input
    document and the platform's input; how it hands that to the host (the app's `text_input` today) is still open.
    *I would make the focused component that owns a document answer the host's `text_input`*, so the app checks
    nothing.
