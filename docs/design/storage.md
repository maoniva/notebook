# Storage

The tables of a library file, and how `notebook-store` reads and writes them. This note fills in the points that
`docs/architecture.md` settles under "Storage" and creates only what Phase 1 needs: notebooks, notes, blocks, saved
note heights for each text layout environment, the viewport anchor that a notebook reopens at, and the text size.

The design is fresh (ADR 0001). `docs/research/ts-editor.md` describes how the TypeScript editor stored the same
things; where this note agrees with it, the reason given here is the reason.

## What Phase 2 adds

Phase 2, the sidebars (spec #121), adds the following, designed here before any of it is built (ticket #124). Each
ticket that builds a part raises the library file version, adds its upgrade step and a saved file of the version
before it ("Upgrading a file"). Until a part is built, `schema.sql` in `notebook-store` says what a file
holds; this note says what it will hold when the phase lands.

| Added | Where in this note |
|---|---|
| Notebook names unique without regard to case, and listed by name | `notebooks`, "Reading the notebooks" |
| A note's written day, its deleted state and its note preview | `notes`, "Deleted notes", "The note preview" |
| The note order, by written, created or modified, in every read | "The note order" |
| The search index over blocks | `block_search`, "Searching" |
| The choices and sidebars a device keeps | `saved_choices`, `saved_sidebars` |
| When the library was last in use | `saved_last_in_use`, "Reading when the library was last in use" |
| Moving, copying and duplicating a note, and deleting a notebook | "Moving, copying and duplicating a note", "Writing" |
| The upgrade steps for all of the above | "Phase 2's upgrade steps" |
| What Phase 3's sync will need of these tables | "What sync will need" |

`docs/research/old-app-library.md` describes how the Swift app did the same things. Where this note differs from
it, it says so and why.

## The file

- **One SQLite file per library**, named `library.sqlite` in the data folder (`docs/architecture.md`, "Identity").
  Tests and generated libraries put theirs under `/var/tmp/notebook-rust/`.
- **Text is UTF-8.** SQLite's default database encoding is UTF-8 and the file never sets another, so a block's
  text comes back byte for byte as it was written and text offsets count the same bytes (ADR 0004).
- **Every table is `STRICT`,** so SQLite refuses a value of the wrong type instead of converting it.
- **Every connection sets these pragmas on opening,** after the version check below has accepted the file:

| Pragma | Value | Why |
|---|---|---|
| `foreign_keys` | `ON` | Deleting a note deletes its blocks and saved heights; a block cannot point at a note that does not exist. SQLite turns this off on every new connection, so it is set every time. |
| `journal_mode` | `WAL` | Reads at launch never wait for a save, and a save writes the log once instead of the pages twice. It is stored in the file, but setting it again is harmless. |
| `synchronous` | `NORMAL` | With WAL this never corrupts the file. A power cut can lose the last saves made before it; a crash of the app loses nothing that was committed. The alternative, `FULL`, waits for the disk on every save and threatens the 5 ms budget for saving three blocks. |

## Ids and row numbers

Each notebook, note and block has two keys, as `docs/architecture.md` settles:

- **The id** is made on the device and is what every other crate sees. It is 16 bytes, stored as a `BLOB` of
  exactly 16 bytes, laid out as a UUID of version 7: 48 bits of milliseconds since the Unix epoch, then the version
  and variant bits, then 74 random bits. `notebook-model` makes ids from a time and random bytes that are passed in,
  so tests get fixed ids. Ids made one after another are close in value, so new rows land beside each other in the
  id index instead of all over it. Random bits keep two devices from making the same id.
- **The row number** is an `INTEGER PRIMARY KEY`, which SQLite uses as the row's own key. It is 1 to 8 bytes
  instead of 16, so every reference from one table to another, and every index that holds one, is small. It never
  leaves `notebook-store`, and the store keeps none of them between two requests: every request names things by
  id and turns ids into row numbers inside its own transaction. That is why the tables need no `AUTOINCREMENT`: a
  row number freed by a delete may be reused, and nothing outside the database remembers the old one.

The row number columns are called `notebook_row`, `note_row`, `block_row` and `environment_row`, both in the table
they belong to and in every table that refers to it.

## Times

**Created** and **modified** are whole milliseconds since the Unix epoch, in UTC, stored as `INTEGER`. The time is
passed in from outside, never read by the store, so a test with a fixed clock writes fixed rows. The time a note
was moved to Recently Deleted is stored the same way.

**A day**, such as a note's written day, is a whole number of days since 1 January 1970, stored as `INTEGER`. It
names a day on the calendar and has no time zone: the day a person picks is that day wherever the note is read.
22 November 2026 is day 20,779.

## Tables

Values marked **rebuildable** are worked out from blocks. Deleting them loses nothing: "Rebuilding" below gives the
statements that make them again. Every other value is content or a person's own state.

### `notebooks`

```sql
CREATE TABLE notebooks (
    notebook_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    name TEXT NOT NULL,
    created INTEGER NOT NULL
) STRICT;

CREATE UNIQUE INDEX notebooks_by_name ON notebooks (name COLLATE NOCASE);
```

| Column | Why |
|---|---|
| `notebook_row` | The small key that notes refer to. |
| `id` | The notebook's id made on the device. |
| `name` | A notebook is a named collection (`GLOSSARY.md`). |
| `created` | When the notebook was made. Nothing shows it, but it cannot be recovered later, and sync needs it to say which of two notebooks with one name is the later (`docs/design/sync.md`, "Notebook names"). |

**Names are unique without regard to case.** `notebooks_by_name` refuses a second notebook whose name differs from
another's only in the case of its letters, and gives the notebooks in the order the notebook switcher lists them,
with no sort ("Reading the notebooks").

- **The comparison is SQLite's `NOCASE`:** the 26 letters A to Z equal their lower case, and every other character
  equals only itself. So `Journal` and `journal` are one name, and `Élan` and `élan` are two (`docs/not-yet.md`).
  SQLite has no comparison of its own that folds other letters, and one registered by the program would make the
  file unreadable by every other tool and by an older build. Hebrew, Arabic and the other scripts without case
  lose nothing.
- **`notebook-model` holds the same comparison** as one function, bytes compared with ASCII letters folded, for
  the dialog that refuses a name before a save is sent, and for sync's merge. The index is the backstop: a save that
  would break it fails whole, like any refused save.
- **What else a name may be** (not empty, not only whitespace) is `notebook-model`'s rule, as for a block's text.
- **The index is separate from the column** so that the upgrade step that brings it is one `CREATE INDEX` and
  makes no table again.

A library with no notebook is given one by `notebook-library` with an ordinary save (see `docs/not-yet.md`). Which
notebook opens is in `saved_choices`.

### `notes`

```sql
CREATE TABLE notes (
    note_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    notebook_row INTEGER NOT NULL REFERENCES notebooks (notebook_row) ON DELETE CASCADE,
    created INTEGER NOT NULL,
    modified INTEGER NOT NULL,
    block_count INTEGER NOT NULL DEFAULT 0,
    text_bytes INTEGER NOT NULL DEFAULT 0,
    large_heading_count INTEGER NOT NULL DEFAULT 0,
    small_heading_count INTEGER NOT NULL DEFAULT 0,
    written INTEGER CHECK (written BETWEEN -2147483648 AND 2147483647),
    deleted INTEGER,
    preview TEXT,
    written_or_created_day INTEGER GENERATED ALWAYS AS (coalesce(written, created / 86400000)) VIRTUAL
) STRICT;

CREATE INDEX notes_in_written_order ON notes (notebook_row, written_or_created_day, created, id)
    WHERE deleted IS NULL;
CREATE INDEX notes_in_created_order ON notes (notebook_row, created, id) WHERE deleted IS NULL;
CREATE INDEX notes_in_modified_order ON notes (notebook_row, modified, id) WHERE deleted IS NULL;
CREATE INDEX deleted_notes ON notes (notebook_row, deleted, id) WHERE deleted IS NOT NULL;
```

The four columns after `small_heading_count` are Phase 2's.

| Column | Why |
|---|---|
| `note_row` | The small key that blocks and saved heights refer to. |
| `id` | The note's id made on the device. |
| `notebook_row` | The notebook the note is in. Moving a note to another notebook changes this and nothing else. |
| `created` | When a person began the note (`GLOSSARY.md`). |
| `modified` | When a person last changed the note. Written by every save that changes one of its blocks. Setting the written day, moving the note to Recently Deleted or back, and moving it to another notebook leave it as it is. |
| `written` | The day a person says the note was written (`GLOSSARY.md`), or null when they have set none. Set and cleared by hand only. The `CHECK` keeps it within the 32 bits sync's payload gives it. |
| `deleted` | Null for a note in its notebook. For a note in Recently Deleted, when it was moved there. See "Deleted notes". |
| `preview` | **Rebuildable.** The note preview, or null for a blank note. Kept by triggers. See "The note preview". |
| `written_or_created_day` | Worked out by SQLite from `written` and `created` whenever it is read, and stored only in `notes_in_written_order`: the day that places the note in the written order. See "The note order". |
| `block_count` | **Rebuildable.** How many blocks the note holds. With `text_bytes`, it lets `notebook-view` estimate a note height that has not been saved, without reading the note's blocks. Kept by triggers. |
| `text_bytes` | **Rebuildable.** The total length in bytes of the note's block texts. Kept by triggers. |
| `large_heading_count`, `small_heading_count` | **Rebuildable.** How many of the note's blocks are large headings (`kind` 1) and small headings (`kind` 2). A heading is set larger, with more space around it, than a body block, so the estimate adds what each heading's one line and spacing take beyond a body line's. List items and section breaks are as tall as body blocks of the same text, near enough, so no other kind is counted. Kept by triggers. |

A note always holds at least one block (`GLOSSARY.md`). That is a rule of the edits, not of the tables: a check in
SQLite would need a trigger on every delete, and a save that removes a note's last block in the same transaction
as it adds the next would trip it halfway.

A note has no title (`GLOSSARY.md`). Whether it is a blank note is read from its preview: a note is blank exactly
when `preview IS NULL`.

#### The note order

The note order is the order of a notebook's notes, earliest first, by written, created or modified as the person
chooses (`GLOSSARY.md`). Each order is a list of columns, ending in `id` so that two notes equal in everything
before it still have one order on every device:

| Note order | Stored as | Ordered by | Index |
|---|---|---|---|
| Written | 0 | `written_or_created_day`, `created`, `id` | `notes_in_written_order` |
| Created | 1 | `created`, `id` | `notes_in_created_order` |
| Modified | 2 | `modified`, `id` | `notes_in_modified_order` |

The numbers are fixed forever once a library holds them, as a block's kinds are. Written is the order when the
person has chosen none.

- **Each order has an index,** so the notes of a notebook are read in order with no sort, and the note after or
  before any note is one seek ("Reading at launch", step 5). Three indexes cost a few bytes a note; a save that
  changes a block rewrites one entry of `notes_in_modified_order`, since it changes `modified`.
- **Every index leaves deleted notes out** (`WHERE deleted IS NULL`), so a read in order cannot return one, and
  Recently Deleted costs the notebook's reads nothing however full it is. SQLite uses such an index only for a
  statement that itself says `deleted IS NULL`, so every read of a notebook says it ("Deleted notes").
- **The written order's day** is the written day, or for a note with none the day it was created, then the created
  time, then the id, as the owner decided. `written_or_created_day` is that day. The day a note was created is
  counted in UTC, `created / 86400000`, because a column an index holds must come out the same whenever and
  wherever it is worked out. A note created in the first hours after midnight, by the clock of a place east of
  Greenwich, therefore counts as the day before among notes whose written day was set by hand
  (`docs/not-yet.md`). Notes with no written day are in created order among themselves whatever the time zone,
  since the day never runs against the created time.
- **`notebook-model` holds the same three orders** as one function from a note's written, created, modified and
  id to its place, comparing ids byte by byte as SQLite compares `BLOB`s. The app keeps its notes in the chosen
  order with it and never asks storage for the order again ("The note order in every read").

Measured on 22 November 2026 on the Linux machine with the bundled SQLite 3.54.1, with other builds running, on
the large generated library (240 notes, 20,152 blocks) after Phase 2's upgrade steps, and on a generated notebook
of 20,000 notes:

| Read | Written | Created | Modified |
|---|---|---|---|
| Every note of the notebook in order, with its preview and saved height, 240 notes: the median, and 95 in 100 within | 0.28 ms, 0.32 ms | 0.29 ms, 0.31 ms | 0.30 ms, 0.33 ms |
| The note after a note | 0.03 ms, 0.05 ms | 0.04 ms, 0.06 ms | 0.03 ms, 0.04 ms |
| The last block of the last note, where a first launch opens | 0.07 ms, 0.09 ms | 0.07 ms, 0.09 ms | 0.05 ms, 0.06 ms |
| Every note of a notebook of 20,000 notes in order | 13.3 ms, 22.4 ms | 11.1 ms, 19.5 ms | 20.9 ms, 34.2 ms |
| The note after a note, among 20,000 | 0.05 ms, 0.06 ms | 0.03 ms, 0.04 ms | 0.03 ms, 0.04 ms |

So the three orders cost the same, and no read of a notebook is slower for being in an order other than created.
Reading every note grows with the number of notes, about 0.6 to 1 µs a note; the modified order is the slowest of
the three in a large notebook because its index visits the notes' rows in no order of the file.

#### Deleted notes

A note in Recently Deleted is its row with `deleted` set to the time it was moved there, and its blocks as they were.
Restoring it sets `deleted` back to null. Nothing else changes either way: not a block, not `modified`, not a saved
height. Undo of the deletion is that same save, and Redo a deletion again (#693). A deleted note stays until a person
restores it or deletes it for good; nothing removes it by its age.

- **A column, not a table of deleted notes.** A restored note must come back with its id, its blocks and their
  ids, so that sync sees one record whose deleted state changed (`docs/design/sync.md`, "A note's deleted state"),
  and moving 8,200 blocks to another table and back would cost what the column gives for nothing.
- **The time, not a flag,** because sync carries it and joins two devices' changes by it.
- **Deleting a note for good** removes its row, and its blocks and saved heights with it, as a save's "notes to
  remove" always did. An untouched note is in no save, so it never passes through Recently Deleted.

**Every read of a notebook leaves deleted notes out**, by saying `deleted IS NULL` wherever it reads `notes`:

| Read | How a deleted note is left out |
|---|---|
| The notes of a notebook, and the walk from note to note | The statement says `deleted IS NULL` and reads one of the three indexes, none of which holds a deleted note |
| The blocks beside a block, and around a place in a note | Finding the block's or the place's note says `deleted IS NULL`; a deleted note is answered as an unknown block or note |
| The saved viewport anchor | Used only when its block's note is in the notebook and not deleted; otherwise launch falls back as when the block is gone |
| Search | The hits are joined to `notes` with `deleted IS NULL` |
| A notebook's count of notes | Counted through `notes_in_created_order` |

Reading a note by its id ("Reading a note") reads a deleted note too. It is not a read of a notebook: it stays
inside the note, and the app needs it to show or undo into a note it names.

The note list's Recently Deleted is read by a request of its own, which names the notebook,
`StorageRequest::ReadDeletedNotes`, answered with each note's summary as a notebook's read gives it, with no saved
height, and when it was deleted (`DeletedNote`, #133):

```sql
SELECT id, deleted, created, modified, written, preview FROM notes
WHERE notebook_row = :notebook_row AND deleted IS NOT NULL
ORDER BY deleted, id;
```

`deleted_notes` gives that order with no sort, the note deleted longest ago first. The open library then puts the notes
in the note order, which is how the note list shows them (#955), and keeps them so. Recently Deleted is the current notebook's: a note is restored into the notebook it was deleted
from, and deleting a notebook removes its deleted notes with it.

#### The note preview

The note preview is the text that stands for a note in its note list row: the note's first line that is not blank,
cut short (`GLOSSARY.md`). A block's text holds no line break, so that is the text of the note's first block that
holds something other than whitespace:

```sql
SELECT substr(trim(text, :whitespace), 1, 60) FROM blocks
WHERE note_row = :note_row AND trim(text, :whitespace) <> ''
ORDER BY order_key LIMIT 1;
```

- **Whitespace** is the 25 characters Unicode gives the property `White_Space`, which is what Rust's
  `char::is_whitespace` tests and what makes a note blank (`GLOSSARY.md`). In the triggers it is written out as
  `char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197, 8198, 8199, 8200, 8201, 8202,
  8232, 8233, 8239, 8287, 12288)`, since SQLite's `trim` takes off only spaces unless it is told otherwise. A test
  in `notebook-store-sqlite` checks the list against `char::is_whitespace` for every character.
- **Cut at 60 characters**, as the spec assumes, counted as SQLite's `substr` and Rust's `chars` both count them.
  A note list row is one line and is cut again to its width when it is drawn. The cut at 60 can fall inside a
  letter made of several characters, such as a flag (`docs/not-yet.md`).
- **Null for a blank note.** The row then reads "New Note", which is the note list's wording, not storage's.

**A column kept by triggers, not a query when the list is read.** The launch read already returns one row for
each note and reads no block for them; with the preview a column, it still does. Measured as above, reading the
id and preview of the 240 notes took 0.05 ms from the column and 0.44 ms from the query, which seeks the first
block of every note; in a notebook of 20,000 notes the query would add about 30 ms to the read that opens it.
The column costs a save one more seek for each block it writes ("Triggers"), and 60 characters a note.

`notebook-model` holds the same rule as one function from a note's blocks to its preview. The note list shows
the stored preview, except for a note whose first blocks are loaded and changed since the last save, where it
shows what that function makes of the loaded blocks, so that a row follows the typing without waiting for a save.

### `blocks`

```sql
CREATE TABLE blocks (
    block_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    note_row INTEGER NOT NULL REFERENCES notes (note_row) ON DELETE CASCADE,
    order_key BLOB NOT NULL CHECK (length(order_key) > 0 AND substr(order_key, -1) <> x'00'),
    kind INTEGER NOT NULL CHECK (kind BETWEEN 0 AND 6),
    checkbox_checked INTEGER NOT NULL DEFAULT 0 CHECK (checkbox_checked IN (0, 1) AND (checkbox_checked = 0 OR kind = 5)),
    indent INTEGER NOT NULL CHECK (indent BETWEEN 0 AND 8),
    text TEXT NOT NULL CHECK (instr(text, char(0)) = 0),
    spans BLOB NOT NULL DEFAULT x'' CHECK (length(spans) % 9 = 0)
) STRICT;

CREATE UNIQUE INDEX blocks_in_order ON blocks (note_row, order_key);
```

One row per block, as `docs/architecture.md` settles. A block is the smallest thing that is saved and synced on its
own (`GLOSSARY.md`), so a row holds the whole block and nothing about any other block.

| Column | Why |
|---|---|
| `block_row` | The small key. |
| `id` | The block's id made on the device. A patch names blocks by id (ADR 0003). |
| `note_row` | The note the block is in. A block that moves to another note keeps its id and changes this. |
| `order_key` | The block's place among the blocks of its note. See "Order keys". |
| `kind` | See "How a block is stored". |
| `checkbox_checked` | Whether a checkbox list item is checked. It can be 1 only on a checkbox list item, so a block that stops being one cannot carry a stale state. |
| `indent` | From 0 to 8, as `GLOSSARY.md` defines. The list item rule, which limits how deep indenting a list item can put it, belongs to the edits (ADR 0002) and is not checked here: a stored list item can be any number deeper than the block before it. |
| `text` | The block's text, UTF-8. |
| `spans` | The block's formats. See "How a block is stored". |

`blocks_in_order` gives the order of a note's blocks, finds the blocks before and after any block with one seek,
and makes two blocks with the same order key in one note impossible.

The `CHECK`s repeat rules that `notebook-model` already enforces when it builds a value. They are there so that a
bug in `notebook-store` cannot write a row that `notebook-model` would refuse to read back.

Nothing about a block's layout is stored: not its height, not its line count. A block is laid out before it can be
seen (`docs/architecture.md`, "Geometry"), and the notebook height comes from note heights.

### `layout_environments`

```sql
CREATE TABLE layout_environments (
    environment_row INTEGER PRIMARY KEY,
    text_width INTEGER NOT NULL,
    text_size INTEGER NOT NULL,
    layout_fingerprint BLOB NOT NULL CHECK (length(layout_fingerprint) = 8),
    last_used INTEGER NOT NULL,
    UNIQUE (text_width, text_size, layout_fingerprint)
) STRICT;
```

A text layout environment is everything outside the content that changes how tall blocks are (`GLOSSARY.md`). A
saved note height is only true in the environment it was laid out in, so each one names its environment.

| Column | Why |
|---|---|
| `environment_row` | The small key that saved heights refer to. |
| `text_width` | The width given to text, in whole pixels. |
| `text_size` | The text size, in whole pixels, as the text layout environment defines it. |
| `layout_fingerprint` | 8 bytes from `text-layout` that change whenever the bundled fonts or the way it breaks lines change. A font upgrade or a layout library upgrade then makes old heights unused instead of wrong. The settings that change a note's layout are mixed in too, and leave the bytes as they are at their defaults (`docs/design/settings.md`, "What a saved note height is keyed by"). `text-layout` and `notebook-drawing` own how it is made; storage only compares it. |
| `last_used` | When a launch last used this environment, so the oldest can be dropped. |

Every column is **rebuildable** in the sense that matters: the table holds no content, and an environment that is
missing is added again the next time it is used.

**At most four environments are kept.** Resizing a window or changing the text size makes a new environment, and
each one holds a height for every note. When the launch read or a save adds a fifth, the store drops the one with the oldest
`last_used`, with its heights. Four covers a phone held both ways and a desktop at two widths.

### `note_heights`

```sql
CREATE TABLE note_heights (
    note_row INTEGER NOT NULL REFERENCES notes (note_row) ON DELETE CASCADE,
    environment_row INTEGER NOT NULL REFERENCES layout_environments (environment_row) ON DELETE CASCADE,
    height INTEGER NOT NULL CHECK (height >= 0),
    PRIMARY KEY (note_row, environment_row)
) STRICT, WITHOUT ROWID;
```

| Column | Why |
|---|---|
| `note_row` | The note. |
| `environment_row` | The text layout environment it was laid out in. |
| `height` | **Rebuildable.** The note height, in whole pixels: its blocks as laid out, without its margins (`GLOSSARY.md`). |

The table has no row number of its own (`WITHOUT ROWID`): it is only ever reached by its key, so the key is the
row. The key starts with `note_row` because the triggers delete a note's heights in every environment at once, and
the launch read looks up one note in one environment, which the same key serves.

A height is saved only when it is exact. `notebook-view` knows a note's height exactly when it has laid out every
block of the note, or when it started from an exact saved height and laid out every block that changed since.
Otherwise the save carries no height for that note, and the next launch estimates it.

### `saved_viewport_anchors`

```sql
CREATE TABLE saved_viewport_anchors (
    notebook_row INTEGER PRIMARY KEY REFERENCES notebooks (notebook_row) ON DELETE CASCADE,
    block_row INTEGER REFERENCES blocks (block_row) ON DELETE SET NULL,
    distance_below_viewport_top INTEGER NOT NULL,
    height_above_in_note INTEGER CHECK (height_above_in_note >= 0),
    environment_row INTEGER REFERENCES layout_environments (environment_row),
    CHECK ((height_above_in_note IS NULL) = (environment_row IS NULL))
) STRICT;
```

The viewport anchor is what is saved so that a notebook reopens at the same place (`GLOSSARY.md`). It is the
person's own state on this device, not content, so it is in a table of its own that sync will leave alone, instead
of in a column on `notebooks`.

| Column | Why |
|---|---|
| `notebook_row` | One saved anchor per notebook. |
| `block_row` | The anchor's block. If the block is deleted it becomes null, and launch falls back as described below. It falls back too when the block's note is in Recently Deleted or has moved to another notebook: the row stays as it is, so restoring the note brings the place back unless the anchor was saved again meanwhile. |
| `distance_below_viewport_top` | How far the block's top sits below the top of the viewport, in whole pixels. Negative when the block starts above the viewport. |
| `height_above_in_note` | **Rebuildable.** The total height of the blocks before the anchor's block in its note, in `environment_row`. With the saved note heights, it gives the anchor's block top at launch without reading the blocks above it. |
| `environment_row` | The environment `height_above_in_note` was measured in. |

`height_above_in_note` and `environment_row` are set together or not at all. Any write to `blocks` clears them
(see "Triggers"), and a save that carries an anchor writes it after its blocks, so a stale value never survives a
save. They are used at launch only when `environment_row` is the launch environment. Otherwise `notebook-view`
estimates the anchor's place in its note, and the viewport anchor keeps what is on screen still while the rest of
the note is laid out.

`environment_row` has no `ON DELETE` action on purpose: dropping an environment first clears these two columns in
the same transaction, and forgetting to would fail loudly instead of leaving half a pair.

### The settings' tables

`synced_settings`, `device_settings` and `settings_kept_on_device` hold the settings' values (#185, library file
version 16). Their SQL, its triggers and why each column is there are in `docs/design/settings.md`, "Tables"; this
note says how storage reads and writes them.

- **One read.** `StorageRequest::ReadSettings` answers every row of the three tables as `StoredSettings`, a notebook
  named by its id, each table in the order of its holder, the library first, then of its name and platform.
- **A save writes them.** `Save::settings` carries the rows the settled changes since the last save wrote, as
  `SettingWrites`, and the save writes them in its transaction (step 7 of "Writing a save").
- **A notebook the file does not hold** has no value written: its row number is selected from `notebooks`, so a
  value of a notebook removed meanwhile is dropped, never written as the library's.
- **The text size** the person chose on this device is the library's device value `text_size`, a row of
  `device_settings` with a null holder, which replaced `saved_text_size` (version 4 to 15). None means the person
  never changed the size. A notebook that holds a value of its own is laid out at that instead.
- **The row types** (`StoredSettings`, `SettingWrites` and their rows) are in `notebook-model`, since
  `notebook-settings` and `notebook-store` are both at layer 1 and neither depends on the other.

### `ignored_words`

The words the person told Notebook to ignore (#960, library file version 18), one row for each:

```sql
CREATE TABLE ignored_words (
    word TEXT PRIMARY KEY CHECK (word <> '')
) STRICT, WITHOUT ROWID;

CREATE TRIGGER ignored_word_change_queued_on_insert AFTER INSERT ON ignored_words BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (4, zeroblob(16), (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;
```

- **A word is its own key**, compared byte by byte, SQLite's own comparison, so "Teh" and "teh" are two words. Nothing
  else is known of it: not when it was ignored, since no two devices can disagree about a word both ignore, and not in
  which notebook, since it is ignored in all.
- **A table of its own and not a setting.** One setting holding the list would let one device's list replace another's,
  and one setting for each word would need names a setting cannot have.
- **Words are only added.** Nothing takes one back (`docs/not-yet.md`), so there is no trigger for a removal.
- **One read.** `StorageRequest::ReadIgnoredWords` answers every word as `notebook-model`'s `IgnoredWords`, in the order
  of their bytes. The app sends it with the read of the settings and holds the words from then on.
- **A save writes them.** `Save::ignored_words` carries the words ignored since the last save, each inserted unless the
  file holds it, so that a word already there queues nothing.

### `saved_window_places`

```sql
CREATE TABLE saved_window_places (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    width INTEGER NOT NULL CHECK (width > 0),
    height INTEGER NOT NULL CHECK (height > 0),
    x INTEGER,
    y INTEGER,
    maximised INTEGER NOT NULL CHECK (maximised IN (0, 1)),
    CHECK ((x IS NULL) = (y IS NULL))
) STRICT;
```

The window's place (`docs/design/host-contract.md`, "The window's place") is the person's own state on this device,
like the viewport anchor, so it has a table of its own that sync will leave alone. A library file lives on one
device, so the table holds at most one row, which `only_row = 1` enforces; sync will give each device a file
or a row of its own when it comes.

| Column | Why |
|---|---|
| `width`, `height` | The size of the window's inside, in whole pixels, rounded to the nearest. While maximised, the size it returns to. |
| `x`, `y` | Where the top left corner of the window's frame is, in the platform's screen coordinates, which only the host reads. Null together where the platform does not tell a program where its window is, as on Wayland. |
| `maximised` | `1` when the window was maximised. |

### `block_search`

```sql
CREATE VIRTUAL TABLE block_search USING fts5 (
    text,
    content = 'blocks',
    content_rowid = 'block_row',
    tokenize = 'unicode61 remove_diacritics 2'
);

INSERT INTO block_search (block_search, rank) VALUES ('automerge', 0);
INSERT INTO block_search (block_search, rank) VALUES ('usermerge', 8);
```

The search index: SQLite's FTS5, with one entry for each block, named by the block's row number. Every value in it
is **rebuildable** from `blocks` ("Rebuilding"). "Searching" has the query.

- **FTS5 is in the SQLite the app ships.** `notebook-store-sqlite` builds SQLite in through rusqlite's `bundled`
  feature (`docs/architecture.md`, "Libraries"), and the build script of `libsqlite3-sys` 0.40.0 compiles it with
  `-DSQLITE_ENABLE_FTS5`. The version built in is 3.54.1, and the measurements in this note ran on it through
  rusqlite 0.43.0. A test in `notebook-store-sqlite` makes a library and searches it, so a build without FTS5
  fails there.
- **It holds no text of its own** (`content = 'blocks'`): FTS5 reads a block's text from `blocks` when it needs it,
  so the text is stored once. The index is 1.3 MB for the large generated library, whose file was 6.4 MB.
- **One entry for each block, of every note,** deleted or not, in every notebook. Search leaves out what it must
  not show when it reads ("Searching"), so moving a note to Recently Deleted, restoring it or moving it to another
  notebook writes nothing to the index, where the Swift app rewrote an entry for each of the note's blocks.
- **`unicode61 remove_diacritics 2`** splits text into words at whatever is not a letter or a digit, and compares
  them without regard to case or to accents, so `resume` finds `Résumé`. It is the tokenizer the Swift app used.
  It knows nothing of languages written without spaces between words (`docs/not-yet.md`).
- **It is hardly ever merged inside a write.** The two rows after the table are FTS5's settings, which the file keeps:
  they switch off its `automerge` and let the storage thread's merge take eight segments or more ("Merging the search
  index").
- **One column.** The Swift app indexed a note's title beside its text and ranked a match in the title higher. A
  note has no title, and results are not ranked ("Searching").

FTS5 keeps the index in tables of its own, `block_search_data`, `block_search_idx`, `block_search_docsize` and
`block_search_config`. Nothing reads or writes them but FTS5, and sync leaves them alone.

### `saved_choices`

```sql
CREATE TABLE saved_choices (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    note_order INTEGER NOT NULL CHECK (note_order BETWEEN 0 AND 2),
    current_notebook_row INTEGER REFERENCES notebooks (notebook_row) ON DELETE SET NULL,
    dates_read_as_relative INTEGER NOT NULL CHECK (dates_read_as_relative IN (0, 1))
) STRICT;
```

What a person chose in the sidebars on this device. Like the text size it is the person's own state on one device,
not content, so it is in a table that sync will leave alone, with at most one row, and none until the person first
changes one of the three. The app then writes all three, the other two as they stand.

| Column | Why |
|---|---|
| `only_row` | Makes a second row impossible. |
| `note_order` | The chosen note order, by the numbers of "The note order". One for the whole library on this device, as the owner decided. With no row the order is Written. |
| `current_notebook_row` | The notebook the person was last in, which the app reopens in. Null, or no row, opens the first notebook by name. Deleting the notebook makes it null. |
| `dates_read_as_relative` | `1` when the info sidebar's dates read as "3 days ago", `0` when they read as full dates. With no row the app uses its default. |

One table for the three, because they are written together by one part of the app and read together when a notebook
is opened. The text size is not among them: it is a setting, kept in `device_settings`, read with the settings before
a notebook can be opened.

### `saved_sidebars`

```sql
CREATE TABLE saved_sidebars (
    sidebar INTEGER PRIMARY KEY CHECK (sidebar IN (0, 1)),
    width INTEGER NOT NULL CHECK (width > 0),
    open INTEGER NOT NULL CHECK (open IN (0, 1))
) STRICT;
```

Each sidebar's width and whether it is open, on this device: the person's own state, in a table sync will leave
alone. A row for each sidebar, `0` the notes sidebar and `1` the info sidebar, and none for a sidebar the person
has never opened, closed or resized. On a phone's strip only the notes sidebar's `open` is used and changed: whether the
note list was showing, which the next launch opens at (`docs/design/sidebars.md`, "The iPhone: a strip of three"). Its
`width` there is the one saved, or the width of a first launch.

| Column | Why |
|---|---|
| `sidebar` | Which sidebar. The two are the same shape, so they are two rows and not two sets of columns. |
| `width` | Its width, in whole pixels. Which widths a sidebar may have is the app's rule, not storage's: a width out of the range the app now allows is read back, and the app takes the nearest it allows. |
| `open` | `1` when it was open. |

### `saved_last_in_use`

```sql
CREATE TABLE saved_last_in_use (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    last_in_use INTEGER NOT NULL
) STRICT;
```

When the app last had the library in use on this device, in milliseconds since the Unix epoch by the wall clock, so that
a launch knows the time away. It is this device's own, in a table sync leaves alone, with at most one row, and none
until the first save. It is not in `saved_choices`, since the person did not choose it and every save writes it.

### Triggers

The rebuildable values are kept by triggers, so that no write path can forget them:

```sql
CREATE TRIGGER block_added AFTER INSERT ON blocks BEGIN
    UPDATE notes SET block_count = block_count + 1, text_bytes = text_bytes + length(CAST(NEW.text AS BLOB)),
        large_heading_count = large_heading_count + (NEW.kind = 1),
        small_heading_count = small_heading_count + (NEW.kind = 2)
        WHERE note_row = NEW.note_row;
END;

CREATE TRIGGER block_removed AFTER DELETE ON blocks BEGIN
    UPDATE notes SET block_count = block_count - 1, text_bytes = text_bytes - length(CAST(OLD.text AS BLOB)),
        large_heading_count = large_heading_count - (OLD.kind = 1),
        small_heading_count = small_heading_count - (OLD.kind = 2)
        WHERE note_row = OLD.note_row;
END;

CREATE TRIGGER block_changed AFTER UPDATE ON blocks BEGIN
    UPDATE notes SET block_count = block_count - 1, text_bytes = text_bytes - length(CAST(OLD.text AS BLOB)),
        large_heading_count = large_heading_count - (OLD.kind = 1),
        small_heading_count = small_heading_count - (OLD.kind = 2)
        WHERE note_row = OLD.note_row;
    UPDATE notes SET block_count = block_count + 1, text_bytes = text_bytes + length(CAST(NEW.text AS BLOB)),
        large_heading_count = large_heading_count + (NEW.kind = 1),
        small_heading_count = small_heading_count + (NEW.kind = 2)
        WHERE note_row = NEW.note_row;
END;

CREATE TRIGGER note_heights_forgotten_after_block_added AFTER INSERT ON blocks
    WHEN EXISTS (SELECT 1 FROM note_heights WHERE note_row = NEW.note_row) BEGIN
    DELETE FROM note_heights WHERE note_row = NEW.note_row;
END;

CREATE TRIGGER note_heights_forgotten_after_block_removed AFTER DELETE ON blocks
    WHEN EXISTS (SELECT 1 FROM note_heights WHERE note_row = OLD.note_row) BEGIN
    DELETE FROM note_heights WHERE note_row = OLD.note_row;
END;

CREATE TRIGGER note_heights_forgotten_after_block_changed AFTER UPDATE ON blocks
    WHEN EXISTS (SELECT 1 FROM note_heights WHERE note_row = OLD.note_row)
        OR EXISTS (SELECT 1 FROM note_heights WHERE note_row = NEW.note_row) BEGIN
    DELETE FROM note_heights WHERE note_row = OLD.note_row;
    DELETE FROM note_heights WHERE note_row = NEW.note_row;
END;

CREATE TRIGGER viewport_anchor_heights_forgotten_after_block_added AFTER INSERT ON blocks
    WHEN EXISTS (SELECT 1 FROM saved_viewport_anchors WHERE environment_row IS NOT NULL) BEGIN
    UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL
        WHERE environment_row IS NOT NULL;
END;

CREATE TRIGGER viewport_anchor_heights_forgotten_after_block_removed AFTER DELETE ON blocks
    WHEN EXISTS (SELECT 1 FROM saved_viewport_anchors WHERE environment_row IS NOT NULL) BEGIN
    UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL
        WHERE environment_row IS NOT NULL;
END;

CREATE TRIGGER viewport_anchor_heights_forgotten_after_block_changed AFTER UPDATE ON blocks
    WHEN EXISTS (SELECT 1 FROM saved_viewport_anchors WHERE environment_row IS NOT NULL) BEGIN
    UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL
        WHERE environment_row IS NOT NULL;
END;
```

- **The saved heights are forgotten by triggers of their own**, each with a `WHEN` that looks for a saved height
  first (library file version 14, #215). Until then the two statements sat inside the three counts triggers and ran
  for every block written. Each built a temporary table every time it ran, whether or not it found a row: the `IN`
  list of `block_changed` is one, and with `foreign_keys` on a delete from `note_heights` and an update of
  `environment_row` are each done in two passes through another. On Linux the allocator gave each table's memory
  back to the system when the statement ended, and that was about half of what writing a block cost. Now the first
  block written to a note with a saved height forgets it, and every other block only looks.
- **What looking costs** is shown in steps of SQLite's machine by `saved_heights.rs` in `notebook-store-sqlite`:
  changing a block takes 109 steps more for the two triggers when there is a saved height to forget, and 39 when
  there is none.

Phase 2 adds six more, three for the note preview and three for the search index. They are triggers of their
own, beside the three above, so that the upgrade step that brings each is a `CREATE TRIGGER` and the three above
keep their text:

```sql
CREATE TRIGGER note_preview_after_block_added AFTER INSERT ON blocks BEGIN
    UPDATE notes SET preview = (
        SELECT substr(trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197,
                8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)), 1, 60)
        FROM blocks WHERE blocks.note_row = notes.note_row
            AND trim(text, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197,
                8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288)) <> ''
        ORDER BY order_key LIMIT 1)
    WHERE note_row = NEW.note_row;
END;

CREATE TRIGGER block_search_after_block_added AFTER INSERT ON blocks BEGIN
    INSERT INTO block_search (rowid, text) VALUES (NEW.block_row, NEW.text);
END;

CREATE TRIGGER block_search_after_block_removed AFTER DELETE ON blocks BEGIN
    INSERT INTO block_search (block_search, rowid, text) VALUES ('delete', OLD.block_row, OLD.text);
END;

CREATE TRIGGER block_search_after_block_changed AFTER UPDATE OF text ON blocks WHEN OLD.text <> NEW.text BEGIN
    INSERT INTO block_search (block_search, rowid, text) VALUES ('delete', OLD.block_row, OLD.text);
    INSERT INTO block_search (rowid, text) VALUES (NEW.block_row, NEW.text);
END;
```

- **The preview's other two triggers** hold the same `UPDATE`: `note_preview_after_block_removed`, `AFTER DELETE`,
  for `OLD.note_row`; and `note_preview_after_block_changed`, `AFTER UPDATE OF text, order_key, note_row`, only
  `WHEN` one of the three differs from before, for both `OLD.note_row` and `NEW.note_row`, since a block can move
  to another note. Each works the preview out again from the note's first blocks rather than reasoning about the
  block that changed: one seek in `blocks_in_order` and, in a note that does not start with blank blocks, one row.
- **A row of the search index is taken out with the text it was put in with** (`'delete'` with `OLD.text`): FTS5
  holds no text, so it needs the old words to find their entries. The `WHEN` matters because a save writes every
  column of a block it puts, so the trigger would otherwise rewrite the entry of a block whose kind alone changed.
- **Removing a note or a notebook runs them too.** SQLite runs a table's `DELETE` triggers for the rows a foreign
  key's `ON DELETE CASCADE` removes, so the index loses the entries of a removed note's blocks. Measured: after a
  copy of the 8,200-block note was added and removed for good, the index held its 20,152 entries again and FTS5's
  `integrity-check` passed. The `UPDATE`s of `notes` in the triggers then find no row, the note being gone.

What they cost a save, measured as in "The note order": saving 3 blocks with changed text in the 8,200-block note,
300 saves, took 0.12 ms at the median and 0.13 ms for 95 in 100 before, and 0.34 ms and 0.61 ms with the six
triggers; the budget is 95 in 100 within 3 ms (`SAVING` in `xtask/src/speed_budgets.rs`). Nearly all of it is the search index, and
it is a cost for each statement more than for each block: a block added by a statement of its own cost about
0.07 ms more with the search trigger than without, and about 0.02 ms more with the preview trigger, where the
8,200 blocks of a note added by one statement cost about 0.01 ms each for both. So a save that puts
several blocks puts them with one statement ("Merging the search index"). The slowest of the 300 saves took 36 ms
against 16 ms before; what made either slow was not looked into.

`length(CAST(text AS BLOB))` counts bytes; `length(text)` would count characters. A change to any column of a block
clears the note's heights, because kind, indent, text and formats all change how tall a block is, and an order key
change moves the block. Clearing the saved anchor's height on any block write is cruder than needed, but the row is
one per notebook and every save that matters writes a fresh one.

## How a block is stored

**Kind** is a small whole number. The numbers are fixed forever once a library holds them; a new kind takes the
next number.

| Kind | `kind` |
|---|---|
| body | 0 |
| large heading | 1 |
| small heading | 2 |
| bullet | 3 |
| numbered | 4 |
| checkbox | 5 |
| dash | 6 |

A number is one byte in the row where a name would be up to thirteen, and a typing mistake in a name cannot slip
past the `CHECK`. A numbered item's number is not stored: it comes from its place in the list (`GLOSSARY.md`).
Whether a block is a section break is read from its kind and text, never stored.

**Indent** is the whole number itself, 0 to 8.

**Text** is the block's text in UTF-8. Storage holds any text without a NUL character, which SQLite's text functions
would cut short. Which characters a block's text may hold beyond that, such as whether it may contain a line break,
is a rule of `notebook-model`.

**Spans** are stored in one `BLOB`, a run of 9-byte records, one for each span that carries at least one format:

| Bytes | Value |
|---|---|
| 0 to 3 | The text offset where the span starts, in UTF-8 bytes, an unsigned 32-bit number, least significant byte first |
| 4 to 7 | The text offset where the span ends, the same way |
| 8 | The formats, one bit each: bold 1, italic 2, underline 4, strikethrough 8, highlight 16 |

The block with the text `Hello world`, bold on `Hello` and bold and italic on `wor`, has two records:

| Record | start | end | formats |
|---|---|---|---|
| 1 | `00000000` (0) | `05000000` (5) | `01` (bold) |
| 2 | `06000000` (6) | `09000000` (9) | `03` (bold, italic) |

so the column holds `x'000000000500000001' || x'060000000900000003'`, 18 bytes. Text with no formats has
`spans = x''`.

A stored spans value is in one canonical form, so the same block always has the same bytes:

- records are sorted by start, and never overlap;
- every record has start before end, and its formats are not zero;
- both offsets lie on character boundaries of the text, and the end is at most the text's length in bytes;
- two records that touch and carry the same formats are joined into one.

Unformatted stretches are not stored, so a block's spans are the gaps between records plus the records.
`notebook-model` builds and checks this form; `notebook-store` turns the bytes into spans and back, and refuses a
row that breaks it.

Why a packed `BLOB` and not a table of spans or JSON: a block is saved and read as a whole, so its spans belong in
its row, and a separate table would turn every block read into a join and every save into a delete and reinserts.
JSON would need a parser in `notebook-store` and costs several times the bytes. A fixed record size makes the
format easy to check (`length(spans) % 9 = 0`) and to read in a test as a literal. 32 bits allow a block of 4 GB,
far beyond a paragraph.

## Order keys

An order key is a non-empty string of bytes whose last byte is not `0x00`. Keys are compared byte by byte, with a
shorter key first when it is the start of a longer one, which is exactly how SQLite compares `BLOB`s, so
`ORDER BY order_key` gives a note's order without any work in Rust. A key never ends in `0x00` so that there is
always room for a key before it.

`notebook-model` makes every key with one function, `between(low, high)`. Either neighbour may be missing: `low` at
the start of a note, `high` at the end, both in an empty note. It never changes `low` or `high`, and the key it
makes is greater than `low` and less than `high`.

Think of a key as the digits of a fraction in base 256, and of a missing `low` as all zeros and a missing `high` as
having no limit. The function walks both keys one byte at a time, from the first byte, building the new key:

1. Take `l`, the byte of `low` at this place, or 0 when `low` has run out or is missing.
   Take `h`, the byte of `high` at this place, or 256 when `high` is missing or no longer limits the new key.
2. If `l = h`, push `l` and move to the next place. (This copies the bytes the neighbours share.)
3. If `h = l + 1`, there is no byte strictly between them. Push `l`; from the next place on, `high` no longer
   limits the new key, which is already below it. Move to the next place.
4. Otherwise there is room at this place. Push one byte and stop:
   - when `high` does not limit the key and `low` has not run out: `l + 1`, so a key added at the end is barely
     longer than the one before it;
   - when `low` has run out and `high` limits the key: `h - 1`, so a key added at the start is barely shorter;
   - when neither limits the key: `0x80`, the middle;
   - when both limit it: `l + (h - l) / 2`, rounded down, so repeated inserts in one gap halve it evenly.

The byte pushed in step 4 is never 0, so the key never ends in `0x00`. `high` can never run out while step 2 copies
bytes, because a key that is the start of another key is smaller than it, `low` is smaller than `high`, and
`high` never ends in `0x00`.

Examples, in hexadecimal:

| `low` | `high` | New key | Why |
|---|---|---|---|
| none | none | `80` | the first block of a note |
| `80` | none | `81` | Enter at the end of a note |
| `ff` | none | `ff 80` | no room left in the first byte: push `ff`, then the middle |
| none | `80` | `7f` | a block added at the start |
| none | `01` | `00 80` | `h = l + 1`: push 0, then the middle |
| `80` | `84` | `82` | room in the gap: the midpoint |
| `80` | `81` | `80 80` | `h = l + 1`: push 80, then the middle |
| `80 7f` | `81` | `80 80` | push 80, then `l + 1` |
| `12 34` | `12 36` | `12 35` | the shared byte is copied, then the midpoint |

A run of new blocks, such as a paste, takes its keys one after another: the first from `between(low, high)`, each
next one from `between(previous, high)`.

Keys grow slowly: a byte for every 127 or so blocks added at one end, and a byte for every 8 or so blocks inserted
one after another into one gap. Shortening long keys is an ordinary edit that can come later (`docs/not-yet.md`).

## Reading the window's place

One request with no arguments, sent right after the file is opened:

```sql
SELECT width, height, x, y, maximised FROM saved_window_places WHERE only_row = 1;
```

The answer is the place, or none when the table is empty. It is a request of its own, not part of opening or of the
launch read, because the host needs it before it makes the window, and the launch read cannot be sent until the
window exists and the app area's size is known.

## Reading at launch

Launch makes one request to the storage thread, which answers in one read transaction, so everything comes from one
moment of the file. Changing to another notebook sends the same request, naming the notebook and the note order;
at launch it names neither, and the read takes both from `saved_choices`. Ticket #129 built the notebook's part:
`LaunchRequest::notebook` is `Some` when the app switches, after a save of what is unsaved, and the answer's
`notebooks` lists every notebook as "Reading the notebooks" says. The request carries:

- the text layout environment: `text_width`, `text_size` and `layout_fingerprint`;
- `blocks_before` and `blocks_after`: how many blocks to read on each side of the anchor's block. The caller works
  them out as `ceil(viewport height / smallest possible block height) + 1` each way. The smallest block is one line
  of the smallest text size, and margins only add space, so this always fills the viewport whatever the saved
  distance below the viewport top turns out to be.
- `opens_at`: where the person was, or the notebook's end, for a launch that opens at a new note after a time away
  (#962). At the notebook's end the read passes over the saved anchor, which it leaves in the file, and step 4 takes the
  last block.
- the time, for `last_used`.

The transaction is `BEGIN IMMEDIATE`, because it may add an environment. It runs these steps:

1. **The choices, the notebooks and the notebook.** The row of `saved_choices`, if there is one, and every notebook
   ("Reading the notebooks"). None means an empty library, and the answer says so. The notebook to open is the one
   the request names; at launch, the one `current_notebook_row` names; and when that is null or there is no row,
   the first by name. A request that names a notebook the file does not hold is refused, naming it as unknown.
   The note order is the one the request names, or at launch the saved one, or Written.
2. **The environment.** Find the row with the three values, or insert it. Set its `last_used`. If there are now
   more than four, clear the saved anchors that refer to the oldest, then delete it (its heights go with it).
3. **The notes.** One row per note, in order, with its saved height in this environment if it has one:

   ```sql
   SELECT n.id, n.created, n.modified, n.written, n.preview, n.block_count, n.text_bytes,
          n.large_heading_count, n.small_heading_count, h.height
   FROM notes AS n
   LEFT JOIN note_heights AS h ON h.note_row = n.note_row AND h.environment_row = :environment_row
   WHERE n.notebook_row = :notebook_row AND n.deleted IS NULL
   ORDER BY n.written_or_created_day, n.created, n.id;
   ```

   This is the statement for the written order; the created and modified orders differ only in `ORDER BY` ("The
   note order in every read"). It walks the order's index and looks each height up by its key. It reads one row per note and no
   block, and it is everything the note list shows: a row's preview and its dates.
4. **The anchor.** The notebook's row in `saved_viewport_anchors`, with the block's id, its note and its order key.
   `height_above_in_note` is returned only when its `environment_row` is this one. If there is no saved anchor, or
   its block is gone, its block's note is deleted or no longer in this notebook, or the request opens at the notebook's
   end, the anchor is the last block
   of the last note in the note order, with no distance: `notebook-view` then moves
   the viewport to the end of the notebook view, so that block is the last one seen, above its note's bottom
   margin. That is where a first launch opens.
5. **One screen of blocks.** Starting at the anchor's block, read up to `blocks_after` blocks forward and up to
   `blocks_before` blocks backward, crossing from note to note in notebook order. Forward, as a loop in Rust:

   ```sql
   -- the anchor's block and those after it in its note
   SELECT id, order_key, kind, checkbox_checked, indent, text, spans FROM blocks
   WHERE note_row = :note_row AND order_key >= :order_key
   ORDER BY order_key LIMIT :remaining;

   -- when the note runs out before :remaining does: the next note in the note order, here the written order
   SELECT note_row, id FROM notes
   WHERE notebook_row = :notebook_row AND deleted IS NULL
       AND (written_or_created_day, created, id) > (:written_or_created_day, :created, :note_id)
   ORDER BY written_or_created_day, created, id LIMIT 1;

   -- and its blocks from the start
   SELECT id, order_key, kind, checkbox_checked, indent, text, spans FROM blocks
   WHERE note_row = :note_row ORDER BY order_key LIMIT :remaining;
   ```

   Backward is the same with `<`, `>` turned round and `DESC`. Each statement is one seek in an index and then
   reads only the rows it returns, so the cost depends on the size of a screen, not of the notebook.

The answer holds the notebooks, the notebook's id and name, the notes in order, the anchor, and the blocks read,
each tagged with its note's id, in notebook order. The choices are read before it ("Reading the choices"), since
the read at launch takes the note order and the current notebook as values. Scrolling asks
for more blocks with the same step 5 from another block.

## The note order in every read

Every read that goes from note to note takes the note order as a value in its request: the read at launch, the
blocks beside a block, the blocks around a place, and search. `notebook-store` holds, for each of the three orders,
the columns of "The note order", and writes them into the two places a statement names an order: the `ORDER BY` of
the notes, and the comparison that finds the next or previous note. For the written order the walk's statement is
the one of "Reading at launch", step 5; for the created order it is `(created, id) > (:created, :note_id)` with
`ORDER BY created, id`, and for the modified order `(modified, id) > (:modified, :note_id)` with
`ORDER BY modified, id`. The values a
walk compares with are the note's own, read from its row inside the read's transaction, never passed in: the app
may hold a modified time that is not saved yet, and the order storage walks is always the order of what is stored.

**The order is in the request, not read from `saved_choices`,** because the app changes the order by sorting what
it holds, at once, and the row that remembers the choice is written by a save that may come later or be refused.
Only the read at launch, which has nothing yet to sort, takes the saved order.

**The app's order is the stored order.** The app holds every note of the notebook from the read at launch, with its
written, created and modified, and keeps them sorted with `notebook-model`'s function. It changes that order at
three moments, and tells storage nothing but what it would save anyway:

| When | What the app does | What storage is asked |
|---|---|---|
| A save is answered that changed a note's `modified`, under the modified order, or its `written`, under the written order | Moves the note to its new place among the notes it holds, in the notebook view and the note list at once | Nothing: the save was the write, and the new place follows from the values saved |
| The person chooses another note order | Saves what is unsaved, then sorts the notes it holds by the new order, as `notebook-library`'s `put_notes_in_order` does after every save | Nothing to read: the save writes `saved_choices` too |
| A note is added, deleted, restored or moved to another notebook | Puts it in, or takes it out of, the notes it holds | The save that writes it |

A note moves when its save is answered and not when the person types, as the owner decided, so the order on screen
is the order a read would walk. Replies are taken in in the order their requests were sent ("When the app
waits"), so a read answered before the save is taken in before the note moves, and a read sent after it walks the
new order. A read that walked an order the app has since changed is not taken as it came: ticket #131 built this by
moments rather than by naming the order in the reply. When notes move, `notebook-library` stops waiting for the reads
of more blocks at either end, so their replies are not taken in, and a read around a far place answered after the
move keeps only the run beside its place that is one run in the new order. Notes move only while no block, note or
notebook is unsaved, since their place follows from what is stored; a save that is refused leaves them where they
are until one is answered.

Measured on 22 November 2026 on the Linux machine, with `livetree task speed` in each order
(`NOTEBOOK_SPEED_NOTE_ORDER`) on the large generated library: the cold open on a library file took 130.1 ms
(written), 127.5 ms (created) and 125.8 ms (edited) against 150 ms, and scrolling fast through 200 notes had 2.85,
1.78 and 2.61 frames in 100 over 16.7 ms against 12, with no drift and no paper in place of blocks in any.

**What a note moving does to what is stored: nothing.**

- **Saved note heights** belong to a note and a text layout environment, not to a place among notes. A note is as
  tall wherever it stands, so every saved height stays true, and the notebook height, which is the sum of the note
  views and the separators between them, does not change when the order does.
- **The viewport anchor** is a block and its distance below the viewport top. `notebook-view` works the viewport
  offset out again from the anchor against the heights of the notes now above it, so the anchor's block stays
  where it is on screen: under the modified order, the note being typed in keeps its place on screen while it
  moves to the end of the notebook view, and after a change of order the block being read does not move.
  `height_above_in_note` is a height inside the anchor's note, which no reordering touches.
- **The loaded blocks** are one run in notebook order. After a move, the blocks that are no longer beside the
  anchor's note in the new order are let go of (under the modified order, the note of the block under the caret
  while the viewport shows it), and the blocks now beside it are read by the next frame's reads
  ahead, as after any scroll, with the request "the blocks beside a block", which now walks the new order.

## Reading the notebooks

The notebook switcher's menu lists every notebook by name with its count of notes under it (#1098), and the dialog that deletes one says how many notes it holds.
Step 1 of the read at launch runs this, and the app holds the answer and keeps it right as it saves notebooks and
notes:

```sql
SELECT id, name, created,
       (SELECT count(*) FROM notes WHERE notes.notebook_row = notebooks.notebook_row AND deleted IS NULL)
FROM notebooks ORDER BY name COLLATE NOCASE, id;
```

`notebooks_by_name` gives the order with no sort, and the count reads `notes_in_created_order` alone. Measured as
in "The note order": 0.013 ms at the median for the large generated library's one notebook.

## Reading the sidebars

One request with no arguments, sent right after the file is opened, with the read of the settings:

```sql
SELECT sidebar, width, open FROM saved_sidebars;
```

The answer is at most two rows. It is a request of its own, before the read at launch, because an open sidebar
takes its width from the app area, and the width left for text is part of the text layout environment the read at
launch names. The app waits for it where it waits for the settings.

## Reading the choices

One request with no arguments, sent with the read of the sidebars, and waited for where it is:

```sql
SELECT c.dates_read_as_relative, n.id FROM saved_choices AS c
LEFT JOIN notebooks AS n ON n.notebook_row = c.current_notebook_row WHERE c.only_row = 1;
```

No row answers that the person never changed a choice. A save of the choices inserts the row with the note order
at its default, Written, and otherwise updates only the columns it carries, so the ticket that builds one choice
never writes over another. Ticket #128 built how dates read and #129 the current notebook, which the save names by
its id and writes as `(SELECT notebook_row FROM notebooks WHERE id = :current_notebook)`; the note order joins the
request and the save with the ticket that builds it. The app keeps the choices it read and changes one field at a
time (`OpenLibrary::keep_current_notebook`), so a save always carries the others as they stand.

## Reading when the library was last in use

One request with no arguments, sent with the read of the choices and waited for where it is, since the read at launch
says where to open:

```sql
SELECT last_in_use FROM saved_last_in_use WHERE only_row = 1;
```

Every save carries the time it was sent, or once the person left the app the time they left, so that a refused save
tried again does not move it. Leaving always sends a save, for that time alone when nothing else is unsaved. So the time
is that of leaving, or, when the program ended without leaving, of the last save. The app keeps the time it read apart
from those it saves (`OpenLibrary::last_in_use_at_open`).

## Searching

Search finds the first 100 notes of one notebook that hold every word the person typed, and for each the first block that
holds one of them, with where in the block the words are.

**The request** carries the typed text, the notebook's id and the note order. It is a read like any other on the
storage thread, never waited for; a reply to a search whose text the person has since changed is not taken in.
The app sends its unsaved blocks to be saved before a search, without waiting, as it does before a read that
starts at a note, so that the index holds what is on screen.

**The terms.** `notebook-store` splits the typed text at every character that is not a letter or a digit
(`char::is_alphanumeric`), drops a term it already has, keeps the first 8, since each term that many blocks hold costs as much again
("What it costs", below, and `docs/not-yet.md`), and writes each as `"term"*`: the word in
quotation marks, so that nothing a person types is read as FTS5's syntax, and the star so that it matches the
start of a word, as a search that runs on every key must. Typed text with no letter or digit asks nothing and is
answered with no hits.

**The hits**, in one statement, with the terms as a JSON array of strings in `:terms`:

```sql
WITH terms (term) AS (SELECT value FROM json_each(:terms)),
first_block_holding_term (term, note_row, order_key) AS (
    SELECT terms.term, b.note_row, min(b.order_key)
    FROM terms JOIN block_search ON block_search MATCH terms.term
    JOIN blocks AS b ON b.block_row = block_search.rowid
    GROUP BY terms.term, b.note_row),
hits (note_row, order_key) AS (
    SELECT note_row, min(order_key) FROM first_block_holding_term
    GROUP BY note_row HAVING count(*) = (SELECT count(*) FROM terms))
SELECT n.id, b.id, b.block_row, b.text,
    (SELECT count(*) FROM blocks AS above
     WHERE above.note_row = hits.note_row AND above.order_key < hits.order_key)
FROM hits CROSS JOIN notes AS n ON n.note_row = hits.note_row
CROSS JOIN blocks AS b ON b.note_row = hits.note_row AND b.order_key = hits.order_key
WHERE n.notebook_row = :notebook_row AND n.deleted IS NULL
ORDER BY n.written_or_created_day, n.created, n.id
LIMIT 100;
```

- `first_block_holding_term` has a row for each term and each note that holds it, with the order key of the first
  of the note's blocks that does.
- `hits` keeps the notes that have a row for every term, so the words may be in different blocks of a note, as in
  the Swift app; the hit's block is the first in the note that holds any of them.
- The count is how many of the note's blocks come before the hit's block, over `blocks_in_order`, so that opening
  a hit whose block is not loaded can read around it as a read at a place does (#137).
- The last part leaves out other notebooks and deleted notes and gives the hits in the note order; the `ORDER BY`
  is the request's order, as in every read. `CROSS JOIN` makes SQLite start from the hits: left to choose, it
  walked every block of the notebook and looked each up among the hits, which took 5 ms to find nothing.

**Where the words are**, in a second statement in the same transaction, for the blocks the first one found:

```sql
SELECT block_search.rowid, highlight(block_search, 0, char(64976), char(64977))
FROM block_search
WHERE block_search MATCH :any_term AND +block_search.rowid IN (SELECT value FROM json_each(:block_rows));
```

`:any_term` is the terms joined by ` OR `. FTS5's `highlight` gives the block's text with a mark before and after
each matched word, by the same rules that matched it, so `resume` marks `Résumé`; a matcher of our own in Rust
would need FTS5's folding of case and accents to agree with it. The marks are U+FDD0 and U+FDD1, two code points
Unicode sets aside as never standing for a character. `notebook-store` reads the marked text against the block's
own text and gives each match as a range of text offsets (ADR 0004). A block whose own text holds either code
point is given with no ranges rather than with wrong ones. The `+` keeps SQLite walking the matches once and
testing each row number; without it SQLite looked each block up by itself and matched afresh each time, 390 ms
for 237 hits. `highlight` cannot be called in the first statement, which groups rows.

**The answer** is, for each note found, in the note order: the note's id, the hit's block id, the block's text, its
place in the note and the ranges of the matches in it. The note list cuts the words around the first match to fit its row, and opening
a hit selects the first range. The Swift app showed ten words around the match and filled them out from the
blocks beside it; here the words come from the hit's block alone (`docs/not-yet.md`).

**Not ranked, and cut at the first 100.** The Swift app ordered hits by FTS5's `bm25` rank, a match in the title
counting five times, and kept the best 100. Here the hits are the note list with the other notes left out, in the
same note order as everything else, and the first 100 of them (`LIMIT 100` after the `ORDER BY`), so that a word
half the library holds gives a list of the length the Swift app's had:

- a note has no title to weigh;
- one order for the note list was the owner's decision, and a list that reorders itself on each key is harder to
  read than one that only thins;
- ranking is the costly part. On the large generated library, ranking the 10,812 blocks that hold a word starting
  with `a` took 27 ms on top of the 2 ms of finding them (this one measured from Python, on SQLite 3.46.1).

**What it costs**, measured as in "The note order" on the large generated library. Its text is made from 63
words, so every word but the last below is in a quarter to a half of its 20,152 blocks, which is the worst case
for search and not what a person's notes are like; `dentist` was added to 5 blocks for the measurement:

| Typed | Notes found | The hits, median | Where the words are, median |
|---|---|---|---|
| `dentist` | 5 | 0.30 ms | 0.11 ms |
| `zzzz` | 0 | 0.25 ms | none to ask for |
| `the` | 231 | 9.7 ms | not measured |
| `a` | 237 | 13 to 22 ms over three runs | 4.9 ms |
| `dent morning` | 5 | 9.1 ms | not measured |
| `e t a` | 235 | 44 ms | 11 ms |

A word few blocks hold costs a fraction of a millisecond. A term that half the library matches costs 10 to 20 ms,
nearly all of it gathering the matches by note, and each further such term as much again. The cost follows the
number of blocks in the library that match, not the size of the notebook searched. An index from a block's row to
its note, tried for that gathering, saved a quarter at most and was left out.

The storage thread answers one request at a time, so a save or a read sent during a search waits for it. A search
is sent when the person types in the search field, when no key is being typed into the notebook view, and the one
save that can meet it is the one 800 ms after the last edit. Ticket #136 set the budget `SEARCHING` in
`xtask/src/speed_budgets.rs`: 95 in 100 letters typed reach the frame that shows their answer within 50 ms, measured at 25 to 35 ms
on the large generated library, and within 37 ms since the clock is held steady (#933) (`docs/not-yet.md` has the row on a long search holding the storage thread).

## Reading a note

A place far from the loaded blocks, such as the start or the end of the notebook, or the whole of the note the caret
is in for Select All, is reached by a read that starts at a note rather than at a block. The request names the note by its id and
says which of its blocks to read: up to a count of its first blocks, up to a count of its last ones, or all of them.
It stays inside the note; reading on into the notes beside it is step 5's, from the block the read ended at.

It is one read transaction of one statement, after finding the note's row (`SELECT note_row FROM notes WHERE id =
:note_id`; none refuses the request, naming the note as unknown):

```sql
SELECT id, order_key, kind, checkbox_checked, indent, text, spans FROM blocks
WHERE note_row = :note_row ORDER BY order_key LIMIT :count;
```

The last blocks use `DESC` and are turned round in Rust, and the whole note has no `LIMIT`. Each is one seek in
`blocks_in_order`, so the first or last blocks of the 8,200-block note cost what a screen costs, and the whole of
it costs its own rows and no others. The answer is the
blocks in notebook order, each tagged with the note's id, as step 5's are.

## Reading around a place

Any other place far from the loaded blocks, such as where a dragged scroll bar puts the viewport, is reached by a
read around a place in a note. The app knows that place only from the estimated note heights, so it names it by the
note's id and a block's order in the note: how many of the note's blocks come before the block. An order past the
note's last block means its last block, since an estimate can overshoot. The request also carries `blocks_before`
and `blocks_after`, as the launch read does.

It is one read transaction. It finds the note (`SELECT notebook_row, note_row, created FROM notes WHERE id =
:note_id`; none refuses the request, naming the note as unknown), then the block's order key:

```sql
SELECT order_key FROM blocks WHERE note_row = :note_row ORDER BY order_key LIMIT 1 OFFSET :order;
-- when that finds none, the note's last block
SELECT order_key FROM blocks WHERE note_row = :note_row ORDER BY order_key DESC LIMIT 1;
```

and from there walks as step 5 does: up to `blocks_before` blocks backward and up to `blocks_after` forward from the
block, crossing from note to note. The `OFFSET` steps through `blocks_in_order` alone, which holds the order key, so
it reads no block row; in the middle of the 8,200-block note that is about 4,000 index entries, a fraction of a
millisecond. The answer is the blocks in notebook order, each tagged with its note's id, and which of them is the block
at the place, so that the caller knows whether either walk stopped at an end of the notebook.

## Counting the list numbers above a read

A numbered item's number counts the numbered items at its indent back to the nearest block that is shallower, or
that is at its indent and is not a list item, or to the start of its note (`GLOSSARY.md`, "List"; `notebook-model`'s `ListNumbering`).
When the loaded blocks start inside a list, the items it counts are partly above them, so a read whose first block
becomes the first loaded block also gives the list numbering in force there: for each indent, how many numbered
items count at it just before the read's first block, and that block's note. Those reads are the launch read, a read
around a place, a read of a note's last blocks and a read backward from a block. A read forward joins the loaded
blocks at their end and leaves their first block as it was, so it gives none, and a read of a note's first blocks or
of the whole note starts at the note's start, where every count is 0.

The app numbers the loaded blocks from that numbering instead of from nothing, so an item shows its number in the
first frame that draws it and keeps it as the blocks above load. Neither the blocks above nor their layouts are
needed, and the library file does not change: the count is worked out from each row's `kind` and `indent`, inside
the read's own transaction, so it agrees with the blocks read.

It walks back through the note from the read's first block, a page of rows at a time: 16 rows, then each page
four times the one before, up to 4,096:

```sql
SELECT order_key, kind, checkbox_checked, indent FROM blocks
WHERE note_row = (SELECT note_row FROM notes WHERE id = :note_id) AND order_key < :order_key
ORDER BY order_key DESC LIMIT :page;
```

Every indent starts open. Going back, a block at indent `i` closes every indent deeper than `i`; at `i` itself, a
numbered item adds one to the count while `i` is open, a bullet, dash or checkbox list item leaves it, and any other
block closes it. The walk stops as soon as every indent is closed, or at the note's start, and the next page starts at
the last order key of the one before. A body block or a heading at indent 0 closes them all, so in most notes the walk
reads a handful of rows; it reads back to the list's start only through a list, and only as far as the start of the
outermost list the read's first block is in.

Each page is one seek in `blocks_in_order` and reads the rows it returns. The first page is small because most walks
stop within it, and a page costs the rows it returns whether or not the walk needs them all; pages of 256 rows from
the start made the count cost 0.33 ms a read, where 16 rows cost under 0.1 ms. A list of a few thousand items costs
a few thousand rows of three small values.

Measured on 20 November 2026 on the Linux machine, in the middle of the 8,200-block note of the large generated
library (block 4,100, whose walk back reads 33 rows to a body block at indent 0), 200 reads of 46 blocks each, with
other builds running: a read around the place took 0.65 ms at the median with the count and 0.47 ms without it; a
read backward 0.37 ms with it and 0.30 ms without. At blocks 2,000 and 6,000 the count added 0.06 to 0.08 ms. The
budget for reading one screen of blocks, 95 in 100 within 4 ms (`READING` in `xtask/src/speed_budgets.rs`, 1.3 ms since the clock is held steady, #933),
holds.

The app keeps the numbering in force before its first loaded block. A read that takes the place of the loaded
blocks, or a read backward, brings a new one. When blocks are let go of at the start, the app runs the numbering on
over the blocks it lets go of, so it needs nothing from storage. An edit touches only loaded blocks, so it never
changes the numbering above them.

## Knowing the notebook height

The notebook height is every note view and note separator (`GLOSSARY.md`). Step 3 of the launch read gives
`notebook-view` one row per note, and from those it works out the whole height without reading a block:

- a note with a saved height in this environment uses it exactly;
- a note without one is estimated from its `block_count`, `text_bytes` and heading counts. The estimate needs the line height and
  how many bytes fit on a line, which `notebook-view` must not know (it holds no text), so `notebook-drawing` makes
  it (`estimated_note_height`) and `notebook-view` takes it as a number. It is not storage's arithmetic;
- the margins and note separators are `notebook-view`'s arithmetic too.

The anchor's block top is the heights of the note views above it, plus its note's top margin, plus
`height_above_in_note`. When every note above has a saved height and `height_above_in_note` is present, the
viewport offset at launch is exact. When something is estimated, what is on screen is still exact, because it is
laid out before it is drawn, and the viewport anchor keeps it still as estimates are replaced.

When a note is laid out in full, its height becomes exact and the next save carries it.

## Writing

A save is one request with one write transaction (`BEGIN IMMEDIATE`). It carries what `notebook-library` has not yet
saved, as values named by id:

- notebooks to put (id, name, created) and notebooks to remove (id);
- notes to put (id, notebook id, created, modified, written, deleted) and notes to remove (id);
- blocks to put (id, note id, order key, kind, whether a checkbox list item is checked, indent, text, spans) and blocks to remove (id);
- exact note heights for the current environment (note id, height), with that environment's three values and the
  time of the save;
- the notebook's viewport anchor, if it moved (block id, distance below the viewport top, and the height above it
  in its note when that is exact);
- the rows of the settings changed since the last save, the text size among them;
- the words ignored since the last save;
- the window's place, if it changed since the last save;
- the choices (the note order, the current notebook's id, whether dates read as relative), if one changed;
- a sidebar's width and whether it is open, for each sidebar that changed;
- when the library was last in use: when the save was sent, or when the person left, once they have.

The steps run in this order, each for its reason:

1. **Put notebooks, then notes**, with `INSERT ... ON CONFLICT (id) DO UPDATE`, so the blocks that follow have a note
   to refer to. A put writes every value the save gives for the note, so the same statement sets and clears the
   written day, moves a note to Recently Deleted and back, and moves it to another notebook. A save that renames
   two notebooks so that one takes the name the other had fails at `notebooks_by_name`, since the first put meets
   the name before the second frees it; the notebook switcher renames one notebook at a time.
2. **Remove blocks**, and free the place of every block this save puts at another note or order key, by removing
   its row too (`DELETE FROM blocks WHERE id = :id AND (order_key <> :order_key OR note_row <> ...)`). Before any
   block is put, so that a block put by this save can take the place of a block this save removes or moves without
   breaking `blocks_in_order`. A save holds the latest version of each block it puts, made by however many edits,
   in the order the blocks were first changed, so a block moved into a place may come before the block moved out of
   it, and two blocks may even swap places: only freeing every moving block's place first lets the puts go in any
   order. Removing a moved block's row clears the viewport anchor's `block_row` when it pointed there, and step 6
   writes the anchor again, since a save that puts blocks carries the anchor whenever the view has one.
3. **Put blocks**, again as an upsert on `id`, turning the note id into `note_row` in the statement:

   ```sql
   INSERT INTO blocks (id, note_row, order_key, kind, checkbox_checked, indent, text, spans)
   VALUES (:id, (SELECT note_row FROM notes WHERE id = :note_id), :order_key, :kind, :checkbox_checked, :indent, :text, :spans)
   ON CONFLICT (id) DO UPDATE SET
       note_row = excluded.note_row, order_key = excluded.order_key, kind = excluded.kind,
       checkbox_checked = excluded.checkbox_checked, indent = excluded.indent, text = excluded.text, spans = excluded.spans;
   ```

   A save of several blocks gathers them in `temp.gathered_blocks` and puts them with one statement, as a run of
   remote block puts is ("Writing a remote change"), so that the search index gets one new segment and not one for
   each block.

   An edit never gives a block an order key that another block of its note holds once the edit is made (see "Order
   keys"), and step 2 freed every place that changes hands, so no put conflicts with a row.
4. **Remove notes.** After the blocks, so that a block moved out of a removed note in the same save survives.
   Notebooks are removed last of all (step 12).
5. **Save note heights**, with `INSERT OR REPLACE`. After the blocks, because the triggers in steps 2 and 3 cleared
   the old ones. The environment is found, or added when the file
   lacks it, as step 2 of the launch read does, and its `last_used` is set to the time of the save: the window may
   have been resized since launch, and heights laid out in the new width are as true as any. Adding it may drop the
   environment used longest ago, with its heights.
6. **Save the viewport anchor**, with `INSERT OR REPLACE`. Last, for the same reason.
7. **Write the settings' rows**, a synced value with `ON CONFLICT (ifnull(notebook_row, 0), setting, platform) DO
   UPDATE`, a device value with `ON CONFLICT (ifnull(notebook_row, 0), setting) DO UPDATE` or a `DELETE`, and a
   setting kept on this device with an insert or a `DELETE`. Before the notebooks are removed in step 12, which takes
   a removed notebook's values with it.
   The words ignored are written after them, with `INSERT ... ON CONFLICT DO NOTHING`; they touch no other table.
8. **Save the window's place**, with `INSERT OR REPLACE` into row 1. It touches no other table, so its place
   in the order does not matter.
9. **Save the choices**, with `INSERT OR REPLACE` into row 1, turning the current notebook's id into its row number
   in the statement. After the notebooks are put and removed, so that it can name a notebook this save made and
   cannot name one it removed.
10. **Save the sidebars**, with `INSERT OR REPLACE`, one row for each sidebar the save carries.
11. **Save when the library was last in use**, with `INSERT OR REPLACE` into row 1.
12. **Remove notebooks** (#130). Last, so that a note moved out of one in the same save survives, and so that the
    save that removes a notebook may still carry its viewport anchor and its notes' heights, as the app's does: it
    saves what the open notebook holds before it opens another. Removing a notebook removes the notes still in it,
    deleted ones too, with their blocks, their saved heights and its saved viewport anchor, and makes
    `current_notebook_row` null if it named it. The app offers it only while there is more than one notebook;
    storage does not check that.

A put of a notebook the file holds writes its name and keeps the time it was made, so a rename needs no read of it.

A save is safe to send twice. Every put names its row by id and writes whole values, and every removal names an
id, so a save replayed after a lost reply leaves the rows it left the first time.

## Moving, copying and duplicating a note

None of the three is an undo step, and none needs a request of its own: each is an ordinary save.

- **Moving a note to another notebook** puts the note with the other notebook's id. Its blocks refer to the note,
  not the notebook, so no block is written, the search index is not touched, and `modified` stays, since the text
  did not change. (The Swift app set it to the time of the move.) A saved viewport anchor in the notebook it left
  that names one of its blocks is no longer used there ("Reading at launch", step 4).
- **Copying a note to another notebook** makes a new note there: a new id for the note and for each block, and
  each block's order key, kind, checked state, indent, text and spans as they are. The copy keeps the note's
  `created` and its `written`, so it stands in the written and the created order where the note stands, and its
  `modified` is the time of the copy. It starts with no saved height.
- **Duplicating a note** is copying it into its own notebook. The duplicate has the note's `created` and a later
  id, and ids are compared last, so in the written and the created order it stands right after the note; the
  Swift app gave it a created time made up to fall just after the note's. Under the modified order it stands last.

The app makes a copy from the note's blocks. It sends what is unsaved to be saved, reads the whole note ("Reading
a note"), gives the note and each block a new id with `notebook-model`, and saves them. Storage has no statement
that copies a note, because ids are made by `notebook-model` from a time and random bytes that are passed in, and
because a second way to write blocks would be a second place to keep the counts, the preview, the search index
and sync's queue right.

Measured as in "The note order", for the 8,200-block note, the longest in the large generated library: reading it
whole took 13 to 20 ms, saving its copy a block at a time 0.78 to 0.92 s (0.14 s in a file without the preview
and search triggers), and deleting the copy for good 0.19 s. That is 0.1 ms a block, so a note of 100 blocks is copied
in about 10 ms. The storage thread does nothing else meanwhile (`docs/not-yet.md`). Deleting the whole notebook,
240 notes and 20,152 blocks, took 0.37 s; the app can remove the notes over several saves and the notebook in the
last, with no change to a table.

A save that fails rolls back whole and is answered as failed with SQLite's message, even when the `ROLLBACK` after it
fails too, as it does when SQLite has already rolled the transaction back by itself (`docs/not-yet.md`). `notebook-library` keeps the
blocks unsaved and decides when to try again. The store never retries by itself.

## Talking to the database

`notebook-store` holds every statement above and turns rows into values and back. It talks to the database through
a small interface of its own (`docs/architecture.md`):

- run a batch of statements with no results, for creating the tables and for `BEGIN IMMEDIATE`, `COMMIT` and
  `ROLLBACK`, so that the statements that begin and end a transaction come from `notebook-store` too;
- run one statement with values bound by name, and get its rows back;
- read and set a pragma;
- copy the file, and give the size of its write-ahead log.

A value is one of SQLite's four that these tables use: null, a 64-bit integer, text, or bytes. `notebook-store-sqlite`
implements the interface on rusqlite and runs the storage thread. The thread takes requests from a channel and
answers each on another channel, in the order they came, with the number the caller gave the request, so nothing
waits on the storage thread except by choice (ADR 0008).

The requests are: open a library file, open one only to read it, read the window's place, read the settings, read the
ignored words, read the sidebars, read the choices, read when the library was last in use, the launch read, read blocks forward or backward from a block, read a note, read around a
place in a note, read the deleted notes of a notebook, search, save, apply a remote change, and close. Part work
is not a request: it comes on the same channel from the crate of a file part ("File parts and part work").

The caller's end, `Storage`, sends without waiting and gives the next reply either without waiting (`try_reply`,
`None` when none has come) or by waiting for it (`wait_for_reply`). It can be given a function to call each time a
reply is ready (`wake_on_reply`), which the storage thread calls after it sends each reply, and once at once in case
one came before the function did; `notebook-app` passes one that calls the host's `ThreadWaker`. A test gives the
app a `Storage` over a link of its own (`Storage::over`), which decides when each reply is ready, so that a script
sees replies at the same points on every run.

### Checkpoints

The file is in write-ahead log mode, with `synchronous = NORMAL`: a commit appends to the log and is not synced, and
a checkpoint moves the log into the file and syncs it. SQLite checkpoints by itself, by default, inside the commit
that takes the log past 1,000 pages, so whatever request made that commit waited for it: 11 to 29 ms on the Linux
machine, the spikes of 20 to 65 ms that one remote change in about 50 took (#215).

So storage switches SQLite's own checkpoint off (`wal_autocheckpoint = 0`) when the file opens, and the storage
thread checkpoints between requests, with `PRAGMA wal_checkpoint(TRUNCATE)`, which also empties the log file:

- **With nothing to do.** When nothing has arrived for 50 ms since its last request or part work (`IDLE_AFTER`) and
  the log is over 4 MiB (`IDLE_WRITE_AHEAD_LOG_LIMIT`, SQLite's 1,000 pages of 4 KiB), it checkpoints. A request that arrives
  meanwhile waits for it. The 50 ms is there because requests come in pairs: the sync engine's `ApplyRemoteChange`
  follows its `ReadForMerge` within a few milliseconds, and when the thread counted itself idle the moment its queue
  was empty, a checkpoint begun between the two held the write up for 15 to 17 ms about once in 37 changes, as
  measured.
- **While work keeps arriving**, as during a long pull, the thread is never idle, so it checkpoints between two
  arrivals all the same once the log is over 16 MiB (`BUSY_WRITE_AHEAD_LOG_LIMIT`). That bounds the log, at the cost of one wait
  of a checkpoint about every 16 MiB written: a few hundred slices.
- **Closing** checkpoints too: SQLite does it when the last connection closes.

Only one connection writes, so a `TRUNCATE` checkpoint never waits for a reader. `checkpoints.rs` in
`notebook-store-sqlite` shows the log emptied once the thread is idle, and, with the thread held by part work while
40 saves of about 1 MiB queue behind it, the log growing past the idle limit and never far past 16 MiB.

### Merging the search index

Every statement that writes blocks adds a **segment** to the search index, a small sorted index of its own, and a search
reads every segment, so they have to be merged into larger ones now and then. FTS5 does that by itself inside the write
that adds the fourth segment of a size, so about half of all saves waited for it (#919; `docs/speed-measurements.md`,
"What made a save slower").

So the file switches that off (`automerge` 0), and the storage thread merges after it has answered a save
that writes or removes blocks, or a remote change:

- **4 pages at a time**, with `INSERT INTO block_search (block_search, rank) VALUES ('merge', 4)`, until SQLite's
  `total_changes()` shows that a merge changed nothing more than its own row, as FTS5's documentation tells it. A
  request that arrives meanwhile waits for one such step, 0.5 to 0.8 ms at the median and 0.8 to 2.8 for 95 in 100, and
  for the checkpoint below when the step took the log past its limit. FTS5 counts the pages it writes and not those it
  reads, so a step now and then takes longer, up to 12 ms as measured. Steps of 16 pages took longer for 95 in 100
  (`docs/speed-measurements.md`, "What made a save slower").
- **The log stays within its limit.** After each step the thread checkpoints when the log is over 16 MiB
  (`BUSY_WRITE_AHEAD_LOG_LIMIT`), since merging eight large segments can write tens of megabytes.
- **A merge that fails** is dropped without a word (`docs/not-yet.md`) and tried again after the next request or part
  work.
- **At once**, and not after the 50 ms a checkpoint waits, since a long pull never leaves the thread idle that long.
- **From eight segments of a size** (`usermerge` 8), where FTS5 would take four, so that a segment is written again
  less often.
- **When requests are always waiting**, nothing is merged until 16 segments of a size are there. FTS5 then merges them
  inside the write, which is its `crisismerge` at its own value (`docs/not-yet.md`).

A program that ends before the merging is done leaves segments that the next write's merging takes in.
`search_index_merging.rs` in `notebook-store-sqlite`'s tests shows a save's log no larger for the saves before it, one
segment for a save of several blocks, the merging with nothing waiting, and the log within its limit while large
segments are merged.

`notebook-store-sqlite` keeps up to 256 prepared statements (`PREPARED_STATEMENTS_KEPT`), more than storage has now,
where rusqlite keeps 16. With 16, the merge's two statements pushed out the one that puts blocks, and preparing that
again with its triggers added about 1.4 ms to every remote change.

## Reading the settings

The launch read lays out in a text layout environment, and the text size is part of it, so the app needs the saved
size before it can ask for the launch read. It asks for the settings right after opening the file, without waiting:
`ReadSettings`, every row of the three tables of settings, tens of rows. The library's device value `text_size` is the
size the launch read is asked at, or the app's default when there is none. A notebook that holds a value of its own is
laid out at that once the launch read is in. `ReadIgnoredWords` goes right after it, so the ignored words are held before
any block is loaded and no ignored word is ever underlined for a moment.

### When the app waits

Nothing waits on the storage thread except by choice (ADR 0008, ADR 0012). The storage thread wakes the app through
the host whenever it sends a reply (`docs/design/host-contract.md`, "Wakes from another thread"), so the app takes a
reply in when it comes, and waits only where it cannot act until it has the answer:

- **`notebook-app` sends without waiting** when it is made (opening the file and reading the window's place, the
  settings, the ignored words, the sidebars and the choices).
- **At launch.** It waits for the window's place when the host asks where to open the window, which is before the
  host makes it, and for the settings when the host starts it and reports the app area's size; it then sends the
  launch read without waiting. Opening and these reads have been running since the app was made, beside
  the host's start. The first frame, and a scroll or a new size of the app area that comes before the launch read is
  taken in, wait for the launch read, since there is no notebook view to draw or scroll until it is in.
- **For a save**, where it sends it: on the wake 800 ms after the last edit and at `Background`. A save of a few
  blocks is a fraction of a millisecond of work (the budget is 5 ms), neither place draws a frame, and waiting there
  means the app always knows whether the save was written before it decides anything else. The one save it does not
  wait for is the one sent before a read that starts at a note or around a place, so the read finds the unsaved
  blocks as they are, and before a read of more whose edge block is unsaved, such as one split off since the last
  save, so that storage reads from a block it holds; its answer is taken in with the read's. Without it, a remote
  change that brought a note before a new note at the start of the loaded blocks led to a read from that note's
  block, which storage answered as not in the library, and the open library stopped (#161).

  No save holds an untouched note (`docs/design/sidebars.md`, "Blank notes"), so storage is never asked about one. A
  read of more from its block is sent as a read around the start of the nearest saved note after it, or around the end
  of the nearest before it when it reads backward, with a save first only when that note is unsaved. With no saved note
  that way, that end is the notebook's and nothing is read. A read around a place in an untouched note is sent as one
  around the end of the nearest saved note before it, or else the start of the nearest after it. With no saved note in
  the notebook, and for a read of the note itself, its blocks take the place of the loaded ones from memory at once.
  The untouched notes' blocks are then put among those each read gives.

  A read past blocks whose removal is unsaved goes on from the last of them while storage holds it. Once a save that
  removes it is sent, the read goes from the edge block again, so it waits for no answer: storage makes the save first,
  or refuses it and gives the removed blocks again, which are left out as before (#694). Letting go of blocks at that
  end, or reading others in place of the loaded ones, forgets where storage had got to, so blocks that Undo put back
  meanwhile are read again.
- **At close.** At `CloseRequested` it saves and waits, and sends `Close` once the save is answered.
- **Where a key or an edit needs a block before it can act**: a key that moves the caret past the last loaded block
  at either end reads one screen of blocks there and waits for it, and reads on while every block that came is removed
  and not saved; the keys for the start and the end of the notebook and Select All read the note they go to and wait
  for it, and so does Undo or Redo of a step whose note is not loaded, and the new note action reading the newest
  note. Going to a note reads its first screen and waits for it, when the loaded blocks do not hold its start or end
  before that screen does (#1084). A wait takes in every reply that comes before the one waited for, in the order they were sent, and lays out
  every block they brought, since the key acts on them.
- **For a remote change**, where the interface thread takes one in from the sync engine: it waits for
  `ApplyRemoteChange`, and first for the save of any unsaved edit the change meets, so that no save is sent between
  writing the change and taking it into the open library ("Writing a remote change"; `docs/design/sync.md`,
  "Applying a slice"). Where the change removes every loaded block, it then reads the first screen of the note shown,
  or of the first note when that one is gone, and waits for it, since there is no block left to draw or to hold the
  caret. No scroll brings this on, so no frame of one waits.

Everything else is taken in without waiting: a reply is taken in when it has come, at the next `WokenByThread`, frame,
scroll or other event, whichever is first. A wait of the list above takes in the replies before it too.

### Reading ahead of a scroll

A frame never waits for storage while the notebook scrolls. Blocks are read before they are needed, and where they
are not in yet the frame draws what is laid out, with the note's paper, its separators and its margins where the
note heights put them, and the viewport offset moves by the whole scroll all the same. Each frame, in `draw_frame`:

1. **The viewport moves**, by the momentum, the selection being dragged past an edge or the host's scroller, as
   before.
2. **Replies that have come are taken in.** Their blocks join the loaded blocks at once, laid out or not.
3. **Far blocks are let go of**: laid out blocks more than three viewport heights from the viewport
   (`SCREENS_KEPT_AROUND_VIEWPORT`), as before, and at an end where some are let go of, every block beyond them that
   is not laid out yet. A far block is kept while the block nearer the viewport than it lies less than two viewport
   heights past the viewport's edge, the most that step 4 reads ahead: letting go of it would have step 4 read it
   again in the same frame, and the two would take turns for ever. That happens where the margins between two notes'
   blocks, 200 + 1 + 200 pixels, are taller than a viewport or two, as in an iPhone held sideways with the keyboard
   up (`short-viewport-keeps-the-block-across-the-margins`).
   While a composition is open, the first and last blocks of the input text stay loaded, and so do those between them.
   The input text stays as it is until the composition ends, so without them the platform's next change to the
   composition would find no text and be lost (#694).
4. **Reads are sent ahead.** The app keeps the scroll speed: the scrolled distance between this frame and the oldest
   frame of the last 100 ms, over the host time between them, and 0 when no host time passed between them, as at
   rest or in a script that does not move the clock. In the direction the viewport moves, it wants laid out blocks
   reaching `1 + floor(speed × 100 ms / viewport height)` viewport heights past the viewport's edge, at most two;
   behind it, and both ways at rest, one viewport height, as before. While the laid out blocks reach less than that
   past an edge, the loaded blocks do not reach the notebook's end there, every block loaded there is laid out, and
   no read is awaited at that end, it reads at that end as many blocks as fill that many screens
   (`blocks_per_screen` each, the screen of the launch read). A read sent is not waited for; storage answers it in
   about a millisecond, and wakes the app.
5. **A viewport far from the loaded blocks**, more than three viewport heights from the laid out blocks, as after a
   drag of the scroll bar, reads around the place the note heights estimate at the viewport top, one screen of blocks
   before it and two from it on, in place of the loaded blocks, as "Reading around a place" says, and does not wait
   for it either. No other read is sent while it is awaited, and only one is awaited at a time. From the moment it
   is sent until a frame covers the viewport with blocks, a frame that would draw paper in place of blocks is the
   last frame drawn, drawn again as it was, so the screen keeps the text it showed rather than a picture of paper
   (ADR 0013); the scroll view and its knob go on following the person. Its blocks are laid out over the frames
   after it, each asked for at once (step 6). The first frame the app draws, and one drawn for another size or
   scale of the app area, are drawn as usual, since there is no frame for them to keep.
6. **A bounded amount is laid out.** At most `BLOCKS_LAID_OUT_IN_A_FRAME` loaded blocks that are not laid out yet are
   laid out in one frame, nearest the viewport first: each in turn is the next block above or below the laid out
   blocks, on the side where they reach less far past the viewport's edge, and the first after a read around a place
   is the block at the place. The frame that places a read around a place lays out more when that amount does not
   reach from the viewport's top to its bottom, as many as do, so that a far place is shown whole in one frame. The
   block at the place can start above the viewport's top, or below it when the place is in a top margin, so the
   blocks are counted from where the estimate puts that block's top, not from the viewport's top.
   What is left is laid out in the frames after, each asked for at once.
7. **Steps 2 to 6 repeat** while a step 2 took in a reply, so that storage that has answered by then, as the test
   host's always has unless a script holds replies back, gives the frame everything the old waiting gave it.

What is on screen stays where it is as blocks come in, by the rule of `docs/architecture.md`, "Geometry": blocks
come in at the edges of those laid out, and the viewport anchor keeps its block still while it is on screen; while
the viewport shows only paper there is nothing on screen to move, and the blocks that come in are put where the note
heights placed that paper. The speed run counts the pixels of each frame where paper was drawn in place of blocks
not in yet (`SCROLLING_PAPER_FRAMES` in `xtask/src/speed_budgets.rs`).

A `WokenByThread` takes in the replies that have come, without laying anything out, and asks for a frame when it took
one in. A scroll or a new size of the app area moves the viewport without waiting, except before the launch read is
in. Taking a reply in never moves the selection: the edges a reply's blocks join are checked against the loaded
blocks as before (a read of more whose edge an edit has changed since is not taken in), and unsaved blocks are put
over the stored ones.

## The version number

The file says what it is in two numbers that SQLite keeps in the file's header:

- `PRAGMA application_id = 1315074675` (`0x4E625273`, the bytes `NbRs`) marks the file as a Notebook library,
  so the app never mistakes another SQLite file for one, and tools such as `file` can tell what it is.
- `PRAGMA user_version` holds the library file version, a whole number raised by hand whenever the tables change.
  The first was `1`; `2` added the heading counts to `notes`; `3` gave `blocks.checkbox_checked` its name from the glossary; `4` added `saved_text_size`; `5` added `saved_window_places`; `6` added `saved_sidebars`; `7` made `notes` again with Phase 2's four columns and added the note preview's triggers; `8` added `saved_choices`; `9` added the note order's indexes; `10` made notebook names unique without regard to case; `11` added the index of deleted notes; `12` added the search index; `13` added the change queue and `file_parts` ("The change queue", "File parts and part work"); `14` moved the statements that forget saved heights out of the counts triggers into triggers of their own that look first ("Triggers"); `15` let `blocks` hold a dash ("How a block is stored"). `16` added the settings' tables, moved the saved text size into `device_settings` and dropped `saved_text_size`, and let the change queue hold content kind 3 ("The settings' tables"). `17` switched off the search index's `automerge` ("Merging the search index"). `18` added `ignored_words` and let the change queue hold content kind 4 ("`ignored_words`"). `19` added `saved_last_in_use`. In code it is one constant in `notebook-store`, `LIBRARY_FILE_VERSION`.

The tables, indexes and triggers above are one SQL text in `notebook-store`, run as one batch.

**Opening a file** reads both numbers before changing anything, because setting `journal_mode` would already write to
a file that may not be ours:

| `application_id` | `user_version` | Tables in the file | What happens |
|---|---|---|---|
| 0 | 0 | none | A new library: in one transaction, run the SQL text and set both numbers. Then set the pragmas. |
| `0x4E625273` | `LIBRARY_FILE_VERSION` | any | Set the pragmas and open it. |
| `0x4E625273` | an older number | any | Keep a copy, upgrade it in place (below), then set the pragmas and open it. |
| `0x4E625273` | a newer number | any | Refuse: the file is a library of a newer version, and the error names both numbers. |
| anything else | anything | any | Refuse: the file is not a Notebook library. |

A file that SQLite cannot read as a database is refused with SQLite's own message.

### Upgrading a file

The owner's library holds real notes, so a change to the tables upgrades a file instead of refusing it.

- **One step per version.** `notebook-store` holds a list of upgrade steps, each the version it upgrades from and one
  SQL text, in `src/upgrades/from_version_<n>.sql`, that turns a file of that version into one of the next. Raising
  `LIBRARY_FILE_VERSION` adds a step; no step is ever edited. A file runs every step from its own version on. When
  two branches built at the same time both raise it to one number, the branch that merges second takes the next
  number; the checks `library-versions` and `shared-numbers` (rules 20 and 21 of `docs/architecture.md`) hold this.
- **A copy first.** Before the first step, the file is copied beside itself, named with the version it had:
  `library.sqlite` of version 4 is kept as `library-version-4.sqlite`. The log is moved into the file first
  (`PRAGMA wal_checkpoint(TRUNCATE)`), so the copy holds every save and is the file byte for byte. A copy left by an
  earlier try is written over, since a failed try leaves the file as it was.
- **One transaction.** Every step, and setting `user_version` after each, runs in one immediate transaction. A step
  that fails rolls all of them back, so the file stays a file of its old version, the library is refused with
  SQLite's message, and the next launch tries again.
- **Too old.** The first step upgrades from version 4. A file of an older version is refused, and the error names its
  version and 4: no real notes were ever kept in one (`docs/not-yet.md`).
- **A step must build what a new file has.** A test opens a saved file of every version from 4 on, kept in
  `notebook-store-sqlite/tests/library-files/version-<n>.sqlite`, reads its notes back, and checks that its
  `sqlite_schema` is the same text as a new file's. So a step writes each `CREATE` exactly as `schema.sql` does,
  since SQLite keeps the text it was given; a column added with `ALTER TABLE` gives another text than a table made
  with it, and such a change makes the new table and copies the rows into it instead.
- **Saving the file of the version before.** A change that raises the version saves a file of the version it starts
  from: a library made by the current code, with two notes of three blocks written through a save as
  `notebook_save(2, 3)` writes them, closed so its log is empty, then `VACUUM`ed. The version 4 file was made that
  way from a file of version 5 with `saved_window_places` dropped, and its tables hash to version 4's line in the
  test that guards the number.
  `version-15-with-a-saved-text-size.sqlite` is the version 15 file with a row in `saved_text_size` of 19. Scripts
  open copies of these files, too (`docs/design/scripts.md`, `library file <name>`).

### Phase 2's upgrade steps

Each ticket of Phase 2 that changes a table adds its step by the rules above. What this note's changes ask of a
step:

- **`notes` is made again**, since its new columns would otherwise be added with `ALTER TABLE`, which leaves
  another text in `sqlite_schema` than `schema.sql` gives a new file:

  ```sql
  CREATE TABLE notes_before AS SELECT * FROM notes;
  DROP TABLE notes;
  CREATE TABLE notes ( ... ) STRICT;  -- the text of schema.sql
  INSERT INTO notes (note_row, id, notebook_row, created, modified, block_count, text_bytes,
          large_heading_count, small_heading_count)
      SELECT note_row, id, notebook_row, created, modified, block_count, text_bytes,
          large_heading_count, small_heading_count FROM notes_before;
  DROP TABLE notes_before;
  ```

  then the indexes, the statement that fills `preview`, and the preview's triggers. Tried on the large generated
  library: the 240 notes and 20,152 blocks were all there after it, `PRAGMA foreign_key_check` found nothing, the
  stored text of `notes` equalled the text given, and the block triggers, which name `notes`, still ran.
- **Foreign keys are off while steps run**: the upgrade turns them off before its transaction, since the bundled
  SQLite starts every connection with them on and a transaction cannot change them, and the steps rely on it: with
  them on, `DROP TABLE notes` would remove every block, by `ON DELETE CASCADE`. The rows keep their `note_row`, so
  the blocks, saved heights and anchors that refer to a note still do. The test of a saved file's upgrade runs
  `PRAGMA foreign_key_check` on the result.
- **A ticket that adds one of the four columns of `notes` adds the table as this note has it,** all four, so that
  `notes` is made again once and the columns' order does not depend on which ticket lands first. The indexes,
  triggers and reads of a column come with the ticket that uses it.
- **A step fills what it adds**: `preview` by the statement "Rebuilding" gives, and the search index by FTS5's
  `'rebuild'`, so a file is whole when its step ends.
- **Everything else is a `CREATE`** written as `schema.sql` writes it: the indexes, the triggers, `block_search`,
  `saved_choices` and `saved_sidebars`. `notes_in_order` is dropped, since `notes_in_created_order` holds the same
  columns and leaves deleted notes out.
- **The copy kept before an upgrade stays** after the upgrade succeeds. It is the only way back if a step that
  succeeded turns out to have been wrong, which only the person reading their notes can find out. Nothing removes
  the copies yet (`docs/not-yet.md`).

**What the steps cost.** Every change of this note run as one batch on the large generated library took 138 ms
with the columns added by `ALTER TABLE`, 79 ms of it building the search index; making `notes` again in their
place took 30 ms (that one measured from Python, on SQLite 3.46.1). The copy doubles the library's size on disk,
6.4 MB here.

For Recently Deleted, the step is `from_version_10.sql`: ticket #133 built the read of a notebook's deleted notes
with the index it reads, `deleted_notes`, as library file version 11, after #130's version 10. The column it indexes
came with #127's version 7, and only the index is new:

```sql
CREATE INDEX deleted_notes ON notes (notebook_row, deleted, id) WHERE deleted IS NOT NULL;
```

Its saved file of version 10 is #130's file of version 9 upgraded, with its notebooks `Journal` and `journal 2`.

For notebook names, the step makes the names unique before it makes the index, by sync's rule. It is
`from_version_9.sql`: ticket #130 built the index with the dialogs that rename a notebook, as library file version
10, after #131's version 9, and its saved file of version 9 holds a second notebook named `journal`, made after
`Journal`, which the step names `journal 2`. The rule
(`docs/design/sync.md`, "Notebook names"): of two notebooks with one name, the one created later, or with the
larger id when they were created together, takes the name followed by a space and a number.

```sql
UPDATE notebooks SET name = name || ' ' || numbered.place
    FROM (SELECT notebook_row, row_number() OVER (
              PARTITION BY name COLLATE NOCASE ORDER BY created, id) AS place
          FROM notebooks) AS numbered
    WHERE numbered.notebook_row = notebooks.notebook_row AND numbered.place > 1;
CREATE UNIQUE INDEX notebooks_by_name ON notebooks (name COLLATE NOCASE);
```

The numbers are read from the names as they were before the statement changed any, so three notebooks of one
name become that name, the name with 2 and the name with 3. A library with `Journal`, `journal` and `Journal 2`
would still fail at the index, and be refused with its file unchanged. No build has let a person make a second
notebook, and the Swift app's names, which the import brought, were already unique by this comparison, so no file
is known to hold two notebooks of one name.

The search index is `from_version_11.sql`: ticket #136 built it with search, as library file version 12, after
#133's 11. The step is
`block_search` and its three triggers, written as `schema.sql` writes them, then FTS5's `'rebuild'`, which fills
the index from every block the file holds. Its saved file of version 11 is searched once upgraded, and finds what
its blocks hold, as is every older saved file.

The kind dash is `from_version_14.sql` (#696), as library file version 15. The kinds a block may hold are in a `CHECK`
of `blocks`, which SQLite cannot change in place, so the step makes `blocks` again as Phase 2's step makes `notes`: it
copies the rows out, drops the table, makes it with the new `CHECK`, copies the rows back with their `block_row`, and
only then makes the index and all 18 triggers on `blocks` again, so that the copying counts, queues, indexes and forgets
nothing. The search index and the saved anchors name a block by its `block_row`, so both still hold. Its saved file of
version 14 holds a block of every kind but body, with indents, a checked checkbox, a span, saved heights and an anchor,
and its test compares every row.

The search index's settings are `from_version_16.sql` (#919), as library file version 17: the two rows that follow the
table in `schema.sql`. FTS5 keeps them in `block_search_config` and not in `sqlite_schema`, so the two versions have one
hash, and the test that opens every saved file compares the settings as well.

The ignored words are `from_version_17.sql` (#960), as library file version 18. The kinds the change queue may hold are in
a `CHECK` of `unsynced_changes`, so the step makes that table again, as version 16's did, with every row as it was, and
then makes `ignored_words` and its trigger. It queues nothing. Its saved file of version 17 is the file of version 16
upgraded by that version's step alone, then `VACUUM`ed.

When the library was last in use is `from_version_18.sql` (#962), as library file version 19: it creates
`saved_last_in_use` with no row, so a library upgraded opens where the person was. Its saved file of version 18 is #960's
file of version 17 upgraded by that version's step alone, then `VACUUM`ed.

**The test that guards the number.** A test in `notebook-store-sqlite`, the crate that can open a real file, creates a
new library and reads back what SQLite holds:

```sql
SELECT type, name, tbl_name, sql FROM sqlite_schema ORDER BY type, name;
```

It joins the rows into one text and takes its 64-bit FNV-1a hash, written in hexadecimal. The test holds a literal
list of every version with its hash, such as `[(1, "…")]`, and fails unless the last entry is
`LIBRARY_FILE_VERSION` with today's hash. A change to any table, index or trigger changes the hash, and the failure
prints the new text and hash and says to raise the version and add a line. The list only grows, so a hash changed
under an old version shows in review as an edited line. Reading `sqlite_schema` instead of hashing the SQL text in
the source means the test sees what SQLite really built, and a change to whitespace or comments in the source does
not count as a change to the tables.

## The change queue

Phase 3 (#151) adds the **change queue**: which notebooks, notes and blocks changed on this device and have not been
settled. It is storage's and names no sync engine (ADR 0019; `docs/design/sync.md`, "The change queue, which is
storage's", says why). It came as library file version 13, by `upgrades/from_version_12.sql`, after Phase 2's search
index, version 12. Its saved file of version 12 is Phase 2's file of version 11 upgraded by that step alone, and opens
with nothing queued.

```sql
CREATE TABLE unsynced_changes (
    content_kind INTEGER NOT NULL CHECK (content_kind BETWEEN 0 AND 4),
    id BLOB NOT NULL CHECK (length(id) = 16),
    change_number INTEGER NOT NULL,
    PRIMARY KEY (content_kind, id)
) STRICT, WITHOUT ROWID;

CREATE UNIQUE INDEX unsynced_changes_in_order ON unsynced_changes (change_number);

CREATE TABLE unsynced_change_numbers (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    next_change_number INTEGER NOT NULL DEFAULT 1
) STRICT;
INSERT INTO unsynced_change_numbers (only_row) VALUES (1);
```

| Column | Why |
|---|---|
| `content_kind` | 0 a notebook, 1 a note, 2 a block, 3 the library's settings (version 16), 4 its ignored words (version 18), fixed forever |
| `id` | The notebook's, note's or block's id, or 16 zero bytes for the library's settings and for its ignored words, since the library has one of each |
| `change_number` | The number of its latest change; the counter in `unsynced_change_numbers` never goes back, so a number is never given twice |
| `unsynced_changes_in_order` | The queue is read oldest first, a page after a number, and a page would otherwise sort the whole queue: after joining it holds every notebook, note and block. Its numbers are unique, so the index is too, and a second row with one number would be a fault |

The queue holds no value. A row says only that something changed, and whoever reads it reads the row it names as it
is then.

**Nine triggers fill it**, an `AFTER INSERT`, an `AFTER UPDATE` and an `AFTER DELETE` on each of `notebooks`, `notes`
and `blocks`, named `<notebook|note|block>_change_queued_on_<insert|update|delete>`. Each puts the row of what it
changed with the next number, or gives a row already there the next number, and raises the counter:

```sql
CREATE TRIGGER block_change_queued_on_update AFTER UPDATE OF note_row, order_key, kind, checkbox_checked, indent,
        text, spans ON blocks
    WHEN OLD.note_row IS NOT NEW.note_row OR OLD.order_key IS NOT NEW.order_key OR OLD.kind IS NOT NEW.kind
        OR OLD.checkbox_checked IS NOT NEW.checkbox_checked OR OLD.indent IS NOT NEW.indent
        OR OLD.text IS NOT NEW.text OR OLD.spans IS NOT NEW.spans BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (2, NEW.id, (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;
```

- **The update triggers name the content columns and compare them**, `OF ... WHEN OLD.x IS NOT NEW.x OR ...`: for a
  notebook `name` and `created`; for a note `notebook_row`, `created`, `modified`, `written` and `deleted`; for a
  block every column but its row number and id. A save's put names every column, so without the `WHEN` a save of
  one block would queue every block and note it put unchanged. `IS NOT` because `written` and `deleted` may be null.
  The counts, the preview and the heights that other triggers write on a note are not named, so they queue nothing.
- **Every write path queues**, a save's puts and removals, a block that a save moves by removing its row and putting
  it again, and the rows that `ON DELETE CASCADE` removes with a note or a notebook, whose `DELETE` triggers SQLite
  runs too ("Triggers").
- **What a device keeps for itself queues nothing**: saved heights, layout environments, viewport anchors, the device
  values of the settings and which settings are kept on this device, the window's place, the sidebars and the
  choices.
- **A synced value of a setting queues its holder**, by `synced_setting_change_queued_on_insert` and `..._on_update`
  (version 16, `docs/design/settings.md`, "Tables"): a library value queues the library's settings, content kind 3,
  and a notebook's value queues its notebook. Reading the queue gives both, a
  notebook with its synced values.
- **An ignored word queues the ignored words**, all of them as one, content kind 4, by
  `ignored_word_change_queued_on_insert` (version 18, "`ignored_words`").
- **The search index queues nothing.** `block_search` is derived from `blocks` and is never synced. Its triggers
  write only to its own tables and the queue's only to theirs, so neither fires the other, and a block whose text
  changes queues the block once. Rebuilding it, or the counts, leaves the queue as it was (`rebuilding.rs`).
- **The upgrade queues nothing that was there before it.** Joining queues every notebook, note and block
  (`docs/design/sync.md`, "Joining"), and what a file held before version 13 has never been synced.
- **A step that makes `notebooks`, `notes` or `blocks` again** drops their triggers with them, and must make these
  again, as Phase 2's step for `notes` makes the preview's.

**The queue rule.** Whoever reads a row reads its change number with it, and **settles** the row when it has dealt
with what it read, which removes it only if its number is still the one read:

```sql
DELETE FROM unsynced_changes WHERE content_kind = :kind AND id = :id AND change_number = :change_number;
```

So a change made after the read keeps its row, with its new number.

What the queue costs a write, measured by `livetree task speed-saving` and `speed-slice-writing` on the large
generated library: see "What sync will need".

## File parts and part work

`notebook-store` lets another crate own tables in the library file, and reach them on the storage thread, without
knowing what that crate does. The sync engine is the first such crate (ADR 0019).

**A file part** is a `FilePart { name, steps }`: a name, which its tables start with, and one SQL text for each of its
versions, so its version is the number of its steps. The table that keeps each part's version came with version 13:

```sql
CREATE TABLE file_parts (
    name TEXT PRIMARY KEY,
    version INTEGER NOT NULL
) STRICT;
```

- **The program names the parts** when it starts the storage thread, with
  `notebook_store_sqlite::start_storage_thread_with_file_parts(parts)` (`storage_link_with_file_parts` in
  `notebook-store`). `start_storage_thread()` names none.
- **At `Open`**, after the file's own upgrade steps, storage reads each named part's version from `file_parts`, 0 when
  the file has no row for it. A part of a newer version than the program's refuses the file with
  `StoreError::NewerFilePart`, naming the part and both versions, before any step of any part runs. Then each part's
  missing steps run in the order the parts were named, each step in one write transaction with its new version
  written to `file_parts`, so a step that fails leaves the part at the version before it and refuses the file.
- **A part the program does not name is left alone**, its tables and its row kept.
- **At `OpenToRead`**, which opens the file through a read-only connection for a tool that reports on it, such as
  `read-sync-library`, nothing runs: a file that is not a library of `LIBRARY_FILE_VERSION` is refused
  (`StoreError::NotALibrary`, `NewerVersion` or `OlderVersionToRead`), as is one whose named part is not at the
  program's version (`NewerFilePart` or `OlderFilePartToRead`). Part work on it runs in a read transaction, and a
  request or part work that writes fails, so the file is left as it was, even while a program holds it.
- **No copy is kept for a part's step.** A file whose own version is raised is copied first ("Upgrading a file"); a
  part's tables hold nothing that is not rebuildable from its server, as the sync engine's do.
- **A part's crate has the test storage has** for its own tables: a list of each version's hash of its tables'
  `sqlite_schema` rows, which fails when they change and the version does not (`notebook-sync`'s
  `sync_file_part.rs`).

**Part work** is a value that a part's crate sends the storage thread, which runs it in one write transaction,
between its other requests, in the order it arrived. In Rust:

```rust
pub trait PartWork: Send {
    fn run(&mut self, transaction: &mut PartTransaction<'_>) -> Result<(), StoreError>;
    fn finish(self: Box<Self>, outcome: Result<(), StoreError>);
}
```

- **It travels as a `Box<dyn PartWork>` through a `PartWorkSender`**, not as a `StorageRequest` and not through
  `Storage` or `StorageLink`. The sender is another end of the one channel the storage thread reads, which carries
  an internal `Arrival`, either a request with its number or part work, so the two kinds keep the order they were
  sent in. `StorageServer::part_work_sender` gives one before the thread starts, and
  `start_storage_thread_with_file_parts` returns it beside `Storage`. That keeps the interface thread the one caller
  of requests through `Storage`, and keeps test links (`Storage::over`) free of part work. `StorageRequest` is not
  compared or copied: `ApplyRemoteChange` carries the engine's receipt, which is code (below). The sync thread holds the sender; the thread ends at `Close`, or when
  `Storage` and every sender are dropped.
- **It answers by itself.** Storage calls `run` inside the transaction, then commits, or rolls back when `run`
  failed, and then calls `finish` once with the outcome, so an answer sent from `finish` never tells of a write that
  did not happen. Part work sent while no file is open is finished with `StoreError::NotOpen` without running. No
  reply goes through `Storage`, and the interface thread is not woken.
- **`PartTransaction` gives** the `Database` interface (`database()`) for the part's own statements on its own
  tables, and storage's own reads and the queue's two writes:

| `PartTransaction` method | What it gives |
|---|---|
| `read_content(ContentId)` | A `StoredContent`: the notebook with its synced values, the note or the block as stored (`SyncedNotebook`, `NoteToPut` or `NoteBlock`), the library's settings (`SyncedSettings`) or its ignored words (`IgnoredWords`), or none, and its change number when queued |
| `read_note_blocks(NoteId)` | Every block of a note, in order |
| `read_block_at_order_key(NoteId, &OrderKey)` | The block of a note holding an order key, if one does |
| `read_order_key_after(NoteId, &OrderKey)` | The order key of the block of a note right after an order key, if one comes after it |
| `read_notebook_holds_notes(NotebookId)` | Whether a notebook holds any note; a note in Recently Deleted counts, since removing the notebook would take it too |
| `read_notebooks()` | Every notebook with its synced values, as a `SyncedNotebook`, by id |
| `read_notebook_notes(NotebookId)` | Every note of a notebook, in Recently Deleted or not, by id |
| `read_change_queue(after, count)` | Up to `count` `QueuedChange`s whose number is after `after`, oldest first, each with what it names as stored now, or none when it was removed |
| `settle_change(ContentId, ChangeNumber)` | Settles a row by the queue rule, and says whether it was removed |
| `queue_everything()` | Every notebook, then every note, then every block queued with a new number, each kind in row order, then the library's settings when it holds a synced value, then its ignored words when it holds one |

- **It gives no way to write a notebook, note or block.** Content from another device is written by storage's own
  request (`docs/design/sync.md`, "Applying a slice").
- **Nothing but review keeps a part's statements to its own tables** (`docs/not-yet.md`). Rule 4 lets the sync
  engine keep its statements in one module, `crates/notebook-sync/src/sync_tables.rs`.

### Writing a remote change

`StorageRequest::ApplyRemoteChange(Box<RemoteChange>)` writes what another device changed (#153; `docs/design/sync.md`,
"Applying a slice"). The interface thread sends it and waits for its answer, as for a save. A `RemoteChange` names
nothing of the engine's:

| Part | What it is |
|---|---|
| `items: Vec<RemoteItem>` | Each `RemoteItem` is a notebook, note or block, or the library's settings or ignored words (`ContentId`); its whole value as a `Content`, or `None` when it is removed; `read_change_number`, its number in the change queue when the engine read it, or `None` when it was not queued; and `stays_queued` |
| `receipt: Box<dyn RemoteChangeReceipt>` | The engine's work, `run(&mut PartTransaction, written: &[ContentId])`, which storage runs after the items, told which were written |

In one write transaction storage takes the items in order. Each whose change number is still the one read is written
inside a savepoint: a note by the save's own put, a notebook by a put that, unlike the save's, also writes the time it
was made, the merged one the change brings, a block by the save's upsert without freeing its place, the synced values of
the library or of a notebook by the save's upsert, removing none, a removal by deleting its row, except that one of the
library's settings or ignored words, which are never deleted, is passed over; and the ignored words by inserting each
the file does not hold, removing none. A write that breaks a rule of the tables, as a block whose
place another block of its note holds, a block whose note is gone or a note whose notebook is, rolls back to the
savepoint, and the item is refused with those whose number moved. So is the removal of a notebook that still holds a
note, in Recently Deleted or not, once the items before it are written: the engine names every note it knows of before
the notebook, so one still there was saved since it read, and would go with the notebook unseen. Any other failure of
the database, such as a full disk, is answered with its message and rolls the whole change back, as is a broken rule
whose rollback to the savepoint fails. A written item's queue row, which its own trigger raised, is removed unless it
stays queued. Then the receipt runs; when it fails, everything rolls back and the request fails.

**A run of block puts is written by one statement** (#215). Consecutive items that put a block are gathered: each
whose change number moved is refused at once, and the rest go, in their order, into `temp.gathered_blocks`, a table of
the connection's own made when the file opens, and from there into `blocks` by one `INSERT ... SELECT ... ON
CONFLICT (id) DO UPDATE`, inside one savepoint. The search index writes what it holds at the end of every statement
with triggers, so one statement for the run instead of one for each block is most of the gain. When that statement
breaks a rule of the tables, storage rolls back to the savepoint and writes the run again one item at a time as
above, so the one block that breaks it is refused alone. SQLite checks a unique index row by row inside one
statement too, so the one statement succeeds exactly where every item one at a time would have. Notebooks, notes and
removals stay one at a time.

The answer, `StorageAnswer::RemoteChangeWritten`, gives the items written and the ids refused, and, when anything
was written, every notebook as the launch read lists them and each note a written item names or holds or held a
block of, as a `StoredNote` (its notebook, its summary with no saved height, and its deleted state) or `None` when it
is gone, so the open library follows the change without another read.

Storage's tests, on real files, show an item not queued written and left unqueued, one that stays queued keeping its
row, one whose number moved refused while the rest are written, a held place and a missing note refused, a receipt
that fails leaving nothing written, and the notes of the answer (`notebook-store-sqlite`'s `remote_change.rs`). They
count the statements sent to write `blocks`, whether or not they write a row: one for a slice of four block puts, one
for the same slice with one block whose number moved, and five for one with a block at a held place, first or later in
the run (the one statement, then each item).
`notebook-sync`'s `applying_a_slice.rs` shows the engine's receipt landing in the same transaction.

## Rebuilding

Every rebuildable value can be thrown away and made again from blocks, with no loss:

```sql
INSERT INTO block_search (block_search) VALUES ('rebuild');
UPDATE notes SET
    preview = (SELECT substr(trim(text, :whitespace), 1, 60) FROM blocks
        WHERE blocks.note_row = notes.note_row AND trim(text, :whitespace) <> '' ORDER BY order_key LIMIT 1),
    block_count = (SELECT count(*) FROM blocks WHERE blocks.note_row = notes.note_row),
    text_bytes = (SELECT coalesce(sum(length(CAST(text AS BLOB))), 0) FROM blocks WHERE blocks.note_row = notes.note_row),
    large_heading_count = (SELECT count(*) FROM blocks WHERE blocks.note_row = notes.note_row AND kind = 1),
    small_heading_count = (SELECT count(*) FROM blocks WHERE blocks.note_row = notes.note_row AND kind = 2);
DELETE FROM note_heights;
UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL;
DELETE FROM layout_environments;
```

Saved heights then come back as notes are laid out. Storage tests write blocks through saves, run these statements,
and check that `block_count`, `text_bytes` and the heading counts (`notebook-store-sqlite`'s `rebuilding.rs`) and the
previews (its `note_preview.rs`) are what the triggers had kept, and that a search finds what it found before, with
every statement run whole in one run (`rebuilding.rs`). `:whitespace` stands for the list of characters in "The note
preview". Rebuilding the search index of the large generated library took 79 ms.

## What sync will need

Sync is Phase 3 (`docs/design/sync.md`, spec #147). Nothing is built for it in Phase 2. This section goes through
what `docs/research/old-app-sync-transcription.md`, section 11, says the model, ids, tables and engine must get
right, and says for each point whether the tables carry it once Phase 2 lands, and if not, why it can wait:
whether adding it later would mean making these tables again.

| Point of section 11 | After Phase 2 | If not carried, why it can wait |
|---|---|---|
| 1. Ids made on the device, stable, never a row number | Carried: every notebook, note and block has a 16-byte id of version 7, and row numbers never leave `notebook-store`. A copy of a note has new ids; a moved, deleted or restored note keeps its own | |
| 2. The block is the unit, with its whole content and its times | Carried, but for the times: one row a block, written whole. A block has no created or modified | `docs/design/sync.md` sends none ("A block carries no times"): a note's `modified` says when it changed. Were they wanted, each is a column, added by a step that makes `blocks` again |
| 3. Order is a key per block, unique in its note, with a repair for duplicates | Carried: `order_key` and `blocks_in_order`. A block that moves changes `note_row` or `order_key` | The repair is sync's merge ("Order keys"), an ordinary patch; no table changes |
| 4. Notes and notebooks hold fields that merge; title, dates found in text, blank and search are worked out | Carried: `notes.created`, `modified`, `written`, `deleted`, `notebook_row`; `notebooks.name`, `created`. The preview, blankness (`preview IS NULL`) and `block_search` are rebuildable | `hidden`, for the notes of a capture's other versions, is transcription's: a column added with it |
| 5. Marks on text are runs at offsets inside the block's content | Carried for the five formats: `spans`, at UTF-8 byte offsets (ADR 0004), in the block's row | Uncertain words, a capture's source and dates are transcription's; they need a wider `spans` record or a second column, which a step can add, since a block is read and written whole |
| 6. One writer, which queues what it changed in the same transaction | The one writer is carried: the storage thread's one connection, every write a transaction. The queue is not | Phase 3 adds the change queue, `unsynced_changes`, and its triggers on `notebooks`, `notes` and `blocks`, as storage's own tables in a step of storage's (`docs/design/sync.md`, "The change queue, which is storage's"); triggers see every write whenever they are added. Telling a person's edit from a repair is not in sync's design |
| 7. Room for the last agreed copy of each record, and a payload rebuilt from rows the same way every time | Not carried | `sync_records` is the sync engine's table, named by id, in the engine's file part beside these (ADR 0019). A payload is rebuilt from columns that are all here: a note's five fields, a block's row |
| 8. Writes from outside the editor under an open library, with undo that survives them | Not storage's | `docs/design/sync.md`, "Applying a slice" and "Undo". An undo step names blocks by id, and undo is not stored (`docs/not-yet.md`) |
| 9. Large writes in slices, so typing never waits long | The tables allow it; nothing slices yet | A save holds what it is given, so a long delete or a long copy can be sent as several saves with no change to a table. Measured: 0.1 ms a block written, 0.02 ms a block deleted ("Moving, copying and duplicating a note") |
| 10. A save that can be sent twice | Carried: puts by id of whole values, removals by id ("Writing") | |
| 11. Blank notes can be told, and the first notebook is not doubled | Carried: `preview IS NULL` is a blank note, read from the note's row alone | The starter notebook is sync's rule ("Joining", step 4), read from names and previews |
| 12. Deleting is soft first; deleting for good is a separate step an edit elsewhere can undo | Carried: `deleted`, and removing the row. Neither changes `modified` | Bringing back a note deleted for good is sync's ("Deleting"); it puts rows back under their ids, which a save does |
| 13. Records written once, for captures | Not carried | Transcription's tables, beside these |
| 14. Photos behind an interface of their own | Not carried | Transcription's, and not in the library file |
| 15. Settings and secrets as named records | Not carried, on purpose | The owner decided that what a device keeps stays on the device: `saved_choices`, `saved_sidebars`, `saved_window_places`, `saved_viewport_anchors` and, since version 16, `device_settings` are tables sync leaves alone. The settings that sync have `synced_settings` ("The settings' tables") |
| 16. Worked out values can be rebuilt; what syncs can be made again from records | Carried: "Rebuilding" covers every such value, the preview and the search index among them | |
| 17. The provider's types stay out of the engine | Not storage's | Nothing here names a server; a record's name is made from the id |

So nothing sync needs would mean making Phase 2's tables again. What Phase 3 adds to storage is the change queue,
two tables and triggers on three of these, in a step of its own; a table that keeps the number of each file part;
and the request that writes a change from another device. The sync engine's three tables are its own, in a file
part, and no statement of `notebook-store` names them (ADR 0019; `docs/design/sync.md`, "The tables sync adds").

**What `docs/design/sync.md` assumes of these tables** ("What this note assumes of Phase 2's tables") holds, point
by point:

- a note's deleted state is `notes.deleted`, null or the time in milliseconds, and setting or clearing it changes
  no block and not `modified`;
- the written day is `notes.written`, null or a day counted from 1 January 1970, within 32 bits, and setting it
  changes no block and not `modified`;
- deleting for good removes the note's row and its blocks;
- notebook names are unique without regard to case by one comparison, SQLite's `NOCASE`, which folds the letters A
  to Z only; `notebook-merge` must compare with `notebook-model`'s function for it, not with a comparison that
  folds other letters, or it would number a notebook the index allows, or miss one it refuses;
- moving a note changes `notes.notebook_row` and nothing else; a copy and a duplicate have new ids;
- the chosen note order, the current notebook and whether dates read as relative are in `saved_choices`, and the
  sidebars in `saved_sidebars`.

**What the team building sync should know beyond that:**

- **The columns are named as the change queue's trigger names them**: `AFTER UPDATE OF notebook_row, created,
  modified, written, deleted ON notes` fires for none of `preview`, `block_count`, `text_bytes` and the heading
  counts, which block triggers write.
- **A save's put names every column** (`ON CONFLICT (id) DO UPDATE SET ...`), so an `AFTER UPDATE OF` trigger
  fires for a note or a block that a save put without changing. The queue then holds a record equal to its base,
  which a push drops ("Pushing", step 2); a `WHEN` that compares `OLD` with `NEW`, as
  `block_search_after_block_changed` has, keeps it out, and the queue's update triggers carry one
  (`docs/design/sync.md`, "The change queue, which is storage's").
- **Removing a note or a notebook runs the `DELETE` triggers of the rows it cascades to**, so a trigger on
  `blocks` queues each block of a note deleted for good.
- **A block written costs more than it did.** With the search and preview triggers a block written by a statement
  of its own costs about 0.1 ms, so `ApplyRemoteChange` writing a slice of 32 blocks is about 3 ms against the 1 ms
  budget the sync note sets for it, before the change queue's trigger is added. Either the slice is smaller, or its
  blocks go in one statement, where 8,200 cost about 0.01 ms each ("Triggers"). Measured by #151 with the change queue's triggers in place (`livetree task speed-slice-writing`): 32 changed blocks of the 8,200-block note written in one save took 95 in 100 within 9.95, 9.56 and 4.94 ms over three runs, the median 9.40, 9.15 and 3.17 ms, against the budget of 1 ms, which does not hold. Outside the quiet lease, the same file with the queue's triggers dropped wrote in about the same time, with the preview's dropped about 2 ms less, and with none of the library file's triggers about 1.5 ms. In a loop of 32 plain `UPDATE`s of a block's text in one transaction, the queue's triggers cost about 0.2 ms of 1.05 ms (6 µs a block), the preview's about 0.3 ms, and the statements themselves about 0.6 ms. So what keeps a slice over 1 ms is a statement or two for each block and the preview, not the queue (`docs/not-yet.md`).
- **`ApplyRemoteChange` itself, measured.** `livetree task speed-slice-writing` now times one `ApplyRemoteChange` of
  changed blocks of the 8,200-block note, with the sync engine's receipt (a base and a version for each block, and
  the cursor), from sending the request to taking in its reply, 100 changes for each slice size. The budget is 95 in
  100 within 4 ms, a quarter of a frame. Six runs on the Linux machine, each cell the median / 95 in 100 within, in ms:

  | Blocks | Run 1 | Run 2 | Run 3 | Run 4 | Run 5 | Run 6 |
  |---|---|---|---|---|---|---|
  | 4 | 1.11 / 2.01 | 1.07 / 1.80 | 3.64 / 5.37 | 3.36 / 4.20 | 3.75 / 4.72 | 3.66 / 4.45 |
  | 8 | 1.84 / 7.25 | 1.89 / 7.32 | 6.38 / 11.07 | 5.88 / 8.91 | 6.06 / 9.72 | 6.37 / 8.67 |
  | 16 | 3.41 / 9.09 | 3.24 / 8.86 | 11.25 / 12.42 | 9.73 / 13.22 | 6.23 / 17.02 | 10.94 / 14.51 |
  | 32 | 6.48 / 12.03 | 6.33 / 11.74 | 14.15 / 20.90 | 14.39 / 22.65 | 15.25 / 25.54 | 14.38 / 20.97 |

  The time grows in step with the blocks: about 0.2 ms a block when the machine runs fast (runs 1 and 2) and about
  0.45 to 0.65 ms when it runs slow (runs 3 to 6, with a load average of 7 to 10 on 12 threads under the quiet lease),
  on a fixed part of under 1 ms. Each run swings between the two speeds in stretches, and about one change in 50 takes
  20 to 50 ms, which looks like a checkpoint of the write-ahead log. The fixed part is small: the reads after the items
  (the note named and the notebooks) take well under 0.1 ms on this file, and every statement is prepared once and reused. So no size of 4
  or more held 4 ms in every run, and the slice size stayed 32 until #215, below.
- **Within its budget, after #215.** Where a slice's time went was measured by an investigation for #215,
  summed up here: about half of a block's put was the two statements that forgot saved heights, each building a
  temporary table for every block written ("Triggers"); the search index came next, for it writes at the end of
  every statement; the preview and the change queue were a few microseconds a block; and the spikes were SQLite's
  own checkpoints inside a commit. #215 made three changes: the saved heights are forgotten by triggers that look
  first (library file version 14), the storage thread checkpoints between requests ("Checkpoints"), and a run of
  block puts is one statement ("Writing a remote change"). The slice became 16 records and the budget 95 in 100
  within 8 ms, half a frame at 60 frames a second, with room above the machine's slow speed. Measured by
  `livetree task speed-slice-writing`, each cell the median / 95 in 100 within, in ms; runs 1 to 3 are from before
  the thread waited 50 ms to count itself idle, when a checkpoint could fall between the engine's read and its write:

  | Blocks | Quiet 1 | Quiet 2 | Quiet 3 | Quiet 4 | Quiet 5 | Quiet 6 |
  |---|---|---|---|---|---|---|
  | 4 | 2.00 / 2.96 | 1.61 / 2.82 | 2.00 / 4.40 | 0.67 / 2.70 | 1.12 / 2.76 | 0.84 / 2.36 |
  | 8 | 1.88 / 2.95 | 1.55 / 3.00 | 1.41 / 2.87 | 0.84 / 1.31 | 1.95 / 3.47 | 2.38 / 3.14 |
  | 16 | 3.48 / 4.22 | 1.19 / 2.91 | 3.67 / 4.51 | 1.30 / 2.07 | 3.79 / 4.75 | 3.59 / 4.67 |
  | 32 | 3.93 / 8.12 | 5.98 / 7.68 | 5.76 / 75.94 | 2.07 / 3.49 | 3.43 / 7.19 | 6.00 / 7.38 |

  The same program outside the quiet lease, while other agents built: runs 1 to 3 with a load average of 5 to 7 on
  12 threads, runs 4 to 6 with 16 to 20:

  | Blocks | Loaded 1 | Loaded 2 | Loaded 3 | Loaded 4 | Loaded 5 | Loaded 6 |
  |---|---|---|---|---|---|---|
  | 4 | 0.71 / 1.71 | 0.94 / 1.55 | 0.89 / 1.48 | 0.86 / 1.38 | 0.97 / 2.13 | 0.92 / 2.13 |
  | 8 | 0.91 / 1.57 | 1.34 / 4.99 | 1.25 / 4.25 | 1.21 / 2.17 | 1.37 / 3.74 | 1.27 / 1.83 |
  | 16 | 1.43 / 2.65 | 2.10 / 3.17 | 4.39 / 21.95 | 5.05 / 98.72 | 2.19 / 3.97 | 2.18 / 3.41 |
  | 32 | 2.73 / 4.45 | 4.14 / 13.32 | 6.51 / 17.64 | 3.80 / 17.59 | 4.18 / 5.87 | 4.00 / 5.35 |

  Before, a slice of 16 took a median of 3.2 to 11.3 ms and 95 in 100 within 8.9 to 17 ms. The machine still has
  its two speeds (a slice of 16 at about 1.3 ms or about 3.6 ms at the median), and the budget admits the slower.
  Two kinds of slow change are left. In the loaded runs 1 to 3 one change in about 37 took 15 to 17 ms, a checkpoint
  begun in the moment between the engine's `ReadForMerge` and its `ApplyRemoteChange`, which the 50 ms of
  "Checkpoints" removed: after it, the slowest change of 4 and 8 blocks is the first. And a starved machine holds
  the thread up for tens of milliseconds over stretches of many changes, as in quiet run 3 at 32 blocks and loaded
  run 4 (a load average of 20), which no setting of the file moves. Saving and typing still hold their budgets
  (`livetree task speed-saving`, 95 in 100 within 2.58 ms against 3 ms, with saves at 0.5 to 0.7 ms in the
  machine's fast state; `speed-typing`, 2.97 ms against 3 ms, in the slow state). The Mac and the iPhone use
  another allocator, and the iPhone's frame is 8.3 ms on a ProMotion screen, so #164 measured the size and the budget
  there.
- **On the Mac and the iPhone (#164).** The same program, `measure-slice-writing` built for the Mac on Linux
  (`tools/build-apple-linux.sh macos notebook-test-support/measure-slice-writing`) and the same measurement inside
  `notebook-ios-scenarios` on the iPhone (`NOTEBOOK_MEASURE_SLICE_WRITING`, run by `tools/sync-check-iphone.sh`), on
  the large generated library with its viewport anchor at block 4,100 of the 8,200-block note, reported by `cargo
  xtask speed slice-writing --logs`. Each cell the median / 95 in 100 within, in ms. The Mac is an M1 with 16 GB, at a
  load average of 1.0 to 1.3, under an ordinary medium job, as `tools/speed-mac.sh` measures saving there:

  | Blocks | Mac 1 | Mac 2 | Mac 3 |
  |---|---|---|---|
  | 4 | 1.69 / 2.37 | 1.78 / 2.49 | 1.86 / 2.49 |
  | 8 | 2.21 / 3.11 | 2.26 / 3.08 | 2.28 / 3.16 |
  | 16 | 3.63 / 4.72 | 3.68 / 4.84 | 3.61 / 4.74 |
  | 32 | 4.92 / 6.82 | 4.83 / 6.74 | 4.93 / 6.72 |

  A slice of 16 holds 8 ms, and the 8.3 ms of a frame at 120 frames a second, with room; even 32 would hold 8 ms. The
  slowest change of 16 was 5.28 to 9.52 ms, and of 32 up to 13.45 ms. The Mac's built-in display, the one marked for
  agents, runs at 60 frames a second.
  The iPhone, an iPhone 13 mini, whose screen runs at 60 frames a second, was not measured yet: it was locked and then
  out of the Mac's reach while the measurement waited for it (`docs/not-yet.md`).
- **Remote changes need no care for the preview, the counts or the search index**: they are written through the
  same tables, and the triggers keep all three.
- **`block_search` and its four tables are not content.** A pull from zero or a copied file needs none of them
  sent; "Rebuilding" makes them.
- **The orders agree across devices**: each ends in the id, and the written order's day is counted in UTC, so two
  devices holding the same notes show them in the same order under the same choice.
- **The change queue's step comes after Phase 2's**, as version 13 after the search index's 12, by the rules of
  "Upgrading a file". A step that adds a column to `notebooks`, `notes` or `blocks` makes the table again, as
  "Phase 2's upgrade steps" does for `notes`, and must then make the queue's triggers on it again, which is why they are storage's; the queue's
  tables and triggers are plain `CREATE`s. The engine's three tables come in the steps of its file part, which
  storage runs after its own at `Open`.

## What Phase 2 builds from this

| Ticket's subject | What it takes from this note |
|---|---|
| The note list, deleting and Recently Deleted | `notes.deleted` and `preview` with their indexes and triggers, "Deleted notes", "The note preview" |
| The note order | "The note order", "The note order in every read", `saved_choices.note_order` |
| The written day | `notes.written`, the save's note values |
| Notebooks | `notebooks_by_name`, "Reading the notebooks", removing a notebook in a save, `saved_choices.current_notebook_row` |
| Moving, copying and duplicating | "Moving, copying and duplicating a note" |
| Search | `block_search`, its triggers, "Searching" |
| The sidebars and the info sidebar's dates | `saved_sidebars`, "Reading the sidebars", `saved_choices.dates_read_as_relative` |

Each has storage tests in `notebook-store-sqlite` against a real file, with literal values and a fixed clock, and
its step and saved file. Beyond what the sections above name: a note in Recently Deleted is in no read of its
notebook and in the read of deleted notes; the three orders give the literal order of generated notes, ties
included, and `notebook-model`'s function gives the same; a preview follows a block added, changed, removed and
moved to another note; a search finds a word after its block is saved and not after the block is removed, in this
notebook only; and two notebooks named `Journal` and `journal` are refused.

**Rows of `docs/not-yet.md` that Phase 2 removes**, each by the ticket that builds the thing:

| Row | Removed by |
|---|---|
| Storage: "Choosing which notebook opens at launch when a library holds several" | the notebooks ticket, with `current_notebook_row` |
| Content: "A title or a preview for a note" | the note list ticket, with `notes.preview`; a note still has no title |

`docs/architecture.md`, "Storage", says that only the tables Phase 1 uses are created; the first ticket that adds
one of Phase 2's changes that point.

**Rows this note adds**, for what its design leaves out, under "Storage": comparing notebook names beyond the
letters A to Z; the written order's day in the person's own time zone; a preview cut inside a letter of several
characters; search that ranks its hits, shows words from the blocks beside a hit, and splits languages written
without spaces; a long search, copy or delete holding the storage thread; and removing the copies kept before an
upgrade.

## What #14 builds from this

Everything above, with the tests `docs/architecture.md` asks of storage: write blocks and read them back on real
SQLite, refuse a file with another version, refuse a file that is not a library, the version guard, `between`
checked with generated keys, and the launch read returning one screen of blocks from a notebook it does not read in
full.
