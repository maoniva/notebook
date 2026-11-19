# Notebook2 (TypeScript editor-only rewrite): parity spec for a Rust Phase 1

Source: worktree `/home/avinoam/.t3/worktrees/notebook2/t3-3801af8f-93e7916242d13038` (head 97248bcd, based on `rewrite/editor`). Paths are relative to it. "(inferred)" marks a conclusion drawn from code or docs rather than stated outright.

## 1. Data model and persistence

**Schema.** `packages/engine/sql/schema.sql` holds the DDL. The editor tables are copied verbatim from the old `rewrite/solid` schema. That is what "the old SQLite shape" means: the same tables and columns, with FTS, sync and capture tables left out until their features return.

```sql
notebooks(id TEXT PK, name TEXT NOT NULL UNIQUE COLLATE NOCASE, created_at INT NOT NULL, deleting INT NOT NULL DEFAULT 0) STRICT
notes(seq INT PK, id TEXT NOT NULL UNIQUE, notebook_id TEXT NOT NULL REFERENCES notebooks(id) ON DELETE CASCADE,
  created_at INT NOT NULL, modified_at INT NOT NULL, written_date TEXT, chosen_written_date TEXT, deleted_at INT,
  revision INT NOT NULL, title TEXT NOT NULL, is_blank INT NOT NULL, hidden INT NOT NULL DEFAULT 0, trailing_date TEXT,
  incoming INT NOT NULL DEFAULT 0, purging INT NOT NULL DEFAULT 0, remote_revision INT, title_block INT) STRICT
  INDEX notes_by_notebook(notebook_id, created_at, id)
blocks(seq INT PK AUTOINCREMENT, id TEXT NOT NULL UNIQUE, note_seq INT NOT NULL REFERENCES notes(seq) ON DELETE CASCADE,
  created_at INT, modified_at INT, position TEXT NOT NULL, kind TEXT NOT NULL, list_number INT, checked INT,
  indent INT NOT NULL, text TEXT NOT NULL, styles TEXT NOT NULL, annotations TEXT NOT NULL,
  content_hash TEXT NOT NULL, revision INT NOT NULL DEFAULT 1) STRICT
  UNIQUE INDEX blocks_in_order(note_seq, position)
  INDEX blocks_with_dates(note_seq, position) WHERE instr(annotations,'"date"')>0
  INDEX blocks_with_written_dates(note_seq, position) WHERE instr(annotations,'"isWrittenDate":true')>0
  INDEX blocks_by_content(content_hash)
block_layout(content_hash, environment, lines INT, source CHECK IN ('estimate','pretext','dom'), PK(content_hash, environment)) STRICT, WITHOUT ROWID
save_receipts(id TEXT PK) STRICT, WITHOUT ROWID                      -- kept, unused in v1
undo_history(id INT PK CHECK(id=1), format INT, saved_at INT, entries TEXT) STRICT   -- kept, unused in v1
launch(key TEXT PK, value ANY) STRICT, WITHOUT ROWID                 -- device-local
note_layout(note_seq REFERENCES notes(seq) ON DELETE CASCADE, environment, revision, block_count, text_length,
  height, measured_blocks, PK(note_seq, environment)) STRICT, WITHOUT ROWID   -- device-local cache
```

**Block content** (`packages/engine/src/Content.ts`):
- The kind is one of `paragraph`, `largeHeading`, `smallHeading`, `bullet`, `numbered{number}` (stored in `list_number`) or `task{checked}` (stored in `checked`).
- `indent` runs from 0 to 8 (`maxIndent`).
- `text` is UTF-16. Stored text must be well-formed and contain no NUL. Block text never contains a line break (`lineBreak` regex).
- `styles` is a JSON array of `StyleRun{location,length,style}` over UTF-16 offsets. `style` is a bitmask: bold 1, italic 2, underline 4, strikethrough 8.
- `annotations` is a JSON array of `AnnotationRun{location,length,value}`. The value is one of:
  - `uncertain{mark:{id, word, originalWord, alternatives[{word,confidence}], status: unaddressed|addressed, source}}`;
  - `transcription{provenance}`;
  - `text{annotation:{id, kind, text, occurrence, utf16Location, date?}}`.
- The user-made "annotation" in v1 is the `text` value with `kind: "highlight"`. The demo seed also carries `uncertain` and `date` runs.
- Rendering:
  - highlight: a yellow tint;
  - uncertain: amber; addressed: green;
  - date: blue, shown only while the covered text still matches.
- **Section break:** a paragraph whose text is at most 16 code points and is exactly three of `.`, `*` or `•`, or a single `…`. It is drawn centred with extra padding.

**IDs and ordering** (`Ids.ts`, `Fractional.ts`):
- Notebook, note and block ids are branded UUIDv7 strings, generated from an injectable `Entropy{now, bytes}`.
- `notes.seq` and `blocks.seq` are integer rowids. A new note has `seq: null` until its first save reads it back with `RETURNING`.
- Blocks are ordered by fractional `position` strings: a base-62 alphabet, matching `^[0-9A-Za-z]*[1-9A-Za-z]$`, created with `between(lo, hi)` and `spread(lo, hi, n)`.
- Notes are ordered by `(created_at, id)` within a notebook.
- There is one notebook, chosen by the `launch.notebook` key. Note separators are not stored. A separator is drawn wherever one note ends and the next begins.

