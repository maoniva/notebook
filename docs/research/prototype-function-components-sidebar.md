# Prototype: screens as functions on an arena of values

For issue 309, feeding the spec in issue 308. Built and measured on Linux on 24 November 2026, on the branch
`prototype/function-components-sidebar` from `prototype/component-tree-sidebar` (issue 287, written up in
`prototype-component-tree-sidebar.md`). The code is throwaway and is never merged.

**The question.** Is the notes sidebar pleasanter to write when a screen is a function that runs once and returns kit
pieces with what they show and do attached, on values owned by a component's scope with handles that copy freely,
than as structs behind a trait with shared handles? Is it as fast? Can a handle read after its component is gone be
made a compile error, or only a failure at run time, and at what cost? The owner added three questions while it was
built: would functions on `Rc` handles do as well (shape C), how few closures can the design get away with, and can
the dead-handle mistake be closed by the shape of the kit, bounds and a check.

**The answer.** Yes, and exactly as fast. The same screen drew again exactly the same components with the same
times, and its window is pixel for pixel the first prototype's. The note row went from 76 lines with 3 capturing
closures and 6 handle clones to 25 lines with 1 closure and none. Lifetimes can make the dead handle a compile error
(shape B compiled and ran on a slice with 3 `unsafe` blocks), but at a cost on every signature, and cheaper rules
close the same mistakes in screen code: values hold only `Send` data, actions are `Send`, a row is set up by a plain
`fn` given `Copy` props, values are made only while setting up, and a source check for the rest. With those, every
planted mistake is a compile error or a check failure, and a dead read left anyway fails loudly naming the value, the
line that read it and the scope it died with. I recommend functions on an arena with those rules.

## What was built

All of it is in `apps/prototype-function-components-sidebar/`, beside the first prototype, whose library thread,
groups, measuring driver and window script were copied.

| File | What it is |
|---|---|
| `src/graph.rs` | The pull-only graph of issue 286 with two kinds of handle on one tracker: arena handles (`Reactive`, `Derived`, `Worker`, each `Copy` and not `Send`) in scopes, and the first prototype's `Rc` handles (`rc::Reactive`, `rc::Derived`, `rc::Worker`) for shape C. Scopes and their guards, the dead-read failure, the set-up rule, the `strict` bounds. |
| `src/kit.rs` | The kit: `Piece` and its builders (`column`, `row`, `text`, `search_field`, `list`, `component`), the kit's own `Style` mapped onto Taffy, the kept tree, events, groups. The leaves (text, search field, list of rows by key) are structs behind a private `Leaf` trait. |
| `src/sidebar.rs` | Shape A: the whole screen as functions on arena handles. |
| `src/sidebar_rc.rs` | Shape C: the note list and the note row as functions on `Rc` handles; the rest is shape A's. |
| `src/mistakes.rs` | The planted mistakes, chosen by `PROTOTYPE_MISTAKE` or cargo features. |
| `src/lifetimes.rs` | Shape B, a second program: handles that borrow from their scope, on one row, its press, and the list of rows by key. |
| `src/library.rs`, `src/group.rs`, `src/main.rs`, `run-window-linux.sh` | Copied from the first prototype and adapted: storage thread, groups, app on the host contract, driver, window script. |
| `xtask/src/checks/handle_escapes.rs` | A sketch of a `cargo xtask check` rule, `handle-escapes`, over the prototype's screen files. |

How it fits together:

- **A screen is a function that runs once.** It makes values and returns pieces; the kit mounts the pieces into a
  tree it keeps between frames, as before. Each piece's drawing is a derived value, measuring a leaf is a tracked
  read (decision 5 of issue 288, built here), and the frame is groups drawn straight through, as before.
- **Values live in an arena on the interface thread.** A handle is an index, a generation and where it was made:
  16 bytes, `Copy`, not `Send`. A value belongs to the scope that is current when it is made. The kit gives each list
  row a scope of its own, held by the row's node, so a row leaving the view drops its values. A value made outside a
  component's set-up, such as in an event handler or inside a derived value's run, panics naming it.
