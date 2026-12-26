# Architecture

How the Rust code is divided, and the rules that keep it that way. `GLOSSARY.md` defines the words for what Notebook
is, `docs/adr/` records why the large choices were made, `docs/roadmap.md` holds the phases, and `docs/not-yet.md`
lists what is deliberately unbuilt. This document covers Phases 0 and 1, and the crates Phase 2 adds.

## What we are building

One Rust codebase that lays out, draws and edits a notebook itself. Each platform contributes a thin layer that owns
the window, the drawing target and the platform's text input. Everything a person sees or does is shared Rust above
that line (ADR 0005).

Four things shape every choice below:

- **Most work happens on Linux.** The Mac is only sometimes free, so behaviour lives in shared code, where it can be
  tested with no screen. Linux is a test bench, not a second-class product: a feature is built once, above the
  platform line, and never skipped as "Linux only".
- **Speed is a requirement.** Starting, typing and scrolling have budgets that a check enforces.
- **Later phases must not force a rewrite.** Sync is far off, but it constrains ids, order and the way content
  changes from the first commit (ADR 0003).
- **Nothing is here because an old app had it** (ADR 0001).

## Words this document uses

These are words for how the code is built. They are defined here and kept out of the glossary.

- **Platform**: an operating system the app runs on: Linux, macOS or iOS now; Android, the web and Windows later.
- **Host**: our code for one platform. It opens the window, passes input in, and presents what the app draws.
- **Host contract**: the one interface between the shared code and every host (ADR 0006).
- **Host service**: one thing a host does for the app on request, such as the clipboard or opening a link.
- **Host ability**: one fact about what a host does itself, such as "draws the caret", "scrolls with its own
  momentum" or "the pointer is a finger". Shared code asks about abilities and never about platforms.
- **Test host**: a host with no window. A test feeds it input and reads back what the app drew and asked for.
- **Scroller**: a region of the app area that scrolls along one axis, named by the app. A host that has its own
  momentum scrolling keeps a platform scroller for it, such as a `UIScrollView`.
- **Kit scroller**: the part of the interface kit that turns scrolling into the motion of one scroller, through the
  host's scroller where there is one and with our own momentum where there is not. It draws and describes nothing; a
  scroll view holds it, or the shell for the notebook view's leaf.
- **Scroll view**: the interface kit's view that scrolls its content on a kit scroller of its own.
- **Display list**: plain data that lists what to draw: runs of glyphs, fills, lines and clips. Shared code produces
  display lists and a renderer turns them into pixels.
- **Frame**: one drawn result, presented to the screen once.
- **Kit crate**: a crate that holds no Notebook types, so another app could use it. The host, drawing, text layout,
  reactive values, part timing and interface kit crates are kit crates.
- **Generated library**: a library made by a tool from a fixed recipe, for tests, demos and speed checks.
- **Sync contract**: the one interface between the app and whatever syncs its library: the messages that pass between
  them, in `notebook-sync-contract` (ADR 0019, `docs/design/sync.md`, "The sync contract").
- **Sync engine**: the code behind the sync contract, which talks to the server, merges, and keeps its own tables in
  the library file. Its crates are listed under `sync-engine` in `layers.toml`, and nothing of the app depends on one.
- **Script**: a text file of input and actions that is run against the app through the test host, or against the
  real program through the script driver. `docs/design/scripts.md` gives its format.
- **View**: one part of the interface as a set-up returns it and the kit keeps it between frames: its style, its
  children, its drawing in its own coordinates, and what it does with input.
- **View tree**: the views of the app, which the kit owns, lays out, routes input through and draws in order.
- **Branch** of the view tree: a view with views inside it, or the view of a component or of a list's row, and every
  view inside it, which a frame's walks of the tree leave out while nothing it is laid out or drawn from changes
  (`docs/design/components.md`).
- **Plain view**: a view that neither scrolls, lists, opens an overlay, shows views that come and go, has the focus
  at the start nor holds a leaf that does more than draw words (`docs/design/components.md`).
- **Component**: a plain function given props that the kit sets up once, in a scope of its own, and that returns a
  view. A screen and a row are components.
- **Leaf**: a view with logic of its own behind the kit's one trait, which measures itself and places any children
  itself, such as a text, a list of rows or the notebook view.
- **Overlay**: a component a view opens while a value is true, such as a menu, a dialog or a calendar, set up in the
  view's scope but laid out and drawn over the whole app area and offered events first (`docs/design/components.md`).
- **Opener**: the view an overlay is opened from, whose scope it is set up in, so it goes when the opener goes.
- **Set-up**: the one run of a component's function, when its view is mounted; the only time values are made.
- **Props**: the one `Copy` value a component's set-up is given, its only way to reach outside itself.
- **Scope**: the owner of the values made while it is current. Each component has one, and dropping it drops them.
- **Store**: a small model beside the screen that owns it, with an action type of its own and a plain function that
  applies one, made during a component's set-up and dropped with its scope. It is the kit's word; the glossary's
  library is never called a store.
- **Handle**: a copyable name for a value in the arena of the interface thread, which fails loudly when read after
  its scope is gone.
- **Reactive value**: a value written by its one writer, whose readers are tracked.
- **Derived value**: a value worked out from others and kept until a source changes.
- **Worker value**: a value worked out off the interface thread, ready or pending with its last value.
- **Animated value**: a derived value that moves toward a goal over the frame's time, by an eased move, a spring or a
  coast, or follows a drag while one holds it.
- **Layer group**: a group of display items with a key, which a renderer may keep as one image.
- **Content number**: what a layer group carries to say its content is unchanged since the frame that had the same
  number.
- **Frame layer**: a layer group as the renderer keeps it between frames (`docs/design/frame-layers.md`).
- **Kept image**: the pixels of a frame layer, or of one part of it, that the renderer drew once and composes frames from.
- **Layer piece**: the part of a frame layer's own items that lies before its first inner layer group, between two, or
  after its last, kept as an image of its own, or as bands where the layer is larger than the frame.
- **Band**: one of the strips of fixed size that a frame layer larger than the frame is kept in.
- **Compositor**: the renderer's code that draws a frame from kept images.
- **Memory limit**: how many bytes of kept images a renderer holds before it lets go of some.
- **Group numbers**: a view's offset, content offset, scaling, turn and opacity, worked out apart from its drawing, so
  that moving or fading a view changes its group and not its layer's content number.
- **Content origin**: the point a leaf's drawing is measured from. It is the view's corner, or stays with the content of
  a leaf that scrolls.
- **Content offset**: how far the content origin lies from the view's corner.
- **Item check**: the check, run while the check switch is on, as on the test host, that each view in a layer group whose content number did not change
  draws the items it drew in the last frame at the same place in the layer. A leaf that says what it drew is compared
  by what it says once its drawing ran again (`docs/design/components.md`, "The checks on the test host").
- **Platform view slot**: a display item that says where a platform view, the system's own view, goes among our
  drawing.
- **Stretch** of a display list: what the list draws between two of its platform view slots, or before the first or
  after the last, with the groups and clips around it; a list with no slot is one stretch.
- **Viewport** of a scroll view or a list: the part of its content that shows. The glossary's viewport is the notebook
  view's.
- **Drawn extent** of a scroll view or a list: the part of its content its layer covers, along the axis it scrolls: from
  one viewport's length before its viewport to one after it when it is laid, and kept until the viewport comes within
  half its length of an end of it (`docs/design/components.md`, "What shows").
- **Style**: how a view asks to be laid out, in the kit's own type.
- **Shell**: `NotebookShell` in `notebook-app`, what is left of the app from before the kit's app: the state and the
  code the notebook view's leaf and the app's views share, behind one shared cell. It shrinks as the views
  and the leaf take its state.

The glossary's **notebook view** is a view of the tree: a leaf, in `notebook-app`. A **note view** is not a view of the
tree: it is drawn inside the notebook view's leaf.

## Crates

Libraries live in `crates/`, the programs in `apps/desktop` and `apps/ios`, the script driver in
`apps/script-driver`, the checks in `xtask/`, and developer tools in `tools/`. Crates that know what a note is carry
the `notebook-` prefix. Crates without it are kit crates.

