# Fine-grained reactivity: the libraries, GPUI, and a graph of our own (23 November 2026)

For the grilling of Phase 2.2 (issue #265). One of its decisions is whether the interface kit gains fine-grained
reactivity, and if so whether from a library or from a small graph of our own. This report reads the candidate
libraries' source, measures three of them beside a hand-written graph, and ends with a recommendation.

The words here are the libraries' own. A **signal** is a value that is written directly. A **memo** or **derived
value** is worked out from signals and other derived values and kept until one of them changes. An **effect** is a
function that is run again when something it read changes. **Tracking** is recording, while a memo or an effect
runs, which values it read. The issue's "part" is used as the issue uses it: a piece of the interface whose
prepared drawing could be kept.

Sources: each crate's source as published on crates.io, read in `~/.cargo/registry/src/`, with file and line in
the named release; GPUI from `zed-industries/zed` at commit `58fea3d3` (24 November 2026 UTC), paths relative to
`crates/gpui/src`. Versions and release dates are from the crates.io API and last commits from the GitHub API, both
on 23 November 2026. The scratch projects are in `/var/tmp/notebook-rust/reactive-research/` on the Linux machine
and are not committed: `tree-<crate>/` for the dependency counts, `no-executor/` for what runs with no executor,
`measure/` for the timings (`src/handwritten.rs` is the hand-written graph, `run-1.log` and `run-2.log` the two
runs), and `sources/zed` for GPUI.

## Short answers

- **`reactive_graph` runs signals, memos and `ImmediateEffect` with no executor at all**, and nothing else of its
  effects. `Effect` and `RenderEffect` panic when made with no executor set. An executor that is only a queue
  polled once a frame is enough for them, and it is not a runtime, but it is async code on the interface thread.
- **Its effects cannot be run "once before each frame" without that queue.** `ImmediateEffect` runs inside the
  write. Its `batch` puts the runs off to the end of a closure, and in 0.2.16 **a batched `ImmediateEffect` that
  reads a memo does not run at all** (measured, section 1).
- **It is built for threads.** Every signal is an `Arc<RwLock<_>>`, the arena is one process-wide
  `RwLock<SlotMap>`, and a memo's function must be `Send + Sync`. The "local" storage wraps the value in a check
  of the thread; it is slower than the ordinary storage, not cheaper.
- **Tracking overhead does not matter at this app's scale, for any candidate.** The slowest measured case, three
  writes that 100 `reactive_graph` effects follow, is 0.1 ms. A realistic frame, 10 parts following one change, costs
  0.0004 ms hand-written and 0.008 ms in `reactive_graph`, against 0.25 ms to build a whole frame's display list.
  Speed is no reason to choose between them, and no reason for or against reactivity.
- **The most reactivity can save is also small**: the 0.25 ms of the display list. The 1.4 ms of building scenes
  is saved by knowing *that* a part changed, which needs no tracked dependencies.
- **Recommendation: no library.** If Phase 2.2 takes tracked dependencies, write the graph: about 170 lines, one
  thread, pull only, with a stamp per value. `sycamore-reactive` is the only library that fits the constraints
  and is the one to take if a library is wanted after all. Section 6 has the reasons.

## 1. `reactive_graph` (Leptos)

Release 0.2.16, the current stable one; 0.3.0-rc1 was published on 31 October 2026 and was not read. The
repository's last commit was on 23 November 2026.

### What needs an executor

The crate says of itself: "Effects are spawned as asynchronous tasks. This means that while updating a signal will
immediately update its value, effects that depend on it will not run until the next 'tick' of the async runtime"
(`src/lib.rs:60-65`).

| Piece | Executor | Where |
|---|---|---|
| `RwSignal`, `ArcRwSignal`, `Trigger`, `StoredValue` | none | a write marks its subscribers at once, `src/signal/arc_rw.rs:260-262` |
| `Memo`, `ArcMemo` | none | lazy: a write marks the memo dirty (`src/computed/inner.rs:69-79`) and the next read runs it again (`inner.rs:106-189`) |
| `ImmediateEffect` | none | runs in `new` (`src/effect/immediate.rs:81`) and inside every later write, from `mark_dirty` (`immediate.rs:396-399`) |
| `Effect::new` and its variants | `Executor::spawn_local` | `src/effect/effect.rs:177`; the whole effect is a task that waits on a channel |
| `RenderEffect` | `Executor::spawn_local` | the first run is synchronous (`src/effect/render_effect.rs:218-220`), every later one is a task (`render_effect.rs:222-243`) |
| `AsyncDerived`, `Action`, `MultiAction`, `spawn*`, `FromStream` | an executor | `src/lib.rs:130-183`, `src/actions/action.rs:325`, `src/traits.rs:638` |

Effects of every kind do nothing unless the crate's `effects` feature is on (`effect.rs:172`,
`immediate.rs:75-77`).