- **A dead read fails loudly.** A dropped value is marked so that whatever read it runs again at once, and the read
  panics: `the value `row data`, made at src/kit.rs:732:9, was read at src/mistakes.rs:76:106 after its scope
  `list row 240` was dropped`. Kit-made values name the kit's line; the scope's name says which row.
- **Events take values.** `on_press(Action::Mark(note))` takes the action itself; `search_field(..., Action::SearchEdited)`
  takes a plain function from the kit's `Edit` to an action; `on_press_with(closure)` exists for the rare case.
- **Properties take handles.** `text(TITLE, ink, data.map(|row| row.title.clone()))` takes a handle with a plain
  function that captures nothing; `fill_from(marked, row_fill)` takes a handle and a plain function of the value and
  the drawing context; `draw(row_divider)` takes a plain function. A capturing closure is needed only for a derived
  value or a worker value.
- **A row is set up by a plain function given props:** `list(ROW_HEIGHT, rows, model.marked_note, note_row)`.

## How to run it

From the worktree's root, after `livetree task large-library`:

```sh
livetree task --heavy -- cargo build --release -p prototype-function-components-sidebar -p prototype-component-tree-sidebar
L=/var/tmp/notebook-rust/generated-libraries/version-14-0c091073/large.sqlite
B=target/release/prototype-function-components-sidebar
$B measure $L                                   # shape A: the table below and rendered images
$B measure $L --shape c                         # shape C
$B measure $L --repeat 100                      # 24,000 rows; --search-delay-ms 300 for the slowed search
$B measure-reads /dev/null                      # the cost of one read, arena against Rc
PROTOTYPE_MISTAKE=handle-past-row $B measure $L # a planted mistake; PROTOTYPE_CHECK_READS=1 adds the check switch
livetree task -- apps/prototype-function-components-sidebar/run-window-linux.sh $L
livetree task --heavy -- cargo check -p prototype-function-components-sidebar --features strict,mistake-handle-in-value
livetree task --heavy -- cargo run -p prototype-function-components-sidebar --bin prototype-lifetimes
livetree task --heavy -- cargo xtask check handle-escapes
```

The scripts used for the numbers are `/var/tmp/notebook-rust/function-components-sidebar/run-all.sh` (both
prototypes and shape C, three libraries, two rounds) and `mistakes.sh`, which are not on the branch.

![The real window under Xvfb, after typing "quiet"](prototype-function-components-sidebar/window-searched.png)
![The real window after scrolling, with a marked row and a hovered row](prototype-function-components-sidebar/window-scrolled-marked-hovered.png)

Both screenshots are byte for byte the first prototype's (the same MD5), from the window titled "PROTOTYPE function
components sidebar".

## The numbers

Release build, the large generated library (240 notes), a sidebar 300 by 760 pixels, the same machine and session
for all three, load average 0.5 to 2.3 on 12 cores, no quiet lease. Each cell: components drawn again / event to
frame µs in two rounds. Times are the app's own work, without the renderer, measured as the first write-up did.

| Step | First prototype (structs, `Rc`) | Shape A (functions, arena) | Shape C (functions, `Rc`) |
|---|---|---|---|
| First frame, notes pending | 3 / 1900, 360 | 3 / 312, 336 | 3 / 247, 284 |
| Notes arrive: first full frame | 40 / 1078, 1204 | 40 / 1028, 1045 | 40 / 1020, 1072 |
| Nothing changed | 0 / 68, 52 | 0 / 78, 61 | 0 / 58, 75 |
| Type one letter | 1 / 78, 94 | 1 / 77, 78 | 1 / 77, 78 |
| A result arrives | 13 / 1416, 1311 | 13 / 1342, 1305 | 13 / 1300, 1308 |
| Clear the search | 14 / 918, 866 | 14 / 930, 908 | 14 / 849, 918 |
| Scroll one step (40 px) | 3 / 112, 116 | 3 / 115, 109 | 3 / 155, 127 |
| Pointer onto a row | 1 / 29, 28 | 1 / 29, 30 | 1 / 29, 29 |
| Pointer to the next row | 2 / 26, 25 | 2 / 26, 26 | 2 / 26, 25 |
| Pointer moves within a row | 0 / 24, 23 | 0 / 24, 25 | 0 / 24, 24 |
| Click a row | 2 / 28, 26 | 2 / 27, 28 | 2 / 27, 26 |