| Crate | Owns | Must not contain |
|---|---|---|
| `geometry` | Points, sizes and rectangles, in pixels that do not depend on the screen's density, and the conversions between their numbers, whole ones, opacities and shares | Anything else |
| `drawing` | The display list, as plain data, with the platform view slots it holds, their limits, which it checks in debug builds, its split into the stretches between them, and a fingerprint of what a group draws, and `FrameRenderer`, the seam every renderer stands behind: draw this display list onto this target, where the target is pixels in memory for one renderer and a surface of the graphics card for another, and warm up by drawing one off the screen as it would be drawn onto a target, which does nothing by default. A host draws every frame through it and names its renderer in one place. | A renderer |
| `drawing-skia` | Turning a display list into Skia's drawing calls and drawing them behind `FrameRenderer` (ADR 0020), and keeping the list's layer groups as images to compose a frame from (ADR 0022, `docs/design/frame-layers.md`): onto pixels in memory with Skia's processor target, on the calling thread; with its feature `vulkan`, with Ganesh, Skia's engine for the graphics card, onto a Vulkan swapchain of our own on a window or a surface off the screen, on a graphics card or on the software driver, its Vulkan code, through `ash`, making the instance, the window's surface, the device and the swapchain; and with its feature `metal`, with Ganesh onto Metal textures, from one Skia context made from a Metal device and a command queue, with glyphs by Core Text. Ganesh is built only with its feature `metal` or `vulkan`. With `graphite-vulkan` or `graphite-metal` in their place, which only the Graphite comparison turns on, it draws with Graphite, Skia's newer engine, into a texture off the screen, and with either engine it times the main thread and the graphics card apart (`docs/tasks.md`, "The Graphite comparison"). Its module `warm_up` warms Ganesh up into a texture made as the window's surface is. The only crate that sees Skia. | Anything else |
| `text-layout` | A styled paragraph in, lines out. Where the caret sits, which text offset a point hits, where a line starts and ends, where characters and words begin and end, and how wide the digit 0 is, which a first line indent is counted in. A line cut with an ellipsis at a width. Fonts, loaded without scanning the system: the bundled ones, Inter and EB Garamond, the platform's own font from the files the host names, opened when a paragraph is first set in it, of which a paragraph's style names its family, and the platform's emoji font that the host names, sized as the platform sizes it. The only crate that sees the layout library. | Notebook types |
| `host-contract` | The types and traits that pass between the app and a host. It depends on `geometry` and `drawing` and nothing else. | A platform's libraries |
| `host` | `window`, the one window of a desktop program on its platform's host: `host-linux` on Linux and `host-macos` on macOS, so that the program never checks the platform | Notebook types |
| `host-apple` | What the macOS and iOS hosts share: `ScrollerHost`, the rules for an app in a scroll view the host owns; the UTF-16 document; the key rule; child scroll views; drawing onto a Metal layer, and onto a second over the platform's selection views on iOS; the main thread's wake and the wake timer; the system's time zone, walked from 1970 to 2100, and the watch for its changes | Notebook types |
| `host-ios` | The host for iOS, on UIKit: its scene and `UIScrollView`, the platform's text input and gestures, the pasteboard and haptics, the system's checker of spelling (`UITextChecker`) and the thread it is asked on, the scene watcher a scenario tool is told of the scene by, and the frame watcher the measuring build is told of each frame, and of the images kept after it, by. With its feature `layer-switches` on, the measuring build starts the renderer with the drawing of frame layers its launch asked for (rule 31) | Notebook types |
| `host-linux` | The host for Linux, on winit: its window, drawn with Skia on the graphics card through `drawing-skia`'s Vulkan swapchain, the window's input and input methods, and the X11 clipboard. With part timing's switch on, as in the speed measurement's build or through its own feature `part-timing` for its tests, it times its own work around the app as parts of their own: taking the app's requests after each event and frame and after text it writes through the text input document, typing a key's text over the selection, its check for a wake from a thread, and `after_events` after each window event (rule 29; what it leaves untimed is in "What part timing leaves untimed" of `docs/speed-measurements.md`). With its feature `layer-switches` it also draws frame layers as a program that measures them says (rule 31) | Notebook types |
| `host-macos` | The host for macOS, on AppKit (ADR 0011): its window and `NSScrollView`, keys and text input, the pasteboard, the system's checker of spelling (`NSSpellChecker`) and the thread it is asked on. With its feature `layer-switches` it also draws frame layers as a program that measures them says (rule 31) | Notebook types |
| `host-shared` | What every host shares: the frame log, what a host does for a first use (`FirstUse`: a warm-up with the app's views, which `WarmUp` schedules one a step while the app is idle, and pipelines kept in the app's cache folder), the data folder rules, where each platform keeps its emoji font and its own font, the fallback preferences, the offsets from UTC from 1970 to 2100 a compiled zone file (TZif) gives, its listed changes and then its footer rule carried on, the same offsets of a zone the platform answers one time at a time, the clipboard, haptics, key store and spell checker traits, what a platform puts in place of text just typed out of what its checker gives, with the capital at a sentence's start and the full stop for two spaces, input method events and wheel deltas, wakes from another thread, and the time a thread itself has worked, read from the thread's processor clock through `rustix`, which each host offers its interface thread for the time limit on derived values through one function of its own (`offer_thread_working_time_to_time_limit`) | A platform's libraries but the thread's processor clock, through `rustix` |
| `host-test` | The test host | A window |
| `host-driving` | Driving a real host's window from a program: the driven windows of the Linux and macOS hosts, built from each host's `parts`, and on macOS recording, playing and comparing scroll traces, with the platform's own `NSTextView` to compare with. With its feature `layer-switches` it also records a trace in which frame layers are drawn as a program that measures them says (rule 31) | Shipped code |
| `host-ios-scenarios` | The iPhone's text input scenarios: the hooks a scenario script drives the app through, by the host's scene watcher, the recording of the scroll view, and the platform's own `UITextView` to compare with | Shipped code |
| `notebook-measuring-build` | The measuring build of the iPhone app: a pass that drives the app itself, one over the scenarios of frame layers and one by hand, the records of each frame the host draws, told by the host's frame watcher, the frame a test draw gives the host in place of the app's, and the posts to a listener | Shipped code |
| `notebook-graphite-comparison` | The Graphite comparison off the screen: the app's real frame of a library on the test host, in a desktop window and on an iPhone's screen, drawn into a texture with the engine its feature names, Ganesh or Graphite, and timed; a program of its own, `graphite-comparison`, and a section of the measuring build. Empty without one of its features, so no build of the workspace builds it | Shipped code |
| `host-test-apps` | The small apps the hosts' tests run: one that records what its host sends it, one with a text document | A host |
| `stored-images` | Comparing a frame with its stored image: the one rule for how far a frame may differ by the renderer that drew it, which the script runner, the script driver and the tools that run the real program read, and which scripts' stored images, or a renderer's own test images, `UPDATE_STORED_IMAGES` writes | A renderer |
| `reactive-values` | The pull-only graph of the interface thread: the arena of values with its scopes and `Copy` handles, reactive values stamped by the graph's revision, derived values, worker values with the kit's one worker thread and their answering path through the host's wake, the dead read, the set-up rule, the bound that a value holds data, the check switch and the time limit on derived values, by the clock a host offers its thread (`docs/design/components.md`, "Reactive values") | Dependencies, threads but its worker thread, drawing |
| `part-timing` | Timing the parts of a frame by name for the speed measurement, each part recorded inside the part it ran in, for whoever takes them. It sits at layer 0 so that the kit, `notebook-app` and the hosts can all reach it; the kit times a keystroke's handling and frame and its draining of requests, written text input among them, and, as steps inside a view marked `timed`, each view a pass of the layout or drawing visits there, `notebook-toolbar` marks the toolbar's views timed, `notebook-app` times drawing the notebook view inside each stamp, making the menu bar, the shell's steps of a frame's advance and those of typing over a range, `host-shared`'s frame log takes them, and the Linux host times taking the app's requests, typing a key's text over the selection, its check for a wake from a thread and `after_events`, and it and `host-driving`'s Linux driven window write them after each frame ("What part timing leaves untimed" in `docs/speed-measurements.md`). Built only behind its build switch, the feature `on` (rule 29); with it off, timing a part runs the part and nothing else. With it on, it also carries the clock its tests and those of the kit, the frame log, the Linux host and `notebook-app` set, since `part-timing`'s own tests take no crate of the workspace: `notebook-test-support` sits above `part-timing` and reaches it through the kit | Anything that runs with the switch off but the part itself |
| `interface-kit` | The view tree, which lays views out through Taffy behind a style of its own, routes the pointer through them and draws each into a group, and the kit's app, which runs a tree as the app's side of the host contract and, behind its feature `part-timing`, times a keystroke's handling and frame and its draining of requests, written text input among them, and, in a view marked `timed`, each view a pass of the layout or drawing visits (rule 29): it applies actions to the app's model, stamps the model into reactive values, asks for a frame when a value a view reads changed, keeps the last frame while the model says so, and emits the slots of the platform's views where the host has them (`docs/design/components.md`). It holds the kit's views, such as the list, the menu, the text field, the dialog, the calendar and the bar of controls, with the keyboard's focus, the animation and the theme they share, and the descriptions by which a script finds a control. Its kit scroller, which a scroll view, or the shell for the notebook view's leaf, holds, turns scrolling input into motion: wheel lines to pixels at the line length its owner gives, a finger's drag, and momentum where the host has no scroller (ADR 0015). Its `SidePanelsPlace` divides the app area between a middle part and a sidebar on each side, moves the sidebars, and asks the host's window for room, and its views `side_panels` and `panes`, the strip a finger pans, move what they hold by their groups' offsets alone (`docs/design/sidebars.md`). | Notebook types |
| `notebook-model` | The values in the glossary's "What you write": ids, order keys, blocks, kinds, indents, spans, text offsets and text positions, selections, fragments, the list numbering and each block's place in its list, worked out from kinds and indents, and the plain values the sidebars show: the summaries of a note, a notebook, a note in Recently Deleted and a search hit. The time zone a person is in, as offsets from UTC and the times they change, read from no time zone database, and the words a date is written in, as pure functions of a time, the time of now and a zone, which both sidebars and Note Actions use, and the date pattern, read from its text and writing a day, which `notebook-settings` and the note date use. The plain values of a setting that storage, the merge and a record share: a setting's value, a synced entry and the entries of one holder in their canonical order, and the rows of the settings' tables that storage reads and a save writes, with no setting named. Pure values. | Input or output, time, randomness |
| `notebook-editing` | Edits, the pure functions that plan an edit into a patch and its inverse, undo steps, and fragments for the clipboard | Storage, layout, threads |
| `notebook-settings` | Which settings exist, each with its name, reach, default and range; the values a library file holds of them; the lookup of a value in effect in a notebook on this device, read into its range; and the rows a change writes (`docs/design/settings.md`). Pure values, depending on `notebook-model` alone. | Storage, drawing, the kit, a platform check |
| `notebook-store` | The tables and every database query but the sync engine's on its own tables. Turning rows into blocks and back. It talks to the database through a small interface of its own. The change queue, file parts and part work, by which another crate owns tables in the library file and reaches them on the storage thread (`docs/design/storage.md`). | A database driver, a statement that names a sync engine's table |
| `notebook-store-sqlite` | SQLite, on the storage thread | Queries of its own |
| `notebook-library` | The open library in memory: which blocks are loaded, with a revision that says when they changed, which edits are unsaved, and when to save. The one place a patch changes the open library (ADR 0003), through `notebook-editing`'s one applier, and where a remote change is taken in, after saving the edits it meets. | Layout, drawing, platform types, a merge rule |
| `notebook-view` | The geometry of a notebook view: note views and their margins, note heights, the notebook height, block tops, the viewport offset and the viewport anchor. Pure arithmetic. | Text, drawing |
| `notebook-drawing` | Blocks to display lists: text, list markers, the selection, the caret, note separators and note dates; the text layout environment and the type settings the typography is made from. A block's layout keeps what the block last drew | Input handling |
| `notebook-editor` | What input means: the table of actions, typing, selection gestures, caret movement, edge scrolling while selecting and list drag. The interface model and the one function that applies an action to it (ADR 0014). It holds the input text that the platform's text input queries and its unit boundaries (ADR 0007); `notebook-app` answers the queries with them, since the document reads the loaded blocks, the layouts and the selection the app holds. | Storage, drawing, platform calls |
| `notebook-toolbar` | The toolbar, built from the interface kit's views, whose presses send actions | Another part's state |
| `notebook-notes-sidebar` | What the notes sidebar shows: its header, the notebook switcher, search and the note list, built from the interface kit's views, whose presses send actions (`docs/design/sidebars.md`) | Another part's state, and where the sidebar lies |
| `notebook-info-sidebar` | What the info sidebar shows, as views: where each note's header sits beside its note, and the header's lines (`docs/design/sidebars.md`) | Another part's state, and where the sidebar lies |
| `notebook-settings-pane` | The settings pane's set-up function: its page, groups and rows, built from the kit's views, and the actions they send (`docs/design/settings.md`, "The settings pane") | Another part's state, and where the pane lies |
| `notebook-app` | Puts the parts together as the kit's app: the root's set-up, the stamping of the interface model, the handling of news about the app, the notebook view's leaf, the appearance preview and its leaf, and the shell, which turns input into actions, applies them, and carries out the edits and asks they give back. With part timing's switch on, as in the speed measurement's build or through its own feature `part-timing` for its tests, it times drawing the notebook view inside each stamp, making the menu bar, the shell's steps of a frame's advance, and the shell's steps of typing over a range, reading the selection, waiting for storage and applying the typed text, and the kit times each of the toolbar's views that a pass of the layout or drawing visits (rule 29). The only crate that sees all of them. | Platform calls |
| `sync-protocol` | The sync server's protocol as plain data: routes, request and reply bodies, base64url, cursors and results. The client's cryptography in RustCrypto crates: the derived keys, the envelope, the admission proofs, the device key, its id and the message it signs. Nonces, keys and times are passed in (`docs/design/sync.md`). | Input or output, time, randomness, Notebook types |
| `notebook-sync-contract` | The sync contract: the messages between the app and whatever syncs it, the sync status, the key store requests, and the app's end, `SyncEngine`, over a `SyncEngineLink` (ADR 0019). Not a crate of the engine. | Behaviour, an engine's types, the host contract |
| `notebook-merge` | The merge rules of sync: a notebook, a note and a block merged three ways against the copy last agreed, both versions of overlapping text kept as two blocks, formats for each character, the deleted state, numbered notebook names, the order key kept by the smaller id, and the later of two synced values of a setting. Pure values, used by `notebook-sync` alone (`docs/design/sync.md`, "Merge rules"). | Storage, the network, payloads |
| `notebook-sync` | The sync engine: records and their payloads in their canonical encoding; the rounds that pull, apply and push, as a state machine with no input or output (`SyncRounds`); its part work and the receipt of a remote change; and its file part `sync`, with the three `sync_` tables and every statement on them in one module (`docs/design/sync.md`, "Crates"). | Input or output, threads, a statement that names a table of storage's |
| `notebook-sync-net` | The sync engine's end of the sync contract in the programs: the sync thread, which runs `notebook-sync`'s rounds against the server, with their backoff and the lifecycle, and reaches the library file by part work; the socket thread, which keeps the WebSocket and its ping; the network client behind `SyncServer`, over HTTPS through ureq and the socket through tungstenite, with TLS through rustls and ring; and where a program finds the server's address (`docs/design/sync.md`, "The sync thread") | Merge rules, queries |
| `notebook-test-support` | Generated libraries, fixtures, the script runner, the scenarios of frame layers the test host runs as an iPhone, which `measure-layer-scenarios` draws on the graphics card behind the feature `graphics-card`, the multi-device harness, which steps each device's sync engine with no thread on one in-memory server, and `read-sync-library`, which the tools run to read what a library file holds of sync | Shipped code |
| `sync-test-server` | The sync server in memory, behind `sync-protocol`'s `SyncServer`: the Worker's rules on records, versions, tombstones, pages, cursors, quota, throttling, admission and sessions, with knobs a test turns; and the contract scenarios, which it and the real Worker pass alike (`docs/design/sync.md`, "Testing") | Shipped code |

