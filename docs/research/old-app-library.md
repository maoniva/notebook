# Old Notebook app: the chrome around the editor

Source: `/home/avinoam/code/notebook`, working tree on `rewrite/solid` (Swift app under `Sources/`, Solid rewrite under `apps/notebook`, `packages/engine`). Paths below are relative to that repo. "Swift" means the native app. "Solid" means the stage-1 web rewrite. Anything marked *(inferred)* comes from reading around the code, not from a spec line.

## 1. App structure

**Platforms.** macOS and iPhone only. `TARGETED_DEVICE_FAMILY = 1` (iPhone), so there is no iPad layout. In Solid, "desktop" and "touch" input classes stand in for these: desktop when `(hover: hover) and (pointer: fine)` matches (`Root/BrowserEnvironment.ts`).

**Panes** (`docs/architecture.md`, folder = pane): `NoteListPane` (left sidebar), the Editor (centre column), `InfoPane` (right), `Chrome` (toolbars, pane motion, visibility), `SettingsPane`, `Appearance`, plus `PhotoCapture` and `Review`, which belong to transcription. Solid kept the same pane names and added a slot contract in `docs/app-slots.md`: Chrome renders the `notes()`, `notebook()` and `info()` slots.

**Mac layout** (`Root/macOS/ContentView.swift`, `UIState.swift`, `MacPaneSlots.swift`, `Chrome/macOS/SidebarGutterLayout.swift`):
- There is one `Window("Notebook")` (a single-window app) with `.hiddenTitleBar`, a default size of 1060×720, a minimum content height of 360, and a minimum width of 400+2×20 (the column), which grows by the width of each open pane.
- The notes pane defaults to 250 pt (range 230–400). The info pane defaults to 230 pt (range 230–500). Each has a 16 pt drag handle on its inner edge, and both widths persist (`leftSidebarWidth`, `rightSidebarWidth`). Both panes are open at launch.
- The text column is centred, at most 540+40 wide. When panes open it slides clear of them if it fits. Otherwise **the window frame grows** with a spring animation (`reserveGutters`, `WindowFrameAnimator`) instead of the column narrowing.
- Panes open and close with a spring (response 0.32, damping 0.85). Pane content is clipped by its progress (0…1).
- A two-finger horizontal trackpad swipe drives the panes (`SwipeCatcher`): it claims the gesture once |dx| is more than 1.2×|dy| after 8 pt, swallows momentum, and snaps with a flick threshold. Discrete wheel input toggles once it has accumulated 70 pt. `DrawerGestureRouter` locks a gesture to one drawer or lets it flow from one drawer into the other.
- Titlebar accessories (`Chrome/macOS/MacTitlebarAccessories.swift`): a left-sidebar toggle beside the traffic lights, a right-sidebar toggle at the window's right edge, and Settings, Sort and New Note at the right end of the sidebar header. Those three slide with the sidebar. In full screen they move into overlays.
- Escape order (`NotebookEscapeRouter`, `UIState.handleNotebookEscape`): first conceal the open panes (or reveal them again), then resign the editor, then leave full screen.

**iPhone layout** (`Root/iOS/PhoneContentView.swift`, `PhoneUIState.swift`, `Chrome/iOS/PhonePaneMotion.swift`):
- Three panes sit in one horizontal strip: notes (full screen width), editor (full width) and info (60% of the width). The strip is offset by a spring-driven position, simulated on a `CADisplayLink` (frequency 18).
- A horizontal pan anywhere drives the strip (`PhonePanePan`). The pan cannot start while the editor scroll is moving, on the formatting toolbar, while a date or alt popover is up, while a row swipe is active, or where a text selection owns the drag.
- Swiping left in the notes pane while a note is open goes back to the editor. A touch during settling pauses the spring.
- Switching notebooks jumps to the notes pane, unless the info pane is the target. Opening a note from the list closes the panes to the editor. An empty caret note gets focus, and the keyboard opens.
- The status bar and the bottom have scroll-fade masks: 8 pt at the top, the safe area + 10 at the bottom.
- The sidebar hairline sits 9 pt from the right edge and fades in from 40 pt below the safe area over 48 pt.