**Repeated**, the mean of two rounds' medians (the slowest of both rounds):

| | First prototype | Shape A | Shape C |
|---|---|---|---|
| Typing, 40 letters, key to frame, large library | 40 µs (123) | 43 µs (141) | 42 µs (135) |
| Typing, notes repeated to 24,000 rows | 41 µs (144) | 44 µs (164) | 42 µs (209) |
| Typing, search slowed by 300 ms | 57 µs (156) | 52 µs (156) | 54 µs (146) |
| A result arriving, large library | 1320 µs | 1383 µs | 1328 µs |
| Scrolling, 60 steps, event to frame, large library | 89 µs (228) | 96 µs (123) | 94 µs (139) |
| Scrolling, 24,000 rows | 88 µs (146) | 96 µs (145) | 91 µs (132) |
| Scrolling, search slowed | 141 µs (277) | 91 µs (181) | 97 µs (184) |
| Components drawn again per scroll step, median (most) | 3 (3) | 3 (3) | 3 (3) |

- **The three are the same speed.** Differences are within run-to-run noise (the first prototype's 1900 µs first
  frame and 141 µs slowed scroll are each one slow round). Text layout is still nearly all of a frame that shows new
  rows.
- **One read costs more in the arena, and it does not show.** `measure-reads`, one million reads: after a first warm-up
  round, an arena read takes 12 to 13 ns and an `Rc` read 5 ns; inside a derived value's run 14 ns against 6 ns; a
  derived value 16 ns against 8 ns. The arena's read finds the slot, checks the generation, clones the slot's `Rc` and checks its type; a slot
  map of typed storage would remove most of that, which this prototype did not try.
- **Memory.** After scrolling, shape A holds 244 arena values (210 in shape C, whose row values are `Rc` handles
  outside the arena) and 92 derived values in all three. Rows that leave the view drop their values in both.
- **On the real host** (Xvfb, the software renderer): a key reached the screen in 5.5 ms, of which the app took 0.2
  ms; the search's answer was on screen 30 ms later. The frame log is
  `/var/tmp/notebook-rust/function-components-sidebar/window/run.log`.

**Lines of code** (not blank, not comments, counted as the first write-up did):

| | Lines |
|---|---|
| First prototype, the screen (`sidebar.rs`) | 407 |
| of which the text leaf and the search field, which move into the kit in shape A | 94 |
| First prototype, the note row / the note list | 76 / 99 |
| Shape A, the screen (`sidebar.rs`, with the same model, actions and rows code) | 185 |
| Shape A, the note row (12, with its fill and divider functions 25) / the note list with `shown_rows` and its empty label | 25 / 28 |
| Shape C, the note row / the note list with `shown_rows` | 12 / 21 |
| First prototype, the kit (`reactive.rs`, `tree.rs`, `group.rs`) | 737 |
| Shape A, the kit (`graph.rs` less its `Rc` part, `kit.rs`, `group.rs`) | 607 + 739 + 85 = 1,431 |
| of which the leaves: text, search field, list of rows by key | 231 |
| of which the arena, scopes, three handle kinds and `Readable` beyond the first prototype's graph | about 250 |
| Shape B, the kit slice / the screen slice | 154 / 25 |

The kit grew because the leaves and the list's placing moved into it from the screen (the first prototype's list
placed its own rows), and because the arena and scopes are more code than `Rc`. The screen shrank to under half.

## The row and the list, side by side

**The first prototype: structs behind a trait, `Rc` handles** (the `Component` implementations' `style`, `children`,
`draw` and `pointer` follow these and are 50 lines more):

