# Storage

The tables of a library file, and how `notebook-store` reads and writes them. This note fills in the points that
`docs/architecture.md` settles under "Storage" and creates only what Phase 1 needs: notebooks, notes, blocks, saved
note heights for each text layout environment, the viewport anchor that a notebook reopens at, and the text size.

The design is fresh (ADR 0001). `docs/research/ts-editor.md` describes how the TypeScript editor stored the same
things; where this note agrees with it, the reason given here is the reason.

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
passed in from outside, never read by the store, so a test with a fixed clock writes fixed rows.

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
```

| Column | Why |
|---|---|
| `notebook_row` | The small key that notes refer to. |
| `id` | The notebook's id made on the device. |
| `name` | A notebook is a named collection (`GLOSSARY.md`). Names need not be unique: nothing in Phase 1 looks a notebook up by name. |
| `created` | When the notebook was made. Nothing in Phase 1 shows it, but it cannot be recovered later, and sync will need it to order notebooks the same way on every device. |

Phase 1 opens one notebook. Launch opens the notebook with the smallest `notebook_row`. A library with none is
given one by `notebook-library` with an ordinary save (see `docs/not-yet.md`).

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
    small_heading_count INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX notes_in_order ON notes (notebook_row, created, id);
```

| Column | Why |
|---|---|
| `note_row` | The small key that blocks and saved heights refer to. |
| `id` | The note's id made on the device. |
| `notebook_row` | The notebook the note is in. |
| `created` | Notes appear in a notebook in the order they were created (`GLOSSARY.md`). |
| `modified` | When a person last changed the note. Written by every save that changes one of its blocks. |
| `block_count` | **Rebuildable.** How many blocks the note holds. With `text_bytes`, it lets `notebook-view` estimate a note height that has not been saved, without reading the note's blocks. Kept by triggers. |
| `text_bytes` | **Rebuildable.** The total length in bytes of the note's block texts. Kept by triggers. |
| `large_heading_count`, `small_heading_count` | **Rebuildable.** How many of the note's blocks are large headings (`kind` 1) and small headings (`kind` 2). A heading is set larger, with more space around it, than a body block, so the estimate adds what each heading's one line and spacing take beyond a body line's. List items and section breaks are as tall as body blocks of the same text, near enough, so no other kind is counted. Kept by triggers. |

The order of notes in a notebook is `created`, then `id` to break a tie, so two notes made in the same millisecond
still have one order on every device. `notes_in_order` serves that order, and finds the next or previous note of a
note with one seek.

A note always holds at least one block (`GLOSSARY.md`). That is a rule of the edits, not of the tables: a check in
SQLite would need a trigger on every delete, and a save that removes a note's last block in the same transaction
as it adds the next would trip it halfway.

A note has no title, preview or blank flag in storage. Those are defined when the list of notes is planned
(`docs/not-yet.md`).

### `blocks`

