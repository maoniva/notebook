# Generated text

How a library holds text that came from a model: the tables for transcriptions, generation runs, generations and
photo transcription pages; the sources and annotations a block keeps beside its text and formats; the rules they
keep under every edit and every merge; how a correction and a resolved date part are carried; and the block
payload's next format. It is the design note Phase 4.2's spec (#181) asks for, written before any of its code.

The owner's decisions of 22 and 23 November 2026 in #181 govern it, as #191 changed them: a correction reaches other
text only by Apply To All. The words are `GLOSSARY.md`'s, under "Transcription".

The design is fresh (ADR 0001). `docs/research/old-app-sync-transcription.md`, sections 6 to 8, describes how the
Swift app held the same things; where this note agrees with it, the reason given here is the reason.

**What this note assumes of Phases 2 and 3**: the library file upgrades in place (`docs/design/storage.md`,
"Upgrading a file"); a note has a written day set by hand and a deleted state; a block's payload starts with its
format, and a device holds a record of a newer format without overwriting it (`docs/design/sync.md`, "Payloads" and
"Records that cannot be read"); the merge rules are pure functions in `notebook-merge`.

**What it leaves to later notes**: the reply grammar, the request and the commit of a generation into notes (4.3);
the photo of a page and where its paper lies, a run's options and state (4.3); the four new record kinds, the
generation run claim and deleting a transcription for good (4.4); Reset, preselecting and everything drawn (4.5,
4.6).

**What the later notes asked of it.** The notes on transcribing (4.3) and on alts mode (4.5) were written after
this one, and each listed what it needs here. Those that change a byte, a stored value's meaning, or an edit or a
read that 4.2 builds are in this note now, before any of it is built: the parsed block's flag 4, what a written
date annotation keeps of its generation, the run in a note's summary, the read of a run's blocks, `ChooseReading`,
the selection each edit leaves, and "In scripts".

The note on transcriptions across devices (4.4) asked one thing more, for the same reason: which run shows is
held as the run's id, `showing_run_id`, where this note first held a row number.

## The decisions in one table

| Question the spec left | Answer | Where |
|---|---|---|
| How a source names a stretch of a generation | The generation's id and a text offset into the generation's text, which is its parsed blocks' texts joined by line feeds | "The generation's text", "Sources" |
| The bytes of sources and annotations | Two columns on `blocks`: `sources`, 28-byte records, and `annotations`, records of varying length | "Sources", "Annotations" |
| The block payload's next format | Format 4: format 1 with the two values after the spans, for a block of any kind. A block with neither keeps the format it has, 2 for a dash and 1 for any other, byte for byte | "The block payload" |
| The tables | `transcriptions`, `generation_runs`, `generations`, `generation_pages`, `transcription_pages`, and the rebuildable `block_generations` | "Tables" |
| Which of them sync | None until 4.4. Blocks sync with their sources and annotations from 4.2 on | "What syncs" |
| The word rule for whole words | Letters and digits, with an apostrophe, a geresh or gershayim between two of them | "Whole words" |
| How the date carry finds the run's page order | Each note's first generated text names a page through its generation; notes are ordered by that page's order key | "A run's notes in page order" |
| What Reset reads on a device without the generation | The annotation: an alt keeps reading 0 and its own source, and a written date annotation keeps the states and values the generation gave | "An alt", "A written date annotation" |
| How a script writes sources and annotations | Words after a block line's spans, with generations named by number | "In scripts" |

## Ids

A transcription, a generation run, a generation and a photo transcription page each have an id made on the device,
16 bytes laid out as every other id is (`docs/design/storage.md`, "Ids and row numbers"), and a row number that
never leaves `notebook-store`. `notebook-model` gains `TranscriptionId`, `GenerationRunId`, `GenerationId` and
`PageId`.

A block names a generation by its id, never by its row number: a block can arrive from another device before the
generation does (#188), and a block copied to another library names a generation that library never had.

## Tables

```sql
CREATE TABLE transcriptions (
    transcription_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    notebook_row INTEGER REFERENCES notebooks (notebook_row) ON DELETE SET NULL,
    created INTEGER NOT NULL,
    showing_run_id BLOB CHECK (length(showing_run_id) = 16)
) STRICT;

CREATE TABLE generation_runs (
    run_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    transcription_row INTEGER NOT NULL REFERENCES transcriptions (transcription_row) ON DELETE CASCADE,
    created INTEGER NOT NULL
) STRICT;

CREATE INDEX generation_runs_of_transcription ON generation_runs (transcription_row, created, id);

CREATE TABLE generations (
    generation_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    run_row INTEGER NOT NULL REFERENCES generation_runs (run_row) ON DELETE CASCADE,
    created INTEGER NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    thinking TEXT NOT NULL,
    prompt TEXT NOT NULL,
    context_page_id BLOB CHECK (length(context_page_id) = 16),
    raw_text TEXT NOT NULL,
    parsed BLOB NOT NULL,
    request_milliseconds INTEGER,
    tokens_in INTEGER,
    tokens_out INTEGER,
    tokens_thinking INTEGER,
    cost_microdollars INTEGER
) STRICT;

CREATE INDEX generations_of_run ON generations (run_row, created, id);

CREATE TABLE generation_pages (
    generation_row INTEGER NOT NULL REFERENCES generations (generation_row) ON DELETE CASCADE,
    place INTEGER NOT NULL,
    page_id BLOB NOT NULL CHECK (length(page_id) = 16),
    PRIMARY KEY (generation_row, place)
) STRICT, WITHOUT ROWID;

CREATE INDEX generations_of_page ON generation_pages (page_id);

CREATE TABLE transcription_pages (
    page_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    transcription_row INTEGER NOT NULL REFERENCES transcriptions (transcription_row) ON DELETE CASCADE,
    order_key BLOB NOT NULL CHECK (length(order_key) > 0 AND substr(order_key, -1) <> x'00')
) STRICT;

CREATE UNIQUE INDEX transcription_pages_in_order ON transcription_pages (transcription_row, order_key);

CREATE TABLE block_generations (
    generation_id BLOB NOT NULL CHECK (length(generation_id) = 16),
    block_row INTEGER NOT NULL REFERENCES blocks (block_row) ON DELETE CASCADE,
    PRIMARY KEY (generation_id, block_row)
) STRICT, WITHOUT ROWID;

CREATE INDEX generations_of_block ON block_generations (block_row);
```

### `transcriptions`

| Column | Why |
|---|---|
| `notebook_row` | The notebook the transcription was made in, which #188 syncs. No rule of 4.2 reads it; 4.3 says what it is for. It becomes null when that notebook is deleted, and the transcription stays, because notes moved or copied to another notebook can still point into its generations (#188, "Deleting for good"). |
| `created` | When the person began it. |
| `showing_run_id` | The id of the run that shows, or null for a transcription that is not started. A plain field (#181). |

- **An id, with no foreign key, where every other table here names a row.** From 4.4 on a transcription arrives
  from another device before its runs, so the field must be able to name a run that is not on this device yet,
  and a row number cannot. While it names such a run, every note of the transcription that has a run is hidden,
  which is right: each belongs to a run that does not show.
- **Nothing clears it when its run is removed**, since no foreign key does. No request of 4.2 removes a run alone;
  4.3's `RemoveRun` clears the field in the same transaction when it names the run removed.

Nothing in the table says photo. A photo transcription is one that has pages; a second kind of transcription adds
its own table, as pages are this kind's.

### `generation_runs`

A run is its transcription and when it was begun. A transcription's runs are listed by `created`, then `id`.
4.3's note adds the options a run starts with and its state, and 4.4's the generation run claim. Each adds its
columns with its own upgrade step, which says what a run made before it gets: a run 4.2's conversion made (#184)
is finished when its generations name every page, and paused otherwise. So 4.2's own inserts of a run, in
`notebook-test-support` and in the conversion, write the four columns above and nothing else.

### `generations`

A row is written once and never updated: no statement in `notebook-store` updates `generations` or
`generation_pages`, and a storage test fails when one is added.

| Column | Why |
|---|---|
| `run_row` | Its run. A run's generations are listed by `created`, then `id`. |
| `created` | When the model's answer arrived. |
| `provider`, `model`, `thinking` | The options this request was sent with (#181), as text. They are text and not numbers because the list of models comes from the network (#187) and grows without a new version of the app. 4.3 says which texts a provider and a thinking level take. |
| `prompt` | The prompt text the request was sent with. 4.3's note says exactly which text that is for a continuation. |
| `context_page_id` | The context page, or null. It is apart from `generation_pages` because Continue goes on from the first page no generation names (#187), and a context page is not read. |
| `raw_text` | What the model sent, unchanged. |
| `parsed` | The text and annotations parsed from it, written in the same insert. See "The generation's text". |
| `request_milliseconds`, `tokens_in`, `tokens_out`, `tokens_thinking`, `cost_microdollars` | What #193 shows in the transcription viewer, each null when it is not known. The cost is in millionths of a dollar, a whole number, so that sums are exact. |

`generation_pages` lists the pages a generation read, by id, in the order it sent them (#188). A page is named by
id because pages are reordered and added on other devices; `generations_of_page` answers "which generations name
this page" for Continue.

### `transcription_pages`

A page is its id, its transcription and its order key, ordered as blocks are (`docs/design/storage.md`, "Order
keys"). 4.2 stores nothing about the photo. 4.3's note adds what a photo needs and where its file is: columns
here for when a page was added, whether it waits and its photo's size, and a table of its own, `page_crops`.

### `block_generations`, rebuildable

One row for each generation a block points into, through a source or through an alt. It answers three questions
without reading every block: which blocks hold a run's text (for carrying a correction), which notes belong to a
run (below), and whether any block still points into a transcription (4.4's deleting for good).

`notebook-store` keeps it in the transaction that puts or removes a block. It is not kept by a trigger, because
SQLite allows no common table expression inside a trigger and a block's sources hold any number of generations. A
block with no sources and no annotations, before and after, costs the write nothing: the store compares the two
values' lengths with zero before doing anything.

### What `notes` gains

```sql
    annotation_written_day INTEGER CHECK (annotation_written_day BETWEEN -2147483648 AND 2147483647),
    generation_run_row INTEGER REFERENCES generation_runs (run_row) ON DELETE SET NULL,
    hidden INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
    written_day INTEGER GENERATED ALWAYS AS (coalesce(written, annotation_written_day, created / 86400000)) VIRTUAL
```

All three stored columns are **rebuildable** from blocks and the tables above, as the note preview is, and none of
them syncs. #181 says nothing is stored on the note; that stands for anything a person sets or a device sends.

| Column | What it holds |
|---|---|
| `annotation_written_day` | The day of the note's written date annotation, when its three parts all have a value and name a real day; else null. |
| `generation_run_row` | The run of the note's first generated text: the first block in order that holds a source or an alt, and the generation of whichever of the two starts first in it. Null for a note with no generated text, and for one whose generation is not on this device. |
| `hidden` | 1 when `generation_run_row` is set and its run's id is not its transcription's `showing_run_id`. |
| `written_day` | Takes the place of `written_or_created_day`: the revised written of `GLOSSARY.md`. |

- **The note order's indexes** name `written_day`, and each index of notes in order says
  `WHERE deleted IS NULL AND hidden = 0`. A hidden note is left out of every read of a notebook exactly where a
  deleted note is (`docs/design/storage.md`, "Deleted notes"): the walk, the blocks beside a block, the saved
  viewport anchor, search and the count of notes each say `hidden = 0` beside `deleted IS NULL`. Reading a note by
  its id reads a hidden note too.
- **Recently Deleted lists a hidden note** that is in it. It is the one place a person can still delete it for good.
- **The store keeps the three columns** in the same transaction as what changes them: a block put or removed whose
  sources or annotations are not empty, before or after; a generation inserted, which gives a run to the notes
  `block_generations` names for it; and a change of `showing_run_id`, which sets `hidden` on the notes of the
  two runs through `notes_of_run`.
- **The keeping belongs to the put and the removal of a block, not to the save.** Every request that writes blocks
  goes through the one put, so a save, a remote change taken in and 4.3's commit of a generation each keep
  `block_generations` and the three columns with no rule of their own. A note 4.3's commit makes for a run that
  is not showing is hidden from the transaction that makes it.

  The index a switch goes through:

```sql
CREATE INDEX notes_of_run ON notes (generation_run_row) WHERE generation_run_row IS NOT NULL;
```

- **A note whose generation is not here shows.** Until 4.4 syncs runs, another device has blocks with sources and
  no generation, so it cannot tell a note of a run that is not showing from any other and shows them all. That is
  the gap #187 names, and a row in `docs/not-yet.md` until 4.4.
- **`notebook-model`'s note order function** takes the same day: the day set by hand, else the annotation's, else
  the day created. A note's summary carries `annotation_written_day` beside `written`.
- **A note's summary names its generation run**, by id, or none: the id of the run `generation_run_row` names. The
  interface decides over the loaded notebook, which holds summaries and no table: 4.5's walk keeps to one run's
  notes, and a date's carry is asked for its note's run. The summary cannot be worked out from the note's blocks,
  since a block names a generation and only the store knows that generation's run. So every answer that writes
  blocks, a save's among them, gives each note whose `generation_run_row` it changed with its run, and the open
  library puts that into the summary. A note whose generation is not here names none.

### Switching which run shows

`showing_run_id` is the plain field. A save carries "transcriptions to put", each an id and its showing run's id;
the store writes the field and `hidden` together, and answers with the notes that became hidden and the summaries of
those that now show, so the open library follows without another read. The switch is an edit and one undo step:
its inverse is the same save with the run that showed before.

## What syncs

| | From 4.2 | From 4.4 |
|---|---|---|
| A block's sources and annotations | In the block's record, payload format 4 | The same |
| Transcriptions, runs, generations, pages | Stay on the device | Four record kinds (#188) |
| `block_generations`, `notes.annotation_written_day`, `generation_run_row`, `hidden` | Never; rebuilt on each device | Never |

The change queue's update trigger on `blocks` names `sources` and `annotations` beside the columns it names today.
The five new tables queue nothing until 4.4 widens `content_kind`.

## The generation's text

`generations.parsed` holds what the parser made of `raw_text`, written once, so that a later parser never changes
what the original was (#181). Its bytes:

| Bytes | Field |
|---|---|
| 0 | format, `01` |
| next 4 | the number of blocks `b` |
| `b` times | a parsed block (below) |
| next 4 | the number of page starts, equal to the number of `generation_pages` rows |
| each 4 | the text offset in the generation's text where that page's text starts, never decreasing |

A parsed block:

| Bytes | Field |
|---|---|
| 0 | flags: 1 starts a note, 2 checked, 4 joins the text before it |
| 1 | kind, the numbers of `docs/design/storage.md` |
| 2 | indent |
| next 4, then the text | text length and text, UTF-8, with no NUL and no line break |
| next 4, then the spans | spans length and the 9-byte span records, canonical |
| next 4, then the annotations | annotations length and the annotation records of "Annotations", canonical |

Numbers are little-endian and nothing follows the last field, as in a sync payload.

- **Flag 4, joins the text before it,** says that the generation's first words run on from the text the run
  already holds, in the middle of a paragraph. Only block 0 may carry it, and never with flag 1; a `parsed` that
  breaks either is unreadable. Only the model's reply says it, and `parsed` is written once, so it has to be
  written here: it could not be worked out again from `raw_text` by a later parser without changing what the
  original was. 4.2 stores it and reads it back. 4.3's grammar sets it and 4.3's commit joins the block by it; the
  viewer of #193 draws block 0 without a paragraph's start.
- Every other bit of the flags is 0.

**The generation's text** is the parsed blocks' texts joined by one line feed (`0A`) between each two. A text
offset into it counts UTF-8 bytes from its start (ADR 0004). So the second block's text starts one byte after the
first block's ends, and one number names a place in any block of the generation.

- **One offset, not a block number and an offset,** so that a source is one fixed record and "the stretch of the
  generation between these two sources" is a subtraction.
- **A page start may fall inside a block,** since a paragraph can run across two pages (#187). A stretch's pages are
  those whose text it meets: page `i` runs from its start to the start of page `i + 1`.
- **An alt in a parsed block is as the model offered it:** unresolved, its own source naming this generation and
  its own stretch. So the bytes are a block's, and turning a parsed block into a block of a note copies it and adds
  one source over its text. In the same way each part of a written date annotation is shown or guessed there, and
  what the generation gave (bytes 14 to 18) equals what the annotation holds (bytes 9 to 13).
- **The viewer of #193** draws these blocks, with the page starts as its captions. Where a note of the run begins,
  which is where the note's first generated text stands, it draws a divider that names the note. A block that
  "starts a note" where no note of the run begins, as after a merge or a note deleted for good, gets a plain
  divider (`docs/design/info-sidebar-and-viewers.md`, "The text").

A generation whose `parsed` this app cannot read (a higher format) is kept and treated as a generation that is not
here.

## Sources

A source says that a stretch of a block's text is a generation's text exactly as the generation wrote it. `blocks`
gains:

```sql
    sources BLOB NOT NULL DEFAULT x'' CHECK (length(sources) % 28 = 0),
```

a run of 28-byte records:

| Bytes | Value |
|---|---|
| 0 to 3 | The text offset in the block where the stretch starts |
| 4 to 7 | The text offset where it ends |
| 8 to 23 | The generation's id |
| 24 to 27 | The text offset in the generation's text where the stretch starts |

The stretch in the generation is as long as the stretch in the block, so its end is not stored.

**The rule sources keep**: the block's text over a source equals the generation's text over the stretch it names,
byte for byte. Every edit keeps it (below), which is what lets the rest of this note treat "has a source" as
"untouched since the model wrote it" without reading the generation.

The canonical form, checked by `notebook-model` when it builds a block:

- records are sorted by start and never overlap; every record has start before end;
- both offsets lie on character boundaries of the text, and the end is at most the text's length;
- two records that touch, name the same generation and run on in it (the second's generation offset is the first's
  plus its length) are joined into one.

Text with no source is text a person typed, or a reading put in the model's place.

- **Why a column of its own, and fixed records:** as the spans are. The store checks the length, a test reads the
  bytes as a literal, and a block with no generated text holds `x''`.
- **Why the original is not copied into the block** (#181): the generation is kept forever, and a copy in each block
  would double the text of every transcribed note and could disagree with it.

**The original of a stretch** of a block is the generation's text from the place the nearest source before the
stretch runs to, up to the place the nearest source after it starts from, when both name one generation and the
second is not before the first. Inside an alt it is simply the alt's own source ("Annotations"). Where the two
sides name different generations, or one side has none, the original is each sourced part's own stretch.

**A source whose generation is not here** (#187, #188): the block shows its text, the original cannot be shown, and
the block belongs to no run on this device until the generation arrives.

## Annotations

`blocks` gains:

```sql
    annotations BLOB NOT NULL DEFAULT x'',
```

a run of records, each starting:

| Bytes | Value |
|---|---|
| 0 to 3 | The text offset in the block where the stretch starts |
| 4 to 7 | The text offset where it ends |
| 8 | The kind: 1 an alt, 2 a written date annotation |

### An alt

| Bytes | Value |
|---|---|
| 9 | flags: 1 a correction made it, the model offered none |
| 10 | state: 0 unresolved, 1 resolved, 2 auto-resolved |
| next 8, unless unresolved | when it was resolved or auto-resolved, milliseconds as every time is |
| next 16 | the generation's id |
| next 4 | the text offset in the generation's text where the alt's stretch starts |
| next 4 | the text offset where it ends |
| next 1 | the number of readings, at least 1 |
| each reading | 1 byte confidence, a whole per cent from 0 to 100, or 255 for none; 2 bytes text length; the text |

- **Reading 0 is the generation's text** over the alt's stretch, as #181 asks: "with the generation's text among
  its readings". The model's other readings follow in the order the generation gave them. A device that has the
  block and not the generation (every other device until 4.4) can still show the alt, reset it and count it.
- **The alt keeps its own source.** When a reading replaces the generation's text, the block's text there has no
  source any more, and with nothing of its own the alt could not say which run it belongs to or which stretch of
  the original it stands on. With it, Reset puts back the text and the source exactly, and an alt whose whole text
  was replaced or deleted still finds its place in the transcription viewer.
- **The reading that shows is not stored: it is the block's text under the stretch.** A second copy would have to be
  rewritten with every keystroke inside the alt and could disagree with the text after a merge. A reading the
  person typed is therefore the text and nothing more; choosing another reading afterwards replaces it, and undo
  brings it back.
- **An empty reading means delete,** and an alt whose reading is empty has a stretch that starts where it ends.
- **An unreadable stretch** is an alt with reading 0 alone and flag 1 clear. **An alt a correction made** has
  reading 0 alone and flag 1 set. The flag is what lets Reset drop the one and leave the other unresolved (#191).
- **Confidence is a whole per cent,** which is what the reply grammar gives (#187). Preselecting at 0.95 is
  "at least 95".

### A written date annotation

| Bytes | Value |
|---|---|
| 9 | the parts' states, two bits each: day in bits 0 and 1, month in 2 and 3, year in 4 and 5; 0 shown, 1 guessed, 2 resolved, 3 auto-resolved |
| 10 | the day, 1 to 31, or 0 for none |
| 11 | the month, 1 to 12, or 0 for none |
| 12 to 13 | the year, or 0 for none |
| 14 | the parts' states as the generation gave them, packed as byte 9 is, each shown or guessed |
| 15 | the day the generation gave, or 0 for none |
| 16 | the month it gave, or 0 for none |
| 17 to 18 | the year it gave, or 0 for none |

A part that is shown, resolved or auto-resolved has a value. A guessed part may have none, when nothing offered
one. 4.3's grammar never writes such a part: it fills a part the model left open from today's date. The form keeps
it for the conversion of #184, where a part the person set may be one that neither the page nor the model gave,
and for a later grammar. Every rule of this note holds without the value: the note has no day from its annotation,
and the carry gives such a part a value as it gives any guessed part one.

- **Bytes 14 to 18 are what the generation gave,** and no edit changes them: `ResolveDatePart` and the carry write
  bytes 9 to 13 alone. A part that is shown or guessed is as the generation gave it, so its state and value in
  bytes 9 to 13 equal those in bytes 14 to 18; only a resolved or auto-resolved part differs from them.
- **Why they are kept in the annotation.** Reset (4.5's `ResetDate`) puts each resolved and auto-resolved part back
  to the state and value the generation gave, and the annotation is the only place a device that has the block and
  not the generation can read them from: every other device until 4.4. An alt keeps its reading 0 and its own
  source for the same reason. Reading them from `parsed` instead would also need the annotation's place in the
  generation, which a written date annotation does not otherwise store.
- **They are part of the annotation's data,** one field with the rest in a merge.

### The canonical form

- records are sorted by start, then by end, and no two overlap. Two may touch. An alt with an empty stretch lies
  between two characters and inside no other annotation;
- both offsets lie on character boundaries; a written date annotation holds text; a block holds at most one;
- a reading's text holds no NUL and no line break, and is at most 65,535 bytes, which its length field can say; a
  confidence is at most 100;
- an alt has from 1 to 255 readings, and its generation stretch has start at or before end;
- a date's day is from 1 to 31, its month from 1 to 12 and its year not 0, where it has them, held and given alike;
- every byte not named above is 0, and the settled time is present exactly when the state is not 0;
- in a written date annotation, each part's state as the generation gave it is shown or guessed; a given part that
  is shown has a value; and a part whose state is shown or guessed has the state and the value the generation gave.

An alt and a written date annotation never overlap. The grammar cannot nest them, and an edit inside a written
date annotation drops it before any alt is made there.

Two rules are kept by the edits and the merge and are not part of the form, so a block that breaks one is still
read: an unresolved alt's text is reading 0; and a note holds at most one written date annotation, the first in
block order counting when a merge leaves two.

### A worked block

The body block with the text `June 17th: the quick fox`, all of it from the start of generation
`0190a4b2-6c00-7000-8000-000000000010`, with a written date annotation on `June 17th` (day and month shown, the year
guessed as 2024) and an unresolved alt on `quick` offering `quiet` at 87 and `quirk` at 10:

| Value | Bytes |
|---|---|
| `sources`, 28 bytes | `00000000 18000000 0190a4b26c0070008000000000000010 00000000` |
| The date, 19 bytes | `00000000 09000000 02 10 11 06 e807 10 11 06 e807` |
| The alt, 60 bytes | `0f000000 14000000 01 00 00 0190a4b26c0070008000000000000010 0f000000 14000000 03 ff 0500 717569636b 57 0500 7175696574 0a 0500 717569726b` |

`annotations` is the two records one after the other, 79 bytes. `notes.annotation_written_day` for its note is
19,891, 17 June 2024.

After the person chooses `quiet` at 1,795,392,000,000, which is 23 November 2026 at 00:00:00, the text reads
`June 17th: the quiet fox`, the sources are two records, `June 17th: the ` from offset 0 and ` fox` from offset
20, and the alt's bytes 9 to 18 become `00 01 00d0b305a2010000`: resolved, with its time. The alt is then 68 bytes
and `annotations` 87.

After the person instead resolves the year to 2025, the date's bytes 9 to 18 become
`20 11 06 e907 10 11 06 e807`: the year resolved as 2025, and guessed as 2024 by the generation.
`notes.annotation_written_day` is then 20,256, 17 June 2025. Reset would put bytes 9 to 13 back to `10 11 06 e807`.

## The block payload

**Format 4** is a block's format 1 (`docs/design/sync.md`, "Payloads") with byte 0 `04` and, after the spans, the two
values below. Its numbers before it are taken: format 2 is a block that is a dash (#696), and format 3 the library's
settings and a notebook with a synced value (#196). A dash with sources or annotations is written in format 4, whose
kind byte takes every kind a block has, the dash's 6 among them.

| Bytes | Field |
|---|---|
| next 4 | sources length in bytes, a multiple of 28 |
| next | sources, storage's bytes, canonical |
| next 4 | annotations length in bytes |
| next | annotations, storage's bytes, canonical |

- **A block with no sources and no annotations is written in the format it has without this note,** 2 for a dash and
  1 for any other, and a format 4 payload with both empty is unreadable. The last agreed payload of every block is
  kept as bytes, and a block whose rebuilt payload equals it has nothing to send (`docs/design/sync.md`). If a new
  app wrote every block in format 4, every block of the library would look changed and be pushed again. So nothing
  typed changes on the server, and an older app goes on reading and writing every block that has no generated text.
- **An older app holds a format 4 block** as written in a newer format and never overwrites it. The owner's devices
  take 4.2 before the conversion of #184 runs, so that no device holds its own notes back.
- A note's payload does not change: the day set by hand is all a note record carries.

The worked block above, in note `0190a4b2-6c00-7000-8000-000000000002` at order key `80`, is 170 bytes:

```
04 0190a4b26c0070008000000000000002 00 00 00 0100 80
18000000 4a756e6520313774683a2074686520717569636b20666f78
00000000
1c000000 00000000180000000190a4b26c007000800000000000001000000000
4f000000 000000000900000002101106e807101106e807
         0f000000140000000100000190a4b26c00700080000000000000100f0000001400000003
         ff0500717569636b57050071756965740a0500717569726b
```

**A fragment** carries sources and annotations as it carries formats (#181). `FragmentBlock` gains both, and the
app's clipboard format takes version 2, each block followed by the two values as a payload writes them. Version 1
is still read, as blocks with neither.

## Under editing

`notebook-model`'s `Block` gains `sources` and `annotations`, checked with its spans. Every plan in
`notebook-editing` that builds a block's text builds these with it, by one set of rules, so no edit is a special
case. A patch puts whole blocks, so undo restores them with no rule of its own.

**The selection an edit leaves** is the one it left before this note, for every edit that existed before it:
sources and annotations move no caret. Each edit this note adds says its own, below.

For a replacement of the block's text from `start` to `end` by new text:

| What | Rule |
|---|---|
| A source | Loses what lies between `start` and `end`; the part after moves with its text. The new text has no source. |
| An alt, edit wholly inside its stretch | Stays, over what is left of its stretch and the new text; becomes resolved at the edit's time. An insert at the place of an alt with an empty stretch counts as inside it. |
| An alt, edit beside it | Stays as it is. An insert at either end of a stretch that holds text is beside it. |
| An alt, edit across an end of its stretch, or removing all of it together with text outside | Dropped. |
| A written date annotation, edit beside it | Stays. |
| A written date annotation, any other edit that meets it | Dropped; nothing is resolved. |

- **Back to the generation's text.** When an edit leaves an alt's text equal to reading 0, the stretch takes back
  the alt's source. Then an alt a correction made is dropped, and an alt the model offered stays resolved, since
  typing the model's word is a choice of it.
- **Split.** Each half keeps the sources and annotations that lie in it. An alt the split falls inside is dropped;
  one that ends or starts at the split goes to the half its text is in, and an alt with an empty stretch at the
  split goes to the first half.
- **Join.** Both sides keep theirs, the second side's moved by the first side's length. Two sources that then touch
  and run on are joined, by the canonical form.
- **A fragment** cut from part of a block keeps what lies wholly in the part and drops an alt or a date it cuts.
- **A second written date annotation.** A plan that would leave a note with two, such as a paste or a block moved
  into the note, drops the one arriving.
- **Copying a note** copies its blocks' sources and annotations, which name the same generations.
- **Plain text out.** Text for another app has neither.

### Corrections

The plan of a text edit takes one more input, whether corrections are made, which the interface model's alts mode
sets (#191). When it is clear, the table above is everything.

When it is set, an edit that changes or removes generated text outside every alt makes an alt:

1. The edited stretch is rounded out to whole words ("Whole words").
2. The alt is made only when, before the edit, the rounded stretch was covered by sources that name one generation
   and run on in it. Otherwise the edit is an ordinary one: there is no single stretch of the original to stand on.
3. The alt is resolved at the edit's time, flag 1 set, with that stretch of the generation as its source and its
   text as reading 0. Its stretch in the block is what the rounded stretch became.
4. An edit that only adds text makes none. Typing on inside the new alt follows the first table.

### Choosing a reading

Choosing a reading is an edit, `ChooseReading { block, alt's start, reading }`. The reading is one of the alt's
readings, by its number, or **the text as it stands**. A reading named by number whose text equals the stretch's
text is the text as it stands, so the two ways of naming it never differ.

- **The text as it stands is a choice of its own** because the text under an alt need be none of its readings: a
  person typed it, or a carried correction put it there, and that text is stored nowhere but in the block ("An
  alt"). #191 has a choice of the current reading of an auto-resolved alt make it resolved, and no number names
  that reading.
- **Choosing a reading that is not the text** makes the stretch's text the reading's, with the alt's own source
  over it when it is reading 0 and no source otherwise.

| The alt | The reading chosen | Afterwards |
|---|---|---|
| Unresolved | The text as it stands, which is reading 0 | Resolved at the edit's time. No correction. |
| Unresolved | Another reading | Resolved at the edit's time, with that reading as its text. A correction. |
| Resolved, its text reading 0 | The text as it stands | Unresolved, with no time |
| Resolved, its text not reading 0 | The text as it stands | Nothing changes: the edit gives no patch and is no undo step |
| Resolved | A reading that is not the text | Resolved at the edit's time, with that reading as its text. When it is reading 0, "Back to the generation's text" holds: an alt a correction made is dropped. |
| Auto-resolved | The text as it stands | Resolved at the edit's time, its text unchanged |
| Auto-resolved | A reading that is not the text | As for a resolved alt |

- **The fourth row narrows #191,** which says that choosing the current reading of a resolved alt again leaves it
  unresolved with its text unchanged. That holds when the text is the generation's. An alt left unresolved over
  any other text would break the rule that an unresolved alt's text is reading 0, which the merge repairs by
  resolving it again and which carrying a correction and counting instances both read. Reset (4.5) is the way
  back to unresolved there: it puts the generation's text back first.
- **It is a correction** when the text it leaves is not reading 0.
- **The selection it leaves** is the alt's stretch, from its start to its end as the edit left them. Where the
  stretch is empty, or the alt was dropped, it is a caret at the stretch's start. The fourth row leaves the
  selection as it was.
- **Reset and preselecting are not this edit.** 4.5's `ResetAlt` and the preselecting that 4.3's commit and 4.5's
  Preselect Obvious Alts share put a reading's text in by the second bullet above, and each sets a state of its
  own: unresolved, and auto-resolved.

### Whole words

A **word character** is a character Unicode counts as a letter or a digit (Rust's `char::is_alphanumeric`), or one
of `'`, `’`, `׳` and `״` with a letter or digit on each side. A stretch is **whole words** when the character
before its start and the character after its end are not word characters. Rounding a stretch out moves its start
back and its end forward over word characters.

- A hyphen is not a word character, so `well-known` is two words and a correction of `known` reaches `known` alone.
- The rule is `notebook-model`'s, with no layout library, so `notebook-editing` can use it. It runs on one device
  for one edit and no merge depends on it, so it may change with Unicode's tables.
- #181 calls the matching rule "subject to change once tried"; this is the first try.

### Carrying a correction

`CarryCorrection { block, alt's start }` is the edit behind Apply To All. The correction is the named alt: its
reading 0 is the text the model wrote and its text now is what it should read.

**Another instance** is a stretch of a block where all of these hold:

- the block's text there equals the correction's reading 0, byte for byte, so case matches;
- the stretch is whole words;
- it is covered by sources that name generations of the correction's run, so it is still as the model wrote it;
- it is outside every alt, or it is exactly the stretch of an alt that is unresolved or auto-resolved. An alt the
  person resolved is not touched.

Each instance takes the correction's text, loses its source there, and gets a resolved-by-the-app alt: its own alt
when it had one, else a new one with flag 1 set, made as a correction's is. All are auto-resolved at the edit's
time. Every changed block is in one patch, one undo step, and one save. The selection stays as it was: the
correction's own block is not changed, and no caret moves into a block the edit reached.

- **Finding them.** A storage read, `ReadRunBlocks { generation, phrase }`, gives the blocks of a run. It is asked
  by a generation's id, the one the correction's own source names, because an alt names its generation and not its
  run, and `apply` has no table to turn one into the other. It answers with the ids of every generation of that
  generation's run, and with the blocks `block_generations` names for those generations, joined to `block_search`
  for the phrase, reading 0, so that only blocks holding the words are read. A pure function of `notebook-editing`
  finds the instances in them. The same function gives #191 its count.
- **Why the generation ids come back with the blocks.** The read sees the file, and a block the person has just
  typed in is not saved yet. With the run's generation ids, the open library can lay its loaded blocks over the
  answer: every loaded block with a source or an alt in one of those generations stands in for the file's copy of
  it. 4.5's count does that with no save forced by a key. The edit itself is planned after a save, over the answer
  alone.
- **A generation that is not here** answers no generation ids and no blocks, so nothing is carried and the count is
  0, on every other device until 4.4.
- **The run's blocks are mostly not loaded.** The patch puts blocks of notes the open library does not hold; the
  library saves them and leaves them unloaded.
- 40 instances are 40 blocks in one push batch, which holds 400 (#181).

## Carrying a date part

`ResolveDatePart { block, part, value }` sets one part of a written date annotation to resolved. When the part is
the month or the year, the same edit carries it. A day is never carried: the next note's day is its own. The
selection stays as it was. Neither the edit nor the carry changes what the generation gave, bytes 14 to 18.

The carry is asked for the run the note's summary names. A note that names none, because its generation is not
here, has its part resolved and nothing carried.

### A run's notes in page order

The notes of a run are those `notes_of_run` gives. Each is placed by its first generated text: the source or alt
that set `generation_run_row` names a generation and a text offset in it; the page starts in `parsed` turn the
offset into a page; and the note's place is that page's order key, then the offset. A note whose page is not among
the transcription's pages comes last, by its generation's `created` and the offset.

The store answers `ReadRunDates(run)` with each note of the run in that order, hidden or not, together with the
block that holds its written date annotation, if any.

**The run's last note** is the last note in this order that is not deleted, hidden or not. The order is one query
of the store's, which `ReadRunDates` and every later read of a run's notes share: 4.3 continues a run from its
last note and reads that note for the next request's previous text.

### The carry

Walking the notes after the one resolved, in page order, with the value being carried:

1. A note with no written date annotation is passed over.
2. A note whose same part is shown or resolved ends the walk.
3. A note whose same part is guessed, or auto-resolved by an earlier carry, takes the value as auto-resolved.
4. Before a note takes the value, the value moves on when the date would otherwise be earlier than the date of the
   note before it in the walk: a carried year takes the next year when this note's month is earlier than that
   note's month, and a carried month takes the next month, and after December the first month, when this note's
   day is earlier than that note's day.

Notes before the one resolved are left alone, and no text changes. The blocks changed are one patch, one undo step.
`annotation_written_day` follows each block as it is saved, so the notes take their new places in the written
order.

The carry is a pure function in `notebook-editing` from the list `ReadRunDates` gave to the blocks to put, so its
tests are literal lists of dates.

## Merging between devices

Sources and annotations are part of a block's content. `notebook-merge` merges them after the block's text, with
the three texts and the two edits that the text rule already worked out (`docs/design/sync.md`, "A block's text").

**Sources: each character keeps the source of where it came from.** A character either side inserted keeps that
side's source or lack of one. A character of the base that neither side removed takes the three-way merge of its
source, the server's when both changed it. Then the records are put in canonical form.

**Annotations** have no ids, so the merge first says which annotation on each side is which annotation of the
base. A side's **descendant** of a base annotation is the annotation of the same kind on that side that meets where
the base annotation's stretch went under that side's edit; for a stretch the edit emptied, the one that touches
that place. An edit never makes two of one annotation, so there is at most one.

For each base annotation, with its descendant on each side or none:

| Part | Rule |
|---|---|
| Whether it is there, and its data | One plain field: the alt's flags, state, time, source and readings, or the date's states and values together with those the generation gave, with "dropped" as a value. Changed on one side, that side's; changed on both, the server's. |
| Its stretch | From the first to the last character of the merged text that the chosen side's descendant covers, base characters and inserted ones alike, plus what the other side inserted inside its own descendant. |

An annotation with no base annotation, one a side made, is kept over its side's characters unless it would overlap
one already placed, when the server's stays and this device's is dropped.

Then three repairs, each the same on every device:

- an unresolved alt whose text is not its reading 0 becomes resolved, at the later of the two copies' times, or at
  the note's modified time when neither has one;
- an alt whose text is its reading 0 gets its source back over the stretch;
- the records are put in canonical form, dropping the later of two written date annotations in the block.

**When the two texts overlap** and both are kept as two blocks, each block keeps its own side's sources and
annotations whole.

- **Why data is one field.** #181 decided it. A reading chosen on one device and another on the second have no
  merge that is both, and their texts overlap, so both blocks are kept anyway.
- Generated, beside the formats' tests: no text lost; a source or an annotation on text the other side did not
  touch is in the result; the result is canonical and keeps the rule sources keep; identical inputs give identical
  results; `merge(b, x, x) = x`, `merge(b, b, r) = r` and `merge(b, l, b) = l`.

## The library file

The version goes from 16, which the settings' tables left (#196), to the next with each ticket that changes a table,
by the rules of `docs/design/storage.md`, "Upgrading a file". The first step, `from_version_16.sql`, makes `blocks`
again with `sources` and `annotations`, and is version 17. What the steps must do:

- `blocks` and `notes` are made again with their new columns and their rows copied, since a column added by
  `ALTER TABLE` gives another schema text than a new file's. Every trigger and index on them is made again with
  them: the counts, the preview, the search index, the change queue's, and the note order's indexes with
  `hidden = 0`.
- An upgraded file queues nothing: every block copied has empty sources and annotations and the payload it had.
- The saved file of the version before each step, and the check that its schema is a new file's.

"Rebuilding" in `docs/design/storage.md` gains `block_generations` and the three columns of `notes`.

## Where the code lives

No crate is added and no layer changes.

| Crate | What it gains |
|---|---|
| `notebook-model` | The four ids; `Source`, `Annotation`, `Alt`, `Reading`, the written date annotation and its parts; a block's and a fragment block's sources and annotations with their canonical form; the parsed generation; whole words; the day of a written date annotation; the note order by the revised written |
| `notebook-editing` | The rules of "Under editing" in every plan; corrections; `ChooseReading`, `CarryCorrection`, `ResolveDatePart`; finding instances; the date carry; the clipboard format's version 2 |
| `notebook-store` | The tables, the bytes of both values and of `parsed`, the rebuildable values, the reads of a run's blocks and dates, switching the run that shows, the upgrade steps |
| `notebook-library` | Hidden notes leaving and joining the open notebook on a switch; saving a patch that puts blocks it has not loaded |
| `notebook-sync`, `notebook-merge` | Payload format 4 and its vectors; the merge of sources and annotations |

Reset (`ResetAlt`, `ResetDate`), the tick that resolves every guessed part of a date, Preselect Obvious Alts and
everything drawn are 4.5's, on these edits and values. The commit of a generation into notes, with the
preselecting it does, is 4.3's.

## In scripts

`docs/design/scripts.md` gains these with the tickets named below. A script writes sources and annotations as
literal words, and an expectation compares them as literals.

**A block line** (`docs/design/scripts.md`, "A library written in the script") gains, after its spans, its sources
in order and then its annotations in order. No comma is used inside a block, since a comma parts the blocks of
`expect note <n> blocks`.

| Words | Meaning |
|---|---|
| `source <start> to <end> generation <g> at <offset>` | A source over that stretch of the block, in UTF-8 bytes, naming generation `g` from that text offset in the generation's text |
| `alt <start> to <end> <state> generation <g> <start> to <end> reading "<text>" <confidence> ...` | An alt over that stretch of the block, with its own source, the stretch of generation `g` it stands on, and its readings in order, reading 0 first. A reading with no confidence is written with no number. `correction` before the state sets flag 1. |
| `<state>` of an alt | `unresolved`, `resolved at <yyyy-mm-dd> <hh:mm:ss.mmm>` or `auto-resolved at <yyyy-mm-dd> <hh:mm:ss.mmm>`, in UTC |
| `date <start> to <end> month <part> day <part> year <part>` | A written date annotation over that stretch, its parts in the order the app writes a date in |
| `<part>` of a date | `shown <value>`, `guessed <value>`, `resolved <value>` or `auto-resolved <value>`, with `none` for a guessed part with no value. A resolved or auto-resolved part is followed by what the generation gave: `given shown <value>` or `given guessed <value>`. A shown or guessed part is as the generation gave it and is written with no `given`. |

`generation <g>` is the script's generation numbered `g`, from 1, whose id is fixed as every id of a written
library is. A number that no scene line makes a generation for names a generation that is not here, which is what
a script about a device without generations writes.

The worked block:

```
note
  body "June 17th: the quick fox" source 0 to 24 generation 1 at 0 date 0 to 9 month shown 6 day shown 17 year guessed 2024 alt 15 to 20 unresolved generation 1 15 to 20 reading "quick" reading "quiet" 87 reading "quirk" 10
```

and what a script expects after the two edits of "A worked block", each taken alone:

```
expect note 1 blocks body "June 17th: the quiet fox" source 0 to 15 generation 1 at 0 source 20 to 24 generation 1 at 20 date 0 to 9 month shown 6 day shown 17 year guessed 2024 alt 15 to 20 resolved at 2026-11-23 00:00:00.000 generation 1 15 to 20 reading "quick" reading "quiet" 87 reading "quirk" 10
expect note 1 blocks body "June 17th: the quick fox" source 0 to 24 generation 1 at 0 date 0 to 9 month shown 6 day shown 17 year resolved 2025 given guessed 2024 alt 15 to 20 unresolved generation 1 15 to 20 reading "quick" reading "quiet" 87 reading "quirk" 10
```

- `expect note <n> blocks` writes a block's sources and annotations whenever it holds any, so a block that gained
  or lost one fails the step. A block with neither is written as it is today, and no script written before
  changes.
- The scene refuses a block line that is not in canonical form, saying which rule it breaks.

**A transcription written in the script.** These scene lines make the rows 4.3 will make by transcribing, through
the store's own inserts:

| Line | Meaning |
|---|---|
| `transcription pages <n>` | Starts a transcription of the notebook being written, with `n` pages in order. Its time and ids are fixed. |
| `generation run` | Starts a run of the transcription above. A transcription shows its first run. |
| `generation pages <a> to <b> starting at <offset> <offset> ...`, then block lines | A generation of the run above that read those pages, in order, numbered in the order the script writes them. The block lines under it are its parsed blocks, written as a block is with no sources, each alt naming this generation and its own stretch. `starts note` before a block's kind sets flag 1 and `joins` sets flag 4. The offsets are its page starts, one for each page. |
| `notes of generation <g>` | Makes, in the note order's place for them, the notes the generation's parsed blocks give with nothing before them: a note at the first block and at each block that starts a note, every block with its annotations and one source over its whole text. Notes of a run that is not showing are hidden. |

| Step | Meaning |
|---|---|
| `show generation run <n>` | The edit of "Switching which run shows", for the script's run numbered `n`, as one undo step. Only the test host takes it, until 4.6 draws the menu that asks for it. |

- A script that needs a block as an edit left it, such as a resolved alt, either reaches it by its steps or writes
  the note's blocks itself with `note` lines beside the `generation` lines. The scene refuses a block whose text
  over a source differs from the generation's text there, when the generation is one the script makes.
- On the script driver the scene lines and block lines mean what they mean on the test host: both write the
  library file before the app launches.

## What 4.2 builds from this

Each row is a ticket: a vertical slice, built test first, that leaves `livetree task verify` passing.

| Ticket | What it takes from this note | Blocked by |
|---|---|---|
| 1. Sources and annotations in a block, saved and read back | The model values and canonical form, both columns, their bytes with the worked block as a literal (`sources` 28 bytes, the date 19, the alt 60, `annotations` 79), the upgrade step for `blocks` | |
| 2. They survive editing | "Under editing" without corrections, the fragment and clipboard version 2, copying a note; the block line of "In scripts"; scripts on the test host for each row of the table and for undo | 1 |
| 3. They sync and merge | Payload format 4 with its 170-byte vector, a dash in it, formats 1 and 2 kept for a block with neither, an older format held; "Merging between devices" with its generated tests; a two-device script | 1 |
| 4. Transcriptions, runs, generations and pages | The five tables, `parsed` with its three flags, the generation's text, a generation written once, `block_generations` kept by the put of a block; the scene lines of "In scripts" | 1 |
| 5. Runs that show and hide notes | `generation_run_row`, `hidden`, both kept by the put of a block, the run in a note's summary, every read of a notebook, switching the run as an edit with undo and as a script's step | 4 |
| 6. The written day from the annotation | `annotation_written_day`, `written_day`, the note order in the store and the model, the info sidebar's day falling back to it | 1 |
| 7. Corrections and choosing a reading | "Corrections", "Whole words", "Choosing a reading" with each row of its table and the selection it leaves, back to the generation's text | 2 |
| 8. Carrying a correction | Instances, `CarryCorrection`, `ReadRunBlocks` asked by a generation and answering the run's generation ids, a patch over unloaded blocks | 4, 7 |
| 9. Carrying a date part | `ReadRunDates`, page order as one query and the run's last note, the carry, what the generation gave left as it was | 4, 6 |
| 10. Converting the Swift transcriptions (#184) | Everything above; on the `swift-library-import` branch | 3, 5, 8, 9 |

Until 4.3 exists, tickets 4, 5, 8 and 9 make their transcriptions through `notebook-test-support`: a literal
transcription, run and generation written by the store's own inserts.

**What each ticket measures**, on the large generated library with a generated transcription of 180 pages beside
it: saving three typed blocks stays within its 5 ms budget with the new columns (1); every read of a notebook in
order costs what it did (5, 6); finding the instances of one word in a run of 2,000 blocks, and the walk of
`ReadRunDates` over 200 notes, each with its time stated in `docs/design/storage.md` (8, 9).

**Rows this note adds to `docs/not-yet.md`**, each by the ticket that leaves the thing out:

| Row | Ticket |
|---|---|
| A note of a run that is not showing shows on a device that has no generation for it, until 4.4 | 5 |
| A reading the person typed is gone once another reading is chosen, but for undo | 7 |
| A correction whose words span two generations, or typed text, is an ordinary edit and makes no alt | 7 |
| Whole words by letters and digits alone: no hyphenated words, no languages written without spaces | 7 |
| A transcription is never deleted until 4.4 | 4 |

`docs/architecture.md`, "Storage", gains the tables with ticket 4, and `docs/design/storage.md` and
`docs/design/sync.md` each gain a pointer to this note with the ticket that changes what they describe.