```rust
pub fn new(data: RowData, marked_note: &Reactive<Option<i64>>, actions: &Actions) -> (Rc<Node>, Rc<Self>) {
    let data = Reactive::new(data);
    let marked = {
        let (data, marked_note) = (data.clone(), marked_note.clone());
        Derived::new("row marked", move || marked_note.get() == Some(data.with(|data| data.note_row)))
    };
    let title = {
        let data = data.clone();
        Text::new(TITLE, THEME.ink, move || data.with(|data| data.title.clone()))
    };
    let second_line = {
        let data = data.clone();
        Text::new(BODY, THEME.secondary_ink, move || data.with(|data| data.second_line.clone()))
    };
    let row = Rc::new(Self { data, marked, marked_note: marked_note.clone(), actions: Rc::clone(actions), children: vec![title, second_line] });
    (Node::new(Rc::clone(&row) as Rc<dyn Component>), row)
}
```

**Shape A: functions, arena handles.** The whole row and the whole list:

```rust
pub fn note_list(model: ModelValues, library: Library) -> Piece<Action> {
    let rows = shown_rows(model, library);
    let no_rows = derived("no rows", move || rows.with(|rows| rows.len() == 0));
    list(ROW_HEIGHT, rows, model.marked_note, note_row).named("note list").draw_from(no_rows, draw_no_notes)
}

pub fn note_row(note: i64, data: Reactive<RowData>, marked_note: Reactive<Option<i64>>) -> Piece<Action> {
    let marked = derived("row marked", move || marked_note.get() == Some(note));
    column((
        text(TITLE, THEME.ink, data.map(|row| row.title.clone())),
        text(BODY, THEME.secondary_ink, data.map(|row| row.second_line.clone())),
    ))
    .named("note row")
    .style(ROW)
    .fill_from(marked, row_fill)
    .draw(row_divider)
    .on_press(Action::Mark(note))
}

pub fn row_fill(marked: &bool, cx: &DrawContext) -> Option<Colour> {
    if *marked { Some(MARKED) } else if cx.hovered() { Some(THEME.hovered_fill) } else { None }
}
```

**Shape C: functions, `Rc` handles.** The row is shape A's with `rc::` handles; the list needs clones where one
handle goes to two places, here with the macro `cloned!`:

```rust
pub fn note_list(model: &ModelValues, library: Library) -> Piece<Action> {
    let rows = shown_rows(model, library);
    let no_rows = rc::Derived::new("no rows", cloned!(rows => move || rows.with(|rows| rows.len() == 0)));
    list(ROW_HEIGHT, rows, model.marked_note.clone(), note_row).named("note list").draw_from(no_rows, draw_no_notes)
}

pub fn note_row(note: i64, data: rc::Reactive<RowData>, marked_note: rc::Reactive<Option<i64>>) -> Piece<Action> {
    let marked = rc::Derived::new("row marked", move || marked_note.get() == Some(note));
    column((
        text(TITLE, THEME.ink, data.map(|row| row.title.clone())),
        text(BODY, THEME.secondary_ink, data.map(|row| row.second_line.clone())),
    ))
    // the rest as in shape A
}
```

**Shape B: functions, handles that borrow from the scope:**

```rust
fn note_row<'r, 's>(set_up: &SetUp<'r, 's>, note: i64, data: &'r Reactive<RowData>, marked_note: &'s Reactive<Option<i64>>) -> Piece<'r, Action> {
    let marked = set_up.derived(move || marked_note.get() == Some(note));
    column(vec![text(move || data.get().title)]).fill_from(marked, row_fill).on_press(Action::Mark(note))
}
```

**Closures and clones that remain**, in the note row and the note list (with `shown_rows`):

| | First prototype | Shape C | Shape A |
|---|---|---|---|
| Capturing closures in the row | 3 (row marked, title, second line) | 1 (row marked) | 1 (row marked) |
| Handle clones written in the row | 6 | 0 | 0 |
| Clones the kit makes for each row | 0 | 3 (the props, and `data` for each `map`) | 0 (copies) |
| Capturing closures in the list | 5 | 5 | 5 |
| Handle clones written in the list | 4, and 2 of the library | 3, and 1 of the library | 0, and 1 of the library |
| Trait implementations in screen code | 5 | 0 | 0 |

