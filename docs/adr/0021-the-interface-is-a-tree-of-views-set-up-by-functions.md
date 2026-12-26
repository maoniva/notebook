# The interface is a tree of views set up by functions

**Narrowed by ADR 0024**, "Menus and sheets are the platform's on iOS and macOS": most menus there are no longer to be drawn
by the kit.

The interface kit is a small framework of our own: a tree of views kept between frames, laid out by Taffy, drawn into
groups and routed input through by the kit. A screen, a component or a row is a plain function that runs once, its
set-up, and returns a view built from the kit's builders, with what it shows and what it does attached. What a view
shows comes from reactive values in an arena on the interface thread: each value belongs to a scope, a handle to it is
`Copy`, and a view's drawing is a derived value that runs again only when something it read changed. It replaces
ADR 0009. The owner leaned towards functions on an arena while reviewing the spec of Phase 3.2 (#308), and the second
prototype supported it (#309); the agents' decisions that complete it are on that spec.

- **A framework of our own, built for this app.** The kit is generalised no further until a second app exists, and
  holds no Notebook type. It keeps ADR 0009's reasons for not taking a framework, and adds what Notebook now needs of
  its kit: views kept between frames, so that a part could be kept as a layer (ADR 0023 says why none is); a record of
  what changed, so that only what changed is drawn again; and work kept off the interface thread with a shape of its
  own.
- **Frameworks read as designs, not taken.** GPUI, Floem, Xilem, Dioxus, Iced and Slint were read as designs for the
  spec (#308), and the reactive libraries, Leptos's `reactive_graph` and `sycamore-reactive` among them, as candidates
  (`docs/research/reactive-libraries.md`, on the branch `research/reactive-libraries`, and #286). A framework taken
  whole would own the window, the event loop or the text system, which ADR 0005, ADR 0006 and ADR 0007 keep ours. The
  libraries were built for threads, with a lock and an `Arc` on every read, or ran effects, where Notebook wants one
  graph per interface thread, pull only. Their arenas of values with `Copy` handles and owners that drop them were
  taken as an idea: the graph is our own, in the kit crate `reactive-values`, which depends on nothing.
- **Kept, not described again each frame.** The first prototype (#287) kept a tree between frames and was 1.2 to
  1.5 times faster than a description built again for every frame.

## The four shapes the prototypes compared

The two prototypes built the notes sidebar with search four ways, on Linux
(`docs/research/prototype-component-tree-sidebar.md` on `prototype/component-tree-sidebar`, and
`docs/research/prototype-function-components-sidebar.md` on `prototype/function-components-sidebar`). All four were
the same speed: a key became a frame in about 40 µs, with one part drawn again.

1. **Structs behind a trait with shared handles** (the first prototype). Each part a struct implementing the kit's
   trait, its values `Rc` handles. The note row took 76 lines, 3 capturing closures and 6 clones of handles.
2. **Functions on shared handles.** A part is a function returning a view, its values `Rc` handles. As short as the
   next, but a handle kept past its part shows the last value written for ever, silently, and a value that holds a
   derived value whose closure holds the value leaks: 56 derived values were kept after a scroll.
3. **Functions on an arena with a loud failure on a dead handle, under strict rules.** Chosen. The note row took 25
   lines, 1 closure and no clone, and the screen 185 lines against 407.
4. **Functions with handles checked by the compiler through lifetimes.** It refused every planted mistake at compile
   time, but put two lifetimes and a set-up parameter on every component, needed three `unsafe` blocks in the kit
   and a leaked root scope, and gave the hardest errors to read. `docs/open-questions/0018-handles-checked-by-lifetimes.md`
   says what would bring it up again.

**Why functions on an arena won.** It is as fast as the others, and the shortest with no clones. Its failures are
loud where the shared handles' are silent: a read of a value whose scope was dropped panics, naming the value, where
it was made, where it was read and the scope. And with five rules, every mistake the second prototype planted in
screen code was a compile error or a check failure:

- **A value holds only `Send` data, and the app's action type is `Send`.** A handle is not `Send`, so no handle can
  be kept inside a value or travel in an action. The kit makes its own values that hold drawings and layouts through
  constructors named for the kit.
- **A component or a row is set up by a plain `fn` given `Copy` props, in a scope of its own.** It reaches outside
  only through its props, and nothing leaves it but its view.
- **Values are made only during a set-up.** A value made anywhere else panics, naming the value and the line, in
  every build.
- **Screen code keeps a handle only in its own scope's closures, its props and its children**, as "Handles stay in
  their scope" in "The interface kit" of `docs/architecture.md` says; `cargo xtask check handle-escapes` checks it
  on written types (rule 27).
- **A view mounted away from the view that opened it belongs to the opener's scope**, so a menu or a dialog never
  outlives the handles it reads.

## State beside the interface model: stores (#346)

The owner asked on 29 November 2026 for state to live beside the screen that owns it. Beside the one interface model,
with its one action type and `apply` (ADR 0014), a component may hold a **store** in its scope: the interface model's
own pattern at a smaller size, with an action type of its own, a plain function that applies one, and fields stamped by
comparing. The views inside it send its actions as plain values, a component with an action type of its own sits inside
another through a plain mapping function at its boundary, and a store sends actions only up, one boundary at a time,
applied in a fixed order within a frame. Nothing is added to the graph and no effect is introduced. What is saved,
synced or undone, and what more than one screen shares, stays in the interface model; what belongs to one screen
alone may be a store (`docs/design/components.md`, "Stores").

## Consequences

- `docs/design/components.md` describes the kit. `docs/design/controls.md` went with the old controls (#342).
- `reactive-values` is a kit crate at layer 0, below `interface-kit`. Its tests need no tree.
- A handle costs a read of the arena: 12 to 13 ns against 5 ns for a shared handle, which did not show in a frame
  (`docs/not-yet.md`).
- A dead read is a failure at run time, not a compile error. In screen code, `notebook-app`'s
  among it, the rules above make it hard to write; in the kit, and in the handles `notebook-app`'s shell still keeps
  (`docs/not-yet.md`), the loud failure is the backstop.
- The kit grows: the arena, scopes and leaves are more code than shared handles and structs. The screens shrink by
  more.