**Derived fields** (`Derive.ts`):
- `content_hash` is a 16-hex double-FNV-style digest of `kind|indent|width-affecting style runs (bold, italic only)|text`. It is a layout key, not an identity.
- `title` is the first non-blank line of the first non-blank block, cut to 60 graphemes. The default is "New Note".
- `is_blank` is true when every block is whitespace.
- `revision` only ever comes from SQL: `revision = revision + 1 ... RETURNING`.

**Schema version.** `PRAGMA user_version` holds the FNV-1a hash of the DDL text, mapped into 1e9 to about 2.1e9 (`Schema.ts versionOf`). `Store.open` installs the DDL atomically on an empty database. A non-empty database with a different version throws `SchemaMismatch`. There are no migrations.

**The `launch` keys:** notebook, anchor_note, anchor_block, anchor_within, anchor_offset, caret_block, caret_offset, environment, spacer, total.

**Launch SQL.** `sql/launch/{state,window,frame,skeleton,spine}.sql` take no parameters. Every input is a subselect on `launch`, so Rust runs them unchanged.
- `window.sql` chooses up to 32 blocks above and 32 below the anchor. The anchor falls back from the saved block, to the saved note's first block, to the newest note's last block.
- `frame.sql` returns those blocks.
- `skeleton.sql` returns every block entry of the notes the frame touches: id, position, kind, indent, length, blank, short text, lines and hash.
- `spine.sql` returns every note header joined with its `note_layout` row.

**Write path** (`Saves.ts`, `Store.ts saveStatements`):
- Each note keeps a dirty set and a removed set. Its save starts 800 ms after the note's last change, one save in flight per note.
- A save is one atomic batch, in this order:
  1. upsert the note with `RETURNING seq, revision`;
  2. delete removed blocks (deletes come first, so a restored block can reuse its position);
  3. upsert dirty blocks with `RETURNING revision`;
  4. upsert pending `block_layout` rows;
  5. replace the `note_layout` row.
- A failed save retries after 5 s, three times. It then emits `saveFailed`, and the note stays dirty and pinned.
- Layout records are batched 1 s apart.
- On Tauri (`apps/shell/src-tauri/src/database.rs`):
  - rusqlite runs on its own thread, with WAL, `synchronous=NORMAL`, `foreign_keys=ON` and a statement cache of 64;
  - an atomic batch is a `transaction_with_behavior(Immediate)`;
  - a 5 s quit deadline and a drain on `RunEvent::Exit` cover shutdown.
- On the web:
  - sqlite-wasm runs on the OPFS SAH pool in a worker;
  - a Web Lock gives one tab ownership ("Notebook is open in another tab.");
  - a write-ahead **journal** in `localStorage` (`Journal.ts`, `JournalPort`) holds the pending save statements on hide, because WebKit kills the worker on unload. It is replayed atomically on the next open, with up to 3 attempts.
- The flush triggers are `pagehide`, `visibilitychange` to hidden, window close and quit signals.
- The desktop quit (`Launcher.quit()`) waits for 150 ms with no input, capped at 1 s, then freezes the editor (ends any composition, blurs), flushes, and saves the anchor in a `finally`.

**Port** (`packages/engine/src/Port.ts`; contract `packages/engine/test/SqlPortContract.json`):

```ts
type SqlValue = null | number | string;
interface Stmt { sql: string; params?: SqlValue[] }
interface ResultSet { columns: string[]; rows: SqlValue[][]; changes: number }
interface SqlPort { run(batch: Stmt[], options?: { atomic?: boolean }): Promise<ResultSet[]> }
interface JournalPort { read(): string|null; write(text): boolean; clear(): void; report(problem): void }
```

The contract's rules:
- One SQL statement per `Stmt`. A batch never opens or ends a transaction itself; `atomic` owns that.
- An integer-valued number binds as INTEGER.
- Results are integers within ±(2^53−1), finite reals, text or null. Any other value rejects.
- An atomic failure writes nothing. A non-atomic failure keeps the statements before it.

The Tauri commands are `sql_run`, `launch_frame` (the prefetched [state, frame, skeleton, spine], dropped by any `sql_run`), `window_ready` (shows the window on first paint, with a 5 s fallback) and `launch_events`. Rust holds no domain types.

## 2. Engine command surface

The facade is `Notebook` (`packages/engine/src/Notebook.ts`, opened by `openNotebook(options)`):
- `perform(command)`, `undo()`, `redo()`, `canUndo()`, `canRedo()`, `endUndoRun()`;
- `paste(selection, clip{html,text})`, `addNote()`, `flush()`, `close()`;
- `saveAnchor(anchor)`, `keepUnsaved()` (the journal), `holdsEdit(block)`, `busy`;
- plus `doc` (a `DocView` with events), `saves`, `window` (paging) and `survey` (the background measuring pass).

`Command` (`Commands/Plan.ts`) has ten variants, dispatched through a table in `Commands/Planners.ts`:

| Command | Meaning |
|---|---|
| `text{at, edit{at,remove,insert}, style?}` | Confirmed native typing in one block. `style` gives the typing style toggled at a collapsed caret. |
| `split{at}` | Return |
| `merge{at}` | Backspace at a block start, or Delete at a block end (merges the next block) |
| `replace{selection, fragment}` | Paste, a cross-block delete, or Return over a range |
| `style{selection, style, on}` | Toggle an inline style |
| `kind{blocks, kind}` | Change block kind |
| `indent{from, through, step ±1}` | Indent or outdent, clamped to 0..8 |
| `toggleTask{at}` | Check or uncheck a task |
| `annotate{selection, on}` | Add or clip highlight runs |
| `move{from, through, to{before\|after}, indent}` | List drag: keeps ids, changes position and indent |

**Planning.** Every planner is pure. It returns `Planned{patch, inverse}`, where a `Patch` is `{notes: NotePatch{note, put: BlockDraft[], remove: BlockID[]}[], selection}`, or a `Refusal`:
- `needsLoad{notes, reveal}` when the command touches an unloaded block (invariant 1: commands touch only loaded blocks);
- `invalid{reason}` otherwise.

**Perform is synchronous.** `History.perform` plans, applies, records undo and marks dirty in one call. The keystroke path is O(edit): it computes no hash, title or height sum per key.