Checked by running, in `no-executor/` with `effects` on and no executor set, in debug and release
(`livetree task --heavy -- sh -c 'cd /var/tmp/notebook-rust/reactive-research/no-executor && cargo build && cargo
build --release && ./target/debug/no_executor none'`, and the same with `render` and `effect`):

- Signals, a memo, an `ImmediateEffect` and `batch` ran.
- `RenderEffect::new` and `Effect::new` panicked: "tried to spawn a Future with Executor::spawn_local() before a
  global executor was initialized" in debug (`any_spawner-0.3.0/src/lib.rs:502-507`), and "no global
  'spawn_local' function is configured" in release (`lib.rs:87-92`).

### Running effects at a point we choose

Two ways, and each has a cost.

**An executor that is a queue.** `any_spawner` 0.3.0 has `Executor::poll_local()` (`src/lib.rs:162-167`) and
`Executor::init_local_custom_executor`, which takes any type with `spawn`, `spawn_local` and `poll_local` for the
current thread only (`lib.rs:394-430`, the trait at `lib.rs:441-450`). An executor that keeps spawned futures in a
list and polls the woken ones when `poll_local` is called would run every pending effect at the moment the app
calls it, for example once before a frame. The `futures-executor` feature already does this with
`LocalPool::run_until_stalled` (`lib.rs:284-293`). Measured in `measure/` with that feature: an `Effect` did not
run at a write and ran at `poll_local` (the program asserts it), three writes before one poll ran it once, and a
poll with nothing to do took 34 ns. This is not a runtime such as tokio: no threads, no timers, no input and
output. It is still futures, wakers and a task for each effect on the interface thread, which ADR 0008 exists to
keep out, and the executor is set once for the process or the thread and cannot be set again
(`ExecutorError::AlreadySet`), which matters to a test program that makes many apps.

**`ImmediateEffect` with `batch`.** `batch` holds the effects back until its closure ends
(`immediate.rs:156-183`). Its list of held effects is one process-wide `static` behind an `RwLock`
(`immediate.rs:205`), so two tests batching on two threads share it. And in 0.2.16 it loses runs. Measured with
`no-executor/src/bin/batch.rs` (`cargo run --release --bin batch`): after `batch(|| signal.set(2))`, the effect
that read the signal ran once, and **the effect that read a memo of the signal ran 0 times and still held the old
value 2 while the memo was 4**. Outside a batch the same effect ran. The cause, read from the source: inside the
batch the effect is marked to check and checks its sources at once (`immediate.rs:389-394`, `:312-321`), which
runs the memo again; the batch then puts off the effect's run (`:323-332`) but leaves its state at "check"; at the
end of the batch the effect checks again, finds the memo clean, and does not run. I did not look for an upstream
issue.

So without an executor, `reactive_graph` gives effects that run in the middle of the write that caused them, one
run for each write.

### `Send`, `Sync` and the "local" storage

- A signal is `Arc<RwLock<T>>` for the value and `Arc<RwLock<SubscriberSet>>` for its subscribers
  (`src/signal/arc_rw.rs:96-101`). There is no `Rc<RefCell<_>>` form.
- `RwSignal`, `Memo` and `Effect` are `Copy` handles into an arena: `SlotMap<NodeId, Box<dyn Any + Send + Sync>>`
  in a process-wide `static` behind an `RwLock` (`src/owner/arena.rs:22-25`). Every read takes that lock and then
  the signal's own. The `sandboxed-arenas` feature makes the arena one for each thread instead (`arena.rs:26-29`).
