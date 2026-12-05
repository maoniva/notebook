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
- **Scroll view**: the interface kit's control for one scroller, which uses the host's scroller where there is one
  and our own momentum where there is not.
- **Display list**: plain data that lists what to draw: runs of glyphs, fills, lines and clips. Shared code produces
  display lists and a renderer turns them into pixels.
- **Frame**: one drawn result, presented to the screen once.
- **Kit crate**: a crate that holds no Notebook types, so another app could use it. The host, drawing, text layout
  and interface kit crates are kit crates.
- **Generated library**: a library made by a tool from a fixed recipe, for tests, demos and speed checks.
- **Sync contract**: the one interface between the app and whatever syncs its library: the messages that pass between
  them, in `notebook-sync-contract` (ADR 0019, `docs/design/sync.md`, "The sync contract").
- **Sync engine**: the code behind the sync contract, which talks to the server, merges, and keeps its own tables in
  the library file. Its crates are listed under `sync-engine` in `layers.toml`, and nothing of the app depends on one.
- **Script**: a text file of input and actions that is run against the app through the test host, or against the
  real program through the script driver. `docs/design/scripts.md` gives its format.

## Crates

Libraries live in `crates/`, the programs in `apps/desktop` and `apps/ios`, the script driver in
`apps/script-driver`, the checks in `xtask/`, and developer tools in `tools/`. Crates that know what a note is carry
the `notebook-` prefix. Crates without it are kit crates.

| Crate | Owns | Must not contain |
|---|---|---|
| `geometry` | Points, sizes and rectangles, in pixels that do not depend on the screen's density | Anything else |
| `drawing` | The display list, as plain data, and `FrameRenderer`, the seam every renderer stands behind: draw this display list onto this target, where the target is pixels in memory for one renderer and a surface of the graphics card for another. A host draws every frame through it and names its renderer in one place. | A renderer |
| `drawing-vello` | Turning a display list into vello's drawing calls, once, and drawing them onto one of two targets behind `FrameRenderer`: pixels in memory on the processor (vello_cpu), on the calling thread, for tests, and a surface of the graphics card (vello_gpu through wgpu), for the apps, on a graphics card or on the software driver (ADR 0010). Only where it makes a surface does it hold what one platform's graphics library alone allows. Its graphics card libraries are built only with its feature `metal` or `vulkan`, which the hosts turn on for Apple targets and for Linux. | Anything else |
| `text-layout` | A styled paragraph in, lines out. Where the caret sits, which text offset a point hits, where a line starts and ends, and where characters and words begin and end. Fonts, loaded without scanning the system: the bundled ones, and the platform's emoji font that the host names, sized as the platform sizes it. The only crate that sees the layout library. | Notebook types |
| `host-contract` | The types and traits that pass between the app and a host. It depends on `geometry` and `drawing` and nothing else. | A platform's libraries |
| `host` | `window`, the one window of a desktop program on its platform's host: `host-linux` on Linux and `host-macos` on macOS, so that the program never checks the platform | Notebook types |
| `host-apple` | What the macOS and iOS hosts share: `ScrollerHost`, the rules for an app in a scroll view the host owns; the UTF-16 document; the key rule; child scroll views; drawing onto a Metal layer, and onto a second over the platform's selection views on iOS; the main thread's wake and the wake timer | Notebook types |
| `host-ios` | The host for iOS, on UIKit: its scene and `UIScrollView`, the platform's text input and gestures, the pasteboard and haptics, and the scene watcher a scenario tool is told of the scene by | Notebook types |
| `host-linux` | The host for Linux, on winit: its window, drawn on the graphics card through Vulkan, the window's input and input methods, and the X11 clipboard | Notebook types |
| `host-macos` | The host for macOS, on AppKit (ADR 0011): its window and `NSScrollView`, keys and text input, the pasteboard | Notebook types |
| `host-shared` | What every host shares: the frame log, the data folder rules, where each platform keeps its emoji font, the fallback preferences, the clipboard, haptics and key store traits, input method events and wheel deltas, and wakes from another thread | A platform's libraries |
| `host-test` | The test host | A window |
| `host-driving` | Driving a real host's window from a program: the driven windows of the Linux and macOS hosts, built from each host's `parts`, and on macOS recording, playing and comparing scroll traces, with the platform's own `NSTextView` to compare with | Shipped code |
| `host-ios-scenarios` | The iPhone's text input scenarios: the hooks a scenario script drives the app through, by the host's scene watcher, the recording of the scroll view, and the platform's own `UITextView` to compare with | Shipped code |
| `host-test-apps` | The small apps the hosts' tests run: one that records what its host sends it, one with a text document | A host |
| `stored-images` | Comparing a frame with its stored image: the one rule for how far a frame may differ by the renderer that drew it, which the script runner, the script driver and the tools that run the real program read, and which scripts' stored images `UPDATE_STORED_IMAGES` writes | A renderer |
| `interface-kit` | The controls: layout, hit testing, focus, animation, and the display lists that draw them. Its scroll view turns scrolling input into motion: wheel lines to pixels at the line length its owner gives, a finger's drag, momentum and bounce where the host has no scroller (ADR 0015). Its `Sidebars` divides the app area between a middle part and a sidebar on each side, moves the sidebars, and asks the host's window for room (`docs/design/sidebars.md`). | Notebook types |
| `notebook-model` | The values in the glossary's "What you write": ids, order keys, blocks, kinds, indents, spans, text offsets and text positions, selections, fragments, and the list numbering worked out from kinds and indents. Pure values. | Input or output, time, randomness |
| `notebook-editing` | Edits, the pure functions that plan an edit into a patch and its inverse, undo steps, and fragments for the clipboard | Storage, layout, threads |
| `notebook-store` | The tables and every database query but the sync engine's on its own tables. Turning rows into blocks and back. It talks to the database through a small interface of its own. The change queue, file parts and part work, by which another crate owns tables in the library file and reaches them on the storage thread (`docs/design/storage.md`). | A database driver, a statement that names a sync engine's table |
| `notebook-store-sqlite` | SQLite, on the storage thread | Queries of its own |
| `notebook-library` | The open library in memory: which blocks are loaded, which edits are unsaved, and when to save. The one place a patch changes the open library (ADR 0003), through `notebook-editing`'s one applier, and where a remote change is taken in, after saving the edits it meets. | Layout, drawing, platform types, a merge rule |
| `notebook-view` | The geometry of a notebook view: note views and their margins, note heights, the notebook height, block tops, the viewport offset and the viewport anchor. Pure arithmetic. | Text, drawing |
| `notebook-drawing` | Blocks to display lists: text, list markers, the selection, the caret and note separators | Input handling |
| `notebook-editor` | What input means: the table of actions, typing, selection gestures, caret movement, edge scrolling while selecting and list drag. The interface model and the one function that applies an action to it (ADR 0014). It holds the input text that the platform's text input queries and its unit boundaries (ADR 0007); `notebook-app` answers the queries with them, since the document reads the loaded blocks, the layouts and the selection the app holds. | Storage, drawing, platform calls |
| `notebook-toolbar` | The toolbar, built from interface kit controls that name actions | Another part's state |
| `notebook-notes-sidebar` | What the notes sidebar shows: its header, the notebook switcher, search and the note list, built from interface kit controls that name actions (`docs/design/sidebars.md`) | Another part's state, and where the sidebar lies |
| `notebook-info-sidebar` | What the info sidebar shows: where each note's header sits beside its note, and the header's lines (`docs/design/sidebars.md`) | Another part's state, and where the sidebar lies |
| `notebook-app` | Puts the parts together and implements the app side of the host contract: routes input to the gestures and controls that turn it into actions, applies them, and carries out the edits and asks they give back. The only crate that sees all of them. | Platform calls |
| `sync-protocol` | The sync server's protocol as plain data: routes, request and reply bodies, base64url, cursors and results. The client's cryptography in RustCrypto crates: the derived keys, the envelope, the admission proofs, the device key, its id and the message it signs. Nonces, keys and times are passed in (`docs/design/sync.md`). | Input or output, time, randomness, Notebook types |
| `notebook-sync-contract` | The sync contract: the messages between the app and whatever syncs it, the sync status, the key store requests, and the app's end, `SyncEngine`, over a `SyncEngineLink` (ADR 0019). Not a crate of the engine. | Behaviour, an engine's types, the host contract |
| `notebook-merge` | The merge rules of sync: a notebook, a note and a block merged three ways against the copy last agreed, both versions of overlapping text kept as two blocks, formats for each character, the deleted state, numbered notebook names and the order key kept by the smaller id. Pure values, used by `notebook-sync` alone (`docs/design/sync.md`, "Merge rules"). | Storage, the network, payloads |
| `notebook-sync` | The sync engine: records and their payloads in their canonical encoding; the rounds that pull, apply and push, as a state machine with no input or output (`SyncRounds`); its part work and the receipt of a remote change; and its file part `sync`, with the three `sync_` tables and every statement on them in one module (`docs/design/sync.md`, "Crates"). | Input or output, threads, a statement that names a table of storage's |
| `notebook-sync-net` | The sync engine's end of the sync contract in the programs: the sync thread, which runs `notebook-sync`'s rounds against the server, with their backoff and the lifecycle, and reaches the library file by part work; the socket thread, which keeps the WebSocket and its ping; the network client behind `SyncServer`, over HTTPS through ureq and the socket through tungstenite, with TLS through rustls and ring; and where a program finds the server's address (`docs/design/sync.md`, "The sync thread") | Merge rules, queries |
| `notebook-test-support` | Generated libraries, fixtures, the script runner, the multi-device harness, which steps each device's sync engine with no thread on one in-memory server, and `read-sync-library`, which the tools run to read what a library file holds of sync | Shipped code |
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
6  notebook-desktop    notebook-ios         notebook-ios-scenarios    notebook-script-driver    xtask
5  notebook-app
4  notebook-toolbar    notebook-notes-sidebar    notebook-info-sidebar
3  notebook-editor     notebook-drawing     interface-kit    notebook-sync
2  notebook-library    notebook-view        text-layout     host-contract    notebook-sync-contract
1  notebook-editing    notebook-store       notebook-merge    drawing
0  notebook-model      geometry         sync-protocol