**Undo** (`History.ts`):
- The stacks are in memory only, with up to 500 entries.
- Consecutive `text` commands coalesce when they are in one block, contiguous, in one direction (insert or delete) and under 1 s apart.
- Undo applies the inverse patch as an ordinary edit, so it saves like any edit.
- An undo whose blocks are unloaded loads them first. That is the async path.
- The stacks survive a width or text-size reopen (Phase 7a #4).
- `addNote` is not an undo entry.

**Large edits** (`LargeEdit.ts`):
- An edit is large when it puts or removes more than 64 blocks.
- It runs as a job applied in slices of 256 blocks, one per scheduler turn. `busy` is true meanwhile, and the engine refuses `perform`, `undo` and `addNote`.
- When it finishes, the job flushes, narrows the window and reveals the caret.

**Cross-note selection.** Deleting across notes empties text inside each note and never merges notes. A note keeps at least one block.

**`addNote`.** If the newest note is blank, it returns that note's first block. Otherwise it appends a header with `createdAt = max(now, newest+1)` and one empty paragraph.

**Editor-to-engine traffic.**
- Everything except I/O is synchronous on the main thread.
- The engine emits `DocEvent`s: `blocks`, `heights`, `measured`, `layout`, `selection`, `window`, `trimmed`, `saveFailed` and `busy`.
- The editor syncs the DOM in the microtask after `input` or after the command.
- The model is the optimistic state. SQL is asynchronous behind it (debounced saves, paged loads deduplicated by key, stale pages dropped by generation).

## 3. Editor behaviour checklist

**Structure.**
- One contenteditable root holds one `div[data-block-id]` per loaded block. Styled runs are `span.b.i.u.s`, and an empty block is `<br>`.
- List markers, numbers (CSS counters per indent level) and checkboxes are drawn in CSS, so DOM offsets equal model offsets.
- Plain typing is native and confirmed on `input`. Structural edits become commands.
- IME, autocorrect and dictation are reconciled from the DOM. A composing block is never rewritten.

**Input classification** (`Editor/Classify.ts`, a table keyed by input type):
- Backspace at the first block of a note is refused.
- Backspace at the start of a list block turns it into a paragraph.
- A delete that crosses blocks becomes `replace`.
- `formatBold` and the other format inputs become `style`.
- The paste, cut and copy events own the clipboard.

**Formats.**
- Inline: bold, italic, underline, strikethrough. At a collapsed caret, a style shortcut toggles the typing style.
- Block kinds: large title, small title, body.
- Lists: bullet, numbered, task, with clickable checkboxes in the left column.
- Indent and outdent between 0 and 8.
- Toolbar labels: "Large Title" (T1), "Small Title" (T2), "Body Text" (Aa), and a list cycle bullet → numbered → checklist → none.

**Typography** (`Editor/Typography.ts`):
- Every metric is a whole pixel.
- Body text is 16 px on a 24 px line, padding 3/3, weight 400.
- largeHeading is 24/32, padding 17/6, weight 650. smallHeading is 19/26, padding 11/4, weight 600.
- indentStep 24, listIndent 28, marker 20, task box 14, section-break padding 8/8.
- The column is at most 600 px, the window less two 20 px gutters on phones.
- Font: Inter (bundled TTFs, Latin and Latin-Ext, regular and italic) only in the Linux shell. Everywhere else it is `system-ui, sans-serif`.
- Theme: `light-dark()` tokens. Light paper `#fffefc` with ink `#37342c`; dark paper `#000` with ink `#ede9df`. Rules are ink at 22% or 26%.

**Text size.**
- Mod with `=` or `+` grows, `-` or `_` shrinks, and `0` without Shift resets.
- The steps are 12, 13, 14, 15, 16, 17, 18, 20, 22 and 24 px. The default is 16.
- The size is kept in `localStorage` as `notebook.textSize`.
- A size scales the whole type table, rounded to whole pixels. It is part of the layout environment, so a change reopens the editor at the kept anchor and writes the scroll once more so the caret's line stays put on screen.

**Note pages and separators** (`packages/engine/src/NotePage.ts`, `docs/design/phase-2c-note-spacing.md`):
- With `V = height − obscuredTop − obscuredBottom`:
  - `leading(h) = obscuredTop + round(max(80, 0.4(V−h)))`;
  - `trailing(h) = obscuredBottom + round(max(0.3V, 0.6(V−h)))`;
  - `gap = trailing(a) + 2 + leading(b)`;
  - `tail` is keyboard-aware: clearance plus a 20 px margin, and `min(40, unobscured/6)`.
- A short note fills the page exactly.
- The separator is a 2 px rule band, drawn as padding on the next note's first block (`--gap`, `--rule`). The rule spans 15% to 85% of the column.
- An edited note's spacing is held while you edit. It is released only when nothing in view would move: on blur, when focus moves to another note, or 1 s idle.
- A press in a gap maps to the end of the note above (above the band) or the start of the note below (below the band).

**Activity fade** (`Editor/Activity.ts`, Phase 2d):
- The first keystroke fades the rules out and covers every other note with 0.55 paper scrims over 0.4 s, easeInOut.
- Mouse movement, a user scroll, a press, or the caret moving to another note undims.
- Paste, shortcuts and toolbar actions do not dim.

**New-note button.**
- With a fine pointer it is fixed at the bottom centre and fades in when the pointer is within 96 px of the bottom edge. It hides while typing.
- On touch it sits in the tail below the last note.
- It is a 28 px circle with an SVG plus.
- A new note scrolls so its page starts at the top (`"newNote"`).
- A click below the last note puts the caret at the end of the newest note.

**Clipboard** (`packages/engine/src/Clipboard.ts`):
- Copy and cut write `text/html` (`<p>`, `<h1>`, `<h2>`, `<ul>`/`<ol start>`, `<b>`, `<i>`, `<u>`, `<s>`) with the exact fragment JSON in a `data-notebook-fragment` attribute, plus `text/plain` with list markers.
- Paste reads that attribute when it is present. Otherwise it uses `text/plain` only: lines become blocks, leading tabs become indent, and `- `, `* `, `1. `, `[ ] `, `[x] ` heads become list kinds.
- Foreign HTML formatting is therefore dropped (inferred from `htmlFragment`, which returns null without the attribute).
- A paste of more than 64 lines takes the large-edit path. The gates paste 10,000 lines on the web and 500,000 characters on macOS.

**Selection.**
- A selection may span blocks and notes.
- Mod+A selects the caret's note, but only its loaded run (an open issue).
- Shift+Cmd+Up and Down likewise select only loaded blocks.

**Shortcuts** (`apps/notebook/src/Editor/Keys.ts`; Mod is Cmd on Mac and Ctrl elsewhere):

| Keys | Action |
|---|---|
| Tab, Shift+Tab, Mod+], Mod+[, Mod+Alt+Right, Mod+Alt+Left | indent, outdent |
| Mod+Z, Mod+Shift+Z, Mod+Y (not Mac) | undo, redo |
| Mod+B, Mod+I, Mod+U, Mod+Shift+X | bold, italic, underline, strikethrough |
| Mod+Shift+1, Mod+Shift+2, Mod+Shift+0 | large title, small title, body |
| Mod+Shift+8, Mod+Shift+9 | bullet, numbered; pressed again on the same list, body |
| Mod+Shift+L | toggle task |
| Mod+A | select the note |
| Mod+N, Mod+Alt+N | new note |
| Mod+Up, Mod+Down (Mac); Mod+Home, Mod+End (others) | start or end of the notebook |
| Shift+F10 | summon the toolbar with keyboard focus; Escape hides it |
| Mod with `=`, `-`, `0` | text size |

- Letter chords match the typed character, so they follow the layout. Digit chords match the physical key (`code`).
- With AltGraph held, no chord runs off-Mac.

**List drag** (`docs/design/list-drag.md`, `ListDrag.ts`, a port of the Swift app):
- Grab: with a mouse, press the marker (4 px slop). On touch, long-press 400 ms anywhere on the item (10 px cancel).
- The head item lifts with its deeper children.
- Slots are computed among the others in the contiguous list run. Allowed levels are `0..min(8−depth, prevIndent+1)`.
- Moving sideways changes the level by `dx/24`, rounded half away from zero.
- The gap that opens is the drop indicator. The drop is a FLIP animation and one undo step.
- Near an edge, the view autoscrolls within a 44 px zone. Escape cancels.

**Floating toolbar** (`Toolbar/*`, `docs/design/phase-9-floating-toolbar.md`):
- One blurred pill on every platform. Fill is 92% to 72% paper with `backdrop-filter: blur(12px)`.
- Items:
  - desktop: list cycle | outdent, indent | B I U S | segmented T1/T2/Aa | Highlight;
  - touch: B I U S | list | outdent, indent | segments | Highlight | Undo, Redo.
- It is shown only when `offered` is set. A pointer act sets it: a click, drag, double or triple click, tap, long press or handle drag.
- These clear it: text input, Return, arrows, Shift+arrows, Home, End, PgUp, PgDn, Mod+A, Escape, and any user scroll (wheel, touch, scrollbar, keyboard drag-dismiss).
- App-made scrolls keep it shown. Undo and redo do not bring it back.
- **Latch.** The bar stays to the pixel while the selection only grows or shrinks from the same anchor. It keeps its centre, its side and its offset from its reference block's top.
- It is placed fresh only on a new selection, a page-width change or loss of the reference block.
- Forced moves are minimal steps: under the status band, the window band or the keyboard; over a system menu; when the selection covers it; or when it no longer fits the width (clamped to the edge, never re-centred).
- Desktop places it above a range when that fits under the 32 px window band, else below.
- Touch places it below the caret or selection, past the handles, above the keyboard. The editor keeps 88 px of `caretBarRoom` below the caret line.
- The system edit menu is predicted above a selection, then measured natively: iOS through `WKUIDelegate` edit-menu callbacks, Android through `WindowInspector` on API 29 and later.

**Caret and scroll at launch.**
- The saved caret comes back when the editor has launch focus (desktop) and the caret is inside the placed view. Otherwise the caret goes to the start of the first block that starts in view. A first run puts it at the end of the newest note.
- Keys typed before the editor attaches (characters, Return, Backspace) replay at the caret (`EarlyTyping`).

**Desktop window** (`docs/design/no-window-chrome.md`):
- There is no chrome. macOS uses an Overlay title bar with hidden title and `accept_first_mouse`. Linux uses `decorations(false)`.
- The top 32 px is a drag band, but only over blank paper. A double click maximises or zooms.
- One instance per user, through `notebook.lock` ("already-open" exits 1).
- The window place is saved. The default is 1060×720, the minimum 320×240.
- The old Swift app's icon is used everywhere, from `AppIcon.icon`.

**Mobile keyboard.**
- Native plugin messages are `geometry` (settled inset) and `dragEnded`.
- Android owns `WindowInsets.ime()`. It drags the keyboard with the finger (`WindowInsetsAnimationController`, API 30+), and Back hides the keyboard (API 33+).
- iOS uses `keyboardDismissMode = .interactive`. It removes WKWebView's keyboard observers and swaps `_zoomToRevealFocusedElement` for an empty method.
- The editor alone reveals the caret above the keyboard. A selection moved behind the keyboard follows at 720 px/s.
- Hover styles are gated behind `(hover: hover) and (pointer: fine)`, enforced by lint.

## 4. Exact geometry: rules, reasons, and what a native renderer changes

**Why** (`docs/design/old-failures.md`). The old editor's jumps came from seven failure classes:
- A. Guessed (Pretext) heights corrected on screen.
- B. Height caches keyed by block handle, lost on save or rename (falls of 1,263 and 1,740 px).
- C. Deferred compensation (`shift` margin, fold on a 150 ms timer, `tailHold`).
- D. Many scroll writers, with causes inferred from a 250 ms window.
- E. Subpixel drift.
- F. Four launch handoffs.
- G. Scroll-linked positioning.

**Rules** (`docs/plan.md` "Windowing and paging"; `phase-2a` "geometry contract"):
1. Every block is measured before it is inserted. A hidden measuring column with the same CSS and width measures it, and the measuring engine is the painting engine. An edited, adopted element is re-measured in place.
2. Heights are cached by content: `block_layout(content_hash, environment)` holds a line count.
   - The environment is `w<width>-t<typeScaleHash>-f<fontProbeHash>-m<metricsVersion>`.
   - The per-note total lives in `note_layout`, so launch reads one row per note.
   - Measured: 4.7 ms to read the cached rows, against 131 ms to derive them.
3. Block height is `padding + max(1, lines) × lineHeight + sectionBreakPadding`. Integer pixels only. Unmeasured blocks use a chars-per-line estimate.
4. An idle background survey measures every unmeasured hash, 256 at a time in slices of at most 4 ms, while nothing scrolls. After it, the spine is exact at launch. The perf seed has 113,205 blocks.
5. One placement at launch, from the exact frame.
6. One `setScroll(top, reason)` writer. `ScrollReason` is `launch`, `jump`, `settleEstimate`, `undoReveal`, `keyboardReveal`, `caretReveal`, `selectionFollow`, `respace`, `newNote`, `textSize` or `listDragScroll`. No cause is ever inferred.
7. The leftover first-visit case: an estimate error above the reader goes into one integer, `absorbed`, the margin of the first island. It is settled with one write only at the end of a touch or scrollbar gesture, on hide or at launch, never after a wheel (WebKit keeps animating). A test fails if `absorbed` is ever non-zero on a measured notebook.
8. The browser never scrolls by itself (`overflow-anchor: none`).
9. The anchor is captured at `beforeinput` and compared in document coordinates.

**Two layers.**
- The spine holds per-note heights with prefix offsets.
- The window holds loaded runs: one contiguous run per note, in pages of 32 to 128 blocks.
  - It plans 3 screens ahead plus 0.5 s of velocity lead, and keeps 1 more screen (`defaultTuning`).
  - Rendered blocks are the loaded blocks, laid out as islands with margins. The root's height equals `spine.total`.
  - Pinned runs (unsaved notes, the caret's page, selection ends) are never evicted.

**In a renderer that owns its text layout (no DOM) (inferred):**
- *Gone:*
  - the hidden measuring column and the risk that it disagrees with paint, because the layout engine is the painter;
  - `overflow-anchor` and browser caret-follow scrolls;
  - the browser's own scroll animation fighting writes (the reason for "no settle after wheel");
  - WebKit's kill-worker-on-unload, and with it the localStorage journal;
  - `scrollend` dependence;
  - DOM signature and adopt reconciliation;
  - the 2^23 px Chromium paint limit;
  - fallback-font lookup costs inside a webview;
  - the iOS and Android webview keyboard hacks (WKWebView observers, `_zoomToRevealFocusedElement`, scroll-padding);
  - the IPC hop for SQL.
- *Remain:*
  - laying out a block costs time, so off-screen pre-measurement or a cache keyed by content and environment is still needed for a 9M px notebook;
  - first-visit estimates, and so an `absorbed`-style rule or a full measure pass;
  - integer-pixel line metrics, or an exact fractional model;
  - one scroll owner with typed reasons;
  - note-page spacing and its hold-and-release;
  - momentum scrolling and interactive keyboard dismissal, now hand-implemented per platform;
  - IME, autocorrect and dictation integration (harder without a DOM);
  - accessibility;
  - system edit menus and selection handles;
  - fonts: the layout must stay deterministic per environment key.

## 5. Performance budgets and gates

| Gate | Budget | Measured | How |
|---|---|---|---|
| Launch statements beside the 8,000-block note | ≤ 50 ms | | Vitest, node:sqlite (`packages/engine/test/perf/Gates.perf.ts`) |
| Read a 64-block page | ≤ 3 ms | | Vitest |
| First load of the 8,000-block note | ≤ 35 ms | | Vitest |
| Save 3 dirty blocks | ≤ 5 ms | | Vitest |
| Plan a keystroke, 8,000-block note | ≤ 0.2 ms, and ≤ 20 µs more than a 40-block note | | `Keystroke.perf.ts` |
| Web cold open, snapshot present | median first paint ≤ 300 ms | Chromium database path, navigation to attached: about 183 ms | Playwright, 5 reopens |
| Fling through 200 notes | ≤ 1% of frames over 20 ms | WebKitGTK headless fails (3.8%), an expected failure | `perf.e2e.ts`, `Frames.ts` probe; wheel at 16 ms gaps, plus a CDP gesture in Chromium |
| Drift and corrections | 0 px per block per frame, matched by BlockID; 0 corrections and 0 writes during a gesture on a measured notebook | | Playwright |
| Typing, 8,000-block note | Plan: p95 ≤ 16 ms. Implemented: work p95 ≤ 8 ms (half a frame) | Fails about 1 run in 3 to 6 from noise at 7.5 to 8.4 ms | `typing.e2e.ts` |
| 10,000-line paste, its undo and redo | no frame over 20 ms; rAF gap ≤ 25 ms | | `paste.e2e.ts` |
| Rust launch prefetch | ≤ 20 ms | | `cargo test` |
| Linux cold open to caret | ≤ webview boot + 150 ms, where ours = `(caret−start) − (navigation−webview)` | Fails: Xvfb 165 to 172 ms; GPU Wayland about 235 ms against a 211 ms webview boot | verify, launch trace |
| macOS cold open | same rule | Fails: 1,088 to 1,191 ms installed, about 285 ms for a renamed copy (stale LaunchServices registrations) | verify |
| Android cold open | `frame` → caret ≤ 150 ms | User APK 577 ms from process start (95 ms from `frame`) | verify, logcat |
| Android IPC, 64-row page | p50 ≤ 8 ms | 2.5 ms | verify |
| iOS cold open | reported | 1,492 ms from process start; the page's part (`frame` to ready) is 91 ms | verify |
| Toolbar | 0 px overlap with the keyboard or menu; 0 px movement on a format or kind change | | Playwright, emulator, simulator |

**Seeds** (`Seed.ts`, a deterministic PRNG writing through the real save path):
- `demo` is 100 notes of 3 to 22 blocks, plus a tour note covering every kind, style, annotation and section break, with dates spread over two years.
- `perf` is 3,001 notes of 10 to 60 blocks, with note 1500 holding 8,000 blocks (113,205 blocks in all, about 9.0M px).

**The verify skill** (`.claude/skills/verify/SKILL.md`, `features/*.md`, `scripts/*.ts`):
- **Web.** Builds the e2e bundle and serves it with `vite preview`. Drives headless Chromium and WebKit at 1000×760 through Playwright.
  - `measure`: cold open, fling, drift, kept scroll, the jump into the 8,000-block note, the first visit, the survey.
  - `shoot`: screenshots in light and dark.
  - `edit`: type, format, annotate, add a note, undo and redo, then reopen and check every edit. Then the toolbar above a simulated 300 px keyboard on a Pixel 7 and an iPhone 14.
- **Linux.**
  - A private Xvfb (1280×800, magenta root) drives the release binary with XTEST (`x11.py`): keys, CLIPBOARD, close, SIGTERM, SIGINT, SIGHUP, Mod+Q, a second instance, window place, dark mode.
  - A private headless gnome-shell runs on Wayland on the host GPU. `seat.py` drives it over RemoteDesktop.
  - Window mapping is recorded with ffmpeg at 60 fps.
  - The database is read back through the engine.
- **Android.** A headless emulator, `nb2-kb-api35` (`-gpu host`), runs the gate APK. The page is reached over the WebView's CDP and driven with `adb input`.
  - `gate` checks keyboard frames over the show, hide and drag scenarios.
  - The other commands are `caret`, `cycle`, `floating`, `persist`, `exits`, `cold` and `ipc`.
- **iOS.** Runs over ssh on the Mac, on the simulator `nb2-ios-13mini` (iOS 26.5).
  - The page is reached through `ios_webkit_debug_proxy`. Input is idb HID touches only, never keys.
  - The commands are `gate`, `caret`, `persist`, `cold` and `shoot`.
- **macOS.** Runs `/Applications/Notebook.app`, signed with an Apple Development identity, plus an ad-hoc gate copy with a dylib driver injected through `DYLD_INSERT_LIBRARIES` that posts key and mouse events.
  - It uses a private pasteboard, and the general pasteboard's `changeCount` is checked to be unchanged.
  - The commands are `measure`, `edit` (a quit matrix covering the red button, Cmd+W, Cmd+Q, terminate and signals) and `webkit`.

## 6. Process rules worth carrying over

From `AGENTS.md`, plus `tools/oxlint/notebook/{config,complexity,files}.ts`:
- **Complexity gate, with no baseline:**
  - cognitive complexity ≤ 15 per function;
  - params ≤ 5;
  - surface ≤ 25 per class, returned object or module's value exports;
  - mutable state ≤ 8 per class, closure or module;
  - import cycles: 0 (cycle size 1 file, type imports included);
  - clone duplication: 0 at 60 tokens and 6 lines.
- **Oxlint limits:** `max-depth` 4, 50 lines per function, 10 value imports per file. Splitting code only to pass a check is forbidden.
- **No comments** in source or tests, in every language, enforced by lint for TypeScript. Facts belong in names, types, tests or docs.
- **File caps:** source files under 500 lines, test files under 800, in every language.
- **Layering:**
  - The engine compiles without DOM or Node types and owns all SQL. SQL keywords are uppercase, and a lint check keeps SQL in the engine.
  - Only `Root` composes the engine, the panes and the ports.
  - Editor, Toolbar and Keyboard share types, never values.
  - Ports import only the engine's port types.
  - Rust holds no domain types. Adapters manage transactions and pragmas through the driver API, not SQL text.
- **No migrations or shims.** The schema version is a hash of the DDL.
- **Tests:**
  - Test behaviour against literal expected values.
  - Keep a test only if it fails when the code breaks. No call counts, no self-computed expectations.
  - Each bug fix gets a regression test.
  - Engine tests run on node:sqlite. Browser tests run in Playwright on Chromium and WebKit.
  - Scratch data goes under `/var/tmp`.
- **Validation is scoped:** cheap static checks always, only the tests for what changed, and wider gates only for what the change could plausibly affect (a table maps areas to gates). Zero warnings.
- **`livetree task`:**
  - Heavy commands go through the queue; never run `tsc`, Vitest, Playwright or cargo directly.
  - Exit 75 means rerun soon to keep the place in the queue.
  - Display leases are required for visible UI.
  - The quiet lease is only for authorized performance measurement.
  - Mac builds share the `/tmp/nb2-mac-build.lock`.

## 7. Known open issues and platform pain points

*A native renderer would likely fix these (inferred):*
- WebKitGTK cold-open limits: bundle fetch over the custom protocol (about 21 ms), Inter decode (about 8 ms), first style and layout (about 25 ms), the `✓` fallback font (13 ms), and the 50 ms first composited frame after map. The Linux and macOS 150 ms gates fail.
- The macOS 1.1 s cold open caused by stale LaunchServices registrations (a system issue; this one may not be fixed).
- The WebKit wheel fling's 3.8% slow frames, and backdrop-blur cost on the fling.
- A Linux resize shows the stale layout for 4 to 13 frames.
- The Chromium 2^23 px paint and hit-test limit.
- WebKit dropping the worker's write on unload, which needed the journal.
- The WKWebView keyboard observer and focus-reveal hacks; Android WebView restyles costing 12 to 31 ms per keyboard frame, so the bar appears 0 to 4 frames late.
- The iOS finger-drag lead of 17 to 72 px, because the keyboard is drawn by another process. A native renderer still faces that process split.
- The measured system-menu frames depend on a private UIKit view name.
- Display-server death loses the last 800 ms of edits on Linux.

*It would inherit these:*
- Selection, Mod+A and Shift+Cmd+Up/Down select only loaded blocks (a design question).
- Keys typed during a Cmd+Up or Cmd+Down load land at the old caret.
- A quit during an IME composition places the next caret at the top of the view.
- Android `dragFast` misses its keyboard-frame floor (67 to 73%, below its 85.7% floor) on the emulator.
- Android Back with a selection leaves a read-only selection, a product call.
- After an Android width relaunch the background survey stays paused until the first scroll.
- The iOS keyboard-dismiss crash the user saw on a real device was not reproduced in about 100 simulator dismissals.
- A device-pixel-ratio change mid-session is not re-keyed.
- The 8,000-row skeleton decode on the main thread at first load.
- The first-visit estimate band near the top: blank paper, never moving text.
- The Linux `✓` glyph font decision and the 150 ms budget are open product calls.
- The macOS Dock tile repair is pending.
- Several Phase 8 and 9 rechecks were never run on the Mac.

## 8. Phase 1 parity checklist

- [ ] One notebook, every note in one infinite scroll, ordered by `(created_at, id)`.
- [ ] The old SQLite schema verbatim, plus `launch` and `note_layout`. `user_version` is the DDL hash. Fresh-install-or-refuse.
- [ ] UUIDv7 ids, base-62 fractional positions, title, is_blank and content_hash derived exactly as in the TypeScript.
- [ ] A WAL database with atomic per-note saves 800 ms after the last change, retried 3 times at 5 s.
- [ ] Flush on close, quit, SIGTERM, SIGINT and SIGHUP, with a 150 ms input-quiet wait capped at 1 s and a 5 s hard deadline.
- [ ] Single instance through a lock file.
- [ ] The demo seed (100 notes) on first run. The perf seed (3,001 notes plus an 8,000-block note) for gates.
- [ ] Block kinds: paragraph, large title, small title, bullet, numbered, task with a clickable checkbox.
- [ ] Section break: a centred `...`, `***`, `•••` or `…` paragraph.
- [ ] Inline bold, italic, underline and strikethrough over UTF-16 runs. The typing style at a collapsed caret.
- [ ] Indent and outdent from 0 to 8. Numbered lists counted per indent level.
- [ ] Highlight annotations added and removed. They shift with edits and do not extend when typing at their end.
- [ ] Uncertain, addressed and date annotations rendered.
- [ ] Return splits. Backspace merges, turns a list into a paragraph, and is refused at a note's first block. Delete merges forward.
- [ ] Cross-block and cross-note delete and replace, never merging notes.
- [ ] IME composition, autocorrect, dictation and the platform text services.
- [ ] Copy and cut with the rich fragment and plain text with markers. Paste of the own fragment, or of plain text with markdown-ish heads and tab indents.
- [ ] Large paste (more than 64 lines, up to 10,000 lines or 500,000 characters) without a long frame, undoable in one step.
- [ ] Undo and redo: 500 entries, coalescing typing in 1 s runs, kept across width and text-size changes.
- [ ] Every shortcut in the table in section 3, layout-aware.
- [ ] Mod+N new note, reusing a blank newest note, scrolled to its own page.
- [ ] The new-note button: a hover reveal near the bottom on desktop, in the tail on touch.
- [ ] A click below the last note puts the caret at the end of the newest note.
- [ ] Note-page spacing, with the exact leading, trailing and tail formulas, a 2 px separator rule band, and hold-and-release while editing.
- [ ] Gap presses map to the end of the note above or the start of the note below.
- [ ] List drag: mouse on the marker, long press 400 ms on touch, children follow, level snapping, edge autoscroll, FLIP drop, Escape cancels, one undo step.
- [ ] A floating toolbar with the desktop and touch item sets, the offer and clear rules, the latch (no movement on format), minimal forced moves, and avoidance of the system menu.
- [ ] Shift+F10 focuses the toolbar with roving focus. Escape hides it.
- [ ] Typing fade: the other notes dimmed to about 45% and rules faded over 0.4 s; undim on mouse move, scroll, press or note change.
- [ ] Text size from 12 to 24 px in 10 steps, persisted. The caret's line stays still across a change.
- [ ] Integer-pixel type scale: body 16/24, titles 24/32 and 19/26. A 600 px max column with 20 px gutters.
- [ ] Inter on Linux, system UI font elsewhere.
- [ ] Light and dark themes with the paper and ink tokens. The window background matches the paper at first show.
- [ ] Windowing over a 9M px notebook with zero drift, zero visible corrections and zero scroll writes during gestures.
- [ ] A height cache by content hash and environment. A background measuring pass makes the notebook exact.
- [ ] One scroll writer with typed reasons. Caret reveal after commands, undo and keyboard open. Selection-follow at 720 px/s.
- [ ] Cold open to a live caret at the saved anchor in one placement. The saved caret is restored on desktop when in view.
- [ ] Keys typed before ready are replayed.
- [ ] The window place is restored. No title bar. A 32 px drag band over blank paper. Double click zooms or maximises.
- [ ] The old app's icon on macOS, Linux, iOS and Android. The macOS app appears in the Dock.
- [ ] Mobile: caret cleared above the keyboard and toolbar (88 px bar room).
- [ ] Mobile: finger-following keyboard dismissal on iOS and on Android API 30+. Android Back hides the keyboard.
- [ ] Mobile: a status-bar paper band. No sticky hover on touch. Rotation handled as a width change.
- [ ] Busy and refusal states: edits blocked during a large job. A save failure surfaced.
- [ ] Gates: launch SQL ≤ 50 ms, page ≤ 3 ms, keystroke plan ≤ 0.2 ms, save ≤ 5 ms.
- [ ] Gates: fling ≤ 1% of frames over 20 ms, typing work p95 ≤ 8 ms, cold open ≤ webview-equivalent boot + 150 ms.
- [ ] A verify harness per platform that drives the real app and checks persistence through the engine.