- `RwSignal::new` needs `T: Send + Sync` (`src/signal/rw.rs:114-127`). `RwSignal::new_local` takes any `T`
  (`rw.rs:149-163`) by storing it in `send_wrapper::SendWrapper` (`src/owner/storage.rs:124-135`), which checks
  the thread at each access and panics on another thread. It still goes through the same arena, lock and `Arc`s.
  Measured: an untracked read is 72 ns with the ordinary storage and 81 ns with the local one; a write 152 ns and
  173 ns.
- A memo's function must be `Fn(..) + Send + Sync + 'static` in every constructor (`src/computed/memo.rs:173`,
  `:196`, `:221`; `src/computed/arc_memo.rs:113`, `:132`, `:155`), and every constructor is on the `SyncStorage`
  form, so its value is `Send + Sync` too (`arc_memo.rs:100-103`). I found no constructor for a memo of a value
  that is not `Send + Sync`.
- `ImmediateEffect::new` takes `Fn() + Send + Sync + 'static` (`immediate.rs:74`), and so does a cleanup
  (`src/owner.rs:312`). `Effect::new` and `RenderEffect::new` take any `'static` function (`effect.rs:168`,
  `render_effect.rs:62`), which are the two that need the executor.
- The current observer and the current owner are thread-locals (`src/graph/subscriber.rs:7-9`,
  `src/owner.rs:109-111`).

For this app: anything a memo or an `ImmediateEffect` captures must be `Send + Sync`. The app's state lives on the
interface thread and is not shared (`docs/architecture.md`, "Interface thread"), so a memo over, say, the loaded
blocks would capture a signal handle and never an `Rc` or a `&`. That is workable, and it is a bound the app pays
for threads it does not have.

### Dependencies and compile cost

`cargo tree -e normal,build --prefix none | sort -u | wc -l` in `tree-reactive_graph/`, less the scratch crate
itself: **36 crates**, 33 without build dependencies. Turning default features off changes nothing: the crate has
no default features, and `futures`, `async-lock`, `any_spawner`, `slotmap`, `indexmap`, `send_wrapper`,
`guardian`, `or_poisoned`, `paste`, `pin-project-lite`, `rustc-hash` and `thiserror` are not optional
(`Cargo.toml`). 19 of the 36 are already in this workspace's `Cargo.lock`; **17 are new**: `any_spawner`,
`async-lock`, `event-listener`, `event-listener-strategy`, `futures`, `futures-channel`, `futures-executor`,
`futures-io`, `futures-macro`, `futures-sink`, `guardian`, `or_poisoned`, `parking`, `paste`, `send_wrapper`,
`slotmap` and `reactive_graph`. A cold debug build of the scratch crate took 6.5 s on the Linux machine
(`cargo clean && cargo build`, through `livetree task --heavy`), against 294 s for the workspace's tests
(`docs/machines.md`). The crate is 17,059 lines.

### Ownership and disposal

- An `Owner` holds the arena items made while it was the current owner, cleanup functions, and its child owners
  (`src/owner.rs:496-506`). An arena item registers itself with the current owner when it is made, and with none
  when there is none (`src/owner/arena_item.rs:47-65`); it then lives until `dispose()` removes it
  (`arena_item.rs:132-136`).
- Dropping the last clone of an `Owner`, or calling `cleanup()`, runs the children's cleanups, then its own, then
  removes its items from the arena (`owner.rs:519-549`, `:555-592`). A handle to a removed item is still `Copy`
  and reads as disposed.
- Every memo and effect has an owner of its own and cleans it each time it runs again (`inner.rs:141`,
  `effect.rs:193`), so signals made inside a memo are remade at each run.
- The `Arc` forms (`ArcRwSignal`, `ArcMemo`) skip the arena and live as long as a clone does.

For values that live as long as a component there are two fits. A component could hold an `Owner` and make its
signals under `owner.with(..)`; dropping the component drops them. Or it could hold `Arc` forms as plain fields,
which is simpler and was the faster of the two measured (33 ns a read against 72 ns). Either way the arena's
`Copy` handles buy little here: they exist so that closures in a view macro can capture signals without cloning,
and this kit has no such closures.

## 2. The alternatives