The list's five capturing closures are the same in all three: the notes worker's start, the search worker's input
and start, the "shown rows" derived value and the "no rows" derived value. Every one is a derived or worker value,
the one place a capturing closure is expected. Nothing else in shapes A and C captures: the list call passes the plain
function `note_row`, the press takes the action itself, the search field takes the enum constructor
`Action::SearchEdited`, and the fill, divider and empty label are plain functions. The library is cloned once
because two closures take it; a service like it could be a handle too.

## What was pleasant

- **The row reads as what it shows.** The note row is 13 lines of builder calls with one derived value, against 76
  lines of struct, constructor and trait methods. Nothing is cloned, and the press is a value.
- **Fewer closures than expected.** With properties that take a handle and a plain function, and events that take an
  action, the only capturing closures left are derived and worker values. Taking a plain `fn` for the row's set-up
  made the list call a one-liner, in both shapes A and C.
- **Copy handles everywhere, also in the kit.** The kit's own node values (size, hovered, focused, the list's offset)
  are copied into the drawing's closure; the first prototype's kit cloned four `Rc`s per node for it.
- **The dead read is loud and exact.** It names the value, the line that made it, the line that read it and the
  scope it died with, the first time anything reads it, because a dropped value makes its readers run again.
- **The same kit served both handle kinds**, through one `Readable` trait, so shapes A and C were compared on one
  kit, on one screen, in one session.
- **Shape B compiled on the first try** with a tree kept between frames and closures stored in it, and the compiler
  then refused all four planted mistakes.

## What was awkward

- **The kit is bigger.** About 250 lines for the arena, scopes and three handle kinds beyond the first graph, and the
  leaves now live in the kit. That is the right place for them (decision 12 wanted the list there anyway), but the
  kit is the first place a reader goes.
- **Kit-made values name the kit's line**, such as the row's data, made by the list: `made at src/kit.rs:732:9`. The
  scope's name (`list row 240`) and the reading line say enough here; a kit that names its rows after their key does
  better than one that names them after their index.
- **Values made outside set-up need a wrapper.** The app's own model values are made in `setting_up(...)` because
  the rule refuses a value made anywhere else. One line in the app, but it is a rule to learn.
- **`map` is not kept.** `data.map(|row| row.title.clone())` works the title out again when anything in the row's
  data changes, as the first prototype's closure did; the text's layout then compares equal and draws nothing again.
  A kept `map` is a derived value, which costs a closure.
- **Props are one value.** A row that needs several things from outside gets a tuple or a small `Copy` struct of
  handles. That reads like the first prototype's struct fields, without the clones.
- **`shown_rows` returns a handle**, the "hook" pattern: a helper that makes values in its caller's scope and returns
  them. It is safe, since it runs in the caller's scope, but a rule that forbids returning handles flags it.
- **Struct or function for a piece with real logic.** The list, the search field and the text are structs behind the
  kit's private `Leaf` trait: each has state that is not a reactive value (the rows kept by key, the scroll limit) and
  several entry points (measure, place, scroll, key). Written as closures they would be a bundle of closures sharing
  cells, which is a struct written badly. The split read well: screens are functions, leaves are structs in the kit
  (or in the crate that owns them, as the notebook view would be). It would confuse if screen crates mixed the two;
  the rule should be that only a leaf implements the trait, and a screen never does.

## The planted mistakes

Each was planted the way a tired author would make it, in shapes A and C, and the compile-time ones in shape B.
"Strict" is shape A with the `strict` feature: a value holds only `Send` data (`Reactive<T: Send>`,
`derived::<T: Send>`), props are `Copy`, and as always actions are `Send` and rows are set up by a plain `fn`.