adapters, used only by layer 6 and by tests:
   host    host-apple    host-ios    host-linux    host-macos    host-shared    host-test    drawing-vello    notebook-store-sqlite    notebook-sync-net

used only by tests and tools:
   notebook-test-support    host-driving    host-ios-scenarios    host-test-apps    stored-images    sync-test-server
```

`layers.toml` is the authority, and `cargo xtask check` fails when this picture differs from it. `notebook-desktop`
and `notebook-ios` are the programs in `apps/` that ship, `notebook-script-driver` is the developer program that runs
a script against the real program (`docs/design/driving-a-host.md`), `notebook-ios-scenarios` is the iPhone program
the text input scenarios install (`tools/ios-scenarios/`), and `xtask` holds the checks. Those three are tools, the
only programs that may use the test-only crates. The file also lists the
kit crates and which crates may see each heavy library, the folders where `unsafe` may appear, and the crates of
the sync engine.

### Rules a check enforces

1. A crate depends only on crates in a lower layer.
2. A kit crate never depends on a `notebook-` crate.
3. Heavy libraries appear only in the crates that wrap them: windowing libraries in `host-linux` and
   `host-driving`, graphics libraries in `drawing-vello`, and the renderer in `drawing-vello` alone; Apple bindings
   in `host-apple`, `host-macos`, `host-ios`, `host-driving` and `host-ios-scenarios`, and in `drawing-vello` and `host-linux` only as
   the graphics card and windowing libraries reach them; the SQLite driver in
   `notebook-store-sqlite`; the layout library in `text-layout`; the cryptography and JSON libraries in
   `sync-protocol`, and in `notebook-sync`, `notebook-sync-net` and the test-only `sync-test-server`, which reach
   them only through it; the network libraries, ureq, tungstenite, rustls and ring, in `notebook-sync-net`. All but
   `text-layout` and `sync-protocol` are adapters or test-only, so those heavy libraries and the Notebook code are
   two trees that meet only in the programs and the tests, which keeps builds fast. `sync-protocol`'s libraries
   are Rust alone and small, and it sits at layer 0 so that the server in tests and the client share it.
4. Database queries appear only in `notebook-store`, and in `notebook-sync`'s module of statements for its own
   tables, `src/sync_tables.rs` (ADR 0019). No check keeps a part's statements to its own tables
   (`docs/not-yet.md`). No file under `tools/` names the engine's tables, `sync_library`, `sync_records` or
   `sync_held`: a tool reads them through the `read-sync-library` program of `notebook-test-support`.
5. A check for the platform (`cfg(target_os)` and the like) appears only in the hosts' own crates, which
   `layers.toml` lists under `platform-crates`. Everything else asks about a host ability (ADR 0006).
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
11. Only the interface kit talks to the host about scrolling. Every region that scrolls is an
    `interface_kit::ScrollView`, so no crate but the kit crates, the adapters, the test-only crate and the tools
    names a host's scroller: `Scroller`, `SetScroller`, `RemoveScroller` or `ScrollerMoved` (ADR 0015).
12. The app sees sync only through the sync contract. A crate of the sync engine, listed under `sync-engine` in
    `layers.toml`, is depended on only by the engine's other crates, by the programs and tools of the top layer,
    which make the engine and hand the app its end, and by the test-only crates, in tests too. So the app, the
    library, the editor and the sidebars cannot name the engine's server, its merge or its tables, and another
    engine can take its place without changing them (ADR 0019).
13. A script under `tools/` or `.githooks/` runs a heavy cargo command (`build`, `check`, `clippy`, `doc`, `run`,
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
    a heading, so the check passes it there; the markers around it still fail. `cargo xtask check --docs` runs it,
    so a push of only Markdown files is checked too.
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
    The check `protected-data-folders` fails where code under `tools/`, `.githooks/`, `xtask/`, `crates/` or `apps/`,
    outside comments and Markdown, names such a folder: any of the old apps' starts, or the start the app's identifier
    shares written as a folder in a path. It also fails where a `.sh` or `.py` script under `tools/` names a data home,
    a data folder, a library file, a key store, the sync server's address file or a folder it is given with a
    default under `/var/tmp`, and neither sources the shell guard
    and calls it nor imports the Python one; whether it passes each path to the guard is left to review. A tool that
    runs the program on Linux gives it a scratch data home with `use_scratch_data_home`, and the measuring programs of
    `notebook-test-support` and the script driver refuse a library file in a protected data folder.
20. Each library file version is covered once. The upgrade steps of `notebook-store` (`UPGRADE_STEPS`) run from
    their first version to `LIBRARY_FILE_VERSION - 1` with no gap and no step listed twice, each reads its own
    `upgrades/from_version_<n>.sql`, and that folder holds no step the list leaves out; each version a step upgrades
    from has its saved file, `notebook-store-sqlite/tests/library-files/version-<n>.sqlite`, which a test reads with
    `include_bytes!`, and no saved file is of another version; and `SCHEMA_HASHES` has exactly one line for each
    version from 1 to `LIBRARY_FILE_VERSION`. The tests already hold the last line to the tables a new file has and
    each listed step and saved file to what it builds; the check sees, before anything compiles, a step or saved
    file left out of a list and a version claimed twice after a merge. In a git repository that holds
    `crates/notebook-store`, a missing `library_file.rs` means it has moved, and the check cannot run.
21. A number raised by hand is not taken for two things. For each remote-tracking branch `origin/main` and
    `origin/phase-*` that `HEAD` does not already hold, read with git as last fetched, never checked out, the check
    fails when that branch and this tree give one number different meanings: a library file version with another
    hash of the tables in `SCHEMA_HASHES`, a step of the sync file part with other SQL, a decision record of
    `docs/adr/` or an open question of `docs/open-questions/` with another file name, or a rule of this list that
    no check here and there shares a name for. A decision record or open question number taken twice in this tree
    fails too. The branch that merges second takes the next number. It passes outside a git repository, and leaves
    out a rule's text, which is edited often, and the sync Worker's migration tags (`docs/not-yet.md`). In a git
    repository that holds `crates/notebook-store` it cannot run when a file or folder it reads the numbers from is
    missing, or when `SYNC_FILE_PART` is declared and none of its steps can be read, its `steps` list wrapped or
    not.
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
   the blocks unsaved and schedules a save.
5. `text-layout` lays out the changed block, and `notebook-view` updates its note height and the block tops below
   it.
6. Before drawing, `notebook-app` advances what moves with time: momentum, edge scrolling, a list drag's slides,
   the reads around the viewport, the toolbar's place. Then `notebook-drawing` builds display lists from the models
   and the view without changing them, and the host presents one frame.
7. Later, on the storage thread, `notebook-store` writes the unsaved blocks.

Undo is an action too, and applies an inverse patch at step 4. Sync will arrive at step 4 too: the sync engine
hands `notebook-app` a remote change through the sync contract, `notebook-library` saves any unsaved edit it would
meet, has storage write it, and applies what was written as a patch that is not an undo step
(`docs/design/sync.md`, "Applying a slice"). A move of the selection it causes is an action.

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
  a scroller on its own initiative, and each such move says how it is applied. The interface kit's scroll view
  hides which of the two a host does, and nothing else in the app talks to the host about scrolling
  (`docs/design/scroll-view.md`, ADR 0015).
- **Host services answer by message.** Anything that answers later, such as a file dialog, is a request out and an
  event back, which keeps the app predictable under test.
- **Host abilities replace platform checks.** Touch behaviour, for example, depends on "the pointer is a finger",
  so it can be tested on Linux.

## The interface kit

- **Small and retained.** A tree of controls with layout, hit testing, focus and animation. It is not a general
  framework (ADR 0009).
- **Design values are data.** Colours, spacing, corner sizes, type sizes and timings live in one theme. A control
  reads the theme and never a literal value.
- **One place per control.** A part of the app never draws its own button.

## Threads and launch

Two threads, two more when the program syncs, and no async runtime (ADR 0008):

- **Interface thread:** the host's main thread. The open library, the editor, layout and display lists live here.
- **Storage thread:** owns the one database connection. Requests go in and replies come back as messages. A file
  part's crate sends it part work on the same channel, which answers by itself (`docs/design/storage.md`).
- **Sync thread** and **socket thread**, in `notebook-sync-net`, only when the program has a sync server's address:
  the first runs the rounds, blocking on each request, and the second blocks reading the WebSocket
  (`docs/design/sync.md`, "The sync thread").

Launch runs the slow things side by side. The storage thread opens the file and reads the first screen of blocks
while the host opens the window and its surface. The interface thread then lays out one screen and
presents it once, with the viewport where it was left.

The launch path never scans the system's fonts, loads a spelling dictionary or builds anything that is not on
screen. It opens one font file of the system's, the emoji font its host names, by path, and maps it into memory.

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
| Renderer in the apps | vello_gpu on the graphics card, through wgpu: Metal on macOS, presented inside the scroll view's commit; Vulkan on Linux, on X11 and Wayland, presented when drawn, and on the software driver where no graphics card can present (ADR 0010, `docs/design/drawing-on-linux.md`) | `drawing-vello` |
| Renderer in tests | vello_cpu, on the processor, from the same drawing calls (ADR 0010) | `drawing-vello` |
| Decompressing the pictures of Apple Color Emoji on iOS, which keeps them in Apple's `emjc` format compressed with LZFSE | lzfse_rust | `drawing-vello` |
| Windows on Linux | winit | `host-linux` |
| The clipboard on Linux | clipboard-rs, on X11, for representations named by any X11 target | `host-linux` |
| Apple platforms | AppKit and UIKit through objc2, written in Rust | `host-apple`, `host-macos`, `host-ios`, `host-driving`, `host-ios-scenarios` |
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
| Display list tests | What a view draws, as data. Pixels through `drawing-vello`'s processor target for the few cases where pixels matter. | Linux |
| Scripts on the test host | The whole app with no screen: keys, pointer, touch and scrolling in; display lists, requests and database rows out. Most behaviour tests live here. | Linux |
| Checks for other platforms | The shared code compiles for Apple, Android and the web | Linux |
| The real Linux app | Input methods, speed budgets, screenshots, and scripts run through the script driver, under a virtual screen | Linux |
| The sync Worker's tests | The server's routes, records, admission, sockets and limits, under Miniflare with a frozen clock, through `livetree task sync-worker-test` | Linux |
| The sync contract | The in-memory server and the Worker answer every contract scenario alike: against the in-memory server in `livetree task test`, against the Worker's test build under `wrangler dev` through `livetree task sync-worker` | Linux |
| The Mac | The macOS app and the iOS simulator | Mac, when it is free |

The first six levels need no screen, no graphics card and no waiting, so they run on every change. The last two
run only when a change could affect them.

## Speed budgets

The measured budgets were set on 19 November 2026 from the walking skeleton on the Linux machine (Intel Core
i5-10400T, 6 cores), with the program in a 1200 × 900 window on Xvfb and the large generated library, at the text size
of 17 px the app then opened at. Since the same day the app opens at 13 px (spec question 11) on Linux and
the Mac, which fits more text on a screen, and since 20 November 2026 at 17 on the iPhone, the size the platform
reports in `Preferences::body_text_size` (`docs/design/host-contract.md`), and the column "At 13 px" holds one run of every measurement at it. Each budget
leaves room above what was measured, so that a change that slows the program down fails and the noise between runs
does not. `livetree task speed` measures them all and fails when one is over its budget; `livetree task
speed-cold-open`, `speed-scrolling`, `speed-reading`, `speed-typing`, `speed-toolbar`, `speed-saving`, `speed-slice-writing`, `speed-saving-while-pulling`,
`speed-note-list`, `speed-notebooks`, `speed-search` and `speed-sidebars` measure one each, `speed-toolbar` holding a key's frame with the toolbar shown to the budget of a key
press to its frame, and `speed-note-list`, `speed-notebooks`, `speed-search` and `speed-sidebars` timing the app's part on the test host, as `speed-saving` does. They run
only when asked, when a change could affect speed, because they take about four minutes and hold a quiet lease that
stops every other job on the machine. The command reads its budgets from this table, by the start of the first cell. A budget known not to hold
ends with `(not held, #<issue>)`, naming the issue that holds it: the command reports a miss of it with the issue and
passes, fails only on a miss of a budget without the mark, and says, without failing, when a marked budget holds.

Every budget was set again on 19 November 2026 by ticket #79, when the app moved onto the graphics card (ADR 0010),
from three runs on the Intel UHD 630 with Mesa 26.0.8's `anv` Vulkan driver, in a headless GNOME Shell 50.1 on Wayland
with a 1920 × 1080 virtual monitor at 60 Hz, at a scale of 1 and 13 px, with nothing else building. Keys and the wheel
go through Mutter's RemoteDesktop interface. The column "On the graphics card" holds those runs; the two before it are
the processor's, under Xvfb, kept for comparison. Each budget leaves about a fifth to a half above the slowest run.

The budgets for typing, drift and saving were set on 19 November 2026 from Phase 1's editor, on the same machine and
library, and the budgets set from the skeleton were measured again then, with every kind and format drawn. Typing is
measured in the real program: 200 keys typed 50 ms apart, into block 4,100 of the 8,200-block note,
where a saved viewport anchor opens the notebook with the caret. The host's frame log writes when each key arrived and
how long handling it took, and the program writes, for every frame, how far the block that drifted most moved by
other than the scroll.

| What | Budget | Measured on the processor, under Xvfb | At 13 px, on the processor | On the graphics card, at 13 px (ticket #79) | With the glyph atlas, at 13 px (ticket #120) |
|---|---|---|---|---|---|
| The work for one keystroke: edit, layout and display list, from the key arriving to the end of the app's part of its frame | 95 in 100 within 3 ms | 95 in 100 within 1.57 to 1.67 ms over five runs of 200 keys; the slowest 2.4 ms | 95 in 100 within 1.72 ms; the slowest 2.11 ms | 95 in 100 within 2.14 to 2.35 ms over three runs | 95 in 100 within 2.52 to 2.74 ms over three runs |
| A key press to its frame: from the key arriving to its frame presented, and how many frames it took | 99 in 100 within 36 ms, each in one frame with its glyph and its caret | 99 in 100 within 12.1 to 14.3 ms over five runs, every key in one frame; the slowest 15.0 ms | 99 in 100 within 14.51 ms, every key in one frame | 99 in 100 within 25.5 to 29.6 ms over three runs, every key in one frame; the median 21.3 to 22.5 ms, of which drawing on the graphics card and presenting 19.3 to 20.4 ms | 99 in 100 within 8.97 to 12.04 ms over three runs, every key in one frame; the median 7.78 to 8.18 ms, of which drawing on the graphics card and presenting 5.48 to 5.78 ms |
| Scrolling fast through 200 notes: the wheel turned about 240 clicks a second, three body lines each, 78 px at 17 px and 60 px at 13 px, from the end of the large generated library to its start, through all 240 of its notes, counting frames whose app part, drawing and presenting take over 16.7 ms | at most 12 frames in 100 over 16.7 ms | 0.28 to 0.43 in 100 over five runs of about 22,500 frames each, with kinds and formats drawn; 0.04 to 0.23 in 100 from the skeleton | 0.00 in 100, in 15,691 frames, reading ahead without waiting (ticket #77); 1.37 in 100 in 15,126 frames before it | 3.94 to 7.96 in 100 over three runs of 5,360 to 5,536 frames, which the compositor paces at 60 Hz; the median frame 8.0 to 8.3 ms | 1.05 to 1.22 in 100 over three runs of 6,292 to 6,463 frames; the median frame 4.6 to 5.6 ms |
| Drift while scrolling: every block drawn in two frames one after the other, while scrolling fast through 200 notes | 0 pixels: no block moves except by the scroll itself | 0 pixels in every one of 112,271 frames over five runs | 0 pixels in every one of 15,691 frames | 0 pixels in every frame of three runs | 0 pixels in every frame of three runs |
| Paper in place of blocks while scrolling fast: frames of the scrolling run that drew paper where blocks belong that storage had not sent yet or that were not laid out yet | 0 frames | not measured at 17 px | 0 frames in each of three runs of about 15,700 | 0 frames in each of three runs | 0 frames in each of three runs |
| The app's part of a frame while scrolling fast: the longest of the scrolling run, taking in replies, laying out at most a frame's amount of blocks and drawing the display list | 24 ms | not measured at 17 px | 7.2 to 7.4 ms over three runs | 14.0 to 17.7 ms over three runs | 18.1 to 21.4 ms over three runs |
| Cold open on Linux, the first launch after an install: the median of 5, with the program's kept pipelines and the driver's shader cache emptied, from process start to the first presented frame | 350 ms | not measured on the processor, which compiles nothing | not measured | 282.3 to 291.6 ms over three runs; compiling the shaders 156 ms of it | 300.8 to 309.5 ms over three runs; compiling the shaders 178 to 180 ms of it |
| Cold open on Linux, the first launch on a library file: the median of 10, from process start to the first presented frame | 150 ms | 53.8 ms with kinds and formats drawn; 49.2 to 50.0 ms over four runs from the skeleton | 57.2 to 57.6 ms over three runs; one earlier run measured 74.5 ms, its launches from 53.4 to 117.3 ms | 115.5 to 118.6 ms over three runs | 119.0 to 120.4 ms over three runs |
| Cold open on Linux, a later launch: the median of 10, from process start to the first presented frame | 150 ms | 41.4 ms with kinds and formats drawn; 35.8 to 37.6 ms over four runs from the skeleton | 46.8 ms | 116.7 to 118.9 ms over three runs; the shaders 10 ms from the kept pipelines | 118.0 to 122.9 ms over three runs |
| Cold open on Linux after a reboot, with the page cache dropped: the median of 5 | 240 ms | 65.0 ms with kinds and formats drawn; 56.1 to 56.5 ms over four runs from the skeleton | 68.8 ms | 192.3 to 194.7 ms over three runs | 192.5 to 197.8 ms over three runs |
| Reading one screen of blocks from storage: 36 blocks at 17 px and 46 at 13 px on the storage thread, from sending the request to taking in its reply, over every screen of the large generated library on a first and a later launch | 95 in 100 within 4 ms | 95 in 100 within 1.33 ms with kinds and formats drawn; 1.0 to 2.8 ms over eight runs from the skeleton, the slowest read 4.9 ms | 95 in 100 within 1.44 ms, reading 46 blocks a screen; the slowest read 4.85 ms; 2.32 ms in an earlier run | 95 in 100 within 1.65 to 3.33 ms over three runs; it draws nothing | 95 in 100 within 1.57 to 3.74 ms over three runs; it draws nothing |
| Saving 3 unsaved blocks: the anchor's block of the 8,200-block note and the two after it, with the viewport anchor, from asking `notebook-library` for the save to taking in its answer, as the app waits for it on the interface thread, 100 saves | 95 in 100 within 3 ms | 95 in 100 within 1.25 to 1.36 ms over five runs; the slowest 4.8 ms, the first save of a run | 95 in 100 within 1.32 ms; the slowest 4.54 ms, the first save | 95 in 100 within 1.27 to 1.31 ms over three runs; it draws nothing | 95 in 100 within 1.26 to 1.42 ms over three runs; it draws nothing |
| Writing a remote change of one slice: one `ApplyRemoteChange` of as many changed blocks of the 8,200-block note as a slice holds, with the sync engine's receipt and every trigger of the library file, from sending the request to the storage thread to taking in its reply, 100 changes (`measure-slice-writing`; `docs/design/sync.md`, "Applying a slice") | 95 in 100 within 8 ms | At the slice size of 16, with the storage changes of #215: 95 in 100 within 2.07 to 4.75 ms over six runs under the quiet lease, and 2.65 to 3.97 ms in four of six runs on a loaded machine; the other two missed it, at 21.95 ms (before the storage thread waited 50 ms to count itself idle) and 98.72 ms (with a load average of 20 on 12 threads) (`docs/design/storage.md`, "What sync will need"; `docs/not-yet.md`); it draws nothing | not measured | not measured | not measured |
| The work for one keystroke while a pull is applied: a letter typed every 50 ms into block 4,100 of the 8,200-block note, with the frame after it, the app's part on the test host, while its sync engine, on a thread of its own, joins another device's library of 20,152 records and pulls and applies it, until the engine's round ends (`measure-saving-while-pulling`; `docs/design/sync.md`, "Applying a slice") | 95 in 100 within 3 ms | 95 in 100 within 2.02, 2.28 and 2.53 ms over three runs of 153 to 158 letters under the quiet lease, the median 1.26 to 1.58 ms; it presents nothing | not measured | not measured | not measured |
| Saving while a pull is applied: the save that comes due after every 4 letters of that typing, from the host's tick that makes it to its answer, while the engine's part work and the remote changes share the storage thread with it | 95 in 100 within 3 ms (not held, #271) | **Not held**: 95 in 100 within 42.75, 8.27 and 36.36 ms over three runs of 38 or 39 saves, the median 3.55 to 3.77 ms. A save waits for the piece of the engine's part work under way, about 2 ms at the median for a read for a merge or of the change queue, and the slowest pieces take 40 to 53 ms (`docs/not-yet.md`); it presents nothing | not measured | not measured | not measured |
| Taking in the sync engine's messages while a pull is applied: each wake of that run that finds messages from the engine, taking them in, which writes each remote change on the storage thread and waits for it, lays it out, and the frame after it: one slice's write, 8 ms, and 2 ms for the interface thread | 95 in 100 within 10 ms | 95 in 100 within 1.90, 2.07 and 2.28 ms over three runs of about 1,175 wakes, the slowest 22.4 to 24.1 ms; it presents nothing | not measured | not measured | not measured |
| Scrolling the note list: the wheel turned over the note list of the large generated library one row at a time from its end to its start, 226 rows, in a 1200 by 900 window with the notes sidebar open, each turn and the frame after it, the app's part on the test host (`measure-note-list`, ticket #127) | 99 in 100 within 2 ms | 99 in 100 within 0.68 to 0.96 ms over three runs, the median 0.53 to 0.55 ms; it presents nothing | not measured | not measured | not measured |
| Going to a note from the note list: a press and release on a row of the large generated library's note list every four rows down it, 60 presses, each with the read of the note's first screen it waits for and the frame after it, the app's part on the test host (`measure-note-list`, ticket #127) | 95 in 100 within 12 ms | 95 in 100 within 7.85 to 9.03 ms over three runs, the median 4.24 to 4.33 ms, the slowest 16.9 ms; it presents nothing | not measured | not measured | not measured |
| Switching notebooks: a press on the other notebook in the notebook switcher's menu, between the large generated library's notebook and the small one written beside it, 40 times, each with the save and the read of the other notebook's first screen it waits for and the frame after it, the app's part on the test host (`measure-notebook-switching`, ticket #129) | 95 in 100 within 50 ms | 95 in 100 within 20.20 to 36.35 ms over three runs, the median 13.58 to 16.72 ms, the slowest 39.6 ms: about 7 ms into the small notebook and 16 to 34 ms into the large one; it presents nothing | not measured | not measured | not measured |
| Searching: each letter typed into the notes sidebar's search field, to the frame that shows the answer to its search, typing `rendezvous`, `a`, `the`, `garden kept` and `resume` a letter at a time four times over in the large generated library, 124 letters, with the search on the storage thread, which the app does not wait for, and the frames drawn while it is out, on the test host (`measure-search`, ticket #136) | 95 in 100 within 50 ms | 95 in 100 within 25.40 to 34.64 ms over three runs, the median 14.25 to 14.69 ms, the slowest 53.1 ms; it presents nothing | not measured | not measured | not measured |
| Opening and closing a sidebar: Ctrl+2 and Ctrl+1 opening and closing the info sidebar and the notes sidebar over the large generated library in a 1200 by 900 window, 20 times each, each frame while a sidebar slides, 2,800 frames, the app's part on the test host (`measure-sidebars`, the Phase 2 review) | 99 in 100 within 2 ms | 99 in 100 within 0.37 to 0.39 ms over three runs, the median 0.14 ms, the slowest 5.5 to 8.4 ms; it presents nothing | not measured | not measured | not measured |

- The provisional budget for a cold open was 150 ms for every launch. A first launch is slower than a later one
  because its launch read adds the library file's text layout environment, which writes to the file and waits for
  the disk.
- The provisional budget for scrolling was at most 1 frame in 100 over 16.7 ms. The runs vary about fivefold, from
  0.04 to 0.23 in 100, because each slow frame was then a frame that waited for storage, so the
  measured budget was 0.5 in 100, about twice the slowest run, until ticket #79 set it to 12 in 100 for the graphics
  card (the last bullet).
- The provisional budget for reading one screen was 3 ms for every read. The measured budget lets 5 reads in 100
  go over it: a read is a fraction of a millisecond of work, but on a first launch, after the launch read has written to the
  file, the slowest of the 1,106 reads in a run reaches 4.9 ms, and one slow read in a thousand would otherwise fail the check
  on noise.
- The provisional budget for one keystroke was 95 in 100 within 4 ms. The measured 3 ms leaves almost twice the
  slowest run. Nearly all of it is handling the key, which edits the block and lays it out again; the frame's app
  part only places and draws, about 0.1 ms.
- The provisional budget for a key press to its frame was the next screen refresh. Xvfb has no refresh to wait for,
  so the budget stood for one at 60 Hz with 16.7 ms until ticket #79 set it to 36 ms for the graphics card (the
  last bullet), and it asks that each key is presented in one frame: the frame drawn after a key holds the edit and
  the caret together, so a key in one frame never shows its glyph without its caret. A key's own frame is the first
  presented after it whose work started after the key arrived, since the app handles a key and draws on one thread;
  the key is in one frame when no frame drawn before it was presented first. The time to its frame is to its own
  frame, and frames after it belong to other animations, such as the chrome fading as typing hides it (#138), so
  they are not counted against the key. It lets 1 key in 100 over the
  budget, because drawing and presenting are most of the time and a frame the platform is slow to take would
  otherwise fail the check on noise; on the processor the slowest of 1,000 keys took 15.0 ms.
- The provisional budget for saving was 5 ms. The measured budget is tighter for 95 saves in 100 and lets 5 in 100
  go over it, as reading does: a save is about a millisecond, but the first of a run, which finds the library file
  cold, reached 4.8 ms, and one slow save would otherwise fail the check on noise. It is measured by
  `measure-saving` through `notebook-library`, on the code the app runs when a save is due, and not in the real
  program, whose save shows only as part of a wake.
- Scrolling is slower with kinds and formats drawn, 0.28 to 0.43 frames in 100 against 0.04 to 0.23 from the
  skeleton, and still within its budget, though with less room than the budget was set to leave. Every slow frame was still one that read and laid out blocks while waiting
  for storage.
- Select All in the 8,200-block note has no budget. It takes 1.02 to 1.08 s from the key to its frame over five
  runs, nearly all of it in handling the key, which reads the whole note and lays out every block of it; a profile
  puts about three quarters of that in shaping and breaking the text into lines, and under 1 in 100 in SQLite
  (`docs/not-yet.md`).
- Two budgets failed at 13 px in one run, and neither was raised. Scrolling fast: every one of the 207 frames over
  16.7 ms was one of the 635 in which the app read and laid out a screen of blocks while waiting for storage, whose
  app part had a median of 7.3 ms. Since the app reads ahead of the scroll without waiting and lays out at most 16
  blocks in a frame (`docs/design/storage.md`, "Reading ahead of a scroll"), no frame of three runs went over
  16.7 ms, none drew paper in place of blocks, and the app's part of a frame took 7.4 ms at the longest. The budget
  for paper is 0 frames, since none of about 47,000 frames drew any; the budget for the app's part was 10 ms, a third
  above the slowest, until ticket #79 set it to 24 ms for the graphics card (the last bullet). Handing the input method its surrounding text and caret, which happens in about 9 frames in 10
  while scrolling, takes 0.02 ms a frame on average and 0.1 ms at most, so it costs nothing worth cutting. The cold
  open on a first launch: three runs measured 57.2 to 57.6 ms, so the one run at 74.5 ms carried a few slow launches
  and the budget holds.
- On the graphics card (ticket #79), what grew and why. A cold open waits for the graphics card: its device takes
  about 45 to 50 ms, the shaders 156 ms on a first launch after an install and 10 ms once the kept pipelines are
  found, and the first frame's drawing about 43 ms, most of it the kernel making the graphics memory ready, which
  every launch pays (`docs/research/renderer-cold-open.md`). A frame's drawing is mostly the processor's: building
  vello_gpu's scene and preparing every glyph again, about 20 ms for a key's frame of a full screen of the large
  library, against about 6 ms for the processor renderer with its four worker threads, until ticket #120 kept
  drawn glyphs in the glyph atlas (the next bullet). Scrolling presents about 5,400 frames where Xvfb took about 15,700, since the
  compositor paces them at 60 Hz; fewer frames each take in more, so the app's part of the longest grew from 7.4 to
  14 to 18 ms. The owner accepted slower numbers on this machine (ADR 0010), and the budgets record them.
- With the glyph atlas (ticket #120), what changed and why. Both targets keep each drawn glyph in vello's glyph atlas
  and draw it from there in later frames, instead of turning its outline into strips for every frame. A key's frame
  draws in about 6 ms where it took 20, and a frame of fast scrolling in about 4 where it took 7. The cold open is
  unchanged: the first frame's glyphs are all new to the atlas, and the shaders' feature it needs was already on for
  emoji. The budgets stay as ticket #79 set them, because the Mac and the iPhone, which share them, have not been
  measured with the atlas. The app's own part grew in every run with the atlas, though it does not touch it: the
  edit by about 0.4 ms for 95 keys in 100, and the longest app part while scrolling to 18 to 21 ms
  (`docs/research/key-to-glass.md`, "Linux, with the glyph atlas").
- With the info sidebar open (ticket #128). Since then the scrolling measurement opens the info sidebar with
  Ctrl+2 before the wheel turns, so every frame also places and draws a header of dates beside each note in view.
  On 22 November 2026, with other work on the machine, one run of 6,144 frames had 1.97 in 100 over 16.7 ms, the
  median frame 5.8 ms and the app's part 18.7 ms at the longest; a run the same hour with the key arriving after the
  wheel had started had 1.04 in 100. Every budget holds.
- What the measurements leave out is in `docs/not-yet.md`: X11 on the graphics card, the Mac's scrolling and
  reading, a real reboot and screens beyond 1200 × 900.
- The time to a key's frame on Linux is drawing, not waiting for a refresh (`docs/research/key-to-glass.md`, 22
  November 2026): nothing waits between handling the key and drawing, the present takes 0.17 ms, and building
  vello_gpu's scene from the display list on the processor takes 18.5 ms of the 20; the graphics card then needs 2.7
  ms. A key's frame could not reach the refresh after the key until building the scene was several times faster.
  Since ticket #120 it draws in about 6 ms, so it can; which refresh it reaches is not measured.

### On the Mac

Measured on 19 November 2026 by `tools/speed-mac.sh` (ticket #53) on the owner's M1 Mac, in a 1200 × 900 window on
the built-in Retina display marked for agents (60 Hz, a scale of 2, leased alone), with the same large generated
library, the program built in release and drawing on the graphics card. No key can be posted to the program from an
agent's session, so typing goes through the host's driven window: each key enters where `keyDown:` hands it on and
is followed at once by a layout pass that draws and presents its frame, and the time to the frame is to the end of
presenting into the `CAMetalLayer`, not to the glass. The same budgets apply, the ones set on Linux's graphics card since ticket #79; the cold open has none on the Mac.

| What | Budget | On the Mac |
|---|---|---|
| The work for one keystroke | 95 in 100 within 3 ms | 95 in 100 within 0.45 ms; the slowest 2.48 ms |
| A key press to its frame | 99 in 100 within 36 ms, each in one frame (16.7 ms when measured) | 99 in 100 within 5.99 ms, every key in one frame; the slowest 27.06 ms, of which drawing on the graphics card 24.4 ms |
| Saving 3 unsaved blocks | 95 in 100 within 3 ms | 95 in 100 within 1.09 ms; the slowest 2.62 ms, the first save |
| Cold open, a later launch: from spawning the process to its first frame presented, the median of 10 | none | 170.2 ms, from 149.9 to 176.8; about 85 ms of it is `AppKit` launching before the window exists. A first launch, which compiles the graphics card's shaders, took 1.27 s (ADR 0010) |
| Select All in the 8,200-block note | none | 569.5 ms from the key to its frame, 559.2 ms of it handling the key |

- The driven window reads each frame it presents back from the graphics card. Until 20 November 2026 turning those
  rows from BGRA into RGBA took about 44 ms a frame in release on the M1, so between keys 50 ms apart the processor
  never went idle and kept its clocks up. Merge `0eb4981` (#111) made it take about 1 ms, and the Mac now idles
  between keys, as it does while a person types into the app, which reads nothing back. Measured on 21 and 22
  November 2026 at one sitting: the work for one keystroke 95 in 100 within 1.43 to 1.50 ms and a key press to its
  frame 99 in 100 within 17.88 to 20.90 ms (median 13.7 to 14.8 ms) on `phase-1-fixes`, every key in one frame;
  0.43 to 0.47 ms and 6.20 to 7.58 ms (median 5.3 to 5.5 ms) on the commit the table was measured at and on
  `phase-1-fixes` with the old conversion; 0.45 ms and 11.30 ms (median 5.35 ms) with the new conversion followed
  by a 44 ms busy wait. The app's own code did not slow down: the table's figures are those of a Mac kept busy.
- The time to the frame presented is not the time to the glass (`docs/research/key-to-glass.md`, 22 November 2026,
  from the drawable's presented time through a patched wgpu-hal, with keys sent through `keyDown:` inside the real
  program). AppKit lays a key's frame out in the turn that handled it, 0.35 ms later, and building vello_gpu's scene
  takes 12 to 14.5 ms of the drawing. The window server then takes at least 16 to 17.5 ms from the present to the
  glass, and 29 to 33 typically, so a key reaches the glass a median of 47 to 50 ms after it, at the third refresh
  after the key for about half the keys and the fourth for most of the rest; an empty frame reaches it at the second
  at the soonest. Laying out at once and presenting without the transaction changed nothing.

### In the iOS simulator

Measured on 20 November 2026 by ticket #55 on the owner's M1 Mac, in the iOS 26.5 simulator's iPhone 17 Pro
(402 × 874 points, a scale of 3), with the large generated library, at the text size of 17 the app opens at on iOS,
the program built in release and drawing on the graphics card, from the frame log (`NOTEBOOK_FRAME_LOG`). The keys
were typed through the simulator's hardware keyboard (idb), so each reached the app through UIKit's `insertText:`,
and the time to its frame is from that call to the end of presenting into the `CAMetalLayer` in the next layout
pass, which UIKit runs at its next screen refresh, not to the glass. A simulator is not a phone, so these are not
budgets; the same budgets as on the Mac are set beside them.

| What | Budget | In the simulator |
|---|---|---|
| A key press to its frame | 99 in 100 within 36 ms, each in one frame | 99 in 100 within 21.0 ms over 175 keys, the median 16.3 ms and 95 in 100 within 18.7 ms, each in one frame; the slowest 40.6 ms. The frame itself takes a median of 0.06 ms of the app's and 3.4 ms of drawing on the graphics card (95 in 100 within 4.0 ms): the rest is waiting for UIKit's next layout pass |
| Cold open, a later launch: from the process starting to its first frame presented | none | 506.1 to 526.1 ms over nine launches, about 410 ms of it UIKit launching the app before the scene exists, 15 to 20 ms from the scene's window to the first frame |
| Cold open, a first launch after installing: the same, while the graphics card compiles its shaders | none | 1.75, 1.98 and 1.75 s over three installs, of which the shaders 1.66 to 1.87 s (ADR 0010); the simulator's Metal device runs vello_gpu with no patch |

- Since 22 November 2026 a turn in which the person typed runs the layout pass before Core Animation commits
  (`host_ios::TypingTurn`), rather than at UIKit's next update, which came a median of 16.2 ms after the key. The key
  to its frame presented went from a median of 19.2 to 19.5 ms to 11.8 to 11.9 ms over three runs of 200 keys
  typed 40 to 70 ms apart, 99 in 100 within 30.9 to 35.5 ms. The commit that carries the frame targets the refresh
  after the key for 95 keys in 100, against 1 to 2 before (`docs/research/key-to-glass.md`). The table's figures are
  from before the change.

### Scrolling on the Mac

The Mac's budget for scrolling was set on 19 November 2026 by ticket #75 from the platform's own `NSTextView`, the
reference a person compares the app with. `tools/compare-scrolling-mac.sh` plays each scroll on the app and on
`NSTextView` showing the same library's text, on the large generated library at the default text size, in a 1200 × 900
point window on the display marked for agents (the M1's built-in display, 60 Hz, a scale of 2), and prints whether the
app is within it. It is not part of `livetree task speed`, which runs on Linux.

| What | Budget | Measured, the app and `NSTextView` |
|---|---|---|
| Frames late after input: frames that reached the screen at a later refresh than the first one after the earliest input they showed, a kept frame (ADR 0013) showing none | at most 1 more than `NSTextView`'s in the same run, for every scroll | a trackpad drag 1 and 1 of 60; a wheel 1 and 1 of 20; past the start 10 of 15 and 11 of 16; past the end 11 of 15 and 11 of 16; a drag of the scroll bar 36 of 42 and 21 of 44, over the budget |
| Frames that drew no blocks, in any scroll of the large library | 0 | 0 in every scroll; 0 of 145 in a drag of the scroll bar |
| The notes drawn with the bounce: how far a frame drew them from where the scroll view's place past an end put them | within 1 point | within 0.5 points |

- The budget is relative, so that it holds at another refresh rate, where both are measured on the same display: the
  scrolls play one input a refresh. One more frame leaves room for one frame the trace counts at the edge of a refresh.
- The drag of the scroll bar misses it: `docs/research/macos-scrolling.md` says why, and issue #474 holds it.
- On 21 and 22 November 2026 the trackpad drag measured 15 to 20 frames late against `NSTextView`'s 2 on the commit
  this table was measured at, and 12 to 18 against 1 to 2 on `phase-1-fixes`, at one sitting: over the budget on
  both, so what changed is the Mac or how it was loaded, not the app.
- The bounce is compared with `NSScrollView` over a plain document view, which it equals after every input;
  `NSTextView` goes 6 to 11 points further (`docs/research/macos-scrolling.md`, "The bounce").

## Build speed

- **Heavy and stable below, edited and light above.** The graphics and windowing libraries compile once and are not
  rebuilt for a change to Notebook code (rule 3).
- **Wide, not deep.** Crates that sit beside each other build in parallel.
- **The daily loop needs no graphics card.** Tests of shared code run on the test host and `drawing-vello`'s
  processor target, and no test makes a device; the one check that does is its own task, `graphics-card-pixels`.
  The graphics card target is built with the feature `vulkan` on Linux, which `host-linux` turns on, so a build of the
  workspace on Linux compiles wgpu, naga and vello_gpu once, in an adapter below every Notebook crate (rule 3), and
  links them into every test program that uses `drawing-vello`, without calling them.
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