| Library | Release, date | Alone, without its framework | Executor | One thread | Crates | Last commit |
|---|---|---|---|---|---|---|
| `reactive_stores` (Leptos) | 0.4.4; 0.5.0-rc1 on 31 Oct 2026 | Yes, on top of `reactive_graph` | as `reactive_graph` | as `reactive_graph` | 43 | 23 Nov 2026 |
| `futures-signals` | 0.3.34, 26 Jul 2024 | Yes | Yes, for anything derived | `Arc` and `RwLock` | 25 | 7 Apr 2026 |
| `sycamore-reactive` | 0.9.4; 0.10.0-beta.1 on 9 Nov 2026 | Yes | None | Only one: `RefCell` and `Cell` | 5 | 23 Nov 2026 |
| `dioxus-signals` | 0.7.10; 0.8.0-alpha.3 on 16 Oct 2026 | No: needs `dioxus-core`'s runtime | Yes, dioxus's own | `generational-box` has an unsync storage | 50 | 22 Nov 2026 |
| `generational-box` | 0.7.10 | Yes, but it is storage only | None | `UnsyncStorage` is a `RefCell` | 17 | 22 Nov 2026 |
| `floem_reactive` | 0.2.0, 14 Nov 2024 | Yes | None | Only one: thread-local, `Rc` | 2 | 24 Sep 2026 |
| `xilem_core` | 0.4.0, 29 Oct 2025 | Yes | None | Yes | 9 | 22 Nov 2026 |

"Crates" is the same `cargo tree` count as above, with build dependencies and without the scratch crate.

- **`reactive_stores`** adds what signals lack for a struct: `#[derive(Store)]` gives a tracked reader and writer
  for each field, and `#[derive(Patch)]` takes a whole new value and notifies only the fields that differ
  (`src/lib.rs:1-27`). "Updating a field will notify its parents and children, but not its siblings." That is the
  shape of this app's interface model, which is replaced whole by `apply` and compared field by field
  (`crates/notebook-editor/src/interface_model.rs:429`). It depends on `reactive_graph` and a proc-macro crate, and
  inherits every constraint of section 1.
- **`futures-signals`** is not a dependency graph. A `Signal` is a trait with one method, `poll_change`, that
  takes a task context (`src/signal/signal.rs:24-28`): a derived signal moves only when something polls it with a
  waker, which is an executor's job, and `for_each` gives a future (`signal.rs:479`). `Mutable::get` and `set`
  work alone (`src/signal/mutable.rs:199`, `:290`). There is no tracking: dependencies are written out with `map`
  and `map_ref!`. Its default features bring `serde` and `log`.
- **`sycamore-reactive`** is a single-thread graph in one `Root`: a `SlotMap` of nodes in a `RefCell`, with the
  current tracker and the batch depth beside it (`src/root.rs:21-40`). No `Send` bound anywhere: an effect is
  `FnMut() + 'static` (`src/effects.rs:30`). It is **eager**: a write sorts everything that depends on the signal
  and runs each dirty memo and effect before `set` returns (`root.rs:198-252`), unless inside `batch`, which runs
  them once when the outermost batch ends (`root.rs:279-296`; read, not run). The root is leaked to get a
  `&'static` (`root.rs:59-73`) and found through a thread-local (`root.rs:42-45`); `RootHandle::dispose` empties
  it for the next use (`root.rs:76-94`, `:309-311`). Signals are `Copy` handles owned by the scope they were made
  in and removed with it. `create_memo` has no check for an equal value; `create_selector` has
  (`src/memos.rs:89`, `:118-120`). 3,617 lines.
- **Dioxus signals** are two layers. `generational-box` is an arena that makes any `'static` value `Copy`, with a
  `RefCell` storage and a lock storage (`README.md`; `src/unsync.rs:46-49`, `src/sync.rs:53-56`); it knows nothing
  of dependencies. `dioxus-signals` adds them and cannot be used alone: making a value asks for the current scope
  (`src/copy_value.rs:85`), which panics outside a dioxus runtime ("Must be called from inside a Dioxus runtime",
  `dioxus-core-0.7.10/src/runtime.rs:96-101`), and a memo runs again in a spawned task (`src/memo.rs:76-82`).
