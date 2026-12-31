# The kit's views and components

How the interface kit is built from Phase 3.2 on (spec #308, ADR 0021): a tree of views kept between frames, set up by
plain functions on an arena of reactive values. It was written before the code, in the phase's first ticket (#324),
and each part is brought up to date by the ticket that builds it. It also says what the kit's controls are: their
roles and labels, the keyboard's focus, how the list, the menu, the text field, the dialog and the calendar look and
behave, and the theme. Each control is built once, in the kit, and holds no Notebook type (ADR 0009); an app shows it
through its view, and the kit keeps what is behind the view, such as `Menu`, `Dialog`, `TextField` and `Calendar`, to
itself. How the Swift app's and the Solid rewrite's controls looked and behaved is in
`docs/research/old-app-library.md`, sections 6 and 10, as evidence only (ADR 0001).

The words are those of `docs/architecture.md`, "Words this document uses": view, view tree, component, leaf, set-up,
props, scope, handle, reactive value, derived value, worker value, layer group, content number, platform view slot and
style.

## Reactive values

The crate `reactive-values`, a kit crate at layer 0 that depends on nothing. It holds one graph and one arena for each
thread, reached without a handle; the interface thread is the one that uses it. Several apps on one thread, as the
scripts of several devices run, share its graph and its arena, each root in a scope of its own.

### The arena and handles

Every value lives in the thread's arena. A **handle** names one: an index, a generation and where it was made
(`Location`), 16 bytes, `Copy` and not `Send`. `Reactive<T>` and `Derived<T>` are handles. A handle keeps nothing
alive; the value lives until its scope is dropped. A place freed by a dropped value is used again for a new value with
its generation raised, so a handle from before still finds the value gone.

### Scopes

A **scope** owns the values made while it is current. It has a name, such as `note list row 240`, and is made inside
the scope that is current then. `scope(name, set_up)` makes one and runs the set-up in it, giving back what the set-up
returned and the scope's owner. Dropping the owner drops the scope's values and every scope made inside it, at any
depth. The kit holds each owner, in the node of the view the scope belongs to, so a screen never drops one.

A scope of the thread is always there below every other, and is never dropped.

A `ScopeId`, from `current_scope_id`, names a scope without keeping it alive, for the kit to set up a view later in
the scope it was built in: `set_up_in_scope_for_kit(scope, set_up)` runs a set-up with that scope current, and panics
naming the scope when it was dropped. The kit mounts every view this way, and sets up a component that a value shows
again inside the scope of the view that holds it.

### Reactive values

A **reactive value** has one writer. A write that changes it takes a new **stamp**: the thread's graph has a
revision, a number that only grows, and the write raises it and stamps the value with it. A write of an equal value
changes nothing and takes no stamp. A read inside a derived value's run is recorded as one of its sources; a read
outside is not.

### Derived values

A **derived value** is made from a function. It is pull only, with no effects: nothing runs until something reads
it. When read, it runs again only if it never ran or a source it read last time has a newer stamp than the revision
it was last brought up to date at; it takes a new stamp only when its result differs from the kept one, so its
readers run again only then. Its sources are what its last run read, so a branch it did not take is not a source.

A handle with a plain function, `value.map(f)`, is a `Mapped` handle: it is not kept, and works `f` out again at each
read, reading its source. A view's property can take one where it shows a part of a value.

### The dead read

When a scope is dropped, each of its values is marked dropped, which a reader sees as a change: a derived value that
read one runs again at once, the next time it is read. A read of a dropped value panics with a message naming the
value, where it was made, where it was read and the dropped scope:

> the value `row data`, made at crates/interface-kit/src/view_tree/list.rs:233, was read at
> crates/notebook-notes-sidebar/src/note_row.rs:31 after its scope `note list row 240` was dropped

Where its place has been taken by another value since, the message names where it was made and where it was read, and
says the place was used again (`docs/not-yet.md`).

A derived value read while it runs, through derived values that read each other, panics naming it. A write to a value
inside a read of the same value panics naming the value and the line.

### The set-up rule

Values are made only during a set-up: the run of a scope's set-up function. A value made anywhere else, such as in
an event handler or while a derived value runs, panics in every build:

> the value `row marked` was made at crates/notebook-notes-sidebar/src/note_row.rs:12 outside a set-up, such as in
> an event handler or while a derived value runs

### What a value holds

A value made by screen code holds only data: its type is `Send` and `PartialEq`. A handle is not `Send`, so no handle
can be kept inside a value, where it could outlive its scope. The bound's error says "a value holds data, not a
handle", through `#[diagnostic::on_unimplemented]`, since the compiler's own names a raw pointer. An `Rc` in a value
becomes an `Arc`.

The kit makes its own values, which hold drawings and layouts that are not `Send`, through constructors named for the
kit: `Reactive::new_for_kit` and `derived_for_kit`. They are public, since Rust cannot keep a function to one other
crate; `cargo xtask check handle-escapes` fails screen code that calls them (rule 27). The kit's untracked read,
`Reactive::get_untracked_for_kit`, is named for the kit the same way, since inside a derived value it is a missed
read, and the check fails screen code that calls it too, as it does `set_up_in_scope_for_kit` ("Scopes") and
`View::on_key_for_kit`, whose key function may capture values ("Views and components").

### The checks

- **The check switch.** While it is on, every live derived value that is up to date is worked out again at the end of
  each frame, and the frame fails naming the first whose result differs from the kept one: a read that went untracked.
  Every script runs with it on, except one that counts instructions (`scripts.md`, "Scripts that count instructions").
  A derived value not read since the last write or drop is skipped: it has no kept result for this revision to
  compare. The next read brings it up to date, and the check covers it from then. Working a value out again does not
  count as one of its runs, though a derived value it reads may be brought up to date.
- **A write made while a derived value runs** panics in debug builds, naming the value written and the derived value
  that ran. A derived value has no effects.
- **The time limit** (#325): a derived value, or a worker value's inputs, whose own run takes longer than the limit
  panics in debug builds, naming the value. Its own run leaves out the time of the values it brings up to date inside
  it and of sending a worker value's request, so the panic names the value to fix; the check switch's second run is
  not timed. The limit is 4 ms, in one place in `graph.rs`, a guess until it is set from a measurement of the debug
  build (`docs/not-yet.md`, "The time limit outside debug builds and hosts, and a measured limit"). It is of the time
  a thread itself has worked (#542), not the clock on the wall, so a run the system puts aside on a loaded machine, or
  one that waits, is not held to it. `host-shared` reads that time from the thread's processor clock, and
  each host offers it to its interface thread as it starts, through one function of `host-shared`,
  `offer_thread_working_time_to_time_limit` (#554): the Linux host, `host-apple`'s scroll view host for macOS and iOS,
  and the test host; the kit's tests offer it as they make a kit app. The offer does not go through the host contract
  as the wake from another thread does, because it names no difference between platforms (ADR 0006): every host reads
  the same clock through `rustix` and offers it on the thread it calls the app on, which the contract leaves to the
  host, so the one function in the crate every host shares is the one place a host written later calls. The root view
  tree is mounted as the app is built, before the host starts and offers the clock, so that first mount is not timed
  (`docs/not-yet.md`). `reactive-values` itself depends on nothing outside its tests and builds for the web. Its tests
  depend on `host-shared`, which depends on it, a cycle through tests alone that Cargo builds, since the tests are a
  program of their own and `reactive-values` is built once beneath both; only a cycle among libraries would not build.
  A clock a test set before, with `set_time_limit_clock`, stays: a script's stopped clock, or a fixed clock in a test
  of the limit. A thread offered no clock times nothing. Release builds time nothing.

### Worker values

A **worker value** is made from a function of tracked inputs and a piece of work (#325). Its states are **ready**
with the answer to its latest request and **pending** with the last ready value, if any; a failure is in the work's
own result. It holds exactly what its view shows.

- **Requests.** The inputs' function is tracked as a derived value's is, and runs again only when read after a source
  changed. Each time its result differs from the last request's inputs, the worker value sends a new request with the
  next number and becomes pending. Equal inputs send nothing.
- **Where the work runs.** `worker(name, inputs, work)` runs `work` on the kit's one worker thread, which the first
  worker value that runs on it starts, for pure computation. `worker_on(name, inputs, send_request)` hands each request to the
  caller, which sends it where the work runs, such as the app's storage thread for work that reads the library
  (ADR 0008, ADR 0012); the graph never learns what storage is. The sending runs as though no derived value ran, so
  what it reads is no source of the derived value that read the worker value. There is no async runtime.
- **The answering path.** The work answers on its own thread through the request. The answer waits in the worker value's channel, and the wake the kit gives with `set_interface_thread_wake`, the
  host's, brings the interface thread round: `KitApp` sets it from the waker the host gives through
  `App::wake_from_threads_with` (#334). The wake is read when the answer is sent, so a request sent before the
  wake was set still calls it. There the kit calls `take_in_answers` before the frame, which writes each answer and
  stamps its value; an answer whose number is not the latest request's is dropped there. A derived value that read a
  worker value counts as brought up to date at the revision after its run, so the stamp of a request sent by its own
  read does not run it again.
- **Within a frame.** A read takes in an answer only right after it sent a request, so an answer already there when
  the work starts is taken in within the same frame. Any other answer waits for `take_in_answers`, so one frame sees
  one state of each worker value, and the check switch's second run of a derived value sees the state its first run
  saw.
- **A stale answer.** A newer request or the drop of the worker value's scope sets the old request's stop flag, which
  the work can check to stop early. An answer to a request whose flag is set is dropped with no wake, and the worker
  thread does not start a request whose flag was set while it waited.
- **A panic in the work.** The worker thread catches it and sends its message back, for any request, the latest or
  not, since a panic is a bug whatever its request. The next take-in of answers, by `take_in_answers` or by a read
  right after a request, panics on the interface thread, naming the worker value: "the work of the worker value
  `note search` panicked: ...". A failure the work expects belongs in its own result.
- **The check switch** works out a worker value's inputs again and fails when they differ from the latest request's.

## Views and components

- **A view** is what a set-up returns, built by the kit's builders (`column`, `row`, `text`, `button`, `list`,
  `component` and the rest) and their properties: its name (`.named(...)`), style, drawing and fill, hit kind,
  description (`.describe(role, label)`), press, and whether it declares a layer and of which kind, through one
  function. A view with no name is named by the kit after its builder, and a row's view after its list and its key.
- **A property** takes a value, a handle, or a handle with a plain function of its value. **An event** takes the action
  as a value, such as `Action::Mark(note)`, or a plain function of the event's data, such as `Action::SearchEdited`. A
  capturing closure is written only for a derived value or a worker value, and for the kit's own views in
  `on_key_for_kit`, which a segmented control uses to read its chosen index, and in `host_follower`; screen crates keep
  to `on_key`.
- **The tree is generic over the app's action type, which must be `Send`**, so no handle can travel in an action.
  The kit knows no Notebook action, and the model changes only in `apply` (ADR 0014).
- **A component** is set up by `component(name, props, set_up)`: a plain `fn` given `Copy` props, run once in a scope
  of its own that is dropped with its view. It captures nothing and returns only a view, so it reaches outside only
  through its props. A service it needs, such as a worker value that reads the library, comes in its props as a
  handle. A helper that makes values in its caller's scope and returns their handles is allowed, since it runs in
  that scope.
- **What is built** (#327): the builders `column`, `row`, `text`, `button`, `leaf`, `component` and
  `shown_when`, and the properties `named`, `style`, `draw`, `draw_from`, `fill_from`, `on_press` and `hit_kind`; #328
  added `describe`, `on_key` and `haptic_on_press`. A
  property takes a plain `&'static str`, `String` or `bool`, or a `Reactive`, a `Derived` or a `Mapped` handle,
  through the kit's `Property` trait; any other value comes through a handle. A
  component's view is named after the component unless its set-up named it.
- **A component shown while a value is true**, `shown_when(shown, name, props, set_up)`, is set up when the value
  becomes true, as `component` sets one up, in a scope inside the scope the view was built in, and dropped with its
  scope at the next frame once the value is false.
- **A list's rows** are components: each row is set up by a plain `fn` given its key, a reactive value of its data
  that the list writes, and the list's props, in a scope named after the list and the row's key (#332, "The kit's
  views").
- **A view mounted away from its opener**, such as a menu, a popover or a dialog, is set up in a scope inside the
  opener's, though the kit lays it out on top of everything, so it closes when its opener goes. As built (#339):
  `view.overlay(shown, name, props, set_up)` sets up the component while `shown` is true, in the scope of the view it is
  called on, and that view's node owns it, so dropping the opener, such as a row whose key left its list, drops the
  overlay and its scope with it and nothing reads a dropped handle. The opener's scope is the scope of the view whose
  event opened the overlay: a row's menu is the row's, a button's dialog the button's. The overlay is laid out as a root
  of its own over the whole app area, drawn in a group of its own above everything (`LayerKind::Overlay`), described
  after the tree inside the control its opener is described in, and its leaves are told to close once `shown` turns
  false; it is dropped once they are still. A view may own several overlays, such as a button's menu and the dialog one
  of its items opens; of those open, the last in the order the view declares them lies on top and is offered events. The
  kit offers a one-leaf overlay's leaf, such as a menu's, a dialog's or a calendar's, pointers, keys, scrolls, text
  commands and the platform's edit menu and paste control; a menu and a calendar, which leave the host's text input
  where it was, also answer `App::takes_keys_before_text_input`, so that the macOS host gives them the keys that type
  (`docs/design/host-contract.md`, "Keys"). Any other event, such as a menu bar item chosen, a drag of the platform's
  selection handles or the keyboard's caret floating, goes past it to what is under it (`docs/not-yet.md`). An overlay
  whose own view is not a leaf is an overlay of views (#757): while it is the topmost open one, a pointer or a scroll at
  a point where one of its views lies goes to its views by the rules the views of the tree follow, hit by place,
  followed for hovering, held while pressed and scrolled by its scroll views, and one anywhere else goes to the topmost
  of the open overlays of views under it with a view at that point (#760), and to the tree when none has one, but for a
  primary press outside one that names its closing action. Its views lie over the tree's: where they lie, no row of the
  tree is held, no panes take a finger and a scroll no view of the overlay takes is taken by nothing. Its scroll views
  are offered the events about the app and the host's scrollers beside the tree's, and moved on and drained with them,
  and a finger one of them follows stays its own when it leaves the overlay's views. A press on a view of it that is a
  drag handle starts its drag, which is followed and let go as one in the tree is, while a handle of the tree under it
  is not looked for (#758). While it is the topmost open one, Tab and Shift-Tab move the kit's focus among its described
  views alone, in their order and going round, a key goes first to its focused view and the views around it there, so
  Space or Return presses a focused button of it, and what none of them takes goes to the open overlays of views under
  it, from the topmost down (#760), and then to the tree; the ring is drawn on its focused view (#781). A press on a
  view of it that takes the focus, such as a text field, focuses it, with no ring, while a press on a button of it
  leaves the focus where it was. While a leaf of it that holds a text input document has the focus, wherever it lies
  among the views, the kit lends the host that document and offers it the platform's events first, and those it does not
  take go straight to the tree's leaf that holds a text input document; a text command goes first to the overlay's
  focused leaf, or to the leaves inside its focused view, as in the tree. A text command they do not take goes to the
  open overlays of views under it, from the topmost down, and then to the tree (#796, #760), but for Escape where the
  overlay names its closing action. `platform_sheet` opens one in a sheet of the platform's
  (`docs/design/platform-sheet.md`), and `sheet` picks that or the panel (`docs/design/native-views.md`).
  `overlay_of_views`, beside `overlay`, opens one with the action that closes it, since the app owns the value that
  shows it (#782): Escape that none of the topmost one's views takes, and a primary press at a point where none of its
  views lies, send that action, before anything under it is offered either, so the press reaches nothing under it; one
  opened by `overlay` names no such action, and both go on to the open overlays of views under it and then to the tree,
  as any other key or press does. However an overlay of views closes, by those, by the app's own value or with its
  opener, the focus goes from its view back to the control under the overlays that had the host's text input before the
  focus went in, such as a text field of the page or the view around a leaf that held its own text input, while a view
  still describes it and it is not disabled, or it is the main control. With one overlay over another that is still
  open, the focus stays in the lower one (#759, #760): it goes back to the control of the lower one it came from, with a
  text input or without, to the opener's control when it came from none there or that one is gone or disabled, to the
  lower one's first stop when the opener is not in it or takes no keys, and to the main control when the lower one has
  no stop, so never to another control under it. An app whose main control holds its own text input, as the notebook
  view does, takes typing again then, though it lies under the lower one. From the main control it does not go back to
  what had the text input before as the lower one closes. When both have closed, it goes to what had the text input
  before the lower one (#759), and with none, to the nearest opener around them that takes keys. With none of these, it
  goes to the opener's control, its own or that of its leaf that takes the focus, as a text field's is (#759), or the
  nearest described view's around the opener, with the ring drawn there if it was drawn, and to the control focused at
  start, or the main one, when Tab does not stop on that control, such as a group's. Escape held down closes one overlay
  alone: its repeats close no other and leave the focus where it was given back. A focus that was never moved into the
  overlay stays where it is. An overlay of views one of whose views is marked `focused_at_start`, as the kit's panel is,
  has the focus on that view as it opens, and while it is open no key goes past the overlays to the page but Escape,
  where none of them closes by it, and one that types text, with neither Control nor Command held and no control
  character for its text, while a field of an overlay has the text input, which goes on to the host (#197). The ring
  leaves the closing overlay's views at once, while they still go away; it stays on a view of an overlay that another
  overlay opened over, where the focus still is, as on a view of the page. A menu or a calendar passes on what it does
  not take, such as Backspace or a paste, so the views and the shell under it may act on it (`docs/not-yet.md`). A
  dialog is modal: of the events it is offered, it hands back to the host only a key that types text, for the host's
  text input, and nothing under it sees any of them. A view marked `describe_in` has its overlays described inside the
  control it names; a view that describes itself, such as the info sidebar's Note Actions button since #565, has its
  overlays described inside its own control. While an overlay takes the pointer, the views under it still follow where
  the pointer is for hovering. An overlay opened by a view inside another, such as a panel's menu or its dialog, is
  mounted, laid out and drawn like one of the tree, just above the overlay its opener lies in, and is described inside
  its opener's control there (#760). It is offered events first, and Escape or a press outside it closes it alone. What
  a menu does not take goes to the overlay of views under it, not past it to the tree: a key or a text command to its
  focused view, a pointer to the topmost open overlay with a view at the point, and Tab, which closes the menu, moves on
  among that overlay's views. A menu or a dialog of one leaf takes none of the kit's focus, so it stays on the button
  that opened it by key, and where it was when a press opened it. An overlay goes with the one its opener lies in, and
  is not opened again while that one goes away. It sends no closing action then, so the app's value is left as it was,
  and the overlay shows again when the lower one opens next unless the app turned that value false.
- Notebook's menus, dialogs and day picker are such overlays (#339): the notebook switcher's menu and its notebook
  dialogs over the switcher, the note list filter menu and Delete All over the note list filter button, a row's menu and
  its Delete dialogs over the row, and the note actions menu, the written day's day picker, and Delete Note's dialog
  over the Note Actions button of the note's header. The shell keeps which one is open, and forgets it once its opener
  no longer shows: the notes sidebar hides, the row leaves the list, the header leaves the view. A dialog that goes so
  gives the notebook view its text input back, as an answered one does.
- No script switches the notebook while a row's menu is open, as #339 asked, since nothing can switch it then. A
  press anywhere outside an open menu closes the menu and reaches nothing under it, and no key or menu bar item
  switches notebooks. Another device deleting the open notebook does not switch it either, menu or not
  (`docs/not-yet.md`). `note-row-menu-goes-with-its-row.script`, in which another device moves the row's note away,
  and `note-row-menu-goes-when-the-notes-list-hides.script` stand in for it.

**The handle rule**, rule 27 of `docs/architecture.md`: screen code keeps a handle only in its own scope's closures,
its props and its children, and screen code is functions. `cargo xtask check handle-escapes` reads the written types of
the screen crates and fails on a handle inside a cell, a shared pointer, a lock, a collection or another handle, as rule
27 lists them; in a field of a type whose name ends in `Model` or `Action`; in a `static` or a
`thread_local!`; on a type that implements the leaf trait, `Leaf`; and on a call of the kit's own constructors and
untracked read. Rule 28 keeps the crates on the interface thread from reaching storage, files, the network or
`thread::sleep`.

## Stores

The owner asked for state to live beside the screen that owns it, so that not everything sits in the one interface
model (#346). A **store** is the interface model's own pattern at a smaller size, in a component's scope: an action type
of its own, a plain function that applies an action, and fields stamped by comparing. Nothing is added to the graph,
and no effect or observer is introduced.

- **What it is.** A store is a small model with an action type of its own and a plain function that applies an action
  to it, giving back the new model and, if any, one action for its parent. It is made during a component's set-up and
  lives in that component's scope, so it goes when the component goes, with its values; the component made again
  starts from the store's first model.
- **Its fields are reactive values**, made in the component's scope by a function the store is given and stamped by
  comparing after its function ran, as the interface model's are, so its action draws again only the views that read
  a field it changed. The component and its children read them through handles in their props.
- **Views inside it send its actions** as plain values, as `on_press(FormAction::Done)`: a view whose actions are the
  store's is built of that type, and the store's boundary carries each to the store. A component with an action type
  of its own that is no store, such as a stepper's, sits inside a parent with another through a plain mapping function
  at its boundary, such as `FormAction::Step`. The kit carries every action across each boundary it meets on its way
  up, so a view knows only its own action type.
- **Which store an action goes to.** The nearest boundary around the view that sent it: an action goes to the store
  whose view holds the sender most closely. With two stores of one type in reach, the inner one takes it; a view
  reaches an outer store only through what the stores between send up. So a view never names a store, and a component
  can be placed inside another of its own kind.
- **Out of a store goes one way: up.** Its function may return one action for its parent, such as "start this run". A
  store never reaches into another store, and nothing outside changes a store but its own actions, so every change
  still has one path that can be read.
- **The order within a frame is fixed.** When the kit's app applies what an event sent, each sent action in the order
  it was sent: a store's action first, then what it sent up, and so on through each store to the root's `apply`, before
  the next sent action and before the frame. `store-done-sends-one-action-up-after-its-own` shows it.
- **The rules already in force hold.** A store is made only during set-up: making one anywhere else panics naming it
  and the line, as any value does, since its model is a value of its scope. Its model holds only data, never a
  handle: the model's type is a value's (`Send` and `PartialEq`), and its action type is a value's too (`ValueData`),
  so the compiler refuses a handle in either with "a value holds data, not a handle". `handle-escapes` counts a `Store` as a handle,
  and a store's model and action are named with `Model` and `Action` at the end, so a handle written into either, or a
  store kept outside its scope, fails the check. A store's function reaches storage, files and the network only as
  the root's does: through a worker value its component is given, or by sending up an action the root answers.
- **What stays in the interface model.** Anything saved, synced or undone, and anything more than one screen shares,
  reads or changes, such as a value an action of the root sets. What belongs to one screen alone may be a store: a
  dialog's draft, a pane's open section, a viewer's zoom.
- **No undo of a store's own changes.** A change that should be undone is the interface model's by the rule above, so a
  store offers no undo, and a draft lost when its component goes is lost as a closed dialog's is.
- **Scripts see every action of every store**, named by its store, through the kit's record of the actions applied for
  the last frame, the root's named `app`: `expect actions applied "form: Draft(\"A\")"`. A test reads the same as one
  of the root's actions. A store's name is what the record names it by, so two stores alive at once are given names of
  their own where a script must tell them apart, and none is named `app`. The record is the action as Rust writes it
  for debugging, so a renamed variant changes the scripts that name it.
- **Its model is one reactive value of its scope**, which no view reads: it is held there so that it goes with the
  scope, and is written after each of its actions with no reader to run again. Each action clones the model and
  compares the new one whole, which suits a model of a few fields, such as a draft and a step; a store that would hold
  a long list is weighed again when one is written.
- **An action for a store that has gone falls away**, with whatever it would have sent up and with no line in the
  record: a view that took the pointer before its component went may still send on the release
  (`an_action_for_a_store_gone_since_its_view_took_the_pointer_falls_away`). The same late release through a boundary
  of `map_actions` alone, with no store, still reaches the root.

As built (#346): `store(name, StoreParts { model, make_values, stamp_values, apply })` makes a `Store`, a `Copy`
handle whose `values()` are its fields' values; `View::sending_to(store)` makes a view whose actions go to the store,
of the type the store sends up; and `View::map_actions(map)` maps a component's actions by a plain function. Every
action a view sends is the kit's `Sent`, either an action of its tree's type or one for a store, which carries the
store's action across each boundary above it; a leaf inside a boundary is given a context that carries what it sends
across it. `KitApp::keep_actions_applied` keeps the record and `actions_applied` reads it. `ControlsApp`'s page `store`
has a form whose draft and step are a store in its scope, with a stepper of its own action type and a Done that sends
one action up.

**The notes sidebar** keeps no store yet. Its search text, the one value of the interface model that only it edits, is
shared by the rule above: New Note, from the notebook view's control and its key as well as the sidebar's button, Show
Recently Deleted and a change of notebook empty it, the found word's mark in the notebook view goes when it
changes, and the root's search reads it. Nothing else in the interface model belongs to the sidebar alone today
(`docs/open-questions/0019-the-notes-sidebar-own-store.md`).

## Leaves

A **leaf** implements the kit's leaf trait, generic over the action type: how it measures, its drawing in its own
coordinates, the children it places (for a list), what it does with a pointer, a scroll and a key, whether it takes
the focus, its text input document and its description. Its trait is given a way to send an action and a way to ask
the host for something, such as a haptic, the clipboard or a scroller; the kit drains every request and gives a reply
back to the leaf that asked. The kit's text, text field, list and the rest are leaves, and so is the notebook view, in
`notebook-app`. No screen implements the trait: rule 27 fails a type in a screen crate that does, and since
`notebook-app` is a screen crate, the notebook view's leaf is one line in `exceptions.txt`.

The trait as built, `Leaf<A>` (#327, #328), has measuring, drawing, whether the leaf is still, a key that reaches it, a
scroll whose point lies in it, given in its own coordinates, whether a press gives it the keyboard's focus, the reply
to a service it asked for, and its descriptions, in its own coordinates. A key, a scroll and a reply are given a
`LeafContext`, through which the leaf sends the app an action (`send`), asks the host for a service (`ask`, which
gives the request's id), or asks for something with no reply, such as a scroller (`request`), whose region the kit
moves from the leaf's own coordinates into the app area; no other request's places are moved. The kit gives its own
services ids from 2³² up, leaving the lower ones to the services the leaves drain, and keeps which leaf asked and
where it was then: a reply to one of its ids goes to that leaf, if it is still mounted, with a context at that place,
and is taken whether or not it is; a reply to a service a leaf drained goes as the paragraph on the platform's events
below says; any other host event goes on to the views and the app's `other_events`.

The kit also tells a leaf the size it is laid out at whenever that changes (`sized`, #820), also while none of it shows
and it is not drawn, so that a text field scrolled out of sight describes where it lies and is a stop.

The trait also takes the pointer, in its own coordinates: a press of the primary button when the leaf is the topmost
view under it that takes the pointer, and, once it used that press, every pointer event of the primary button up to and
including the release or a cancel, so a drag stays with it; a press it uses sends no view's press. It takes an editing
command from the platform while it has the focus or lies inside the focused view, as below, and the host's state
(`follow_host`) when the host starts the app, when its state changes, and when the leaf is mounted after the app
started, as inside `shown_when`. It may say what lies under a point (`hit_kind`), over the view's own. A leaf that holds
a text input document says what it types (`text_input_content_type`), lends the document through a `RefMut`
(`text_input`), and is told through `text_input_written`, with a context, when the host wrote to it or the kit ended its
composition. A leaf's `ScrollerMoved` still comes with the first leaf that sets a scroller (`docs/not-yet.md`). The
kit's text leaf lays its words out on one line through `text-layout` (ADR 0005) as a derived value, so a change of its
words lays it out and measures it again.

A leaf may follow the kit's keyboard focus (#569). One that says it follows the views (`follows_views`) is told through
`follow_views` which controls the views describe and where the kit's focus is, a `ViewsSeen`, after each event about the
host or that something took, or that changed a value or the focus, and before each frame. It asks the kit to move the
focus through `take_focus_request` ("The kit's app"), which the kit asks after every event all the same, with every
leaf's request in one take in tree order, so the last usable one wins. The rule does not ask where the leaf's
description is: a leaf whose control is a view around it, as the notebook view's column is around its component, reads
whether the focus is on that view's control and asks to move the focus there by that control's id. The kit tells the
followers only while the tree or an open overlay holds a leaf that follows the views, since telling them describes the
tree. A leaf inside an open overlay, of one leaf or of views, is told and asked as the tree's leaves are, after them, so
its request wins over one of the tree's, and one inside an overlay that is going is neither told nor asked, so that what
is going away moves no focus (#759).

The platform's editing events and the menu bar's choices reach the leaf outside the overlays that the kit lends the
host's text input (#569): the focused leaf that holds a text input document, else the first leaf that holds its own text
input (`holds_own_text_input`), as "Text input" says, even while a one-leaf overlay holds the text input. The leaf of an
open one-leaf overlay is offered the edit menu wanted and the paste control pressed first, and a dialog settles them;
the focused leaf of an open overlay of views that holds a text input document is offered every kind first (#796). Every
kind an overlay did not settle goes to the leaf outside through `platform_event`: the edit menu wanted, the platform's
selection drag started and ended, the keyboard caret float started and ended, the text input ended, the paste control
pressed and a menu bar item chosen. The leaf says whether it used each, and what it ignores goes on to `other_events`;
the notebook view's leaf ignores every menu bar item chosen, which the app's `other_events` take, but for an item of the
menu bar's Edit menu chosen while a dialog is open or a text field has the focus, which the app hands the kit as its key
("The notebook view's leaf"). Find with no dialog open and the items of the Spelling submenu, which have no key, are not
handed over, and go to `other_events`. The rule follows the text input because each of these events is about the text
the host edits, and the menu bar's choices, such as Bold or Paste, act on it too; it skips the one-leaf overlays so that
a menu bar's choice, a selection drag and the caret float go past a dialog, with a field or without, as
`docs/not-yet.md` says. An item of the menu bar's Edit menu outside its Spelling submenu does not, as the app hands the
kit its key in its place. A leaf that puts a service on the requests it drains (`drain_requests`), with an id of its own
below the kit's, takes the reply through `reply_to_drained`; the kit keeps which leaf drained each service until the
reply comes or the leaf is gone, and a reply the leaf ignores, or whose leaf is gone, goes on to `other_events`. The
leaves of the tree and of every overlay, open or going, are drained and moved on to each frame (#759), after a look for
overlays that is made only while one is mounted (`OverlaysMounted`). A leaf that neither is lent the text input nor
would be but for an overlay gets none of these events, so a menu bar choice that must act whatever the focus, such as
New Note, belongs in the app's `other_events`. Following the views, asking to move the focus and taking these events do
not depend on the leaf being shown: a hidden leaf that follows the views is told and asked as a shown one is.

A key and a text command reach a leaf inside the focused view (#575). The focused view is the one that describes the
focused control; a leaf's own description makes its view that one, but a control described by a view around the leaf,
as the notebook view's column is around its component, would leave the leaf no key and no text command. So the kit
offers a key on such a view first to the leaves inside it, in tree order, until one takes it, and then to the view as
"Events and the focus" says; and a text command, when no leaf describes the focused control, goes to those leaves the
same way. A leaf inside is one under the view whose own view, and every view between, describes nothing: a view
inside that describes a control is a control of its own, which the focus reaches by itself, so neither it nor any leaf
in it is offered the focused view's keys. A key a leaf inside took leaves whether the focus is drawn as it was, since
typing in a text area draws no ring and should not make the next control the app moves the focus to draw one; a key
every leaf inside leaves goes on to the view and the views around it. Whether a leaf inside is shown is not
checked: only the notebook view's leaf is one, and it is shown whenever its column is.

### The notebook view's leaf

The notebook view is a leaf in `notebook-app` (#340), with its content declared a layer of the kind `LeafContent`,
the kind for a leaf that draws a long surface of its own, which the ticket calls the notebook view's. In the strip it
is the middle pane, so a pan moves only the panes' group offsets and draws it again no more; on the desktop, where the
side panels' middle part is still empty, it is set up under the sidebars and the toolbar at the root. It draws in its
own coordinates: the host scroller's fraction of a pixel is its group's offset, a value of its own, so a scroll that moves
by less than a pixel draws it again no more. The paper is an item of its own, a view at the root under the strip that
fills the app area, so a pan shows paper wherever no pane is. The strip's fade at the bottom is a view after the leaf in
the middle pane, named `bottom fade`, so a pan moves it with the pane and draws it again no more; the fade under a
covered top is a view at the end of the root, named `covered top fade` (#342), which fills the app area, so the fade
spans the app area's width rather than the notebook view's. On a host that draws the selection, the slot of its selection views follows the leaf's content
layer (#341), so everything drawn after the leaf, the strip's fade, the toolbar and the pane after the middle one among
it, lies over the platform's selection, and the pane that holds the leaf gets no layer group of its own.

It holds the notebook's text input document, answered in its own coordinates. One vector of the shell's,
`notebook_view_place`, the strip's shift and the scroller's fraction, takes the app area to the leaf's coordinates, and
its drawing, its document and its hit kinds all move by it, so what it draws and what it answers agree. The notebook view starts and stops the
host's text input itself, on a tap and as a dialog or the search field takes it, so its leaf says it holds its own text
input (`holds_own_text_input`), and the kit lends its document while no focused leaf holds one (see "Text input").

The shell still keeps the open library's blocks, applies the patches and draws the leaf's items once a frame has moved
it on, in the app area, and moves them into the leaf's coordinates; a number it raises only when those items change is a
reactive value the leaf's drawing reads, so typing a letter draws the notebook view again and nothing else. While the
strip holds the notebook view wholly out of the app area, where the kit draws none of it, the shell records no block,
caret or selection as drawn, since the frame shows none of them, and the test host's check after every frame holds the
blocks recorded to the glyphs the frame drew. Asked what lies under a point, the leaf moves the point back into the app
area and asks the shell. The leaf moves the whole shell on before each frame and drains the shell's requests, through
the leaf trait's `advance` and `drain_requests`, which the kit calls on every shown leaf, with any place in the requests
in the app area (#342). The leaf follows the views (`follows_views`): it tells the shell where the kit's focus is and
takes the shell's focus requests (#570). It takes the platform's editing events through `platform_event` and the replies
to the services the shell drains through `reply_to_drained` (#574); a reply whose draining leaf is gone, as when the
notebook view moves between the root and the strip's pane, goes on to the app's `other_events`, which take it for the
shell. The menu bar's choices go to the app's `other_events` and not to the leaf, which gets none while a kit text field
has the focus. New Note, showing or hiding each sidebar, Find and the Spelling submenu's items act whatever the focus,
and Undo and Redo unless a text field has it or a dialog is open (#693); the other items of the menu bar's Edit menu act
on the notebook view only while it has the focus, and are ignored with the focus on another control, such as the note
list, as their keys are. The leaf takes the notebook view's keys and text commands as the leaf inside the focused view
(#575), so a text command with the focus on another control, such as the note list, no longer acts on the notebook view.
A key for an action that applies wherever the focus is, such as New Note's, that no view took goes with the focus off
the notebook view to the app's `other_events` too, so it acts with the focus on a sidebar or the search field.
It takes the notebook view's scroll through `scroll`, a scroll whose point lies in its rectangle that no view over it
took (#571), moving the point back into the app area as it does for a hit kind. For it the shell hides the
toolbar, rests the chrome and follows storage, and offers it to the notebook view's kit scroller; what that leaves goes to the side panels' `SidePanelsPlace` as the sideways swipe. The leaf
does not cover the whole app area: on the strip it lies in the middle pane, and at the root its group offset moves it up
by the part of a point the host's scroller lies past a whole one, leaving that thin a band along the bottom. So a leaf
of the whole app area under it, `scroll around the notebook view`, takes for the notebook view's scroll a scroll that no
view over it took: one over a sidebar pane of the strip or in that band. At the root the notebook view's leaf is offered
a scroll in its rectangle before `scroll around the notebook view` and always takes that, so the notebook view's leaf,
not the leaf around it, takes a scroll over a desktop sidebar that the sidebar's views leave. The kit's scroll views are
offered a scroll before these leaves; a wheel and a gesture's start test a scroll view's region, so none of them takes a
scroll over the notebook view, and where the app scrolls its own views a gesture a sidebar's list took stays with the
list to its end even once its later events lie over the notebook view.
It takes a mouse's primary press through `pointer` (#576), with the list drag's, since it says it takes the pointer
(`Leaf::takes_pointer`): the kit offers it a primary press on its rectangle that no view over it takes, and once it uses
the press every pointer event of the primary button up to and including the release or a cancel, so a selection drag
that leaves the notebook view, or scrolls it past the viewport, stays with it. It takes the secondary press the same
way, which opens the context menu and gives it the focus over note text (#577), but only the press: once it used one,
the views hold the pointer, so the moves with the secondary button held and its release reach nothing, and show no
pointer shape. The kit offers a secondary press only to a leaf that takes the pointer, never to one that only takes the
focus, such as a text field's, and none while a press of a view, a row or a leaf, or a drag, is held: a right click on
note text then opens no menu and moves no focus, and its release leaves the press going, since only the primary button's
release or a cancel ends it, and during a view's drag the drag keeps it. Only a primary or a secondary press on note
text gives the notebook view the focus; another button's press, such as the middle one, moves none. A leaf that takes
the pointer says itself whether it used a press, so a press it does not use, as where the platform runs the selection
gestures, is ignored. A finger's or a pen's press reaches it the same way (#578), with the toolbar hidden by a finger's
press, the list drag's, and the tap in the margin, which the leaf uses so that its lift reaches it; the kit's hold of a
leaf is of the pointer that pressed, so another finger's moves and lift do not reach the leaf. Another finger's press
that reaches something else, such as a sidebar's row, but no view that follows the pointer, ends the hold with a cancel
to the leaf, so a lifted list item goes back; one on the leaf is given to it with no cancel, and the shell drops the
list drag or the tap in the margin for it itself, and it takes the hold if the leaf uses it. The strip's panes are
offered a finger's press before the leaf, so a finger that pans the strip from the notebook view still pans it, and the
pan's start cancels the leaf's hold, of that finger or another, so the tap in the margin places no caret. `scroll around
the notebook view` takes the pointer too, for a press in the band along the bottom, which no view takes; the strip's
sidebar panes take the pointer themselves. A mouse's move without a press reaches the leaf that takes the pointer under
it, passing over the views that follow the pointer with every view inside them, such as a sidebar's edge, and a leave
reaches that leaf when a later move goes off it, or the mouse leaves the window or is cancelled (#579); a move no hold
takes counts, so the moves after a press nothing holds hover too, as with the middle button held or after a primary
press the leaf did not use, since the kit knows a button only through what holds its press (#582). So the notebook
view's leaf, or `scroll around the notebook view` in the band, shapes the pointer, shows the toolbar for the move, by
the rule in `docs/design/toolbar.md`, "When it shows with a mouse", and shows the list marker's grab, and where the
notebook view lies under a sidebar's edge at the root it shows the edge's resize shape and holds the toolbar back. While
a leaf holds any pointer, or a view or a row holds the mouse's press, no such move reaches a leaf, nor a leave, and the
hover stays as it was, so a mouse moved over the notebook view or a desktop sidebar during a finger's hold of the
notebook view, or while a sidebar's row holds its press, reaches nothing and shapes no pointer. Each desktop sidebar's
view and each sidebar's button follow the pointer (#573), so the hover passes over them to the notebook view's leaf
under them, which shapes the pointer and shows the toolbar there as over the notebook view, and holds the toolbar back
over a sidebar's edge. A desktop sidebar's view takes a primary press where its contents leave it bare and holds it
until the button lifts, so a drag begun there hovers nothing it passes over. A primary press that any view following the
pointer takes, a sidebar's edge's among them, hides the focus ring as any press does. The root's news of every pointer,
which the kit sends before any view takes the event and the shell applies after the views and the leaf have taken it,
hides the toolbar for a finger's press over any sidebar, desktop or on the strip, whichever view takes it, a row that
holds it shared among them, as for one on the notebook view, but for a press on the toolbar where it floats over a
sidebar; a mouse's or a pen's press over a sidebar does nothing. Over a sidebar pane of the strip, the toolbar or the
new note control, where no leaf takes the pointer, that news also shapes the pointer and shows the toolbar for a mouse's
enter or move with no mouse button held, so that news hovers nothing while any mouse button is held, as when a press a
row or the toolbar holds passes over a pane (#580). A mouse's leave of the window, and its cancel with no hold on, reach
each part of the shell once: the root's news of every pointer fades the new note control, whose place it follows (#603),
and the chrome for the leave; a mouse that leaves from over a sidebar pane of the strip, where no leaf lies, left the
leaf when it moved onto the pane, so there is nothing hovered left to clear. A leave leaves the pointer's shape as it
was, which the next move over the app area sets again. For a mouse's cancel with no mouse button held, the root's news
of every pointer ends a selection still going, while when a leaf holds the pointer it is given the cancel itself (#581);
the shell does not remember the selection's note for a cancel with no hold on, which changes no selection. A press of
another button than the primary and the secondary, and a release of any button with no hold on, as the secondary's after
a press no view used or the primary's after a press the leaf did not use, reach nothing and answer the host `Ignored`
(#582). A mouse's button pressed while the spelling bar is open and no other is held goes down and is let go as the
primary one (`docs/design/spelling.md`). The root's news of every pointer ends a selection still going for a mouse's
primary release, which matters only for a hold the kit dropped with no cancel to the leaf, as when an open overlay takes
an event of the held pointer. So a right click during the leaf's hold of the primary press reaches nothing, its release
too, and leaves the drag to the primary button. A finger's drag over the toolbar's row, where the app scrolls its own
views, goes to the toolbar's bar, whose scroll view hears only the presses on it, so a second finger's press over the
notebook view leaves a first finger's drag on the row going. A host scroller's moves, with the new note pull that
follows the notebook view's scroller, go to the app's other events, which offer them to the notebook view's scroller
(#583); a script sees one applied as the app's own action, `expect actions applied`. The notebook view describes itself
since #568: a column named `notebook view` around its component, whose name is the shell's `NOTEBOOK_VIEW`, is described
as a text area labelled "Notebook" at its own place. The column is a view of its own because a component adds none, so a
description on the component would sit on the leaf's node and move with the group offset the leaf takes from the
scroller's fraction, half a point at a scale of 2 on the Mac. At the root that is the app area. On the strip it is the
middle pane's place, in tree order after the notes sidebar's pane, because a described view is described where it is
laid out and in the tree's order, as the strip's sidebar panes are (#564). Unlike those panes it is not described only
where it shows: with the notes sidebar open across a phone's strip it is described wholly off the screen's right edge,
so that it stays a control the kit's focus rests on and returns to, as the control the focus starts on. It is described
from the start, before the library opens and while a notebook switch or a change of text size has no notebook open, and
the kit's focus starts on it then. The new note control is a bar of one button, the view `new note`, which describes
itself after the notebook view at the root and at the end of the middle pane on the strip, and takes its presses and
keys (#603). The info sidebar's views describe its headers themselves since #565. The column is marked
`focused_at_start` and `described_focused_with_window`, so the kit's focus starts on the notebook view, and the notebook
view is described focused only while the window has the keyboard's focus too. The shell keeps no focus of its own
(#526): the kit offers its leaf a key only while the kit's focus is on the notebook view, after the focus's own keys,
and the shell leaves Ctrl+Tab to the kit. As the kit's focus moves onto or off the notebook view, the shell focuses or
unfocuses the notebook view in its model and starts or stops its text input, or hands it to the search field. A press on
note text, Escape in search, search text changed outside the field and the New Notebook dialog's answer ask the kit to
move the focus through the leaf's `take_focus_request`, as search opening asks for its field. A dialog opening asks for
nothing: the dialog is an overlay that draws its own focus and holds the text input for its field, while the kit's focus
stays on the control that opened it (`docs/not-yet.md`, "Dialogs and an app of views alone moving the keyboard's
focus"). A raise of the keyboard asked while the shell's request for the notebook view is asked or under way is sent
once its text input starts. The kit's `FocusRequestWithRaise` holds the request with its raise (#551): an ask for
another control drops the raise, and the first views after the take that describe the notebook view settle it, raising
the keyboard only when they show the focus there.

## The node

The kit keeps a node for each mounted view: its laid-out rectangle; whether it is held and focused, as reactive
values; its measuring, its drawing and its group numbers (offset, scaling, turn, opacity) as derived values; its key;
and its scope, if it has one. Measuring a leaf is a tracked read, like drawing, so the kit lays a leaf out again when a
value it read changes. Nothing tells a view to draw again.

A leaf's measured size is a derived value of its node; each frame the kit reads it, and gives Taffy a new size only
when it differs. The node's drawing is a derived value of the view's looks and its leaf's drawing, reading the view's
size, which the kit writes after each layout. The kit compares how many times each drawing has run with the last
frame's to say which views were drawn again.

## The style

A small type of the kit's own: a direction, sizes, gaps, padding, alignment, growing and shrinking, and a fixed or
absolute place. It maps onto Taffy's style, Taffy is pinned to one version and seen by `interface-kit` alone, and the
style grows only when a screen needs more.

As built (#327), `Style` holds a `Direction`, a width and a height as a `Length` (`Auto`, `Fixed` or `Fill`), padding as
`geometry::Insets`, a gap, grow and shrink, where children sit across and along it as an `Alignment`, and a `Placing`,
in turn or at a point. `Style::COLUMN` and `Style::ROW` are the defaults of the two builders. Taffy is release 0.16.1
with only its flexbox, and lays out with its own rounding off: the kit rounds each view's place in the app area to whole
device pixels at the frame, once, and offsets each group from its parent's rounded place. The root is laid out at the
app area's size.

Wrapping came with the form (#753): `Style::wraps` lets a child that does not fit after the ones before it start a new
line, the style's gap away, as Taffy's `flex_wrap`. The line is chosen by each child's own length before it grows or
shrinks, and a child alone on a line that is still too long shrinks as its `shrink` allows.

Shrinking past the content came with the panel (#197): a view shrinks no further than its content, unless
`Style::shrinks_past_content` lets it, as Taffy's minimum size of zero does. A scroll view marked so is as tall as its
content where there is room, and scrolls in what room there is where there is not.

## Events and the focus

- A pointer is routed by hit testing down the tree, the topmost view that takes it first; a scroll likewise. A key goes
  to the leaves inside the focused view, then to the focused view, then up through its parents, then to the app's
  actions that apply wherever the focus is. An open menu or dialog is offered everything first: the topmost open
  overlay's leaf takes each pointer, key, text command and scroll before any view, and one it takes
  lets go of what held the pointer under it. The topmost open overlay of several views is offered them first too, by the
  rules the views of the tree follow, and what it does not take goes on under it ("Views and components", #720).
- Where a view declares gestures (`View::gesture`, #1174), a touch is settled by the contest of
  `docs/design/gestures.md` instead, beside the routing above for the views that declare none. What lies behind a view
  that declares one takes no part, whichever way it takes its touches.
- The focus follows the rules of "The keyboard's focus", with the focus order read
  from the tree. The kit draws the focus ring.
- `App::hit_kind` is answered by hit testing the tree, each view saying what kind it is, with the background as the
  default.
- `App::is_bare_paper` is answered the same way (#688). A view is bare where its hit kind is the background, and not
  where it has another kind or takes presses. `bare_paper()` makes a view's own surface bare whatever its hit kind, as a
  sidebar's is, and a leaf may answer for itself (`is_bare_paper`), as the notebook view and a dialog do.
- As built (#328): `KitApp` holds one `KeyboardFocus`, whose main control is the root view, by its name with part 0, and
  whose stops are the views' and leaves' descriptions in tree order. Tab from a main control that is not described moves
  as from any control but the text area, and Tab with no stop to move to is not taken. A key goes to the focus's own
  keys, then to the view that describes the focused control, or the root while the focus is on an undescribed main
  control: for a described view the leaves inside it that describe nothing (#575, "Leaves"), then its leaf, then its
  `on_key`, then, for Return or Space, its press; then up through the views around it, each its leaf and then its
  `on_key`; then to `other_events`. Since the focus's own keys come first, a focused leaf never sees Tab or Left and
  Right in a group of buttons, but for a group of segments alone, whose own keys Left and Right are: a form's segmented
  control, or a bar described as a group that holds a segmented control alone. Escape is the exception: it goes to the
  views first, and gives the focus back only when none took it, so a text field cancels with it and keeps the focus. A
  view marked `focused_at_start` has the focus when the app starts. When no such view describes a control then, such as
  one shown only once the app's data loads, the first one described gets it after the event or frame in which it is
  first described, if the focus is on the main control then, however it got back there; a warm-up starts nothing (#536).
  The host's text input follows, and the leaves that follow the views are told where the focus is. Escape that no view
  takes and that closes no overlay of views, a focused control that is gone or disabled when the next key comes, and
  `FocusRequest::BackToStart` share one rule (`KeyboardFocus::go_back_to_start`,
  #534): the focus goes back to the view focused at start while it is described and not disabled, and to the main
  control otherwise, Escape from the main control too, so in the notebook the notebook view gets it back after Escape on
  a sidebar's control. Escape leaves whether the focus is drawn as it was, and Escape while the focus is already where
  it would go back to is not taken, so it goes on to `other_events`. An app with no view focused at start goes back to
  the main control. A dialog
  still gives the focus back to where it was when it opened. A control inside a text field, such as its clear button,
  is no stop of the focus: the pointer alone reaches it, as on the platforms. A key the focused view took draws the
  focus, unless a leaf inside it took it ("Leaves"). A press of the primary button stops drawing the focus, and when
  the topmost view under it that takes the pointer is a leaf that takes the focus, that leaf gets it. A
  scroll that no scroll view takes goes to the topmost leaf under its point that takes it. Each view's node holds
  whether it describes the focused control and whether its ring shows, as reactive values that the kit writes after each
  event and before each frame; the ring shows while the focus is drawn and off the main control, around the whole view,
  for any role but a list or a text area, whose caret shows its focus, and is drawn after the view's own drawing, so
  moving the focus draws again only the two views it moved between. For a control the view's leaf describes,
  the ring goes around that control's rectangle and not the whole view (#526). A view's drawing reads whether
  it is focused through `DrawContext::focused`, and a view that takes a press whether the pointer's press on it has yet to let go through `DrawContext::held`, which only such a view keeps a value for (#562). A
  press with `haptic_on_press`, by the pointer or by Return or Space on the focused view, asks a host whose haptics are
  played to play it, and the reply is dropped. Two described views of one name, or a view inside the root with the
  root's name, panic in a debug build when the kit gathers the views' descriptions.
- As built (#327): an event that tells of the app as a whole (started, its state changed, its lifecycle, the window's
  focus or place, a wake) is offered to every scroll view, and the host's state to every leaf through `follow_host`;
  any other event goes to the scroll views, the topmost first until one takes it. A wheel's scroll that one takes
  stops there; every other event, one a scroll view takes too, then goes to the views. A press of the primary
  button sends the action of the topmost view under it that has one, and the hit kind is the topmost one given. A view
  whose hit kind is the background lets the pointer through, it and the views under it among its siblings, to what
  lies under the view around it. A mouse's press, either button, on a view that takes the pointer is taken even when
  no view acts on it, as a press on a sidebar's bare fill is (#563) and a right click on the toolbar's bar; a finger's
  or a pen's press with nothing to act on it is ignored, and so is a press that a leaf taking the pointer only through
  `Leaf::takes_pointer` says it did not use. Until a pointer whose press was taken lifts or is cancelled, its moves
  hover no leaf.
- As built (#342): `.on_pointer(action)` makes a view follow the pointer, each event sent as an action made from the
  event, in the app area, and the time. A view under the pointer gets its moves, and a leave once the pointer is off
  it; a press of the primary button that lands on it, as the topmost view under the point that takes
  the pointer, makes every later event of that pointer its own until the pointer lifts or is
  cancelled, and each such event counts as taken. A sidebar's edge follows the pointer this way.
- As built (#342): `.on_any_pointer(action)` on the root sends an action for every pointer event that no open menu or
  dialog takes, and takes nothing. The action is sent before the event is routed but, like every action, applied after
  it, so the views and the leaf take the event before the action is followed. The notebook's shell follows presses
  this way, asking the kit to focus the notebook view after a press on note text, and the pointer with its chrome's
  fading.

## The kit's app

`KitApp` implements `host_contract::App` for the `KitParts` an app gives: its model, `make_values`, which makes the
model's reactive values in the root's scope, `stamp_values`, which writes the model into them after each action, each
event and each frame's advance, `root`, the root's set-up, `apply`, and `other_events`, which turns a host event no view
takes into an action.

**`stamp_values` writes only facts that already exist, and everything built is a derived value.** A fact is a field the
model keeps, or a number or a flag read off its fields; a kept value that is not `Copy`, such as an open menu, is
compared in place and cloned only when it differs (`Reactive::set_when_changed`). A value put together from others, such
as a look, is derived from them, so it runs only when one of them changed and some view reads it; where a source is not
reactive, a fact or a revision number is stamped for it, not the built value. The one other work in it is drawing the
notebook view when due, which writes only its drawing's number ("Running the app" below). `stamp_values` and `root` are
given the values by reference, since a model's values grow with its fields. An action is applied at once and the values
stamped after it, so the model changes only in `apply`, but for a model that a leaf shares and changes itself, as the
notebook view's leaf does (below).

The kit asks the host for a frame when the host's state changes, when an event changed a value that a view's measuring,
drawing, group numbers or shown-when value read, and after a frame while any leaf is not still or any animated value a
view keeps is moving (#345), or when a worker value took in an answer on the host's wake. A value nothing in the tree reads, such as a field of the model that only a
leaf that shares it uses, asks for no frame; the leaf asks for its own. The frame's time is a reactive value,
written before each frame, that a view's drawing reads through its context. `drain_requests` gives the kit's requests,
the leaves' and the scroll views'. A leaf that needs a service no event led it to ask for, such as a menu the platform
shows, asks through `ask_unprompted` as the requests are taken, and ends it in `unmount` when the kit drops the leaf.

**Running the app (#331).** The notebook's model is state that its views and the notebook view's leaf share, in an
`Rc<RefCell<..>>`, which the leaf holds through `LeafSharedState`, a value whose handle a set-up passes in its props
and which compares by the pointer. So:

- The values are stamped after every event and after the leaves move on before a frame, since the notebook view's leaf
  changes the shared state outside `apply`.
- `KitParts::keeps_last_frame` says from the model whether to hand the host the last frame again, as the notebook does
  while a far place is read (ADR 0013).
  A kept frame skips the focus ring's drawing, the check switch's pass and the leaves' wish for another frame.
- On a host that draws the selection, the view of the leaf whose text input document the kit lends the host, the focused
  leaf that holds one or else a leaf that holds its own, is followed in its parent's group by the slot of the platform's
  selection views, at the view's laid-out place less its group numbers' offset, whole: the clips around it cut it. Only
  that one leaf emits it, so any text holder can: the notebook view's leaf, or a focused text field.
- On a host whose paste control is the platform's, a view that the control lies over, by
  `View::platform_paste_control_over`, is followed in its own group by the control's slot, in the page and in an overlay
  alike. So is the platform version of a segmented control on a host that has one.
- An event `other_events` turns into an action is reported `Handled`, whatever applying it does
  (`docs/not-yet.md`).
- Stamping the values draws the notebook view once a frame has moved the shell on, which keeps the last frame's
  record and decides whether to keep the frame while a far place is read; that drawing changes neither the interface
  model nor the library is held by a test (`notebook-app`'s `tests/drawing.rs`), not by the drawing's type (ADR 0014).

**The leaves that follow the views (#532).** After each event and before each frame, the kit tells every leaf that
follows the views ("Leaves"), through `Leaf::follow_views`, which controls the views describe and where its focus is,
and takes where the leaf asks to move the focus. After an event that is not about the host, that nothing took and that
changed no value and left the focus, it tells them nothing (#560); it still takes and applies their focus requests, and
tells them when one moved the focus. So:

- `ViewsSeen::focus`, a `FocusSeen`, tells each such leaf the control the kit's focus is on and whether the kit draws
  its ring, every time and not only when a view moved it. `ViewsSeen::text_input_under_overlay` tells it whether the
  field of an open dialog holds the host's text input, or it stopped under an alert of the platform's (#1169), with the
  name of the overlay that stopped it (#1170). A leaf asks to move the focus through `Leaf::take_focus_request`. The kit
  takes the requests each time it tells the leaves, once before telling them and once after, and once more after an
  event's actions are applied, when it asks for a frame. There are two kinds of request. `FocusRequest::MoveTo {
  control, cause }` moves the focus to a control a view describes, and `FocusRequest::BackToStart { cause }` moves it to
  the view marked focused at start, or else the main control. Of several requests in one take the last usable one wins.
  The `FocusCause` says whether the ring shows (`FocusSeen::ring_shows`): a `Key` shows it, a `Pointer` hides it and the
  `App` leaves it as it was. The kit moves the focus, follows the host's text input to it as a move by a view does, and
  tells the leaves the new focus in the same event.
- As built (#533): the kit keeps a `MoveTo` whose control no view describes yet, so that a request for a field that an
  action of the same event shows, such as search's field when search opens, moves the focus once the actions are applied
  and the tree laid out, within that event. When a request starts to wait the kit asks for a frame, and it tries the
  request again each time it tells the leaves that follow the views where the focus is. A newer
  request replaces a waiting one, and the wait ends with the first frame drawn after the one the request was taken in,
  if that frame still shows no view that describes the control. A request made while an event's actions are applied, in
  an event that does not lay the tree out again, is first tried by the next frame, so its wait ends with the frame after
  that one. A frame handed out again while `keeps_last_frame` holds is not drawn and does not end a wait. A request for
  a control that is described and disabled is dropped, as `KeyboardFocus::keep_among` would drop it, and a `BackToStart`
  whose view focused at start is not usable moves the focus to the main control, as Escape does (#534).
- As built (#334, #526): the kit takes the leaves' focus requests again after it applies the actions an event sent, so
  that an action that moves the focus, such as a press on a note row, stops a view's text input in the same requests
  as the notebook view's leaf starts its own. A dialog the notebook opens over one of its controls holds the host's
  text input while it has a field, so the notebook leaves its own text input started for the field, as it does for the
  search field, and stops it for a dialog without one. Since the kit's requests go to the host before the
  leaves', a leaf that starts the host's text input itself leaves the text input started for a view's text field the
  focus moves onto, sending no stop of its own after the field's start.

## Text input

Text input belongs to the focused leaf that holds a text input document, and the kit answers the host's text input from
it (ADR 0007), so the app checks nothing. A dialog's field gets the platform's text input as the notebook view does: the
topmost open overlay's leaf that holds a text input document holds the host's text input while it shows, before the
focused leaf, when that overlay is one leaf, as a dialog is. The field of an open overlay of views holds it only while
it has the keyboard's focus, by Tab or by a press, and no overlay of one leaf, such as a menu, lies over it, before a
focused leaf of the tree (#796, #760). A menu opened over it stops the text input, and the field has it again once the
menu closes, while a focused field of the tree keeps it under a menu. The text input stops while the focus is on a
button of the overlay, and once the overlay closes it is back where it was before the focus went in: started again on
the field that held it, or stopped when nothing did (#759). A leaf that starts and stops the host's text input itself,
as the notebook view does, says it holds its own text input (`holds_own_text_input`), and the kit lends its document
while no overlay's or focused leaf holds one, moved from its own coordinates as a focused leaf's is.

After each event, and after a press moved the focus before the leaf takes the press, the kit starts the host's text
input with the focused leaf's content type when that leaf holds a document, and asks the host to raise its keyboard
(#334), stops it when the focus leaves such a leaf, and stops and starts it again when the focus moves from one to
another. Before it stops the text input for a leaf, it ends that leaf's composition, keeping its text, since the
platform throws its own away, also for a field of an overlay of views that a menu or a dialog opened over (#760).
`text_input` lends the focused leaf's document, inside one that moves its rectangles from the leaf's own coordinates
into the app area and a point the host gives back; while no such leaf has the focus and none holds its own text input it
gives none. The document around it notes whether the host wrote to the document, through a replacement, composition, the
end of one or the selection, and when the host next takes the app's requests, sends the next event or moves the focus,
whichever comes first, the kit gives that leaf `text_input_written` with a context, applies the actions it sent, and
asks for a frame and lays the tree out again if a value changed, so that the views shown while a value is true follow
before anything describes them (#334). A leaf that changes itself, such as on a key, tells the host through a
`TextInputRequest::Changed` of its own.

## Describing

Each view adds its own `ControlDescription`s, and the kit gathers them in tree order for `DescribesControls`. Roles,
labels and `ControlId` are as "Roles and labels" gives them.

As built (#328): `.describe(role, label)` describes a view as `role`, labelled by a property's text read when the kit
describes it, with the id of the view's name and part 0, so a described view needs a name of its own. Its rectangle is
the view's in the app area, its parent the nearest described view around it, and it is focused while it has the
keyboard's focus. A leaf adds its descriptions through its trait, in its own coordinates; the kit moves them into the
app area, makes each that is a part of nothing a part of the nearest described view, and marks the focused one. A view
marked `.described_focused_with_window()`, such as a text area whose caret shows only while the window has the
keyboard's focus, has the focused control, when it describes it itself or through its leaf, marked `Focused` by the kit
only while the window has it too (a `Focused` the view or its leaf sets itself stays, and the views inside it keep their
own rule), which the kit follows from the host's
`WindowFocus` events and lacks until the first (#537); the focus, its keys and its ring are as for any view.

As built (#334): `.describe_in(group)` makes a view's descriptions a part of `group`, a control described elsewhere,
in place of the nearest described view around it.
`.described_before_siblings()` gathers a view's descriptions, and so its stops of the focus, before its siblings',
while it still draws over the siblings before it in the tree: the notes sidebar's note list filter button draws over
the note list's rows on a phone's strip, and comes before the list in the focus order.

As built (#564): `.described_where_shown()` describes a described view at the part of its rectangle that the views
around it leave showing, the app area cut by each clipping view and scroll view around it, and not at all while that
part has no width or height. Its drawn rectangle is cut by that area as laid out. An offset, a scroll's among them,
moves a view's drawn rectangle with its laid-out one, so the cut holds in a scroll view's content too, as for the note
list's heading (#1099): the two rectangles differ only by rounding, at most half a device pixel for the view and for
each layer around it. A group that is scaled or turned is described and cut as if it were neither. The strip's sidebar
panes are each a view described so, a group with the id and label the shell gave them before, so a pane panned partly
out of sight is described where it shows. On the strip the views inside a sidebar's pane are now parts of its group,
such as the info sidebar's Note Actions menu, calendar and dialog, which beside the notebook view are parts of nothing;
and the info sidebar's group is described at its pane's place in tree order, after the notebook view's pane.

As built (#565): `.describe_place_in_set_from(source, place_in_set)` describes a view's place in a set of controls, the
`PlaceInSet` a plain function gives of a property's value, for a set that is not the view's list, such as the info
sidebar's note headers, each numbered by its note's place in the notebook.

As built (#530): `.on_keys(keys, action)` sends `action` for each key the plain
function `keys` names, before a press by Return or Space, as a menu button's `opens_menu` does. Each of the shell's
controls takes its own keys this way: the note list filter button and the notes sidebar controls in the notes sidebar's
views, the notes sidebar button (#562) and the new note control (#528) on their own views, and each Note Actions button
in the view that describes it, and each sends the control the key used as an action of the app. `on_keys` exists beside `on_key`,
which takes a plain function, so that a component whose actions its user names, such as the notes sidebar, can send one
of them for a key without a closure. Return or Space on the notes sidebar's New Note does what a press on it does,
ending a composition and making the note list reveal the new note's row.

## Roles and labels

Every control says what it is and what it is called, as data. Scripts find a control by them now, and a host can
publish the same data to a screen reader later.

```rust
/// One control, or one part of one, as a person would name it.
pub struct ControlDescription {
    pub id: ControlId,
    pub parent: Option<ControlId>,
    pub role: Role,
    pub label: String,                    // never empty
    pub value: Option<String>,            // a text field's text, a list row's second line, a menu item's second line
    pub rect: Rect,                       // where it was last placed, in the app area, clipped to what shows
    pub states: ControlStates,
    pub place_in_set: Option<PlaceInSet>, // a list row: its number from 1 and how many rows the list has
    pub problem: Option<String>,          // a text field: what is wrong with what is typed
}

/// Stays the same while the control lives. `control` is chosen by the control's user, as a scroller's name is; `part`
/// is 0 for the control itself and a key its user gives for a part, such as a list row's.
pub struct ControlId { pub control: &'static str, pub part: u64 }

pub struct PlaceInSet { pub number: usize, pub count: usize }

/// The controls that show: every parent before its parts, and controls beside each other in reading order.
pub struct ControlDescriptions(Vec<ControlDescription>);
```

`ControlStates` is a set, as `Modifiers` is, of the `ControlState`s `Disabled`, `On`, `Marked`, `Focused`,
`Expanded`, `Destructive` and `Modal`.

| Role | Word in a script | What carries it | States it uses |
|---|---|---|---|
| `Button` | `button` | A button that does one thing | `Disabled`, `On` for one shown on, `Focused`, `Destructive` |
| `MenuButton` | `menu button` | A button that opens a menu | `Disabled`, `On` for one shown on, `Expanded` while its menu is open, `Focused` |
| `Segment` | `segment` | One segment of a segmented control | `Disabled`, `On` for the chosen one |
| `Group` | `group` | Controls that belong together: a row, a segmented control, a sidebar | |
| `List` | `list` | A list | `Focused` |
| `ListRow` | `list row` | One row of a list | `Marked`, `Focused` for the row the keys are on |
| `Menu` | `menu` | An open menu or submenu | |
| `MenuItem` | `menu item` | One item of a menu | `Disabled`, `On` for a check mark, `Expanded` while its submenu is open, `Focused` for the highlighted one, `Destructive` |
| `TextField` | `text field` | A text field | `Disabled`, `Focused` |
| `Dialog` | `dialog` | A dialog | `Modal` |
| `Calendar` | `calendar` | A calendar's month | `Focused` |
| `Day` | `day` | One day of a calendar, labelled in full, as "22 November 2026" | `Marked` for the chosen day, `On` for today, `Focused` |
| `Heading` | `heading` | The title of what lies below it, such as "Appearance" over the settings in the iPhone's sheet or the notebook's name over the iPhone's note list | |
| `Text` | `text` | Words a person reads and cannot press: a count line, a dialog's message, a field's problem line | |
| `TextArea` | `text area` | Text of many lines that a person edits: the notebook view | `Focused` |

- **A label is what a person would call the control**, in the words on screen where it shows words: "Cancel",
  "Rename Notebook…", a list row's first line. A control that shows a picture is labelled by what it does: "New
  Note", "Delete Note", "Clear". Two controls beside each other in one parent never share a role and a label,
  except list rows and menu items, whose text is the person's.
- **A label is required.** `describe` and every view of the kit that describes itself take one, and a
  `ControlDescriptions` refuses a description with an empty label, keeping only its id among `unlabelled()`: the script runner reads the
  descriptions after every step and fails the step when one was refused, so a control without a label fails the
  first script that shows it (#142's check). A worded button's word is its label; a lettered, pictured or segment
  button takes its label beside what it shows.
- **What is only drawn is not described**: a divider, a hairline, a scrim, a shadow, a check mark, a caret.
- **A part that is not built is still counted.** A list builds only the rows on screen, and each row's
  `place_in_set` says which it is of how many, so a reader of the descriptions knows the list's length.
- **The descriptions are worked out on demand**, from the view tree as it was last laid out, and cost nothing in a
  frame that nobody asks about: `interface_kit::DescribesControls::control_descriptions(&self) ->
  ControlDescriptions`, a trait of the kit's that `KitApp` implements. It is not part of the host contract.
- **The roles of what the notebook shows** (#142): each toolbar control is a `Button`, or a `Segment` for a heading,
  inside a `Group` labelled "Toolbar"; the more control is a `MenuButton` labelled "More", and its open menu a `Menu`
  labelled "More" holding a `MenuItem` labelled with the host's name for its edit menu; the new note control is a
  `Button` labelled "New Note"; the notebook view is a `TextArea` labelled "Notebook" at its own place, the app area at
  the root and the middle pane's place on the strip (#568), `Focused` while the window has the focus and the keyboard's
  focus is on it (#129). A toolbar control is labelled by what it does, as "Bold" or "Large Heading", and the list
  control is "List" whichever kind a press gives next.

### What publishing them would need

Nothing here is published to a screen reader yet, and nothing is added to the host contract. Publishing
needs four things of the contract, which the data above is shaped for:

1. **The descriptions cross the contract.** `App` gains a call that gives the descriptions, and a request that tells
   the host they changed, so a host reads them only then. The ids are stable, each description names its parent,
   and the rectangles are in the app area, which is what every platform's tree of elements asks for.
2. **A screen reader's commands come back as events**: press this control, give it the keyboard's focus, show its
   menu, bring it into view, each naming a `ControlId`. The app carries each out as it carries out a press or a key
   on that control, so no control gains a second way to be used.
3. **Text is read through the text input document.** A screen reader reads and moves through a text field and the
   notebook view by ranges, lines and rectangles, which `TextInputDocument` already answers (ADR 0007).
4. **Something to say aloud** that no control shows as it changes, such as a count of results: one request carrying
   the words.

| Host | What it would build |
|---|---|
| macOS | An `NSAccessibilityElement` for each description, under the content view, with `accessibilityHitTest:` answered from the rectangles, the roles mapped to AppKit's, and a notification posted when the descriptions or the focus change. The content view already implements `NSTextInputClient`; AppKit's text protocols for accessibility read the same document. |
| iOS | A `UIAccessibilityElement` for each description in the drawing view's `accessibilityElements`, with `accessibilityFrame`, traits from the role and the state, `accessibilityActivate` sent back as a press, and `UIAccessibility.post` when the layout changes. The text input view already implements `UITextInput`. |
| Linux | A tree on the accessibility bus (AT-SPI). This needs a library the workspace does not have, to be chosen and written into `docs/architecture.md` then. |
| The test host | Nothing: it hands the descriptions to a test as they are. |

Which library carries the tree on Linux, and whether one schema such as AccessKit's should stand between the
descriptions and every platform, is not weighed here; it belongs to the phase that publishes them
(`docs/roadmap.md`, "After Phase 4").

## The keyboard's focus

One control has the keyboard's focus at a time. It is where typed text and the keys that are not shortcuts go. The
kit's app holds it, a `KeyboardFocus`; how it starts, follows the views, is moved by a leaf and gives the host its text
input is in "Events and the focus", "The kit's app" and "Text input". `notebook-app` keeps no focus of its own. The
interface model holds the one fact about it that a rule of the interface reads, whether the notebook view has the
keyboard's focus, beside whether the window has it, and the app applies an action when that changes
(`docs/design/sidebars.md`). While it does not, the notebook view draws no caret, as in an unfocused window.

**Focus stops.** The controls a key can move the focus to, in the order of the descriptions:

- a `Button`, a `MenuButton` and a `TextField` that are not disabled;
- a `List`, a `Calendar`, and a `Group` whose parts are buttons or segments, each as one stop: the arrow keys move
  inside it;
- the `TextArea`.

A list row, a menu item, a day and a text field's clear button are not stops of their own: the pointer alone reaches the
clear button, as on the platforms. A button or a field inside a list's row is a stop while the list has the row mounted,
which it has while any of the row shows: the arrow keys, which move the list from row to row, bring in the others.

A control described with no width or no height is no stop, nor a part the arrow keys move to inside its group (#565),
unless a scroll view cut it away and would show some of it at one of the offsets it can take (#813): the descriptions
keep, beside each control's rectangle, where it can show over all of those offsets. So every control in a scroll view's
content is a stop wherever the content is scrolled to, also in a scroll view that another clipping view cuts off in part,
while one that another clipping view cuts away at every offset, or that lies beside the region across the scroll view's
axis, is none. A view marked `described_where_shown` that a clipping view cuts away wholly is not
described at all, so it is no stop either.

**The focus scrolls to its control** (#813). When a key or the app moves the focus to a control, each scroll view around
it, a list and a bar too, scrolls by the least that shows the whole control, or its start where it is longer than the
scroll view, by whole pixels and at once, as a `Jump` of the host's scroller where the host owns it. For the first stop
of its content a scroll view goes back to its start where that shows the control whole, so the room and the words above
it show too. Of two scroll views, one inside the other, each scrolls as far as it needs. One that another clipping view
or the app area's edge cuts off in part shows the control in the part left in sight, which the layout works out as if
every scroll view around it could scroll without end, so what is a stop and where it scrolls to depend on no offset, and
as if every view around it that an animated value or a glide moves, such as a sheet on its way up or held down by a
finger, lay where it comes to rest (#820), its value's goal, so the sheet scrolls to nothing that shows once it is in
its place. A side panel moves by a spring of its own and counts where it lies now: the app area cuts it sideways alone,
so only a scroll view inside it that scrolls sideways could scroll by too much, and no sidebar holds one. One that lies
wholly out of the app area on that way scrolls in the first frame that shows some of it. One cut off wholly at rest
stays as it is, and a list keeps the control clear of its rooms, as it does a row it reveals. A control already wholly
in view there scrolls nothing.

Neither does any event of the pointer or of a scroll, the host's scroller's included, whatever it focuses, such as the
opener of an overlay a press shut or the control an overlay a press opened starts on. The event in which the app asked
for the move decides, so a leaf's focus request made in a press scrolls nothing when it is carried out in a later event
or frame, and one made in a key's event scrolls though the pointer moved since. The kit scrolls once the views are laid
out (`view_tree/node/scrolling_to_focus.rs`), and lays them out again where one scrolled, all within the event that moved
the focus, or within the frame when the focus moves in the frame's own layout. Only a scroll view that a finger drags, on
the screen or on a trackpad, holds that scroll back, so that it stays where the finger has it (#972): it goes on in the
first frame after the finger lets go.

An on-screen keyboard that comes up or moves while a text field has the focus scrolls to the field in the same way,
since a scroll view that makes room for the keyboard, as a sheet's body does, may no longer show it (#710). One that goes
away scrolls nothing, and neither does one that comes while no field has the focus. In a platform sheet every change of
the sheet's size or of what covers it scrolls to its focused field (#1059, `docs/design/platform-sheet.md`), once no
finger drags the sheet's scroll view.

**Which keys move it.**

| Key | Where | What it does |
|---|---|---|
| Tab, Shift+Tab | The focus is on any control but the `TextArea` | The next or the previous stop, going round from the last to the first. A focused control that nothing describes, such as the view tree's root, the focus's main control, is not the `TextArea`, so Tab moves from it; with no stop at all Tab is not taken, and goes on to the app (#328). |
| Ctrl+Tab, Ctrl+Shift+Tab | Anywhere | The same, also out of the `TextArea`, where Tab indents. `NSTextView` and GTK's text view both leave a text view with these keys. |
| Escape | A leaf that holds the pointer asks for it, as a slider being dragged does | That leaf takes it, wherever the focus is |
| Escape | The topmost open overlay is one of views that names its closing action, and none of its views takes Escape | The overlay closes, and a focus on one of its views goes back to the open overlay it came from, or to what had the text input before it went in, and to its opener when there is neither (#782, #759) |
| Escape, not repeated | The focus is on a control that does not take Escape itself, and no such overlay is open | The focus returns to the control it started on while that may have it, and to the main control otherwise (#534), also from the main control |
| Left, Right | A `Group` | The control before or after, stopping at the ends; from the group itself, its first or its last (#132) |
| Return, Space | A `Button`, a `MenuButton`, a `Segment` | Presses it. Space is not pressed again by a key's repeat. |
| Down, Up | A `MenuButton` | Opens its menu with the first item highlighted |

A key the focused control and the focus do not take goes on to the app's actions that apply wherever the focus is, which
`NamedAction::applies_wherever_the_focus_is` names: new note, the sidebars and the text size. Undo and redo go there
too, unless a text field has the focus or a dialog is open (#693). No other key moves the notebook view's caret while
another control has the focus.

**The pointer and the focus.**

- A press on a text field gives it the focus, and a press on the notebook view's text gives it back to the notebook
  view. A press on any other control leaves the focus where it is, as on the Mac, so a person who presses a toolbar
  control or a list row keeps typing where they were.
- The focus is drawn, as a ring of `focus_ring_width` in `focus_ring` around the control or the part the keys are
  on, only from when a key moved or used it until the next press of the pointer. A text field shows
  its caret instead, whenever it has the focus.

**A menu does not take the focus.** While a menu is open it is offered every key first, and the focus stays where it
was, so closing the menu needs nothing to give the focus back. On a phone the on-screen keyboard therefore stays up
under a menu, as it does under iOS's own. Text that reaches the app through the text input document while a menu is
open closes the menu and is typed, as typing hides the toolbar.

**A dialog keeps a focus of its own** among its field and its buttons, and takes every key while it shows but one that
types text. The kit's focus stays where it was, so closing the dialog, also one opened from a menu item, needs nothing
to give it back.

## The frame

- Every view draws into a group with its offset, in its own coordinates. A view's drawing reads its size, the frame's
  time as a reactive value that only a moving view reads, whether it is held or focused, and the theme.
- **Layers.** Only a view that declares a layer, through one function of the kit that names its kind, gives its group
  a key and a content number, which makes it a layer group. The key is a hash of the view's path in the tree, each step
  a child's place or a row's key. The content number is the newest stamp among the values the drawings inside the
  layer read. In Phase 3.2 the layers are the root, the content of a scrolled list and of a scroll view, the notebook
  view's content, each of the panes, and whatever is inside a running animation; every group is drawn straight through.
- **Layers as built (#329).** `View::layer(LayerKind)` is the one function that declares a layer, of the kinds
  `Root`, `ScrolledContent`, `LeafContent` (the notebook view's), `Pane` and `Animation`, and the kit's app declares its root view a
  `Root` layer. The key is an FNV-1a hash of the view's places from the root, so it holds across frames and when a
  view is made again in the same place. The content number is the newest stamp among every view's size in the layer,
  the group numbers of each view inside it but the layer's own, and the values read by the drawing of each view that
  shows. Its covered rectangle is the union of the rectangles of the views in it that drew any item,
  in the layer's own coordinates. A layer inside a layer is its own: the outer layer's number and check stop at it.
- **Group numbers.** `View::group_numbers_from(property, fn)` gives a view's offset, scaling, turn and opacity
  (`GroupNumbers`) as a derived value of their own, read when the tree is laid out. The offset moves the view, its
  children and where it takes the pointer, so a move changes the group and not its layer's content number.
- **What shows.** A view draws only while its rectangle meets the app area, or, for a view of no width or height,
  while its corner lies in it; its children are still visited, since they may lie outside it.
- **Rounding in a layer.** Each view's place in the layer it is in is worked out from the laid-out locations down
  from that layer, never through the layer's own offset, and rounded to whole device pixels by
  `Point::rounded_to_device_pixels`; its group's offset is that place less its parent's. So moving a layer by any
  amount, at any scale, moves no view against the others, and the item check compares that rounded place itself.
  A layer's place in the layer around it is rounded the same way. Hit testing reads the unrounded laid-out
  rectangle, so a press and the drawn edge can be up to a device pixel apart.
- **The scale.** The device pixels' scale is a value of the kit's app, and every layer notes its stamp, since a view's
  rounded place depends on it: a change of scale raises every layer's content number.
- **Out of sight.** A view that does not show still adds its size and the stamp of what its drawing last read, so a
  view scrolling out of sight does not lower its layer's content number.
- **A view shown while a value is true** reads the value as a derived value, whose stamp its layer notes, so a view
  that goes raises its layer's content number.
- **Branches left out** (#668). The frame's walks of the tree, the two of the layout and the one that draws it, leave
  out a branch nothing changed: the view of a component or of a list's row, or any other view with views inside it but
  the root (#675), and every view inside it. Asking each view what it read is itself a walk, so each such view keeps a
  flat list of the reactive values and worker values its branch was last worked out from, through any derived values
  between (`reactive_values::GatheredReads`), and a branch inside it keeps its own. The list is gathered again in the
  frame that draws the branch after a value in it changed, and in every frame that draws it while a view in it is a
  scroll view or is out of sight, since one coming into sight reads values it had not. It is stamped from the branch's
  update walk, so that a value written while the branch is placed or drawn gathers it again. A branch is visited when a
  value in its list has a newer stamp than the walk's last visit; when its laid-out place or size changes; when its
  parent's place does, with the part of the app area that shows there, the host's state and whether a view around it is
  out of reach; when the scale or the leaf the selection views follow changes; and in the frame's later walks once an
  earlier one visited it. The walk that draws gives the last frame's group again, with the stamps and the covered
  rectangle it added to its layer. Dropping any scope that held values counts as a change of every list, since a value
  between may be gone. The frame's time is in a list only while the branch's last run read it, so a branch that has come
  to rest is left out. Three things move without a value in the list changing, so a branch that holds one is visited in
  every frame while it does: a list's row gliding into place, a scroll view whose host's scroller is not settled, and an
  overlay mounted from inside it, open or going. An event's walk for changed reads leaves a branch out the same way.
- **Plain views left out** (#675). A view that neither scrolls, lists, opens an overlay, shows views that come and go,
  has the focus at the start nor holds a leaf but the kit's words is plain, which holds from its mount on. The
  walks for scrolling, overlays, what leaves ask for and the followers of the views leave out a view that is plain with
  every view inside it plain; the walk that shows the focus leaves one out that describes nothing either.
- **Nested layers** are each their own: the outer layer's content number and covered rectangle leave out an inner
  layer's views and group numbers, but note its size and its shown-when value, since those move the views after it. That is right only for a renderer that keeps the inner layer as its own
  image, drawn over the outer one; one that keeps the outer layer whole must draw the inner layers in it again.
- **Slots.** A platform view slot names a view the host owns and the rectangle it takes (#341, #1162). It lies in the
  group of the view it lies over, so it is moved, clipped, scaled and faded as that view is. A view whose group holds a
  slot gets no layer group, even when it declares one: the kit adds what its layer would have added up to, its stamps
  and what it covers, to the layer around it, and the layers inside it stay. The root is the one layer group that may
  hold slots. The display list refuses a slot in a layer group below the top level, and in a group that is turned, in
  debug builds.
- The frame is one group, the root's, holding each view's group in tree order: its own drawing, then its children's.
- An offset at rest is rounded to whole device pixels. While a far place is read, the kit hands the host the last
  frame again (ADR 0013).

## The kit's views

A text leaf, buttons and rows, a scroll view (ADR 0015), a scrolled list of rows by key, a text field, a menu, a dialog,
a calendar, a form with its segmented control and menu row, panes panned between, side panels, an animation and a
platform view slot. Each is described here by the ticket that builds it.

- **The text** (#327): one line of a property's words in a `TextLook`, its paragraph style and its ink, measured by
  its layout.
- **The button** (#327): a row around a text of its label, padded and rounded by the theme's sizes, filled with the
  theme's row fill, and with the control hit kind; it sends its action
  with `on_press`.
- **The text field** (#333): `text_field(name, label, look, events)` holds one line of text a person edits
  ("The text field"), with its shapes, placeholder, clear button, keys, clipboard and
  one-line text, as a leaf described as `name` with part 0. It is as tall as the theme's text field, and as wide as
  its style says. It takes the focus on a press, and its text input document is the field's own, so typing, an input
  method's composition with its surrounding text and caret, and the platform's selection reach it while it has the
  focus. It makes its actions through `TextFieldEvents`, two plain functions: `edited`, given its text after every
  change of it, typed, composed, pasted, cut or cleared, and `finished`, given `FieldEnd` for Return or Escape. It
  asks the host for the clipboard through its context and takes the paste in its reply. It follows the host's
  appearance and pointer kind for its theme, and whether the host draws the caret and the selection. Its drawing reads
  a reactive count of its changes, its theme and whether it is focused, so typing draws again only the field. The
  field's text is its own. `text_field_following(name, label, look, events, text)` (#334) makes one whose text follows
  the reactive value `text`, which its user changes through `edited`, such as an app's search text: a change of the
  value that the field did not send, such as the search emptied by New Note, replaces the field's text before the next
  event or frame, and the host's text input is told with a `Changed` of everything while the field has it.
  `text_field_marked(name, label, look, events, problem)` (#756) makes one marked by its problem, and
  `text_field_following_marked(name, label, look, events, followed)` (#830) one that does both ("The marked text
  field"). Over its text it says the text hit kind, and the control hit kind elsewhere.
- **The scroll view** (#332): `scroll_view(options, content)`, written in `docs/design/scroll-view.md`, "The kit's
  scroll view". Its content declares a layer that a scroll moves by its group's offset alone.
- **The panes** (#336): `panes(place, panes)` lays panes side by side over the whole of its parent, each a `Pane { name,
  view }` as wide as its share of the width, holding a component of the app's in a layer of the kind `Pane`, and moves
  them all by the group offset of one animated value, the shift of `place`, a `PanesPlace` made with `panes_place(name,
  shares)` while the app sets up its values. The place also holds the panes' shares, their room, the pane they rest on
  and the finger on them, so that the view and the app, which starts the place in its room on a pane (`rest_in`), tells
  it a new room (`lay_out`), shows a pane (`show`), jumps to one (`jump_to`) and reads where each lies (`places`), move
  the same value (#605): set directly while the finger pans, let go on `Motion::Settle` at a share of the finger's speed
  and a little more for each pixel still to go, and settled on the pane nearest where a scroll's momentum would bring
  them to rest, at most one from where the pan began (#513). A pan and a settle draw nothing again
  (`docs/design/sidebars.md`, "The two views").
  - **The view takes the finger** (#566) once it is `.panned_by_finger(may_pan, on_pan_started, on_settled)`. The kit
    offers a touch going down on the panes to them after an open overlay and before the views under them, even where
    the pane under the finger takes no pointer (#567): a pan that starts over a pane whose views
    take no pointer, or over a leaf that takes the finger's press, such as the strip's notebook view (#578),
    still pans. Once the panes hold a touch, every later event of that finger goes to them first, before an overlay,
    and a second finger's touch neither pans nor takes the first's place. The panes are offered a
    touch before a view laid over them that holds no panes, where the app's `may_pan`, the toolbar's hit kind and a
    view's press that takes the touch are what refuse a pan.
  - A touch going down on it may become a pan where the property `may_pan`, a value the app writes, says so and the
    hit kind at the point is neither `Toolbar` nor `SelectionHandle`, unless the views give the touch to a view's
    press, which sends its action as the touch goes down and stays held until the finger lifts: the panes then let go
    of the touch (#567). A row of a list, or a view that sends its action on the release, is held, not pressed, as
    the touch goes down, so a pan may start from it. A touch while the panes settle holds them, and a touch a press
    takes holds them only until the panes let go of it. A pan starts once the finger has gone 12 from where it went
    down, further sideways than up or down, or later where a gesture that a view declares holds it back
    (`docs/design/gestures.md`, "What is built"). A finger that leans into a list row's swipe before the pan starts is the
    row's: the panes let go of its touch. A row on a pane the panes are leaving never swipes, so there the finger may
    pan (#1201). A finger is the row's too when it is held still on a row, or on a button that opens a menu, until
    the menu opens: the panes let go of its touch as the menu's action is sent, and its later moves pan nothing
    (#564, #1086). Where the platform lifts a held row it takes the touch, which comes to the panes as a cancel.
    Panes that were settling when the touch went down settle on under the menu, as after a lift without a pan. Once
    the host says the platform drags the selection (`PlatformSelectionDragStarted`), the panes let go of the finger,
    whichever way it has moved: panes it had panned go back to the pane they showed, sending `on_settled` of it, and
    its later moves pan nothing (#947).
  - From a pan's start the view takes the finger's events, and the kit cancels the finger for everything under it: a
    pointer a view holds or follows, a row held or swiped, and the finger of every scroll view in
    the tree, under the panes or not. Since the panes move under every finger on them, a leaf holding
    another finger's touch is cancelled too. The root's `on_any_pointer`
    hears the pan's moves and its lift but not the `Cancel` the kit makes. A second finger going down while the first
    pans reaches the views under the panes as any touch does.
  - When the app shows or jumps to a pane, or lays the panes out at a new width, during a pan, the touch is dropped:
    the finger's later events go where any finger's do and no `on_settled` is sent. The view sends `on_pan_started` of
    the event that started the pan and its time, so the app stops what it runs for the touch, the kit having cancelled
    the touch itself, and on the finger's lift `on_settled` of the pane the panes settle on and the lift's time. It
    knows nothing of sidebars.
- **The side panels** (#336): `side_panels(place, left, middle, right, on_edge)` lays out a left and a right panel and a
  middle part each at its size and moves each to where `place` says it lies by its group's offset, in a layer of the
  kind `Pane`. Since #606 `place` is a `SidePanelsPlace`, a handle made in a set-up with `side_panels_place(sizes)`,
  which holds each panel's width, progress and spring, the swipe, an edge's drag and what is asked of the host's
  window; the app starts it, tells it the room, the time, which panels are open and the swipe, and reads the places
  through it. The app also tells it how wide the middle part is at most when the settings change it, with
  `set_middle_widest` (#201). The view lays each panel's inner edge over the parts, drags the panel's width itself, and sends `on_edge`
  of each pointer event an edge was given, once it has done its part, so the app saves the width and shapes the
  pointer. It knows nothing of what the panels hold.
- **The list** (#332): `list(name, rows, ListRows { key_of, props, set_up, on_press, on_menu }, ListLook { scroller,
  room_above, room_below })` is a scroll view, up and down with the platform's bar, whose wheel line is one row and
  its gap, holding rows of one height by key, from a property of a `Vec` of the rows' data.
  - **Only the rows in view are set up.** Row `n` lies `n` row pitches (the theme's row height and gap) below the
    room kept above; the rows any part of which lies in the list's rectangle are set up and laid out, each at the
    list's width less its side insets and at the row height, and a row that leaves is dropped. New rows are mounted
    before the rows that left are dropped. The content's length is worked out from the count, so 24,000 rows set up,
    lay out and draw on a scroll step what 240 do; finding a row's place by its key still reads every row
    (`docs/not-yet.md`).
  - **A row** is set up by the plain `fn` `set_up`, given its key, a `Reactive` of its data that the list writes when
    the data changes, and `props`, in a scope named `"{list} row {key}"` that is dropped with the row, so a handle of
    the row's kept past it panics naming the list and the key. Its view is named the same, so `expect drawn again`
    names the rows it draws again. A row's key is the part of its control id, and of every view's in the row, even
    one shown later, and a step of its layer's key. It is never 0, the list's own part, and no two rows share one;
    a list whose rows in view break either panics naming the list and the key.
  - **The marked row** comes from the app, through `.marked_row(property)`: it is described as marked and is where
    the keys start. How it looks is the row's set-up, which reads the marked key through its props.
  - **Revealing a row**, through `.revealed_row(property)` of a `RowReveal { key, asked, pace }`: each change of
    the value scrolls the row whole into view, as little as it must, over the theme's reveal ease, or in the next frame
    when `pace` is `RevealPace::AtOnce`, once the row is among the rows and the list has been laid out; asking again for the same row counts up `asked`. A scroll by the person
    ends a reveal where it is. A list set up again, as under `shown_when`, takes the value it is given as newly asked
    for, so it opens eased to that row, unless it opens where it was left, below.
  - **Its rooms**, through `.rooms_from(property)`, may change while it shows. A list at rest at its end, and not at its
    start too, moves to its new end as the room below them grows, so its last rows go up by that room (#1090). Anywhere
    else, and under a finger, it stays where it is.
  - **A heading**, through `.headed_by(view)` (#1099): a view that scrolls with the rows and is described before them,
    such as the notebook's name over the note list. It is placed by its own style in the content that scrolls and takes no
    room of its own, so it goes in the room the list keeps above its first row.
  - **A drag of its content**, through `.on_drag_begun(action)` (#957): the person beginning to drag the rows, with a
    finger or on a trackpad, sends `action` once, whether the host's scroller or the kit's own scrolling follows the drag.
    Momentum, a wheel that clicks and the app's own moves send nothing.
  - **Opening where it was left**, through `.opens_where_left()` on a list whose offset is kept in a value of the app's
    with `.offset_kept_in(value)`: a list set up again starts at the offset in that value, in its first frame. When
    that leaves its marked row not wholly in view, it starts with the row in the middle between its rooms instead. A
    reveal of the marked row asked before then is taken as done, so nothing eases. The note list opens this way on
    every host; the notes a search finds start at an offset of their own, and ending the search gives the earlier one
    back.
  - **A host's rounding.** UIKit rounds a scroll view's offset to a device pixel and reports it as a settled move. The
    first report after the app's own move of the scroller, when it is settled and less than a point from where the app
    put it, is no scroll by the person, and a reveal goes on past it. Any later one is.
  - **A press** on a row sends `on_press(key)` unless a view inside the row takes it, such as one of its actions; a
    secondary press sends `on_menu(key, point)`. A press of the primary button or a finger on a row is held until it is
    let go, and goes to the view it went down on, the row or an action in it, only when it is let go over that view
    (#334). A finger held still on a row, within 10 of where it went down, for 500 ms sends `on_menu(key, point)` where
    it went down, and lifting it then presses nothing. On a host whose `held_rows` is `LiftedByPlatform` the platform
    times a finger's hold instead: the list tells the row a finger rests on when asked (`App::held_row`), sends
    `on_menu` as the host says the row is lifted, and leaves the row out of what it draws until the host says it is back
    (#1092). A view that lies over the list and takes the pointer, such as a
    floating control, keeps every press on it from the row under it (#956).
  - **A swipe** (#334), through `.row_swipe(RowSwipe { label, picture, action }, swipes)`, while the property `swipes`
    is true: a finger down on a row, not on an action in it, that moves 12 to the right, further sideways than up or
    down, moves the row by its place in the list, so the list draws again and the row does not. Once the row has moved
    36 the swipe's picture shows in the middle of the room it uncovers, in the secondary ink, described as text labelled
    `label`, the control `list swipe` with the row's key as its part; past 92 it turns destructive, a host that plays
    haptics is asked for `Armed`, and `Disarmed` when it comes back, and the row follows only 0.35 of the finger's
    further distance. Lifted past 92 it sends `action(key)`; either way the row springs back on the theme's row return
    spring. A row moved by a swipe is placed at a whole device pixel, as every view is.
  - **Keys**, while the list has the focus: the keys move a row of the list's own, starting at the marked row or the
    first row in view, scrolled whole into view at once and ringed; Down and Up, Home and End, and Page Down and
    Page Up by the rows that fit whole, less one. Return or Space sends `on_press` for it.
  - **Described** as the role its `describe` gives, with its rows as the parts their set-up describes, each with its
    place among all the rows. `describe_value` and `describe_state` add a description's value and states, such as a
    row's second line or a destructive action, and `focused_at_start` gives the list the keyboard's focus when the
    app starts.
  - **Layout after an event.** The kit lays the tree out again after an event that changed a value, so the rows in
    view and the descriptions follow a key's move before the next frame.
- **Views by key** (#335): `views_by_key(name, items, ListRows { key_of, props, set_up, .. })` holds a view for each
  item of a property's `Vec`, in its order, by key, each set up as a list's row is: by the plain `fn` `set_up`, given
  its key, a `Reactive` of its item that the view writes, and `props`, in a scope named `"{name} row {key}"` that is
  dropped when its key leaves the items. Unlike a list's rows, every item's view is set up, and each is laid out by
  its own style among the others, as a view the app's model places is, so an item's view places itself from its
  item, as the info sidebar's headers do from where their notes lie. A view drawing what its item holds apart from its
  place draws nothing again when the item only moves. The keys are a derived value of the items, read so that a change
  of the items lays the views out again on an event, not only for a frame. A press sends `on_press(key)` unless a view
  inside takes it; `on_menu` is a list's alone.
- **The bar** (#601): `bar(theme, top_left, opacity, items)` lays `items`, views from `bar_button(name, theme, content,
  on, enabled)` and `bar_divider(theme)`, side by side from the leading end on a rounded bar of glass, its top left
  corner at the point a property gives. It is as wide as its items with the theme's room at each end and between them,
  and as tall as a control with the theme's room above and below; it draws its glass, cuts its items to its capsule
  through `clips_to_capsule`, and takes a mouse's press between its items, so nothing under it does. A button view is as
  large as the content it shows, draws its fill while it is held or on, never for the mouse over it, and its
  label or picture over it; it is described by its content's role and label, and as on while its property is true.
  A button sends its action with `on_release(action)`: the kit holds it while a primary press on it stays over it,
  sends the action when that press is let go over the view's place then, while the view is still there, and nothing
  when it is let go elsewhere or cancelled; a second press lets go of the first, and the pointer that holds such a
  press hovers no view while it does. A button takes the keyboard's focus as any described view does, so
  it needs a name of its own, and shows the kit's focus ring around it as any view does (#602). A plus on a button lies
  on the device pixels, by the drawing context's `device_scale`, and is drawn again when that changes.
  `scrolled_bar(theme, top_left, opacity, BarScroll { scroller, width, offset_kept_in }, items)` is the same bar as wide
  as a property says (#616), which scrolls its items sideways through a `scroll_view` cut to its capsule when they are
  wider: in the host's scroller of that name, with no scroll bar, or by a wheel, a trackpad and a finger's drag over it,
  and writes how far into `offset_kept_in` if given one. A press held on a button that a scroll view takes over for a
  finger's drag is let go and sends nothing. A mouse's press is over its button where the button shows, so it follows
  the button as the bar scrolls and ends at the bar's edge. A button scrolled partly out is described cut to the bar,
  and one wholly out at the bar's nearer end with no width. `bar_segmented_control(theme, chosen, showing, segments)`
  (#617) is an item too: `segments`, each a name, a `BarButtonContent::segment` and the action it sends, side by side
  with no gap on one track, after the theme's `segment_lead`. The segment a property gives by its index is described as
  on and drawn on a raised fill, a view of its own under the segments that slides when the choice changes, on an
  animated value by `Motion::EasedFromRest` over the theme's `segment_slide_millis`: only that view draws again, and
  frames are asked for only while it moves. With no segment chosen before, or the control shown afresh, the fill is in
  place at once, as it is when `showing` changes, a number the app changes each time it shows again a bar that stayed
  mounted at no opacity (#602), also when the choice changes in the same event. It draws itself at its place, and is no
  moved group, since a group's place is rounded to whole device pixels and the fill slides through the places between.
  - **What a button shows** (#652) is a `BarButtonContent`, which is no control: the letters, word, picture, plus,
    segment's text or empty room it shows, with its label and its role, a menu button's and a menu item's included.
  - **Items that come and go** (#652): `items` is a `Vec` of views, or `bar_items_by_key(name, items, ListRows)`, one
    view for each item of a property's `Vec`, by key, set up as "Views by key" sets them up. An item that goes leaves
    no gap, and one that stays keeps its view, so a press held on it, or a segmented control's raised fill mid slide,
    goes on, and a scrolled bar stays scrolled as far as it was, within its new ends. A press on a button that goes
    sends nothing, even if a button of its key is back when the press is let go. A bar with no items is its glass
    alone, as wide as its room at each end. An item's view is named
    after `name` and its key, whatever its set-up names it, so a button that a script names by a name of its own sits in
    a view around it. The key 0, or two items of one key, panics.
  - **The theme and a button's content** (#652) are properties: a change draws again, and lays out again at the new
    sizes, in place. A theme of other sizes puts a raised fill in place at once; one of other colours alone leaves
    its slide going. A content's letters are laid out in one theme's type, so an app whose type sizes change gives its
    buttons new contents.
  - **A bar's size** (#652): `bar_size(theme, items)` gives the width and height of a `bar` of `BarItemSized` items, a
    button's content, a divider or a segmented control of so many segments, for placing the bar before its views are
    laid out.
  - **A disabled button** (#615), one whose `enabled` property is false, is a view with `enabled_from`, which any view
    may have: while it is false the view takes no press from the pointer or a key and is described as disabled, so Tab
    passes it. A press on it is taken, so nothing under it is pressed, and sends nothing. The button draws its label or
    picture faded. Disabling a button while a press holds it lets go of it: the press stays the views'
    until its pointer lifts, and sends nothing even if the button is enabled again.
  - **A finger's press** (#615) anywhere on a bar, its padding and gaps included, goes to the button nearest along the
    bar, splitting the room between two buttons halfway, any divider there included. While the finger moves the button
    shows held as long as the finger is on the bar and no other button is nearer. A finger nearest a disabled button
    presses nothing.
  - **The fade** (#615) lays the bar, drawn whole, over what is behind it at the `opacity` property's 255ths, through
    the group numbers of the bar's place view, so a fade draws no view again. It changes only what is drawn: a bar faded
    to 0 still takes presses and is described.
  - **All of the toolbar** (#653): `hit_kind_throughout(kind)`, on a bar or any view, has every point where it or a
    view inside it gives a hit kind answer `kind`, so a bar that is the toolbar answers `HitKind::Toolbar` over its
    buttons and between them, and a finger's pan that starts on it scrolls no notebook.
  - **One group** (#653): a bar is the app's view to name and describe, so `named("toolbar").describe(Role::Group,
    "Toolbar")` describes it as a group that holds its buttons and segments, which Tab stops at once and whose
    buttons the left and right arrows move among.
  - **A secondary press passed on** (#603): `passes_secondary_presses()`, on a bar or any view, has a secondary press on
    it go to what lies under it, so a right click on the new note control opens the context menu as one on the notebook view
    does. The toolbar's bar keeps its own.
  - **Hidden while mounted** (#653): `out_of_reach_while(property)`, on a bar or any view, puts it and the views inside
    it out of the person's reach while the property is true. They take no press, scroll or key and show no view for the
    mouse over their row, so what lies under them does, and are described not at all; the focus ring is not drawn on
    one, a held press lets go and sends nothing, and a scroll view among them stops where it is, its scroller removed
    and no wake asked for. A drag, an overlay or a text input one of them began before goes on (`docs/not-yet.md`). They
    are laid out and drawn as ever, as a bar fading out is. A bar that fades or grows in is in reach as soon as the
    property is false, and takes presses at its whole size, since its group's scaling moves only what is drawn.
  - **Back to its leading end** (#653): `BarScroll`'s `leading_end_jump_count` is a number the app changes each time
    it asks the bar to jump back, as `showing` is for a segmented control. The bar stops any scroll, and is at its
    leading end in the next frame.
  - **Drawn with no events** (#655): `StillViews` mounts views apart from the app's, in a scope of their own, and draws
    them into a display list, for the renderer's warm-up. It shows a view it is given the name of held, and
    scrolls a bar by the name of its scroller, with no pointer and no scroll event. Its views declare no layers, send
    nothing and ask the host for nothing, and dropping it drops every value they made.
  - **The platform's paste control over a button** (#653): `platform_paste_control_over(look)`, on a button or any view,
    lays the platform's paste control over it, in the colours of a property's `PasteControlLook`, or none for `None`.
    The control's slot follows the view in its group, so it scrolls, is clipped, fades and scales with it, and there is
    none while none of the view shows. While the bar is out of reach, or the overlay it lies in is going, the control
    takes no press. A view of the app's own over the control that takes a finger keeps it, a handle of a drag among them
    (`Node::leaves_finger_to_platform_view_at`).
- **The menu** (#339): `menu(shown, MenuEvents { chosen, closed })` shows a menu from a property of a
  `MenuShown`: its content, where it opens from and what opened it. It is meant as an overlay: it opens once,
  when it is mounted, at the time of the event that mounted it, inside the app area, takes every pointer while it is
  open, since a press outside it closes it, and its keys, and takes no focus. It sends `chosen(key)` with an item
  chosen and `closed()` when it closes, after which its opener's value turns false and it fades. `on_secondary_press`
  gives any view the action of a secondary press at a point, as a list's `on_menu` gives a row.
- **The dialog** (#339): `dialog(content, DialogEvents { answered })` shows a dialog from a property of a
  `DialogContent`, centred over a scrim in the room the host leaves uncovered, and `dialog_checking(content, checked,
  problem, events)` asks `problem` what is wrong with its field's text against a property it reads, so a name already
  taken is refused as it is typed. It takes every press, and every key but one that types text, which it leaves for
  the host's text input to bring to its field, so a shortcut does nothing under it. It holds the host's text input
  while it has a field, and sends `answered` with the button pressed, the field's text.
- **The day picker** (#339, #1097, #1170): `day_picker(shown, DayPickerEvents { set, cancelled })` lets a person choose
  a day, from a property of a `DayPickerShown`, opened once when mounted, and sends `set(day)` or `cancelled()`. On iOS,
  where the host's `day_pickers` is `Platform`, the platform's shows, which is handed what the day is for and the day it
  opens on. Elsewhere it is the kit's calendar in a panel. `day_picker_wanting` takes the version wanted on each
  platform (`docs/design/native-views.md`).

## The list

The note list's own matters, what a row's lines say, which row is marked and what a press does, are
`docs/design/sidebars.md`'s. How the list view works is in "The kit's views". This is how its rows look, drawn with the
kit's row pieces, `ListRow`, `ListRowLines`, `ListRowLook`, `RowAction`, `list_row_action_places` and
`draw_list_row_action`, as the note list draws them. Sizes here and below are in pixels, which are points on Apple
platforms; where a value differs by pointer it is written "mouse / finger", as `ControlSizes::MOUSE` and
`ControlSizes::FINGER` hold it, and a pen takes the mouse's.

- **Rows.** A row is 52 / 64 tall, with 6 between rows and 8 / 12 between the list's sides and its rows. A row's
  lines start 10 / 12 in from its sides and 9 / 13 below its top: the first line, at 13 on 18 / 15 on 20, then 2,
  then the second line, at 11 on 14 / 13 on 16 in the secondary ink. Each line is one line, cut with an ellipsis at
  the room it has. A row with no second line keeps its height.
- **The marked row** is drawn with its first line at weight 500 / 600, on a fill over the whole row in
  `marked_row_fill`, with no outline of its own and continuous corners of radius 12 / 16 (#1095). The room around a row, 6 above and below
  and 8 / 12 at its sides, keeps the fill clear of the list's edges and of the other rows. Marking is the user's: a
  press marks nothing by itself. A corner reaches 18.3 / 24.5 along each edge and cuts little of it there, so the lines,
  which start 10 / 12 in and 9 / 13 down, stay clear of it.
- **The outlined row** (#1095, `ListRowLook::outlined`) is the one a menu was opened on: a line 2 wide in
  `list_row_outline` along the inside of the marked row's rounded rectangle, over the marked row's fill where the row has
  one and with no fill where it has none. Its outer edge is the row's, so it moves nothing and covers no other row. When
  a row has it is `docs/design/sidebars.md`'s. No row has a fill or anything else of its own under the mouse.
- **A continuous corner** bends little by little along each edge, as `UIKit` draws its rounded rectangles.
  `continuous_corner_path(rect, radius)` makes the outline of a rectangle with four of them, for the display list's
  `FillPath` or `StrokePath`, on the curve PaintCode measured
  (https://www.paintcodeapp.com/news/code-for-ios-7-rounded-rectangles). A corner reaches 1.52866483 radii along each
  edge, so the radius is limited to half the shorter side divided by that, as the page says. A test of `host-apple`
  that runs on the Mac (`tests/continuous_corner.rs`) lays it over a `CALayer` with a continuous `cornerCurve`: at a
  radius of 100 pixels no pixel's coverage differs by more than a third, where a round corner's differs wholly.
- **Actions.** A row's actions are square buttons at its trailing end, 20 / 36, with a picture of 11 / 15 and 6
  between them, views of their own in the row at `list_row_action_places`, drawn by `draw_list_row_action`, filled
  round while a press on one is over it. The last action's trailing edge lies as far in from the row's as its lines
  start. They always show, and both lines give up their room, so nothing in a row moves as the mouse comes and goes;
  the lines of a row with no actions reach the room at its trailing end. Each is described as a `Button` inside its row.
  The note list's rows of a notebook's notes have none since #1095: the row's menu deletes.
- **A swiped row** springs back on `Theme::row_return_spring`, and letting go asks for the spring's first frame. One
  row swipes at a time, and the list does not scroll while one does: a press on any list's row while a finger swipes
  one is taken and does nothing, and a second finger pans no panes, so the swipe stays with its finger. Before the
  first finger has moved far enough to swipe, a second finger's press on a row takes the hold from it. A finger that
  leans into a swipe keeps a pan under the list, such as the strip's, from starting (`docs/design/sidebars.md`). No row
  swipes for a finger that goes down on a list the panes are leaving (#1201): the panes are away from the pane they
  rest on or head for, and the list is on another. While a finger pans them, that is the pane the pan began on.
- **Keys**, while the list has the focus. The row the keys are on is the list's own, apart from the marked row, and
  ringed.

| Key | What it does |
|---|---|
| Down, Up | The next or the previous row, stopping at the ends |
| Home, End | The first or the last row |
| Page Down, Page Up | Further by the rows that fit whole in the region, less one |
| Return, Space | Presses the row |

  Each move scrolls the row whole into view at once, with no animation.

## A floating control

A floating control (#958) is a button over a sidebar's foot, such as one of the info sidebar controls or, since #956,
the search and New Note buttons of the notes sidebar controls. It is round, or a capsule with its picture in the round
part at its leading end where it is wider than tall, as the search button is while it shrinks back from the field. The
notebook switcher beside them is none: it is a capsule with a name that draws itself with the same
`draw_floating_glass`. `FloatingControlDrawing` draws it from its view's corner: a bar's shadow round the
theme's `floating_control_fill` (`draw_floating_glass`), with no hairline, the on fill while it is a switch that is on or
the held fill while a press holds it, and its picture, turned by an angle where the control turns into another, as New
Note's + does into an X. `FloatingControlSizes`, a part of the theme's sizes, holds its size, picture, gap and rooms for
a finger and for a mouse.

It has no hairline as a trial the owner asked for (#1102): its fill and its shadow alone set it off from what scrolls
under it. The theme's `floating_control_has_hairline` says so for all of them, the switcher and the search field too;
`true` puts the hairline back. The settings pane's tick is no control of a sidebar and keeps its hairline,
by `draw_with_hairline` (`docs/design/settings.md`), as a bar, a menu, a dialog and a panel do.

Where the controls lie, and the room kept for what is scrolled clear above them, are the sidebar's: the note list keeps
24 below its last row, and the info sidebar a note info header's height (`docs/design/sidebars.md`, "The notes
sidebar controls" and "The info sidebar controls"). What lies under the controls does not fade there, but over the
screen's bottom on a phone's strip, by the `BottomFade` the notebook view has too.

## A header button

A header button (#135) shows a picture with no bar under it, as a sidebar's header holds: the note list filter button.
It is 28 by 26 with a picture of 18 across in its middle, in the ink, filled while a press holds it or, in the on fill,
while what it stands for is on (`HeaderButtonLook`), as that button's is while Recently Deleted shows, with corners of
radius 6, the same as the buttons that open the sidebars, which draw through the same code (`HeaderButtonDrawing`). The
sidebars' views place it as a `ShownHeaderButton`, clipped to the part of the app area that shows, and take its presses.

Beside the notebook view the buttons at the top of a sidebar lie over a `header_band` (#1093), 42 tall. It draws
nothing (#1154), so the rows and headers that scroll under the buttons are seen whole, and takes every press beside them
(`docs/design/sidebars.md`, "The desktop: three parts side by side").

## The menu

The `menu` view shows a column of items in a panel that floats over everything but a dialog.

It is an adaptive component (`docs/design/native-views.md`): `MENU_VERSIONS` wants the platform's on every platform, so
a host that shows menus, the Mac's and the iPhone's, shows its own. `menu_wanting` takes other versions for one use, and
a button that opens such a menu under a resting finger says the same with `opens_menu_wanting_under_a_resting_finger`.
The version is picked as the menu opens, and stays until it closes.

The platform's draws and describes nothing, and keeps the pointer from what lies under it: it hands its content to the
host with `ShowMenu` as it is mounted, and sends `chosen` and `closed` when the host answers
(`docs/design/host-contract.md`, "Menus the platform shows"). It sends `CloseMenu` when it goes before the answer. So
whoever shows a menu says the same on every host, and what follows is of the menu the kit draws. The iPhone's choices
for a misspelled word are no menu of the kit's but a bar (`docs/design/spelling.md`, "The iPhone").

```rust
pub enum MenuItem<K> {
    Item { key: K, label: String, second_line: Option<String>, picture: Option<MenuPicture>, button: Option<MenuButton>,
           checked: bool, enabled: bool, destructive: bool },
    Submenu { label: String, items: Vec<MenuItem<K>> },    // one level: a submenu's items hold no submenu
    Section,                                            // a line between two sections
}

MenuButton::new(short_label)                            // .destructive_in_a_row(), .left_out_of_a_list()

pub struct MenuContent<K> { pub id: ControlId, pub label: String, pub items: Vec<MenuItem<K>> }
pub struct MenuShown<K> { pub content: MenuContent<K>, pub from: MenuFrom, pub opened_by: MenuOpenedBy }
pub struct MenuEvents<K, A> { pub chosen: fn(K) -> A, pub closed: fn() -> A }

pub enum MenuFrom { Control(Rect), Point(Point), PointOverText(Point), PointOverWord { point: Point, word: Rect } }
pub enum MenuOpenedBy { Key, Press, Release }    // only a press still down may be let go on an item to choose it
```

Items are made with `MenuItem::item(key, label)` and `checked`, `enabled`, `destructive` and `with_second_line`. A
menu's user tells its items apart by a key of its own type, any `Copy + Eq + Debug` type (`MenuItemKey`), such as an
enum of its choices, so that no two items can share a key by arithmetic.

An item may also have a picture (`with_picture`) and say how it shows as a button (`as_button`), with a short word to go
under the picture (#1105). Buttons next to each other are one row on a host whose `menus` is `PlatformWithButtonRows`.
Everywhere else, in the menu the kit draws too, each is an item of the list where it stands, by its whole label. A button
`left_out_of_a_list` is not there, for one that is greyed only so that its row keeps its shape. The lines beside it stay, so
a section, or a submenu, needs an item that a list keeps. `destructive_in_a_row` of a button is its look in a row alone. The kit draws no picture (`docs/not-yet.md`).

- **Items.** An item is 26 / 44 tall, and 40 / 58 with a second line. Its label is at 13 on 18 / 17 on 22, its
  second line at 11 on 14 / 13 on 16 in the secondary ink. From its leading side: 8 / 12, a column 16 / 20 wide for
  the check mark, 4 / 6, the label, and at the trailing side 8 / 12. The check mark's column is kept in every item
  of a menu in which any item can be checked, and left out of a menu in which none can. An item with a submenu
  ends in a chevron, 12 / 14 wide. A section's line is one pixel in the hairline's colour, with 5 above and below
  it, drawn 8 / 12 in from the panel's sides.
- **The panel** is the paper's colour, opaque, with the toolbar's hairline and shadow, corners of radius 10 / 14 and
  5 / 6 between its edge and its items. It is as wide as its widest item, at least 180 / 220 and at most 320, or
  the room less 16 where that is narrower; a label too long for it is cut with an ellipsis. A menu is opaque where
  the toolbar is see-through, because words lie behind it and nothing blurs them.
- **A highlighted item** has a fill with corners of radius 5 / 8: `menu_highlight_fill` under the mouse or the keys,
  `held_fill` while pressed. A disabled item's words are in the disabled ink, it is never highlighted by the mouse
  and never chosen, and the keys still stop on it, so that its second line can be read. A destructive item's label
  is in the destructive colour.
- **Where it opens.** The room is the app area less 8 on every side.
  - From a control, or from the word of `PointOverWord`, where a platform's opens at the point: 4 below it, its leading
    edge at the control's; 4 above it when it does not fit below and fits above; otherwise on the side with more room,
    as tall as that room.
  - At a point, as a context menu: its top leading corner at the point; when it does not fit below the point, its
    bottom corner there.
  - A submenu: beside its item on the trailing side, lapping 4 over the parent, its first item level with the
    item; on the leading side when it does not fit; and where it fits on neither, over the parent.
  - After that it is moved sideways and up or down by as little as keeps it inside the room. It never leaves the
    window: it is drawn by the app, in the app area.
- **A menu taller than the room** is cut to the room and does not scroll yet (`docs/not-yet.md`).
- **Opening a submenu.** The mouse resting on its item for 200 ms, a press on it, or Right, Return or Space while
  it is highlighted. It closes when the mouse rests 200 ms on another item of the parent, on Left or Escape, and on
  a press on the parent outside it, which a finger needs where the submenu covers the parent.
- **Choosing.** A release over the item a press held, or Return or Space on the highlighted item, sends `chosen`
  with its key and closes every open menu. A press that opened the menu may be held, dragged onto an item and
  released there to choose it. A press outside every open menu closes them and is taken, so it does nothing else.
- **Keys**, offered to the topmost open menu:

| Key | What it does |
|---|---|
| Down, Up | Highlights the next or the previous item, going round, skipping section lines |
| Home, End | The first or the last item |
| Return, Space | Chooses the highlighted item, or opens its submenu |
| Right | Opens the highlighted item's submenu, with its first item highlighted |
| Left | Closes a submenu |
| Escape | Closes the topmost menu |
| Tab | Closes every menu, and is then offered to the focus |
| A letter or a digit | Highlights the next item after the highlighted one whose label starts with what was typed, without regard to case. Letters typed within 700 ms of the one before add to what was typed; the same letter typed again goes to the next item that starts with it. |

  A menu opened by a key starts with an item highlighted; one opened by the pointer starts with none.
- **How it comes and goes** is the toolbar's (`Theme::bar_motion`): with a mouse it shows whole at once and fades
  out over 240 ms, easing out as a cubic, as the context menus of macOS do; with a finger it grows from a fifth of
  its size about the point of its edge nearest what it opened from, and shrinks back into it, on the toolbar's
  springs. It takes no press while it goes.
- **Described** as a `Menu` with its items as `MenuItem`s. The menu names no parent; the kit puts it under the control
  whose view shows it as an overlay.

- **Above the on-screen keyboard.** A menu's room ends where the keyboard begins, so a menu open near it goes above what
  it opened from.

The toolbar's more menu is not this menu but a bar of one button (`docs/not-yet.md`, "The more menu on the kit's menu
view"). An open menu answers the hit kind `Control` where it lies. On a host that draws the selection, a menu, a dialog
and its scrim lie over the platform's selection views.

**What a menu that scrolls would need of the host contract.** Its scroller would lie inside the notebook's region and
may lie partly over another child of it, such as the note list's, while two scrollers may overlap only when one holds
the other. The rule would become: two children of one scroller may overlap, and the one set later lies over the other
and takes the gestures that start where both lie. On iOS and macOS that is the order the hosts add their scroll views
in.

## The text field

The text field's view, `text_field`, is one line of text a person edits. It is on the same text input path as the
notebook view (ADR 0007): while it has the focus, `App::text_input()` gives its document, and typing, an input method's
composing and the platform's selection reach it only through that document. The document is written without the fonts,
so the field lays its text out again before the next event or frame, and the rectangles it answers between a write and
then are a step behind (`docs/not-yet.md`).

```rust
pub struct TextFieldLook { pub shape: TextFieldShape, pub leading: Option<Picture>, pub placeholder: String }
pub enum TextFieldShape { Capsule, Rounded }
```

- **Sizes.** 28 / 36 tall, with its text at 13 on 18 / 17 on 22, centred in its height. From its leading side: 10,
  the leading picture if it has one, 11 / 15 across, then 5, the text, and at the trailing side the clear button
  and 6, or 10 when no clear button shows. `Capsule` has fully rounded ends, for a field that stands alone, such as
  search; `Rounded` has corners of radius 6, for a field in a dialog.
- **Its look.** `Capsule` takes a floating control's look: `floating_control_fill` and the toolbar's shadow, with a
  hairline only where the theme's `floating_control_has_hairline` gives floating controls one.
  `Rounded` is `field_fill` with the hairline and no shadow. A field with a problem (below, in a dialog, and a marked
  text field in a form) draws its hairline in the destructive colour, whatever its shape.
- **The text** is one line and holds no line break: a line break in typed, composed or pasted text becomes a space.
  Text wider than its room scrolls sideways inside the field, by as little as keeps the selection head in view with
  the caret's width beside it, and is clipped to the room. The field has no scroller: no gesture scrolls it.
- **The placeholder** is drawn in the secondary ink while the field holds no text, composing text included.
- **The caret and the selection.** On a host that draws neither, the field draws a caret 2 wide in the ink, the
  height of its line, which does not blink yet (`docs/not-yet.md`), and the selection as a fill of
  `text_selection` behind the text. Composing text is underlined as the notebook view underlines it. On a host that
  draws them (`draws_caret`, `draws_selection`), the field draws neither and answers the document's rectangles, a
  selection wider than its room only as wide as the room, so that no highlight or handle lies outside the field, and
  where the host runs the selection gestures the app answers `HitKind::Text` over the field's text, and
  `HitKind::SelectionHandle` inside the field near each end of its selection.
- **The pointer**, on a host that runs no selection gestures of its own: a press puts the caret at the nearest
  place between two characters, a drag moves the selection head, a press with Shift moves the head, a double click
  selects the word and a triple click everything. The pointer's shape over the text is `Text`.
- **The clear button** shows while the field holds text: 16 / 22 square, a cross in a filled circle of 11 / 15 in
  the secondary ink, labelled "Clear". A press empties the field and keeps the focus in it.
- **Keys.** The field turns a key into a `TextCommand` by the host's `KeyConventions` and applies it as it applies
  one the host sends:

| Key or command | What it does |
|---|---|
| Left, Right; with the word key; Home, End and the line keys | Moves the caret by a character, a word, or to an end. Up and Down go to the start and the end. |
| The same with Shift | Moves the selection head |
| Backspace, Delete; with the word key; to the line's start | Deletes the selection, or a character, a word, or back to the start |
| Select all, cut, copy, paste | As named. Cut and copy write plain text to the host's clipboard, and paste reads it from there. |
| Return | `FieldEnd::Submitted`. The text is left as it is. |
| Escape | `FieldEnd::Cancelled`. What that does is its user's: search empties the field first and gives up the focus on the next. |
| Tab | Not taken: the focus moves on. |
| Any other key with text | Not taken, so the host types its text through the document |

- **No undo.** A field keeps no undo steps: undo and redo while it has the focus do nothing
  (`docs/not-yet.md`).
- **Described** as a `TextField` with its text as its value; its clear button is a `Button` inside it.

## The dialog

The `dialog` view asks one thing and waits for the answer.

It is an adaptive component, as the menu is: `DIALOG_VERSIONS` wants the platform's on every platform, and
`dialog_wanting` and `dialog_checking_wanting` take other versions for one use (#1169). The version is picked as the
dialog opens. What follows is the kit's own, and the end of this section is the platform's. While the kit's shows it
takes every key but one that types text, and every press, and the rest of the app area is dimmed.

```rust
pub struct DialogContent {
    pub id: ControlId,
    pub title: String,                    // its label
    pub message: Option<String>,
    pub body: DialogBody,                 // Nothing or TextField { text, placeholder, label }
    pub buttons: Vec<DialogButton>,       // from the leading side; the last is the one Return presses
}
pub struct DialogButton { pub key: u32, pub label: String, pub kind: DialogButtonKind }   // Cancel, Default, Destructive
pub struct DialogEvents<A> { pub answered: fn(DialogAnswer) -> A }
```

- **The panel** is 300 wide under a mouse, and with a finger 340 or the room less 40 where that is narrower. It is
  the paper's colour, opaque, with the hairline, corners of radius 14 / 24, a shadow with no drop, blurred by a
  deviation of 10, black at 20%, and 20 / 24 between its edge and what it holds. It is centred in the room: the app
  area less its covered parts and an on-screen keyboard.
- **The scrim** covers the whole app area under the panel, black at 20% in both appearances.
- **What it holds**, top to bottom: the title, at 15 on 20 / 17 on 22, weight 600; 6; the message, at 13 on 18 / 15
  on 20 in the secondary ink, on as many lines as it needs; 14; the body; 18; the buttons.
- **The buttons** are worded, 28 / 44 tall, with 14 on each side of the word, corners of radius 7 / 12 and 8 between
  them, at the trailing side, in the order given. `Cancel` has the fill of a control that is on and its word in the
  ink; `Default` is filled with the ink, its word in the paper's colour; `Destructive` is filled with the
  destructive colour, its word in `on_destructive`. A disabled button is drawn at 40% of its opacity.
- **With a text field**: a `Rounded` field across the panel, then 6, then one line at 11 on 14 / 13 on 16 in the
  destructive colour that says what is wrong with what is typed. The line's room is kept whether or not it holds
  words, so the dialog does not change height. While the `problem` function of `dialog_checking` names a problem, the
  `Default` button is disabled; the dialog knows no rule about names. The line is held back until the text differs from
  what the dialog opened with or Return meets the disabled button, so New Notebook… does not open saying a name is
  needed. The field opens with its text selected.
- **Keys.**

| Key | What it does |
|---|---|
| Tab, Shift+Tab | The next or the previous of its field and its buttons, going round, never leaving the dialog |
| Return | Presses the `Default` or `Destructive` button if it is not disabled, wherever the focus is; on a focused `Cancel`, presses that |
| Space | Presses the focused button |
| Escape | Presses `Cancel` |

  The focus starts on the field when there is one, on `Cancel` in a dialog with a `Destructive` button, and on the
  `Default` button otherwise. In a dialog the focus is drawn from the start, since no press put it there.
- **The pointer.** A press on a button holds it and its release presses it. A press anywhere else in the app area,
  on the panel or on the scrim, is taken and does nothing. While it shows, the dialog answers the hit kind `Text` over
  its field's text, `SelectionHandle` as its field does, and `Control` everywhere else. Where the app makes the
  scrolling, no scroll view is given a scroll while a dialog shows.
- **A press on a button** sends `answered`. The dialog closes when its opener's value turns false, so an app whose
  storage refuses a rename can keep it open.
- **How it comes and goes.** The scrim and the panel fade in together over 150 ms and out over 200 ms
  (`Theme::control_fade`). It takes keys and presses from the frame it is shown in, and none while it goes.
- **Described** as a `Dialog` that is `Modal`, labelled by its title, holding its message as `Text`, its field, its
  problem line as the field's `problem`, and its buttons. While one shows, the script runner and a later screen
  reader take only its parts as reachable.

**The platform's version**, on a host whose alerts are the platform's (`HostAbilities::alerts`, ADR 0024), draws and
describes nothing, and holds no text input. It hands the host its title, message, field and buttons as an alert and
sends `answered` with what the host answers, by the same `DialogAnswer` (`docs/design/host-contract.md`, "Alerts the
platform shows"). It checks the field's text with the same `problem` function each time the host says it changed, and
shows the problem from the first change on. While it is open it is still modal: it takes every event the host may send.
No view under it takes the host's text input then, and the one that had it, such as the search field, takes it again
afterwards. A dialog with no `Cancel` button is the kit's on every host.

A wheel or a trackpad over the scrim still scrolls the notebook on a host that owns its scrollers
(`docs/open-questions/0004-scrolling-behind-a-dialog.md`).

## The panel

`panel(content)` in `panel.rs` is a view over the app area that holds what its user lays on it, for things a person
sets while looking at what they change (`docs/design/settings.md`, "What the interface kit gains"). It is what the
set-up function of an overlay of views returns, so it lives in its opener's scope and its user names the action that
closes it there:

```rust
pub struct PanelContent<A> {
    pub name: &'static str,       // its view's name, and its control's
    pub title: &'static str,      // its label
    pub scroller: ScrollerName,   // the scroller its body scrolls in
    pub line_length: f32,         // one line of a wheel
    pub close: A,                 // what a sheet's Done and its drag send: the overlay's closing action
    pub body: View<A>,
}
```

It has two arrangements, chosen by the host's `primary_pointer` where `PanelHost` works out its place
(`panel/placing.rs`): it floats under a mouse or a pen, and is a sheet with a finger. What is said below of floating is
the first's alone, "The sheet" is the second's, and the rest is both's.

- **Where it floats** (#197). At the top right: `panel_edge_room`, 12, from the right edge, and
  `sidebar_button_gap`, 8, below the button that opens the right sidebar, or below what the platform covers at the top
  where that reaches lower, as a Mac window's title bar does. It is `panel_width`, 320, wide, or as wide as the room
  where that is narrower, as tall as its body, and at most as tall as the room, which ends 12 above the bottom edge or
  an on-screen keyboard. Its body scrolls inside it. Where the button lies is worked out by `sidebar_button_place`,
  which the side panels place it by too.
- **Its surface** is a dialog's: the fill, the hairline, the corners and the shadow (`draw_panel_surface`). There is no
  scrim, and the views behind it take the wheel and the trackpad beside it and are drawn as they change.
- **The sheet** (#810) lies over the whole app area below what the platform covers at the top, its top corners a dialog's
  and its other edges past the area's. Its header, `panel_header_height`, 44 / 52, tall, holds the title in its middle
  and Done at its trailing end, `panel_header_side_room`, 6 / 10, from it, over a hairline. Its body scrolls in the room
  left. Both keep clear of what the platform covers at the sides and the bottom and of an on-screen keyboard. A floating
  panel has no header, and no view of one.
- **A leaf held as its overlay closes**, such as a slider dragged as the app's value closes the panel, is sent a cancel
  before the overlay goes, so that the slider settles where it had got to (#199).
- **Closing.** Escape that nothing inside took sends the overlay's closing action. So does a sheet's Done, as it is let
  go, and a primary press outside a floating panel, which reaches nothing else. A sheet has no outside: a view behind it
  spans the app area, so a press above it, where the platform covers the area, does nothing and reaches nothing.
  Escape in a text field of it is the field's own, as in any overlay of views, so the panel
  stays open until Escape is pressed with the focus on another of its views. A secondary press outside leaves it open,
  as it leaves every overlay of views, and goes to what lies there.
- **The sheet's drag** (#811, #812). Its header is a handle that waits for the pointer to move ("Animation", "A gesture
  drives it"), so a press let go on Done presses it, and one that first goes 10 pixels up or down holds the sheet and
  presses nothing. The header, with every control in it, and the view behind the sheet, which shows above
  it and where a drag has moved it down from, answer `HitKind::KeepsPans`, so no scroller of the page behind the sheet
  takes the finger (`docs/design/host-contract.md`, "What lies under a point"). The sheet then lies as far below its
  place as the finger went down from where it touched, and never above its place. Let go past a third of its height, or
  moving down faster than 600 pixels a second, it sends the closing action and falls from there at the finger's speed;
  let go otherwise, it sends nothing and springs back up, as it does, still, when the platform takes the finger away. A
  sheet closed another way while a finger holds it falls from where it was held. Its body's scroll view hands a pull on
  to the same drag ("A scroll view that hands a pull on"), so a finger's drag down that finds the body at its top moves
  the sheet and closes it by the same rule. A drag up, or one that finds the body scrolled, scrolls the body and leaves
  the sheet in its place, and a slider in the body dragged sideways keeps the finger: on a host that owns its scrollers
  the scroller's pan does not begin for a drag across its axis (`docs/design/host-contract.md`, "What no scroller takes
  reaches the app"), so the scroller does not move, and the kit keeps no guard of its own. A floating panel's body only
  scrolls, and stays at its start when a drag catches its scroller still on its way back from a pull of the sheet it
  was.
- **Keys.** Its view is `focused_at_start`, so it has the focus as it opens and keeps every key ("Views and
  components"). It is no stop, so Tab goes to the first of its views and round them all, its body scrolling to each it
  cuts away ("The focus scrolls to its control", #813). No ring is drawn around the panel, as none is around any control
  described as a `Dialog`. The focus goes back as from any overlay of views.
- **How it comes and goes** (`panel/motion.rs`). Floating, its animation view fades it on a `BarComing`, by
  `Theme::control_fade`, as a dialog fades. A sheet rises from below the app area and falls back on `Theme::panel_spring`:
  a second animation view around the first moves it by its group's offset, on an animated value of how many pixels it is
  below its place, which the sheet's drag holds. The spring swings a little past its goal, and the offset stops at 0, so
  the sheet never shows above its place. A leaf with no size follows the host's state for its place and its theme,
  starts it coming once it knows the host, and starts it going as the overlay closes. Nothing is drawn again on the
  way; as a sheet rises, each view of it is drawn once, in the frame it first comes into sight in. It declares no layer
  of its own. A panel open as the host's primary pointer changes takes the other arrangement at once, in place, and goes
  by that one's motion.
- **Described** as a `Dialog` labelled by its title, not `Modal`, since the views behind it can be scrolled.

On a host that owns its scrollers the panel's scroller must lie wholly inside a scroller behind it or clear of it, as
the host contract asks, so a page that opens it there has a scroller spanning where its body lies, as the notebook
view's spans the app area, or none under it. The `ControlsApp` page `panel`
shows it over a list, and the scripts named `panel-` check it.

## The form

A form lays out titled groups of rows (`docs/design/settings.md`, "What the interface kit gains"). It and the views made
for its rows are functions on the kit's views. A row holds any view; the kit makes four for it, each under its own
heading below:

| The row's value | Its view |
|---|---|
| One of two to four | `segmented_control` |
| One of more than four | `menu_row`, a button that opens the kit's menu |
| An amount | `slider`, across the whole row, which holds its own name |
| Words a person types, which can be refused | `text_field_following_marked`, the kit's text field that follows a value and has a problem, or `text_field_marked`, which keeps its own text |

The segmented control, the menu row and the slider do not keep the value they show: the app does, handing it in as a
property and changing it by the action they send. A text field that follows a value shows the app's too, and the app
keeps an edit with a problem in that value, apart from what it stores. `text_field_marked` keeps its own text, which
starts empty, and is handed only its problem.

The form itself, as built (#753), is these functions in `form.rs`:

- `form(groups)`, the groups one below another, as wide as it is given.
- `form_group(title, rows)`, its title in the secondary ink and the words' type, `form_side_room` below the group's top
  and at each side and `form_title_gap` above the first row, then its rows. It is described as a `Group` labelled by
  its title, and named by it.
- `form_row(label, view)`, a row that wraps: the label, described as `Text` and named by its words, on a line
  `form_row_height` tall in the label's type, with `form_side_room` at each side and the view at the trailing side,
  centred on the line. A view that does not fit beside its label goes below it at the leading side, `form_label_gap`
  below the label's line, by the style's wrapping.
- `form_row_across(view)`, one view as wide as the row between the side rooms, centred on a line as tall as a row.
- `form_lines(lines)` (#707), small lines under a row that say more about its value, between the side rooms and
  `form_title_gap` apart. Each is a `form_words(name, words, kind)`: a property's words in the words' type, cut to the
  width and described as `Text`, in the secondary ink for a `Remark` and in the destructive colour for a `Problem`. The
  settings pane's custom format shows both.

The sizes are the theme's `form_row_height`, 36 / 48, `form_side_room`, 16 / 20, `form_label_gap`, 8, and
`form_title_gap`, 4, mouse / finger. Views that are not leaves cannot read the host, so each group and row holds a leaf
with no size, laid out at its corner, that follows the host's theme and hands it through a reactive value to the
group's or row's styles and to the words of its title or label. Those words share their layout, measure and drawing
with the kit's `text` view (`view_tree/leaf.rs`), at a look read from the theme.

A row that shows only while a property is true is a `shown_when` that sets up a `form_row`: hidden, it takes no room
and is not described. The form keeps no focus of its own: its rows' views are views of the tree, so they take events,
and Tab visits each in turn, as anywhere else. The titles and labels name views, so the scripts' controls stay apart;
two rows labelled alike in one app would share a control's id.

The `ControlsApp` page `form` shows it, and the scripts `form-wraps-a-wide-view-below-its-label`,
`form-tab-visits-each-row-and-a-hidden-row-takes-no-room` and `form-rows-at-a-finger-s-sizes` check it. The page holds
one of each of the views below too, but for the form's button, which the settings pane's scripts show, and
`form-with-one-of-each-under-a-mouse` and `form-with-one-of-each-with-a-finger` (#198) compare the whole page in a
narrow room with a stored image: the field "Name" marked, the row "Wide" wrapped, the segmented control, the menu row
and the slider. The page lies in a scroll view, so it scrolls where the app area is lower than it.

### The form's button

`form_button(name, label, enabled, pressed)` is a button of a form that does one thing, such as Reset Appearance (#199):
a `bar_button` worded `label` at the form's sizes, in the host's theme, at the leading side. It sends `pressed` on the
release of a press and on Return or Space, and while `enabled` is false it is drawn faded and described as disabled.

### The segmented control

`segmented_control(name, label, chosen, segments)` in `segmented_control.rs` is an adaptive component
(`docs/design/native-views.md`): the platform's own where the host has one and the use wants it, by default on iOS, and
the drawn version elsewhere (#1161, #1165). `segmented_control_wanting` takes the versions a use wants. As built (#754),
the drawn version is the bar's segmented control at the form's sizes, for two to four values, one chosen by its index.
Each `FormSegment` gives its view's name, its words, which also label it, and the action that chooses it.

- **Built on the bar's.** `bar_segmented_control` and the drawn version share `sliding_segments` in `bar_segments.rs`:
  the track, and the raised fill that slides to the chosen segment over `segment_slide_millis`. Each segment is a
  `bar_button`, which sends its action as a press on it is let go over it. The drawn version follows the host's theme as
  a form's rows do, and hands the control the theme of form rows, whose `segment_track` and `segment_on_fill` are
  `form_control_track` and `form_control_fill` ("The theme") and whose segment sizes are the form's:
  `form_control_height`, 28 / 36, for the control and its track, `form_segment_width`, 72 / 84, for each segment, or the
  width its own words need with `form_segment_least_side_room`, 6, on each side, as "EB Garamond" does, no lead, and the
  words' type for the segments' words. Only the segment with long words is wider (#709), so that System and EB Garamond
  fit beside their label. The raised fill's width goes from one segment's to the next's as it slides between them.
- **Keys.** It is one Tab stop, since it is described as a group of segments alone. While it has the focus, Left and
  Right send the action of the segment before or after the chosen one. The focus's own keys leave Left and Right to a
  group of segments alone (`KeyboardFocus::handle_key`), and the control takes them through `on_key_for_kit`, which
  reads the chosen index; at an end it does not take the key that points past it, which goes on up. A press on a
  segment leaves the focus where it was, as on the bar's segmented control, and with none chosen, which `chosen` says
  as `None`, Left and Right send nothing.
- **Described** as a `Group` labelled by the row's label and named by the control's name, holding its segments as
  `Segment`, the chosen one `On`.
- **The platform version** (`platform_segmented_control.rs`) is a leaf that draws nothing and has the slot of the
  platform's control. It is as large as the host last said the control is, and as the drawn version until it first did.
  A segment chosen in the control goes to the leaf of the view with the slot's key, which sends the segment's action.
  Its keys and descriptions are the drawn version's, but that its segments are described as of one width.

The page `form` holds it in a group "Choice", a row "Size" of "Small", "Medium" and "Large", with words below the form
that read back the value chosen. It wants the drawn version on every platform, so that the phone's test host draws one
too, which `segmented-control-that-wants-ours-is-ours-on-the-iphone` checks. The settings' are the platform's there
(`settings-pane-on-the-iphone-shows-the-platform-s-segmented-controls`). The scripts
`form-segmented-control-chosen-by-a-press`, `form-segmented-control-chosen-by-left-and-right` and
`form-segmented-control-is-one-tab-stop` check it, and `form-rows-at-a-finger-s-sizes` its finger's sizes.

### The menu row

As built (#755), `menu_row(name, label, chosen, values, choose)` in `menu_row.rs` is the view of a form's row for a
choice of more than four values, such as the note date's Format: a button showing the words of the value chosen that
opens the kit's menu of the values. Each `MenuRowValue` gives the key that answers it and its words; `choose` turns the
key of the item chosen into the row's action. `values` is a property, so the words may change while the row shows; an open menu keeps the items it
opened with.

- **Its button** is a `bar_button` showing the chosen value's words, as a worded button is drawn, in the theme of form
  rows it shares with the segmented control (`host_theme_of_form_rows` in `form.rs`), the host's theme at a form row's
  sizes, so `form_control_height`, 28 / 36, tall.
- **A finger that rests** on a button whose press opens a menu opens it while it is still down, where that menu is
  the platform's (`opens_menu_under_a_resting_finger`, #1086): after 150 ms on a button that stays where it is, the
  note list filter button and the notebook switcher, and after 300 ms on one that scrolls with what is around it, this
  row and Note Actions, as iOS's own menu buttons do (`docs/research/ios-native-menus.md`, "How long iOS's own buttons
  wait"). The platform then follows the finger into the menu, and its lift sends nothing. A finger that moves further
  than 10 first, or off the button, opens nothing by resting, also where the app is told of it only after the wait. A
  second finger elsewhere leaves the first resting, but a held row opens no menu once a button's is open. Where the kit
  draws the menus, the lift opens them. The switcher shows it is held under a finger only
  (`shown_held_by_a_finger_only`): a mouse's press opens its menu at once.
- **The waits do not displace each other.** The host keeps only the last `WakeAt`, so the kit asks for the earliest of
  the wake its leaves and scrollers asked for last, a held row's and a resting finger's, and asks again for what is
  left after each `Wake` (`kit_app/hold_wakes.rs`).
- **Its menu** is the kit's `menu`, an overlay of the button set up in the row's scope, labelled by the row's label,
  its check mark on the value chosen. It opens from where the button is drawn, below it or above it where there is no
  room below, also in the body of a scroll view that has scrolled (#831). A mouse's press on the button opens it as the
  press goes down, as the menu page's menu buttons do, where other buttons send on release. A finger's opens it when it
  is let go over the button (`ViewPressParts::finger_release`), so a pan of a scrolling body that starts on the row
  scrolls it and opens nothing. `MenuShown::opened_by` tells the menu which: only a press still down may be let go on
  an item to choose it. The keys of `opens_menu`, Down, Up, Return and Space, open it while the button has the focus,
  before Return and Space would press it. A key opens it with its first item highlighted, as any menu a key opens does,
  not the chosen one; a row that should open on its chosen value would need the menu to start its highlight on a given
  item. Choosing an item sends the action `choose` gives for its key, and the menu takes no focus, which stays on the
  row. A press on the button while its menu is open, a press outside it and Tab close it and choose nothing.
- **Its own state.** Whether the menu is open, and by what, is a value of the kit's in the row's scope, which the
  button's press and keys and the menu's closing set as an action to a store does (`Sent::ToStore`), so the row's user
  keeps only the value chosen. The builders `on_press_or_finger_release_sent` and `on_keys_sent`, which `on_keys`
  calls with an action, take a `Sent`, so a view of the kit can set its own state. Where the button is drawn comes
  from the layout, which places the views again after every scroll: a view of the kit can ask it to write its drawn
  rectangle in the app area, at whole device pixels, into a value (`View::drawn_rect_kept_in`), which the menu reads
  as it opens. Only the menu reads that value, as it opens, so while the menu is closed a scroll draws nothing again
  for it and asks for no frame.
- **Described** as a `MenuButton` labelled by the row's label and named by the row's name, with the chosen value's words
  as its value, and `Expanded` while its menu is open; it is one Tab stop.

The page `form` holds a row "Colour" in the group "Choice", a menu row of six colours, with words below the form that
read back the colour chosen. The scripts `form-menu-row-chosen-by-a-press` and `form-menu-row-chosen-by-keys` check it,
`form-menu-row-in-a-scrolled-body-opens-its-menu-at-the-row`, `form-menu-row-panned-and-tapped-with-a-finger`,
`form-menu-row-tapped-after-a-flick`, `form-menu-row-on-a-host-that-owns-its-scrollers` and
`form-menu-row-in-a-body-the-macs-scroller-moved` check it in the page scrolled, where the app area is lower than the
form, `form-segmented-control-is-one-tab-stop` that it is one Tab stop after the segmented control, and
`form-rows-at-a-finger-s-sizes` its finger's size.

### The slider

As built (#703), `slider(name, label, value, amounts, events)` in `slider.rs` is a leaf for a row across the whole width:
a bar `slider_height`, 28 / 36, tall with continuous corners of `slider_corner_radius`, 8 / 10, its label at the leading
side and its value's words at the trailing side, `slider_side_room`, 10 / 12, in from its ends.

- **Its amounts** are whole numbers, as a setting's are, in the unit its user chooses. `SliderAmounts` gives the least,
  the most, the step and the default, and a slider refuses, by a panic, ones out of order. A default between two steps, as
  the line height's is, is an amount offered like any other: a drag is caught at it, and one step by a key that would
  pass it stops at it. `SliderEvents` gives the words for an amount and the action for a `SliderChange`.
- **Its drawing.** The bar is `form_control_track`, and the same outline in `slider_fill`, cut at the value's place,
  lies over it. In the light that is a grey a step darker than the track, since white nearly disappears on the light
  pane (#1242). The words are in the ink of the theme, which reads over both, in the light, on the iPhone's
  sheet and the Mac's pane, at a contrast of 10.4 or more over the track and 8.5 or more over the fill. A label too long
  for the room is cut with an ellipsis before the value is.
- **What it sends.** One `SliderChange` for each value a drag gives it, `settled: false`, and the last once more,
  `settled: true`, as the drag ends, let go or cancelled. A press of the mouse is where its drag begins, so its change is
  settled as it is let go. A key, a double-click and a double tap send one settled change, and what would change nothing
  sends nothing.
- **Under a mouse** a press sets it to where it lies and the drag follows the pointer, also outside the bar. **With a
  finger** nothing moves until the finger has gone `FINGER_DRAG_DISTANCE`, 10, one way: sideways, the slider moves by as
  much as the finger has, from where it was; up or down, it lets the finger go to the scroll view behind it.
- **At its default** a drag within `slider_catch_distance`, 4, stays, and a host that plays haptics is asked for `Haptic::Caught` as it lands.
  The second press of a double-click, or the second tap of a double tap, puts the slider there in one change. The first
  press of a double-click has set it where it lies, since no press can know that another follows. The rest
  of the second press does nothing, moved or let go.
- **Keys.** It is one Tab stop. Left and Right move it a step, with Shift ten, and Home and End go to its ends. The
  steps are the ones a drag offers, counted from the least, so a key from an amount between two goes to the next one,
  and only Shift's ten pass the default. A key goes on past an amount whose words are the ones shown, so each press that
  moves it changes what a person reads: Right from a line height of 15294, "1.53", goes to 15400, not to 15300. While it
  is dragged these keys are taken and do nothing. A press leaves the focus where it was, as on the segmented control.
  Escape during a drag puts back the value from before it, settled, wherever the focus is, since the kit offers Escape
  first to a leaf that holds the pointer and asks for it (`Leaf::takes_escape_while_held`); the rest of that drag does
  nothing.
- **Described** as a `Slider` labelled by its label, with its value's words as its value, and `ValueSteps`, whether it can
  go a step up and a step down.

Two things of the kit's came with it. A leaf that holds a finger can say the finger is its own
(`Leaf::keeps_finger_from_scrolling`), asked before each move and the lift reach the scroll views and the panes: they let
the finger go, so a slider dragged sideways neither scrolls its page as the finger drifts nor pans the panes it lies in.
And `Haptic` gained `Caught` (`docs/design/host-contract.md`).

The page `form` holds a slider "Amount" from 0 to 100, its default 40. The scripts named `slider-` check it, and
`slider-in-the-light-appearance` and `slider-in-the-dark-appearance` compare it at 0%, 50% and 100% with stored images.
A slider's drag draws the slider alone (`slider-drag-draws-the-slider-alone`).

### The marked text field

As built (#756), `text_field_marked(name, label, look, events, problem)` in `text_field/field_view.rs` is the kit's
text field marked by its problem, a property of `Option` of words its user derives, such as from the field's text it
keeps through `edited`. While the property holds words, the field draws its hairline in the destructive colour and is
described with those words as its problem; with none, it draws the hairline in `row_edge` and is described with no
problem. Its drawing reads the property, so a change of the problem draws the field again.

The page `form` marks its field "Name" while it is empty, as "A name is needed.", or holds the word "Nobody", which
the page refuses, as "Nobody is not a name."; the page keeps the field's text through `NameEdited`. The script
`form-field-marked-with-its-problem` checks its description and its hairline as each problem comes and is cleared by
typing.

As built (#830), `text_field_following_marked(name, label, look, events, followed)` is one that also follows a value, such
as the pattern of a setting. `followed` is a `FollowedTextWithProblem`: the derived `text` the field follows, and a plain
function, `problem`, that gives the words of what is wrong with a text. The field holds the value from its first frame.
Its user puts every edit in that value, one with a problem too, and keeps what it stores apart: an edit with a problem
stays in the field, marked, while the stored value is as it was. The problem is worked out from the value followed, so a
change the field did not send, as by another control, replaces the text and its mark together. A stored value that
changes some other way, as from another device, is for the user to put in the followed value too.

The page `form` shows one, its field "Pattern", which follows the pattern last typed or put by a button. The page stores
no typed pattern that is empty or holds a "Q". The script `form-field-following-a-value-marked-with-its-problem` checks
it.

## The calendar

A calendar shows one month of days and lets a person choose one. It is shown with Cancel and Set in a
panel beside the control that opened it, as the drawn version of the `day_picker` view. The iPhone shows its platform's
own in its place, unless a use wants the calendar there.

```rust
pub struct CalendarDay { pub year: i32, pub month: u8, pub day: u8 }

/// The words a calendar shows, which its user gives: the months' names, the weekdays' short names from the first
/// day of the week, and which weekday that is.
pub struct CalendarWords { pub months: [&'static str; 12], pub weekdays: [&'static str; 7], pub week_starts_on: Weekday }

pub struct CalendarContent {
    pub id: ControlId,
    pub label: String,
    pub chosen: CalendarDay,
    pub today: CalendarDay,
    pub words: CalendarWords,
}
```

- **The month.** Seven columns of days, each 28 square under a mouse and 40 with a finger. There are always six rows of weeks, so every month is the same
  height: 168 / 240. Days of the months before and after are not drawn and cannot be chosen.
- **Above the days**: a header 28 / 44 tall with the month and the year, as "November 2026", at 13 on 18 / 17 on 22,
  weight 600, at its leading side, and at its trailing side two square buttons with chevrons, labelled "Previous
  Month" and "Next Month"; then the weekdays' short names, each centred over its column, at 11 on 14 in the
  secondary ink, in a row 18 / 20 tall.
- **A day** is its number, at 12 on 16 / 17 on 22, centred in its square. The chosen day has a filled circle in the ink,
  24 / 36 across, with its number in the paper's colour at weight 600. Today's number is at weight 700 with a ring one
  pixel wide in the ink where the circle would be. A day or a chevron has its fill in `held_fill` while a press on it is
  over it; the mouse over one draws nothing.
- **Choosing.** A press and release on a day chooses it. The calendar opens at the month of the chosen day. Any
  day can be chosen, before or after today.
- **Keys**, while it has the focus. The keys move the chosen day itself, and the month shown follows it.

| Key | What it does |
|---|---|
| Left, Right | The day before or after |
| Up, Down | The same weekday a week before or after |
| Home, End | The first or the last day of the week |
| Page Up, Page Down | The same day a month before or after, or that month's last day when it has no such day |

- **Where the platform's day picker shows** in its place, on iOS where the host has one (`HostAbilities::day_pickers`),
  the view draws and describes nothing and holds no text input, and the kit tells a leaf under it that holds its own
  that it stopped (`ViewsSeen::text_input_under_overlay`), so no opener asks which shows. While it is open it is modal,
  as a dialog the platform shows is (`docs/design/host-contract.md`, "Day pickers the platform shows").
- **The panel** holds the calendar, then 12, then Cancel and Set as a dialog's buttons. It has the menu's fill,
  hairline, shadow and corners of radius 14, with 12 between its edge and what it holds, and is 220 / 304 wide. It opens from a control and is placed as a menu is. It dims nothing. Like a menu it is offered
  every key while it shows without taking the focus, with a dialog's keys and the calendar's; a press outside it is
  taken and cancels it. It comes and goes as a menu does.
- **Described** as a `Calendar` labelled by what the day is for, with its days as `Day`s, each labelled in full, the
  chosen one `Marked` and today `On`, and its two buttons.

The month and year are the calendar's value, as "November 2026", which a script reads. `CalendarDay` converts to and
from days since the Unix epoch. The kit works out the days of a month and their weekdays itself, by the Gregorian
calendar, and holds no clock and no time zone: its user says which day is today.

## Animation

One system moves everything that moves on the tree (#345), designed for this app and for busier ones built on the kit
later, such as an audio workstation's meters and playhead. It stands on three things the spec gives: a view's group
numbers are a derived value apart from its drawing, the frame's time is a reactive value only a moving view reads, and
a running animation declares a layer.

- **An animated value**, `animated(name, goal, rests_within)`, is a value that moves toward a goal over the frame's
  time. Its goal is a property of a `Goal`: the place to go to and the `Motion` to get there by, both plain values, so
  a screen keeps its goals in its model and the model changes only in `apply`. It is made during set-up in its
  component's scope, its handle, `Animated`, is `Copy`, and it is read as a property of an `f64` by anything that
  reads one: a group's numbers through the animation view, or a view's drawing through `draw_from`, so a meter's
  level or a playhead's place uses it as a group's offset does. Driving a group's numbers is the usual case, and draws
  nothing again; driving a drawing draws that view again in each frame and no other.
- **It is pulled, not pushed.** The value is a derived value of the kit's that reads its goal, the frame's time and
  whether a gesture holds it. It keeps the move it is making, worked out in closed form from where and when it
  started, so the same times give the same places and no step size matters. Nothing adds an effect to the graph: a
  new goal is seen when the value is next read, when the kit lays the tree out after the event that set it or at the
  next frame, and the move starts at the time of that event or frame. The frame's time changes only with a frame, so
  the kit notes each event's time beside it, untracked, for a move to start at.
- **How it moves**, `Motion`, is one of four:
  - `Motion::Eased(Ease)`, an eased move over a set time by an `Easing`;
  - `Motion::Spring(SpringTimes)`, a damped spring of mass 1 given by the time one swing takes undamped and how
    damped it is: below critical damping it swings past its goal, at it and above it, it
    creeps there. The kit's spring is the theme's `panel_spring`,
    the sidebars' own: a swing of 320 ms at 85 hundredths of critical damping, which comes within a pixel of a move
    of 200 in about 0.4 s and passes its end by about half a hundredth of the distance;
  - `Motion::Coast(CoastTimes)`, a coast that slows down from a starting speed, by a time constant: its distance left
    shrinks to a share 1/e of itself in each time constant, as a fling on a platform's scroller does. A coast always
    ends at its goal; `CoastTimes::resting_place(place, speed)` says where a coast from that place at that speed comes
    to rest, so a screen that sets that as the goal gets a coast that keeps the finger's speed, and any other goal
    starts the coast at the speed that brings it there. The kit's coast is the theme's `coast`, a time constant of
    325 ms, between the platforms' scrollers' normal and fast slowing down;
  - `Motion::Settle(SettleSpring)` (#336, #946), a spring given by its frequency a second and how damped it is, below
    critical damping, that keeps the speed the value has toward its goal and stops as it first reaches its goal, so it
    never passes it and is there sooner the faster it sets off: the strip's settle (`docs/design/sidebars.md`, "The
    iPhone: a strip of three");
  - `Motion::Paced(Ease)` (#337), an eased move at a set pace: a move of a whole unit takes the ease's time, and a
    shorter one the share of it that its distance is of a unit, so a fade turned back goes back from where it was over
    its share of the time; and `Motion::SpringFromRest(Spring)` (#337), a spring that starts still from where the
    value is and is cut off at its goal at the spring's settle time, as Core Animation's springs are given. Both start
    still whatever speed the value had, an exception to "Interrupting" below, since the bar they move follows
    the platforms' menus, which start so (`docs/design/toolbar.md`, "How it comes and goes");
  - `Motion::EasedFromRest(Ease)` (#617), an eased move over its whole time, whatever its distance, that starts still
    too, for a segmented control's raised fill, which turned on mid slide eases out afresh from where it is
    (`docs/design/toolbar.md`, "The headings' raised fill slides");
- **Interrupting.** A new goal, given while the value moves, starts a new move from where the value is at that frame's
  time and at the speed it has then: nothing jumps and nothing starts again from the beginning. A spring takes the speed
  as its own. A coast is one exception: its speed is the one that brings it to its goal, so it keeps the value's speed
  only when its goal is `CoastTimes::resting_place` of the value's place and speed, as a release sets it, and otherwise
  changes the speed at once; a coast's goal is where a fling ends, which a coast keeping a speed of its own would miss.
  A settle is the other: it starts from rest when the value moved away from the new goal, so that it never goes further
  away first (#946). An eased move adds to its easing a term of `s(1-s)²` of its share of time, scaled so that it starts
  at the speed the value has and still ends at its goal at rest; from rest it starts as its easing does.
- **Still.** A value rests once its move is over: an eased move at its end, a spring once its distance and its speed are
  both within `rests_within`, worked out ahead from the spring's envelope, and a coast once its distance and its speed
  are, a settle as it first reaches its goal, however fast it then moves, and any move a minute after it began at the
  latest, so that an undamped spring stops. It rests exactly at its goal. A value at rest reads only its goal and
  whether it is held, not the frame's time, so it costs nothing until its goal changes. A value is in one of three
  states, `Still`, `Held` and `Moving`.
- **Frames.** A view that reads an animated value through `draw_from`, `fill_from` or `group_numbers_from`, or holds
  one through `drag` or `glides`, keeps it, and after each frame the kit asks
  the host for another while any value a mounted view keeps is moving. Only the `Animated` itself, passed as the
  property, is kept: a derived value made from one, such as a playhead's place times a scale, asks for no frames, so a
  view reads the `Animated` and works the rest out in its drawing or its numbers (`docs/not-yet.md`). A held value asks for none: the gesture's own
  events bring the frames.
- **A gesture drives it.** `View::drag(value, axis, release)` makes the view a handle for a drag along `DragAxis::X` or
  `DragAxis::Y`. A press of the pointer on it, a mouse's or a finger's, holds the value where it shows; while the
  pointer is down, each move sets the value directly, to where it was held plus how far the pointer moved along the
  axis, however its goal reads. On release the kit sends `release(DragRelease { place, speed })`, the speed being the
  pointer's over the last 100 ms of its moves, by when the app was told of them (`docs/not-yet.md`); the app's `apply`
  sets the goal, such as the nearest resting place with a spring or a coast's resting place, and the value carries on
  from the place and at the speed it was let go with. One route serves the strip's pan, a sheet's drag and, later, a
  pinch, whose scale is a value along no axis (`docs/not-yet.md`). A rest slows a flick only while the move before it
  lies within those last 100 ms. When the first and the last move of the last 100 ms lie less than 12 ms, or less than a
  pixel along the axis, from each other, the speed is measured from the last move before them, a rest included, so that
  a pixel's shift as a finger lifts is no flick, and a pointer that made a single move has a speed. When the whole drag
  lies within the last 100 ms, neither limit applies, and the speed is measured from its beginning. A value held when
  its handle goes away, or when its pointer lifts under a modal overlay, is let go still, toward its goal, and nothing
  is sent.
- **A handle that waits** (#811), `drag_once_moved` inside the kit, leaves a press to the views under the pointer until
  it has moved `FINGER_DRAG_DISTANCE`, 10: more along the axis than across, the drag cancels what the press began and
  holds the value; otherwise it is given up until the next press. It takes the value no lower than a least place, and
  its release may send no action, so that the value goes back to the goal it has, at the pointer's speed.
- **A scroll view that hands a pull on** (#812), `drag_once_pulled_from_start` inside the kit, is a handle for a finger
  that finds its content at the start and moves it back from there, while a condition its user gives holds. What such a
  drag does is decided once, at its beginning; any other drag scrolls. The value goes no lower than 0.
  - **Where the app makes the scrolling** it waits as `drag_once_moved` does, and holds the value only for a finger that
    went back along the axis. Holding it cancels what the finger began, the kit scroller's own drag included.
  - **On a host that owns its scrollers** the platform's pan takes the finger, whose touch reaches the app as
    `Cancel`, so the value follows the scroller instead (`node/scroller_pull.rs`). A drag that finds the offset at 0
    and whose first move away from there takes it below 0 holds the value, moved on by how far the offset went back.
    Each `Dragging` move carries it on, and the first move in another motion lets it go, as the pull for a new note is
    read. The content is drawn no further back than its start while the pull lasts and while the scroller bounces back
    after it, and the app sends no `SetScroller` for it. A pull that turns and takes the offset past 0 scrolls the
    content, with the value at 0, since the platform's scroller moves on there; where the app makes the scrolling the
    content stays at its start. A drag that catches the scroller on its way back from a pull carries on from there,
    either way.
  - **What takes a pointer's drag takes the pull.** No pull begins under an open modal overlay, such as a dialog, nor
    while another drag is held or waits for its pointer to move, such as another finger's on the header; the content
    then bounces as any scroll view's does, but where the drag caught the scroller on its way back from a pull it
    stays at its start, so that it does not jump. It stays there too where the scroll view hands on no pull any more,
    as when the panel started to float while the scroller bounced. A pull under way as a modal overlay opens is let go
    still at the scroller's next move, sending nothing, and the rest of that drag moves nothing back, also once the
    overlay has closed.
  - The offset is the platform's, which resists a pull past an end, so the value goes less far, and less fast, than the
    finger (`docs/not-yet.md`).
- **The animation view**, `animation(value, numbers, content)`, holds its content and moves, scales, turns or fades
  its group by the numbers a plain function gives of the value. While the value is held or moving it declares a layer
  of the kind `Animation`, through the one function that declares a layer, given a derived value of whether it runs,
  and at rest it declares none, so its content draws
  into its parent's layer again. The layer's coming and going is a derived value whose stamp the layer around it notes,
  so the layer around it takes a new content number when it does, and the item check does not compare views that
  moved between layers. `animation_with(value, with, numbers, content)` (#337) is the same view whose numbers a plain
  function gives of the value and of a property's value, such as the point a bar grows from.
- **A bar's coming and going** (#337), `bar_coming(name)`, is a `BarComing`: an animated value of how far a bar of
  controls has come, from 0 for gone to 1 for come wholly, with its goal, which its user moves with `show(shown,
  BarMotion)` and puts back to gone at once with `start_afresh`. A fade moves it by `Motion::Paced`, which runs its
  whole time out, its last few milliseconds drawn at no opacity, as `BarAppearance`'s fade does; a grow moves it by
  `Motion::SpringFromRest`, its shrink cut off at the first millisecond from which it draws at no opacity. Either way
  a gone bar at rest is still and asks for no frames. A move keeps the motion it started with until it rests, while
  its look takes the motion of the frame, which differ only when the pointer changes kind mid move, from a fade to a
  grow, and then for that one move. `bar_group_numbers` turns it into an animation view's opacity and scaling. The
  toolbar's fade and grow use it (`docs/design/toolbar.md`, "The toolbar's views").
- **A change of size or layout** is laid out at its end state at once. A view that grows or shrinks is drawn again
  once, at its new size, as any change of size draws it, and its size is not animated: a scale of its group would
  stretch its content, and laying it out at each size on the way is the case put off below, so the views after it
  glide while it takes its new size at once. A view that moves because layout changed, such as the views
  after one that grew, glides there by its group's offset alone, with `View::glides(motion)`: the kit keeps where the
  layout put it as a value of its own, two animated values follow it, and the group is offset by the difference, so
  the view starts where it was and moves to where it is laid out, drawing nothing again, and declares an
  `Animation` layer while it glides. A view whose content truly must be laid out at each size on the way, such as a
  panel whose words wrap again as it widens, would need a style length read from an animated value, laid out and
  drawn again with everything after it in each frame; no view of this phase needs one, so it is not built
  (`docs/not-yet.md`), and a view built so says so in its own description. A bar of controls growing in or
  shrinking away with a finger is the one scale of a group: it copies iOS's edit menu, which grows as one picture,
  its words stretched with it, from a fifth of its size about the point it grows from, and its layout does not
  change as it grows.
- **One view becoming another**, such as a row opening into a screen: the row and the screen are two views, each its
  own layer, and the change is two animation views on one value from 0 to 1, the row's group scaled and moved from its
  own rectangle to the screen's and faded out, the screen's from the row's rectangle to its own and faded in, with
  both laid out at their end states, so nothing is drawn again while it runs. No screen of this phase needs it, so it
  is not built (`docs/not-yet.md`).
- **Reduced motion.** The platform's setting is not read in this phase (`docs/open-questions/0016-reduced-motion.md`).
- **Several apps on one thread** each set the frame's time the animated values they set up read, and the time of the
  event or frame being handled, before their set-up and each event and frame.

As built (#345): `interface-kit` has `Motion`, `Goal`, `CoastTimes`, `Animated`, `DragAxis` and
`DragRelease`, the function `animated`, the builder `animation` and the properties `drag` and `glides`, and `Property`
gains the animated value it reads, if any, through which a view keeps it. A script reads the layer groups of the
frame's display list with `expect layer groups covering`. `ControlsApp`'s page `animation` has a
box for each kind of move, pressed or dragged, a meter driven by an animated value, and a panel that grows over a box
that glides.

### What the kit moves

What the kit moves of itself, with the curve the theme gives it:

| What moves | How |
|---|---|
| A sidebar opening and closing (`Theme::panel_spring`) | `SpringValue`, response 320 ms, damped to 85%, still within half a pixel |
| A swiped row going back (`Theme::row_return_spring`) | `SpringValue`, response 300 ms, damped to 80%, still within a tenth of a pixel |
| A menu and the calendar's panel coming and going | `Theme::bar_motion`, as the toolbar |
| A dialog and its scrim, and a floating panel | `Theme::control_fade`: 150 ms in, 200 ms out, at one speed |
| A list revealing a row (`Theme::list_reveal_millis`) | `Eased`, 180 ms, `CubicOut` |
| A list's row gliding into its place from one pitch below (`View::glided_row`, #135) | `Eased`, 180 ms, `CubicOut` |

The menu and the calendar's panel time their coming and going by the clock rather than on an animated value
(`docs/not-yet.md`, "One bar timing"). `Eased` is a number on its way to a goal by an `Easing`, `Linear`, `CubicOut` or
`CubicInOut` (slow, fast, slow, as 4t³ in the first half and 1 − (−2t + 2)³ ⁄ 2 in the second), and `SpringValue` one
that follows its goal on a damped spring of mass 1 and keeps its speed when the goal changes. Both are worked out in
closed form from the time of the frame about to be drawn, for what holds no animated value.

## The theme

Every label's type is in the platform's own font, `FontFamily::System`, which is Inter on Linux and wherever the host
names no font (`docs/design/settings.md`, "The platform's font"): `draw_labels_in_system_font` names its files to the
kit.

Every size, colour and time above is a field of `Theme` or of its `ControlSizes`, with the rest of the kit's
(`crates/interface-kit/src/theme.rs`), but for the distances and times of gestures, such as a row's swipe, which sit
beside the code that reads them. The sizes are named for what they measure, such as `list_row_height`,
`menu_item_height`, `text_field_height`, `dialog_width` and `calendar_day_size`, each with the two values written
above. The types are `ParagraphStyle`s: `list_first_line`, `list_second_line`, `menu_item`, `menu_second_line`,
`text_field`, `dialog_title`, `dialog_message`, `problem_line`, `calendar_header`, `calendar_weekday` and
`calendar_day`.

The colours of the panels and fields, with the ink and the paper those of the toolbar's theme:

| Colour | Light | Dark | Used for |
|---|---|---|---|
| `panel_fill` | 255, 254, 252 | 28, 27, 24 | A menu, a dialog and the calendar's panel: the paper, opaque |
| `marked_row_fill` | 248, 247, 245 | 22, 21, 19 | A list's marked row: about halfway between the paper and `menu_highlight_fill`, opaque |
| `floating_control_fill` | the row's fill, at 98% in place of 92% | the same | A floating control, wherever it lies: those over a sidebar's foot, the note list filter button on a phone's strip and the settings sheet's Done, and a `Capsule` text field |
| `list_row_outline` | 55, 52, 44 | 240, 239, 236 | The line around the list row a menu was opened on, opaque: the ink in the light, near white in the dark |
| `secondary_ink` | the ink at 50% | the ink at 50% | A second line, a placeholder, a message, weekdays, a picture that is not pressed |
| `destructive` | 201, 52, 37 | 255, 105, 97 | A destructive item's label, a destructive button's fill, a problem line, a swipe past its threshold |
| `on_destructive` | 255, 255, 255 | 28, 27, 24 | The word on a destructive button |
| `form_control_track` | 118, 118, 128 at 12% | 118, 118, 128 at 24% | The background of a form's segmented control, ours, and of a slider: that of iOS's segmented control, on every platform (#1235) |
| `form_control_fill` | 255, 255, 255 | 235, 235, 245 at 30% | Over that track, a form's chosen segment: iOS's chosen segment, on every platform. The toolbar's headings keep `segment_track` and `segment_on_fill` |
| `slider_fill` | 118, 118, 128 at 18% | `form_control_fill` | Over that track, a slider's filled part, on every platform (#1242) |
| `field_fill` | 241, 240, 237 | 43, 41, 38 | A `Rounded` text field: the ink mixed into the paper at 7%, opaque, in the dark a fixed value close to that mix |
| `text_selection` | 199, 220, 250 | 42, 70, 110 | Selected text in a field, the notebook view's own selection colour |
| `scrim` | black at 20% | black at 20% | Behind a dialog |
| `panel_shadow` | black at 20% | black at 36% | A dialog's shadow |

The hairline of a panel and a field is `row_edge`, the shadow of a menu and a `Capsule` field is the row's, and
`menu_highlight_fill`, `on_fill`, `held_fill`, `focus_ring`, `ink` and `disabled_ink` are used as they are. No control
blurs what is behind it (`docs/not-yet.md`, "A blur behind the toolbar").

The list's and the menu's type is the theme's and does not follow the text size a person chooses for the notebook
view (`docs/not-yet.md`).

## The checks on the test host

- Every script runs under the check for missed reads: every derived value worked out again, every leaf measured
  again, since a leaf's measured size is a derived value, and for each layer group whose content number did not
  change, each view inside it compared with the last frame's. A frame with two layer groups of one key fails.
- Scripts can say which views were drawn again for the last frame: `expect drawn again <view>, <view> ...` and
  `expect nothing drawn again`, and what the layer groups of its display list cover: `expect layer groups covering`.
- As built (#327): a script on a page of controls turns the check switch on, and the kit's app works out every derived
  value again after each frame, panicking with the missed read, which fails the script. Since #331 the scripts of the
  notebook run with it on too, now that `NotebookApp` runs on the kit's app. A script's time limit on a derived value
  reads a stopped clock, which stays over the test host's offer of the time a thread itself has worked, so a slow
  machine fails no script; the limit is tested in `reactive-values`.
- As built (#329): with the check switch on, before the derived values are worked out again, the kit fails a frame
  whose display list holds two layer groups of one key, and runs the item check: for each view that shows in a layer
  whose content number is the last frame's, its items, drawn again, and its place in the layer must equal the last
  frame's, or the frame fails naming the view and its layer. Drawing the items again, not reading the kept ones, is
  what lets the check catch a drawing that changed with nothing it read changing.
- Each view of a branch the frame left out (#668) has its items compared the same way, whatever its layer's content
  number; its place is the one kept from its last visit, which the check cannot tell from a new one. What such a
  view's layout reads is worked out again too, so that the check for missed reads takes it as it does the rest (#675).
- `expect drawn again` reads a record the kit keeps of which views' drawings ran for the last frame. It is the one
  record a script reads that no frame shows, since a view drawn again into the same display list looks the same.

## How a screen is written

```rust
pub fn note_row(note: NoteKey, data: Reactive<RowData>, marked_note: Reactive<Option<NoteKey>>) -> View<Action> {
    let marked = derived("row marked", move || marked_note.get() == Some(note));
    column((
        text(TITLE, data.map(|row| row.title.clone())),
        text(BODY, data.map(|row| row.second_line.clone())),
    ))
    .named("note row")
    .fill_from(marked, row_fill)
    .on_press(Action::Mark(note))
}
```

A screen reads values and returns views. It clones no handle, and nothing in it tells a view to draw again.

## Options weighed

- **The focus as a field of the interface model.** It would make every focus move an action. The interface model's
  crate sits beside the kit and cannot name a `ControlId`, and no rule about content reads which button has the
  focus; the one fact a rule reads, whether the notebook view has it, is in the model.
- **A menu takes the focus**, as the Solid rewrite's did. Then opening a menu from a phone's toolbar would stop text
  input and drop the keyboard, and every way a menu closes would have to give the focus back.
- **Tab leaves the notebook view.** Tab indents there, and a person who writes lists presses it often.
- **A hidden platform text field for the kit's field.** ADR 0007 rejected it for the notebook view, and the field is
  on the same path so that an input method works in it as in a note.
- **The calendar in a dialog.** Under a mouse a dimmed window for a day's choice is heavier than the choice is. With a
  finger the kit had one until the iPhone showed its platform's own calendar (#1152), and no other host has a finger.
- **Roles and labels only on what a script presses.** Cheaper now, but a screen reader needs every control, and
  the first one left out would be found only then.
- **The Solid rewrite's sizes for the menu and the dialog under a mouse** (items 36 tall, a dialog 340 wide with a
  title at 18). They were sized for a browser on any device; under a mouse the toolbar's buttons are 26, and a menu
  item follows them.