```sql
CREATE TABLE blocks (
    block_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    note_row INTEGER NOT NULL REFERENCES notes (note_row) ON DELETE CASCADE,
    order_key BLOB NOT NULL CHECK (length(order_key) > 0 AND substr(order_key, -1) <> x'00'),
    kind INTEGER NOT NULL CHECK (kind BETWEEN 0 AND 5),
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
| `layout_fingerprint` | 8 bytes from `text-layout` that change whenever the bundled fonts or the way it breaks lines change. A font upgrade or a layout library upgrade then makes old heights unused instead of wrong. `text-layout` owns how it is made; storage only compares it. |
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
| `block_row` | The anchor's block. If the block is deleted it becomes null, and launch falls back as described below. |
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

### `saved_text_size`

```sql
CREATE TABLE saved_text_size (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    text_size INTEGER NOT NULL CHECK (text_size > 0)
) STRICT;
```

The text size a person chose on this device (`GLOSSARY.md`). Like the viewport anchor it is the person's own state
on one device, not content, so it is in a table of its own that sync will leave alone. A library file is one
device's copy of the library, so the table holds at most one row, and none until the person first changes the size.

| Column | Why |
|---|---|
| `only_row` | Makes a second row impossible, so reading the size needs no rule for choosing between two. |
| `text_size` | The size of body text, in whole pixels. Which sizes a person can choose is the app's rule, not storage's: a size the app no longer offers is still read back, and the app takes the nearest one it offers. |

The size is not a column of `layout_environments`: that table holds every environment a note height was measured
in, and the size the person chose is one value that holds whether or not anything was measured in it.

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

### `saved_sidebars`

```sql
CREATE TABLE saved_sidebars (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    notes_open INTEGER NOT NULL CHECK (notes_open IN (0, 1)),
    notes_width INTEGER NOT NULL CHECK (notes_width > 0),
    info_open INTEGER NOT NULL CHECK (info_open IN (0, 1)),
    info_width INTEGER NOT NULL CHECK (info_width > 0)
) STRICT;
```

Which sidebars were open beside the notebook view on this device and how wide each was dragged
(`docs/design/sidebars.md`). Like the window's place it is the person's own state on one device, which sync will
leave alone, so it has a table of its own with at most one row, none until the sidebars first change. It is saved
with the next save, as the window's place is, and read right after the file opens. The widths are whole pixels,
rounded to the nearest; which widths are allowed is the app's rule, and a width out of range is brought into it when
read.

### Triggers

The rebuildable values are kept by triggers, so that no write path can forget them:

```sql
CREATE TRIGGER block_added AFTER INSERT ON blocks BEGIN
    UPDATE notes SET block_count = block_count + 1, text_bytes = text_bytes + length(CAST(NEW.text AS BLOB)),
        large_heading_count = large_heading_count + (NEW.kind = 1),
        small_heading_count = small_heading_count + (NEW.kind = 2)
        WHERE note_row = NEW.note_row;
    DELETE FROM note_heights WHERE note_row = NEW.note_row;
    UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL
        WHERE environment_row IS NOT NULL;
END;

CREATE TRIGGER block_removed AFTER DELETE ON blocks BEGIN
    UPDATE notes SET block_count = block_count - 1, text_bytes = text_bytes - length(CAST(OLD.text AS BLOB)),
        large_heading_count = large_heading_count - (OLD.kind = 1),
        small_heading_count = small_heading_count - (OLD.kind = 2)
        WHERE note_row = OLD.note_row;
    DELETE FROM note_heights WHERE note_row = OLD.note_row;
    UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL
        WHERE environment_row IS NOT NULL;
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
    DELETE FROM note_heights WHERE note_row IN (OLD.note_row, NEW.note_row);
    UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL
        WHERE environment_row IS NOT NULL;