- **`floem_reactive`** is the smallest: 1,771 lines and one dependency, `smallvec`. A thread-local `Runtime`
  (`src/runtime.rs:16-18`), `Rc` and `RefCell` throughout, effects as `Fn(Option<T>) -> T + 'static`
  (`src/effect.rs:44`). A write runs its effects at once, or after the outermost `batch`
  (`src/signal.rs:210-230`, `effect.rs:125-138`). A memo is an effect that writes a signal, so it too runs inside
  the write (`src/memo.rs:48-67`). Its only release on crates.io is two years old, though the repository had
  commits in September 2026.
- **Xilem is not signals.** The app writes a function from its state to a tree of `View` values. After each
  change of state the function runs again, and the new tree is compared with the old one node by node:
  `View::rebuild` gets the previous view and updates the retained element where they differ (`src/view.rs:74-87`).
  "The view tree is transitory and is retained only long enough to dispatch messages and then serve as a reference
  for diffing for the next view tree" (`view.rs:43-44`). `memoize(data, build)` skips building a subtree when
  `data` is equal to last time (`src/views/memoize.rs:10-14`, `:55-74`), and `frozen` builds it once
  (`memoize.rs:187`). Nothing is tracked: what a subtree depends on is what the app passes to `memoize`. It is the
  closest of these to what the app does today, which builds a frame from the model and compares it with the last
  (`docs/design/sidebars.md`, "What joins the interface model").

## 3. GPUI

Read at `58fea3d3`. It is coarse: the unit is a view, a view is an entity, and a view is drawn again whole.

**Entities.** All state is owned by the `App` and reached through handles: an `Entity<T>` is an id and a count
(`_ownership_and_data_flow.rs`). Reading an entity through the app records its id as accessed
(`app/entity_map.rs:287-293`), and so does lending it out for an update (`entity_map.rs:296-301`).

**`cx.notify()`.** `Context::notify` calls `App::notify` with the entity's id (`app/context.rs:216-218`).
`App::notify` (`app.rs:3303-3337`) looks up the windows whose last draw accessed that entity:

- If there are any, it calls each window's `invalidate_view` (`window.rs:175-200`), which adds the id to the
  window's `dirty_views`, marks the window dirty, wakes the platform so that a frame is drawn, and queues the
  notify effect.
- If there are none, it only queues the notify effect, once for each entity until it is delivered.

Nothing compares values: `notify` is called by hand after a change, and a change with no `notify` shows nothing
new.

**Observers.** `cx.observe(&entity, callback)` stores a callback under the entity's id (`app.rs:1476-1554`). The
notify effect, when it is applied, calls every observer of the entity (`app.rs:2400-2406`). An observer typically
updates its own entity and calls `notify` on it, which is how a
change in a model reaches the view that shows it.

**Which windows follow which entities.** After each draw the window hands the app the set of entities accessed
during the draw, and the app replaces the window's subscriptions with that set (`window.rs:3995-4005`,
`app.rs:1499-1526`). So the dependency list is per window, rebuilt every frame.