| Mistake | Shape A | Shape A, strict | Shape C | Shape B |
|---|---|---|---|---|
| A row's handle kept in the list's value, read by the list's drawing after the row left | run time: panics at once, naming value, places and scope | compile error: `*const RowData` cannot be sent | silent: shows the gone row's title for ever | compile error: `'r` must outlive `'s` |
| A row's handle kept by its press in the sidebar's value, read after the row left | run time, as above | compile error, as above | silent, stale | compile error, as above |
| A handle in an action | compile error (actions are `Send`) | compile error | compile error by the same bound (not planted apart) | compile error |
| A handle moved to another thread, as a storage job would take it | compile error (handles are not `Send`) | compile error | compile error | compile error |
| A shared cell of handles (`Rc<RefCell<Vec<_>>>`) handed to rows as props | run time, when read | compile error: props must be `Copy` | silent, stale | not tried |
| A cell leaked with `Box::leak`, whose `&'static` reference is `Copy`, handed to rows | run time, when read | compiles; the check flags the type the row's signature must name | silent, stale | not tried; the lifetime rule should refuse it |
| A value made in an event handler | run time: panics naming the value and line | run time | allowed: shape C has no such rule | compile error: the set-up is borrowed for less than the row |
| A read left untracked | the check switch fails the frame | the check switch | the check switch | not applicable (no graph) |
| A value that holds a derived value whose closure holds the value | no leak: the scope drops both | no leak | leaks: 56 derived values kept after scrolling (148 alive against 92) | not tried |

- **The check switch** (every derived value worked out again each frame) catches a dead read the moment a
  dropped value exists, even in a derived value nobody reads that frame. Without it, the dead read fails as soon as
  anything reads the dropped value's reader, which in the planted cases was the next frame. Shape C's stale reads are
  consistent, so the check switch passes them: nothing catches them but a person looking.
- **Stale or loud.** Shape C never reads freed memory, and never fails. A kept handle shows the last thing written,
  and a row's handle that the list no longer writes shows a note that scrolled away, or the snippet of a search that
  ended. Nothing signals it, and no test fails unless it checks that exact text. Shape A's failure is found by the
  first script that does the thing, with the value and the scope named. Loud is better in practice, and with the
  rules below the loud case is rare. A reference cycle also leaks silently in shape C; it cannot in an arena.
- **The cycle is easy to write by accident in shape C** only when a value holds a handle (a value that holds a
  derived value, or a callback), which the strict rule forbids in shape A anyway.

### Closing the mistake by the kit's shape, bounds and a check

1. **A component is set up only through a kit call that gives it its scope and must return a piece.** The list sets
   up each row with `fn(Key, Reactive<Row>, P) -> Piece<A>`, a plain function: nothing can leave by the return
   value but the piece, which the kit mounts in the row's own scope, and the function captures nothing, so a row can
   reach the outside only through its props. Requiring a plain `fn` cost nothing here: the list call became shorter.
   A row that needs a service (the library) must get it through props, so services would be handles or `&'static`.
2. **Actions are `Send`, and so is what goes to the worker thread.** Handles are not `Send`, so both are compile
   errors already, in all three shapes.
3. **Values are made only while setting up.** The prototype checks it at run time (a flag the kit sets while running
   a set-up, cleared while a derived value runs). Shape B shows it can be a compile error: the set-up is given by
   reference for a lifetime shorter than the row's, so no stored closure can hold it. That costs a `set_up`
   parameter on every component (decision 3 chose no handle), and it is the one rule here worth that only if
   run-time is not enough; I would keep it at run time.
4. **Values hold data.** With `T: Send` on every value the screen makes, no handle can be kept inside a value, which
   closes the planted dead reads. The kit makes its own values that hold drawings and layouts through constructors
   only it calls (`new_in_kit`). The cost: a value of `Rc` becomes `Arc`. Error messages name `*const RowData`,
   which is cryptic; an `on_unimplemented` note on the bound would say "a value holds data, not a handle".
