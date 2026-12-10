# The kit's views and components

How the interface kit is built from Phase 3.2 on (spec #308, ADR 0021): a tree of views kept between frames, set up by
plain functions on an arena of reactive values. It is written before the code, in the phase's first ticket (#324), and
replaces `docs/design/controls.md`, which describes today's controls until they are deleted (#342). The parts of
`controls.md` that stay true, such as roles and labels, the focus's keys, the list, the menu, the text field, the
dialog, the calendar, the animation and the theme, move here, rewritten for views, in the ticket that builds each view.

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
read, and the check fails screen code that calls it too, as it does `set_up_in_scope_for_kit` ("Scopes").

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
  not timed. The limit is 4 ms, in one place in `graph.rs`, until #334 sets it from a measurement of the debug build,
  of the time a thread itself has worked (#542), not the clock on the wall, so a run the system puts aside on a loaded
  machine, or one that waits, is not held to it. `host-shared` reads that time from the thread's processor clock, and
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
- **A property** takes a value, a handle, or a handle with a plain function of its value. **An event** takes the
  action as a value, such as `Action::Mark(note)`, or a plain function of the event's data, such as
  `Action::SearchEdited`. A capturing closure is written only for a derived value or a worker value.
- **The tree is generic over the app's action type, which must be `Send`**, so no handle can travel in an action.
  The kit knows no Notebook action, and the model changes only in `apply` (ADR 0014).
- **A component** is set up by `component(name, props, set_up)`: a plain `fn` given `Copy` props, run once in a scope
  of its own that is dropped with its view. It captures nothing and returns only a view, so it reaches outside only
  through its props. A service it needs, such as a worker value that reads the library, comes in its props as a
  handle. A helper that makes values in its caller's scope and returns their handles is allowed, since it runs in
  that scope.
- **What is built** (#327): the builders `column`, `row`, `text`, `button`, `leaf`, `component`, `shown_when` and
  `wrapped`, and the properties `named`, `style`, `draw`, `draw_from`, `fill_from`, `on_press` and `hit_kind`; #328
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
  of its items opens; of those open, the last in the order the view declares them lies on top, and only its first leaf
  is offered events. The kit offers it pointers, keys, scrolls, text commands and the platform's edit menu and paste
  control; any other event, such as a menu bar item chosen, a drag of the platform's selection handles or the keyboard's
  caret floating, goes past it to what is under it (`docs/not-yet.md`). A menu or a calendar passes on what it does not
  take, such as Backspace or a paste, so the views and the shell under it may act on it (`docs/not-yet.md`). A dialog is
  modal: of the events it is offered, it hands back to the host only a key that types text, for the host's text input,
  and nothing under it sees any of them. A view whose control another view describes through `describe_from` names that
  control with `describe_in`, and its overlays are described inside it; a view that describes itself, such as the
  info sidebar's Note Actions button since #565, has its overlays described inside its own control. While an overlay
  takes the pointer, the views under it still follow where the pointer is for hovering. An overlay opened inside
  another overlay is not laid out (`docs/not-yet.md`).
- Notebook's menus, dialogs and calendar are such overlays (#339): the notebook switcher's menu and its notebook
  dialogs over the switcher, the note order menu and Delete All over the note order button, a row's menu and its
  Delete dialogs over the row, and the note actions menu, the written day's calendar or its dialog, and Delete Note's
  dialog over the Note Actions button of the note's header. The shell keeps which one is open, and forgets it once its
  opener no longer shows: the notes sidebar hides, the row leaves the list, the header leaves the view.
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
shared by the rule above: New Note, from the notebook view's control and its key as well as the sidebar's button, and Show
Recently Deleted empty it, the found word's mark in the notebook view goes when it changes, and the root's search
reads it. Nothing else in the interface model belongs to the sidebar alone today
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
services ids from 2³² up, leaving the lower ones to the wrapped controls, and keeps which leaf asked and where it was
then: a reply to one of its ids goes to that leaf, if it is still mounted, with a context at that place, and is taken
whether or not it is; a reply to a service a leaf drained goes as the paragraph on the platform's events below says; any
other host event goes on to the wrapped controls, the views and the app's
`other_events`.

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

A leaf follows the kit's keyboard focus as a wrapped control does (#569). One that says it follows the views
(`follows_views`) is told through `follow_views` what the views describe and where the kit's focus is, the same
`ViewsSeen` a wrapped control is told, at the same times: after each event and before each frame. It asks the kit to
move the focus through `take_focus_request`, taken and applied as a wrapped control's request is, with the leaves' and
the wrapped controls' requests in one take in tree order, so the last usable one wins. The rule does not ask where the
leaf's description is: a leaf whose control is a view around it, as the notebook view's column is around its component,
reads whether the focus is on that view's control and asks to move the focus there by that control's id. The kit tells
the followers only while the tree holds a wrapped control or a leaf that follows the views, since telling them
describes the tree. Only the tree's leaves follow the views: a leaf of an overlay is neither told nor asked
(`docs/not-yet.md`).

The platform's editing events and the menu bar's choices reach the leaf outside the overlays that the kit lends the
host's text input (#569): the focused leaf that holds a text input document, else the first leaf that holds its own
text input (`holds_own_text_input`), as "Text input" says, even while an overlay holds the text input. An open overlay's
first leaf is offered the edit menu wanted and the paste control pressed first, and a dialog settles them; every kind
an overlay did not settle is offered to the wrapped controls in turn, since these events carry no point, until one
settles it, used or not; only while none settled it does it go to that leaf through `platform_event`: the edit menu
wanted, the platform's selection drag started and ended, the keyboard caret float started and ended, the paste control
pressed and a menu bar item chosen. The leaf says whether it used each, and what it ignores goes on to `other_events`;
the notebook view's leaf ignores every menu bar item chosen, which the app's `other_events` take ("The notebook view's
leaf").
The rule follows the text input because each of these events is about the text the host edits, and the menu bar's
choices, such as Bold or Paste, act on it too; it skips the overlays so that a menu bar's choice, a selection drag and
the caret float go past a dialog, with a field or without, as `docs/not-yet.md` says. A leaf of the tree that puts a
service on the requests it drains (`drain_requests`), with an id of its own below the kit's, takes the reply through
`reply_to_drained`; the kit keeps which leaf drained each service until the reply comes or the leaf is gone, and a reply
the leaf ignores, or whose leaf is gone, goes on to the wrapped controls and `other_events`. A leaf that neither is lent
the text input nor would be but for an overlay gets none of these events, so a menu bar choice that must act whatever
the focus, such as New Note, belongs in the app's `other_events`. Following the views, asking to move the focus and
taking these events do not depend on the leaf being shown: a hidden leaf that follows the views is told and asked as a
shown one is.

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
the middle pane, named `strip bottom fade`, so a pan moves it with the pane and draws it again no more; the fade under a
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
shell. The menu bar's choices, New Note and showing or hiding each sidebar, act whatever the focus, and the leaf gets
none while a kit text field has it, so they go to the app's `other_events` and not to the leaf. It takes the notebook
view's keys and text commands as the leaf inside the focused view (#575), so a text command with the focus on another
control, such as the note list, no longer acts on the notebook view. A key for an action that applies wherever the focus
is, such as New Note's, that no view took goes with the focus off the notebook view to the app's `other_events` too, so
it acts with the focus on a sidebar or the search field.
It takes the notebook view's scroll through `scroll`, a scroll whose point lies in its rectangle that no view over it
took (#571), moving the point back into the app area as it does for a hit kind. The shell offers it to the toolbar's row
first, which keeps it while the row scrolls, then to the notebook view's scroll view, which hides the toolbar, rests the
chrome, follows storage and moves the scroller, and what that leaves goes to the side panels' `SidePanelsPlace` as the sideways swipe. The leaf
does not cover the whole app area: on the strip it lies in the middle pane, and at the root its group offset moves it up
by the part of a point the host's scroller lies past a whole one, leaving that thin a band along the bottom. So a leaf
of the whole app area under it, `scroll around the notebook view`, takes for the notebook view's scroll a scroll that no
view over it took: one over a sidebar pane of the strip or in that band. At the root the notebook view's leaf is offered
a scroll in its rectangle before `scroll around the notebook view` and always takes that, so the notebook view's leaf,
not the leaf around it, takes a scroll over a desktop sidebar that the sidebar's views leave. The kit's scroll views are
offered a scroll before these leaves; a wheel and a gesture's start test a scroll view's region, so none of them takes a
scroll over the notebook view, and where the app scrolls its own views a gesture a sidebar's list took stays with the
list to its end even once its later events lie over the notebook view.
It takes a mouse's primary press through `pointer` (#576), with the new note control's press and the list drag's, since
it says it takes the pointer (`Leaf::takes_pointer`): the kit offers it a primary press on its rectangle that no view
over it takes, and once it uses the press every pointer event of the primary button up to and including the release or a
cancel, so a selection drag that leaves the notebook view, or scrolls it past the viewport, stays with it. It takes the
secondary press the same way, which shows the toolbar and gives it the focus over note text (#577), but only the press:
once it used one, the views hold the pointer, so the moves with the secondary button held and its release reach nothing,
and show no pointer shape. The kit offers a secondary press only to a leaf that takes the pointer, never to one that
only takes the focus, such as a text field's, and none while a press of a view, a row or a leaf, or a drag, is held: a
right click then shows no toolbar and moves no focus, though its release ends a row's hold and a view's held press, and
during a view's drag the drag keeps it. Only a primary or a secondary press on note text gives the notebook view the
focus; another button's press, such as the middle one, moves none. A leaf that takes the pointer says itself whether it
used a press, so a press it does not use, as where the platform runs the selection gestures, is ignored. A finger's or a
pen's press reaches it the same way (#578), with the toolbar hidden by a finger's press, the new note control's and the
list drag's, and the tap in the margin, which the leaf uses so that its lift reaches it; the kit's hold of a leaf is of
the pointer that pressed, so another finger's moves and lift do not reach the leaf. Another finger's press that reaches
something else, such as a sidebar's row, but no view that follows the pointer, ends the hold with a cancel to the leaf,
so a lifted list item goes back; one on the leaf is given to it with no cancel, and the shell drops the list drag or the
tap in the margin for it itself, and it takes the hold if the leaf uses it. The strip's panes are offered a finger's
press before the leaf, so a finger that pans the strip from the notebook view still pans it, and the pan's start cancels
the leaf's hold, of that finger or another, so the tap in the margin places no caret. `scroll around the notebook view`
takes the pointer too, for a press in the band along the bottom, which no view takes; the strip's sidebar panes take the
pointer themselves. A mouse's move without a press reaches the leaf that takes the pointer under it, passing over the
views that follow the pointer with every view inside them, such as the toolbar's input and a sidebar's edge, and a leave
reaches that leaf when a later move goes off it or a wrapped control takes it, or the mouse leaves the window or is
cancelled (#579); a move no hold takes counts, so the moves after a press nothing holds hover too, as with the middle
button held or after a primary press the leaf did not use, since the kit knows a button only through what holds its
press (#582). So the notebook view's leaf, or `scroll around the notebook view` in the band, shapes the pointer, shows
the toolbar for the move, hovers and fades the new note control and shows the list marker's grab, and where the notebook
view lies under a sidebar's edge at the root it shows the edge's resize shape and holds the toolbar back. While a leaf
holds any pointer, or a view or a row holds the mouse's press, no such move reaches a leaf, nor a leave, and the hover
stays as it was, so a mouse moved over the notebook view or a desktop sidebar during a finger's hold of the notebook
view, or while a sidebar's row holds its press, reaches nothing and shapes no pointer.
Each desktop sidebar's view and each sidebar's button follow the pointer (#573), so the hover passes over them to the
notebook view's leaf under them, which shapes the pointer and shows the toolbar there as over the notebook view, and
holds the toolbar back over a sidebar's edge. A desktop sidebar's view takes a primary press where its contents leave it
bare and holds it until the button lifts, so a drag begun there hovers nothing it passes over. A primary press that any
view following the pointer takes, the toolbar's and a sidebar's edge's among them, hides the focus ring as any press
does. The root's news of every pointer, which the kit sends before any view takes the event and the shell applies after
the views and the leaf have taken it, hides the toolbar for a finger's press over any sidebar, desktop or on the strip,
whichever view takes it, a row that holds it shared among them, as for one on the notebook view, but for a press on the
toolbar where it floats over a sidebar; a mouse's or a pen's press over a sidebar does nothing. Over a sidebar pane of
the strip, where no leaf lies, that news also shapes the pointer and shows the toolbar for a mouse's enter or move with
no mouse button held, so that news hovers nothing while any mouse button is held, as when a press a row or the toolbar
holds passes over a pane (#580). A mouse's leave of the window, and its cancel with no hold on, reach each part of the
shell once: the leave the kit gives the hovered leaf clears the new note control's hover, and the root's news of every
pointer fades the chrome for the leave; a mouse that leaves from over a sidebar pane of the strip, where no leaf lies,
left the leaf when it moved onto the pane, so there is nothing hovered left to clear. A leave leaves the pointer's shape
as it was, which the next move over the app area sets again. For a mouse's cancel with no mouse button held, the root's
news of every pointer ends a selection still going, while when a leaf holds the pointer it is given the cancel itself
(#581); the shell does not remember the selection's note for a cancel with no hold on, which changes no selection. A
press of another button than the primary and the secondary, and a release of any button with no hold on, as the
secondary's after a press no view used or the primary's after a press the leaf did not use, reach nothing and answer the
host `Ignored` (#582). The root's news of every pointer ends a selection still going for a mouse's primary release,
which matters only for a hold the kit dropped with no cancel to the leaf, as when an open overlay takes an event of the
held pointer. So a right click during the leaf's hold of the primary press reaches nothing, its release too, and leaves
the drag to the primary button. Nothing of the notebook is wrapped: the wrapped screen `notebook view screen`, the last
of today's screens, took nothing once #584 moved its last input, and #573 removed it from the root. A finger's drag over
the toolbar's row, where the app scrolls its own views, goes to the toolbar's views, which lie over the notebook view
and, while its more menu is closed, offer it to the row's scroll view before its controls. The row's scroll view hears
only the presses the toolbar's views take, so a second finger's press over the notebook view leaves a first finger's
drag on the row going. A host scroller's moves, with the new note pull that follows the notebook view's scroller, go to
the app's other events, which offer them to the toolbar row's scroll view and then the notebook view's scroller (#583);
a script sees one applied as the app's own action, `expect actions applied`. The notebook view describes itself since
#568: a column named `notebook view` around its component, whose name is the shell's `NOTEBOOK_VIEW`, is described as a
text area labelled "Notebook" at its own place. The column is a view of its own because a component adds none, so a
description on the component would sit on the leaf's node and move with the group offset the leaf takes from the
scroller's fraction, half a point at a scale of 2 on the Mac. At the root that is the app area. On the strip it is the
middle pane's place, in tree order after the notes sidebar's pane, because a described view is described where it is
laid out and in the tree's order, as the strip's sidebar panes are (#564). Unlike those panes it is not described only
where it shows: with the notes sidebar open across a phone's strip it is described wholly off the screen's right edge,
so that it stays a control the kit's focus rests on and returns to, as the control the focus starts on. It is described
from the start, before the library opens and while a notebook switch or a change of text size has no notebook open, and
the kit's focus starts on it then. The new note control's description is the shell's, stamped into a value its own view,
`new note control`, describes from, after the notebook view's at the root, and that view takes its keys (#528). The info
sidebar's views describe its headers themselves since #565. The column is marked `focused_at_start` and
`described_focused_with_window`, so the kit's focus starts on the notebook view, and the notebook view is described
focused only while the window has the keyboard's focus too. The shell keeps no focus of its own (#526): the kit offers
its leaf a key only while the kit's focus is on the notebook view, after the focus's own keys, and the shell leaves
Ctrl+Tab to the kit. As the kit's focus moves onto or off the notebook view, the shell focuses or unfocuses the notebook
view in its model and starts or stops its text input, or hands it to the search field. A press on note text, Escape in
search, search text changed outside the field and the New Notebook dialog's answer ask the kit to move the focus through
the leaf's `take_focus_request`, as search opening asks for its field. A dialog opening asks for nothing: the dialog is
an overlay that draws its own focus and holds the text input for its field, while the kit's focus stays on the control
that opened it (`docs/not-yet.md`, "Dialogs and an app of views alone moving the keyboard's focus"). A raise of the
keyboard asked while the shell's request for the notebook view is asked or under way is sent once its text input starts.
The kit's `FocusRequestWithRaise` holds the request with its raise (#551): an ask for another control drops the raise,
and the first views after the take that describe the notebook view settle it, raising the keyboard only when they show
the focus there.

## The node

The kit keeps a node for each mounted view: its laid-out rectangle; whether it is hovered and focused, as reactive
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

## Events and the focus

- A pointer is routed by hit testing down the tree, the topmost view that takes it first; a scroll likewise. A key goes
  to the leaves inside the focused view, then to the focused view, then up through its parents, then to the app's
  actions that apply wherever the focus is. An open menu or dialog is offered everything first: the topmost open
  overlay's leaf takes each pointer, key, text command and scroll before any view or wrapped control, and one it takes
  lets go of what held the pointer under it.
- The focus follows today's rules (`docs/design/controls.md`, "The keyboard's focus"), with the focus order read
  from the tree. The kit draws the focus ring.
- `App::hit_kind` is answered by hit testing the tree, each view saying what kind it is, with the background as the
  default.
- As built (#328): `KitApp` holds one `KeyboardFocus`, whose main control is the root view, by its name with part 0, and
  whose stops are the views' and leaves' descriptions in tree order, without the wrapped controls'. Tab from a main
  control that is not described moves as from any control but the text area, and Tab with no stop to move to is not
  taken. A key that no wrapped control takes goes to the focus's own keys, then to the view that describes the focused
  control, or the root while the focus is on an undescribed main control: for a described view the leaves inside it
  that describe nothing (#575, "Leaves"), then its leaf, then its `on_key`, then, for Return or Space, its press;
  then up through the views around it, each its leaf and then its `on_key`; then to `other_events`.
  Since the focus's own keys come first, a focused leaf never sees Tab or Left and Right in a group of buttons. Escape
  is the exception: it goes to the views first, and gives the focus back only when none took it, so a text field cancels
  with it and keeps the focus. A view marked `focused_at_start` has the focus when the app starts. When no such view
  describes a control then, such as one shown only once the app's data loads, the first one described gets it
  after the event or frame in which it is first described, if the focus is on the main control then, however it got back
  there; a warm-up starts nothing (#536). The host's text input follows, and the wrapped controls are told where the
  focus is. Escape that no view takes, a focused control that is gone or disabled when the next key comes, and
  `FocusRequest::BackToStart` share one rule (`KeyboardFocus::go_back_to_start`, #534): the focus goes back to the view
  focused at start while it is described and not disabled, and to the main control otherwise, Escape from the main
  control too, so in the notebook the notebook view gets it back after Escape on a sidebar's control. Escape leaves
  whether the focus is drawn as it was, and Escape while the focus is already where it would go back to is not taken, so
  it goes on to `other_events`. An app with no view focused at start goes back to the main control. A dialog still gives
  the focus back to where it was when it opened. A control inside a text field, such as its clear button, is no stop of
  the focus: the pointer alone reaches it, as on the platforms. A key the focused view took draws the focus, unless a
  leaf inside it took it ("Leaves"). A press of the primary button stops drawing the focus, and when no wrapped control
  took it and the topmost view under it that takes the pointer is a leaf that takes the focus, that leaf gets it. A
  scroll that no wrapped control takes goes to the topmost leaf under its point that takes it. Each view's node holds
  whether it describes the focused control and whether its ring shows, as reactive values that the kit writes after each
  event and before each frame; the ring shows while the focus is drawn and off the main control, around the whole view,
  for any role but a list or a text area, whose caret shows its focus, and is drawn after the view's own drawing, so
  moving the focus draws again only the two views it moved between. For a control the view's leaf or a property
  describes, the ring goes around that control's rectangle and not the whole view (#526). A view's drawing reads whether
  it is focused through `DrawContext::focused`, and a view that takes a press whether the pointer's press on it, which
  sent its action, has yet to let go through `DrawContext::held`, which only such a view keeps a value for (#562). A
  press with `haptic_on_press`, by the pointer or by Return or Space on the focused view, asks a host whose haptics are
  played to play it, and the reply is dropped. Two described views of one name, or a view inside the root with the
  root's name, panic in a debug build when the kit gathers the views' descriptions.
- As built (#327): an event of the app as a whole (started, its state changed, its lifecycle, the window's focus or
  place, a wake) goes to every wrapped control. Any other event is offered to the wrapped controls, the topmost
  first, until one takes it, each given the event's points in its own coordinates, from the place it was drawn at.
  A wrapped control is offered a point wherever it lies, and ignores one outside its size. Every pointer event, taken
  or not, marks hovered the views under it, at each level the topmost child that takes the pointer there (it or a
  view inside it has a press, a hit kind or a wrapped control), or the topmost child under it where none does, and
  every other view not hovered; a press of the primary button that no wrapped control takes sends the action of the
  topmost view under it that has one, and the hit kind is the topmost one given, a wrapped control's background
  counting as none. A wrapped control is never marked hovered: it follows the pointer itself.
- As built (#342): `.on_pointer(action)` makes a view follow the pointer, each event sent as an action made from the
  event, in the app area, and the time. A view under the pointer gets its moves, and a leave once the pointer is off
  it; a press of the primary button that no wrapped control takes and that lands on it, as the topmost view under the
  point that takes the pointer, makes every later event of that pointer its own until the pointer lifts or is
  cancelled, and each such event counts as taken. The toolbar's input views follow the pointer this way.
- As built (#342): `.on_any_pointer(action)` on the root sends an action for every pointer event that no open menu or
  dialog takes, and takes nothing. The action is sent before the event is routed but, like every action, applied after
  it, so the views and the leaf take the event before the action is followed. The notebook's shell follows presses
  this way, asking the kit to focus the notebook view after a press on note text, and the pointer with its chrome's
  fading.

## The kit's app

`KitApp` implements `host_contract::App` for the `KitParts` an app gives: its model, `make_values`, which makes the
model's reactive values in the root's scope, `stamp_values`, which writes the model into them after each action, each event and each frame's advance, `root`,
the root's set-up, `apply`, and `other_events`, which turns a host event no view takes into an action. `stamp_values`
and `root` are given the values by reference, since a model's values grow with its fields. An action is applied at once and the values stamped after it, so the model changes only in `apply`, but for a model
that wrapped controls share and change themselves, as the notebook's screens did until #573 (below).

The kit asks the host for a frame when the host's state changes, when an event changed a value that a view's measuring,
drawing, group numbers or shown-when value read, and after a frame while any leaf is not still or any animated value a
view keeps is moving (#345), or when a worker value took in an answer on the host's wake. A value nothing in the tree reads, such as a field of the model that only a
wrapped control uses, asks for no frame; the wrapped control asks for its own. The frame's time is a reactive value,
written before each frame, that a view's drawing reads through its context. `drain_requests` gives the views' requests
and the wrapped controls'.

**Running an app's screens as wrapped controls (#331).** While an app's screens are today's controls, its model is the
state they share, in an `Rc<RefCell<..>>`, and each screen is a wrapped control under the root that holds it through
`LeafSharedState`, a value whose handle a set-up passes in its props and which compares by the pointer. The notebook has
none left since #573, which removed `notebook view screen`, the last, once it held nothing (#584); the notebook view's
leaf holds the state through `LeafSharedState`. What follows holds for any app with a wrapped control, and the kit's
tests keep it. So:

- A wrapped control's `handle_event` gives `None` to offer the event on, or an outcome to settle it, used or not; a
  settled event reaches no wrapped control under it, no view, and not `other_events`. The kit offers an event to the
  wrapped controls the topmost first.
- The values are stamped after every event and after the wrapped controls move on before a frame, since a wrapped
  control changes the shared state outside `apply`.
- `KitParts::keeps_last_frame` says from the model whether to hand the host the last frame again, as the notebook does
  while a far place is read (ADR 0013).
  A kept frame skips the focus ring's drawing, the check switch's pass and the wrapped controls' wish for another frame.
- On a host that draws the selection, the view of the leaf whose text input document the kit lends the host, the
  focused leaf that holds one or else a leaf that holds its own, is followed in its parent's group by the slot of the
  platform's selection views, at the view's laid-out place less its group numbers' offset, clipped to what of it
  shows. Only that one leaf emits it, so any text holder can: the notebook view's leaf, or a focused text field.
- On a host whose paste control is the platform's, the slot of the paste control that the first view in tree order
  places, through the leaf trait's `paste_control`, ends the root's list, after every overlay.
- An event `other_events` turns into an action is reported `Handled`, whatever applying it does
  (`docs/not-yet.md`).
- Stamping the values draws the notebook view once a frame has moved the shell on, which keeps the last frame's
  record and decides whether to keep the frame while a far place is read; that drawing changes neither the interface
  model nor the library is held by a test (`notebook-app`'s `tests/drawing.rs`), not by the drawing's type (ADR 0014).

**Views among wrapped screens (#334).** In an app whose screens are wrapped controls, as the notebook's were until
#573 and the kit's tests' pages still are, a child of the root that holds no wrapped control lies among the wrapped
screens. So:

- A pointer or scroll event over such a child, the topmost that takes the pointer there, goes first to the wrapped
  controls in the children above it, then to the views and scrollers, then to the wrapped controls in the children under
  it. A mouse's press, either button, on a view that takes the pointer there is the views' even when no view takes the
  press itself, so it never reaches a wrapped control under them, as a press on a sidebar's bare fill does not reach the
  notebook view (#563), nor a right click on the toolbar's bar; a finger's or a pen's press with nothing to take it
  still goes on to them. A pointer pressed on the views stays theirs until it is let go, with every other event going as
  before. A press on a leaf that takes the pointer only through `Leaf::takes_pointer` is the exception: the leaf,
  offered a press of either button, says itself whether it used it, and one it does not use goes on to the wrapped
  controls under.
- A finger pressed on a list's row is offered to the wrapped controls under the list too, so that a pan the screen
  under the list follows still starts there: a move that screen takes lets go of the row, and once the row's swipe
  starts, every wrapped control is offered a `Cancel` of the finger.
- After each event and before each frame, every wrapped control, and every leaf that follows the views ("Leaves"), is
  told through `WrappedControl::follow_views` or `Leaf::follow_views` what the views describe and where the kit's focus
  is.
- The kit's focus runs the other way too (#532), so that an app's wrapped controls can follow it rather than keep a
  focus of their own. Since #570 no wrapped control of the notebook follows it, only wrapped controls in the kit's tests
  do; the notebook view's leaf follows it through the same hooks on `Leaf`, and the wrapped controls' hooks go with the
  deletion of the old controls (`docs/not-yet.md`). `ViewsSeen::focus`, a `FocusSeen`, tells every wrapped control,
  after each event and before each frame, the control the kit's focus is on and whether the kit draws its ring, every
  time and not only when a view moved it. A wrapped control asks to move the focus through
  `WrappedControl::take_focus_request`, and a leaf that follows the views through `Leaf::take_focus_request`. The kit
  takes the requests each time it tells the wrapped controls and the leaves that follow the views, once before telling
  them and once after, and once more after an event's actions are applied, when it asks for a frame. There are two kinds
  of request. `FocusRequest::MoveTo { control, cause }` moves the focus to a control a view describes, and
  `FocusRequest::BackToStart { cause }` moves it to the view marked focused at start, or else the main control. Of
  several requests in one take the last usable one wins. The `FocusCause` says whether the ring shows
  (`FocusSeen::ring_shows`): a `Key` shows it, a `Pointer` hides it and the `App` leaves it as it was. The kit moves the
  focus, follows the host's text input to it as a move by a view does, and tells the wrapped controls the new focus in
  the same event.
- As built (#533): the kit keeps a `MoveTo` whose control no view describes yet, so that a request for a field that an
  action of the same event shows, such as search's field when search opens, moves the focus once the actions are applied
  and the tree laid out, within that event. When a request starts to wait the kit asks for a frame, and it tries the
  request again each time it tells the wrapped controls and the leaves that follow the views where the focus is. A newer
  request replaces a waiting one, and the wait ends with the first frame drawn after the one the request was taken in,
  if that frame still shows no view that describes the control. A request made while an event's actions are applied, in
  an event that does not lay the tree out again, is first tried by the next frame, so its wait ends with the frame after
  that one. A frame handed out again while `keeps_last_frame` holds is not drawn and does not end a wait. A request for
  a control that is described and disabled is dropped, as `KeyboardFocus::keep_among` would drop it, and a `BackToStart`
  whose view focused at start is not usable moves the focus to the main control, as Escape does (#534).
- As built (#334, #526): the kit takes the wrapped controls' focus requests again after it applies the actions an event
  sent, so that an action that moves the focus, such as a press on a note row, stops a view's text input in the same
  requests as the wrapped control starts its own. A dialog the notebook opens over one of its controls holds the host's
  text input while it has a field, so the notebook leaves its own text input started for the field, as it does for the
  search field, and stops it for a dialog without one. Since the kit's requests go to the host before the wrapped
  controls', a wrapped control whose focus moves onto a view's text field leaves the text input started for the field to
  start again, sending no stop of its own after the field's start.

## Text input

Text input belongs to the focused leaf that holds a text input document, and the kit answers the host's text input
from it (ADR 0007), so the app checks nothing. A dialog's field gets the platform's text input as the notebook view
does: the topmost open overlay's leaf that holds a text input document holds the host's text input while it shows,
before the focused leaf. A leaf that starts and stops the host's text input itself, as the notebook view does, says
it holds its own text input (`holds_own_text_input`), and the kit lends its document while no overlay's or focused
leaf holds one, moved from its own coordinates as a focused leaf's is.

After each event, and after a press moved the focus before the leaf takes the press, the kit starts the host's text
input with the focused leaf's content type when that leaf holds a document, and asks the host to raise its keyboard
(#334), stops it when the focus leaves such a
leaf, and stops and starts it again when the focus moves from one to another. Before it stops the text input for a
leaf, it ends that leaf's composition, keeping its text, since the platform throws its own away. `text_input` lends
the focused leaf's document, wrapped so that its rectangles are moved from the leaf's own coordinates into the app
area and a point the host gives is moved back; while no such leaf has the focus it answers from the wrapped controls.
The wrapper notes whether the host wrote to the document, through a replacement, composition, the end of one or the
selection, and when the host next takes the app's requests, sends the next event or moves the focus, whichever comes
first, the kit gives that leaf `text_input_written` with a context, applies the actions it sent, and asks for a frame
and lays the tree out again if a value changed, so that the views shown while a value is true follow before anything
describes them (#334). A leaf that changes itself, such as on a key, tells the host through a `TextInputRequest::Changed`
of its own.

## Describing

Each view adds its own `ControlDescription`s, and the kit gathers them in tree order for `DescribesControls`. Roles,
labels and `ControlId` stay as `docs/design/controls.md` gives them, so no script changes.

As built (#328): `.describe(role, label)` describes a view as `role`, labelled by a property's text read when the kit
describes it, with the id of the view's name and part 0, so a described view needs a name of its own. Its rectangle is
the view's in the app area, its parent the nearest described view around it, and it is focused while it has the
keyboard's focus. A leaf adds its descriptions through its trait, in its own coordinates; the kit moves them into the
app area, makes each that is a part of nothing a part of the nearest described view, and marks the focused one. A view
marked `.described_focused_with_window()`, such as a text area whose caret shows only while the window has the
keyboard's focus, has the focused control, when it describes it itself or through its leaf, marked `Focused` by the kit
only while the window has it too (a `Focused` the view or its leaf sets itself stays, and the views inside it keep their
own rule), which the kit follows from the host's
`WindowFocus` events and lacks until the first (#537); the focus, its keys and its ring are as for any view. A
wrapped control's descriptions are gathered at its place in tree order, moved into the app area as before.

As built (#334): `.describe_in(group)` makes a view's descriptions a part of `group`, a control described elsewhere,
such as through another view's `describe_from`, in place of the nearest described view around it.
`.described_before_siblings()` gathers a view's descriptions, and so its stops of the focus, before its siblings',
while it still draws over the siblings before it in the tree: the notes sidebar's header and search field draw over
the note list's rows on a phone's strip, and come before the list in the focus order.

As built (#564): `.described_where_shown()` describes a described view at the part of its rectangle that the views
around it leave showing, the app area cut by each clipping view and scroll view around it, its drawn rectangle, placed
on a whole device pixel, cut by that area as laid out (so not for a view inside a layer drawn elsewhere, such as a
scroll view's content), and not at all while that part has no width or height. The strip's sidebar panes are each a view
described so, a group with the id and label the shell gave them before, so a pane panned partly out of sight is
described where it shows. On the strip the views inside a sidebar's pane are now parts of its group, such as the info
sidebar's Note Actions menu, calendar and dialog, which beside the notebook view are parts of nothing; and the info
sidebar's group is described at its pane's place in tree order, after the notebook view's pane.

As built (#342): `.describe_from(descriptions)` adds a property's `ControlDescriptions` as a leaf adds its own, in the
view's coordinates, for a view whose controls a plain model describes, such as the toolbar's.

As built (#565): `.describe_place_in_set_from(source, place_in_set)` describes a view's place in a set of controls, the
`PlaceInSet` a plain function gives of a property's value, for a set that is not the view's list, such as the info
sidebar's note headers, each numbered by its note's place in the notebook.

As built (#530): a key sent to a control a view describes through `describe_from` goes first to that view's
`.on_described_key(function)`, which is given the control's description with the key, since one view may describe
several controls; then on as a key to the view itself. `.on_keys(keys, action)` sends `action` for each key the plain
function `keys` names, before a press by Return or Space, as a menu button's `opens_menu` does. Each of the shell's
controls takes its own keys this way: the notebook switcher, the note order button and New Note in the notes sidebar's
views, the notes sidebar button (#562) and the new note control (#528) on their own views, and each Note Actions button
in the view that describes it, and each sends the control the key used as an action of the app. No view of the app uses
`on_described_key` now; the hook stays in the kit with its tests (`docs/not-yet.md`). `on_keys` exists beside `on_key`,
which takes a plain function, so that a component whose actions its user names, such as the notes sidebar, can send one
of them for a key without a closure. Return or Space on the notes sidebar's New Note does what a press on it does,
ending a composition and making the note list reveal the new note's row.

## The frame

- Every view draws into a group with its offset, in its own coordinates. A view's drawing reads its size, the frame's
  time as a reactive value that only a moving view reads, whether it is hovered or focused, and the theme.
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
  shows. No stamp tracks what a wrapped control draws, so a layer that holds one, held one in the last frame, or has
  a number that ran ahead of its stamps keeps its last number while the stamps and what its wrapped controls drew are
  unchanged, and otherwise takes the newest stamp or one above its last, whichever is higher, so its number never
  falls (#338). Its covered rectangle is the union of the rectangles of the views in it that drew any item,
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
- **Nested layers** are each their own: the outer layer's content number and covered rectangle leave out an inner
  layer's views and group numbers, but note its size and its shown-when value, since those move the views after it. That is right only for a renderer that keeps the inner layer as its own
  image, drawn over the outer one; one that keeps the outer layer whole must draw the inner layers in it again.
- **Slots.** A platform view slot names a view the host owns, where it goes and what clips it (#341). A view whose
  group holds a slot gets no layer group, even when it declares one: the kit adds what its layer would have added up
  to, its stamps, its wrapped controls' drawing and what it covers, to the layer around it, and the layers inside it
  stay. The root is the one layer group that may hold slots. The display list refuses a slot in a layer group below
  the top level, and in a group that is scaled, turned or faded, in debug builds; the kit's views keep it out of both,
  as no fade or scaling lies around a text holder or the root's end.
- The frame is one group, the root's, holding each view's group in tree order: its own drawing, then its children's.
- An offset at rest is rounded to whole device pixels. While a far place is read, the kit hands the host the last
  frame again (ADR 0013).

## The kit's views

A text leaf, buttons and rows, a scroll view (ADR 0015), a scrolled list of rows by key, a text field, a menu, a
dialog, a calendar, panes panned between, side panels, an animation, a platform view slot, and while the interface
moves, the wrapped control: a leaf that holds one of today's controls, drawn again every frame. Each is described here
by the ticket that builds it.

- **The text** (#327): one line of a property's words in a `TextLook`, its paragraph style and its ink, measured by
  its layout.
- **The button** (#327): a row around a text of its label, padded and rounded by the theme's sizes, filled with the
  theme's row fill, or its hovered fill while the pointer is over it, and with the control hit kind; it sends its action
  with `on_press`.
- **The text field** (#333): `text_field(name, label, look, events)` holds today's `TextField`
  (`docs/design/controls.md`, "The text field"), with its shapes, placeholder, clear button, keys, clipboard and
  one-line text, as a leaf described as `name` with part 0. It is as tall as the theme's text field, and as wide as
  its style says. It takes the focus on a press, and its text input document is the field's own, so typing, an input
  method's composition with its surrounding text and caret, and the platform's selection reach it while it has the
  focus. It makes its actions through `TextFieldEvents`, two plain functions: `edited`, given its text after every
  change of it, typed, composed, pasted, cut or cleared, and `finished`, given `FieldEnd` for Return or Escape. It
  asks the host for the clipboard through its context and takes the paste in its reply. It follows the host's appearance
  and pointer kind for its theme, and whether the host draws the caret and the selection. Its drawing reads a reactive
  count of its changes, its theme and whether it is focused, so typing draws again only the field. The field's text
  is its own. `text_field_following(name, label, look, events, text)` (#334) makes one whose text follows the reactive
  value `text`, which its user changes through `edited`, such as an app's search text: a change of the value that the
  field did not send, such as the search emptied by New Note, replaces the field's text before the next event or
  frame, and the host's text input is told with a `Changed` of everything while the field has it. Over its text it says the text hit kind, and the control hit kind
  elsewhere.
- **The scroll view** (#332): `scroll_view(options, content)`, written in `docs/design/scroll-view.md`, "The kit's
  scroll view". Its content declares a layer that a scroll moves by its group's offset alone.
- **The panes** (#336): `panes(place, panes)` lays panes side by side over the whole of its parent, each a `Pane {
  name, view }` as wide as its share of the width, holding a component of the app's in a layer of the kind `Pane`,
  and moves them all by the group offset of one animated value, the shift of `place`, a `PanesPlace` made with
  `panes_place(name, shares)` while the app sets up its values. The place also holds the panes' shares, their room,
  the pane they rest on and the finger on them, so that the view and the app, which starts the place in its room
  on a pane (`rest_in`), tells it a new room (`lay_out`), shows a pane (`show`), jumps to one (`jump_to`) and reads where each lies (`places`), move the same
  value (#605): set directly while the finger pans, let go at the finger's speed on
  `Motion::Settle`, and settled on the pane nearest where a scroll's momentum would bring them to rest, at most one
  from where the pan began (#513). A pan and a settle draw nothing again
  (`docs/design/sidebars.md`, "The two views").
  - **The view takes the finger** (#566) once it is `.panned_by_finger(may_pan, on_pan_started, on_settled)`. For a
    finger, the kit counts a child of the root that holds such a view among the views that come first, as it does a
    child that takes the pointer, even where the pane under the finger takes no pointer (#567). So the kit offers a
    touch going down on the panes to them after an open overlay and a wrapped control over them, and before the views
    and the wrapped controls under them, whatever a wrapped control under them answers: a pan that starts over a pane
    whose views take no pointer, or over a leaf that takes the finger's press, such as the strip's notebook view (#578),
    still pans. Once the panes hold a touch, every later event of that finger goes to them first, before an overlay or
    any wrapped control, and a second finger's touch neither pans nor takes the first's place. The panes are offered a
    touch before a view laid over them that holds no panes, where the app's `may_pan`, the toolbar's hit kind and a
    view's press that takes the touch are what refuse a pan.
  - A touch going down on it may become a pan where the property `may_pan`, a value the app writes, says so and the
    hit kind at the point is not `Toolbar`, unless the views give the touch to a view's press, which sends its action
    as the touch goes down and stays held until the finger lifts: the panes then let go of the touch (#567). A row of a
    list is held, not pressed, as the touch goes down, so a pan may start from it. A touch while the panes settle
    holds them, and a touch a press takes holds them only until the panes let go of it. A pan starts once the finger
    has gone 12 from where it went down, further sideways than up or down. A finger that leans into a list row's swipe
    before the pan starts is the row's: the panes let go of its touch, as a row's swipe takes the finger from a
    wrapped control under its list. So is a finger held still on a row until the row's menu opens: the panes let go
    of its touch as the menu's action is sent, and its later moves pan nothing (#564). Panes that were settling when
    the touch went down settle on under the menu, as after a lift without a pan.
  - From a pan's start the view takes the finger's events, and the kit cancels the finger for everything under it, as
    a row's swipe does for a wrapped control: a pointer a view holds or follows, a row held or swiped, and the finger
    of every scroll view in the tree, under the panes or not. The topmost wrapped control that takes the finger's
    `Cancel` is sent it, as a pointer event goes to the first wrapped control that takes it. Since the panes move
    under every finger on them, a leaf holding another finger's touch is cancelled too. The root's `on_any_pointer`
    hears the pan's moves and its lift but not the `Cancel` the kit makes. A second finger going down while the first
    pans reaches the views and wrapped controls under the panes as any touch does.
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
  through it. The view lays each panel's inner edge over the parts, drags the panel's width itself, and sends `on_edge`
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
  - **Revealing a row**, through `.revealed_row(property)` of a `RowReveal { key, asked }`: each change of the value
    scrolls the row whole into view, as little as it must, over the theme's reveal ease, once the row is among the
    rows and the list has been laid out; asking again for the same row counts up `asked`. A scroll by the person
    ends a reveal where it is. A list set up again, as under `shown_when`, takes the value it is given as newly asked
    for, so it opens eased to that row.
  - **A press** on a row sends `on_press(key)` unless a view inside the row takes it, such as one of its actions; a
    secondary press sends `on_menu(key, point)`. A press of the primary button or a finger on a row is held until it is
    let go, and goes to the view it went down on, the row or an action in it, only when it is let go over that view
    (#334). A finger held still on a row, within 10 of where it went down, for 500 ms sends `on_menu(key, point)` where
    it went down, and lifting it then presses nothing.
  - **A swipe** (#334), through `.row_swipe(RowSwipe { label, picture, action }, swipes)`, while the property `swipes`
    is true: a finger down on a row, not on an action in it, that moves 12 to the right, further sideways than up or
    down, moves the row by its place in the list, so the list draws again and the row does not. Once the row has moved
    36 the swipe's picture shows in the middle of the room it uncovers, in the secondary ink, described as text labelled
    `label`, the control `list swipe` with the row's key as its part; past 92 it turns destructive, a host that plays
    haptics is asked for `Armed`, and `Disarmed` when it comes back, and the row follows only 0.35 of the finger's
    further distance. Lifted past 92 it sends `action(key)`; either way the row springs back on the theme's row return
    spring. A row moved by a swipe is placed at a whole device pixel, as every view is. A view in a row built with `.shown_while_row_hovered()` is drawn,
    described and pressed only while the pointer is over its row, and keeps its room either way.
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
- **A row of controls** (#337): `bar_row(name, placed)` shows today's `Row`, its buttons, dividers and segmented
  controls with their sliding raised fill, on its bar, from a property of a `PlacedRow`: the row placed at its own
  origin and where its top left corner goes, laid there at the row's size, or at no size drawing nothing for `None`.
  Its drawing reads only the row, compared by how each control looks. It draws; the row's input stays with its user
  while the old controls stay (`docs/not-yet.md`).
- **The bar** (#601): `bar(theme, top_left, opacity, items)` lays `items`, views from `bar_button(name, theme, button,
  on, enabled)` and `bar_divider(theme)`, side by side from the leading end on a rounded bar of glass, its top left
  corner at the point a property gives. It is as wide as its items with the theme's room at each end and between them,
  and as tall as a control with the theme's room above and below; it draws its glass, cuts its items to its capsule
  through `clips_rounded`, and takes a mouse's press between its items, so nothing under it does. A button view is as
  large as the old `Button` it shows, draws its fill for what the pointer does to it, held, on or hovered, and its
  label or picture as the old row draws them, so a bar draws as the old row of the same items draws; it is described
  by the button's role and label, and as on while its property is true, so a script finds it as it found the old one.
  A button sends its action with `on_release(action)`: the kit holds it while a primary press on it stays over it,
  sends the action when that press is let go over the view's place then, while the view is still there, and nothing
  when it is let go elsewhere or cancelled; a second press lets go of the first, and the pointer that holds such a
  press hovers no view while it does. To match, the old row now draws its dividers among its controls in item order
  rather than all before them, and each segmented control's track and raised fill just before its segments, which
  changes no pixel since the items never overlap. A button takes the keyboard's focus as any described view does, so
  it needs a name of its own. A plus on a button lies on the device pixels, by the drawing context's `device_scale`,
  and is drawn again when that changes. `scrolled_bar(theme, top_left, opacity, BarScroll { scroller, width,
  offset_kept_in }, items)` is the same bar as wide as a property says (#616), which scrolls its items sideways
  through a `scroll_view` cut to its capsule when they are wider: in the host's scroller of that name, with no scroll
  bar, or by a wheel, a trackpad and a finger's drag over it, and writes how far into `offset_kept_in` if given one. A
  press held on a button that a scroll view takes over for a finger's drag is let go and sends nothing. A mouse's
  press is over its button where the button shows, so it follows the button as the bar scrolls and ends at the bar's
  edge. A button scrolled partly out is described cut to the bar, and one wholly out at the bar's nearer end with no
  width, as the old row's is. `bar_segmented_control(theme, chosen, segments)` (#617) is an item too: `segments`, each
  a name, a `Button::segment` and the action it sends, side by side with no gap on one track, after the theme's
  `segment_lead`. The segment a property gives by its index is described as on and drawn on a raised fill, a view of
  its own under the segments that slides when the choice changes, on an animated value by `Motion::EasedFromRest` over
  the theme's `segment_slide_millis`: only that view draws again, and frames are asked for only while it moves. With
  no segment chosen before, or the control shown afresh, the fill is in place at once. It draws itself at its place,
  and is no moved group, since a group's place is rounded to whole device pixels and the old row's fill slides through
  the places between.
  - **A disabled button** (#615), one whose `enabled` property is false, is a view with `enabled_from`, which any view
    may have: while it is false the view takes no press from the pointer or a key and is described as disabled, so Tab
    passes it. A press on it is taken, so nothing under it is pressed, and sends nothing. The button draws its label or
    picture faded and no hover. Disabling a button while a press holds it lets go of it: the press stays the views'
    until its pointer lifts, and sends nothing even if the button is enabled again.
  - **A finger's press** (#615) anywhere on a bar, its padding and gaps included, goes to the button nearest along the
    bar, splitting the room between two buttons halfway, any divider there included. While the finger moves the button
    shows held as long as the finger is on the bar and no other button is nearer. A finger nearest a disabled button
    presses nothing.
  - **The fade** (#615) lays the bar, drawn whole, over what is behind it at the `opacity` property's 255ths, through
    the group numbers of the bar's place view, so a fade draws no view again. Like the old row's, it changes only what
    is drawn: a bar faded to 0 still takes presses and is described.
- **The paste control's slot** (#337, #341): `paste_control_slot(place)`, a leaf of no size that emits the slot of
  the platform's paste control where a property says, on a host whose paste control is the platform's, through the
  leaf trait's `paste_control`: the first such view in tree order that gives one. The slot goes at the end of the
  root's list, over everything, and carries the toolbar's opacity, scaling and colours, since a slot sits in no group
  that fades or scales.
- **The menu** (#339): `menu(shown, MenuEvents { chosen, closed })` shows today's `Menu` from a property of a
  `MenuShown`: its content, where it opens from and whether a key opened it. It is meant as an overlay: it opens once,
  when it is mounted, at the time of the event that mounted it, inside the app area, takes every pointer while it is
  open, since a press outside it closes it, and its keys, and takes no focus. It sends `chosen(key)` with an item
  chosen and `closed()` when it closes, after which its opener's value turns false and it fades. `on_secondary_press`
  gives any view the action of a secondary press at a point, as a list's `on_menu` gives a row.
- **The dialog** (#339): `dialog(content, DialogEvents { answered })` shows today's `Dialog` from a property of a
  `DialogContent`, centred over a scrim in the room the host leaves uncovered, and `dialog_checking(content, checked,
  problem, events)` asks `problem` what is wrong with its field's text against a property it reads, so a name already
  taken is refused as it is typed. It takes every press, and every key but one that types text, which it leaves for
  the host's text input to bring to its field, so a shortcut does nothing under it. It holds the host's text input
  while it has a field, and sends `answered` with the button pressed, the field's text and the day.
- **The calendar** (#339): `calendar(shown, CalendarEvents { set, cancelled })` shows today's calendar panel from a
  property of a `CalendarShown`, opened once when mounted, and sends `set(day)` or `cancelled()`.
- **The wrapped control** (#327): `wrapped(name, control)` holds a value of the kit's `WrappedControl` trait, which
  takes every host event before the views, moves its animations on before each frame, draws in its view's
  coordinates, and answers the hit kind, the text input document, its requests and its descriptions as today's
  controls do, with points in its view's coordinates. The kit moves its descriptions' rectangles and its scrollers'
  regions into the app area; its text input document stays in its own coordinates (`docs/not-yet.md`). Its frame
  requests are asked for once. It fills the room its
  parent gives it. Its drawing is not a derived value, so the check for missed
  reads passes over it and `expect drawn again` never names it.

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
  - `Motion::Eased(Ease)`, an eased move over a set time by an `Easing`, as today's `Eased`;
  - `Motion::Spring(SpringTimes)`, a damped spring of mass 1 given by the time one swing takes undamped and how
    damped it is, as today's `SpringValue`: below critical damping it swings past its goal, at it and above it, it
    creeps there. The kit's spring is the theme's `panel_spring`,
    the sidebars' own: a swing of 320 ms at 85 hundredths of critical damping, which comes within a pixel of a move
    of 200 in about 0.4 s and passes its end by about half a hundredth of the distance;
  - `Motion::Coast(CoastTimes)`, a coast that slows down from a starting speed, by a time constant: its distance left
    shrinks to a share 1/e of itself in each time constant, as a fling on a platform's scroller does. A coast always
    ends at its goal; `CoastTimes::resting_place(place, speed)` says where a coast from that place at that speed comes
    to rest, so a screen that sets that as the goal gets a coast that keeps the finger's speed, and any other goal
    starts the coast at the speed that brings it there. The kit's coast is the theme's `coast`, a time constant of
    325 ms, between the platforms' scrollers' normal and fast slowing down;
  - `Motion::Settle(SettleTimes)` (#336), a critically damped spring of a frequency a second, quickened to `-v / d`
    when the value heads for its goal faster than that spring would carry it, so a let-go keeps the finger's speed
    and never passes its goal: the strip's settle (`docs/design/sidebars.md`, "The iPhone: a strip of three");
  - `Motion::Paced(Ease)` (#337), an eased move at a set pace: a move of a whole unit takes the ease's time, and a
    shorter one the share of it that its distance is of a unit, so a fade turned back goes back from where it was over
    its share of the time; and `Motion::SpringFromRest(Spring)` (#337), a spring that starts still from where the
    value is and is cut off at its goal at the spring's settle time, as Core Animation's springs are given. Both start
    still whatever speed the value had, an exception to "Interrupting" below, since the bar they move follows
    the platforms' menus, which start so (`docs/design/toolbar.md`, "How it comes and goes");
  - `Motion::EasedFromRest(Ease)` (#617), an eased move over its whole time, whatever its distance, that starts still
    too, for a segmented control's raised fill, which turned on mid slide eases out afresh from where it is
    (`docs/design/toolbar.md`, "The headings' raised fill slides");
- **Interrupting.** A new goal, given while the value moves, starts a new move from where the value is at that
  frame's time and at the speed it has then: nothing jumps and nothing starts again from the beginning. A spring takes the
  speed as its own. A coast is the one exception: its speed is the one that brings it to its goal, so it keeps the
  value's speed only when its goal is `CoastTimes::resting_place` of the value's place and speed, as a release sets
  it, and otherwise changes the speed at once; a coast's goal is where a fling ends, which a coast keeping a speed of
  its own would miss. An eased move adds to its easing a term of `s(1-s)²` of its share of time, scaled so
  that it starts at the speed the value has and still ends at its goal at rest; from rest it starts as its easing does.
- **Still.** A value rests once its move is over: an eased move at its end, a spring once its distance and its speed
  are both within `rests_within`, worked out ahead from the spring's envelope, and a coast once its distance and its
  speed are, and any move a minute after it began at the latest, so that an undamped spring stops. It rests exactly
  at its goal. A value at rest reads only its goal and whether it is held, not the frame's time, so it
  costs nothing until its goal changes. A value is in one of three states, `Still`, `Held` and `Moving`.
- **Frames.** A view that reads an animated value through `draw_from`, `fill_from` or `group_numbers_from`, or holds
  one through `drag` or `glides`, keeps it, and after each frame the kit asks
  the host for another while any value a mounted view keeps is moving. Only the `Animated` itself, passed as the
  property, is kept: a derived value made from one, such as a playhead's place times a scale, asks for no frames, so a
  view reads the `Animated` and works the rest out in its drawing or its numbers (`docs/not-yet.md`). A held value asks for none: the gesture's own
  events bring the frames.
- **A gesture drives it.** `View::drag(value, axis, release)` makes the view a handle for a drag along `DragAxis::X` or
  `DragAxis::Y`. A press of the pointer on it, a mouse's or a finger's, holds the value where it shows; while the pointer
  is down, each move sets the value directly, to where it was held plus how far the pointer moved along the axis,
  however its goal reads. On release the kit sends `release(DragRelease { place, speed })`, the speed being the pointer's
  over the last 100 ms of its moves, from the events' own times; the app's `apply` sets the goal, such as the nearest
  resting place with a spring or a coast's resting place, and the value carries on from the place and at the speed it
  was let go with. One route serves the strip's pan, a sheet's drag and, later, a pinch, whose scale is a value along
  no axis (`docs/not-yet.md`).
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
