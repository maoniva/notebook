# Roadmap

Phases 0 to 2 are built, and Phase 3 up to the component kit (#308). Phase 3's spec is issue #147, with its design in
`docs/design/sync.md`. The three specs under "Polish, Appearance settings and spelling" are done: the polish spec
(#684), with its checks on the Mac and the iPhone waiting in #747, Phase 4.1 (#185), and spelling (#685), with its open
checks in #890. Phase 3.3, frame layers (#307), was built and measured on a branch and stays out of the app (ADR 0023).
Phase 4 has six approved specs, of which the first, Phase 4.1, is done. The three specs under "Interface changes" are
done: the interface fixes (#938), the sidebars' new layout (#939), and native menus and sheets (#940). What only a
person can judge of them on the devices waits in #990 and #1218, and the Mac's scrolling is to be measured again in
#1047. Native views (#1158) is done, with what only a person can judge of it in #1233. The current work is gestures
(#1159). The rest of Phase 4 comes after it, or before it if the owner so decides.
Everything after that is a list of intentions, not a plan.
`docs/architecture.md` holds the crates and rules this refers to.

| Phase | Result | Where it is proven |
|---|---|---|
| 0. Foundations | The workspace, its checks, the host contract, and a tiny app that goes through every layer and has been measured | Linux |
| 1. The editor | A notebook you can read, write in and format, on Linux, macOS and the iOS simulator | Linux, then the Mac when it is free |
| 2. The sidebars | The notes sidebar with the notebook switcher, search and the note list, and the info sidebar, as the Swift app had them | Linux, then the Mac and the iPhone |
| 3. Sync | The same library on every device, encrypted on the device | Linux against a local server, then the owner's devices |

## Scope of Phases 0 and 1

- **Architecture comes first.** The layers, the host contract and the one way to change content cannot be repaired
  cheaply later. A ticket that cannot meet one of them stops and asks.
- **Text is Latin for now.** English text in the bundled font. Right-to-left text, Chinese, Japanese, Indic and Thai
  layout, and input methods beyond plain composing are deferred. The contracts still leave room for them.
- **The common path first.** Build each behaviour's ordinary case well before chasing rare ones.
- **Everything deferred is written down.** A ticket that skips, stubs or simplifies something adds a row to
  `docs/not-yet.md` in the same change.
- **Linux work never waits for the Mac.** Mac work goes into a queue and is done when the Mac is free.

## Phase 0: foundations

Goal: settle the open questions about the libraries, fix the contracts, and leave a workspace in which every later
ticket is a change inside a layer.

**1. The workspace and its checks.** The crates of `docs/architecture.md`, empty, in their layers. `layers.toml` and
the checks for every rule in that document, run by one command. The named tasks for building, testing and checking.
`AGENTS.md` gains the commands.

**2. Five experiments.** Each is throwaway code that ends in a written verdict in `docs/research/`.

| Experiment | Question | Ends with |
|---|---|---|
| Renderer and cold open | From process start to the first frame on Linux, where does the time go, for each of three renderers? | A chosen renderer, recorded as a decision, and a cold open budget |
| Text input on the desktop | Does the windowing library deliver composing and committed text under a real input method? | A working path, or a row in `docs/not-yet.md` and the way out |
| Apple code checked from Linux | Does the host's Apple code pass the compiler's checks on Linux, without Apple's own tools? | Yes or no, and what has to be left out |
| Fonts | The bundled font with no scan of the system at launch. Does a character outside it fall back to another font? | Literal layout values for Latin text, and the place where fallback plugs in |
| The iOS host in Rust | Can the host for iOS be written in Rust and pass the prototype's input scenarios? Needs the Mac. | Hosts in Rust, or a small Swift layer stays |

**3. The contracts.** `docs/design/host-contract.md`, with the text input part checked call by call against the
input systems of iOS, macOS, Android, Linux and the web. Then the `host-contract` crate. `docs/design/storage.md`,
then the tables.

**4. The walking skeleton.** The thinnest path through every layer: `apps/desktop` opens a generated library, reads
one screen of blocks, lays them out and presents them in a window, and the wheel scrolls. The same frame comes out
of the test host as an image.

**Done when:** the skeleton runs on Linux, its cold open is measured, the provisional budgets in
`docs/architecture.md` are replaced by measured ones, and the owner has approved Phase 1's tickets.

## Phase 1: the editor

Goal: a notebook you can write in. Each slice ends in something you can see in the app or run as a script.

| Slice | What you can do at the end |
|---|---|
| 1. A read-only notebook view | Scroll a large generated notebook, with every block exactly where it should be |
| 2. Caret and selection | Click, drag and use the arrow keys to place the caret and select across blocks and notes |
| 3. Typing, undo and saving | Write in it, undo and redo, quit, and find the text there on reopening |
| 4. Formats, kinds and lists | Bold and the other formats, headings, bullets, numbered items, checkbox list items and indents |
| 5. Cut, copy and paste | Move fragments within the app, and plain text to and from other apps |
| 6. Notes | Make a new note, and see note views with their margins and note separators |
| 7. The interface kit and the toolbar | Press toolbar controls, with every one of them naming an action from one table |
| 8. Touch and list drag | Use it with a finger, and drag a list item with its child blocks |
| 9. Input methods and text size | Compose text with an input method, and change the text size without losing your place |
| 10. Desktop window behaviour | Resize, move and reopen the window where it was, in shared code |
| 11. Checks on the real app | The speed budgets and the behaviour scripts pass on Linux, macOS and the iOS simulator |

The old TypeScript editor's tests, about 230 of them, are ported by hand wherever behaviour should match.
`docs/research/ts-editor.md` describes that behaviour.

**Done when:** every slice's scripts and the speed budgets pass on Linux. The macOS and iOS simulator checks in
slice 11 run when the Mac is free; any that have not run are listed as outstanding. Then work pauses.

## Phase 2: the sidebars

Goal: everything the Swift app did around the editor on the Mac and the iPhone, without transcription and without
settings. Linux shares the Mac's layout.

- Both sidebars, opening, closing and resizing, with the Mac window growing to fit them and the iPhone's strip of
  three.
- The note list, with note previews and dates, the note order, deleting and Recently Deleted, and moving, copying
  and duplicating notes.
- The notebook switcher: changing, making, renaming and deleting notebooks.
- Search within the current notebook.
- The info sidebar: each note's dates, and a written day set by hand.
- New controls in the interface kit: a list, a menu, a text field, a dialog and a calendar, each with keyboard
  behaviour and a role and a label.
- A library file that upgrades in place.
- Research for Phase 3, and Phase 3's spec.

## Phase 3: sync

Goal: the same library on every device, encrypted on the device, with no accounts (ADR 0017, ADR 0018). The spec is
issue #147 and the design is `docs/design/sync.md`.

- The Solid rewrite's Worker in `services/sync`, cut and changed, deployable to Cloudflare's free plan by a script.
- A Rust client on threads of its own: records, rounds, merge rules that never lose text, and generated tests.
- The library key in iCloud Keychain, the one way a device gets it for now; a library starts by itself and every
  device settles on the oldest.
- Sync always on, with no settings sheet. The sync status was shown at the foot of the notes sidebar, and is shown
  nowhere since #511 (`docs/not-yet.md`).

## Polish, Appearance settings and spelling

Goal: the app a pleasure to write in every day, before more is built on it. The owner put these three specs, in this
order, before every later phase on 19 December 2026. Each has its own branch and its own pull request into `main`, and
starts once the one before it has merged.

| Spec | Issue | Result |
|---|---|---|
| Polish, done | #684 | Sidebars with no borders and the Mac window's larger corners, undo steps a person can trust, a dashed list and lists started by typing, Copy as Markdown, and the menu bar's Edit menu |
| Phase 4.1: Appearance settings, done | #185 | A floating panel on the Mac and a sheet on the iPhone for the text, the spacing and the note date, and the model of settings beneath it |
| Spelling, done | #685 | Misspelled words marked and corrected by the platform's own checker |

## Interface changes

Goal: the sidebars, menus and settings as the owner wants them after living with the app, before transcription is built
on them. The owner settled these three specs, in this order, on 26 December 2026. Each has its own branch off the latest
`main`, starts once the one before it has merged, and merges once its review and checks pass.

| Spec | Issue | Result |
|---|---|---|
| Interface fixes, done | #938 | The note list's place, note info headers, selection drags, the keyboard's dismissal, the panes' speed, the Mac window's bright edge, System in place of Inter, and what happens to blank notes |
| The sidebars' new layout, done | #939 | One filter button above the note list and three controls at its foot, buttons at the foot of the info sidebar, ignored words, and a new note after five minutes away |
| Native menus and sheets, done | #940 | The platform's own menus and alerts on iOS and macOS, iOS's own calendar for a written day, Appearance in a native sheet under the person's own notebook (ADR 0024), and the owner's notes of 28 and 29 December 2026 on the sidebars, the search field and the note list |

Two more follow them, in this order, settled with the owner on 29 December 2026 (#1074). They start with a prototype in
the iPhone's simulator, and each merges into `main` on the owner's word. After the first the owner decides whether the
second or transcription is next.

| Spec | Issue | Result |
|---|---|---|
| Native views and ours behind one component, done | #1158 | iOS's own segmented controls in the iPhone's settings, and one structure for every component a platform also has (ADR 0026) |
| One contest decides which gesture wins | #1159 | Views declare their gestures, and a quick drag from a list marker scrolls (ADR 0027) |

The specs of Phase 4 that touch the sidebars, #187 and #193, are revised for the new layout before they
are built. A comment on each says what in it no longer fits.

## Phase 4: settings and transcription

Goal: the Swift app's settings and transcription, and three things it never had: a correction carried to the same
word elsewhere in a generation run, a confirmed part of a date carried to later notes, and replacements a person
makes where the model flagged nothing. Each sub-phase has its own approved spec, its own design note, its own phase
branch and its own pull request into `main`.

| Sub-phase | Spec | Starts once these have merged into `main` |
|---|---|---|
| 4.1 Appearance settings, done | #185 | The polish spec (#684) |
| 4.2 Model text | #181 | Phase 3, the spelling spec (#685) and the interface changes (#940) |
| 4.3 Transcribing | #187 | 4.1 and 4.2 |
| 4.4 Photos and transcriptions across devices | #188 | 4.3, and the conversion run on the Mac library |
| 4.5 Review | #191 | 4.3 |
| 4.6 The info sidebar and viewers | #193 | 4.4 and 4.5 |

- The order is five steps: 4.1, then 4.2, then 4.3, then 4.4 beside 4.5, then 4.6.
- A sub-phase's branch is cut from `main` and never from another phase branch. A design note may be written
  sooner, on a branch off the newest phase branch.
- The tool that converts transcriptions imported from the Swift app (#184) is the last ticket of 4.2. The owner
  runs it on the Mac library after 4.2 merges and before 4.4 starts; no agent runs it.
- Each spec issue is blocked, in the issue tracker, by the specs and the tickets of Phases 2 and 3 it builds on.

## After Phase 4

Not planned and not approved:

- The sync section of settings: turning sync off, the link code, the recovery key, the device list with device
  names and removing a device, a new library key after one is removed, joining by QR code or from the app on Linux,
  and the server address.
- Syncing while the app is closed, which on the iPhone needs Apple's push service.
- Translation and other model features.
- Screen reader support. Phase 2 gives every control a role and a label, and since Phase 3.2 each view describes
  itself and the kit gathers the descriptions from the view tree (`docs/design/components.md`, "Describing");
  publishing them to the platform is its own phase (`docs/design/components.md`, "What publishing them would need").
- More platforms: Android, the web and Windows.
- More than one window, and drag and drop between the app and other apps.
- Native controls on iOS beyond the segmented control of #1158, such as the toolbar, which the owner may want to try.
- Tables and other blocks that hold blocks (ADR 0002), and marks on text beyond the five formats, such as a link
  or a date.
- Custom colours for the text and the paper, in light and in dark (#200).
- More fonts to choose from, and a setting for the type of the interface's own labels, which are in
  the system's font.
- Spell checking on Linux, and grammar.
- Undo that survives closing the app.
- Exporting a note as Markdown to the system's Trash before it is deleted for good, and a deleted notebook's notes
  with it, as the Swift app did (`docs/research/old-app-library.md`, "Delete, restore and purge").
- Giving the apps to others: TestFlight or the App Store, and a Mac app signed with a Developer ID and notarised.
- Taking over the name "Notebook".

`docs/research/old-app-library.md` and `docs/research/old-app-sync-transcription.md` describe how the old apps did
the library, sync and transcription.
