# Transcriptions across devices

How a transcription, its generation runs, its generations and its pages, with their photos, reach every device of a
library: the four new kinds of record and how each merges, the sealed photo and the blob that carries it, what the
Worker gains, uploading within the free plan and fetching on demand, the generation run claim, hidden notes on a
device that did not make them, deleting a transcription for good, and the tests. It is the design note Phase 4.4's
spec asks for (#188), written before any of its code.

The owner's decisions of 22 November 2026 govern it and are in the spec; this note does not repeat their reasons.
It settles what the spec leaves to design and what it lists as assumed, and says where it departs from the spec's
wording. The words are `GLOSSARY.md`'s, under "Sync" and "Transcription".

The design is fresh (ADR 0001). The Solid rewrite's Worker and client (`~/code/notebook`, `origin/rewrite/solid`)
were read for what Phase 3 cut (`docs/research/photo-storage-free-plan.md`, section 5, on the branch
`research/photo-storage-free-plan`); where this note agrees with them, the reason given here is the reason.

**What it stands on.** `docs/design/sync.md` as Phase 3 built it: records, payloads, the envelope, rounds, the
change queue, file parts and part work, the remote change, the sync contract, the Worker and the contract
scenarios. `docs/design/generated-text.md` (4.2): the five tables, `parsed`, sources, `block_generations` and the
rebuildable `hidden`. `docs/design/transcribing.md` (4.3): photos as files, waiting pages, a run's columns and
states, `RunQueue`, the progress strip and the storage requests. Both were amended, before any of their code, to
hold what this note asked of them ("What the other notes hold for this one"), so this note describes only what
4.4 builds on top of them. `docs/design/settings.md` (4.1): content kind 3 and the choices a run starts with. The
first build ticket checks each against the code on `main` and corrects this note where they differ.

**What it leaves to later notes.** The transcription viewer, the info sidebar's transcription row and its menu
(4.6, #193), which use the reads and the fetches below; the alt popover and review (4.5, #191), which need nothing
of this note.

**Decision records.** ADR 0018 says photo storage returns with transcription, and this note is that return. ADR
0017 holds: a photo is sealed on the device, and the server learns only that a library has photos, how many and
how large. ADR 0019 holds: the app meets all of this through the sync contract, which gains four messages. ADR
0008 holds: no thread and no runtime is added.

## Words this note uses

These are for how the code is built, and stay out of the glossary.

- **The four kinds**: the records of a transcription, a generation run, a generation and a photo transcription
  page. As in 4.3's note, "run" and "page" here are the generation run and the photo transcription page.
- **A transcription's records**: its own record and every run, generation and page of it.
- **Blob**: bytes the server keeps outside its records, under a key, named by at most a record. The Worker's word.
- **Sealed photo**: a page photo as it travels and as the server keeps it: its segments, each in an envelope.
- **Points into**: a block points into a transcription when `block_generations` holds a row for it and a generation
  of that transcription.
- **Quiet**: a generation run claim with no new generation for 10 minutes.
- **Agreed**: the server and this device hold the same copy of a record, as of a round that reached the server.

## The decisions in one table

| Question the spec left | Answer | Where |
|---|---|---|
| The names and kinds of the four records | `transcription.<id>`, `run.<id>`, `generation.<id>`, `page.<id>`; record kinds 4 to 7 | "Records" |
| Which rows are records | A transcription with a run, its runs and generations, and each page that does not wait and has a photo | "What syncs" |
| How which run shows is held | `transcriptions.showing_run_id`, an id, which 4.2's note holds from the start | "Tables" |
| How the claim is held | `generation_runs.claim_id`, 16 random bytes made with each claim, beside `active_since`; and `claimed_here`, which stays on the device. 4.3's note holds both from the start | "The generation run claim" |
| How a device knows the Worker accepted its claim | The sync contract's `AgreeOn` and `AgreedOn` | "Agreeing on a record" |
| Where the photo's digest lives | In the page's payload and the engine's `sync_photos`, never in storage's tables | "The page" |
| The photo segment layout | 1 MiB segments, each an envelope under the `photo` subkey, with the record name, the index and a final flag as associated data | "The sealed photo" |
| The blob's key | 16 random bytes for each upload, never reused | "Uploading" |
| Where a fetched photo is kept | `<page id>.jpg` in the transcription's folder, the file 4.3 writes on the device that took it | "Fetching" |
| What the Worker gains | Solid's blobs as they were, with a photo quota of its own, a blob limit of one sealed page photo, and a library made before them upgraded | "The Worker" |
| How a device without the generations learns which notes are hidden | It gets the generations: they are pushed before the notes they made | "Hidden notes" |
| Where deleting for good is decided | In storage, by one rule: a transcription's records leave only when no block points into it | "Deleting for good" |

## What syncs

| Syncs | Stays on the device |
|---|---|
| A transcription that has a run: notebook, created, which run shows | A transcription that is not started |
| A generation run: transcription, created, its state with the claim, its options | `claimed_here`; `page_crops` |
| A generation, written once | |
| A page that does not wait and has a photo: transcription, order key, added, the photo's size and digest, with the sealed photo as its blob | A waiting page; a page with no photo yet; the original and the cropped photo |

**Storage says which rows are records.** `PartTransaction::read_content` answers a transcription with no run, a
waiting page and a page whose `photo_bytes` is null as it answers a row that is not there. So the engine needs no
rule of its own for "not started":

- Start clears `waiting` and makes the run in one transaction (4.3), whose triggers queue the transcription, the
  run and each page.
- A row that stops being a record is deleted on the server by the rule the engine already has for a queued row
  that is gone. That happens in one place: Cancel of a run with no generation removes the run and makes the
  pages wait again, and deletes a transcription left with no run and no page (4.3's `RemoveRun`).
- A page the conversion of #184 made has no photo until "The converted library's photos" gives it one, and is
  queued by the update that does.

## Records

### Names and kinds

| Kind | Record name | Server's `kind` | Record kind, content kind |
|---|---|---|---|
| Transcription | `transcription.<id>` | `transcription` | 4 |
| Generation run | `run.<id>` | `run` | 5 |
| Generation | `generation.<id>` | `generation` | 6 |
| Photo transcription page | `page.<id>` | `page` | 7 |

The numbers are fixed forever and follow 4.1's 3, the library's settings. The names keep Phase 3's form, a kind
and the id as a UUID, and the kind in a name is the server's kind.

- **`run` and `page`, where the glossary says generation run and photo transcription page.** The spec's table has
  these four kinds. The server's kind holds at most 16 characters of `a-z0-9`, which `transcriptionpage` passes by
  one, and a name whose first part is not its kind would make the engine's mapping two rules. A record name stands
  beside an id in a request or a log, where only a generation run is a run and only a photo transcription page is a
  page.
- **No parent**, as in Phase 3. Each payload names what it belongs to.

### Payloads

Every rule of `docs/design/sync.md`, "Payloads", holds: byte 0 is the format, numbers are little-endian, an id is
its 16 bytes, text has a 32-bit length before it, an optional field has a bit in a flags byte, and nothing follows
the last field. All four are format `01`. The literals below were computed with Python's `cryptography` from these
rules, in a script that first reproduced the sealing root, the payload subkey and the sealed block of the sync
note.

Ids in the literals are `0190a4b2-6c00-7000-8000-0000000000NN`, written as `…NN`: notebook `…03`, generation `…10`,
transcription `…20`, run `…30`, claim `…40`, pages `…50` and `…51`. `T` is 1,795,392,000,000, 23 November 2026 at
00:00 UTC.

#### The transcription

| Bytes | Field |
|---|---|
| 0 | format, `01` |
| 1–8 | created |
| 9 | flags: 1 a notebook is named, 2 a run shows |
| next 16, if flag 1 | the notebook's id |
| next 16, if flag 2 | the showing run's id |

Transcription `…20` in notebook `…03`, created at `T`, showing run `…30`, is 42 bytes:
`01 00d0b305a2010000 03 0190a4b26c0070008000000000000003 0190a4b26c0070008000000000000030`.

- **The showing run is named by id** and may name a run that is not here yet, since a run waits for its
  transcription and cannot arrive first ("Tables").
- **No notebook** is a transcription whose notebook was deleted (4.2).

#### The generation run

| Bytes | Field |
|---|---|
| 0 | format, `01` |
| 1–16 | the transcription's id |
| 17–24 | created |
| 25 | state: 0 active, 1 paused, 2 finished |
| next 16, 8, if active | the claim: `claim_id`, then `active_since` |
| next 1, 1, if paused | `pause_reason`; flags: 1 a detail follows, 2 a time follows |
| next 4 and the text, if flag 1 | `pause_detail` |
| next 8, if flag 2 | `pause_until` |
| next 1 | pages a request, 1 to 64 |
| next 1 | flags: 1 split into notes, 2 crop pages, 4 resolve confident alts |
| next, three texts | provider, model, thinking |

Run `…30` of transcription `…20`, created at `T`, active since a minute later under claim `…40`, 8 pages a request,
split into notes, on `anthropic`, `claude-sonnet-5-5`, `medium`, is 96 bytes:

```
01 0190a4b26c0070008000000000000020 00d0b305a2010000
00 0190a4b26c0070008000000000000040 60bab405a2010000
08 01 09000000 616e7468726f706963 11000000 636c617564652d736f6e6e65742d352d35 06000000 6d656469756d
```

The same run paused by a rate limit (reason 8) with the detail `rate_limit_error: slow down` until `T` + 100 s is
113 bytes, the second line becoming
`01 08 03 1b000000 726174655f6c696d69745f6572726f723a20736c6f7720646f776e a056b505a2010000`. Finished, it is 72
bytes, the second line `02` alone.

- **A state other than 0 to 2, a pause reason of 0, or a provider, model or thinking that is not valid UTF-8** is
  unreadable. A pause reason this build does not know is kept and shown as 4.3's Provider failed.
- **`claimed_here` is not in it.** It is this device's own knowledge ("The generation run claim").

#### The generation

| Bytes | Field |
|---|---|
| 0 | format, `01` |
| 1–16 | the run's id |
| 17–24 | created |
| 25 | flags: 1 a context page, 2 `request_milliseconds`, 4 `tokens_in`, 8 `tokens_out`, 16 `tokens_thinking`, 32 `cost_microdollars` |
| next 16, if flag 1 | the context page's id |
| next 8 for each of flags 2 to 32, in that order | the number, signed |
| next 2 | how many pages, at least 1 |
| each 16 | a page's id, in the order sent: the rows of `generation_pages` by `place` |
| next, five texts | provider, model, thinking, `prompt`, `raw_text` |
| next 4, then the bytes | `parsed`, as storage holds it |

Generation `…10` of run `…30`, made two minutes after `T`, is 4.3's literal continuation of one page: context page
`…50`, page `…51`, 12.4 s, 4,210 tokens in, 1,830 out and 950 thinking, 36,220 millionths of a dollar. With the
prompt `Continue from: went out.`, two line feeds and `Transcribe the supplied images into one markdown response.`,
it is 453 bytes:

```
01 0190a4b26c0070008000000000000030 c0a4b505a2010000 3f 0190a4b26c0070008000000000000050
7030000000000000 7210000000000000 2607000000000000 b603000000000000 7c8d000000000000
0100 0190a4b26c0070008000000000000051
09000000 616e7468726f706963
11000000 636c617564652d736f6e6e65742d352d35
06000000 6d656469756d
54000000 436f6e74696e75652066726f6d3a2077656e74206f75742e0a0a5472616e7363726962652074686520737570706c696564
         20696d6167657320696e746f206f6e65206d61726b646f776e20726573706f6e73652e
72000000 3c212d2d20696d6167652031202d2d3e206275742049207761736e2774207375726520617420616c6c2e0a0a3c212d2d20
         6e657720656e747279202d2d3e0a5b362f31393a5d28232022646174652d7772697474656e3a2030362f31392f323032363f
         222920536177206d6f746865722e0a
63000000 0102000000040000190000006275742049207761736e2774207375726520617420616c6c2e0000000000000000010000
         11000000362f31393a20536177206d6f746865722e000000000e000000000000000500000002101306ea07010000000000
         0000
```

- **`parsed` travels as bytes** and is not decoded to accept the record: a generation whose `parsed` is of a
  higher format is kept and treated as one that is not here (4.2), on the device that pulled it as on the one
  that made it.
- **It stays under the record limit by 4.3's rule at the commit.** The spec assumes a generation fits in a record
  of 1 MiB. The fixed fields, 64 pages and the three short texts are under 2,000 bytes, so a generation whose
  `prompt`, `raw_text` and `parsed` together are at most 1,000,000 bytes always fits. 4.3's `plan_commit` gives
  `GenerationTooLarge` for a larger one, and the run pauses as Unreadable with the detail `the reply is too long`
  (4.3, "From a generation to notes"), so no commit makes one. Only the conversion of #184 can have made a larger
  generation, since it writes its rows without a commit. Such a generation is not pushed, by Phase 3's row in
  `docs/not-yet.md` on a record over 1 MiB.

#### The page

| Bytes | Field |
|---|---|
| 0 | format, `01` |
| 1–16 | the transcription's id |
| 17–18 | order key length `k`, 16-bit |
| next `k` | the order key |
| next 8 | added |
| next 4 | the page photo's size in bytes, 1 to 5,242,880 |
| next 2, 2 | its width and height in pixels, each 1 to 2,576 |
| next 32 | the SHA-256 of the page photo's bytes |

Page `…51` of transcription `…20` at the order key `80`, added at `T`, whose photo is 4.3's literal of four bytes,
`ffd8ffd9`, given as 1 by 1, is 68 bytes:
`01 0190a4b26c0070008000000000000020 0100 80 00d0b305a2010000 04000000 0100 0100`
`32461d5bd1773012acef0ba15636752949bd7c2ce50f9172159d9f56cf0dd9af`.

- **The digest is the engine's, not storage's.** Nothing in the app reads it; it is what a device checks a fetched
  photo against, as an envelope's tag is. The engine works it out when it reads the photo to seal it, keeps it in
  `sync_photos`, and builds the page's payload from the row and that digest. So no hash library reaches
  `notebook-store` or a host, `transcription_pages` gains no column, and 4.3's `PreparePhoto` and `SetPagePhoto`
  stand as written. 4.3's note says the same of its table: the digest is not a column there.
- **A page's record always names a blob.** A pulled page whose record names none is held as one that cannot be
  read.

### What a record waits for

On arrival a record is held, with `sync_held`'s reason 3, until what it names is here: a transcription for the
notebook it names, a run and a page for their transcription, a generation for its run. Reason 3 now reads "waits
for the record it names". Each is tried again when that record arrives.

- **A block never waits for a generation** (#188). It is written at once, and 4.2's rule for a source whose
  generation is not here applies until the generation arrives.
- **A transcription never waits for its showing run**, and a generation never waits for a page it names.
- **A photo holds nothing back.** A page's record is written without its photo, which is fetched when something
  draws or sends it ("Fetching").

### Pushing them

Phase 3's batch gains the four kinds. Saves go notebooks, transcriptions, runs, pages, generations, notes, then
blocks, so that another device meets each record before what names it, and a generation before the blocks whose
sources name it ("Hidden notes"). A page is left out of a batch until its blob is stored ("Uploading"). Deletions
of a transcription's records go after those of blocks, in the order pages, generations, runs, transcription
("Deleting for good").

## Tables

### The library file

One upgrade step, by the rules of `docs/design/storage.md`, "Upgrading a file"; it takes the next library file
version after 4.3's. It makes one table again and no other: the tables of the four kinds are 4.2's and 4.3's as
those notes have them, and 4.4 changes no column of them. The SQL below, the step and every query in this note
were run on SQLite 3.46.1 against the tables of 4.2's and 4.3's notes: the upgraded file's `sqlite_schema` is a
new file's, and `foreign_key_check` and `integrity_check` pass.

```sql
CREATE TABLE unsynced_changes (
    content_kind INTEGER NOT NULL CHECK (content_kind BETWEEN 0 AND 7),
    id BLOB NOT NULL CHECK (length(id) = 16),
    change_number INTEGER NOT NULL,
    PRIMARY KEY (content_kind, id)
) STRICT, WITHOUT ROWID;

CREATE UNIQUE INDEX unsynced_changes_in_order ON unsynced_changes (change_number);
```

`unsynced_changes` is made again for content kinds 4 to 7. What the earlier steps made, and what 4.4 reads of it:

| Table, column | Made by | What 4.4 uses it for |
|---|---|---|
| `transcriptions.showing_run_id` | 4.2 | The run that shows, by id, with a length check and no foreign key. A transcription arrives before its runs, so the field must be able to name a run that is not here, and the payload must be rebuilt from the row byte for byte whether or not it is. A row number could do neither |
| `generation_runs.claim_id` | 4.3 | The generation run claim: present exactly while the run is active, with `active_since` as its time. It is in the run's payload |
| `generation_runs.claimed_here` | 4.3 | 1 while this device holds the claim. It is never sent and never queued |
| `generation_runs_claimed_here` | 4.3 | The runs this device is sending or keeping in turn, and the ones to pause when the file opens |

- **A showing run that is not here yet.** `hidden` (4.2) compares a note's run's id with `showing_run_id`. While
  the run it names is not here no note can be known to belong to it, so every note of the transcription that has
  a run is hidden, which is right: each belongs to a run that does not show. Until 4.4 no row holds such an id.
- **`claimed_here` and the claim are apart** so that a library file copied to another device, or pulled from
  another device, never makes a device think it is running something. Until 4.4 `claimed_here` is 1 exactly while
  the run is active and nothing reads `claim_id` (4.3). What each means from here on is under "The generation run
  claim".

**Eleven triggers queue the four kinds**, an insert and a delete for each and an update for all but generations,
which are never updated, named as Phase 3's are: `transcription_change_queued_on_insert`,
`generation_run_change_queued_on_update`, `generation_change_queued_on_delete`, `page_change_queued_on_insert` and
so on. Each update trigger names the content columns and compares them:

```sql
CREATE TRIGGER transcription_change_queued_on_update AFTER UPDATE OF notebook_row, created, showing_run_id
        ON transcriptions
    WHEN OLD.notebook_row IS NOT NEW.notebook_row OR OLD.created IS NOT NEW.created
        OR OLD.showing_run_id IS NOT NEW.showing_run_id BEGIN
    INSERT INTO unsynced_changes (content_kind, id, change_number)
        VALUES (4, NEW.id, (SELECT next_change_number FROM unsynced_change_numbers))
        ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number;
    UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1;
END;
```

A run's update trigger names every column but `run_row`, `id` and `claimed_here`; a page's names
`transcription_row`, `order_key`, `added`, `waiting` and the three photo columns. Rows that cascade from a deleted
transcription queue through their own delete triggers.

**What the step does**, in the one transaction of an upgrade:

1. Makes `unsynced_changes` again and copies its rows. No row of a transcription, a run, a generation or a page
   is written: an active run stays active under the claim 4.3 gave it, and the open after the step pauses it as
   it pauses every run claimed here (4.3), which the run's update trigger queues.
2. **Queues what the file already holds**: each transcription with a run, each run, each generation, and each page
   that does not wait and has a photo, in that order, with the next change numbers. Phase 3's step queued nothing
   because joining queues everything; this device has joined already, and these rows have never been sent.

```sql
INSERT INTO unsynced_changes (content_kind, id, change_number)
    SELECT content_kind, id, (SELECT next_change_number FROM unsynced_change_numbers) - 1
        + row_number() OVER (ORDER BY content_kind, row)
    FROM (
        SELECT 4 AS content_kind, t.id, t.transcription_row AS row FROM transcriptions t
            WHERE EXISTS (SELECT 1 FROM generation_runs r WHERE r.transcription_row = t.transcription_row)
        UNION ALL SELECT 5, id, run_row FROM generation_runs
        UNION ALL SELECT 6, id, generation_row FROM generations
        UNION ALL SELECT 7, id, page_row FROM transcription_pages WHERE waiting = 0 AND photo_bytes IS NOT NULL);
UPDATE unsynced_change_numbers
    SET next_change_number = (SELECT coalesce(max(change_number), 0) + 1 FROM unsynced_changes)
    WHERE next_change_number <= (SELECT coalesce(max(change_number), 0) FROM unsynced_changes);
```

3. Makes the eleven triggers.

The saved file of the version before holds a transcription with a finished run and an active one, a generation, a
page with a photo, one without and a waiting page, and the test asserts the queue's rows as literals: for that
file, content kinds 4, 5, 5, 6 and 7 with the five numbers after the last one given.

`Content`, `ContentId` and `StoredContent` gain the four kinds, and `queue_everything` queues them after notebooks
and before notes, parents first. "Rebuilding" in `docs/design/storage.md` gains nothing: nothing here is worked
out from blocks.

### The engine's file part

The part `sync` gains these tables, each by a step of the ticket that first needs it (4, 5 and 7):

```sql
CREATE TABLE sync_records (
    record_kind INTEGER NOT NULL CHECK (record_kind BETWEEN 0 AND 7),
    id BLOB NOT NULL CHECK (length(id) = 16),
    version INTEGER,
    base BLOB NOT NULL,
    unconfirmed INTEGER NOT NULL DEFAULT 0 CHECK (unconfirmed IN (0, 1)),
    PRIMARY KEY (record_kind, id)
) STRICT, WITHOUT ROWID;

CREATE TABLE sync_photos (
    page_id BLOB PRIMARY KEY CHECK (length(page_id) = 16),
    digest BLOB NOT NULL CHECK (length(digest) = 32),
    blob_key TEXT NOT NULL CHECK (length(blob_key) = 22),
    sealed_bytes INTEGER NOT NULL CHECK (sealed_bytes BETWEEN 30 AND 5243025),
    stored INTEGER NOT NULL CHECK (stored IN (0, 1))
) STRICT, WITHOUT ROWID;

CREATE TABLE sync_photo_uploads (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    day INTEGER NOT NULL DEFAULT 0,
    uploads INTEGER NOT NULL DEFAULT 0
) STRICT;
INSERT INTO sync_photo_uploads (only_row) VALUES (1);
```

`sync_records` is made again with its rows copied, as the step for 4.1's kind 3 makes it.

| Table, column | Why |
|---|---|
| `sync_photos` | One row for each page whose photo the engine has sealed or has pulled the record of |
| `digest` | The SHA-256 of the page photo, which the page's payload carries and a fetch is checked against |
| `blob_key` | The key the sealed photo was sent under, or the key the pulled record names, as the Worker writes it: 22 characters |
| `sealed_bytes` | The sealed photo's size, which a fetch is checked against before it is opened |
| `stored` | 0 from before the upload is sent until the server answers it; 1 once it has, or when the row came from a pulled record |
| `sync_photo_uploads` | How many photos this device has sent on `day`, a day in UTC ("Pacing") |

Like the part's other tables, these are rebuildable from the server but for a `stored` of 0, which costs one
upload if lost.

## Merging

Each rule is a pure function in `notebook-merge`, with the generated tests Phase 3 gives a plain field:
`merge(b, x, x) = x`, `merge(b, b, r) = r`, `merge(b, l, b) = l`, and both changed gives the server's.

| Record | Rule |
|---|---|
| Transcription | The notebook, created and the showing run are three plain fields |
| Generation run | Its transcription and created never change. **Everything else is one plain field**: the state with its claim or its pause, and the options |
| Generation | Written once. A device that holds a generation keeps its own row whatever arrives under that id, and never sends it again once the server has one |
| Page | Its place, which is its transcription and its order key together, is a plain field. Everything else is written once, as a generation is |

- **Why a run is one field.** Start, Continue, Pause and a finish each write the state and may write the options
  with it (4.3), and the claim is only safe if a device that loses it loses all of it: a merge that kept one
  device's claim and the other's options, or one's pause and the other's claim, would leave a run that nobody
  wrote. One field means the copy the server accepted first is the run, whole.
- **Which run shows is a plain field**, as the spec says: when both sides switched, the server's copy wins.
- **A shared order key among a transcription's pages** is settled by Phase 3's rule for blocks, in the same
  function: the page with the smaller id keeps the key and the other gets `between(the key, the next key in the
  transcription)`, as an item that stays queued. That is the one way a page's record changes after it is made.
- **A generation that differs from the one here** can only come from a fault, since ids are random and the bytes
  are canonical. Keeping the row keeps 4.2's promise that a generation never changes on a device; the server's
  copy is recorded as agreed so that nothing is pushed over it.

## Photos

### The sealed photo

The **photo subkey** is HKDF with SHA-256 from the sealing root, salt `notebook/v1`, info `photo`: the name
`docs/design/sync.md` reserves. For the library id `00 01 … 0f` and the library key `10 11 … 1f` it is
`42bd9f829e7f9e4d67894833d4e720fea1ad901f74c11a7d8b5d2518f0c09fef`.

A page photo is cut into **segments** of 1,048,576 bytes, the last one whatever is left, at least one byte. Each
segment is an envelope as every sealed value is: `01 ‖ nonce (12 bytes) ‖ AES-256-GCM ciphertext ‖ tag (16
bytes)`. The sealed photo is the sealed segments one after the other, with nothing between and nothing before.

| | |
|---|---|
| Key | the photo subkey |
| Nonce | 12 random bytes for each segment, passed in by the caller |
| Associated data | the page's record name in UTF-8 (41 bytes), then the segment's index as 4 bytes, little-endian, from 0, then one byte: `01` for the last segment and `00` for every other |
| Sealed size | the photo's size and 29 bytes for each segment: at most 5,243,025 for a photo of 5 MiB in 5 segments |

- **The name, the index and the final flag are bound in**, so the server cannot give one page another page's
  photo, drop, repeat or reorder segments, or cut a photo short: each fails to open.
- **Segments, not one envelope,** so that a later host can open a photo as it arrives and no single seal covers
  more than 1 MiB. A page photo is at most 5 segments.
- **Little-endian**, as every number in a payload is. Solid's index was big-endian with a zero byte before it;
  nothing reads this but this client.
- **A sealed photo whose size is not its photo's size and 29 a segment** is refused before anything is opened.
  With `n` the size the page's record gives, the sealed size must be `n + 29 × ceil(n / 1,048,576)`.

**Vectors.** For the keys above and the name `page.0190a4b2-6c00-7000-8000-000000000051`:

| Value | Bytes |
|---|---|
| The associated data of segment 0 of a one-segment photo, 46 bytes | `706167652e30313930613462322d366330302d373030302d383030302d303030303030303030303531 00000000 01` |
| The photo `ffd8ffd9` sealed with the nonce `07` × 12, 33 bytes | `01070707070707070707070707 3b1e9d0f 53eafea40034297610608c9766036a1c` |
| Its digest | `32461d5bd1773012acef0ba15636752949bd7c2ce50f9172159d9f56cf0dd9af` |
| A photo of 1,048,577 bytes, byte `i` being `i mod 251`: its digest | `5769f52bc3eef28afa39c6fc68cadb7d0bd69812ae3a3d71452f519ec3c7aa56` |
| That photo sealed with the nonces `07` × 12 and `08` × 12: 1,048,635 bytes, whose SHA-256 is | `6268a8385bbd30a8e0a500378facb8bcc54eea2778e8c5bd83cc8bf29733d8c2` |
| Its second segment, 30 bytes | `01080808080808080808080808 01 da44a432c3262788dc1d452a21e015b3` |
| The page's payload above sealed as a record with the nonce `07` × 12, 97 bytes | `01070707070707070707070707092d78d17bf09cee5086ce429a6b320514d44b2c333e06ee7cc9fea40ccaf5c3db3b796641be3fe94c4632204297048ffaa5321aeea0dd5d6b960ae974a31394d62f237009094809afae707caf70e3724c4f6e18` |

`sync-protocol` owns sealing and opening a photo, beside the envelope, and its tests hold these and: a flipped
byte, another page's name, a segment moved, the last segment dropped, a final flag on a segment that is not last,
and a sealed size that does not fit its photo, all refused.

### Blobs on the wire

The Worker's two routes come back, and three bodies change. Bytes in JSON are unpadded base64url, as before.

| Request | Body | Reply |
|---|---|---|
| `PUT /lib/:id/blob/:key` | the sealed photo, as it is, with `Content-Length` | `{key, bytes}` |
| `GET /lib/:id/blob/:key` | | the sealed photo, as it is, with `Content-Length` |
| `POST /lib/:id/push` | a save may carry `blob`, a key | a result may be `{status: "failed", name, reason: "missingBlob"}` |
| `POST /lib/:id/pull`, `…/records` | | a record may carry `blob: {key, bytes}` |

- **A blob key** is 16 bytes in unpadded base64url, 22 characters. `a0 a1 … af` is `oKGio6SlpqeoqaqrrK2urw`.
- **Refusals** gain `blobExists` (409), for a `PUT` under a key the library already has. A `PUT` with no
  `Content-Length`, or one over 5,243,025, is `tooLarge`. A `GET` of a key the library has no stored blob for is
  `notFound`.
- **`blob` is left out when there is none**, by the client on a save and by the Worker on a record, and each
  accepts its absence. So every body Phase 3 sends and receives stays byte for byte what it was, and its tests
  keep their literals. Solid always sent the field.
- **A build older than 4.4** refuses a record that carries `blob`, as a body with a field it does not know, and
  stops pulling at the first page it meets. The owner's devices take 4.4 together, before the first page is
  pushed; nothing enforces it.

The page above goes up as `PUT /lib/AAECAwQFBgcICQoLDA0ODw/blob/oKGio6SlpqeoqaqrrK2urw` with 33 bytes, answered
`{"key":"oKGio6SlpqeoqaqrrK2urw","bytes":33}`, and then as the save

```json
{"name":"page.0190a4b2-6c00-7000-8000-000000000051","kind":"page","parent":null,
"writer":"Wnp4zKSg9CDZvGK7Zpw8J1njn3I9OuENy-DwgVoH7NQ","expectedVersion":null,
"payload":"AQcHBwcHBwcHBwcHBwkteNF78JzuUIbOQpprMgUU1EssMz4G7nzJ_qQMyvXD2zt5ZkG-P-lMRjIgQpcEj_qlMhruoN1da5YK6XSjE5TWLyNwCQlICa-ucHyvcONyTE9uGA",
"blob":"oKGio6SlpqeoqaqrrK2urw"}
```

`SyncServer` gains `put_blob(library, key, sealed)` and `get_blob(library, key)`. Both take 10 s to connect and
120 s for the request, where a record's request takes 30 s: a page of 5 MiB over a link of 1 Mbit/s takes 42 s.

### Uploading

A page reaches the server in two steps, the blob and then the record that names it, and the engine's
`sync_photos` row carries it between them.

1. **A queued page with no `sync_photos` row** is a photo to upload. The engine reads the page, and the file's
   path from storage, in one piece of part work.
2. **It reads the file**, a step the round gives its driver as it gives a request. A file that is not there means
   this device does not hold the photo: the queue row is settled, and the device that holds it sends it.
3. **It works out the digest, seals the photo** with nonces passed in, and makes a blob key of 16 random bytes.
4. **Part work writes the `sync_photos` row** with `stored` 0, and counts the upload ("Pacing"), before anything
   is sent.
5. **`PUT`.** On `{key, bytes}` part work sets `stored` to 1.
6. **The page's record is pushed** in the next batch, its payload built from the row and the digest, its save
   naming the key. `saved` settles it as any record.

| What happens | What the device does |
|---|---|
| The reply to the `PUT` is lost, or the device stops between steps 4 and 6 | Pushes the page's record with the key all the same. `saved` means the blob had arrived. `failed(missingBlob)` means it had not |
| `failed(missingBlob)`, whenever it comes | Removes the `sync_photos` row, so the photo is uploaded again under a new key |
| `blobExists` | The same: a key is never sent twice on purpose, so this is a fault to recover from |
| `quotaExceeded` on the `PUT` | The photo waits; the engine tries again on the backoff it has for `internal`, and reports Unavailable until a `PUT` succeeds. Records go on syncing |
| The page's row is gone before step 6 | The blob is left for the Worker to collect after its grace period |
| The page's record is deleted, or the page waits again | Removes the `sync_photos` row, so a page that is started again, perhaps with another photo, is sealed anew |

- **A new key for each upload** because a sealing never gives the same bytes twice, so a key can stand for one
  sealing only, and because the Worker refuses a second `PUT` under a key. Nothing but the engine's row names
  the key until the record does.
- **One photo at a time, after everything else.** A round pulls, pushes its records, and then uploads; between
  two photos it serves a new reason to sync, a save or `changesAvailable`, before going on. It pushes the pages
  whose blobs are stored after every 16th photo and when none is left to upload. So notes never wait for more
  than the photo under way.
- **The photo is read and sealed on the sync thread**, at most one in memory, as its file's bytes and its sealed
  bytes: under 11 MiB.

### Pacing

A device sends at most **2,000 photos in a day**, a day of the wall clock in UTC, which is when the free plan's
counts start again. `sync_photo_uploads` holds the day and the count, and step 4 above refuses the upload when the
day's count is spent:

```sql
UPDATE sync_photo_uploads SET uploads = iif(day = :day, uploads, 0) + 1, day = :day
    WHERE iif(day = :day, uploads, 0) < 2000;
```

An upload that was counted and failed stays counted, because the Worker wrote its rows.

The **sync status** gains two states, and `SyncStatus` their two values, `UploadingPhotos { left }` and
`PhotosContinueTomorrow`. The table of `docs/design/sync.md`, "The sync status", reads, first that holds:

| State | Shown when | Words |
|---|---|---|
| Offline, Unavailable | as now | as now |
| Uploading photos | Photos wait to be uploaded and today's count is not spent | Uploading photos – 840 left |
| Syncing, Not read, Not read newer | as now | as now |
| Photos tomorrow | Photos wait and today's count is spent | Photos will continue uploading tomorrow |
| Up to date | as now | as now |

- The dash is U+2013 with a space each side. `left` is how many pages are queued with no stored blob, counted by
  part work after each upload.
- **A full photo quota is Unavailable**, "Sync unavailable", as every limit is in Phase 3. A spent day is not.
- **The count is each device's own.** Only the Mac holds the converted library's photos, and a second device
  that uploads on the same day has its own 2,000.

### Fetching

A device fetches a photo when something draws it or sends it, then keeps it (#188).

**Where it is kept.** As `<page id>.jpg` in `transcriptions/<transcription id>/`, the file 4.3 writes on the
device that took the photo. So nothing that reads a page photo knows whether it was taken or fetched, and whether
a device holds one is whether the file is there. The folder is made when its first photo is written.

**Who asks.** `notebook-app` keeps `PagePhotos`, the one place that knows which page photos are here, being
fetched or failed. It is asked by:

- the transcription dialog, for each page its grid draws (4.3's Rerun opens it on a transcription made elsewhere);
- `RunQueue`, before a provider call, for each page of the request and its context page;
- 4.6's viewer, for each page it draws.

`PagePhotos` learns what is here from `ReadPagePhotos { transcription }`, which answers each page with its size
and whether its page photo and its original are on this device, looked for on the storage thread. For one that is
not, it sends the sync contract's `FetchPhoto { page, into }` once, `into` being the file's path from 4.3's
`PhotoFolder`.

**What the engine does.** It reads the page's `sync_photos` row; `GET`s the blob; refuses a body whose size is
not `sealed_bytes`; opens the segments; refuses a photo whose SHA-256 is not `digest`; writes the bytes to
`into` with `.part` added, then renames it; and answers `PhotoFetched { page, outcome }`.

| Outcome | When | What a caller shows (4.6's words) |
|---|---|---|
| `Fetched` | The file is in place | the photo |
| `Unavailable` | The server could not be reached, the blob is `notFound`, or it failed a check | "Photo unavailable", with Try Again |
| `NotHere` | The page's record has not arrived, so there is nothing to ask for | "Not on this device yet" |

- **A fetch goes before the next upload** and after the request under way. One at a time.
- **A fetch for a run** that ends `Unavailable` or `NotHere` pauses the run with 4.3's reason 16, whose line
  becomes "A page’s photo could not be fetched", with Continue.
- **An app with no engine** has no one to ask, and `PagePhotos` answers `NotHere` itself.
- **Nothing is evicted.** A kept photo stays until its transcription is deleted for good: a row in
  `docs/not-yet.md`.
- **The original and the cropped photo are never fetched**, since they never left the device that made them. A
  run with Crop pages on sends the page photo of a page whose original is elsewhere (4.3).

### The converted library's photos

The conversion of #184 leaves each Swift photo in a holding folder in the Mac's data folder, keyed by its page.
4.4 gives them their home, on the Mac, where they are: after the library opens, `notebook-app` takes each page
that does not wait, has no photo and has a held file, a few at a time, moves the file to
`<page id>.original`, prepares it with 4.3's `PreparePhoto`, and writes its size with `SetPagePhoto`, which queues
the page. From there it is an ordinary page: uploaded, paced, fetched. The holding folder is removed when it is
empty. A held photo that cannot be prepared is left where it is and listed in the log.

The ticket that builds this reads the holding folder's layout from the conversion's code, which fixed it.

## The Worker

`services/sync` gains back what `docs/design/sync.md`, "Cut", lists in its first row, read from
`origin/rewrite/solid` and the research's section 5.

### Back as it was

| What | Files | Why |
|---|---|---|
| `PUT` and `GET /lib/:id/blob/:key`, reserve-then-commit: a `blobs` row in state `uploading` under a random `attempt`, the R2 `put` under `<library>/<generation>/<key>/<attempt>`, then `stored` in a second `commit` that checks the library and the session again | `src/RecordRoutes.ts`, `src/Blobs.ts`, `Protocol/Routes.ts` | A body takes seconds to arrive; reserving first means a key is taken once, and committing after means a library deleted meanwhile stores nothing |
| The `blobs` table and `blobs_state`; `blob_key` and `blob_bytes` on `records` with `records_blobs` | `src/Schema.ts` | Which blobs exist and which record names each |
| `blob` on a save and on a served record, `storedBlobBytes`, `failed(missingBlob)` | `src/Records.ts`, `Protocol/Records.ts` | A record never names a blob the server does not hold |
| Reference counting: `touchedBlobs`, `settleReferences`, `released` on a push, which wakes the alarm | `src/Records.ts`, `src/RecordRoutes.ts` | A blob no live record names is collected |
| Collection after a grace period: `nextCollection`, `doomDue`, `collectBlobs`, `deletePrefix` for a deleted library, and the alarm set by `DELETE /lib/:id` | `src/Blobs.ts`, `src/Alarm.ts`, `src/DeviceRoutes.ts` | The time between a blob stored and its record pushed, and a deleted page's photo gone for good |
| `BLOB_GRACE_MS = "86400000"`, the `BLOBS` binding, `[[r2_buckets]]` with the bucket `notebook-sync-blobs` | `src/Env.ts`, `wrangler.toml` | 24 hours covers a device that stored a blob and went offline before its push |
| The error `blobExists` | `Protocol/Errors.ts` | A key is taken once |
| `test/Blobs.test.ts`, `test/Worker/HeldBucket.ts`, the blob test of `test/Limits.test.ts` | | |

The generation stays in the object key and in the `blobs` primary key, at 1, as it stays in the cursor: taking it
out would change every ported test for nothing.

### Changed

| Change | Files | Why |
|---|---|---|
| **A photo quota of its own**: `PHOTO_QUOTA_BYTES = "9000000000"`, counted in a new `meta.blob_bytes`. `storeBlob` refuses `quotaExceeded` when `blob_bytes` and the new blob would pass it, and `doomDue` takes a collected blob's bytes from it. `used_bytes` and `QUOTA_BYTES` count record payloads alone, as now | `src/Blobs.ts`, `src/Schema.ts`, `src/Env.ts`, `wrangler.toml` | Solid counted both against one number. Records live in the object's SQLite, 1 GB on the free plan; photos live in R2, whose 10 GB is billed past, not refused, with no spending limit. The Worker's count is the only thing that keeps photos free (#177) |
| **The reserve refuses a blob that cannot fit**: a `PUT` whose `Content-Length` is missing or over the limit is `tooLarge`, and one that would pass the quota is `quotaExceeded`, before the body is read or R2 is called | `src/RecordRoutes.ts`, `src/Blobs.ts` | Solid read the whole body and wrote it to R2 before refusing. A full library would then pay a Class A operation and the transfer's duration for every try |
| `limits.blobBytes` is 5,243,025 | `Protocol/Limits.ts` | One sealed page photo. Solid's 32 MiB was for any attachment, and the object holds the whole body in memory |
| `blob` may be absent on a save and is left out of a record that has none | `Protocol/Records.ts` | "Blobs on the wire" |
| **A library made before blobs gains them** at its object's first request after the deploy: `blobs` and its index are made, `records` gains `blob_key` and `blob_bytes` and `records_blobs`, and `meta` gains `blob_bytes` at 0, each only when it is missing | `src/Schema.ts`, `src/Library.ts` | The owner's library is on the server by then. The Worker had no way to change a table, because nothing had been deployed when Phase 3 wrote it |
| `eraseLibrary` dooms every blob and sets `blob_bytes` to 0 | `src/Schema.ts` | A deleted library's photos are removed by its alarm |

**The quota is 9,000,000,000 bytes**, nine gigabytes of 10^9, which is what the spec's "9 GB (10^9 bytes)" means.
It stops a gigabyte short of the allowance because a blob that waits to be collected still counts in R2 for the
day, an upload under way is in R2 before it is counted, and the research could not learn whether a gigabyte of
the allowance is 10^9 or 2^30 bytes and took the smaller.

**What an upload costs** is what the research counted, since `blob_bytes` is written where `used_bytes` was: 7
rows written and 1 Class A operation, and about 15 rows for a page from start to end with its record and the
alarm. The Worker's test asserts both through the test build's count of rows written. So the spec's two
assumptions on rows hold after the change. A day of 2,000 photos is 30,000 rows of the free plan's 100,000, which
leaves the 63,083 the research counted for a first upload of 21,010 records. It is 2,000 Class A operations of a
month's million. In duration it is 2,000 times a photo's transfer at 0.125 GB: inside a day's 13,000 GB-s as long
as a photo takes under 52 s, which a photo of 5 MiB does down to a link of 0.8 Mbit/s.

**Tests added**, with a test build hook `/__test/blob-bytes/<library>?bytes=<n>` beside the one for used bytes:

| Test | File |
|---|---|
| The photo quota refuses a `PUT` past 9,000,000,000 bytes before R2 is called, and still accepts a push of records | `test/Quota.test.ts` |
| A full record quota refuses a push and still accepts a `PUT` | `test/Quota.test.ts` |
| A `PUT` with no `Content-Length`, and one of 5,243,026 bytes, are `tooLarge`, and write no row | `test/Limits.test.ts` |
| A blob stored and named by no record is collected 24 hours later, and its bytes leave the count | `test/Blobs.test.ts` |
| A save against a tombstone's version that names the deleted record's blob brings both back within the grace period, and is `failed(missingBlob)` after it | `test/Blobs.test.ts` |
| A library made by the schema of Phase 3, with records, gains the columns at its next request and loses nothing | `test/Persistence.test.ts` |
| A record with no blob is served with no `blob` field, and a save with none is accepted | `test/Records.test.ts` |
| An upload writes 7 rows, and a page from its `PUT` to the alarm that follows writes at most 15 | `test/Blobs.test.ts` |
| `test/CutRoutes.test.ts` loses the two blob routes | |

### The R2 step of the wizard

`tools/deploy-sync-worker.sh` (`docs/installing.md`, "Deploying the sync Worker") gains three stages before its
deploy and one after its health check.

1. **Owner: subscribe to R2.** In the dashboard, R2, the checkout. It asks for a payment method; the wizard says
   so, says that the Worker's quota keeps use inside the free 10 GB, and waits for a yes. This is the one step of
   Phase 4.4 that only the owner can take, and it confirms or corrects the research's inference that the checkout
   takes a card.
2. **Owner: a budget alert at $1**, in Notifications, as a second warning. An alert pauses nothing.
3. **The bucket.** `wrangler r2 bucket list`; when `notebook-sync-blobs` is not in it, `wrangler r2 bucket create
   notebook-sync-blobs`. A list the token may not make stops the wizard with the permission to add to the token,
   Workers R2 Storage: Edit.
4. **The photo check**, after `/health` answers: the wizard claims a library of its own with a key it makes,
   puts a blob of 5,243,025 bytes, gets it back and compares it, deletes the library, and prints the two times.
   It is the first real measure of a full page through the free plan's object, which the research left
   unverified, and it fails the wizard when the binding is missing.

`livetree task deploy-sync-worker-test` runs the new stages against the stand-in wrangler, whose local Worker
has Miniflare's R2. `livetree task sync-worker` and `sync-worker-dev` need nothing new for the same reason.

## The generation run claim

### What the row holds

The row is 4.3's, written by 4.3's requests. A run is **active** exactly while it has a claim: `claim_id`, 16
random bytes made as an id is, by the device that claims, and `active_since`, the claim's time. `StartRun`,
`ContinueRun`, `AddPages` and `Rerun` each take a `ClaimId` and write a new claim with `claimed_here` 1; Pause,
Cancel, a failure and a finish clear all three (4.3, "The states of a run"). What 4.4 adds is a row that 4.3
never holds, a run that is active and not claimed here, and the one write that makes it:

| `state` | `claimed_here` | The run is |
|---|---|---|
| 0 | 1 | this device's: sending, or waiting its turn (4.3) |
| 0 | 0 | **transcribing on another device**, or quiet there |
| 1, 2 | 0 | paused or finished, on every device alike |

- **A claim's own id, where the spec says the device.** The library file does not know what device it is on: the
  device key is in the host's key store so that a copied file carries no identity, and storage knows no engine.
  What the claim needs is to be unlike every other claim, so that two devices that claim in the same millisecond
  push different bytes and the second is refused. A random id gives that with nothing to look up. Which device
  wrote a run is still on the server, as the record's writer.
- **`claimed_here` is cleared by every remote change that writes the run.** A remote change writes a run only
  when the server's copy of its one field won, and the server's copy is never this device's unsent claim.
- **Opening a file pauses the runs claimed here**, with the reason The app closed, and clears their claims, by
  4.3's one `UPDATE`, which `generation_runs_claimed_here` answers. So a run active on another device is left
  alone with nothing built for it here. A file copied from a device in the middle of a run pauses that run and
  pushes the pause, which stops the run on the device it was copied from too; the person continues it there.
- **The sending run** is the run claimed here with the earliest `active_since`, then the smaller row, as in 4.3.
  A run active on another device never takes a turn.

### Agreeing on a record

A device starts sending only once the Worker has accepted its claim (#188). The app cannot see the Worker, so the
sync contract gains a question any engine with a server can answer:

| To the engine | | To the app | |
|---|---|---|---|
| `AgreeOn(ContentId)` | Tell me when the server and this device hold the same copy of it | `AgreedOn(ContentId)` | They do |

The rule every engine keeps: `AgreedOn` is sent once for each `AgreeOn`, after a round that began after the ask
has pulled to the end of the library, had each of its remote changes answered by `ChangeApplied`, and pushed until
the change queue holds nothing for that content. It is never sent while the server cannot be reached; the engine
goes on trying, on its backoff.

- **It does not say who won.** When another device's claim was there first, the push is answered `conflict`, the
  merge takes the server's copy, and the run arrives as a remote change before `AgreedOn` does. The app looks at
  the run it then holds: `claimed_here` is still 1, or it is not.
- **A lost reply is safe.** The claim is pushed again, answered `conflict` with this device's own bytes, and
  adopted as agreed (`docs/design/sync.md`, "A lost reply"); the claim id is what makes those bytes its own.
- **It costs a pull**, and a push when the content is queued: one request that writes no row when nothing changed.

### The run, step by step

4.3's "One request, step by step" gains three steps for a device with an engine:

- **0. Agree on the claim.** After Start, Continue, Add or Rerun is stored, `RunQueue` asks for `AgreeOn(run)`
  and sends nothing until `AgreedOn` arrives with the run still claimed here.
- **3a. Fetch the photos** of the request and its context page that are not on this device ("Fetching").
- **6a. Agree again before the commit.** When the answer has arrived and parsed, `RunQueue` asks for
  `AgreeOn(run)` again, and commits only when `AgreedOn` arrives with the run still claimed here. The round that
  answers it also carries the generation of the request before to the server.

| While it waits | What `RunQueue` does |
|---|---|
| A remote change writes the run with `claimed_here` 0 | The run is no longer this device's. A provider call in flight is abandoned and an answer in hand is dropped, as Pause drops them (4.3) |
| The person presses Pause or Cancel | As 4.3: the run is stored paused, which clears the claim, and the round after the save pushes it |
| `AgreedOn` has not come after 2 s | The strip's line reads "Waiting for sync · 12 of 180 pages", with Pause |

- **Why agree before the commit, and not only before the first request.** Another device may take a quiet run
  over while this one waits ten minutes for a provider. Committing the answer then would write the same pages'
  notes twice. Asking first means a device that lost its claim learns so before it writes anything.
- **A device with no engine** (a program built with no server address, or a host with no key store) writes claims
  like any other and asks no one: `RunQueue` is made with `ClaimCheck::None` and skips steps 0 and 6a.
- **The engine goes on working while a run does.** `notebook-app` sends the engine `Background` only when no run
  is claimed here that the host lets go on off screen (4.3, "Leaving the app"), and sends it when that run's
  background work ends. Otherwise step 6a would wait for a round that never runs.
- **What is left open.** A device that takes a run over in the instant between this device's `AgreedOn` and its
  commit is not stopped: both then read the same pages. It needs a press of Continue on a second device within
  milliseconds of the first device's answer, after ten quiet minutes. Closing it means writing the run's record
  before every commit, which the spec rules out ("the run record changes only when it is claimed and released").
  It is open question 0010.

### On the other devices

4.3's `ReadRunQueue` answers every run that is active or paused, with `claimed_here`, `active_since` and the
`created` of its newest generation. 4.4 is the first to read the three: `notebook-app` sends `ReadRunQueue` again
after a remote change that wrote a run, a generation or a page, and gives `RunQueue` the answer.

A run active elsewhere is **quiet** when `now − max(active_since, its newest generation's created)` is at least
600,000 ms. `RunQueue` works that out from the time passed in, and asks to be woken when it will turn.

| The run shown | Line | Buttons |
|---|---|---|
| The sending run | as 4.3, or "Waiting for sync · …" | "Pause" |
| Else a run transcribing on another device | "Transcribing on another device · 12 of 180 pages", over the bar | none; a press opens the details |
| Else a run quiet on another device | "No progress on another device · 12 of 180 pages" | "Continue", "Cancel" |
| Else the paused run paused last | as 4.3 | as 4.3 |

- **The count** is the pages the run's generations here name, of the transcription's pages here that do not wait,
  or of the count named when that is larger: a generation can arrive before the pages it read.
- **Continue on a quiet run** is 4.3's Continue: the dialog at Options, then `ContinueRun`, which writes this
  device's claim over the other's, and step 0. It is pushed against the version that held the quiet claim, so of
  two devices that take over at once one wins.
- **`ContinueRun` and `AddPages` are refused by storage** for a run active elsewhere and not quiet at the time
  passed in, so no path can claim over a live run. 4.3 has `AddPages` refuse a showing run that is not this
  device's to run and leaves to this note which runs those are; `ContinueRun` gains the same refusal here. Both
  write the claim through this `WHERE`:

```sql
UPDATE generation_runs SET state = 0, active_since = :time, claim_id = :claim, claimed_here = 1,
    pause_reason = NULL, pause_detail = NULL, pause_until = NULL
WHERE run_row = :run AND (state <> 0 OR claimed_here = 1 OR :time - max(active_since,
    coalesce((SELECT max(g.created) FROM generations g WHERE g.run_row = generation_runs.run_row), 0)) >= 600000);
```

- **The dialog refuses Add and Rerun** for a transcription with an active run, as in 4.3, wherever it is active.
- **Clocks.** Quiet compares this device's clock with times another device wrote. A device whose clock runs ten
  minutes ahead sees a live run as quiet. Taking over is a person's press, never the app's own act, and step 6a
  stops the other device's commit.

### Pages added while another device runs

Two devices can both add pages to a finished run before either has the other's claim. One claim wins, and the
other device's pages are records all the same. The spec's rule for them is a rule about what a run reads next:

**A run reads forward**, which 4.3 builds: its `ReadNextRequest` gives the unread pages that sort after the last
page the run has read since it last became active, and every unread page when it has read none since (4.3,
"Storage's requests", where the query is). 4.4 adds nothing to the read; it is where the rule first shows:

- A page that arrives after the last page read joins the run, with no one doing anything.
- A page that arrives before it is passed over. When no page is left ahead, the commit stores the run as
  finished, and 4.3's rule reads it as paused with the reason More pages. The next Continue or Add gives a new
  `active_since`, so the read starts from the transcription's first unread page.

## Hidden notes

4.2 left a gap: a device with blocks and no generations cannot tell the notes of a run that is not showing, and
shows them all. 4.4 closes it by sending the generations, with nothing new stored or sent for `hidden`.

- **A generation is pushed before the notes it made.** A commit writes the generation, its notes and their blocks
  in one transaction, and the batch order puts the transcription, the run and the generation first. Another
  device writes the generation, then the blocks; the write of each block sets its note's `generation_run_row` and
  `hidden` as a save does (4.2). So a rerun's notes are hidden from the moment they arrive.
- **A generation that arrives after its blocks** gives a run to the notes that `block_generations` names for it
  and sets `hidden`, in the transaction that writes it (4.2, "a generation inserted"). That is what a device meets
  the first time it syncs after 4.4: the notes of runs not showing, which it has shown since 4.2, leave its
  notebook as their generations arrive.
- **A switch of the showing run** arrives as the transcription's record. Storage writes `showing_run_id` and
  `hidden` together, as for a local switch.
- **`RemoteChangeWritten` gains what a switch's save answers** (4.2): the notes that became hidden and the
  summaries of those that now show, for a transcription or a generation it wrote. The open library takes them in
  as it takes in a note removed or put back by another device.
- **It is not an undo step, and it cuts the history** at the newest step that switched that transcription's run,
  as a remote change to a block cuts at the newest step that names the block.
- **During a pull from 0** the notes arrive in the order the server numbered them, which for a library that had
  transcriptions before 4.4 is blocks first. Notes of runs not showing are in the notebook until their
  generations arrive, some pages of the pull later.
- **A generation that never arrives**, because it is over 1 MiB or cannot be read, leaves its notes showing on
  every other device: a row in `docs/not-yet.md`.

4.6's row for a transcription whose records are not here needs no more than this: a note that holds a source and
has no `generation_run_row`.

## Deleting for good

**The rule, kept by storage:** a transcription's records leave a library file only when no block of that file
points into the transcription. `block_generations` answers it, counting notes in Recently Deleted, notes of runs
not showing and copied notes, since each is a block with a source or an alt:

```sql
SELECT EXISTS (SELECT 1 FROM generation_runs r
    JOIN generations g ON g.run_row = r.run_row
    JOIN block_generations bg ON bg.generation_id = g.id
WHERE r.transcription_row = :transcription);
```

**On the device that deletes the last note.** The request that deletes a note for good, or a notebook with its
notes, first lists the transcriptions those notes' blocks point into, removes the notes, and then deletes each
listed transcription that nothing points into any more. Its runs, generations and pages go with it by their
foreign keys, each queued by its own trigger. After the commit storage removes the transcription's folder.

- **Only a delete for good asks.** An edit that removes the last generated text does not: Undo would put a source
  back into a transcription that was gone. A transcription whose text was all edited away, with its notes kept, is
  never deleted: a row in `docs/not-yet.md`.
- **The deletions are pushed after the blocks'**, in a later pass than the last block deletion queued with them,
  in the order pages, generations, runs, transcription, each with no expected version. What decides a
  transcription's end is the pointing rule on each device, not which copy of a run the server holds, so a
  deletion must not be turned back by a claim written elsewhere in the same minute.
- **The Worker collects each photo** 24 hours after its page's record is deleted.
- **A transcription that 4.3's `RemoveRun` deletes**, left with no run and no page, is not this rule's: no block
  points into a run with no generation. Its deletion is queued by the triggers like any other ("What syncs").

**On every other device.** A pulled deletion of one of the four kinds is an item of a remote change like any
other, and `ApplyRemoteChange` refuses it while a block points into its transcription, by the rule above, looked
at inside the transaction after the items before it are written. So a deletion that arrives in one change with
the deletions of the last blocks is written, and one that arrives while a block still points in is not.

- **Written**: the row goes, with what hangs from it, and for a transcription its folder after the commit.
- **Refused**: the device holds a block the deleting device did not know of, such as a note copied while offline.
  The engine asks storage to queue that transcription's records, all of them, with
  `PartTransaction::queue_transcription`. Each is pushed against its old version, answered `tombstone(version)`,
  and pushed again against that: **the transcription comes back under the same ids**, as an edit that meets a
  permanent delete does in Phase 3. A page's save names its blob again, which the Worker still holds inside the
  grace period; after it the save is `failed(missingBlob)` and the device uploads the photo again if it holds
  the file.
- **A save of one of the four kinds answered `tombstone`**, when this device had agreed on the record before, is
  pushed again only when a block here points into its transcription; otherwise the deletion is taken as pulled.
  A save of a record this device never agreed on is pushed again against the tombstone's version: it is a
  transcription started again after its only run was cancelled, not an edit that met a deletion.
- **A device that holds none of the records** when such a block arrives shows the source as not here (4.2),
  until a device that holds them brings them back.

What this does not cover is a row in `docs/not-yet.md`: a note deleted for good on one device and edited on
another comes back with its text (Phase 3), and its transcription comes back only from a device that still holds
it, with the originals of the deleting device gone.

## Joining, and a pull from 0

- **Joining** queues the four kinds with everything else, and pulls and merges them by the rules above.
- **A blob belongs to its library.** A page queued for a library it was not uploaded to has its `sync_photos` row
  removed when the file is pointed at that library, so its photo is uploaded there. A device that does not hold
  the file cannot send the page; a photo that only the library being left holds is lost with it: a row in
  `docs/not-yet.md`.
- **A pull from 0** marks the rows of the four kinds unconfirmed with the rest. One still unconfirmed at the end
  is a pulled deletion, and meets "Deleting for good".
- **`sync_photos` is filled by the receipt** of a remote change that writes a page: the digest from its payload,
  the key and size from its record, `stored` 1.

## Where the code lives

No crate is added and no layer changes.

| Crate | What it gains |
|---|---|
| `sync-protocol` | The blob key; the two routes; `blob` on a save and a record; `failed(missingBlob)`, `blobExists`; `SyncServer::put_blob` and `get_blob`; the photo subkey; sealing and opening a photo |
| `notebook-model` | Nothing: `ClaimId` and the most bytes a generation may hold are there from 4.3 |
| `notebook-store` | The step; `Content` for the four kinds and which rows are records; their writes in `ApplyRemoteChange`, with `hidden` following, `claimed_here` cleared and the pointing rule; `PartTransaction::read_page_at_order_key`, `page_photo_file`, `queue_transcription` and `count_queued`; `ReadPagePhotos`; deleting a transcription with its last note; `ContinueRun` and `AddPages` refused for a run active elsewhere and not quiet |
| `notebook-merge` | The four rules of "Merging" |
| `notebook-sync` | The four payloads; the part's step and its statements; what a record waits for; the batch order; uploading, pacing and fetching as steps of `SyncRounds`; `AgreeOn`; the two statuses |
| `notebook-sync-net`, and the harness in `notebook-test-support` | Carrying out three new steps: read a photo's file, write one, and the two blob requests |
| `notebook-sync-contract` | `AgreeOn`, `AgreedOn`, `FetchPhoto`, `PhotoFetched`; the two statuses |
| `notebook-transcribing` | `RunQueue`'s claim steps, the photo step, runs on other devices, quiet |
| `notebook-library` | Hidden notes and a switched run taken in from a remote change |
| `notebook-app` | `PagePhotos`; carrying `AgreeOn` and `FetchPhoto`; `Background` held while a run goes on; the converted library's photos |
| `notebook-notes-sidebar`, `notebook-transcription-dialog` | The words of the two statuses; the strip's lines; a grid cell whose photo is being fetched |
| `sync-test-server` | Blobs, their grace period and the photo quota; the contract scenarios |
| `services/sync` | "The Worker" |

**The engine stays without input or output.** `SyncRounds` gives its driver a photo's path to read and takes the
bytes as an input, and gives it bytes and a path to write, as it gives a request and takes a reply. The sync
thread and the harness each carry them out, so a multi-device script uploads and fetches real files.

**The interface the app sees**, in the sense of `mattpocock-skills:codebase-design`: four messages, behind which
sit the blob, its key, the sealing, the digest, the quota, the pacing and the retries.

```rust
pub enum ToEngine {
    // …
    /// Tell the app when the server and this device hold the same copy of this content.
    AgreeOn(ContentId),
    /// Fetch this page's photo and write it to this file.
    FetchPhoto { page: PageId, into: PathBuf },
}

pub enum ToApp {
    // …
    AgreedOn(ContentId),
    PhotoFetched { page: PageId, outcome: PhotoFetch },
}

pub enum PhotoFetch { Fetched, Unavailable, NotHere }
```

Another engine (ADR 0019) would answer the same four in its own way: `docs/design/sync.md`, "What replacing the
engine would consist of", gains them in what the contract carries. What `RunQueue` gains:

```rust
pub enum ClaimCheck { None, Agreed }

// RunInput gains
ClaimAgreed(GenerationRunId),          // the contract's AgreedOn
Runs(Vec<QueuedRun>),                  // ReadRunQueue's answer, after a remote change too
PhotoFetched(PageId, PhotoFetch),

// RunStep gains
AgreeOn(GenerationRunId),
FetchPhoto(PageId),
WakeAt(Time),                          // when a run on another device turns quiet
```

## What the other notes hold for this one

This note was written after 4.2's and 4.3's and listed what it needs of them. Each was then amended, before any
of its code, to hold what changes a column, a request or a rule that it builds anyway. So 4.4 makes none of this:

| Note | What it holds, as this note asked | Where there |
|---|---|---|
| 4.2 | `transcriptions.showing_run_id`, an id with a length check and no foreign key; `hidden` compares a run's id with it; "Switching which run shows" writes an id | "Tables", "Switching which run shows" |
| 4.3 | `generation_runs.claim_id` and `claimed_here`, and the index `generation_runs_claimed_here`, character for character as "Tables" above reads them | "Tables" |
| 4.3 | `StartRun`, `ContinueRun`, `AddPages` and `Rerun` take a `ClaimId`, which `notebook-model` holds, made by the sender; each writes a new claim, and Pause, Cancel, a failure and a finish clear it | "The states of a run", "Start, Add and Rerun" |
| 4.3 | Opening a file pauses the runs claimed here and clears their claims | "The states of a run" |
| 4.3 | `ReadNextRequest` reads forward, and a run is finished when no page is left ahead | "Storage's requests" |
| 4.3 | `ReadRunQueue` answers `claimed_here`, `active_since` and the `created` of the run's newest generation | "Storage's requests" |
| 4.3 | `plan_commit` gives `GenerationTooLarge` for a generation over 1,000,000 bytes, and the run pauses as Unreadable with `the reply is too long`; `notebook-model` holds the number | "From a generation to notes" |
| 4.3 | The page photo's digest is not a column of `transcription_pages` | "`transcription_pages`" |
| 4.3 | `RemoveRun` clears `showing_run_id` when it names the run removed, and deletes a transcription it leaves with no run and no page | "Pause, Continue and Cancel" |

**What is still open in them.** Each of these waits for 4.4 by name in its note, and is written into that note by
the ticket that builds it, named under "What 4.4 builds from this":

| Note | Change | Why | Ticket |
|---|---|---|---|
| 4.2 | "What syncs" and the two rows of `docs/not-yet.md` it names "until 4.4" are settled: the four kinds sync, and a transcription is deleted | "Hidden notes", "Deleting for good" | 4, 9 |
| 4.3 | A remote change that writes a run clears `claimed_here`, so a run can be active and not claimed here | "What the row holds" | 3 |
| 4.3 | `ContinueRun` and `AddPages` are refused for a run active elsewhere and not quiet, which is what "not this device's to run" means | "On the other devices" | 8 |
| 4.3 | "One request, step by step" gains steps 0, 3a and 6a; the strip gains three lines; `ReadRunQueue` is sent again after a remote change | "The run, step by step", "On the other devices" | 6, 8 |
| 4.3 | Reason 16's line becomes "A page’s photo could not be fetched"; a missing photo file is fetched before it pauses anything | "Fetching" | 6 |
| 4.3 | The row of `docs/not-yet.md` it names "until 4.4" is settled | "What syncs" | 4, 5 |
| 4.1 | Nothing. Content kind 3 stays the library's settings, and the queue's `CHECK` goes from 3 to 7 | | 3 |

`docs/design/sync.md` gains a pointer to this note from "What syncs", "Records", "The sync contract", "The sync
status", "The server" and "Testing", with the tickets that change what each describes. `docs/architecture.md`
gains the photo quota and the R2 bucket where it describes the Worker, and nothing in its crates or layers.
`GLOSSARY.md`'s **Record** names the four kinds beside a notebook, a note and a block with ticket 4, and its
**Sync status** gains uploading photos with ticket 7; no word is added. Open questions 0008 and 0009 are the
settings note's and the review note's, on their own branches, which is why this note's is 0010.

## Budgets

Each is measured by the ticket named under "What each ticket measures", on the Linux machine, and written into
`docs/architecture.md`, "Speed budgets", when it holds.

| What | Budget |
|---|---|
| Saving 3 unsaved blocks, and the work for one keystroke, while photos upload | 95 in 100 within 3 ms, as now |
| Reading, hashing and sealing a page photo of 5 MiB on the sync thread | within 60 ms |
| Opening and checking a sealed photo of 5 MiB, and writing its file | within 60 ms |
| Writing a remote change that holds one generation of 100,000 bytes and the 40 blocks it made | at most 2 ms more on the storage thread than the same 40 blocks without it. Phase 3's budget for a slice, 4 ms, is not met at 32 records (`docs/not-yet.md`), so this is held against what a slice costs |
| Taking that change in on the interface thread, hidden notes included | 95 in 100 within 2 ms, the budget of a remote change |
| Deleting for good the last note of a transcription of 180 pages and 23 generations | within 10 ms on the storage thread, before the files are removed |
| The cold open with 3,000 pages and 400 generations in the file | within its budget as now: the step adds no read at launch |

- **A generation is alone in its slice.** A slice is at most 32 records (Phase 3) and now at most one generation,
  since one generation's row can hold a megabyte.
- **Sizes.** A photo's upload holds under 11 MiB. A library's photos take at most 9 GB on the server and, on a
  device, what it took and what it looked at. Generations add about 60 KB a request to the 500 MB of records: a
  library of 3,000 pages in 400 requests adds about 24 MB.
- **A first upload** of the converted library, about 2,840 pages, takes two days at 2,000 a day.

## Scripts

`docs/design/scripts.md` gains these with the tickets that need them. A script with `devices` runs a round only
at a `sync` step, so the claim's wait is seen: a run sends nothing until its device syncs.

| Line or step | Meaning |
|---|---|
| `photo uploads a day <n>` | A scene line: the day's count for every device of the script, in place of 2,000 |
| `server photo storage is full`, `server photo storage has room` | The library is counted as holding the photo quota's bytes, or none |
| `server collects blobs` | The in-memory server's clock passes the grace period: every blob no live record names is collected |
| `server loses the photo of page <n>` | The stored blob of that page of the script's first transcription is removed, as a fault would |
| `expect server blobs <n>` | How many stored blobs the server holds |
| `expect photo here page <n>, ...`, `expect photo not here page <n>, ...` | Whether the page photo's file is in the transcription's folder on that device |
| `expect photo of page <n> "<file>"` | The page photo's file on that device equals that literal photo, byte for byte |
| `expect transcriptions <n>`, `expect transcription <n> runs <r> generations <g> pages <p>` | Storage's rows on that device |
| `expect run <n> active here \| active elsewhere \| quiet elsewhere <read> of <pages> pages` | Beside 4.3's `expect run`, for a claim |
| `expect showing run <n> of transcription <t>` | `showing_run_id` |

Fetching is driven by what asks for it: `on B: rerun of transcription 1` opens the dialog on B, whose grid asks
for each page, and `sync B` carries the fetches out. Until 4.6 builds the viewer that is the script's way to
look at a photo.

## Testing

By the spec's testing decisions, through the highest seam that shows each, with a fixed clock and seeded ids.

- **`sync-protocol`**: the photo subkey and every vector of "The sealed photo"; the refusals listed there; the
  bodies of "Blobs on the wire" as literals, with and without `blob`.
- **`notebook-sync`**: the four payloads against the literals of "Payloads", each field's refusals, and
  generated values that round-trip byte for byte; the part's step from the version before; `SyncRounds` stepped
  through an upload with each row of "Uploading"'s table, a spent day and the next day, and a fetch with each
  outcome.
- **`notebook-merge`**: the generated tests of "Merging", and literal cases: two claims on one base, a claim and
  a pause, two switches of the showing run, two pages on one order key.
- **Storage**, on real files: the step, with its queue rows as literals; each of the four kinds queued by every
  write; a waiting page and a transcription with no run read as absent; `ApplyRemoteChange` writing each kind,
  clearing `claimed_here`, setting `hidden` when a generation arrives after its blocks and before them, and
  refusing a deletion while a block points in; the last note deleted for good taking the transcription and its
  folder; a note in Recently Deleted, a hidden note and a copied note each keeping it; `ContinueRun` and
  `AddPages` refused and allowed at 599,999 and 600,000 ms.
- **The contract scenarios**, against `sync-test-server` and the real Worker under `wrangler dev`:

| Scenario | |
|---|---|
| 15 a blob put by one device is named by a record and read back on another, byte for byte | back, from Solid |
| 23 a save that names a blob the server does not hold is `failed(missingBlob)`, and the rest of its batch is saved | back, from Solid |
| 27 a deleted record's blob is gone once the grace period has passed, and not before | back, from Solid |
| 37 a second `PUT` under one key is `blobExists` | new |
| 38 a `PUT` past the photo quota is `quotaExceeded` and a push of records still saves; a push past the record quota is refused and a `PUT` still stores | new |
| 39 a blob no record names is collected after the grace period, and a `GET` of it is `notFound` | new |
| 40 a save against a tombstone's version that names its blob brings both back inside the grace period | new |
| 41 a record with no blob is served with no `blob` field | new |
| 42 a deleted library's blobs are gone | new |

  `ContractServer` gains a fourth knob, counting a library as holding some photo bytes.
- **Multi-device scripts**, on the test host with the recorded provider of 4.3:
  - a transcription made on A is on B: its notes, its generations, its pages; a photo not here until the dialog
    asks, then here and equal to A's;
  - a rerun on A: its notes never show on B; the run finishing switches the showing run on both;
  - a switch on A reaches B; a switch on both takes the server's; B's undo of an older switch is cut;
  - pages added on A and on B at once are all kept, in one order on both, and two that took one order key are
    both there;
  - Continue on A and B at once: one sends, the other shows "Transcribing on another device" and sends nothing;
  - B shows A's progress, the count rising as A's generations arrive;
  - `wait 600000 ms` with no generation: B shows "No progress on another device", Continue on B takes the run
    over, and A's answer, arriving after, is dropped at step 6a;
  - a page added on B after A's last page read joins A's run; one that sorts before it waits, and the run reads
    as paused with more pages;
  - the last note deleted for good on A: the transcription, its records and its folder gone on A and on B, and
    `server collects blobs` leaving none;
  - the same while B holds an unsynced copy of the note: B refuses the deletions, the transcription comes back
    on A under its ids, and the photo is fetched again;
  - a generation pulled before its run, and a page before its transcription, each held and then applied;
  - `launch again` between an upload and its record's push, and a lost reply to the `PUT`: one photo on the
    server, one record;
  - `server loses the photo of page 1`: B shows it unavailable, and A uploads it again after the record is
    answered `failed(missingBlob)`.
- **Pacing**, with `photo uploads a day 3`: five pages show "Uploading photos – 5 left" down to "– 2 left", then
  "Photos will continue uploading tomorrow"; a `wait` past 00:00 UTC and a `sync` send the rest; notes typed
  meanwhile reach B at every `sync`. `server photo storage is full` shows "Sync unavailable" while notes sync.
- **The Worker's own tests**: "Tests added".
- **Against the real Worker**: the contract scenarios, and the first multi-device script above through
  `notebook-sync-net`, as `livetree task sync-worker`.
- **Generated multi-device runs** (Phase 3) gain Start, Continue, Add Pages, a switch and a delete for good in
  their schedule, with the recorded provider. After every device syncs twice with nothing new, every library
  holds the same rows of the four kinds, no run is claimed by two devices, and no page is named by two
  generations of one run.
- **The owner's real photos are never used in a test.** Tests use the literal photos of
  `notebook-test-support/photos/` under `/var/tmp`.

## Options weighed

- **The device in the claim**, as the spec words it. The file would have to know its device, which Phase 3 keeps
  out of it on purpose, and storage would have to learn it from the engine before it could open a file. A claim's
  own id needs neither.
- **A lease the claiming device renews**, by writing the run's record every few minutes. It closes the race of
  open question 0010 and tells a slow run from a dead one. The spec rules it out, and each write is rows on the
  free plan for a run that is nearly always alone.
- **A claim the Worker understands**, a lock route. The server would then know that a library transcribes and
  when, and the Worker would hold a rule no other record needs. A compare-and-swap on a sealed record is what it
  already does.
- **Fencing a generation's push on the run's version**, so the server refuses the generation of a device that
  lost its claim. The notes are written on the device before anything is pushed, so the refusal would come after
  the harm.
- **`hidden` in the note's record**, as the Swift app sent it. A second copy of what the generations and the
  showing run already say, which two devices could disagree on.
- **The showing run kept as a row number**, with a transcription and its showing run written in one remote
  change. The engine would have to hold each for the other and storage to write them in two passes; an id needs
  no order.
- **The digest on the page's row.** A hash library in storage or in every host, for a value only the engine
  reads.
- **No digest**, since each segment authenticates. The spec asks for one, and it also catches a blob that opens
  under the right name and is not the photo the record was written for.
- **The page's id as its blob's key.** A lost reply then leaves a key that is taken and may or may not be stored,
  and a second sealing cannot go under it.
- **A page's record pushed before its photo**, so that the other device knows the page at once. The spec has the
  record wait, and a record that names no blob would need a second write to gain one.
- **A thread of its own for photos**, so that notes never wait for one. A second request at once in a state
  machine that today has one. Notes wait for at most the photo under way: a row in `docs/not-yet.md`.
- **Deleting a transcription when an edit removes its last generated text.** "Deleting for good".
- **Putting the transcription back from the engine's bases** when a deleted note comes back by a conflict. The
  rows could return; the files could not. It waits: a row.
- **Fetching every photo when its page arrives.** The spec says on demand, so that an iPhone is not filled.

## What 4.4 builds from this

Each row is a ticket: a vertical slice, built test first, on Linux first, that leaves `livetree task verify`
passing. Every ticket takes the spec's own blockers (#194): #187, #184, #149, #152, #155 and #163.

| Ticket | What it takes from this note | Blocked by |
|---|---|---|
| 1. Photo storage in the Worker | "The Worker" in full: the routes, the tables, references, collection, the photo quota, the limit, a library upgraded, the tests added; the wizard's four stages and its test | #149, #163 |
| 2. Blobs and sealed photos in the protocol and the in-memory server | "The sealed photo" with its vectors, "Blobs on the wire", `put_blob` and `get_blob`, `sync-test-server`'s blobs, the nine contract scenarios against both servers | 1; #152 |
| 3. The four kinds in the library file | "Tables" for the library file: the step, `unsynced_changes` made again, the eleven triggers, what is queued; `Content` for the four kinds, which rows are records, their writes in `ApplyRemoteChange` and the part transaction's reads | #196, #207, #208; 4.3's tickets 2 and 11 |
| 4. Transcriptions, runs and generations sync | Their three payloads with the vectors, the part's step for `sync_records`, "Merging", "What a record waits for", the batch order, "Hidden notes"; the scripts for a transcription on B without its photos, a rerun and a switch | 3; #154, #206; 4.3's tickets 8 and 13 |
| 5. Pages and their photos upload | The page's payload, `sync_photos`, "Uploading", a shared order key, the full photo quota; the scripts for pages on two devices, a crash and a lost reply | 2, 4 |
| 6. Photos fetched on demand | "Fetching": `FetchPhoto`, `PhotoFetched`, `PagePhotos`, `ReadPagePhotos`, the dialog's grid, step 3a and reason 16; the scripts for a fetch, a lost photo and a run on B | 5; 4.3's ticket 12 |
| 7. Photo uploads paced | "Pacing": `sync_photo_uploads`, the two statuses and their words, the round serving notes between photos | 5 |
| 8. The generation run claim | "The generation run claim" in full, on the claim 4.3 writes and clears: `AgreeOn`, steps 0 and 6a, `ReadRunQueue` sent again after a remote change, the strip on other devices, quiet and taking over, storage's refusals, `Background` held | 4; 4.3's tickets 11, 13 and 15 |
| 9. Deleting a transcription for good | "Deleting for good": the pointing rule, the delete with the last note, the deletions' order, a refused deletion and the transcription coming back; joining and a pull from 0 with the four kinds | 5; #155 |
| 10. The converted library's photos | "The converted library's photos", on the Mac, and its first paced upload | 5, 7; #213; 4.3's ticket 14 |
| 11. Closing checks | "Testing" in full, the generated runs, `livetree task sync-worker` and `end-to-end` with a transcription on two devices, the Mac and the iPhone with the owner's Worker, "Budgets", the rows for `docs/not-yet.md`, and what "What the other notes hold for this one" leaves open written into those notes | every other |

Tickets 1 and 3 block nothing of each other and are built side by side, as are 6, 7, 8 and 9 once 5 is in.

**What each ticket measures.**

| Ticket | Measures |
|---|---|
| 1 | Rows written by an upload, 7, and by a page from start to end, at most 15, through the test build's count. On the owner's Worker, by the wizard's photo check: the time to put and to get 5,243,025 bytes, written into this note |
| 2 | Sealing and opening a photo of 5 MiB: each within its budget |
| 3 | The cold open and saving 3 blocks with 3,000 pages and 400 generations in the file: each within its budget. The step on that file: its time, written into this note |
| 4 | Writing a remote change of one generation of 100,000 bytes and its 40 blocks, beside the same blocks without it, and taking it in: the two budgets |
| 5 | A keystroke and a save while 100 photos of 2 MiB upload to the in-memory server: within 3 ms. The most memory the sync thread holds |
| 6 | From `FetchPhoto` to the file in place for 5 MiB on the in-memory server: within 60 ms without the request |
| 7 | With 2,840 photos queued: the time from a save to its push, at most one photo's upload |
| 8 | The requests and rows a run of 23 requests adds for its claim: 2 pushes of the run and 24 pulls that write nothing |
| 9 | Deleting for good the last note of a transcription of 180 pages: within 10 ms on the storage thread |
| 10 | On the Mac: preparing a held photo, and a day's 2,000 uploads from start to end on the owner's link, with the free plan's rows written that day read from the dashboard |

**Rows this note adds to `docs/not-yet.md`**, each by the ticket that leaves the thing out:

| Row | Ticket |
|---|---|
| A kept photo is never evicted: a device holds every photo it took or looked at until the transcription is deleted for good | 6 |
| The original and the cropped photo stay on the device that took the photo, so a page can be cropped again only there | 6 |
| A photo's upload or fetch holds the sync thread: notes wait for the photo under way | 5 |
| A build older than 4.4 stops pulling at the first page it meets; nothing tells the person to update the other device | 2 |
| A generation over 1,000,000 bytes, which only the conversion of #184 can have made, is not pushed, so another device shows its notes with no original, and shows them when their run does not show | 4 |
| During a pull from 0, notes of runs that are not showing are in the notebook until their generations arrive | 4 |
| A takeover in the instant between another device agreeing on its claim and committing lets both read the same pages (open question 0010) | 8 |
| Quiet compares two devices' clocks; a clock ten minutes ahead sees a live run as quiet | 8 |
| A run waits for the sync server before it sends and before each commit, so it cannot go on while a provider can be reached and the sync server cannot | 8 |
| Continue on a run that another device released in the same moment leaves it paused; the person presses again | 8 |
| A transcription whose generated text was all edited away, with its notes kept, is never deleted; nor is one that holds notes of runs not showing, which nothing can delete for good (4.6) | 9 |
| A note deleted for good on one device and edited on another comes back with its text, and its transcription only from a device that still holds it; the deleting device's originals are gone | 9 |
| A photo brought back with its transcription after the Worker collected it is lost unless the device that brings it back holds the file | 9 |
| A device that leaves a younger library does not first fetch the photos it lacks from it; a photo only that library held is lost with it | 9 |
| Telling a full photo quota from any other refusal: it shows "Sync unavailable" | 5 |
| A held photo of the converted library that cannot be prepared stays in the holding folder and is only logged | 10 |

The rows that 4.2 and 4.3 added "until 4.4" are removed by tickets 4, 5 and 9, and Phase 3's row on a record
over 1 MiB gains the generation as its second example.