The programs in `apps/` hold a `main` that hands `notebook-app` to a host, and no logic.

One part is not Rust: the sync server, a Cloudflare Worker in TypeScript in `services/sync` (ADR 0018). It is the
repository's second toolchain: Node 24 or later, pnpm at the version its `package.json` names, wrangler, and vitest
with Miniflare for its tests, all locked in its `pnpm-lock.yaml`. It shares no code with the crates, and the Rust
client meets it only over HTTP and its socket, so no crate depends on it and no check of `layers.toml` covers it.
`livetree task sync-worker-test` runs its type checks and tests, outside `cargo xtask check` and `verify` (a push
whose commits change sync code also runs `notebook-sync-net`'s tests against it, ADR 0018),
`livetree task sync-worker-dev` runs it locally, and `livetree task sync-worker` runs the contract scenarios of
`sync-test-server` against its test build under `wrangler dev` (`docs/tasks.md`).

`sync-protocol`, `notebook-merge`, `notebook-sync`, `notebook-sync-net` and `sync-test-server` are the crates of the
sync engine, and `notebook-app` sees them only through `notebook-sync-contract`: the programs make the engine with
`notebook-sync-net` and hand the app its end.

Code that only a test or a test tool runs, such as a driven window, a trace of scrolling or the iPhone's scenario
hooks, lives in a test-only
crate, which the programs that ship cannot depend on (ADR 0016, `docs/design/host-crates.md`).

### Layers

A crate depends only on crates in a lower layer.

```
6  notebook-desktop    notebook-ios         notebook-ios-scenarios    notebook-ios-measuring    notebook-script-driver    xtask
5  notebook-app
4  notebook-toolbar    notebook-notes-sidebar    notebook-info-sidebar    notebook-settings-pane
3  notebook-editor     notebook-drawing     interface-kit    notebook-sync
2  notebook-library    notebook-view        text-layout     host-contract    notebook-sync-contract
1  notebook-editing    notebook-settings    notebook-store       notebook-merge    drawing
0  notebook-model      geometry         sync-protocol    reactive-values    part-timing

adapters, used only by layer 6 and by tests:
   host    host-apple    host-ios    host-linux    host-macos    host-shared    host-test    drawing-skia    notebook-store-sqlite    notebook-sync-net

used only by tests and tools:
   notebook-test-support    notebook-graphite-comparison    host-driving    host-ios-scenarios    notebook-measuring-build    host-test-apps    stored-images    sync-test-server
```

`layers.toml` is the authority, and `cargo xtask check` fails when this picture differs from it. `notebook-desktop`
and `notebook-ios` are the programs in `apps/` that ship, `notebook-script-driver` is the developer program that runs
a script against the real program (`docs/design/driving-a-host.md`), `notebook-ios-scenarios` is the iPhone program
the text input scenarios install (`tools/ios-scenarios/`), `notebook-ios-measuring` is the measuring build
(`docs/installing.md`, "The measuring build"), and `xtask` holds the checks. Those four are tools, the
only programs that may use the test-only crates. The file also lists the
kit crates and which crates may see each heavy library, the folders where `unsafe` may appear, and the crates of
the sync engine.

### Rules a check enforces

1. A crate depends only on crates in a lower layer.
2. A kit crate never depends on a `notebook-` crate.
3. Heavy libraries appear only in the crates that wrap them: windowing libraries in `host-linux` and
   `host-driving`; `ash`, the Vulkan binding, in `drawing-skia` alone, reaching the Linux hosts only through it;
   Skia in `drawing-skia` alone; Apple bindings in `host-apple`, `host-macos`, `host-ios`, `host-driving`,
   `host-ios-scenarios` and `notebook-measuring-build`, Metal's in `drawing-skia` too, and in `host-linux` only as
   the windowing libraries reach them; the SQLite driver in `notebook-store-sqlite`; the text layout library in
   `text-layout`; Taffy, the layout library of views, in `interface-kit` alone, pinned to one release; the
   cryptography and JSON libraries in `sync-protocol`, and in `notebook-sync`, `notebook-sync-net` and the test-only
   `sync-test-server`, which reach them only through it; the network libraries, ureq, tungstenite, rustls and ring,
   in `notebook-sync-net`. All but `text-layout`, `interface-kit` and `sync-protocol` are adapters or test-only, so
   those heavy libraries and the Notebook code are two trees that meet only in the programs and the tests, which
   keeps builds fast. `sync-protocol`'s libraries and Taffy are Rust alone and small; `sync-protocol` sits at layer 0
   so that the server in tests and the client share it, and no Taffy type shows in `interface-kit`'s interface.
   Skia's Graphite engine is built only behind the Graphite comparison's build switch, the features
   `graphite-vulkan` and `graphite-metal`: with no build switch on, nothing in the workspace's build turns on
   Graphite in skia-safe or skia-bindings, so no crate of the app or the hosts carries it
   (`docs/open-questions/0013-graphite.md`).
4. Database queries appear only in `notebook-store`, and in `notebook-sync`'s module of statements for its own
   tables, `src/sync_tables.rs` (ADR 0019). No check keeps a part's statements to its own tables
   (`docs/not-yet.md`). No file under `tools/` names the engine's tables, `sync_library`, `sync_records` or
   `sync_held`: a tool reads them through the `read-sync-library` program of `notebook-test-support`.
5. A check for the platform (`cfg(target_os)` and the like) appears only in the hosts' own crates and the test-only
   crates that drive one host on its platform (`host-driving`, `host-ios-scenarios` and `notebook-measuring-build`),
   which `layers.toml` lists under `platform-crates`. Everything else asks about a host ability (ADR 0006).
6. `unsafe` appears only in the folders that talk to code outside Rust, each listed by name in `layers.toml`.
7. Every crate except the adapters compiles for the web and for Android, so neither is designed out.
   The check runs the linter for `wasm32-unknown-unknown` and `aarch64-linux-android`, and for
   `aarch64-apple-darwin` and `aarch64-apple-ios` with the adapters and the test-only platform crates added, so the
   hosts' Apple code is checked from Linux. It leaves out the programs, the tools and the other test-only crates,
   which never ship there, and what
   `docs/research/apple-check-from-linux.md` says cannot be checked without a Mac.
8. A source file stays under about 500 lines and a test file under about 800. A crate stays under about 20,000
   lines; one that passes that is split along a concept.
9. A function stays under about 60 lines and takes at most 5 parameters, with a limit on branching, and the linter runs
   with every warning treated as an error.
10. Comments are only `///` docs on public items, the `//!` doc at the top of a crate's root file (a library's
    `lib.rs`, a program's `main.rs` or `src/bin` file, a test program's `tests/main.rs`, a build script's `build.rs`), which `missing_docs` asks
    for, and `// SAFETY:` notes on `unsafe` blocks. A `//!` anywhere else fails.
11. Only the interface kit talks to the host about scrolling. Every region that scrolls is moved by an
    `interface_kit::KitScroller`, so no crate but the kit crates, the adapters, the test-only crate and the tools
    names a host's scroller: `Scroller`, `SetScroller`, `RemoveScroller` or `ScrollerMoved` (ADR 0015).
12. The app sees sync only through the sync contract. A crate of the sync engine, listed under `sync-engine` in
    `layers.toml`, is depended on only by the engine's other crates, by the programs and tools of the top layer,
    which make the engine and hand the app its end, and by the test-only crates, in tests too. So the app, the
    library, the editor and the sidebars cannot name the engine's server, its merge or its tables, and another
    engine can take its place without changing them (ADR 0019).
13. A script under `tools/` runs a heavy cargo command (`build`, `check`, `clippy`, `doc`, `run`,
    `test`, `bench`, `nextest`, `xtask`, `rustc`, `rustdoc`, `fix`, `install`, `miri`, and their one-letter
    forms) only inside livetree's queue, so no build of a script takes the machine from the other agents. A command
    is inside it when it is given to `livetree task ... --`, when its script is the command of a task in `.ltconf`
    or is run only by scripts inside it, or when its script refuses to run outside a livetree job with
    `[ -n "${LIVETREE_JOB_TOKEN:-}" ] || exit ...` (or `|| { ...; exit ...; }`) before its first heavy command, as
    one meant to be run by hand through `livetree task` does. A script that runs a task's script, which runs heavy
    commands, gives that call to `livetree task ... --` or is inside the queue itself. Cargo's options before the
    command, such as `--color always`, and command substitutions inside double quotes are read; arithmetic is
    not. A `--version` and the light commands, such as `fmt`, `vendor` and `metadata`, may run anywhere.
14. No text file git tracks holds a conflict marker: a line that starts with seven `<`, `>` or `|` and then a space
    or nothing, or a line of exactly seven `=`. Such a line in a Markdown file right under a line of text underlines
    a heading, so the check passes it there; the markers around it still fail. `cargo xtask check --docs` runs it
    too, with the checks that read Markdown alone.
15. Each task in `.ltconf` has its row in `docs/tasks.md`: a table row whose first cell names `livetree task
    <task>`, or, for a task named `<family>-<rest>`, the row of `livetree task <family>` naming the task in a code
    span, as the `speed` row names `speed-typing`. Each `livetree task <task>` that a table of `docs/tasks.md` or
    `AGENTS.md` names, and each bare task named in a code span after it in a row's first cell, is in `.ltconf`.
16. A program holds a `main` and no logic, which goes into a crate below it. A program's `src/main.rs` under `apps/`
    holds its `//!` doc, `use` lines, `const` items and functions that put the crates below together; it has no
    `mod`, no type, `impl`, trait, `static` or macro of its own, no loop (`for`, `while`, `loop`) and no `match` of
    more than two arms. A program has no `src/lib.rs`, which would hold logic beside its `main`, and nothing under
    `src/bin/`, which would hold a second program. Since `main.rs` declares no `mod`, that file is the whole
    program.
17. A kit crate holds no Notebook names, in its tests too: no string literal holds an app identifier, which is
    anything starting `com.maoniva.` or `com.avinoam.`, the starts of the app data folders' names, and no identifier
    or string literal holds a name starting `Notebook`, such as `NotebookView`, a class the host registers. A kit
    crate takes such a name from the program, and its examples and tests name `com.example.app`. The word
    `Notebook` alone or `Notebooks`, as in sample text, passes.
18. No `fn` takes a tuple as one parameter, as a tuple pattern (`fn place((x, y): (f32, f32))`) or as a parameter
    whose type is a tuple or a reference to one. Such a parameter gets round rule 9's limit of parameters; a
    function that needs more takes a struct. Tuples inside another type, such as `&[(u32, u32)]` or
    `Option<(u32, u32)>`, and closures' parameters pass; a tuple behind a type alias and a function inside a
    macro's body are not read. A failure's place is the file and the function, `fn <name>` or `fn <Type>::<name>`
    for one in an `impl` or trait, so an exception covers that function alone.
19. Nothing but a person's own use of the app reads or writes a protected data folder: a folder whose name holds,
    anywhere and in any case, one of the starts in `tools/protected-data-folders.txt`, this app's and the old apps',
    which hold the owner's real notes. That file is the one list: `notebook-store` builds `app_data_folders_holding`
    from it, and the guards `tools/protected-data-folders.sh` and `tools/protected_data_folders.py` read it to refuse a
    path in a protected data folder by its text or through links; the shell guard also refuses a path with `..` in it.
    The check `protected-data-folders` fails where code under `tools/`, `xtask/`, `crates/`, `apps/` or
    `.github/workflows/`, outside comments and Markdown, names such a folder: any of the old apps' starts, or the start
    the app's identifier shares written as a folder in a path. It also fails where a `.sh` or `.py` script under `tools/` names a data home,
    a data folder, a library file, a key store, the sync server's address file or a folder it is given with a
    default under `/var/tmp`, and neither sources the shell guard
    and calls it nor imports the Python one; whether it passes each path to the guard is left to review. A tool that
    runs the program on Linux gives it a scratch data home with `use_scratch_data_home`, and the measuring programs of
    `notebook-test-support` and the script driver refuse a library file in a protected data folder.
20. Each library file version is covered once. The upgrade steps of `notebook-store` (`UPGRADE_STEPS`) run from
    their first version to `LIBRARY_FILE_VERSION - 1` with no gap and no step listed twice, each reads its own
    `upgrades/from_version_<n>.sql`, and that folder holds no step the list leaves out; each version a step upgrades
    from has its saved file, `notebook-store-sqlite/tests/library-files/version-<n>.sqlite`, which a test reads with
    `include_bytes!`, and no file named `version-<n>.sqlite` is of another version; and `SCHEMA_HASHES` has exactly
    one line for each version from 1 to `LIBRARY_FILE_VERSION`. The check passes over a file named for more than its
    version, such as `version-15-with-a-saved-text-size.sqlite`, and scripts open copies of any of them. The tests
    already hold the last line to the tables a new file has and each listed step and saved file to what it builds;
    the check sees, before anything compiles, a step or saved file left out of a list and a version claimed twice
    after a merge. In a git repository that holds
    `crates/notebook-store`, a missing `library_file.rs` means it has moved, and the check cannot run.
21. A number raised by hand is not taken for two things. For each remote-tracking branch `origin/main`,
    `origin/phase-*` and `origin/spec-*` that `HEAD` does not already hold, read with git as last fetched, never
    checked out, the check fails when that branch and this tree give one number different meanings: a library file
    version with another hash of the tables in `SCHEMA_HASHES`, a step of the sync file part with other SQL, a decision
    record of `docs/adr/` or an open question of `docs/open-questions/` with another file name, or a rule of this list
    that no check here and there shares a name for. A decision record or open question number taken twice in this tree
    fails too. The branch that merges second takes the next number. It passes outside a git repository, and leaves out
    a rule's text, which is edited often, and the sync Worker's migration tags (`docs/not-yet.md`). In a git repository
    that holds `crates/notebook-store` it cannot run when a file or folder it reads the numbers from is missing, or
    when `SYNC_FILE_PART` is declared and none of its steps can be read, its `steps` list wrapped or not.
22. No identifier in the workspace's Rust holds words that a `GLOSSARY.md` entry lists under `_Not in code_`, as
    whole words in any case form (`SearchMatch`, `search_match`, `SEARCH_MATCH`) or with an `s` or `es` on a word,
    so `SearchResults` fails for "search result" while `ResearchMatch` passes for "search match". The field holds
    only the avoided words that have no right sense in code; the rest of `_Avoid_` is left to review. Comments,
    string literals and Markdown are not read, and `cargo xtask check --docs` runs it, since a glossary edit alone can
    break it. A field that wraps onto the lines after it is read up to a blank line or the next field, and in a git
    repository a `GLOSSARY.md` that cannot be read means the check cannot run. "Offset" on its own is left out of
    the field, since a scroll view's `offset()` is right, so the check also fails a function named exactly `offset`
    or `offsets` whose return type names `TextOffset`, the sense the Text offset entry avoids.
23. A script expectation of what a frame drew reads the frame's display list, never the app's record of what it
    meant to draw, which would only report the app's own belief back to it (`docs/design/scripts.md`, "What the frame
    drew"). So in the script runner, `notebook-test-support`'s `src/script/`, no function calls a record of a drawing:
    a public method of `notebook-app` with the word `drawn` in its name, such as `drawn_blocks`, `blocks_drawn_at` or
    `selection_rects_drawn`, or `block_text_offset`. The check after every frame (`run/frame_record_checks.rs`),
    which compares those records with the display list, is the one place that reads them. A record of a state, such
    as the viewport offset, the bounce or the toolbar's opacity, is read through an exception, which names the file,
    the function and the method, so that a new record is caught where it is first read.
24. A crate of the sync engine exports nothing that only its own tests use (`CODING_STANDARDS.md`, Tests). Each name
    its `src/lib.rs` exports, by a `pub use` or as an item declared `pub` there, is reached through the crate's own
    path, such as `sync_protocol::Route` or `use sync_protocol::{Route}`, in a `.rs` file of another workspace
    member outside a `tests` folder, or has its line in `exceptions.txt`, whose reason says why the tests cannot see
    the behaviour without it. An item of the same name in another crate does not count. What a glob or a `pub mod`
    exports, a name reached through a glob import, a macro's body or another name for the crate, and public methods,
    fields and variants are left to review (`docs/not-yet.md`).
25. A crate names each workspace crate it depends on. Each path dependency on a workspace crate in a crate's
    `[dependencies]` or `[dev-dependencies]` is named, with `-` as `_`, in some `.rs` file of that crate, or has its
    line in `exceptions.txt`, since a dependency between crates is a decision and one nothing uses still costs every
    build that links it. Any identifier of the crate's name counts, under `tests/` too, and a crate renamed in
    `Cargo.toml` or given another library name is not read (`docs/not-yet.md`).
26. An exception that puts something off names its row of `docs/not-yet.md`, so that what is put off is listed
    where the next change looks for it. A reason in `exceptions.txt` that says `until`, `for now`, `later`, `yet`,
    `waits on` or `put off`, outside the words `docs/not-yet.md`, holds `(docs/not-yet.md, "<words>")`, and
    the words, at least 3 of them, in any case and spacing, are inside one cell of a row of that file's tables; a reason that names words no row holds
    fails too. Other words for putting something off are left to review (`docs/not-yet.md`).
27. Screen code keeps a handle only in its own scope's closures, its props and its children, and screen code is
    functions (ADR 0021). Screen code is the crates `layers.toml` lists under `screen-crates`: the four screen
    crates, `notebook-app` and `host-test-apps`. The check `handle-escapes` reads the written types of their `src/`
    and fails on a handle (`Reactive`, `Derived`, `Worker` or `Mapped`) inside `RefCell`, `Cell`, `OnceCell`,
    `OnceLock`, `LazyLock`, `Rc`, `Arc`, `Weak`, `Mutex`, `RwLock`, a collection, an array, a slice or another handle,
    written as a type or a turbofish; in a field of a type whose name ends in `Model` or
    `Action`; in a `static` or a `thread_local!`; on a type that implements the kit's leaf trait, `Leaf`; and on a
    call of the kit's own `new_for_kit`, `derived_for_kit`, `get_untracked_for_kit`, `set_up_in_scope_for_kit` or
    `on_key_for_kit`, which make and read values that need not be `Send`, set a view up later in its scope and give a
    view a key function that captures values. A `Mapped` handle is a
    handle with a plain function and holds its source, so it passes where a handle does. A return type and the
    arguments of a callback type such as `dyn Fn(Reactive<u32>)` are not read, so a helper that makes values in its
    caller's scope and returns their handles is allowed, as long as it writes no holder of handles in its body, such
    as a `let rows: Vec<Reactive<u32>>`, which fails there as anywhere.
    The two leaves outside the kit, the notebook view's and the appearance preview's (#710), are in `notebook-app`,
    with a line each in `exceptions.txt`. A handle whose type is inferred, behind a type alias or a renamed
    import, a handle inside a type of the crate's own held in a holder, and a holder in a return type are not seen
    (`docs/not-yet.md`).
28. The crates on the interface thread do no blocking work. A crate `layers.toml` lists under `no-blocking-work`,
    `reactive-values`, `part-timing`, `interface-kit` and the four screen crates, depends on no crate under `blocking-work`,
    `notebook-store`, `notebook-store-sqlite`, `notebook-library` and `notebook-sync-net`, directly or through
    another crate, in its tests too; and its `src/` names no `std::fs`, `std::net`, `unix::fs`, `unix::net` or `thread::sleep`,
    following a renamed or glob import of `std` or `std::thread`. Such work goes
    to a worker value or to the storage thread. `notebook-app`, which owns the storage thread, is not covered, and
    the waits it makes on the interface thread are listed in `docs/not-yet.md`, as is what the check does not read.
29. Part timing is built only behind its build switch: the workspace's build with each crate's default features,
    its tests included, never turns on `part-timing`'s feature `on`. `notebook-desktop`'s feature `part-timing`
    turns it on, which the speed measurement's build (`build_programs` in `xtask/src/speed/measuring.rs`) turns on
    in a cargo call of its own. `interface-kit`'s, `host-shared`'s, `host-linux`'s and `notebook-app`'s features
    `part-timing` turn it on too, for their own tests alone, and only `livetree task verify` turns those on. `verify`
    runs clippy and the tests of `part-timing` with `on`, and of `interface-kit`, `host-shared`, `host-linux` and
    `notebook-app` with their features, each in a cargo call of its own. Those crates time their parts with the switch
    alone, not with their own features, so the speed measurement's build times them through `notebook-desktop`'s
    feature, which turns the switch on for every crate in the build. So no shipped build times a part, and with the
    switch off `time_part`, `time_part_and_its_steps` and `time_step` only call the part or the step. That no crate
    but these five has a feature that turns it on is left to review.
30. A crate `layers.toml` lists under `no-settings`, `notebook-drawing`, `notebook-view` and `interface-kit`, never
    depends on `notebook-settings`, directly or through another crate, in its tests too, though the layers would allow it. `notebook-app` turns the
    settings in effect into the values those crates are given (`docs/design/settings.md`, "How the settings reach
    the views").
31. The program's switches of frame layers are built only behind a build switch: the workspace's build with each crate's
    default features, its tests included, never turns on the feature `layer-switches` of `notebook-desktop`,
    `notebook-script-driver`, `notebook-ios-measuring`, `host-driving`, `host`, `host-linux`, `host-macos` or `host-ios`.
    Only `livetree task layer-scenarios`, which builds `notebook-desktop`, `tools/layer-scenarios-mac.sh`, which builds
    the script driver that runs the Mac app, and `tools/layer-scenarios-simulator.sh` and
    `tools/share-iphone.sh --measuring`, which build the iPhone's measuring build, build with it, each in a cargo call of
    its own. A person may also build
    `notebook-desktop` with it by hand on the Mac, to try a switch, and `livetree task verify` runs clippy and the tests of
    `notebook-desktop`, `notebook-script-driver` and `notebook-measuring-build` with it. So the program people run takes none of the switches, and neither switch is a setting of the app (`docs/design/frame-layers.md`, "The two switches"). The
    parser of the options, `FrameLayerSwitches` in `notebook-app`, is always built, since `measure-layer-scenarios` and the
    script runner's `layers off` and `layers on` share its names of the kinds; the program without the feature never calls it, which
    `notebook-desktop`'s tests show. So are `FrameLayerDrawing` in `drawing-skia` and `LayerDrawing::draw_layer_groups_as` in
    `host-apple`, which the hosts start with their default. That no other feature turns the switches on is left to review.

An exception to any rule is one line in `exceptions.txt`, naming the check, the place and the reason. Nothing is
switched off at the spot in the code. `cargo xtask check` runs every check, and `cargo xtask check <name>` runs one.

## How a change flows

The interface only sends out actions, applying an action changes the interface model, produces edits, or both, and
drawing a frame changes neither (ADR 0014, `docs/design/interface-model.md`). One keystroke, from the key to the
screen:

1. The platform tells the host that text was typed. The host passes it to `notebook-app` through the host contract,
   as a request to replace a range of text.
2. `notebook-app` turns the request into an action, "type this over that range", with the range as text positions
   through `notebook-editor`'s input text. A key, a toolbar control, a press or a reply from a host service turns
   into an action here too.
3. `notebook-editor` applies the action to the interface model, reading the loaded blocks and their layouts. It
   plans the edit it makes with `notebook-editing`, which turns an edit into a patch and its inverse as a pure
   function of the loaded blocks, and gives back the planned edit and what to ask of the host. When the action
   needs blocks that are not loaded, it changes nothing and says which, and `notebook-app` reads them and applies it
   again.
4. `notebook-app` carries out what came back. `notebook-library` applies the patch, records the undo step, marks
   the blocks unsaved and schedules a save. Then the kit's app stamps the interface model: it writes each field into
   its reactive value, and a value whose field did not change stays as it was (`docs/design/interface-model.md`,
   "The model's reactive values").
5. `text-layout` lays out the changed block, and `notebook-view` updates its note height and the block tops below
   it.
6. Before drawing, `notebook-app` advances what moves with time: momentum, edge scrolling, a list drag's slides,
   the reads around the viewport, the toolbar's place, and the model is stamped again. Then the kit draws the view
   tree: a view's measuring and drawing are derived values, worked out again only when a value they read changed,
   and the kit asks the host for a frame only then. The notebook view's leaf in that tree draws through
   `notebook-drawing` from the models and the view without changing them, and the host presents one frame.
7. Later, on the storage thread, `notebook-store` writes the unsaved blocks.

Undo is an action too, and applies an inverse patch at step 4. Undo and Redo of a note's deletion apply no patch: they
bring the note back from Recently Deleted, or move it there again, with its blocks as they are
(`OpenLibrary::undo_note_deletion`, `redo_note_deletion`). Sync arrives at step 4 too: the sync engine hands
`notebook-app` a remote change through the sync contract, `notebook-library` saves any unsaved edit it would meet, has
storage write it, and applies what was written as a patch that is not an undo step (`docs/design/sync.md`, "Applying a
slice"). A move of the selection it causes is an action.

One edit is still planned outside an action: an empty library's first note, which `notebook-app` plans and applies
itself (`docs/not-yet.md`, "The interface model").

Time and randomness are passed in from outside, so a test can run the whole path with a fixed clock and fixed ids.

## The host contract

`docs/design/host-contract.md` fixes the details in Phase 0, before any host is written. These points are settled:

- **Frames on demand.** The app draws when the host asks, once per screen refresh that needs it. There is no loop
  that redraws while nothing changes.
- **Text input is a document the platform queries** (ADR 0007). A focused text field in the interface kit uses the
  same path, so it gets input methods the same way the editor does.
- **Scrolling.** A host that has its own momentum scrolling keeps one platform scroller for each scroller the app
  names, and reports where each is. Otherwise the shared code supplies the momentum. Either way, only the app moves
  a scroller on its own initiative, and each such move says how it is applied. The kit scroller hides which of the
  two a host does, and nothing else in the app talks to the host about scrolling
  (`docs/design/scroll-view.md`, ADR 0015).
- **Host services answer by message.** Anything that answers later, such as a file dialog, is a request out and an
  event back, which keeps the app predictable under test.
- **Host abilities replace platform checks.** Touch behaviour, for example, depends on "the pointer is a finger",
  so it can be tested on Linux.
- **The app names the views to warm up with.** `App::warm_up_display_list` gives display lists of the app's own
  views, one by number, which a host draws off the screen after its first frame so that the graphics card's
  pipelines are compiled before a frame needs them (#497); the macOS and iOS hosts draw each first on a renderer of its
  own thread, so that Metal compiles there and not on the main thread (#521). It is the contract's one part that serves the renderer
  alone; the app's list is in one module of `notebook-app`, the scheduling in `host-shared`'s `warm_up`, and the
  drawing behind `FrameRenderer::warm_up`. Removing the warm-up removes the two methods and every place that serves
  them:
  - `notebook-app`: `shell/sidebars/warm_up.rs` with `shell/sidebars/warm_up/`, the call to it in `notebook_app.rs`,
    `notebook_app/warm_up_dialog.rs`, `RootValues::warm_up_dialog` and its dialog over the views of `root` in
    `notebook_app.rs`, its stamp in `notebook_app/stamping.rs`, `ShownSidebars::warm_up_dialog` in
    `shell/sidebars.rs`, the forwarder in `drift_log.rs`,
    `keep_note_list_in_place_showing`'s sample notes in `shell/note_list.rs`,
    `KeptFrame`'s `Clone` in `shell/kept_frame.rs`, and `toolbar_width`'s widening to `pub(super)` in
    `shell/toolbar.rs`; `interface-kit`'s `view_tree/kit_app/warming_up.rs` (`KitApp::warm_up_display_list`), which
    draws the kit's views for it, and `view_tree/still_views.rs` with `view_tree/node/still_looks.rs` (`StillViews`), which
    draw a bar held or scrolled with no events, `KitScroller::name`, `NodeScroller::is_named`,
    `NodeLayering::declare_none` and `with_frame_time`; `notebook-toolbar`'s `still_toolbar_bar` and
    `Toolbar::control_names`; `notebook-test-support`'s forwarder in `watched_app.rs`; and `TestHost::warm_up` in
    `host-test`.
  - `host-shared`: `warm_up.rs` (`WarmUp`) and `FrameLog::warm_up_drawn`.
  - The hosts: `host-linux`'s `event_loop/warming_up.rs`, `WindowHost::warm_up_display_list`,
    `WindowDrawing::warm_up`, the call to `RendererPreparation::for_warm_up` in `WindowDrawingPreparation::start`
    and the `programs built from memory` line of `log_compiled_programs`; `host-apple`'s `warm_up_steps.rs`, `warm_up_thread.rs`,
    `LayerDrawing::warm_up`, `LayerDrawing::warm_up_step` and `WarmUpStep`; `host-macos`'s `host_view/warming_up.rs`; `host-ios`'s `scroll_view/warming_up.rs`,
    `scroll_view_activity.rs` (`ScrollViewActivity`, `ScrollViewMotion`), `FrameDrawing::warm_up_step`,
    `Running::warm_up`, `ScrollViewIvars::warm_up_step`, `Launch::first_use`,
    `IosOptions::first_use` and `tests/warm_up.rs`; and `host-driving`'s `linux/driven_window/warming_up.rs` with
    its `checks_the_warm_up` option, which the script driver sets from `NOTEBOOK_WARM_UP_CHECK`.
  - `drawing-skia`: the `warm_up` module and `FrameDrawing::warm_up_with`; on Metal, the closure
    `GraphicsCardRenderer::draw_onto` takes, which only the warm-up needs, and
    `GraphicsCardRenderer::warm_up_like`, `TextureLike`, `MetalTexture::like` and
    `GraphicsCardRenderer::off_screen_texture_like`; the programs kept in memory for the session,
    `vulkan/kept_pipelines/in_memory.rs` (`ProgramsKeptInMemory`) with `KeptPipelines::keeping_in_memory`,
    `RendererPreparation::for_warm_up` and `keeping_programs_in_memory_within`,
    `GraphicsCardRenderer::programs_in_memory` and `take_programs_built_from_memory`, which build a program Ganesh
    builds again for another clip, batch or render pass without compiling it; and the naming of compiled programs
    for the check: `KeptPipelines::nowhere` and `naming` with the descriptions it captures, `RendererSettings`,
    `RendererPreparation::naming_compiled_programs` and `GraphicsCardRenderer::take_compiled_programs`, with
    `WindowDrawing::log_compiled_programs` in `host-linux`.
  - The checks: `tools/warm-up-check-linux.sh` and its `livetree task warm-up-check`, and `speed first-use`'s lines on
    programs compiled after the warm-up in `xtask`.

## The interface kit

- **A tree of views set up by functions** (ADR 0021, `docs/design/components.md`). A screen, a component or a row is
  a plain function that runs once, its set-up, and returns a view built from the kit's builders. The kit keeps the
  views in a tree between frames, lays it out by Taffy through a style type of its own, routes pointers, scrolls,
  keys, the focus, text input, hit kinds and descriptions through it, and draws it in order. Leaves with logic of
  their own sit behind one trait, which no screen implements. It is a small framework of our own, built for this app
  and generalised no further until a second app exists.
- **What a view shows comes from reactive values** in `reactive-values`: an arena on the interface thread, whose
  values belong to scopes and are named by `Copy` handles. A view's measuring and drawing are derived values, run
  again only when something they read changed, so nothing tells a view to draw again. A read of a value whose scope
  was dropped panics, naming the value, where it was made, where it was read and the scope.
- **Handles stay in their scope.** A value holds only `Send` data, and the app's action type is `Send`, so no handle
  is kept in a value or an action. A component is set up by a plain `fn` given `Copy` props, values are made only
  during a set-up, and a view mounted away from its opener belongs to the opener's scope. Rule 27 keeps screen code
  from keeping a handle anywhere else, and rule 28 keeps blocking work off the interface thread.
- **State lives beside the screen that owns it** when it belongs to that screen alone: a store in the screen's scope,
  changed only by its own actions, sending actions only up. What is saved, synced or undone, and what more than one
  screen shares, stays in the interface model (`docs/design/components.md`, "Stores"). So does what a change from
  outside the screen must end, such as the text in the settings pane's field for a custom format, which a remote change
  ends.
- **Every view draws into a group with its offset**, and only a view that declares a layer, or is handed the
  layer of a pane that can be no layer group, gives its group a key and a content number
  (`docs/design/components.md`, "Slots").
- **Design values are data.** Colours, spacing, corner sizes, type sizes and timings live in one theme. A view
  reads the theme and never a literal value.
- **One place per view.** A part of the app never draws its own button.

## Frame layers

The renderer keeps the parts of a frame that the kit declares as layers and composes frames from them (ADR 0022,
`docs/design/frame-layers.md`).

**The kinds that declare a layer** are whatever is inside a running animation, and an overlay. The kit has taken four
other kinds off its list, `LayersOff::TAKEN_OFF`: the root, the content of a scrolled list and of a scroll view, the
notebook view's content, and the strip's panes with the desktop's side panels. A program turns them on only to measure
them.

**A kind must earn its place.** `livetree task layer-scenarios` runs seven scenarios with the layer and without. A
kind stays if its scenario is faster with it, by more than the spread between runs, on at least one of Linux, the Mac
app and the simulator, and no scenario is slower with it by more than that on any of them. One that fails is taken off
in the kit's list, never in the app or the renderer. The Mac app has five of the seven and the simulator
six, and their runs changed nothing in the list (#322, #323): animations are faster in the toolbar's fade on all three,
if by little on Linux since #923, and slower nowhere, and each kind taken off is slower somewhere. No scenario
judges overlays. A
layer for each note view in place of the notebook view's one failed too, so the notes are drawn in no layer (#320).
The runs are in `docs/speed-measurements.md`, "Frame layers".

**The memory limit is two screens**: between frames a renderer holds at most twice the current frame's width
times its height times four bytes of kept images, over every stretch it draws. It is the most any scenario keeps with
the kit's list on any machine, rounded up to a whole screen, and one screen more (#323). Should a kind come back on, it
is set again first: the panes alone keep 2.8 screens in the simulator. While it draws a frame it may hold up to
twice as much, or more just after the frame got smaller, since it lets go of images once the frame's last stretch is
drawn. Only kept images are counted; Skia's own caches keep their default budgets.

**Frame layers are held to two budgets**: the strip's pan and the notebook view's scroll ("Speed budgets"). On Linux
`livetree task speed` holds both. It draws the strip's pan off the screen at an iPhone's size, since the Linux program
takes no touches. With the kinds of frame layer the kit has on, neither the strip nor the notebook view is drawn as
one, so today the two hold what a pan and a scroll cost without a layer of their own.

## Threads and launch

Two threads, a third once a worker value is made, one more on the macOS and iOS hosts once spelling is checked, two
more when the program syncs, and no async runtime (ADR 0008):

- **Interface thread:** the host's main thread. The open library, the editor, layout and display lists live here.
- **Storage thread:** owns the one database connection. Requests go in and replies come back as messages. A file
  part's crate sends it part work on the same channel, which answers by itself (`docs/design/storage.md`).
- **Worker thread:** the interface kit's, in `reactive-values`, started by the first worker value that runs on it, not at launch. It
  runs pure computation for worker values one piece at a time and answers through the host's wake
  (`docs/design/components.md`, "Worker values").
- **Spelling thread:** the macOS and iOS hosts' own, started by the app's first request about spelling, not at launch.
  It asks the system's checker one text at a time (`docs/design/spelling.md`, "What each host does").
- **Sync thread** and **socket thread**, in `notebook-sync-net`, only when the program has a sync server's address:
  the first runs the rounds, blocking on each request, and the second blocks reading the WebSocket
  (`docs/design/sync.md`, "The sync thread").
- **Short-lived threads:** the renderer's preparation, which makes the graphics card's device ready at launch and
  ends, and on the macOS and iOS hosts the warm-up's thread, with a Metal renderer of its own, which ends once the app
  has no more warm-up views ("The app names the views to warm up with" above).

Launch runs the slow things side by side. The storage thread opens the file and reads the first screen of blocks
while the host opens the window and its surface. The interface thread then lays out one screen and
presents it once, with the viewport where it was left.

The launch path never scans the system's fonts, loads a spelling dictionary or builds anything that is not on
screen. It opens one font file of the system's, the emoji font its host names, by path, and maps it into memory.
With System chosen as the notes' font it opens the two files of the platform's own font in the same way.

## Geometry

Owning the layout engine makes these promises possible, and `notebook-view` exists to keep them:

- **Text a person is looking at never moves because of something off screen.** When heights above the viewport
  change, the viewport anchor keeps its block where it was. Where the blocks above turned out shorter than their
  estimate and that would need a viewport offset below 0, the difference stays as blank paper above the first note,
  put right only as scrolling takes it off screen.
- **A block is laid out before it can be seen,** so what is on screen is always exact.
- **Note heights are saved** for each text layout environment, so the notebook height is known at launch without
  loading every block.
- **Heights and offsets are whole pixels.** Only the drawing follows a host's scroller between them, to the device
  pixel, so that slow momentum moves the text as smoothly as the platform's own (`docs/design/scroll-view.md`).

## Storage

`docs/design/storage.md` holds the design and comes before the code. These points are settled:

- SQLite, with one row per block.
- Each row has a small number as its key for speed, beside the id made on the device. The number never leaves
  `notebook-store`.
- Text offsets are stored as UTF-8 bytes (ADR 0004).
- A version number is stored in the file and raised by hand whenever the tables change. A test fails if the tables
  change and the number does not. A file of an older number is upgraded in place, one step per version, after a
  copy of it is kept; a file of a newer number is refused, never misread.
- Only the tables and columns that the code uses are created. The note preview (#127) made `notes` again with all four of
  Phase 2's columns, as `docs/design/storage.md` asks.
- Anything worked out from blocks, such as a saved note height, can be rebuilt from the blocks.
- Every write queues what it changed in the change queue, in its own transaction, by triggers (#151).
- Another crate may own tables in the file as a file part with a version of its own, and reach them only by part
  work on the storage thread (ADR 0019).

## Identity

- **Name shown to people:** "Notebook". Where a text must tell it from the Swift app, "the Rust app".
- **Identifier:** `com.maoniva.notebook`.
- **Data folder:** named after the identifier, in each platform's usual place: `~/.local/share/` on Linux and
  `~/Library/Application Support/` on the Mac.

The identifier is new on purpose. `com.avinoam.notebook` belongs to the Swift app and holds the owner's real notes,
and `com.avinoam.notebook2` belongs to the TypeScript editor. This app never reads or writes either folder.

Until 23 November 2026 the identifier was `com.avinoam.notebook-rust`. The owner's free personal team made a Mac
profile for it, and an identifier belongs to one team only, so the paid team, which signs the iPhone app, could not
make the Mac profile that iCloud Keychain needs (#162, #192). Its folder keeps the copy of the owner's notes from
before the change, and the app treats it as another app's: any folder whose name starts with `com.avinoam.` or
`com.maoniva.`, other than the app's own, is one.

## Libraries

`docs/research/rust-stack.md` holds the survey behind these choices, with versions.

| Job | Choice | Seen only by |
|---|---|---|
| Text layout | parley | `text-layout` |
| Where a character ends in typed text, for the undo steps | icu_segmenter, the segmenter parley finds the same characters with, so that one typed and one Backspace deletes are alike. It is asked for at version 2.3, as parley's engine asks, so that cargo builds one for both; a parley that moves to another version takes this one with it. | `notebook-editing` |
| Renderer | Skia through skia-safe, pinned to one version with Ganesh: its processor target for tests, and Ganesh on Metal and Vulkan for the apps. skia-bindings, pinned to the same version, is named beside it only to give Ganesh a persistent cache, which skia-safe leaves unwrapped (rust-skia/rust-skia#1400), so that compiled pipelines can be kept between launches when a host is asked to (`docs/design/drawing-on-linux.md`). Its prebuilt files are fetched once by the setup scripts and read from a folder outside the checkout (ADR 0020, `tools/skia-binaries.sh`). | `drawing-skia` |
| Renderer in the apps | On Linux, Skia's Ganesh on Vulkan, onto a swapchain of our own on X11 and Wayland, presented when drawn, and on the software driver where no graphics card can present (ADR 0020, `docs/design/drawing-on-linux.md`). On macOS and iOS, Skia's Ganesh on Metal, with glyphs by Core Text, presented inside the scroll view's commit by `host-apple` (ADR 0010, ADR 0020, `docs/design/host-contract.md`). | `drawing-skia` |
| Vulkan on Linux, for Skia's swapchain of our own | ash, the plain Vulkan binding, with the window's handles read through raw-window-handle | `drawing-skia` |
| Renderer in tests | Skia's processor target, from the same drawing calls as its graphics card target, with glyphs by FreeType (ADR 0020) | `drawing-skia` |
| Windows on Linux | winit | `host-linux` |
| The clipboard on Linux | clipboard-rs, on X11, for representations named by any X11 target | `host-linux` |
| Apple platforms | AppKit and UIKit through objc2, written in Rust | `host-apple`, `host-macos`, `host-ios`, `host-driving`, `host-ios-scenarios`, `notebook-measuring-build` |
| The Mac's memory pressure | libdispatch's source for it, through dispatch2 | `host-macos` |
| Metal, for Skia's Ganesh engine on the Mac and the iPhone | objc2-metal: the device and the command queue in `drawing-skia`, which hears how the queue's commands ended in a block made with block2 and draws onto a texture its caller gives it, and presenting a layer's drawable after Skia's commands in `host-apple` | `drawing-skia`, `host-apple` |
| The time a thread itself has worked, for the time limit on derived values | rustix's `clock_gettime` of the thread's processor clock, safe Rust over the platform's call on Linux, Android and the Apple platforms | `host-shared` |
| Storage | SQLite through rusqlite, with SQLite built in | `notebook-store-sqlite` |
| Sync's cryptography | p256 (ECDSA), aes-gcm, hkdf and sha2 of RustCrypto, Rust alone so that they compile for the web and Android | `sync-protocol` |
| Sync's JSON | serde_json, on serde | `sync-protocol` |
| Sync's network | ureq for HTTPS, tungstenite for the WebSocket, rustls with ring for TLS, and rustls-platform-verifier for the platform's own check of certificates | `notebook-sync-net` |

The clipboard is clipboard-rs rather than the survey's arboard because arboard writes only text, HTML and images
on Linux, and the host contract's clipboard carries representations under any name, the app's own format among them.

A library that has not reached version 1.0 is pinned to an exact version and seen by one crate of ours, so an
upgrade touches one crate.

## Tests, and what each machine is for

The aim is that time on the Mac finds host bugs only. Everything else fails on Linux first.

| Level | What it proves | Where |
|---|---|---|
| Unit tests and tests with generated input | Edits, undo, order keys and row conversion. For any generated edit, applying the inverse patch restores the blocks exactly. | Linux |
| Storage tests | Every query, on real SQLite | Linux |
| Layout tests | Line breaks, caret places and hit tests as literal values, on the bundled fonts | Linux |
| Display list tests | What a view draws, as data. Pixels through `drawing-skia`'s processor target, Skia's, for the few cases where pixels matter. | Linux |
| Scripts on the test host | The whole app with no screen: keys, pointer, touch and scrolling in; display lists, requests and database rows out. Most behaviour tests live here. | Linux |
| Checks for other platforms | The shared code compiles for Apple, Android and the web | Linux |
| The real Linux app | Input methods, speed budgets, screenshots, and scripts run through the script driver, under a virtual screen | Linux |
| The sync Worker's tests | The server's routes, records, admission, sockets and limits, under Miniflare with a frozen clock, through `livetree task sync-worker-test` | Linux |
| The sync contract | The in-memory server and the Worker answer every contract scenario alike: against the in-memory server in `livetree task test`, against the Worker's test build under `wrangler dev` through `livetree task sync-worker` | Linux |
| The Mac | The macOS app and the iOS simulator | Mac, when it is free |

The first six levels need no screen, no graphics card and no waiting, so they run on every change. The last two
run only when a change could affect them.

## Speed budgets

Speed is a requirement: each measured part of the program is held to a budget, and a change that goes over one fails
`livetree task speed`. A budget is set from three runs, a fifth to a half above the slowest, so that a change that
slows the program down fails and the noise between runs does not, and a budget only tightens; raising one is asked of
the owner. The budgets are code, in `xtask/src/speed_budgets.rs`. Each budget that
`livetree task speed` holds is tied by the compiler to the measurement that reads it. The Mac's budgets for a scroll,
for a frame and for a cold open are not: `tools/compare-scrolling-mac.sh` and `tools/speed-mac.sh` read them by name
through `cargo xtask speed-budget`, and the script driver and the script refuse a run that lacks one only when they
run (`docs/not-yet.md`). The simulator's budgets for a frame are read the same way, by `tools/measuring-simulator.sh`,
and held to the measuring build's own sections: its pans, scrolls and typing, not its test draws. The runs every
budget was set from, with their dates, machines and tickets, are in `docs/speed-measurements.md`.

## Build speed

- **Heavy and stable below, edited and light above.** The graphics and windowing libraries compile once and are not
  rebuilt for a change to Notebook code (rule 3).
- **Wide, not deep.** Crates that sit beside each other build in parallel.
- **The daily loop needs no graphics card.** Tests of shared code run on the test host and `drawing-skia`'s
  processor target, and no test makes a device; the one check that does is its own task, `graphics-card-pixels`.
  The graphics card target is built with the feature `vulkan` on Linux, which `host-linux` turns on, so a build of the
  workspace on Linux links Skia's Ganesh and Vulkan files once, in an adapter below every Notebook crate (rule 3),
  into every test program that uses `drawing-skia`, without calling them.
- **One test program per crate,** because each test file is otherwise a separate link.
- **Libraries are optimised in the dev profile** (`opt-level = 2` for every package outside the workspace). Text
  shaping and SQLite built without optimisation made a script that scrolls the large generated library take over a
  minute; optimised, it takes under twenty seconds. They build once, so the cost is paid on a clean build only, and
  Notebook's own crates stay unoptimised for quick rebuilds.

## Risks

| Risk | What we do about it |
|---|---|
| A graphics card renderer's first launch compiles its shaders, a machine's graphics card may be slow or missing, and tests do not see the apps' pixels | The first launch is measured on each platform (ADR 0010). A driven window's frame is read back from the graphics card, and `docs/design/scripts.md` says how far the two renderers' pixels may differ |
| Input methods on the Linux desktop | Phase 0 tries the windowing library's support under a real input method |
| We own the caret, selection and scrolling everywhere except where a host does them | It is Phase 1's main work, built once in shared code and tested on the test host |
| The layout and drawing libraries are young and change often | Exact versions, one wrapping crate each, and an upgrade as its own ticket |
| The Mac is rarely free | Everything that can be proven on Linux is; Mac work waits in a queue and blocks nothing |