5. **The check** (`cargo xtask check handle-escapes`, 105 lines with `syn`, written in the form of the repository's
   checks) reads screen files and fails on a handle type inside `RefCell`, `Cell`, `Rc`, `Arc`, `Mutex`, a
   collection or another handle; in a field of a type named `*Model` or `Action*`; and in a `static` or a
   `thread_local!`. It flagged every planted mistake on the branch at least once, including the leaked cell (its
   type must be written in the row's signature, since a row's set-up is a plain `fn`). Its one false positive is the
   rule against returning a handle, which flagged `shown_rows`; with rule 1 in place that rule adds nothing, and
   should be dropped. Its limit: it reads written types only, so a handle in an inferred local is unseen, but such a
   local cannot cross a `fn` boundary into a row without its type being written.

**What is still possible with all of this:** a cell leaked with `Box::leak` whose type is hidden behind a generic and
a trait (what the planted case needed to get past the check), `unsafe`, mistakes inside the kit itself, and code
outside screens (the app shell keeping a handle from a tree it has replaced). Each needs deliberate effort or is the
kit's own business, except one: a kit feature that mounts a piece away from the component that opened it (a menu, a
popover) must give the piece to the opener's scope, or the opener's handles die under it. That is a rule for the
kit, not for screens. **So the result is: in screen code, it cannot happen by accident**, and the loud failure stays
as the backstop for the kit and the app shell. It is weaker than a proof by the compiler, which only shape B gives.

## Shape B: can the compiler rule it out?

Time-boxed to about a quarter of the work. `src/lifetimes.rs`, run with `--bin prototype-lifetimes`.

- **It compiles and runs** on the slice: a list of rows by key kept between frames, each row with a hover fill and a
  press that sends an action, rows made in scopes of their own and dropped when they leave the view. A handle is
  `&'s Reactive<T>`, borrowed from its scope. A row is set up by `for<'r, 'c> fn(&'c SetUp<'r, 's>, K, &'r
  Reactive<R>, P) -> Piece<'r, A>`: for any row lifetime `'r` inside the list's `'s`, which Sycamore 0.8 also
  encoded, with a phantom `&'r &'s ()`.
- **`unsafe`: three blocks**, all in the kit: giving out a reference into a boxed value kept by the scope, making a
  row's scope with a lifetime the kit chooses, and freeing it after emptying the row's piece. The root scope is
  leaked with `Box::leak` so that the tree is `'static`, as the host contract's `App` needs.