**What marks a view dirty.** At the start of a draw the window takes the invalidated ids and, for each, adds the
view and every view above it in the tree to `dirty_views` (`window.rs:4007-4013`, `:2561-2573`; the path comes
from the last frame's dispatch tree, `key_dispatch.rs:588-596`). `window.refresh()` sets `refreshing`, which
turns every cache off for that frame (`window.rs:2732-2737`). Read from this, not run: an accessed entity that is
not itself a view has no path in the tree, so its `notify` makes the window draw but dirties no cached view; a
cached view shows its change only if the view observes it and notifies itself.

**View caching.** It is opt-in: `entity.cached(style)` (`view.rs:249-261`), which needs a definite size from
`style` because a cached view is not measured from its contents. At prepaint, a cached view is reused when its
bounds, content mask, text style and opacity equal the cache key, its id is not in `dirty_views`, and the window
is not `refreshing` (`view.rs:544-551`). Then:

- `render` is not called and no layout is done.
- `reuse_prepaint` copies the view's range of last frame's hitboxes, tooltip requests, element states, line
  layouts and dispatch tree nodes into the new frame (`window.rs:4421-4471`).
- At paint, `reuse_paint` copies its range of cursor styles, input handlers, mouse listeners, tab stops and line
  layouts, and replays its range of last frame's scene: each primitive is cloned into the new scene
  (`window.rs:4487-4531`, `scene.rs:286-304`).
- The entities the view accessed when it was last drawn are added to this frame's accessed set, so the window
  stays subscribed to them (`view.rs:554-555`).

What is not reused: the scene is assembled and sorted again every frame (`scene.rs:306`), and a view whose bounds
moved is drawn again, since bounds are in the key. A view that is not `.cached` is rendered every frame the
window draws.

## 4. Measurements

`measure/` on the Linux machine (i5-10400T), release build, Rust 1.99.0, run twice under a quiet lease:
`livetree task --heavy -- sh -c /var/tmp/notebook-rust/reactive-research/measure/run.sh`. Each figure is the
median of 15 samples of 20,000 to 5,000,000 calls. The two runs agree within 25% on every row; the first is
given. Values are `u64`, a derived value adds its sources, and every write changes the value. Memory is the bytes
the allocator gave out for 10,000 of the thing, divided by 10,000, and includes the vector the handles were kept
in and any growth of an arena.

The hand-written graph is `measure/src/handwritten.rs`, 169 lines of which 129 are code, described in section 5.
`reactive_graph` is measured with its arena handles and the ordinary storage unless a row says otherwise.

Nanoseconds, unless marked:

| What | Hand-written | `sycamore-reactive` 0.9.4 | `floem_reactive` 0.2.0 | `reactive_graph` 0.2.16 |
|---|---|---|---|---|
| Read a signal, untracked | 0.8 | 4.9 | 25 | 72; local storage 81; `Arc` form 33 |
| Write a signal nothing depends on | 1.7 | 32 | 34 | 152; local 173; `Arc` 107 |
| Read a derived value when nothing changed | 6.8 | 4.9 | 25 | 156 of 1 signal, 269 of 10 |
| Write, then recompute a derived value of 1 signal | 46 | 115 | 674 | 941; `Arc` 767 |
| Write, then recompute a derived value of 10 signals | 195 | 430 | 1,917 | 3,853; `Arc` 2,793 |
| Write a signal with 1, 10, 100 dependents, none brought up to date | 1.7, 1.6, 1.7 | eager: the row below | eager: the row below | 260, 992, 8,577 |
| Write, then bring its 1, 10, 100 dependents up to date | 39, 380, 3,876 | 107, 879, 13,994 | 676, 6,400, 62,520 | 950, 8,037, 94,537 |
| Write another signal, then check 1, 10, 100 dependents | 8, 59, 566 | 37, 77, 489 | 60, 285, 2,631 | 305, 1,713, 15,915 |
| Write a signal that 1, 10, 100 effects read, and run them | no effects | 104, 804, 13,544 | 473, 4,285, 44,295 | `ImmediateEffect` 755, 6,135, 73,893; `Effect` with one `poll_local` 992, 7,704, 90,164 |
| Three writes, then one run of 1, 10, 100 effects | no effects | not measured | not measured | `Effect` with one `poll_local` 1,457, 9,158, 101,996 |
| Memory for a signal of 8 bytes | 56 bytes | 321 bytes | 191 bytes | 320 bytes; `Arc` 260 |
| Memory for a derived value of one signal | 200 bytes | 373 bytes | 906 bytes | 785 bytes; an `Effect` 728 |

From the two recompute rows, a tracked read inside a running derived value costs about 17 ns hand-written, 35 ns
in `sycamore-reactive`, 140 ns in `floem_reactive` and 320 ns in `reactive_graph` ((10 signals less 1) / 9).

### Against the app's numbers

From the issue's comment: building a whole frame's display list takes about 0.25 ms (250,000 ns), the app's part
of a pan frame about 0.5 ms, and both scenes about 1.4 ms. A refresh is 16.7 ms, or 8.3 ms at 120 hertz.

- The interface has parts in the tens, not the thousands: the notebook view, two sidebars, the toolbar, the
  strip, and the visible rows of a list (226 rows in the large library's note list, about 20 on screen).
- Checking 100 parts when nothing they read changed: 0.0006 ms hand-written, 0.016 ms in `reactive_graph`. That
  is 0.2% and 6% of one display list, and 0.004% and 0.1% of a refresh.
- One change that 10 parts follow: 0.0004 ms, 0.0009 ms (`sycamore-reactive`), 0.006 ms (`floem_reactive`),
  0.008 ms (`reactive_graph`), before the parts' own work. At most 3% of one display list.
- The worst rows in the table, 100 `reactive_graph` memos or effects following a write, are 0.095 and 0.1 ms:
  about 1% of a 120 hertz refresh.
- Memory: 1,000 signals and 1,000 derived values are 0.26 MB hand-written and 1.1 MB in `reactive_graph`, against
  12 MB for one full-screen layer at the phone's scale (the issue's comment).

So tracking overhead does not matter here, by two orders of magnitude, whichever is chosen. `reactive_graph` is
20 to 150 times slower than the hand-written graph on every row, and that difference is locks and atomics the
app has no use for, but it is not a difference a frame would show.

The same numbers bound the gain. A part that is not built again saves its share of the 0.25 ms. Keeping its scene
saves its share of 1.4 ms, and moving a drawn layer saves presenting; both need only "this part changed or did
not", which a count or a comparison gives as well as a graph does. The case for tracked dependencies in this app
is that a part cannot forget to say it changed, not speed.

## 5. A hand-written graph fitted to ADR 0014

### What it has to do

- **One thread, no handles into a global.** A value is an `Rc` held as a field of whatever owns it, so it lives
  exactly as long as its component and is dropped with it. No arena, no owner, no disposal.
- **Pull only.** ADR 0014's rule 5 says drawing a frame changes neither model, and what moves with time advances
  in a step before drawing. A graph that runs effects inside a write would run interface code in the middle of
  `apply`. So a write does nothing but stamp: the graph holds a revision counter, a write raises it and stamps
  the signal with it. Nothing runs until the frame asks.
- **Derived values checked when read.** A derived value keeps its value, the sources it read last time, the
  revision it was last checked at and the revision its value last changed at. When read, if it was already
  checked at this revision it answers at once. Otherwise it asks each source whether it changed since, bringing
  derived sources up to date first; only if one did does it run again, recording what it reads this time. It takes
  a new stamp only when the new value differs, so a change that makes no difference stops there.
- **A part asks one question a frame**: is this derived value's "changed at" newer than the revision I drew at?
  That is the "once before each frame" point, chosen by the app, with no queue.
- **The reactive values are few and already have one writer each.** The interface model is replaced whole by
  `apply`, which clones it and changes the clone (`crates/notebook-editor/src/interface_model.rs:429`), and the
  shell already "compares the model before and after an action" field by field (`docs/design/sidebars.md`, "What
  joins the interface model"). So the model needs no signals inside it and `apply` stays pure: the shell stamps a
  field's signal when the comparison finds it changed. Content changes only by a patch (ADR 0003), which names
  the blocks it changed, so the stamp is per note or per block. What is private to a control, such as a scrolled
  place, a hover or a spring, is that control's own signal.
- **Time is a signal like any other.** The caret's blink phase and the minute relative dates were worked out at
  are written in the step before drawing, from the fixed clock, so a part that reads them is tracked as reading
  them.
- **A write while a derived value runs is refused**, by a panic in debug builds: it is rule 5 as a check.
- **A test catches a stale part.** With one switch, every derived value runs again on every frame and its result
  is compared with the kept one; a difference means a read went untracked. Scripts on the test host would run
  with the switch on. This is the issue's "what happens when a part fails to say it changed", and it is easy only
  when the graph is ours.

### How large

`measure/src/handwritten.rs` does the first four points in 169 lines, 129 of them code: `Graph` (the revision and
the reads of what is running), `Signal<T>` (`with`, `with_untracked`, `set`), `Derived<T>` (`new`, `with`,
`changed_at`). The guard against a write during a run, the switch that checks everything, and a clear panic for
a derived value that reads itself would bring it to about 250 lines, with as much again in tests. It belongs in
the interface kit, which holds no Notebook types (ADR 0009); it needs none.

### What it gives up against `reactive_graph`

- **Effects.** Nothing is told that something changed; the app asks. The app already asks for a frame after
  every action, so nothing here needs to be told.
- **Stores.** `reactive_stores` derives a tracked reader for each field of a struct and each item of a keyed
  list. Ours would be a signal for each field, stamped by hand after `apply`, and a signal for each row of a list.
- **Async derived values, actions, resources, context.** Not wanted (ADR 0008).
- **`Copy` handles.** Ours are `Rc` clones.
- **Threads.** Not wanted on the interface thread.
- **Years of use.** `reactive_graph`'s propagation has been run by many apps; ours would be run by one, and its
  subtle cases (a derived value whose sources change between runs, a diamond of derived values) need their own
  tests. Section 1's fault in `batch` shows that use does not make a library's less-travelled paths right.

## 6. Recommendation

**Take no reactive library. If Phase 2.2 wants tracked dependencies, write the small pull graph of section 5 in
the interface kit.** Whether it wants them at all is the owner's decision; the measurements say only that it
would be affordable and would not itself make anything faster.

Reasons, in order of weight:

1. **`reactive_graph` does not give effects at a chosen point without an executor.** Its synchronous effect runs
   inside the write, and its way of putting that off loses runs in 0.2.16. Its ordinary effects need futures and a
   task queue on the interface thread. ADR 0008 could be read to allow a queue that is polled, but the ADR's
   reason is that async "would spread", and here it would sit under every part.
2. **It is shaped for threads the app does not have.** A process-wide arena behind a lock, two `Arc<RwLock>` for
   each signal, `Send + Sync` on everything a memo captures. None of it is slow enough to matter, and all of it
   is a constraint on app code with nothing gained.
3. **`docs/architecture.md`'s rule on libraries.** At 0.2.16 it would be pinned exactly and seen by one crate,
   which is possible: the kit would wrap it. It adds 17 crates, `futures` among them. A wrapper that hides its
   types and adds the stale-part check is most of the way to the hand-written graph, which is 170 lines.
4. **ADR 0014 wants pull.** One function changes the model, and drawing changes nothing. A graph where a write
   only stamps and a frame only reads matches it exactly; eager libraries (`sycamore-reactive`, `floem_reactive`,
   `ImmediateEffect`) run code at the write.
5. **The stale-part test** is a switch in a graph we own and a fork or a wrapper in one we do not.

If a library is wanted in spite of this, **`sycamore-reactive`** is the one: one thread, no executor, no `Send`
bounds, three new crates, actively maintained, and second only to the hand-written graph on every measured row.
Against it: it is eager, so every `apply` would be wrapped in `batch`; its root is a leaked `&'static` found
through a thread-local, which each test's app would have to set and dispose; and 0.10 is in beta, so 0.9's
interface is about to change.

`reactive_stores`' `Patch` is the one idea worth copying whatever is chosen: give the graph the whole new model
and let it stamp only the fields that differ.

## 7. What I could not verify

- **`reactive_graph` 0.3.0-rc1** was not read. Whether it changes the executor requirement or fixes the batched
  `ImmediateEffect` is unknown.
- **Whether the batched `ImmediateEffect` fault is known upstream.** I measured it and read its cause; I did not
  search the issue tracker.
- **A custom executor of our own** through `init_local_custom_executor` was read, not built. What ran was
  `futures`' `LocalPool` through `any_spawner`'s `futures-executor` feature.
- **`sycamore-reactive`'s `batch`** was read, not run, and its effects were measured only without it.
- **GPUI** was read, not run: in particular that a notified entity which is not a view dirties no cached view.
- **`futures-signals`, `dioxus-signals`, `generational-box`, `reactive_stores` and `xilem_core`** were read and
  their dependencies counted; none was run or timed.
- **The Mac and the iPhone.** Every timing is from the Linux machine's processor. An M1 or an iPhone would give
  other figures; the margin of two orders of magnitude makes the conclusion unlikely to change.
- **Compile cost inside this workspace.** The 6.5 s is a cold build of `reactive_graph` alone. What it adds to
  `livetree task verify`, which also compiles for iOS, macOS, the web and Android, was not measured.
- **Whether the app's own values are `Send + Sync`**, such as a display list or the loaded blocks, which decides
  how awkward `reactive_graph`'s bounds would be in practice. No crate of the workspace was changed to find out.
- **The hand-written graph's size once fitted**, about 250 lines, is an estimate; only the 169-line core was
  written and measured, and it has no tests.