END;
```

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
moment of the file. The request carries:

- the text layout environment: `text_width`, `text_size` and `layout_fingerprint`;
- `blocks_before` and `blocks_after`: how many blocks to read on each side of the anchor's block. The caller works
  them out as `ceil(viewport height / smallest possible block height) + 1` each way. The smallest block is one line
  of the smallest text size, and margins only add space, so this always fills the viewport whatever the saved
  distance below the viewport top turns out to be.
- the time, for `last_used`.

The transaction is `BEGIN IMMEDIATE`, because it may add an environment. It runs these steps:

1. **The notebook.** `SELECT notebook_row, id, name FROM notebooks ORDER BY notebook_row LIMIT 1`. None means an
   empty library, and the answer says so.
2. **The environment.** Find the row with the three values, or insert it. Set its `last_used`. If there are now
   more than four, clear the saved anchors that refer to the oldest, then delete it (its heights go with it).
3. **The notes.** One row per note, in order, with its saved height in this environment if it has one:

   ```sql
   SELECT n.id, n.created, n.modified, n.block_count, n.text_bytes, n.large_heading_count,
          n.small_heading_count, h.height
   FROM notes AS n
   LEFT JOIN note_heights AS h ON h.note_row = n.note_row AND h.environment_row = :environment_row
   WHERE n.notebook_row = :notebook_row
   ORDER BY n.created, n.id;
   ```

   This walks `notes_in_order` and looks each height up by its key. It reads one row per note and no block.
4. **The anchor.** The notebook's row in `saved_viewport_anchors`, with the block's id, its note and its order key.
   `height_above_in_note` is returned only when its `environment_row` is this one. If there is no saved anchor, or
   its block is gone, the anchor is the last block of the newest note, with no distance: `notebook-view` then moves
   the viewport to the end of the notebook view, so that block is the last one seen, above its note's bottom
   margin. That is where a first launch opens.
5. **One screen of blocks.** Starting at the anchor's block, read up to `blocks_after` blocks forward and up to
   `blocks_before` blocks backward, crossing from note to note in notebook order. Forward, as a loop in Rust:

   ```sql
   -- the anchor's block and those after it in its note
   SELECT id, order_key, kind, checkbox_checked, indent, text, spans FROM blocks
   WHERE note_row = :note_row AND order_key >= :order_key
   ORDER BY order_key LIMIT :remaining;

   -- when the note runs out before :remaining does: the next note
   SELECT note_row, id FROM notes
   WHERE notebook_row = :notebook_row AND (created, id) > (:created, :note_id)
   ORDER BY created, id LIMIT 1;

   -- and its blocks from the start
   SELECT id, order_key, kind, checkbox_checked, indent, text, spans FROM blocks
   WHERE note_row = :note_row ORDER BY order_key LIMIT :remaining;
   ```

   Backward is the same with `<`, `>` turned round and `DESC`. Each statement is one seek in an index and then
   reads only the rows it returns, so the cost depends on the size of a screen, not of the notebook.

The answer holds the notebook's id and name, the notes in order, the anchor, and the blocks read, each tagged with
its note's id, in notebook order. These are statements that Phase 1 reuses: scrolling asks for more blocks with the
same step 5 from another block.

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
numbered item adds one to the count while `i` is open, a bullet or checkbox list item leaves it, and any other block
closes it. The walk stops as soon as every indent is closed, or at the note's start, and the next page starts at
the last order key of the one before. A body block or a heading at indent 0 closes them all, so in most notes the
walk reads a handful of rows; it reads back to the list's start only through a list, and only as far as the start
of the outermost list the read's first block is in.

Each page is one seek in `blocks_in_order` and reads the rows it returns. The first page is small because most walks
stop within it, and a page costs the rows it returns whether or not the walk needs them all; pages of 256 rows from
the start made the count cost 0.33 ms a read, where 16 rows cost under 0.1 ms. A list of a few thousand items costs
a few thousand rows of three small values.

Measured on 20 November 2026 on the Linux machine, in the middle of the 8,200-block note of the large generated
library (block 4,100, whose walk back reads 33 rows to a body block at indent 0), 200 reads of 46 blocks each, with
other builds running: a read around the place took 0.65 ms at the median with the count and 0.47 ms without it; a
read backward 0.37 ms with it and 0.30 ms without. At blocks 2,000 and 6,000 the count added 0.06 to 0.08 ms. The
budget for reading one screen of blocks, 95 in 100 within 4 ms (`docs/architecture.md`), holds.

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

- notebooks to put (id, name, created);
- notes to put (id, notebook id, created, modified) and notes to remove (id);
- blocks to put (id, note id, order key, kind, whether a checkbox list item is checked, indent, text, spans) and blocks to remove (id);
- exact note heights for the current environment (note id, height), with that environment's three values and the
  time of the save;
- the notebook's viewport anchor, if it moved (block id, distance below the viewport top, and the height above it
  in its note when that is exact);
- the text size, if the person changed it since it was last saved.
- the window's place, if it changed since the last save.

The steps run in this order, each for its reason:

1. **Put notebooks, then notes**, with `INSERT ... ON CONFLICT (id) DO UPDATE`, so the blocks that follow have a note
   to refer to.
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

   An edit never gives a block an order key that another block of its note holds once the edit is made (see "Order
   keys"), and step 2 freed every place that changes hands, so no put conflicts with a row.
4. **Remove notes.** After the blocks, so that a block moved out of a removed note in the same save survives.
5. **Save note heights**, with `INSERT OR REPLACE`. After the blocks, because the triggers in steps 2 and 3 cleared
   the old ones. The environment is found, or added when the file
   lacks it, as step 2 of the launch read does, and its `last_used` is set to the time of the save: the window may
   have been resized since launch, and heights laid out in the new width are as true as any. Adding it may drop the
   environment used longest ago, with its heights.
6. **Save the viewport anchor**, with `INSERT OR REPLACE`. Last, for the same reason.
7. **Save the text size**, with `INSERT OR REPLACE INTO saved_text_size (only_row, text_size) VALUES (1, :text_size)`.
   It refers to nothing, so its place is free; it goes last with the other state of the person's own.
8. **Save the window's place**, with `INSERT OR REPLACE` into row 1. It touches no other table, so its place
   in the order does not matter.
9. **Save the sidebars**, with `INSERT OR REPLACE` into row 1 of `saved_sidebars`, likewise.

A save that fails rolls back whole and is answered as failed with SQLite's message. `notebook-library` keeps the
blocks unsaved and decides when to try again. The store never retries by itself.

## Talking to the database

`notebook-store` holds every statement above and turns rows into values and back. It talks to the database through
a small interface of its own (`docs/architecture.md`):

- run a batch of statements with no results, for creating the tables and for `BEGIN IMMEDIATE`, `COMMIT` and
  `ROLLBACK`, so that the statements that begin and end a transaction come from `notebook-store` too;
- run one statement with values bound by name, and get its rows back;
- read and set a pragma.

A value is one of SQLite's four that these tables use: null, a 64-bit integer, text, or bytes. `notebook-store-sqlite`
implements the interface on rusqlite and runs the storage thread. The thread takes requests from a channel and
answers each on another channel, in the order they came, with the number the caller gave the request, so nothing
waits on the storage thread except by choice (ADR 0008).

The requests are: open a library file, read the text size, read the window's place, the launch read, read blocks
forward or backward from a block, read a note, read around a place in a note, save, and close.

The caller's end, `Storage`, sends without waiting and gives the next reply either without waiting (`try_reply`,
`None` when none has come) or by waiting for it (`wait_for_reply`). It can be given a function to call each time a
reply is ready (`wake_on_reply`), which the storage thread calls after it sends each reply, and once at once in case
one came before the function did; `notebook-app` passes one that calls the host's `ThreadWaker`. A test gives the
app a `Storage` over a link of its own (`Storage::over`), which decides when each reply is ready, so that a script
sees replies at the same points on every run.

## Reading the text size

The launch read lays out in a text layout environment, and the text size is part of it, so the app needs the saved
size before it can ask for the launch read. It asks for it right after opening the file, without waiting:
`SELECT text_size FROM saved_text_size`, one row or none. None means the person never changed the size, and the
app uses its default.

### When the app waits

Nothing waits on the storage thread except by choice (ADR 0008, ADR 0012). The storage thread wakes the app through
the host whenever it sends a reply (`docs/design/host-contract.md`, "Wakes from another thread"), so the app takes a
reply in when it comes, and waits only where it cannot act until it has the answer:

- **`notebook-app` sends without waiting** when it is made (opening the file, reading the text size and reading the
  window's place).
- **At launch.** It waits for the window's place when the host asks where to open the window, which is before the
  host makes it, and for the text size when the host starts it and reports the app area's size; it then sends the
  launch read without waiting. Opening and the two one-row reads have been running since the app was made, beside
  the host's start. The first frame, and a scroll or a new size of the app area that comes before the launch read is
  taken in, wait for the launch read, since there is no notebook view to draw or scroll until it is in.
- **For a save**, where it sends it: on the wake 800 ms after the last edit and at `Background`. A save of a few
  blocks is a fraction of a millisecond of work (the budget is 5 ms), neither place draws a frame, and waiting there
  means the app always knows whether the save was written before it decides anything else. The one save it does not
  wait for is the one sent before a read that starts at a note or around a place, so the read finds the unsaved
  blocks as they are; its answer is taken in with the read's.
- **At close.** At `CloseRequested` it saves and waits, and sends `Close` once the save is answered.
- **Where a key or an edit needs a block before it can act**: a key that moves the caret past the last loaded block
  at either end reads one screen of blocks there and waits for it; the keys for the start and the end of the notebook
  and Select All read the note they go to and wait for it, and so does Undo or Redo of a step whose note is not
  loaded, and the new note action reading the newest note. A wait takes in every reply that comes before the one
  waited for, in the order they were sent, and lays out every block they brought, since the key acts on them.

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
not in yet (`docs/architecture.md`, the budgets table).

A `WokenByThread` takes in the replies that have come, without laying anything out, and asks for a frame when it took
one in. A scroll or a new size of the app area moves the viewport without waiting, except before the launch read is
in. Taking a reply in never moves the selection: the edges a reply's blocks join are checked against the loaded
blocks as before (a read of more whose edge an edit has changed since is not taken in), and unsaved blocks are put
over the stored ones.

## The version number

The file says what it is in two numbers that SQLite keeps in the file's header:

- `PRAGMA application_id = 1315074675` (`0x4E625273`, the bytes `NbRs`) marks the file as a Notebook Rust library,
  so the app never mistakes another SQLite file for one, and tools such as `file` can tell what it is.
- `PRAGMA user_version` holds the library file version, a whole number raised by hand whenever the tables change.
  The first was `1`; `2` added the heading counts to `notes`; `3` gave `blocks.checkbox_checked` its name from the glossary; `4` added `saved_text_size`; `5` added `saved_window_places`; `6` added `saved_sidebars`. In code it is one constant in `notebook-store`, `LIBRARY_FILE_VERSION`.

The tables, indexes and triggers above are one SQL text in `notebook-store`, run as one batch.

**Opening a file** reads both numbers before changing anything, because setting `journal_mode` would already write to
a file that may not be ours:

| `application_id` | `user_version` | Tables in the file | What happens |
|---|---|---|---|
| 0 | 0 | none | A new library: in one transaction, run the SQL text and set both numbers. Then set the pragmas. |
| `0x4E625273` | `LIBRARY_FILE_VERSION` | any | Set the pragmas and open it. |
| `0x4E625273` | an older number | any | Keep a copy, upgrade it in place (below), then set the pragmas and open it. |
| `0x4E625273` | a newer number | any | Refuse: the file is a library of a newer version, and the error names both numbers. |
| anything else | anything | any | Refuse: the file is not a Notebook Rust library. |

A file that SQLite cannot read as a database is refused with SQLite's own message.

### Upgrading a file

The owner's library holds real notes, so a change to the tables upgrades a file instead of refusing it.

- **One step per version.** `notebook-store` holds a list of upgrade steps, each the version it upgrades from and one
  SQL text, in `src/upgrades/from_version_<n>.sql`, that turns a file of that version into one of the next. Raising
  `LIBRARY_FILE_VERSION` adds a step; no step is ever edited. A file runs every step from its own version on.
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

## Rebuilding

Every rebuildable value can be thrown away and made again from blocks, with no loss:

```sql
UPDATE notes SET
    block_count = (SELECT count(*) FROM blocks WHERE blocks.note_row = notes.note_row),
    text_bytes = (SELECT coalesce(sum(length(CAST(text AS BLOB))), 0) FROM blocks WHERE blocks.note_row = notes.note_row),
    large_heading_count = (SELECT count(*) FROM blocks WHERE blocks.note_row = notes.note_row AND kind = 1),
    small_heading_count = (SELECT count(*) FROM blocks WHERE blocks.note_row = notes.note_row AND kind = 2);
DELETE FROM note_heights;
UPDATE saved_viewport_anchors SET height_above_in_note = NULL, environment_row = NULL;
DELETE FROM layout_environments;
```

Saved heights then come back as notes are laid out. A storage test writes generated blocks through saves, runs
these statements, and checks that `block_count`, `text_bytes` and the heading counts are what the triggers had kept.

## What #14 builds from this

Everything above, with the tests `docs/architecture.md` asks of storage: write blocks and read them back on real
SQLite, refuse a file with another version, refuse a file that is not a library, the version guard, `between`
checked with generated keys, and the launch read returning one screen of blocks from a notebook it does not read in
full.