- **The compiler refused all four mistakes** planted against it: a row's handle kept in its parent's value ("`'r`
  must outlive `'s`", with a note on invariance), a handle to a thread and a handle in an action (not `Send`), and a
  value made in a press handler ("explicit lifetime required in the type of `set_up`"; following the compiler's help
  moves the error to the list).
- **Where it would break next, not tried in the time:** the tracking graph records sources as `Rc<dyn Node>`, which
  is `'static`; holding `'s` values in it needs another erasure of lifetimes, and so do the worker values' registry
  and Taffy's context type. This is where Sycamore 0.8 kept most of its `unsafe`, and why it moved to `Copy` handles
  in 0.9. A scope drops its values in order, so a value whose own `Drop` reads another handle of the same scope reads
  freed memory: a soundness rule the kit would have to enforce by bounds.
- **What screen code looks like:** every component's signature carries two lifetimes, `Piece<'r, Action>`, and a
  `set_up` parameter; the closures themselves are no worse. The error messages are the hardest part: invariance,
  higher-ranked lifetimes and "lifetime may not live long enough" for what is a plain mistake.
- **The cheaper rules get most of it.** Every mistake shape B refuses at compile time, strict shape A refuses at
  compile time or the check flags, except a value made in an event handler, which strict shape A catches at run time.

## Ergonomic clones

Rust's ergonomic reference counting (`use ||` closures, feature `ergonomic_clones`) is nightly only on the pinned
1.99.0: `#![feature]` gives E0554 and a `use` closure without it gives E0658, "ergonomic clones are experimental".
Shape C does not use it. The cheaper means did most of the work: builders that take a handle (`data.map(...)`, which
clones inside the kit), props passed by value to a plain `fn`, and a four-line `cloned!` macro for the two places one
handle feeds two closures. A bundle of the row's handles was not needed once props were a single handle.

## What was not verified

- The Mac and the iPhone: Linux only, and the window only on the software driver under Xvfb.
- Text input, focus order, describing pieces for scripts, layer declarations, the strip and every other screen: as in
  the first prototype, the field takes keys straight from key events.
- Overlays mounted away from their opener (menus, popovers), which rule 1 above does not cover yet.
- The arena's speed with a slot map of typed storage, and memory beyond counting live values.
- A screen with several components set up through `component(...)`: only list rows have scopes of their own here;
  the sidebar and the list are helpers in the root scope.
- Shape B beyond the slice: no graph, no worker values, no Taffy.
- Speed under a quiet lease.

## Recommendation for the Phase 3.2 spec

Four choices, as the owner now asks:

1. Structs behind a trait with `Rc` handles (the first prototype, today's spec).
2. Functions on `Rc` handles (shape C).
3. **Functions on an arena with a run-time failure on a dead handle (shape A), with the strict rules. Recommended.**
4. Functions with compile-time safety by lifetimes (shape B).

Why 3: it is as fast; the screen is under half the length with no clones; and with values that hold only `Send`
data, `Send` actions, rows and components set up by a plain `fn` given `Copy` props, values made only during set-up,
and the check, a dead handle cannot happen by accident in screen code, while the loud failure covers what is left. 2
is nearly as short once props and builders take handles, but its failures are silent stale values and leaked cycles,
which no test catches. 4 works but puts lifetimes on every component, needs `unsafe` that grows with the graph, and
reads worst when it fails, which is why Sycamore left it.

### Which decisions of issue 288 change

- **1** (a tree of components behind one trait): the tree is still kept between frames, but a screen is a function
  that returns kit pieces; the trait stays only for leaves, which only the kit and the crate of the notebook view
  implement.
- **4** (shared handles, no arena): reversed. Values live in an arena on the interface thread, in scopes; a handle is
  `Copy` and not `Send`; a component's scope is dropped with its piece; a dead read panics naming the value, where it
  was made and read, and its scope. The open question it names is closed.
- **10** (an action through the kit's context, a function from the kit's event to an action): an event takes an
  action as a value where it is known when the piece is made, or a plain function from the event's data; the tree is
  generic over an action type that must be `Send`.
- **12** (the list of rows by key): amended. Each row is set up by a plain `fn` given `Copy` props, in a scope of its
  own dropped when the row leaves the view.
- **18, 19, 20** (what `notebook-app` keeps, each screen a component in its own crate, the strip as a kit
  component): the wording changes from "component" to "function returning pieces"; the substance stands.
- **22** (the words): add scope, piece, props and set-up; a component is a function set up in a scope of its own.
- Unchanged: 2, 3, 5 to 9, 11, 13 to 17, 21 (its ADR and design note now describe functions and scopes), 23 to 25.

### Which parts of spec 308 change

- **Decisions 1, 4, 10, 12, 19 and 22**, as above.
- **Decision 37** (a kit type runs a tree as the app's side of the host contract): the root is a function returning
  a piece, given to `Tree::new` as a set-up.
- **Decision 39** (each component describes itself): each piece describes itself, by a builder such as
  `.describe(role, label)`.
- **Decision 41** (`reactive-values`, a kit crate below `interface-kit`): it now holds the arena, scopes, the set-up
  rule and the `Send` bound on values, and gives the kit constructors for its own values that hold drawings.
- **Decision 42** (several apps on one thread share its graph): they share its arena too, each root in a scope.
- **Decisions 44 and 51** (the time limit names the component; `expect drawn again <component>`): they name pieces,
  by the names screens give with `.named(...)`.
- **Decision 55** (two open questions): the arena question is closed by this; only the stamping derive remains.
- **New:** a rule in `docs/architecture.md` and its check, `handle-escapes`, as sketched here without the rule
  against returning a handle; and a kit rule that a piece mounted away from its opener belongs to the opener's scope.