**Chrome visibility** (`Chrome/ChromeVisibility.swift`, `ToolbarActivity.swift`). The regions are leftPane, leftHeader, rightPane, contextFormatting, leftToggle, rightToggle and trafficLights. Each has three levels: hidden (0), translucent (0.3) and full (1).
- Typing hides the chrome ("hideForInput").
- Pointer movement restores it.
- Scrolling rests it at translucent.
- Hovering shows it at full. On Mac, the pane regions keep full opacity once they have been hovered.
- Escape toggles concealment.
- Fades take 400 ms ease-in-out.
- The Mac traffic lights follow the same rules (status #130).

**Menus and shortcuts (Mac, `Root/macOS/NotebookApp.swift`).**
- App and File: Settings… ⌘, · New Note ⌘N · Edit Transcription Prompt… · Undo ⌘Z / Redo ⇧⌘Z (one library-wide history).
- View: Show/Hide Notes List ⌘1 · Show/Hide Note Info ⌘2 · Zoom In ⌘+ / Zoom Out ⌘− / Actual Size ⌘0 (×1.1 steps, stored as `viewScale`).
- Format: Big/Small Heading and Normal Text ⇧⌘1/2/0, Bold/Italic/Underline ⌘B/I/U, Strikethrough, Bulleted List ⇧⌘8, Numbered List ⇧⌘9, Checklist, Toggle Checked ⇧⌘L, Indent ⌘] and Outdent ⌘[. The editor also binds ⌥⌘↑↓ for block moves and ⌥⌘←→ for indent.
- iPhone has shake-to-undo, enabled only while no pane, sheet or picker is up.

**Scenes and lifecycle.**
- The Mac flushes saves on `applicationWillTerminate` and receives CloudKit remote notifications.
- iPhone starts a "Save Notebook" background task on `.background` and settles saves. Remote pushes run a sync round with a 25 s cap.
- Extra Mac windows exist only for transcription: Original Transcript and the prompt editor.

## 2. Library model

**Notebooks** (`Library/Notebooks.swift`, `NotebookName.swift`, `NoteListPane/NotebookMenuItems.swift`):
- Each notebook has an ID, a name and `created_at`. Names are unique, case-insensitive (`COLLATE NOCASE`), and listed by name.
- The name parser rejects empty, reserved, leading-dot and forbidden-character names. A Trash/export-folder heritage is *(inferred)*.
- The notebook menu lists every notebook (✓ on the current one), then New Notebook…, Rename Notebook… and Delete Notebook…. Delete appears only when there is more than one notebook. It asks for confirmation ("The notebook and all of its notes move to the system Trash").
- The current notebook persists (`currentNotebookID`).
- A notebook always has at least one live note. Creating a notebook opens its blank note with the caret in it.
- Switching installs the notebook's rows, sorted listing and opening page off main in one update, with no empty intermediate state. The notebook opens at its newest note, scrolled to the end, with no animation. No reading position is stored.

**Notes and rows** (`Library/NoteRow.swift`, `NoteListPane/NoteRowContent.swift`, `NoteRowDates.swift`):
- The title is the first non-empty line, at most 60 characters, or "New Note".
- A row shows the title on one line (bold or medium when selected), then either the date line for the current sort or, while searching, the hit snippet. Rows keep their height either way.
- The date label comes from `NoteDates.listLabel`: the time if today, "MMM d" if this year, otherwise a medium date. Written dates show "Today" relatively.
- The row's accessibility label is "Written/Created/Edited <full date>".
- Row font: the editor font at body size on Mac, 15/17 of body on iPhone. Dates use 0.8× body in secondary ink.
- The selected row has a "tab" border (`Chrome/SelectedTabBorder.swift`, flared corners) that merges into the pane hairline.

**Sorting** (`SortMenuItems.swift`, `Library/NoteListing.swift`):
- Written (the default), Started (creation) and Edited, each with a ✓ on the current choice. The menu also holds "Recently Deleted". The choice persists as `noteSortField`.
- Written compares the written day, or the created day when there is none, then creation time, then note ID.
- The written date is `chosen_written_date` if set, else a flagged date annotation, else the first resolved date. It belongs to transcription and dates (`docs/library.md`).

**Create.**
- New Note: ⌘N, the toolbar button, or the iPhone glass compose button.
- A reusable last blank note is reused instead of making a new one. Blank notes vanish when left or scrolled away, except a notebook's only note.
- The new note glides into place.
- Mac: a "+" fades in below the last note on hover. iPhone: pull past the bottom to create, with haptics when it arms and disarms (that part belongs to the editor).

**Delete, restore and purge** (`NoteListModel.swift`, `NoteListPresentation.swift`):
- Delete: from the row context menu, the Mac hover "×" on a row, or an iPhone swipe right past 92 pt. The swipe shows a trash icon after 36 pt, fires a haptic at the threshold, and rubber-bands at 0.35 beyond it.
- A non-blank note asks "Delete '<title>'? You can restore it from Recently Deleted." Blank notes delete silently.
- Recently Deleted is a mode of the same list, entered from the sort menu. Its rows have Restore and Delete Permanently buttons. Its menu has "Notes ←" and "Delete All".
- Restoring navigates to the note.
- Permanent deletion asks for confirmation, stages a Markdown export under `PendingTrash`, deletes the rows, then moves the export to the system Trash. Recovery runs at the next launch.

**Move, copy, duplicate** (`NoteRowMenu.swift`). The row context menu has Move to Notebook ▸, Copy to Notebook ▸, Duplicate and Delete. There is no undo for move or copy. The selection stays in the source notebook. A duplicate opens.

**Note separators.**
- Notes in a notebook form one infinite scroll, oldest at top. A 2 pt rule across the middle 70% of the column marks each gap and hides while typing.
- Gap geometry follows the `NotePage` rules: a short note gets 40% of the spare height above and 60% below. A long note gets at least 80 pt above and 30% of the screen below.
- Right-click (Mac) or long-press (iPhone) on a gap offers Remove Note Separation, with a confirmation naming both notes. Split Note Here is in the ⋯ menu. Both are editor-adjacent.

**Navigation.**
- Clicking a row issues a `NoteNavigation {id, note, match?, focus, glides}`. The editor consumes it and acknowledges with `finishNavigation(id)`. A failure shows the alert "Open Note: This note could not be read."
- The editor reports the reading note: the first visible block with text, at most every 150 ms. The list reveals the selected row with an 180 ms ease-out (`NoteListReveal.swift`). Any user scroll cancels a pending reveal.
- Undo and transcription can open a note in another notebook, switching notebooks first (`open(_:then:)`).

**Empty states.** "No Notes", with the hint "Press ⌘N to create one" or "Swipe right and tap + to create one". "No Matches". "No Recently Deleted Notes".

**Import and export.**
- Swift has no user-facing import, export or share. The Trash copy on purge is the only Markdown export. `scripts/nb export` exists for development.
- Solid added "Import Notebook Library…": a notebook-menu item plus an empty-library button (`Root/Import*.ts`, `packages/engine/src/Import`). It imports a Swift schema-5 snapshot once (`docs/compatibility.md`).

## 3. Search

- **Scope: the current notebook only.** `LibraryDatabase.search(_:notebookID:)` filters by `notebook_id`. Search "never changes the notebook itself".
- **UI.**
  - Mac: a capsule field at the top of the sidebar. It is compact (0.92 scale, 0.35 opacity) until hovered or focused, and its glass fades in as the list scrolls.
  - iPhone: a glass capsule at the bottom of the sidebar beside the New Note button, lifted above the keyboard.
  - Both have a clear button. The count line reads "N results".
- **Index.** SQLite FTS5 `block_fts(block_id, note_id, notebook_id, title, body)`, `unicode61 remove_diacritics 2`, one row per block of each live note. Writes maintain it incrementally, and a move updates `notebook_id`.
- **Query.**
  - Tokens are letters and digits, each matched as a prefix (`"word"*`).
  - Every term must appear somewhere in the note (an AND across blocks via subqueries). Ranking uses bm25 with title weighted 5 and body 1.
  - The best block per note is kept, with LIMIT 100. Hidden and deleted notes are excluded.
  - The snippet is a 10-word window around the most terms, padded with neighbouring blocks, with ellipses.
- **Incremental behaviour.** `Notes.searchQuery` `didSet` → `search()` on the read-only query lane with a generation counter. Stale results are dropped. There is no debounce in Swift *(as read)*. The Solid plan says "debounced and cancelled by the next keystroke".
- **Opening a hit.** The editor resets to the hit block at 1/3 of the viewport height, then selects the first match in that paragraph (`Editor/CaretJumpMachine.swift`, `NotebookSearchLocation.swift`). The hit stays highlighted until the query changes. Creating a note clears the query.
- **Solid.** The engine schema has an external-content `block_fts(text)` with triggers. The UI field is a disabled placeholder ("Search is not available yet"). Search was planned for stage 2.

## 4. Settings and appearance

**Presentation.**
- Mac: a sheet, a 560×500 glass rounded rectangle (radius 24) with a close "×".
- iPhone: a large-detent `NavigationStack` List.
- Sections (`SettingsPane/SettingsSections.swift`): **Appearance, Sync, API Keys, Development**.

**Appearance** (`Appearance/AppearanceSettingsControls.swift`):
- Theme: a segmented control with System, Light and Dark.
- Font: a menu with Classic (bundled serif), EB Garamond (bundled), System, New York, System Rounded and System Monospaced.
- Weight: Light 300, Semilight 350 or Regular 400. It is shown only for System, Rounded and Monospaced. It is set per platform: the Mac defaults to 350, iPhone to 400.
- Text size: a stepper in pt, scale range 0.75–1.75 of 13 pt (Mac) or 17 pt (iPhone). It is set per platform.
- Colors: a Light/Dark segmented control, a live preview paragraph, and Text and Background swatch buttons that open `AppearanceColorPopover`. The popover has 8 presets (White, Black, Cream, Brown, Sage, Blue, Mauve, Peach) and hue, saturation and brightness sliders.
- Line spacing: Tighter 0.8, Tight 0.9, Normal 1, Relaxed 1.15 or Loose 1.3.
- Paragraph spacing: Tight 0.5, Normal 1, Relaxed 2 or Loose 3.
- Reset Appearance.

**Sync** (`SyncSettingsControls.swift`):
- A toggle, "Sync notes with iCloud".
- A status line: Up to date / Syncing / Uploading n of m / Offline / Sign in / Storage full / Account changed / Remote deleted / Couldn't sync.
- A "newer version" notice.
- Resolution buttons: "Sync with This Account" and "Upload This Library".
- Sync Now.

**API Keys (transcription).** One key row per provider that needs a key, plus a Codex account view on Mac. The footer says keys are stored in iCloud Keychain.

**Development.** "Edit Transcription Prompt…", with the footer "Default prompt" or "Custom prompt".

**Other preferences** (`NotebookEngine/Preferences/Preferences.swift`):
- Date display: `createdDateRelative` and `editedDateRelative`, toggled by tapping dates in the info pane.
- Alts: `suggestionsVisible`.
- Transcription: `preselectConfidentSuggestions`, `cropTranscriptionPages`, `transcriptionThinking`, `transcriptionProvider`, `transcriptionModels` and `capturePromptConfiguration`. These are set in the capture setup sheet, not in Settings.
- Layout: `viewScale`, the sidebar widths.
- Library: `currentNotebookID`, `noteSortField`, `syncEnabled` and `syncInstallID`.

**Storage.**
- Values live in `UserDefaults`. `EditorAppearance` is one JSON blob.
- With sync on, `ICloudPreferencesStore` mirrors these through iCloud KVS: theme, provider, models, date styles, alt settings, appearance, both text sizes, both weights and prompts.
- Zoom, sidebar widths, the current notebook, sort and sync state stay local.
- Solid planned `pref.<key>` sync records. Its prefs today are only `noteSort` plus theme in `AppearanceModel`.
- There are no per-notebook settings.

**Design tokens** (`docs/design-tokens.md`, `apps/notebook/src/Appearance/Theme.css.ts`):
- Colours:
  - ink: light sRGB(0.216, 0.204, 0.173), dark (0.931, 0.914, 0.874)
  - paper: light (1, 0.995, 0.989), dark black
  - inkSecondary: ink at 50%; tertiary: 26% black / 25% white
  - paneBorder: black 0.07 / white 0.24
  - control hover/selected/pressed: primary at 0.07 / 0.13 / 0.16
  - uncertain: amber; addressed: green; transcriptionSelection: purple (0.43, 0.30, 0.40)
  - scrim: black 0.2
- Type:
  - body 13 (Mac) or 17 (touch) × scale; headings ×1.08 and ×1.18 at weight 500
  - line height: natural (2444/2048 em) × spacing, + 2×spacing on Mac; ×1.3 on touch
  - paragraph spacing after: body 4, heading 8, list 2 (× setting)
- Space: column margin 20, indent step 24, list head 30, marker 8, chrome inset 12, toolbar paddings 5 (Mac) / 6 (touch), toolbar buttons 28×26, resize handle 16, hairline 1.
- Radius: capsule; sheet 24; panel 28 with shadow 0 0 20 black 0.2.
- Motion: pane spring (0.32 s, damping 0.85; CSS `linear()` over 414 ms), chrome fade 400 ms, list reveal 180 ms, search fade 200 ms.
- Materials: SwiftUI Liquid Glass (`glassEffect(.regular)`, `.interactive()` on iOS) on toolbars, search, the notebook picker, the settings sheet and popover pointers. `.regularMaterial` behind the Mac transcription sheet.

## 5. Info pane

Files: `InfoPane/InfoPaneNoteHeader.swift`, `NoteHeaderMenu.swift`, `WrittenDatePicker.swift`, `InfoPaneLayout.swift`, `InfoPaneCanvas*.swift`, `CaptureItem.swift`, `CaptureMenu.swift`.

- **Placement.** The pane scrolls with the notebook. Its rows are positioned in the editor's own coordinates and use the same scroll momentum. Mac: wheel over the pane scrolls the notebook. iPhone: vertical drags in the pane do the same.
  - A 44 pt sticky note header pins at 42+12 below the toolbar (Mac) or the safe area + 12 (iPhone). The next header pushes it out.
  - A header shows only while its note's text is visible.
  - Trailing rows at the notebook end scroll inside the pane.
  - Closing the pane leaves the text in place.
  - Content mounts only while the pane is open or revealed.
- **Header.**
  - Lines: WRITTEN (when set) or CREATED, then EDITED. Labels are 10 pt uppercase tertiary, values are selectable.
  - A tap toggles relative ("5m ago", "3 days ago") and absolute dates. Relative labels refresh every 60 s.
  - The ⋯ "Note actions" menu (an `NSMenu` on Mac, a `UIMenu` on iPhone) holds: Show or Hide Alts (enabled only if the note has alts), Set Written Date, Clear Written Date (only when set), then a disabled info section with Created, Written ("None") and Edited as full dates.
- **Set Written Date.** A graphical calendar. Mac: an `NSPopover` with Cancel and Set. iPhone: a page sheet, at most 500 pt, titled "Written Date". It writes `chosen_written_date`: no undo, no block edits, and the modified date is kept.
- **Capture items (all transcription-dependent).**
  - One item per capture the note's text comes from. Each has a thumbnail, a page label ("8 pages", "Pages 12–19 of 180", "Page 37 of 180", "9 of 180 pages") and a running spinner or orange paused badge.
  - The central source is emphasized, with a purple stripe beside its text.
  - Items whose text was deleted are dimmed. Clicking an item aligns its text below the header.
  - The ⋯ menu holds Add Pages, Continue Capture, View Original Transcript, View Original Capture, a Capture Versions submenu (model, thinking, cropped, date, price, notes, pages) and Rerun Capture….
  - There is a floating "Hide Alts" button at the bottom-right of the editor.
- **What is not transcription.** Without transcription the info pane reduces to the date headers, the date toggles and the written-date menu items. Even the "Written" date mostly comes from date annotations made by transcription, though Set Written Date works on typed notes.
- **Solid.** `InfoPane*` ports the layout, the headers, the date toggles, the header menu and read-only capture items with OPFS photos.

## 6. Accessibility (`docs/accessibility.md`)

- Menus follow the WAI-ARIA menu-button pattern:
  - The trigger has `aria-haspopup`, `aria-expanded` and `aria-controls`.
  - Enter, Space and ArrowDown open at the first item; ArrowUp opens at the last.
  - One roving tab stop. Arrows wrap; Home and End jump to the ends.
  - Typeahead matches label prefixes case-insensitively, with repeated letters cycling and a 700 ms boundary.
  - Escape restores focus to the trigger. Tab or an outside pointer closes the menu.
  - Disabled items stay focusable with `aria-disabled`.
- Dialogs are modal (`showModal`). New and Rename are `dialog`; Delete is `alertdialog`, which focuses Cancel. Focus is trapped and restored to the notebook button. Validation keeps the dialog open with `aria-invalid` and `aria-errormessage`.
- The note list is a virtual `listbox` with `aria-activedescendant`, `aria-setsize` and `aria-posinset`, and `aria-selected` on the reading note.
  - The option name is the title; the full date is its description.
  - Arrows, Home/End and PgUp/PgDn move focus, which is separate from the reading selection. Enter and Space open.
  - A focused option stays mounted.
- The editor is a `main` landmark with `role=textbox`, `aria-multiline` and the label "Notebook". Markers and highlights are kept out of the accessibility tree.
- Focus shows as a 2 px `:focus-visible` outline in ink. Pane toggles expose `aria-pressed`, and the complementary landmarks have distinct names.
- Contrast: default secondary ink (50%) is 2.82:1 and fails WCAG AA. That is accepted, and the app doesn't claim AA. `prefers-contrast: more` raises secondary and tertiary to 70%, which passes axe.
- Pinch zoom stays on in the web build. Touch inputs are at least 16 px.
- The gate: three axe passes per state, in light and dark, desktop and touch, with menus and prompts open. Zero violations and no console warnings.
- Swift: labels and help on toolbar buttons, an accessibility sort priority on info headers, and the row date label. VoiceOver on device was deferred.

## 7. Performance budgets (`docs/perf-baselines.md`, `docs/engine.md`, `docs/web-rewrite.md`)

`docs/perf-baselines.md` defines **gates and methodology, not recorded numbers**: results live in `.git/bench/history.sqlite`, and I found no committed baseline values in any version of the file.

- **Probes and keys.** `launch.readingNoteLaidOutMs` and `launch.longestStallMs`; `panes.noteSwitch.latencyMs`; `panes.{notes,info}Toggle{Open,Close}` and `notesDrag*` hitchRatio; `scroll.{6000,20000}` and `scroll.infoPane.*` hitchRatio and blankFrames; `memory.sidebar.*KiB`; `stall.*`; `keystroke.*`; `library.openMs`; `sync.roundMs`.
- **Absolute gates.**
  - E9: the notebook-delete and purge write paths take at most 16 ms on main.
  - E9b: delete-current and switch-notebook have a longest single stall of at most 100 ms over 5 rounds (info pane closed).
- **Regression rule.** Over 5% (Mac) or 10% (iOS), over the larger side's spread, and at least 0.5 ms. Scroll hitch ratio uses 10% (Mac) and 15% (iOS). A/A acceptance needs ≤5% delta and ≤15% spread.
- **Measurement.** `scripts/bench` on a MacBook Air M1 or the iOS simulator. Rounds with more than 5.2 foreign cores are discarded. A quiet lease is used. Scroll and pane probes drive offsets directly, not gestures. Frames come from `displayLink`.
- **Solid engine p95 targets** on 20k blocks / books-3:
  - `notebooks.snapshot` 25 ms (measured 8.7 / 22.5)
  - `notes.rows` 10 ms
  - `notebooks.list` 2 ms
  - `notebooks.spine` 80 ms (62 / 34)
  - `blocks.page` (64 blocks) 5 ms
  - `notebooks.create` 25 ms
  - `notes.create` 10 ms
  - a save queued during a sync apply waits at most 50 ms (measured 7.5)
- **Solid search.** No numeric budget: a low-priority, debounced, cancellable job with a SQL limit.
- **Solid launch.** A `localStorage` snapshot (512 KB at most) paints before the worker boots.

## 8. Engine architecture

**Swift `NotebookEngine`** (`Engine.swift`, `docs/architecture.md`):
- Facade: `Engine { notebooks, notes, documents, transcription, sync, preferences, secrets }`, built from an injected `EngineConfiguration`.
- Layering: Library → nothing; Sync and Document → Library; Transcription → Library, Document and Providers; Preferences → Library and Providers. Lint enforces it.
- Read models (`Notes`, `Notebooks`, `NoteDetail`, `Documents`, `SyncSession`) are `@Observable @MainActor`, and SwiftUI observes them directly.
- Writes are `async throws(EngineError)` methods such as `notes.create/delete/move/copy/restore/permanentlyDelete/emptyRecentlyDeleted/discardBlankNotes` and `notebooks.create/rename/delete/select`.
- There is one off-main `LibraryWriter` (the only read-write connection). Every write is a synchronous job inside one `BEGIN IMMEDIATE` transaction. It produces a `LibraryDelta`, which `DeltaRouter` applies to notebooks, then notes, documents and sync before the call returns.
- Reads use read-only lanes: pages, queries and sync.
- Snapshots for launch and switch are built off main, replay any buffered deltas, and install in one main-thread update.
- **"Command"** here means the editor's `DocumentCommand`: applyTextEdit, split, merge, replaceSelection, reconcile, editAnnotations, setKind, setIndent, toggleTasks, moveBlocks, placeBlocks, setStyle, undo and redo. They are performed on `NotebookDocument`, which owns undo and debounced saves (0.8 s). Library operations are plain async methods, not commands.

**Swift schema 5 beyond the editor tables:**
- `notebooks(id, name UNIQUE NOCASE, created_at)`
- `notes(... written_date, chosen_written_date, deleted_at [Recently Deleted], revision, title, is_blank, hidden, trailing_date, incoming, remote_revision)`
- `block_fts` (FTS5)
- `captures`, `capture_versions`, `capture_requests` (write-once triggers), `capture_blocks` (trigger-maintained)
- `sync_outbox`, `sync_records`, `sync_inbox`, `sync_tombstones`, `sync_meta`

Settings are not in SQLite: they live in UserDefaults and KVS. Undo history lives in `undo-history.json` (500 steps). Photos live in `Captures/<uuid>/`, the staged Trash export in `PendingTrash`.

**Solid engine** (`packages/engine`, `docs/engine.md`, `docs/web-rewrite.md`):
- The same facade, run in a Web Worker on one SQLite connection: OPFS SAH pool, or a page-log VFS in Tauri.
- The request path: `call(op, args)` over a MessagePort → Host → Writer job in a savepoint transaction → a `LibraryDelta` event posted before the reply → on main, the delta router applies it to read models, wrapped in Solid's `batch`.
- Engine state is plain immutable values plus `subscribe`. Signals live only in the app's `*Model.ts` stores, keyed by ID.
- Operations: `notebooks.{list,snapshot,spine,create,rename,delete}`, `notes.{rows,create,delete,discardBlank,details,setWrittenDate}`, `blocks.*`, `history.*`, `layout.*`, `import.*` and `library.flush`.
- The schema adds `block_layout` (a per-device line-count cache), `undo_history` (one row), `capture_keys` and `seq` integer handles. `block_fts` uses external content. The schema version is a DDL hash.

## 9. Feature checklist

Platform: **M** = macOS, **i** = iPhone, **M+i** = both. Solid: **S✓** = present in the Solid rewrite, **S~** = partial, **S✗** = absent.

**Shell and navigation**
- Three panes: notes, editor and info (M+i, S✓)
- Mac: the window grows to fit opened panes instead of narrowing the column (M, S~: the column slides, the browser window can't grow)
- Resizable pane widths with persistence, 230–400 and 230–500 (M, S✓ widths, persistence *(unverified)*)
- Trackpad horizontal swipe opens and closes panes (M, S✗)
- iPhone swipeable three-pane strip with a spring and a 60%-wide info pane (i, S✓ via a scroll-snap pager)
- Pane swipe blocked while the text scrolls or a selection drags (i, S~)
- Chrome hides while typing, goes translucent on scroll, returns on pointer movement (M+i, S✗ *(inferred from absence)*)
- Traffic lights follow chrome visibility (M, S✗)
- Escape chain: panes, then editor, then full screen (M, S✗)
- Menu bar: New Note, Settings, Undo/Redo, pane toggles ⌘1/⌘2, Zoom ⌘+/−/0, Format menu (M, S~: keyboard shortcuts only)
- Shake to undo (i, S✗)
- Background save task, terminate flush (M+i, S~: `pagehide` snapshot)
- Launch at newest note, scrolled to the end, no animation (M+i, S✓)
- Launch snapshot painted before the engine boots (S only)
- Single-tab lock "open in another tab" (S plan)
- Error alerts per operation ("Open Notebook", "Delete Note"…) (M+i, S~)

**Note list**
- Virtualized rows with title and sort-date line (M+i, S✓)
- Selected-row tab border merging into the hairline (M+i, S✓)
- Reveal the reading note in the list (M+i, S✓)
- Note count summary "N notes / results / deleted notes" (M+i, S✓)
- Activity spinner "Loading note…" or "Refreshing…" (M+i, S✓)
- Sort by Written, Started or Edited (M+i, S✓)
- New Note (button and ⌘N), reusing a blank note (M+i, S✓)
- Mac hover × delete on rows (M, S✗)
- iPhone swipe-right to delete with haptics (i, S✗)
- Row context menu: Move ▸, Copy ▸, Duplicate, Delete (M+i, S✗)
- Delete confirmation for non-blank notes (M+i, S✗)
- Recently Deleted mode with Restore, Delete Permanently and Delete All (M+i, S✗)
- Permanent delete exports Markdown to the system Trash, with crash recovery (M+i, S✗; web passes a no-op)
- Empty states and the "No Notes" placeholder in the editor (M+i, S~)
- iPhone collapsing large-title header (32 pt → 0.62 scale) with a gradient backdrop (i, S~ *(unverified)*)
- Keyboard listbox navigation (S✓; Swift used native lists)

**Notebooks**
- Notebook picker menu with ✓ on the current one (M bottom capsule, i title menu; S✓)
- New, Rename and Delete Notebook prompts with name validation (M+i, S✓)
- Delete only when more than one notebook exists; contents go to the Trash (M+i, S✓ delete, S✗ Trash)
- Every notebook keeps a live note; a new notebook opens with the caret in its note (M+i, S✓)
- One-step notebook switch, no empty state (M+i, S✓)
- Remembered current notebook (M+i, S✓ *(inferred)*)
- Import Notebook Library (Swift snapshot) (S only)

**Search**
- Search field: Mac top capsule, iPhone bottom glass capsule (M+i, S~: disabled placeholder)
- FTS5 prefix search with AND across a note, title-weighted, one hit per note, at most 100 hits (M+i, S~: index only)
- 10-word snippets replacing the date line (M+i, S✗)
- Opening a hit scrolls the paragraph to 1/3 of the viewport and selects the match (M+i, S✗)
- Scoped to the current notebook (M+i, S✗)

**Settings and appearance**
- Settings sheet (Mac glass 560×500, iPhone list sheet) (M+i, S✗)
- Theme: System, Light, Dark (M+i, S~: the model only)
- Six font families, EB Garamond bundled (M+i, S~)
- Per-platform text size and body weight (M+i, S~)
- Custom ink and paper colours for light and dark, with presets and HSB sliders (M+i, S✗)
- Line and paragraph spacing presets; Reset Appearance (M+i, S✗)
- Zoom ⌘+/−/0 (M, S✗)
- Sync section: iCloud toggle, status, resolutions, Sync Now (M+i, S✗; sync is stage 3)
- API Keys and the Codex account (transcription) (M+i / Codex M, S✗)
- Edit Transcription Prompt (M window, i sheet; S✗)
- Settings mirrored through iCloud KVS (M+i, S✗)
- `prefers-contrast: more` support (S only)

**Info pane**
- Sticky per-note header with Created or Written and Edited (M+i, S✓)
- Relative/absolute date toggle, persisted and synced (M+i, S✓)
- Note actions ⋯: Show/Hide Alts, Set Written Date, Clear Written Date, full-date section (M+i, S✓ menu, S~ actions)
- Written-date calendar (M popover, i sheet; S✗ *(inferred)*)
- Capture items with thumbnails, page labels, emphasis stripe, dimming and click-to-align (M+i, S✓ read-only)
- Capture ⋯ menu: Add Pages, Continue, Originals, Versions, Rerun (M+i, S✗; transcription)
- Floating Hide Alts button (M+i, S✗)

**Misc**
- Library-wide undo that survives relaunch (M+i, S✓)
- Remove Note Separation and Split Note Here (M+i, S *(editor agent's scope)*)
- No share sheet, widgets, App Intents, Spotlight, URL schemes or Handoff (none found in a grep of `Sources/`)
- Debug hang watchdog and `scripts/nb` verification bridge (M+i development, S: verify skill)

## 10. Reusable UI elements

- **Glass capsule toolbar** (`Chrome/GlassToolbar.swift`): padding 5 or 6, button style at 0.07/0.13/0.16, divider 16 or 20 high. Used by the formatting bars.
- **Icon toolbar button**, 28×26, SF Symbol 13 pt medium, with a pressed tint (`PressedTintButtonStyle`). Used for sidebar toggles, Settings, Sort and New Note. iPhone uses 44×44 hit areas.
- **Glass circle button**: the iPhone compose button, 46 pt.
- **Glass search capsule** with a magnifier, clear button, compact/expanded state and scroll-linked glass opacity.
- **Notebook picker capsule** (icon, name, count, chevrons) and the **large-title menu header** (iPhone).
- **Menu button** with checkmarked items, sections, submenus (Move ▸), destructive roles, disabled info rows with subtitles, and typeahead (Solid `MenuFocus.ts`).
- **Context menu** on rows and gaps. **Confirmation dialog** or alert with a destructive button. **Text prompt dialog** with validation.
- **List row**: title, secondary line, trailing actions, selection tab-border shape (`SelectedTabBorder`), hover-revealed action, and swipe-to-reveal with a threshold, haptics and rubber-banding.
- **Virtualized listbox** (Solid `NoteListbox.tsx`, `ListboxFocus.ts`).
- **Drawer and pane system**: spring-driven progress, a gesture router that locks to one drawer, and a resize handle (16 pt), hairline divider and pane clipping.
- **Chrome visibility controller**: regions × three levels, with fade animation.
- **Scroll fade mask** (top and bottom gradients) and the **status-bar fade**.
- **Popover with pointer** (`Chrome/PopoverPointer.swift`): a glass arrow placed against an anchor rect and clamped to bounds. Used for alt and date popovers and the formatting capsule.
- **Sliding segmented picker** (`Chrome/macOS/SlidingSegmentPicker.swift`): circular icon segments with a matched-geometry thumb. The standard segmented `Picker` is also used for Theme and for Light/Dark colours.
- **Settings group, row and action row** (rounded 12 pt fills at 0.045 primary), a **stepper row**, and a **preset menu row**.
- **Colour popover**: preset swatches plus HSB sliders, with a live preview (`AppearanceColorPopover.swift`). A **colour swatch button**.
- **Calendar date picker** in a popover or sheet (`WrittenDatePicker.swift`).
- **Sticky header row** with label/value date lines and selectable text (`SelectableInfoValue`), plus a tap-to-toggle value.
- **Thumbnail item** with a badge (spinner or paused), emphasis stripe and dimming (capture items).
- **Floating corner button** (Hide Alts) and a **progress bubble** (transcription), positioned above the keyboard.
- **Sheet or modal panel**: glass, radius 24 or 28, with a 0.2 black scrim and shadow 0 0 20.
- **Empty-state placeholder**: a title plus a hint.
- **Mini progress spinner** with an accessibility label.
- **Haptics**: firm, light, tick and notch (`Editor/iOS/Haptics.swift`).
