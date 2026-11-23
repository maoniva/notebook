# Transcribing

Everything between "Transcribe Photos…" and the notes a generation run made, on one device: where a page's photos
are kept, what the tables of `docs/design/generated-text.md` gain, the transcription dialog, the provider keys and
the prompt editor in the settings pane, the five providers and the thread that calls them, the reply grammar and
its parser, the generation run and its states, and how a generation becomes notes. It is the design note Phase
4.3's spec asks for (#187), written before any of its code.

The owner's decisions of 22 November 2026 govern it and are in the spec; this note does not repeat their reasons.
It settles what the spec lists under "Things this spec assumes" and leaves to design, and says where it departs
from an assumption. The words are `GLOSSARY.md`'s, under "Transcription".

The design is fresh (ADR 0001). `docs/research/old-app-sync-transcription.md`, section 6, and the two reading
reports on #169 say how the Swift app behaved; where this note agrees with it, the reason given here is the reason.

**What it stands on.** `docs/design/generated-text.md` (4.2): the tables, the generation's text, sources,
annotations and the edits on them, as that note was amended to hold what this one asked of it ("What 4.2's note
holds for this one"). `docs/design/settings.md` (4.1): the model of settings, the settings pane, the
kit's `Panel` and `Form`. `docs/design/sync.md`: the host's key store, the remote change and the undo cut.
`docs/research/transcription-providers.md` (#179) and `docs/research/photos-from-a-rust-host.md` (#178). The first
build ticket checks each against the code on `main` and corrects this note where they differ.

**What the later note asked of it.** The note on transcriptions across devices (4.4) was written after this one
and listed what it needs here. What changes a column, a request or a rule that 4.3 builds anyway is in this note
now, before any of it is built: the generation run claim's two columns and the claim each request that makes a
run active takes, the open pausing the runs claimed here, a run reading forward, what `ReadRunQueue` answers, the
commit's limit on a generation's size, and `RemoveRun` removing a transcription it leaves empty. What only a
second device gives a meaning to is left to 4.4 by name, where it would go.

**What the last note asked of it.** The note on the info sidebar and the transcription viewer (4.6,
`docs/design/info-sidebar-and-viewers.md`) was written last and found four things it needs that 4.3 needs first.
They are in this note now, before any of it is built: how a photo is drawn at all, which the dialog's grid is the
first to need ("Drawing a photo"); a model's name for a person beside its price ("The providers"); the scene
words for a run's options and a generation's provider ("Scripts"); and the subtitle of the dialog opened by Add
Pages and by Rerun ("The transcription dialog").

**What it leaves to later notes.** The four record kinds, photo blobs, agreeing on the generation run claim between
devices and deleting a transcription for good (4.4, #188); the alt popover, the date popover and Preselect Obvious
Alts on a run already made (4.5, #191); the info sidebar's transcription row, its menu and the transcription viewer
(4.6, #193).

**No decision record.** Nothing here contradicts one. ADR 0006 is kept by the additions under "What the host
contract gains", ADR 0008 by the provider calls running on threads of their own, ADR 0003 and ADR 0014 by a
generation reaching the open library as a remote change does.

## Words this note uses

These are for how the code is built, and stay out of the glossary.

- **Reply**: the text a provider sent back for one request, before it is a generation. `GLOSSARY.md` avoids the
  word for a generation; here it names only what the parser is given.
- **Original**: a photo as it arrived from the camera, the photo library or a file, unchanged.
- **Page photo**: the photo of a page as it is sent to a model and, from 4.4 on, synced: upright, at most 2,576
  pixels on its long edge, JPEG. The spec's "prepared page".
- **Cropped photo**: the page photo cut to the paper, made from the original on the device that holds it.
- **Waiting page**: a page a person chose in the transcription dialog that no run may read yet. Start and Add make
  it an ordinary page.
- **First request**, **continuation**: a request that continues no earlier text, and one that does.
- **Sending run**: the one active run whose requests are being sent. Every other active run waits its turn.
- **Provider call**: one HTTPS request to a provider and its answer.
- **Recorded provider**: what stands in for the network in tests, answering each provider call with a fixed reply.

## The decisions in one table

| Question the spec left | Answer | Where |
|---|---|---|
| Where photos live | A folder `transcriptions` beside the library file, a folder for each transcription, three files for each page named by the page's id | "Photos on the device" |
| What a page's row holds of its photo | When it was added, whether it is waiting, and the page photo's size | "Tables" |
| What a crop is | Four corners kept on the device and a cropped photo made from the original; the page photo is never cropped | "Cropping" |
| Where a run's options and state live | Columns of `generation_runs`; a finished run is one stored as finished that still has no page unread | "Tables", "The states of a run" |
| Where the choices live | Settings of the reach every device, held by the library; a provider key in the host's key store, one item for each provider | "The choices", "Provider keys" |
| Where a provider's JSON lives | `model-providers`, a kit crate of plain data with the network behind one trait | "The providers" |
| Which thread calls a provider | A thread for each provider call, in `model-providers-net` | "The provider thread" |
| How a reply becomes a generation | A parser in `notebook-transcribing` writes 4.2's `parsed` value and sets its flag 4 | "The reply grammar", "What 4.2's note holds for this one" |
| How a generation becomes notes | A pure plan, then one storage request, taken into the open library as a remote change is | "From a generation to notes" |
| What a request in flight does at Pause | It is abandoned and its answer dropped | "Pause, Continue and Cancel" |
| What `generations.prompt` holds | Every text of the request but the image labels | "A request" |
| What a part of a date written `??` gets | Today's value, guessed | "Dates" |

## Where the code lives

Four crates are added. The layers, as `layers.toml` would hold them with 4.1's and Phase 3's crates in place:

```
5  notebook-app
4  notebook-toolbar    notebook-notes-sidebar    notebook-info-sidebar    notebook-settings-pane    notebook-transcription-dialog
3  notebook-editor     notebook-drawing     interface-kit    notebook-sync
2  notebook-library    notebook-view        text-layout      host-contract    notebook-sync-contract    notebook-transcribing
1  notebook-editing    notebook-store       notebook-settings    notebook-merge    drawing
0  notebook-model      geometry             sync-protocol    model-providers

adapters:  … notebook-store-sqlite    notebook-sync-net    model-providers-net
kit:       … model-providers    model-providers-net
```

| Crate | Owns | Must not contain |
|---|---|---|
| `model-providers`, new, a kit crate | The five providers as plain data: a provider call turned into an HTTP request and an HTTP reply turned into an answer or a failure; the list of a provider's models; each provider's limits; the price table, with a model's name for a person; removing a key from text. The trait `ProviderTransport`, which the network and the recorded provider stand behind. | Input or output, threads, time, Notebook types |
| `model-providers-net`, new, an adapter | A thread for each provider call: reads the photos, sends the request through ureq over rustls, and wakes the app with the answer | Request shapes, parsing |
| `notebook-transcribing`, new | The reply grammar and its parser; the previous text of a continuation; which pages go in a request; the plan that turns a generation into notes and blocks; the rules of a run as a state machine with no input or output; the cost estimate; the default prompts; the words of the dialog's subtitles | Input or output, threads, JSON, a provider's name for anything |
| `notebook-transcription-dialog`, new | What the transcription dialog and the progress strip show, built from kit controls that name actions | Another part's state, where the dialog lies |
| `notebook-editing` | `preselect_alts`, the preselecting of one block's alts, which 4.5's Preselect Obvious Alts calls too ("From a generation to notes", rule 6) | |
| `notebook-settings` | The settings of "The choices" | |
| `notebook-store` | The columns and the table below, the requests of "Storage's requests", the upgrade step, and removing photo files with their rows | Decoding a photo |
| `notebook-library` | Taking a committed generation into the open library | |
| `notebook-settings-pane` | Two modules: Provider keys and Development | |
| `notebook-editor` | The actions of "Actions", and the dialog's open state in the interface model | |
| `notebook-app` | Carries out what the run's state machine asks: storage requests, provider calls, host services. Keeps the decoded photos | |
| `drawing` | `Bitmap`, and `DisplayItem::Bitmap` ("Drawing a photo") | Decoding |
| `drawing-vello` | Drawing a bitmap on both targets, by the paint it already draws an emoji's picture with | |
| `interface-kit` | A grid, a concealed text field, a menu on a button's press and hold, a progress strip, placing a bitmap to fit or to cover | |
| `host-contract` and the hosts | "What the host contract gains" | |
| `notebook-test-support` | The recorded provider, the script steps, literal photos | |

- **Why the providers are a kit crate.** A provider call is prompts and photos in and text out; nothing in it is a
  note. Kept below every Notebook crate it builds once and beside them, as `sync-protocol` does, and rule 7 checks
  it for the web and Android. `serde_json` is listed for it under `[[heavy]]`, and ureq and rustls for
  `model-providers-net`, in `layers.toml`.
- **Why not `notebook-sync-net`'s thread.** That crate is the sync engine's (rule 12), and the app may not depend
  on it. The two adapters share the libraries and no code.
- **Why `notebook-transcribing` is one crate.** The grammar, the request and the commit are three views of one
  contract: what the prompts ask for, what the parser accepts, and what a note receives. A change to one is checked
  against the others in one crate's tests. It is deep in the sense of `mattpocock-skills:codebase-design`: the app
  hands it answers and takes back what to do next, and the grammar, the join rule, the queue and the carry stay
  behind that.

`notebook-model` gains `ClaimId` and the most bytes a generation may hold ("From a generation to notes").

### The interface of `notebook-transcribing`

A starting point for the tickets that build it; the split of what is behind it is the decision.

```rust
/// A reply in, the generation's parsed value out, or why it cannot be read.
pub fn parse_reply(reply: &str, pages_sent: usize, generation: GenerationId, today: CalendarDay)
    -> Result<ParsedGeneration, UnreadableReply>;

/// The texts and photos of the next request of a run, from what storage read.
pub fn plan_request(next: &NextRequest, prompts: &Prompts, limits: &ProviderLimits) -> PlannedRequest;

/// The notes and blocks a generation adds, from the run's tail as storage read it.
pub fn plan_commit(answered: AnsweredRequest, tail: &RunTail, ids: &mut dyn MakeIds, time: Time)
    -> Result<GenerationCommit, GenerationTooLarge>;

/// What a run will cost, by the same plan a run uses.
pub fn estimate(pages: &[PageSize], continues: bool, options: &RunOptions, prices: &PriceTable) -> Estimate;

/// Every run that is active or paused, and which is sending.
impl RunQueue {
    pub fn take(&mut self, input: RunInput, time: Time) -> Vec<RunStep>;
    pub fn strip(&self) -> Option<StripContent>;
}
```

`RunInput` is a person's Start, Pause, Continue or Cancel, an answer from storage, a provider's answer, the key
store's answer, the app leaving the screen, or the system ending its background work. `RunStep` is a storage
request, a provider call, a key store read, a request for background work, or a failure to show. `notebook-app`
carries the steps out and feeds the answers back, so a test steps a whole run with literal inputs and no thread, as
the multi-device harness steps `SyncRounds`.

## Photos on the device

Photos are files, not rows: a library with 3,000 pages would otherwise be several gigabytes in one SQLite file,
copied whole before every upgrade step.

```
<the library file's folder>/
    library.sqlite
    transcriptions/
        arrivals/                              photos the host has written and storage has not yet taken
        <transcription id>/
            <page id>.original                 the original, as it arrived, whatever its format
            <page id>.jpg                      the page photo
            <page id>.cropped.jpg              the cropped photo, when a page was found
```

- **Ids are written as a UUID is**, in lower case with hyphens.
- **Beside the library file**, so a test's library under `/var/tmp/notebook-rust/` has its photos under the same
  folder and a run that passes removes both.
- **Named by id, so no column holds a file name.** Whether a device holds an original is whether the file is there.
  From 4.4 on a photo fetched from the server is written as `<page id>.jpg` in the same folder, and nothing here
  changes for it (#188, "where kept photos live on disk").
- **The original has no extension.** Both ways of decoding (below) tell a format from the file's first bytes.
- **`notebook-store` owns the names**: `PhotoFolder::file(transcription, page, PhotoFile) -> PathBuf`, a pure
  function of the folder the program opened the library in. The app reads paths from it to hand to a host and to
  the provider thread.

**Who writes what.**

| Step | Who | How |
|---|---|---|
| A photo arrives | The host | Writes it into `arrivals/` under a name of its own and tells the app ("What the host contract gains") |
| It becomes a waiting page | The storage thread, `AddWaitingPages` | Makes the transcription's folder, renames the arrival to `<page id>.original`, then inserts the row |
| It is prepared | The host, `PreparePhoto` | Reads the original and writes `<page id>.jpg` through a new name and a rename |
| Its size is known | The storage thread, `SetPagePhoto` | Updates the row |
| It is cropped | The host, `CropPhoto` | Writes `<page id>.cropped.jpg` the same way; storage then writes `page_crops` |
| A page or a transcription is removed | The storage thread | Deletes the rows, commits, then removes the files |
| A photo is sent | The provider thread | Reads the file it was given the path of |

- **The row is the truth and a file may be missing.** A file is written before its row and removed after it, so a
  crash leaves at worst a file with no row. `ReadWaitingPages`, which the dialog sends as it opens, removes every
  file in `arrivals/` and every file of a waiting page's folder that no row names. Nothing is swept at launch.
- **A page whose photo file is missing** is drawn as "Photo unavailable", and a run that reaches it pauses. 4.4
  makes that an ordinary state, a photo not yet fetched, and rewords reason 16's line for it.
- **A waiting page whose row has no size** is one whose preparing did not finish. The dialog asks for it again when
  it opens.

### Preparing

A photo is turned upright, its long edge brought to at most 2,576 pixels with the aspect ratio kept, and written
as JPEG at quality 0.8.

| Host | With |
|---|---|
| iOS, macOS | ImageIO, in `host-apple`: `CGImageSourceCreateThumbnailAtIndex` with the transform and the size, `CGImageDestination` at 0.8 |
| Linux, the test host | `image` 0.25.10 with the features `jpeg`, `png`, `webp` and `tiff` alone, in `host-shared`: the orientation from Exif, `apply_orientation`, `resize` with `Lanczos3`, `JpegEncoder::new_with_quality(80)` |

- **A photo that cannot be decoded is refused**, and the dialog says "This photo could not be read." On Linux a
  HEIC file is such a photo, and its message is "HEIC photos cannot be read on Linux. Convert it to JPEG first."
  The host tells a HEIC file by its `ftyp` box and answers `NotPrepared(UnsupportedFormat)`. A refused photo's
  waiting page and original are removed.
- **A page photo over 5 MiB is refused** with the same first message. A JPEG of 2,576 by 2,576 at quality 0.8 is
  about 2 MiB at its worst, so the limit guards the providers' and has no ladder of lower qualities behind it.
- **The two encoders differ**, so a page photo's bytes depend on the platform that prepared it. Nothing compares
  them: a page photo is made once, on the device that took the photo, and 4.4 sends those bytes.
- **Off the interface thread.** Each host prepares on a thread of its own and answers by the service's reply.
- `image` is a new library: `docs/architecture.md`, "Libraries", gains "Decoding and encoding photos on Linux |
  image | `host-shared`, `host-linux`, `host-test`", and `layers.toml` a `[[heavy]]` entry of the same three.

### Cropping

Cropping changes what is sent, never what is kept.

- **The page photo is never cropped.** It is the one photo of a page that 4.4 syncs, write-once (#188), and #193
  has the viewer draw "the crop as a dashed outline on it" on the device that holds the original. So a crop is
  data beside the page: four corners, and a cropped photo made from the original.
- **A run with Crop pages on sends the cropped photo of each page that has one**, and the page photo of every
  other page. A page has none when no page was found in it, when the host cannot crop, or when this device does
  not hold its original. So Crop pages can be turned on or off for a rerun on the device that took the photos, and
  a run continued elsewhere sends page photos. Nothing fails for the lack of a crop.
- **When.** With Crop pages on in the dialog, each page with no `page_crops` row is sent to `CropPhoto`, a few at a
  time, and the grid draws the cropped photo as each arrives. Start does not wait for them: a page still without
  one when its request is built is cropped first, and the run's "preparing" shows in the strip's details.
- **The rule** is the spec's: Vision's `VNDetectDocumentSegmentationRequest`, kept when its confidence is at least
  0.8 and the quadrilateral covers at least 0.3 of the photo, then `CIPerspectiveCorrection`, then the size and
  quality of "Preparing". `host-apple` holds it for both Apple hosts.
- **Corners** are eight 16-bit numbers, little-endian: x then y of the top left, top right, bottom right and bottom
  left corner, each a fraction of the upright original's width or height times 65,535, with the origin at the top
  left. A page whose corners are the photo's own, top left `0, 0` to bottom left `0, 65535`, is
  `0000 0000 ffff 0000 ffff ffff 0000 ffff`.
- A host that cannot crop reports so, and the dialog shows no Crop pages row ("What the host contract gains").

## Drawing a photo

The grid's thumbnails are the first photos the app draws: until now the display list holds shapes and glyphs.
4.6's transcription row, its viewer and its gallery draw photos by the same three things, so they are built
once, here, with every size the later ones ask for.

**A bitmap in the display list.**

```rust
/// Decoded pixels: `width × height × 4` bytes, red, green, blue and alpha, the colours multiplied by the alpha.
pub struct Bitmap { pub id: BitmapId, pub width: u32, pub height: u32, pub pixels: Box<[u8]> }
pub struct BitmapId(pub u64);       // made with the bitmap and never reused while the program runs

DisplayItem::Bitmap { bitmap: Arc<Bitmap>, rect: Rect }
```

- The item draws the whole bitmap into `rect`, scaled, with the sampling `drawing-vello` already gives an emoji's
  picture. A part of a bitmap or a rounded corner is the item inside a `Clip`, which exists.
- **Two display lists that name the same bitmap are equal by its id**, so a test compares a frame without
  comparing megabytes, and the pixels are asserted through a stored image where they matter.
- **On the graphics card** the renderer keeps one texture for each id, made the first time a frame names it, and
  lets go of the textures whose bitmaps no `Arc` holds any more when a frame ends. On the processor the pixels are
  the paint's.
- **It is plain data**, as the rest of the list is: nothing in `drawing` decodes anything.
- A bitmap crosses the host contract inside the frame's display list, shared by its `Arc`: megabytes are not
  copied for a frame.

**A host service that decodes**, `DecodePhoto` ("What the host contract gains"): decode this file so that its
longer edge is so many device pixels, or its own size where that is smaller, upright, off the interface thread.

| Host | With |
|---|---|
| iOS, macOS | ImageIO in `host-apple`: `CGImageSourceCreateThumbnailAtIndex` with the transform and the size, which decodes at a reduced size without the whole photo in memory |
| Linux, the test host | The `image` library in `host-shared`, as "Preparing" has it: a JPEG decoded at the nearest of its eighths above the size, then `resize` with `Triangle` |

It is a host's because decoding is where the platforms differ, as preparing is ("Options weighed": "the storage
thread decoding photos"). The test host answers when a script says `photos are decoded`.

**Decoded photos, kept by `notebook-app`.** `DecodedPhotos` is the one place that holds bitmaps. It is asked for
one of a page's photos, the page photo or the cropped photo, at a size; it answers the bitmap it holds or none,
and sends `DecodePhoto` when it holds none.

- **Sizes** are four: 128, 512, 1,024 and 2,576 on the longer edge. A photo is asked for at the smallest that is
  at least the device pixels it is drawn at. While a larger one is decoded, a smaller one already held is drawn
  scaled up, so a photo sharpens and is never blank once it has shown. The grid asks for the two smallest; the
  other two are 4.6's viewer's and gallery's.
- **At most two decodes are out at once**, the newest ask first, and an ask whose photo is no longer wanted when
  its turn comes is dropped. So a fast scroll through 180 pages decodes the few that are in view when it rests.
- **It holds at most 64 MB of pixels**, and at most one bitmap of 2,576, which is up to 26.5 MB. Past that it lets
  go of the bitmap drawn longest ago, never one the last frame drew. A bitmap of 128 is 65 KB at most, one of 512
  1 MB and one of 1,024 4 MB.
- **Which file** is `PhotoFolder`'s path for that page and that photo. The bitmaps of a file are let go when the
  file is written again or removed: a page replaced or removed, and a cropped photo that arrives.
- **A photo that cannot be decoded**, or whose file is missing, is answered `Failed(Refused)`, kept as such until
  its file is written, and drawn by its user as "Photo unavailable".

**In the kit**, `place_bitmap(bitmap, rect, BitmapPlacing::Fit | Cover)` gives the display items that draw a
bitmap inside a rectangle whole, or covering it about its middle inside a clip, with rounded corners. A grid
cell's thumbnail is placed to fit, on `secondary_fill` until its bitmap has come.

## Tables

4.3 adds to three of 4.2's tables and adds one. One upgrade step, by the rules of `docs/design/storage.md`,
"Upgrading a file"; it takes the next library file version after 4.1's and 4.2's steps. The SQL below, the step and
every query in this note were run on SQLite 3.46.1 against the tables of `docs/design/generated-text.md`.

```sql
CREATE TABLE generation_runs (
    run_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    transcription_row INTEGER NOT NULL REFERENCES transcriptions (transcription_row) ON DELETE CASCADE,
    created INTEGER NOT NULL,
    state INTEGER NOT NULL CHECK (state BETWEEN 0 AND 2),
    active_since INTEGER CHECK ((state = 0) = (active_since IS NOT NULL)),
    claim_id BLOB CHECK (length(claim_id) = 16 AND (state = 0) = (claim_id IS NOT NULL)),
    claimed_here INTEGER NOT NULL DEFAULT 0 CHECK (claimed_here IN (0, 1) AND (claimed_here = 0 OR state = 0)),
    pause_reason INTEGER CHECK ((state = 1) = (pause_reason IS NOT NULL)),
    pause_detail TEXT CHECK (pause_detail IS NULL OR state = 1),
    pause_until INTEGER CHECK (pause_until IS NULL OR state = 1),
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    thinking TEXT NOT NULL,
    pages_per_request INTEGER NOT NULL CHECK (pages_per_request BETWEEN 1 AND 64),
    split_into_notes INTEGER NOT NULL CHECK (split_into_notes IN (0, 1)),
    crop_pages INTEGER NOT NULL CHECK (crop_pages IN (0, 1)),
    resolve_confident_alts INTEGER NOT NULL CHECK (resolve_confident_alts IN (0, 1))
) STRICT;

CREATE INDEX generation_runs_of_transcription ON generation_runs (transcription_row, created, id);
CREATE INDEX generation_runs_claimed_here ON generation_runs (active_since, run_row) WHERE claimed_here = 1;

CREATE TABLE transcription_pages (
    page_row INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE CHECK (length(id) = 16),
    transcription_row INTEGER NOT NULL REFERENCES transcriptions (transcription_row) ON DELETE CASCADE,
    order_key BLOB NOT NULL CHECK (length(order_key) > 0 AND substr(order_key, -1) <> x'00'),
    added INTEGER NOT NULL,
    waiting INTEGER NOT NULL CHECK (waiting IN (0, 1)),
    photo_bytes INTEGER CHECK (photo_bytes BETWEEN 1 AND 5242880),
    photo_width INTEGER CHECK (photo_width BETWEEN 1 AND 2576),
    photo_height INTEGER CHECK (photo_height BETWEEN 1 AND 2576),
    CHECK ((photo_bytes IS NULL) = (photo_width IS NULL) AND (photo_bytes IS NULL) = (photo_height IS NULL))
) STRICT;

CREATE UNIQUE INDEX transcription_pages_in_order ON transcription_pages (transcription_row, order_key);

CREATE TABLE page_crops (
    page_row INTEGER PRIMARY KEY REFERENCES transcription_pages (page_row) ON DELETE CASCADE,
    corners BLOB CHECK (length(corners) = 16)
) STRICT;
```

### `generation_runs`

| Column | Why |
|---|---|
| `state` | 0 active, 1 paused, 2 finished. The numbers are fixed forever. |
| `active_since` | When the run last became active, by Start, Continue, Add or Rerun. The sending run is the run claimed here with the earliest; the rest wait in that order. |
| `claim_id` | The generation run claim: 16 random bytes made as an id is, new each time the run becomes active, and present exactly while it is, with `active_since` as its time. |
| `claimed_here` | 1 while this device holds the claim. It is cleared with the claim. |
| `pause_reason` | Why it is paused: a number of "Failures", fixed forever. |
| `pause_detail` | The provider's or the parser's own words for the pause, with any key removed, at most 500 characters. |
| `pause_until` | For a rate limit, the time before which the provider asked for no request. |
| `provider`, `model`, `thinking` | What the run's next request is sent with, as the texts `generations` holds: a provider is `anthropic`, `openai`, `gemini`, `xai` or `openrouter`; thinking is `low`, `medium` or `high`; a model is the provider's own id for it. |
| `pages_per_request`, `split_into_notes`, `crop_pages`, `resolve_confident_alts` | The run's other options. `resolve_confident_alts` is the dialog's "Preselect obvious corrections". |

- **The options are the run's own, and Continue may change them.** Start writes them from the dialog; Continue
  opens the dialog at Options (#187) and writes what it holds then. Each generation still records the provider,
  the model and the thinking it was sent with (4.2), so a run's history is in its generations and the run holds
  only what comes next. Add uses the run's options as they stand, which are its last generation's unless a
  Continue changed them since (#193).
- **The claim is stored before anything syncs.** 4.4 sends a run to other devices, where each time a run becomes
  active must be unlike every other and a run this device sends must be told from one active elsewhere (its
  note, "The generation run claim"). Both columns are written by the requests 4.3 builds, so they are in this
  step and 4.4 makes no table again. Until then every claim is this device's: `claimed_here` is 1 exactly while
  `state` is 0, and nothing reads `claim_id`. `generation_runs_claimed_here` is the index of the runs this device
  is sending or keeping in turn.
- **The prompts are not a run's.** Each request takes the two prompts as the settings hold them when it is built,
  and the generation records what was sent. A person who edits a prompt while a run is paused means the rest of
  the run to use it.
- **Finished is stored and checked.** The commit that leaves a run no page ahead ("Storage's requests") stores 2. A
  run stored as finished that has a page no generation of it names, because pages were added since, **reads as
  paused** with the reason More pages. The store applies that to every read of a run, so no write has to visit other
  runs when pages are added, and 4.4, where pages arrive from other devices, needs no rule of its own for it.
- **Runs made before this step** (4.2's test libraries and the conversion of #184): finished when its generations
  name every page, and otherwise paused with the reason Set aside, which keeps it out of the progress strip. Its
  provider, model and thinking are its newest generation's, or empty; 8 pages a request, split on, the rest off.
- **4.2's own inserts of a run and of a page**, in `notebook-test-support`, in its scene lines and in the
  conversion, write only 4.2's columns (4.2, "`generation_runs`"). The ticket that builds this step makes them
  write what the step gives such a row, so a library written after the step equals one upgraded by it.

### `transcription_pages`

| Column | Why |
|---|---|
| `added` | When the page was chosen. |
| `waiting` | 1 for a waiting page. No run reads it and no count of a run's pages holds it. |
| `photo_bytes`, `photo_width`, `photo_height` | The page photo's size in bytes and pixels, or null while it is not prepared. They size a request with no file read, and lay the grid out before a photo is decoded. |

- **A waiting page is how the dialog keeps pages before Start and before Add** with one table: a transcription
  that is not started is one with no run, all of whose pages wait; pages chosen for Add wait beside the pages a
  run has read. Start and Add clear the flag in the transaction that starts the run. 4.4 syncs the pages that do
  not wait, which is its "a not-started transcription stays on its device" (#188) with no rule of its own.
- **A page that does not wait and has no size** is one whose photo this device never had: a page the conversion of
  #184 made, until 4.4 brings its photo. The step sets `waiting` to 0 for the pages of a transcription that has a
  run and 1 for the rest, and `added` to the transcription's `created`.
- **The page photo's digest**, which a page's record carries (#188), is not a column here. 4.4's note keeps it
  with the sync engine, the one reader it has.

### `page_crops`

One row for each page this device has looked for the paper in: its corners, or null when no page was found, so the
same photo is not searched twice. It stays on the device and is never rebuilt from anything else.

### `transcriptions`

Unchanged. `showing_run_id` is written by Start, by a rerun that finishes and by `RemoveRun` ("The generation
run"). `notebook_row` is where a transcription's notes are made: Start writes the current notebook into it,
and every later commit makes its notes there. When that notebook is gone, the next Continue, Add or Rerun writes
the current notebook.

**The transcription that is not started** is the one with no run. There is at most one: "Transcribe Photos…"
reopens it. Should a file hold several, the newest by `created` is the one, and Discard removes it and shows the
next.

## The choices

The dialog's choices are settings in 4.1's model (`docs/design/settings.md`, "The settings"), with the reach every
device, held by the library; a notebook may hold none. `notebook-settings` declares them, and 4.1's tables,
records and merge rule carry them with no change.

| Name | Value | Default |
|---|---|---|
| `transcription_provider` | text: a provider's text | `anthropic` |
| `transcription_model_anthropic`, `…_openai`, `…_gemini`, `…_xai`, `…_openrouter` | text: a model id, or empty | empty: the compiled preferred id when the list holds it, else the newest listed |
| `transcription_thinking` | text: `low`, `medium`, `high` | `medium` |
| `transcription_pages_per_request` | a number, 0 to 64 | 0: the provider's own number |
| `transcription_crop_pages` | a number: 0 off, 1 on | 0 |
| `transcription_resolve_confident_alts` | a number: 0 off, 1 on | 0 |
| `transcription_photo_prompt`, `transcription_continuation_prompt` | text, or empty | empty: the default prompt |

- **Split into notes is not a setting.** It is on each time the dialog opens (#187).
- **A model id the provider no longer lists** is shown as chosen with "no longer offered" beside it, and Start is
  disabled until another is chosen. The stored value stays, by 4.1's rule for a value the app no longer offers.
- **A prompt equal to its default is stored as cleared**, so a later build's better default reaches a person who
  never edited theirs.
- The settings pane shows none of these but the prompts.

## Provider keys

A provider key is an item of the host's key store (`docs/design/sync.md`, "The host's key store"), in the store
`SecretStore { service: "<the app's identifier>.provider-key", shared: true }`, with the provider's text as its
account and the key's UTF-8 bytes as its secret. On Linux that is the file `provider-keys/<provider>` in the data
folder. Tests on the Mac and the iPhone pass `…test-provider-key`.

| The host's `secrets` | What the section shows |
|---|---|
| `Shared` | A row for each provider. Remove asks "Remove the Anthropic key? It is removed from every device that shares your keychain." |
| `DeviceOnly` | The same rows. Remove asks "Remove the Anthropic key from this device?" |
| `Unavailable` | One line, "Keys cannot be kept on this device.", and no rows. The dialog's Start is disabled with the same line. |

**The section** is a module of `notebook-settings-pane`, titled "Provider keys", after Sync. A row is a provider's
name, its status, and its buttons:

| Status | Buttons |
|---|---|
| "Not set" | "Add Key…" |
| "Key saved" | "Replace…", "Remove" |
| "Checking…" | none |
| "Key not accepted", "Could not check the key" | the field stays open |

- **"Add Key…" and "Replace…"** open a concealed text field in the row with Save and Cancel. Save is disabled
  while the field is empty; the text is trimmed of white space at both ends.
- **Save checks the key first.** It sends the provider's list of models with the typed key ("Models"); OpenRouter's
  list needs no key, so its check is `GET /api/v1/key`. An answer of the list writes the key. A refusal by the
  provider, a 401 or a 403, writes nothing and the row reads "Key not accepted". Any other failure writes nothing
  and the row reads "Could not check the key", since a key that was never checked must not look saved; the field
  keeps its text so Save can be pressed again.
- **Writing.** The key store never overwrites an item. Add is `WriteSecret`; `SecretAlreadyThere`, a key another
  device saved in the meantime, is followed by `DeleteSecret` and `WriteSecret` again. Replace is `DeleteSecret`
  then `WriteSecret`. Remove is `DeleteSecret` after its dialog.
- **Reading.** The app reads the store, with `ReadSecrets`, when the section first shows, when the dialog's
  Options first shows, when a run is about to send a request and holds no key, and when the app returns to the
  screen while any of those is showing. Never at launch.

**Nothing gives a saved key back to the interface.** `notebook-app` holds what the key store answered as
`ProviderKeys`, whose keys are `SecretBytes` and print as their count. The interface model, the pane and the dialog
are given one fact for each provider, whether a key is saved. The field's text is the only place a key is ever
drawn, concealed, and it is cleared when the field closes. A key goes to the provider thread inside a provider
call and nowhere else.

**A key is removed from everything a provider sends back** before it leaves `model-providers`: from a failure's
text, a reply's text and anything logged. `remove_key(text, key)` replaces each of these forms with `[key]`:

| Form | For the key `sk-ant-Ab+/9=?` |
|---|---|
| Plain | `sk-ant-Ab+/9=?` |
| JSON, with `/` escaped | `sk-ant-Ab+\/9=?` |
| URL, percent-encoded | `sk-ant-Ab%2B%2F9%3D%3F` |
| Base64, standard and URL-safe, with and without padding | `c2stYW50LUFiKy85PT8=`, `c2stYW50LUFiKy85PT8` |
| Base64 of `Bearer ` and the key | `QmVhcmVyIHNrLWFudC1BYisvOT0/` |

A key shorter than 8 bytes is not looked for, so that a mistyped key of a few letters cannot blank out a reply.

## The prompts

Two prompts, **photo** and **continuation**. Their defaults are constants of `notebook-transcribing`, copied word
for word from the Swift app's `TranscriptionPromptDefaults`, in `Sources/NotebookEngine/Library/` of that app, by
the ticket that builds the parser, with a test that fails when either changes without its stored hash. A change
to a default is proposed to the owner first (#187).

**The Development section** of the settings pane has one row, a worded button "Edit Transcription Prompts…". It
opens the **prompt editor**, a `Panel` of its own over the settings pane:

- Two titled parts, "Photo Transcription" and "Added Pages and Continuation", each a text field of many lines in
  the kit's monospaced type, with a worded button "Reset to Default" that is disabled while the text is the
  default.
- A header with Cancel at its leading end and Done at its trailing end. Nothing is saved as it is typed. Done sends
  `SetPrompts` with both texts and closes; Cancel and Escape close and discard, asking "Discard your changes to the
  prompts?" when a text differs from what was stored.
- **Done is disabled** while either text is empty or white space, or while the continuation prompt does not hold
  `{{previousText}}` exactly once. The reason shows under the part it is about: "The prompt is empty." or "The
  prompt must hold {{previousText}} exactly once."
- The field is the kit's `TextField` with many lines, which Phase 2's field does not have yet: it gains line
  breaks on Return, a scroll view of its own, and Up and Down by line. The ticket that builds the editor adds them
  to `docs/design/controls.md`.

## The transcription dialog

`TranscriptionDialog`, in `notebook-transcription-dialog`: a `Panel` (`docs/design/settings.md`, "What the
interface kit gains") titled "Transcribe Photos", `Centred` at 860 by 600 where the primary pointer is not a finger
and a `Sheet` where it is. `notebook-app` keeps it as it keeps the settings pane.

| Part | Where the primary pointer is not a finger | Where it is |
|---|---|---|
| **Pages** | The leading side, all the width but 320 | The first step, with Next at the header's trailing end |
| **Options** | The trailing 320 | The second step, with Back at the header's leading end |

**It opens in one of four ways**, which decide what it shows:

| Opened by | Pages | Options | The button |
|---|---|---|---|
| "Transcribe Photos…" | The waiting pages of the transcription that is not started. With none, the app first asks for photos: the file chooser, or on a host with several photo sources a menu of them. Cancelling that opens nothing | every choice | "Start" |
| Continue on a run | not shown | every choice, as the run holds them | "Continue" |
| Add Pages on a transcription | Its waiting pages alone, and the same first ask | not shown; the subtitle names the model | "Add" |
| Rerun on a transcription | Its pages, read only | every choice | "Rerun" |

The first is 4.3's own way in. Continue comes from the progress strip, and from 4.6's menu. Add Pages and Rerun
have no way in until 4.6 builds the menu (#187); until then scripts open them by their actions.

**A subtitle** stands at the top of the dialog's first part, in the secondary ink, when it is opened by Add Pages
or by Rerun (#193). Its words are `notebook-transcribing`'s, pure functions of what the dialog read:

| Opened by | Subtitle |
|---|---|
| Rerun | "Makes a new run of this transcription’s 180 pages. Your notes stay as they are until it finishes." |
| Add Pages | "New pages continue “June 17th”, the last note of this transcription, with Claude Sonnet 5.5.": the note preview of the showing run's last note ("A request"), cut at 40 characters with an ellipsis, and the name of the model of the run's options as they stand ("The providers") |
| Add Pages, when the showing run has no note left | "New pages start a new note, with Claude Sonnet 5.5." |

`ReadWaitingPages` for a transcription that has a run answers what the subtitle needs beside the pages
("Storage's requests").

**Pages** is the kit's new `Grid` of the pages in order, each a thumbnail of the page photo, or of its cropped
photo while Crop pages is on, with its number under it; a page still being prepared draws a spinner. A thumbnail
is drawn as "Drawing a photo" says, asked for when its cell comes within one viewport of the grid's viewport.

- A drag moves a page to another place: `MovePage`, which gives it an order key between its new neighbours.
- A page's menu, by a right click or a press and hold, has "Replace…" and "Remove". Replace asks for one photo
  and puts it at the page's place.
- "Add Photos" at the foot asks for more, as the first ask does, and adds them after the last page.
- "Discard" at the foot, for a transcription that is not started, asks "Discard these 12 pages?" and then removes
  the transcription, its pages and their files.
- Each photo is a waiting page from the moment it arrives, so quitting loses nothing.

**Options** is a `Form`:

| Row | Control | Notes |
|---|---|---|
| Provider | a menu button of the five | A provider with no key shows "Add Key…" in place of the Model row, which sends `ShowSettingsAt(ProviderKeys)` |
| Model | a menu button of the provider's models | "Loading…", then the list; on a failure its text and "Retry" |
| Thinking | `Choice`: Low, Medium, High | |
| Pages per request | `Stepper`, 1 to the provider's most | Shows the provider's own number until changed |
| Split into notes | `Switch` | On each time |
| Crop pages | `Switch` | Hidden on a host that cannot crop |
| Preselect obvious corrections | `Switch` | |
| | the cost estimate | "The cost estimate" |
| | the button | Disabled while a page is being prepared, with no key, with no model, or with no pages |

A changed row sends `SetSetting`, so the choice is remembered at once, whether or not the run is started.

## Models

The dialog asks for a provider's list when Options first shows that provider, keeps it until the app quits, and
asks again only on Retry or after that provider's key changes.

| Provider | Request | A model that takes photos | Newest first by |
|---|---|---|---|
| Anthropic | `GET /v1/models?limit=1000` | `capabilities.image_input.supported`, and `lifecycle` is `active` | `created_at` |
| OpenAI | `GET /v1/models` | By name: an id that starts with `gpt-`, and holds none of `image`, `audio`, `realtime`, `tts`, `transcribe`, `embedding`, `search` | `created` |
| Gemini | The models list of the Gemini API, which #179 did not read; the ticket reads it | By name: an id that starts with `gemini-`, and holds none of `image`, `embedding`, `tts`, `live` | The id, greatest first |
| xAI | `GET /v1/language-models` | Its input modalities hold an image | The id, greatest first |
| OpenRouter | `GET /api/v1/models?input_modalities=image&output_modalities=text` | Every one returned | `created` |

The compiled preferred ids, to be set again from #179 on the day the ticket is built: `claude-sonnet-5-5`,
`gpt-6.2-sol`, `gemini-4-hydrogen`, `grok-4.7` and `google/gemini-4-hydrogen`.

## The providers

`model-providers` knows five providers and nothing of notes.

```rust
pub enum ProviderCall {
    Read { provider: Provider, key: ProviderKey, model: String, thinking: Thinking, parts: Vec<CallPart> },
    ListModels { provider: Provider, key: Option<ProviderKey> },
    CheckKey { provider: Provider, key: ProviderKey },
}
pub enum CallPart { Text(String), Photo(PathBuf) }
pub enum ProviderAnswer { Read(ModelReply), Models(Vec<ListedModel>), KeyAccepted, Failed(ProviderFailure) }
pub struct ModelReply { pub text: String, pub tokens: TokenCounts /* in, out and thinking, each or none */ }

pub trait ProviderTransport { fn send(&mut self, request: HttpRequest) -> Result<HttpReply, TransportFailure>; }

/// One call, start to end: read the photos, build the request, send it, read the reply.
pub fn answer(call: &ProviderCall, transport: &mut dyn ProviderTransport, photos: &dyn ReadPhoto) -> ProviderAnswer;
```

`HttpRequest` is a method, an address, headers, a body and a time limit; `HttpReply` a status, headers and a body.
Two things stand behind `ProviderTransport`: ureq in `model-providers-net`, and the recorded provider in
`notebook-test-support`. So the seam is HTTP, and a script's request is the JSON a provider would be sent.

**One shape of call for all five.** The parts of a call are the request's texts and photos in the order of "A
request", and every provider is sent them as one user message in that order, with the photo prompt as its last
text. No provider is sent a system prompt or `instructions`.

- **Why.** #179 found that OpenAI moved where `instructions` lands between models, and that the Interactions
  API's `system_instruction` is not shown on a page. The order of the parts is the one thing the prompts rely on,
  and a plain user message keeps it on every model of every provider.

| | Anthropic | OpenAI | Gemini | xAI | OpenRouter |
|---|---|---|---|---|---|
| Request | `POST api.anthropic.com/v1/messages` | `POST api.openai.com/v1/responses` | `POST generativelanguage.googleapis.com/v1beta/interactions` | `POST api.x.ai/v1/responses` | `POST openrouter.ai/api/v1/responses` |
| Key | `x-api-key` | `Authorization: Bearer` | `x-goog-api-key` | `Authorization: Bearer` | `Authorization: Bearer` |
| Other headers | `anthropic-version: 2023-06-01` | | `Api-Revision: 2026-05-20` | | |
| Storing | no such field | `"store": false` | `"store": false` | `"store": false` | no such field |
| A text part | `{"type":"text","text":…}` | `{"type":"input_text","text":…}` | `{"type":"text","text":…}` | as OpenAI | as OpenAI |
| A photo part | `{"type":"image","source":{"type":"base64","media_type":"image/jpeg","data":…}}` | `{"type":"input_image","image_url":"data:image/jpeg;base64,…","detail":"high"}` | `{"type":"image","data":…,"mime_type":"image/jpeg"}` | as OpenAI | as OpenAI, `"detail":"auto"` |
| Thinking | `"thinking":{"type":"adaptive"}`, `"output_config":{"effort":…}` | `"reasoning":{"effort":…}` | `"generation_config":{"thinking_level":…}` | as OpenAI | as OpenAI, with `"provider":{"require_parameters":true}` |
| Low, Medium, High | `low`, `medium`, `high` | the same | the same | the same | the same |
| Complete | `stop_reason: "end_turn"` | `status: "completed"` | `status: "completed"` | `status: "completed"` | `status: "completed"`, no `error` |
| Cut short | `max_tokens`, `model_context_window_exceeded` | `incomplete`, reason `max_output_tokens` | `incomplete`, `requires_continuation` | `incomplete` | `incomplete`, reason `max_output_tokens` |
| Refused | `stop_reason: "refusal"` | a `refusal` part, or reason `content_filter` | a blocked code | a `refusal` field | reason `content_filter`; a 403 of type `refusal` or `content_policy_violation` |

Limits compiled for each provider, not for each model (#187). They start from the Solid rewrite's table and #179,
and the ticket that records real replies sets them again:

| | Anthropic | OpenAI | Gemini | xAI | OpenRouter |
|---|---|---|---|---|---|
| Pages a request, its own number and its most | 8, 20 | 8, 20 | 8, 20 | 6, 20 | 6, 20 |
| Photo bytes a request | 20 MiB | 20 MiB | 14 MiB | 20 MiB | 14 MiB |
| Largest reply asked for, in tokens | 32,768 | 32,768 | 32,768 | 32,768 | 32,768 |
| Time limit, doubled for High | 300 s | 300 s | 600 s | 600 s | 300 s |
| Tokens counted for a photo in the estimate | 4,784 | 3,000 | 1,120 | 3,000 | 3,000 |

**The Anthropic request for one page**, as `model-providers` builds it, with the JSON's keys in this order and no
white space but inside texts; shown here on several lines:

```json
{"model":"claude-sonnet-5-5","max_tokens":32768,"thinking":{"type":"adaptive"},
"output_config":{"effort":"medium"},"messages":[{"role":"user","content":[
{"type":"text","text":"Image 1 of 1"},
{"type":"image","source":{"type":"base64","media_type":"image/jpeg","data":"/9j/2Q=="}},
{"type":"text","text":"Transcribe the supplied images into one markdown response."}]}]}
```

for the photo of the four bytes `ffd8ffd9` and a photo prompt of that one sentence. The other four have such a
literal each in the crate's tests.

**What a call answers with.** The text is the reply's text parts joined; thinking parts are left out.
`tokens_out` is the tokens of the answer without thinking and `tokens_thinking` the thinking, so a provider that
reports thinking inside its output count has it taken out. Which of the five do is confirmed against recorded
replies.

**The cost** of a generation is `(tokens_in × input price + (tokens_out + tokens_thinking) × output price)`, with
prices in millionths of a dollar for a million tokens, divided by a million and rounded half up to
`cost_microdollars`; null when the table lacks the model or a count is missing. 4,210 in, 1,830 out and 950
thinking on a model at $2 and $10 is `4,210 × 2 + 2,780 × 10 = 36,220` millionths, $0.03622.

**The price table** is one constant of `model-providers`: a date, and rows of a provider, a model id, the model's
name for a person, an input price and an output price. It is filled from #179 on the day its ticket is built, with
each price that is due to change given its later price and the day it starts, so the Gemini prices that double on
1 December 2026 need no new build.

**A model's name** is `model_name(provider, model)`: the name in the model's row of the price table, such as
"Claude Sonnet 5.5" for `claude-sonnet-5-5`, and the provider's own id for a model the build does not know. The
name is compiled, and not the name a provider's list of models gives, because a run is named on devices that
never asked for a list: the dialog's subtitle and the strip's details here, and 4.6's menu and viewer.

### The provider thread

`model-providers-net` gives the program `start_provider_calls(waker) -> ProviderCalls`, and the program hands the
app that end as it hands it `Storage`. `ProviderCalls::send(id, call)` never waits; each call runs `answer` on a
thread of its own, which ends when it has answered and woken the app; `ProviderCalls::take()` gives the answers
ready.

- **A thread for each call, not one thread.** A run's request can take ten minutes. The dialog's list of models
  for a second transcription, and a key's check, must not wait behind it. Calls are few: at most one long one and a
  handful of short ones.
- **A call cannot be stopped.** A blocking read returns when bytes or its time limit arrive (#179). An answer
  nobody waits for any more is dropped by the app ("Pause, Continue and Cancel").
- **Memory.** A request of 20 MiB of photos is about 27 MiB of base64 inside the JSON. `answer` writes each
  photo's base64 straight into the body, so the photos are held once as files read and once as the body.
- **The hosts allowed** are the five in the table above, and `answer` refuses any other address before the
  transport sees it.
- A program built for the test host starts no thread: its `ProviderCalls` runs `answer` against the recorded
  provider when a script says the provider answers.

### Failures

Every failure pauses the run (#187). `ProviderFailure` is one of these, and each has its reason:

| `pause_reason` | Reason | From | The strip says |
|---|---|---|---|
| 1 | Paused | The person pressed Pause | "Paused · 12 of 180 pages" |
| 2 | Set aside | The person pressed Cancel, or the run was made before runs had states | nothing: the run leaves the strip |
| 3 | The app closed | The run was active when the library was opened | "Paused when Notebook closed" |
| 4 | The app left the screen | "Leaving the app" | "Paused when Notebook left the screen" |
| 5 | No key | The key store holds none for the provider | "Add a key for Anthropic", with "Add Key…" |
| 6 | Key refused | 401, or 403 for the key | "Anthropic did not accept the key", with "Add Key…" |
| 7 | Model gone | 404 for the model, or a 400 that names it | "The model is no longer offered", with "Choose…", which is Continue |
| 8 | Rate limit | 429 for a rate | "Try again in 40 seconds", from `pause_until`, then "The provider’s limit has passed" |
| 9 | No credit | 402, or 429 for spending or credit | "The provider account is out of credit" |
| 10 | Cut short | The table above | "The reply was cut short" |
| 11 | Refused | The table above | "The model declined these pages" |
| 12 | Unreadable | The parser | "The reply could not be read" |
| 13 | Too large | 413, or a photo over a provider's limit | "The request was too large" |
| 14 | No network | No reply, or the time limit | "Could not reach Anthropic" |
| 15 | Provider failed | Any other status, or an error inside a 200 | "Anthropic failed" |
| 16 | Photo missing | A page's photo file is not on this device | "A page’s photo is not on this device" |
| 17 | More pages | A finished run that has unread pages | nothing: 4.6's menu offers Continue |

- **`pause_until`** is the answer's `retry-after`, in seconds, added to the time the answer arrived; with no such
  header it is null and the line reads "The provider’s limit was reached".
- **Nothing is retried by itself**, a rate limit included, and no request is split in two (#187).
- **A failed request keeps nothing in `generations`.** A generation is a request whose pages were read; a row for
  a failure would make Continue skip its pages. The provider's words go to `pause_detail`, and the reply of a
  failed request is not kept: a row in `docs/not-yet.md`.

## A request

`plan_request` chooses the pages and builds the parts.

**The pages** are the run's unread pages in order, taken while the count is under the run's pages a request and
the sum of their photos' bytes under the provider's photo bytes a request, and at least one. The context page's
bytes count toward the sum. A photo sent cropped counts its cropped size.

**A first request** is one for a run with no note to continue: the run's first, or a later one after every note
the run made was deleted. Its parts:

1. for each page, the text `Image N of M` and then its photo, with `N` from 1 and `M` the pages in this request;
2. the photo prompt.

**A continuation** is every other request. Its parts:

1. the continuation prompt, with `{{previousText}}` replaced by the previous text;
2. the context page: the context text, word for word the Swift app's, and then its photo;
3. the pages, as above;
4. the photo prompt.

- **The context page** is the page before the request's first page in the transcription's order, whether or not
  this run read it. It is always sent with a continuation, as the page photo, never cropped. A continuation whose
  first page is the transcription's first has none, and part 2 is left out.
- **The run's last note** is the last note of the run in page order
  (`docs/design/generated-text.md`, "A run's notes in page order") that is not deleted. A hidden note counts: a
  rerun's notes are hidden while it runs.
- **The previous text** is that note as it reads now, in the reply grammar, so the model sees the format it is
  asked to write: its blocks' texts with `\`, `[`, `]` and a `<` before `!--` escaped by a backslash, each list
  item behind its marker (`- `, `1. `, `- [ ] `, `- [x] `), an unresolved alt and the written date annotation
  written as the grammar writes them, a resolved or auto-resolved alt as its text alone, and a blank line between
  blocks. It is the last blocks of the note that together are at most 12,000 characters; when the last block
  alone is longer, its last 12,000 characters from the next start of a word.
- **`generations.prompt`** is parts 1 and 4 as sent, the first with the previous text in place, joined by two line
  feeds; for a first request, the photo prompt alone. So a generation holds every word the model was sent but the
  image labels and the context text, which are the same for every request.
- **`generations.context_page_id`** is the context page, and `generation_pages` the pages, in the order sent.

## The reply grammar

The reply is markdown in this grammar, which is the contract between the prompts and the parser. `parse_reply`
turns a reply into 4.2's `ParsedGeneration`, or says why it cannot be read.

### Cleaning

Before anything is read:

1. `CR LF` becomes `LF`, and every other control character but `LF` and a tab is removed.
2. A `<think>…</think>` at the start, after white space, is removed, whatever its case.
3. When what is left, trimmed, starts with a line of three backticks and at most a word, and ends with a line of
   three backticks, those two lines are removed.

### Marks

| Mark | Form | Meaning |
|---|---|---|
| Image marker | `<!-- image N -->` | The text of page `N` of the request starts here |
| Entry marker | `<!-- new entry -->` | The next text starts a note |
| An alt | `[text](# "alts: reading 87% \| reading 10%")` | The model is unsure of `text` and offers readings |
| An unreadable stretch | `[text](# "?")` | The model could not read `text` and offers nothing |
| The date | `[text](# "date-written: MM/DD/YYYY")` | `text` is the date the entry was written on |
| An escape | `\\`, `\[`, `\]`, `\<` | The character itself |

- Markers are read whatever their case and with any white space inside `<!--` and `-->`; `new entry`, `new-entry`,
  `new_entry` and `newentry` are all the entry marker.
- The quotes round a mark's value may be straight, curly or single. White space may stand round the `#`.
- **A mark the parser does not understand is text.** `[word](# "note: x")` gives `word`. Markdown's own marks for
  bold, italics, headings and links are not read, and stay as the characters they are.

### An alt's readings

- Readings are separated by `|`; `\|` is a bar inside a reading. Each is trimmed.
- A reading ends with its confidence, a number and `%`. A decimal is rounded half up to a whole per cent. A
  reading with no confidence, or one over 100, has none (255 in 4.2's bytes).
- **A reading that is only a confidence**, as in `alts: 80%`, is the empty reading: the stretch should go.
- **Punctuation at the stretch's ends stays outside it.** Characters that are neither letters nor digits at the
  start and the end of `text` are left as plain text, and the same characters are taken off the ends of each
  reading. `[sunnny,](# "alts: sunny, 97%")` is an alt on `sunnny` offering `sunny`, followed by a comma. An alt
  left with no text, or with no reading, is plain text.
- **Reading 0 is the text** (4.2). When the model lists the text itself among its readings, reading 0 takes that
  confidence and the reading is not repeated. A reading that repeats an earlier one is dropped.

### Dates

`MM/DD/YYYY`, where each part is digits, digits followed by `?`, or only `?`s.

| A part written | Is |
|---|---|
| `17` | shown, with that value |
| `17?` | guessed, with that value |
| `??` | guessed, with today's value: the day, month or year of the day passed to the parser |

- **Today is passed in**, the day of the wall clock in UTC, as everywhere the app knows a day until it knows a time
  zone (`docs/not-yet.md`). So 4.2's "a guessed part may have none" never comes from this grammar.
  - *Why a value and not none.* The default prompt tells the model that the app fills such a part from today, and
    a date with the year missing would give its note no written day at all, where this year is nearly always
    right. It is guessed, so the date popover asks.
- **A year the text does not show is guessed**, whatever the mark says: when `text` holds neither the year's four
  digits nor its last two, the year's state is guessed. A model that forgets the `?` on a year it supplied would
  otherwise move a note by a year with nothing to show for it. Days and months are not checked this way, since
  they are written in words and in other scripts.
- A filled day past its month's end is that month's last day. A date whose given parts name no real day, such as
  `02/30`, is plain text.
- White space at the ends of `text` stays outside the annotation; punctuation stays inside, so `[6/19:]` keeps
  its colon.
- **One date for each entry.** The first date mark after an entry marker, or before the first one, is the
  annotation; a later one in the same entry is plain text.

### Lines and blocks

- **Each line that holds text is a block.** Blank lines only separate. Inside a line, white space is trimmed at
  both ends and each run of it becomes one space.
- **A list marker at the start of a block gives its kind** and is taken off its text:

| The line starts with | Kind |
|---|---|
| `- [ ] `, `* [ ] `, `☐ ` | checkbox, unchecked |
| `- [x] `, `- [X] `, `* [x] `, `☑ ` | checkbox, checked |
| `- `, `* `, `+ `, `• ` | bullet |
| digits and `. ` or `) ` | numbered |

  A marker with no text after it is not one, and the line is a body block as written. Every block has indent 0.
- **An image marker is inline** when a word of a block stands before it on its line. The words after an inline
  marker, on its line or, when none are, on the next line that holds any, go on in the same block after one space:
  the paragraph ran over the page. An entry marker between the two ends that, and the words start a note.
- **An image marker that is not inline** ends the block before it. The words after it start a block, with one
  exception:
- **The first words of the reply join the text before it** when they stand on the line of `<!-- image 1 -->`
  after it, and no entry marker comes before them. That block carries the flag "joins the text before it".
- **An entry marker** gives the next block the flag "starts a note".

### Pages

The markers must be `1` to `M`, each once, in order, where `M` is the pages the request sent, and the reply must
reach `M`. Page `N`'s start in `parsed` is the text offset, in the generation's text, of the first word after its
marker; a page with no text starts where the next one does, and after the last text when none follows.

Before `<!-- image 1 -->` a reply may hold white space, entry markers, and, while no entry marker has come, plain
text, which is a preamble and dropped.

### When a reply cannot be read

| What | `pause_detail` |
|---|---|
| Nothing is left after cleaning | `the reply is empty` |
| A marker out of order, repeated or past `M` | `expected image 3 of 8, found image 4` |
| The reply ends before `M` | `expected image 3 of 8, found the end of the reply` |
| An alt, a date or, after an entry marker, text before `<!-- image 1 -->` | `text before image 1` |

A reply's length is not the parser's to refuse. The commit holds a generation to 1,000,000 bytes and pauses the
run with `the reply is too long` ("From a generation to notes").

### Literal replies

Generation `0190a4b2-6c00-7000-8000-000000000010`, parsed on 23 November 2026.

**A first request of two pages.** The reply:

```
<!-- image 1 -->
<!-- new entry -->
[June 17th](# "date-written: 06/17/2026")

Today was a [sunnny](# "alts: sunny 97%") day and I <!-- image 2 -->
went out.

- Milk
```

gives three blocks, and the generation's text `June 17th`, a line feed, `Today was a sunnny day and I went out.`,
a line feed and `Milk`, 53 bytes:

| Block | Flags | Kind | Text | Annotations |
|---|---|---|---|---|
| 0 | 1, starts a note | body | `June 17th` | The date over 0 to 9: day 17 and month 6 shown, year 2026 guessed, since the text shows no year; what the generation gave is the same |
| 1 | 0 | body | `Today was a sunnny day and I went out.` | An alt over 12 to 18, which is 22 to 28 of the generation's text: `sunnny` with no confidence, `sunny` at 97 |
| 2 | 0 | bullet | `Milk` | |

Page 1 starts at 0 and page 2 at 39, where `went` begins. The date is 4.2's record of 19 bytes, whose bytes 14 to
18, what the generation gave, equal its bytes 9 to 13. `parsed` is 185 bytes:

```
01 03000000
01 00 00 09000000 4a756e652031377468 00000000
   13000000 00000000 09000000 02 10 11 06 ea07 10 11 06 ea07
00 00 00 26000000 546f6461792077617320612073756e6e6e792064617920616e6420492077656e74206f75742e 00000000
   35000000 0c000000 12000000 01 00 00 0190a4b26c0070008000000000000010 16000000 1c000000 02
            ff 0600 73756e6e6e79  61 0500 73756e6e79
00 03 00 04000000 4d696c6b 00000000 00000000
02000000 00000000 27000000
```

**A continuation of one page.** The reply:

```
<!-- image 1 --> but I wasn't sure at all.

<!-- new entry -->
[6/19:](# "date-written: 06/19/2026?") Saw mother.
```

gives two blocks: `but I wasn't sure at all.` with the flag 4, joins the text before it; and `6/19: Saw mother.`
with the flag 1 and the date over 0 to 5, its year guessed. `parsed` is 104 bytes:

```
01 02000000
04 00 00 19000000 6275742049207761736e2774207375726520617420616c6c2e 00000000 00000000
01 00 00 11000000 362f31393a20536177206d6f746865722e 00000000
   13000000 00000000 05000000 02 10 13 06 ea07 10 13 06 ea07
01000000 00000000
```

The parser's tests hold these two and a literal for each row of "When a reply cannot be read", for a fenced reply,
a `<think>` block, a preamble, each list marker, an inline marker followed by a blank line, an unreadable stretch,
the empty reading, punctuation at an alt's ends, each form of a date part, and a second date in one entry.

## What 4.2's note holds for this one

4.3 uses `docs/design/generated-text.md` as written. When this note was first written it asked five things of
that one. That note was amended before any of its code, and now holds four of them, which 4.2's tickets build; the
fifth it leaves to this note by name.

| What this note needs | Where it is | Who builds it |
|---|---|---|
| A parsed block's flag **4, joins the text before it**: only block 0 may carry it, and never with flag 1 | 4.2's note, "The generation's text" | 4.2's ticket 4 stores it, reads it back and treats a `parsed` that breaks either rule as unreadable. 4.3's ticket 6 only sets it, in the parser, and ticket 8 joins by it |
| `generation_run_row` and `hidden` kept by a commit as by a save | 4.2's note, "What `notes` gains": the keeping belongs to the put and the removal of a block, and a note a commit makes for a run that is not showing is hidden from the transaction that makes it | 4.2's tickets 4 and 5. Ticket 8 writes its blocks through that put and adds no rule |
| A guessed part of a date with no value never comes from 4.3's grammar | 4.2's note, "A written date annotation", which keeps the form for the conversion of #184 | Nothing to build; "Dates" |
| The order of `ReadRunDates` is also what names a run's last note | 4.2's note, "A run's notes in page order", as one query of the store's | 4.2's ticket 9. Ticket 7 reads the last note through it |
| The columns of `generation_runs` and `transcription_pages` under "Tables", and `page_crops` | 4.2's note names them under its two tables and leaves them to this one | 4.3's ticket 2, the one thing 4.3 adds to 4.2's tables |

That note changed in five more ways that this one follows:

- **A written date annotation is 19 bytes**, its bytes 14 to 18 holding what the generation gave. The parser
  writes them equal to bytes 9 to 13 ("Literal replies"), and the commit's date carry leaves them as they are.
- **`ChooseReading` always leaves an alt resolved**, and preselecting is a function of its own that sets
  auto-resolved. It is 4.3's to build ("From a generation to notes", rule 6).
- **A note's summary names its generation run**, which every answer that writes blocks gives. `CommitGeneration`'s
  answer gives it for each note the commit made ("Writing it").
- **Which run shows is an id**, `showing_run_id`, with no foreign key, as 4.4 asked of that note. `StartRun` and
  the commit that finishes a rerun write a run's id, and `RemoveRun` clears it ("Pause, Continue and Cancel").
- **The script form** of sources, annotations and a transcription in the scene is that note's "In scripts", which
  "Scripts" below builds on.

4.3 changes nothing in 4.2's bytes for `parsed`, a block, a source, an annotation or payload format 2.

**What 4.1's note changes.** Nothing in its storage, records or merge. `notebook-settings` gains the rows of "The
choices"; `notebook-settings-pane` gains the two modules; the kit's `TextField` gains a concealed form and many
lines; and `ShowSettingsAt` is sent with the Provider keys section. The kit's `Panel` is used as that note was
amended to have it: at a size its user gives, which is the dialog's 860 by 600; with items of its user's at the
header's ends, which are the dialog's Back and Next and the prompt editor's Cancel and its Done that can be
disabled; and with a body its user lays out, which is the dialog's two parts side by side.

One thing that note does not say and 4.3 needs: a setting whose value is long text. An entry's text has a 4-byte
length, so it fits; the library's settings record must stay under a record's 1 MiB, so a prompt is refused over
100,000 bytes, with "The prompt is too long." under its part.

## The generation run

### The states of a run

| From | By | To |
|---|---|---|
| no run | Start, Rerun | active |
| active | every page read | finished |
| active | Pause, Cancel, a failure, the app leaving the screen, the library opened again | paused, with its reason |
| paused | Continue, Add | active |
| finished | Add, on the showing run | active |

- **Active is sending or waiting its turn.** The sending run is the run claimed here with the earliest
  `active_since`, then the smaller row. It sends one request at a time, and keeps its turn until it is paused or
  finished.
- **A run is active exactly while it has a claim.** Start, Continue, Add and Rerun each write a new `claim_id`
  with `active_since` and set `claimed_here`. Pause, Cancel, a failure and a finish clear all three.
- **Nothing calls a provider when the app reopens.** Opening a library file sets every run claimed here to paused
  with the reason The app closed, in the open's own transaction, by one `UPDATE` that the index
  `generation_runs_claimed_here` answers and that writes nothing when none was. Until 4.4 those are every active
  run; from then on a run active on another device is left alone.

### Start, Add and Rerun

Each is one storage request, written in one transaction, and answers with the run.

| Request | What it writes |
|---|---|
| `StartRun { transcription, notebook, options, claim, time }` | The transcription's notebook; a run, active from `time` under `claim`; `showing_run_id`, that run's id; every waiting page of the transcription no longer waiting. Refused when the transcription has a run |
| `AddPages { transcription, claim, time }` | Every waiting page no longer waiting, at the end of the order; the showing run active from `time` under `claim`. Refused when the showing run is not this device's to run, which until 4.4 never happens: every run is this device's. Which runs are not is 4.4's to say and not this note's (`docs/design/transcriptions-across-devices.md`, "The generation run claim"): it allows a run claimed on another device once that run has been quiet for ten minutes, so nothing stricter is built here |
| `Rerun { transcription, options, claim, time }` | A run, active from `time` under `claim`. `showing_run_id` stays, so its notes are hidden as they are made (4.2) |

- **`claim` is a `ClaimId`**, made by the sender of the request as an id is, and never used twice. `ContinueRun`
  takes one too. 4.4 has `ContinueRun` and `AddPages` refuse a run that another device is transcribing.

- **A waiting page keeps its place at the end.** `AddWaitingPages` gives each new page an order key after the last
  page of the transcription, waiting or not, so clearing the flag moves nothing.
- **A rerun shows itself when it finishes** (#193): the commit that finishes a run, while an older run of its
  transcription shows, also switches `showing_run_id` to it, by 4.2's "Switching which run shows". It is not an
  undo step, and the strip reads "Rerun finished · now showing" for four seconds.
- **Add and Rerun are refused in the dialog** while the transcription has an active run, with "Wait for this
  transcription to finish, or pause it."

### One request, step by step

For the sending run, `RunQueue` asks for these in turn:

1. **A save** of every unsaved edit, so that storage holds the notes as they read now.
2. **`ReadNextRequest(run)`**: the run's options; the first 65 unread pages ahead of it in order ("Storage's
   requests") with their photo sizes and whether each has a cropped photo; the context page; the pages read and
   the pages in all; and the previous text's blocks. With no page ahead the run is finished.
3. **The key**, from `ProviderKeys`, after a `ReadSecrets` when none is held. With none the run pauses, No key.
4. **Cropping**, for each page of the request that the run crops and that has no `page_crops` row.
5. **The provider call**, `Read`, with the parts of "A request".
6. **The answer.** A failure pauses the run. A text is parsed; a reply that cannot be read pauses the run.
7. **The commit** ("From a generation to notes").
8. Step 1 again while the run is the sending run.

The 65th page only says that a page follows the request's largest size, which the estimate's count needs.

4.4 adds three steps for a device that syncs: agreeing on the claim with the sync server before the first
request and again before each commit, and fetching a page's photo that is not on the device.

### Pause, Continue and Cancel

- **Pause** stores paused, Paused, at once. A provider call in flight is abandoned: its answer is dropped when it
  arrives, and the provider bills it all the same.
  - *Why drop it.* A call cannot be stopped ("The provider thread"), so the choice is between a run that is
    paused when the person says so and one that goes on changing notes for minutes after. Paused must mean that
    nothing more arrives: it is what the person asked, and from 4.4 on it is what releases the generation run
    claim to another device (#188), which would otherwise read the same pages again. The cost is at most one
    request's pages paid for twice.
- **Continue** opens the dialog at Options; its button writes the options and stores active from now
  (`ContinueRun { run, options, claim, time }`). The run goes on from its first unread page.
- **Cancel** asks "Stop this transcription? The notes it has made are kept." and stores paused, Set aside, which
  takes the run out of the strip. Its notes stay, and 4.6's menu can continue it.
- **Cancel of a run with no generation removes the run.** A transcription left with no run is not started again,
  its pages waiting, so "Transcribe Photos…" finds them and nothing is orphaned. `RemoveRun` clears
  `showing_run_id` when it names the run removed, since no foreign key does (4.2), and deletes a transcription
  it leaves with no run and no page, in the same transaction, removing the folder after the commit.
- An answer is the sending run's own only while the run is still sending and the answer's call id is the one the
  queue last asked for. Any other is dropped.

### Leaving the app

- **On a host that can go on off screen** (`background_work` is `Continued`, the iPhone), Start, Continue and Add
  send `BackgroundWork(Begin)` with the title "Transcribing" and the pages read of pages in all, each commit sends
  `Report`, and the run's pause or finish sends `End`. When the system ends the work the host sends
  `BackgroundWorkEnded`: the call in flight is dropped and the run paused, The app left the screen.
- **Where the host answers that it could not begin**, the run goes on while the app is on screen, and
  `Lifecycle(Background)` pauses it with the same reason.
- **On a host with no such work** (`None`: the Mac, Linux), `Lifecycle(Background)` does nothing to a run. A
  minimised window keeps running.
- The first build ticket tries `BGContinuedProcessingTask` from the Rust host on a real iPhone (#187). If it cannot
  be had, the iPhone reports `None` and pauses on `Lifecycle(Background)`: a row in `docs/not-yet.md`.

### The progress strip

`ProgressStrip`, a kit control, placed by `notebook-notes-sidebar` between the note list and the line at the
sidebar's foot, 36 / 44 tall, and absent when `RunQueue::strip` gives none. It shows one run:

| The run shown | Line | Buttons |
|---|---|---|
| The sending run | "Transcribing · 12 of 180 pages", over a bar filled to the share read | "Pause" |
| Else the paused run paused last, but one set aside or with more pages | Its reason from "Failures" | "Continue", "Cancel", or the reason's own button first |

- With other runs active or paused it adds "and 1 more".
- **A press on the line opens the details**, a `Panel`: each run that is active or paused and not set aside, with
  the requests it has made, its model's name, its pages read of pages in all, `pause_detail` in full, and the
  buttons of its row above. A run that waits its turn reads "Waiting for another transcription".
- The strip is described as a `Group` labelled "Transcription progress", its line as text, so a script reads it.
- `ReadRunQueue`, sent after the launch read and not waited for, gives the strip its runs: those active, and those
  paused but for the two reasons above.
- 4.4 adds the lines for a run that waits for the sync server and for one active on another device.

## From a generation to notes

`plan_commit` is a pure function from the parsed generation and the run's tail to what storage writes.

**The run's tail**, which `ReadRunTail(run)` gives: the run's last note; that note's last block in order, whole;
whether the note holds a written date annotation; the run's last generation's id and the length of its text; and
the last note of the run that holds a written date annotation, with its parts.

**The plan**, block by block of the parsed generation:

1. **Where a block goes.** A block that starts a note, while the run splits into notes, starts a new note. Every
   other block goes at the end of the note being filled, which at first is the run's last note. With no such note,
   as for a run's first request, or after every note it made was deleted, the first block starts a note whatever
   its flag.
2. **A new note** is made in the transcription's notebook, created and modified at the commit's time plus its
   count among the commit's new notes in milliseconds, so the notes of one commit are created in page order. It
   takes its place by its written day (4.2), from its written date annotation or else that time.
3. **A block becomes a block of the note** as 4.2 says: the parsed block's kind, text and annotations, and one
   source over its whole text naming this generation at the block's offset in the generation's text. Its order key
   follows the note's last.
4. **The join.** Block 0, when it joins the text before it, is joined to the tail's last block when all of these
   hold, and is otherwise an ordinary block of rule 1:
   - the tail's last block is still the last block of the run's last note;
   - that block's text ends with a source that names the run's last generation and runs to the end of that
     generation's text, so the model's last words stand there untouched;
   - block 0 does not start a list item, and neither block is a section break.

   The join is 4.2's "Join" with one space between the two texts, which has no source. The joined block keeps its
   id, its kind and its order key.
5. **A second written date annotation** in a note that holds one is dropped, the text kept (4.2).
6. **Confident alts.** With the run's `resolve_confident_alts` on, each block is passed through
   **`preselect_alts(block, time)`**, a pure function of `notebook-editing` that this note defines and 4.3's
   ticket 8 builds: every unresolved alt of the block whose most confident reading has a confidence of at least
   95 becomes auto-resolved at `time`, here the commit's, with that reading as its text.
   - **Most confident, not first.** #187 says "first reading" and #191 "most confident reading". They are two
     rules wherever the model lists a likelier reading after another, and this note takes #191's. Of two readings
     equally confident the earlier in the alt is taken, so reading 0 before any other. A reading with no
     confidence is never the most confident.
   - **It is not `ChooseReading`,** which always leaves an alt resolved (4.2, "Choosing a reading"). The function
     puts the reading's text in as that edit does, with no source over it, and sets the state itself. When the
     most confident reading is reading 0 the text and its source stay as they are and the alt is auto-resolved
     all the same: the model was sure of what it wrote, so it is no stop for review.
   - **One function for both phases.** 4.5's Preselect Obvious Alts is this function over each block of a run
     already made (`docs/design/alts-mode.md`), so a run preselected at Start and one preselected afterwards hold
     the same blocks.
   - The generation's own `parsed` keeps every alt unresolved.
7. **Date parts carry.** A new note's guessed month and year take the value carried from the run's last note that
   holds a written date annotation, by 4.2's "The carry", when that note's same part is resolved or auto-resolved.
   The walk goes on through the commit's own notes in order. A part that takes a value is auto-resolved, and what
   the generation gave it, the annotation's bytes 14 to 18, stays.
8. **No correction is carried in** (#191): a generation's text arrives as the model wrote it.

**What the plan gives** is a `GenerationCommit`: the generation's row and its pages; the notes to make; the blocks
to put, the joined block among them; the run's state after it, finished when no page is left ahead, and the
switch of the showing run when a rerun finishes; and the tail it was planned against.

**A generation over 1,000,000 bytes is refused.** When the generation's `prompt`, `raw_text` and `parsed`
together are more than 1,000,000 bytes, `plan_commit` gives `GenerationTooLarge` in place of a commit, and the
run pauses, Unreadable, with the detail `the reply is too long`. `notebook-model` holds the number. It is what
lets 4.4 send every generation as one record: a record holds 1 MiB (`docs/design/sync.md`), and the rest of a
generation, 64 pages named, is under 2,000 bytes.

### Writing it

A generation reaches the library as a remote change does (`docs/design/sync.md`, "Applying a slice"), for the same
reasons, and reuses its parts:

1. The answer arrives. `notebook-app` saves every unsaved edit and sends `ReadRunTail`.
2. On its answer, in the same turn: when the open library holds an unsaved edit again, step 1 is taken again, at
   most three times, after which the run pauses, Paused. Otherwise the plan is made and
   `StorageRequest::CommitGeneration` is sent, and **the interface thread waits for its answer**, as it does for
   `ApplyRemoteChange`, so that no save slips between the write and the open library taking it in.
3. **Storage writes it in one transaction**: the generation and its pages; the notes; the blocks, by the one put
   every request that writes blocks goes through, which keeps `block_generations` and the notes' rebuildable
   columns (4.2, "What `notes` gains") while the triggers keep the search index and the change queue; the run's
   state; the switch. It refuses the whole commit when the tail's last block is no
   longer as the plan read it, and `notebook-app` reads the tail again.
4. **The open library takes in what was written** through its one applier, as a patch that is not an undo step,
   and answers with the notes made and the blocks changed. Each note made comes with its generation run, which
   the open library puts into the note's summary (4.2). `notebook-app` lays out what is loaded and asks for a
   frame.

- **Undo stays valid.** New notes and new blocks are named by no undo step. The joined block may be: the history
  is cut at the newest step that names it, by `UndoSteps::cut_at_remote_change`, since that step's inverse would
  put the block back without the joined words. So an undo typed before a commit still undoes after it, unless it
  was an edit of the very block the model's next words joined.
- **Nothing a person did is undone by a commit, and Undo removes nothing a commit made.**
- **The notes sync as blocks do** from the moment they are written: the change queue's triggers queue them, in
  payload format 2. Another device shows their text and no original until 4.4.
- **A generation with no text**, for pages that are blank, writes the generation and no block.

### Storage's requests

| Request | Answer |
|---|---|
| `ReadWaitingPages { transcription: Option<TranscriptionId> }` | The waiting pages of that transcription, or of the one not started, in order; files no row names are removed. For a transcription that has a run, also the count of its pages that do not wait, the showing run's provider and model, and the note preview of the showing run's last note, or none |
| `AddWaitingPages { transcription, pages: [id, arrival file], notebook, time }` | Makes the transcription when it is none yet; the pages' rows |
| `SetPagePhoto { page, bytes, width, height }`, `SetPageCrop { page, corners }` | Done |
| `MovePage { page, order_key }`, `RemovePages { pages }`, `ReplacePage { page, arrival file }` | Done; a removed page's files are removed |
| `DiscardTranscription { transcription }` | Done. Refused when it has a run |
| `StartRun`, `AddPages`, `Rerun`, `ContinueRun`, `PauseRun { run, reason, detail, until }`, `RemoveRun { run }` | The run as stored |
| `ReadRunQueue` | Every run that is active or paused, with its pages read and in all, `claimed_here`, `active_since` and the `created` of its newest generation. The last is for 4.4, which tells by it a run that has gone quiet on another device |
| `ReadNextRequest(run)`, `ReadRunTail(run)` | As above |
| `CommitGeneration(Box<GenerationCommit>)` | What was written, as `RemoteChangeWritten` gives it, or refused |

The pages a run has not read, which the stored-as-finished check and the count of pages read use:

```sql
SELECT p.id, p.photo_bytes FROM transcription_pages p
WHERE p.transcription_row = :transcription AND p.waiting = 0 AND NOT EXISTS (
    SELECT 1 FROM generation_pages gp JOIN generations g ON g.generation_row = gp.generation_row
    WHERE g.run_row = :run AND gp.page_id = p.id)
ORDER BY p.order_key;
```

`generations_of_page` answers the inner part for each page, so the read is a walk of the transcription's pages in
order.

**A run reads forward.** `ReadNextRequest` gives the unread pages that sort after the last page the run has read
since it last became active, and every unread page when it has read none since. `:active_since` is the run's:

```sql
SELECT p.id, p.photo_bytes FROM transcription_pages p
WHERE p.transcription_row = :transcription AND p.waiting = 0
    AND p.order_key > coalesce((
        SELECT max(lp.order_key) FROM generations g
            JOIN generation_pages gp ON gp.generation_row = g.generation_row
            JOIN transcription_pages lp ON lp.id = gp.page_id
        WHERE g.run_row = :run AND g.created >= :active_since), x'')
    AND NOT EXISTS (
        SELECT 1 FROM generation_pages gp JOIN generations g ON g.generation_row = gp.generation_row
        WHERE g.run_row = :run AND gp.page_id = p.id)
ORDER BY p.order_key LIMIT 65;
```

- **On one device these are the run's unread pages in order.** Pages are added at the end and a run reads them
  in order, so it never has an unread page behind it. The rule is 4.4's, kept here because this read is built
  here: a page that arrives from another device behind the last page read is passed over, and one that arrives
  ahead of it joins the run.
- **When no page is left ahead** the commit stores the run as finished, and a run with a page passed over then
  reads as paused with the reason More pages ("Tables"). The next Continue or Add gives a new `active_since`, so
  the read starts again from the transcription's first unread page.

## The cost estimate

`estimate` plans every request of the rest of a run by "A request", with the photos' real sizes, and counts:

| Counted | As |
|---|---|
| Input tokens of a request | 8,000 for the prompts and the previous text, and the provider's tokens for a photo times its pages and its context page |
| Output tokens of a request | 900, 1,200 or 2,400 a page for Low, Medium and High |
| The cost | By the price table at the day passed in; none when the table lacks the model |

It reads "About $4.46 · 180 pages in 23 requests", with "Prices as of 22 November 2026" under it, or "180 pages in
23 requests" with "No price is known for this model" when there is none.

**The literal.** 180 pages of 1 MiB each on `claude-sonnet-5-5` at $2 and $10, Medium, 8 pages a request: 23
requests, 22 of them with a context page. Input `23 × 8,000 + (180 + 22) × 4,784 = 1,150,368` tokens, $2.300736;
output `180 × 1,200 = 216,000` tokens, $2.16; together $4.460736, shown as "About $4.46".

## What the host contract gains

Each difference between platforms is a host ability or a host service (ADR 0006). The test host reports whatever a
script's scene names and answers each service when a script says so.

| Added | What it is | Each host |
|---|---|---|
| `HostAbilities::photo_sources: PhotoSources` | Which of `Camera`, `PhotoLibrary` and `Files` the host can ask a person for | iOS all three; macOS and Linux `Files` |
| `HostAbilities::page_cropping: bool` | Whether `CropPhoto` can find a page | iOS and macOS `true`; Linux `false` |
| `HostAbilities::background_work: BackgroundWork` | `Continued` or `None` | iOS `Continued`, once the experiment shows it; macOS and Linux `None` |
| `ServiceRequest::ChoosePhotos { source, many, into }` | Ask the person for photos from one source; write each into the folder `into` | iOS: the system camera kept open until Done, `PHPickerViewController` declared by hand, `UIDocumentPickerViewController`. macOS: `NSOpenPanel`. Linux: the file chooser portal through `rfd` 0.18.0, on a thread of the host's |
| `HostEventKind::PhotoArrived { id, file }` | One photo of a `ChoosePhotos`, written, in the person's order | |
| reply `PhotosChosen` | The one reply that ends a `ChoosePhotos`, after its last `PhotoArrived`; also when the person cancelled | |
| `ServiceRequest::PreparePhoto { original, page_photo }` | "Preparing" | reply `PhotoPrepared { bytes, width, height }` or `NotPrepared(Unreadable \| UnsupportedFormat \| TooLarge)` |
| `ServiceRequest::CropPhoto { original, cropped }` | "Cropping" | reply `PhotoCropped(Option<Cropped { corners, bytes }>)`; `Failed(Unavailable)` where `page_cropping` is false |
| `ServiceRequest::DecodePhoto { file: PathBuf, longest_edge: u32 }` | "Drawing a photo" | reply `PhotoDecoded(Arc<Bitmap>)`, the pixels, upright; `Failed(Refused)` when the file is missing or cannot be decoded |
| `HostRequest::BackgroundWork(Begin { title, read, in_all } \| Report { read, in_all } \| End)` | "Leaving the app" | iOS: a `BGContinuedProcessingTask`; the others ignore it |
| `HostEventKind::BackgroundWorkEnded` | The system ended the work, or would not begin it | iOS |
| `TextInputRequest`'s field gains `concealed: bool` | The platform's keyboard must not learn or suggest what is typed | iOS: `isSecureTextEntry`; elsewhere the kit draws dots and the host turns the input method off for the field |

- **`PhotoArrived` is an event beside the reply**, not the reply itself, so that each photo is a waiting page as it
  arrives and a camera session ended by the system loses none (#187, "Each photo is saved as it arrives"). The
  rule that a service gets exactly one reply stands: `PhotosChosen` is it.
- **Photos cross the contract as files.** A page is megabytes, and 180 of them in one event would be most of an
  iPhone app's memory. The app names the folder and the host names the files in it. A later host with no files,
  the web, would give the same names in its own store.
- **The camera's `Info.plist` key**, `NSCameraUsageDescription`, joins `tools/bundle-*.sh`, reading "Notebook
  takes photos of pages you want to transcribe."
- **The Mac's File menu** gains "Transcribe Photos…", naming the action, with no key.
- `rfd` is a new library, seen by `host-linux`; its `xdg-portal` feature needs the system's `libdbus`, which
  `tools/setup-linux.sh` installs. `docs/architecture.md` gains its row with the ticket.

## What the interface kit gains

Each is built once in the kit, shaped as `docs/design/controls.md`, "How a control is shaped", with scripts on
`ControlsApp`.

| Control | What it is | Role, states and keys |
|---|---|---|
| `Grid` | Cells of one size in rows, in a scroll view. A drag lifts a cell after 4 pixels under a mouse and after a hold of 400 ms under a finger, the others slide to open its place, and letting go answers the cell and its new place | A `List` of `Row`s labelled by their user, such as "Page 3". The arrow keys move the focus; Alt with an arrow moves the focused cell |
| A concealed `TextField` | A field that draws a dot for each character, offers no copy and no cut, and asks the host for a concealed field | The role `TextField` with a new state `Concealed`; its value is never described |
| A menu on a hold | `HeaderButton` gains a second answer: a right click, or a press held 400 ms, answers `held`, and its user opens a `Menu` | `MenuButton` |
| `ProgressStrip` | A line of text over a thin bar, with up to three worded buttons | "The progress strip" |
| `place_bitmap` | "Drawing a photo": a function that gives display items, and no control | Not described: its user describes what the photo is |

**The new note button** (#187) is the notes sidebar's New Note button with the menu on a hold: "New Note" and
"Transcribe Photos…". A plain press still makes a note.

## Actions

The interface model gains one field, the transcription dialog: closed, or open in one of its four ways at a part.
The pages, the options and the list of models are not in it: the dialog reads them from storage, the settings and
`notebook-app`.

| Action | Name | What applying it does |
|---|---|---|
| `TranscribePhotos` | "transcribe photos" | Opens the dialog the first way. The new note button's menu, the Mac's File menu and scripts name it |
| `ContinueRun(run)`, `AddPagesTo(transcription)`, `RerunOf(transcription)` | none | Open it the other three ways |
| `CloseTranscriptionDialog` | none | Closes it; the waiting pages stay |
| `ChoosePhotos(source)`, `MovePage`, `RemovePage`, `ReplacePage`, `DiscardTranscription` | none | Give back the host service or the storage request |
| `ConfirmTranscriptionDialog` | none | Start, Continue, Add or Rerun, by how the dialog opened; closes it |
| `PauseRun(run)`, `CancelRun(run)` | none | Give back the run's input |
| `ShowRunDetails`, `CloseRunDetails` | none | The strip's details |
| `SaveProviderKey { provider, key }`, `RemoveProviderKey(provider)` | none | Give back the check and the key store requests |
| `ShowPromptEditor`, `SetPrompts { photo, continuation }` | none | Open the editor; write the two settings |

A key typed into the pane's field reaches `SaveProviderKey` as `SecretBytes` and is in no log of actions.

## Scripts

`docs/design/scripts.md` gains these with the tickets that need them. Only the test host takes the steps that
answer for a provider or a host.

| Line or step | Meaning |
|---|---|
| `photo sources <source>, ...`, `page cropping on`, `background work continued` | Scene lines: the abilities the test host reports beyond the `host` line's |
| `provider key <provider> "<key>"` | A scene line: the test key store holds that key at launch |
| `photos arrive "<file>", ...` | Answers the open `ChoosePhotos` with those literal photos of `notebook-test-support/photos/`, in order, then `PhotosChosen` |
| `photos are cancelled` | Answers it with `PhotosChosen` alone |
| `photos are prepared` | Answers every open `PreparePhoto` by preparing the photo with `host-shared`'s code |
| `photos are decoded` | Answers every open `DecodePhoto` by decoding with `host-shared`'s code |
| `page <n> is cropped to <eight numbers>`, `page <n> has no paper` | Answers a `CropPhoto` |
| `provider answers "<file>"` | The next open provider call is answered from `notebook-test-support/provider-replies/<file>`: a status, headers and a body as the provider would send them |
| `provider answers nothing` | The call fails with no reply |
| `the system ends background work` | `BackgroundWorkEnded` |
| `expect provider request "<file>"` | The last request sent equals the stored request: its address, its headers but the key's, and its JSON, with each photo's base64 replaced by the photo's file name |
| `expect provider key sent <provider>` | That request carried the scene's key for that provider, in that provider's header |
| `expect run <n> <state> [<reason>] <read> of <pages> pages` | Storage's row for the `n`th run made in the script, and its count |
| `expect progress strip "<line>"`, `expect progress strip none` | The strip's line |
| `expect waiting pages <n>`, `expect photo files <transcription n>: <name>, ...` | The rows, and the files in a transcription's folder |
| `expect generation <n> pages <a> to <b>, context <c or none>` | A generation's pages, by their place in the transcription |
| `expect generations <n>` | How many generations the library holds |
| `expect bitmap drawn page <n> at <x> <y>, <w> by <h>` | The last frame drew a bitmap of that page there, wherever it is: the grid here, and 4.6's row, list and gallery |
| `expect decoded pixels at most <n> MB` | What `DecodedPhotos` holds |

- **Notes and blocks are asserted by `expect note <n> blocks`,** with each block's sources and annotations as the
  literal words of 4.2's block line (`docs/design/generated-text.md`, "In scripts"), which 4.2's ticket 2 builds.
  A generation a run makes during a script is numbered after the scene's generations, in the order made, and its
  id is fixed, so a block line names it as it names one the scene wrote. After the first reply of "Literal
  replies" is committed for a run with no generation before it:

```
expect note 1 blocks body "June 17th" source 0 to 9 generation 1 at 0 date 0 to 9 month shown 6 day shown 17 year guessed 2026, body "Today was a sunnny day and I went out." source 0 to 38 generation 1 at 10 alt 12 to 18 unresolved generation 1 22 to 28 reading "sunnny" reading "sunny" 97, bullet "Milk" source 0 to 4 generation 1 at 49
```

- **A transcription in the scene** is written with 4.2's lines, `transcription pages`, `generation run`,
  `generation pages` and `notes of generation` (that note, "In scripts"), which 4.2's ticket 4 builds. From 4.3's
  upgrade step on they write its columns too, and three of them take more words:

| Line | What 4.3 gives it |
|---|---|
| `transcription pages <n>` | Its pages do not wait, were added at the transcription's time, and have no photo, as a page the conversion of #184 made |
| `transcription pages <n> photos "<file>", ...` | Each page has that literal photo of `notebook-test-support/photos/` as its page photo, one for each page in order, with its size in the row and its file in the transcription's folder |
| `generation run` | The run is stored as "Tables" says of a run made before the step: finished when the generations under it name every page, and otherwise paused, Set aside; its provider, model and thinking its newest generation's; 8 pages a request, split on, the rest off |
| `generation run paused` | The same run paused with the reason Paused, so the progress strip shows it and Continue goes on from its first unread page |
| `generation run cropped`, `generation run one note`, each after `generation run` and before `paused` | The run crops pages, or does not split into notes |
| `generation pages <a> to <b> ... by "<provider>" "<model>" thinking <level>` | The generation's provider, model and thinking, which its run takes when the generation is its newest. Without the words they are empty, as 4.2 writes them, and such a run cannot be continued until a Continue gives it a model |

  A transcription that is not started is not written in the scene: a script reaches one by `photos arrive`.
- A recorded reply is a file a person can read: the first line the status, then headers, a blank line and the
  body. `tools/record-provider-reply` writes one from a real call with the owner's key, by hand only, never in
  `verify`, and removes the key from what it writes by `remove_key`.
- `ControlsApp` gains the pages `grid`, `progress strip` and `bitmap`, the last a literal photo decoded by the
  host and drawn to fit and to cover.
- On the script driver `photos are decoded` fails, as every step that answers for a host does.

## Testing

By the spec's testing decisions, through the highest seam that shows each:

- **`model-providers`**: each provider's request as a literal for a first request and a continuation; each row of
  the table of failures from a literal reply; each list of models from a literal body; `remove_key` on the table
  of forms; the cost's literal; `model_name` for a model of the table and for one the build does not know; an
  address outside the five refused.
- **`notebook-transcribing`**: the parser against "Literal replies" and its list; `plan_request` for the page
  counts, the byte limit, the context page and the previous text's cut; `plan_commit` for split on and off, the
  join and each condition that refuses it, confident alts at 95 and 94, a likelier reading listed second, reading
  0 the most confident, the date carry, a second date, and a generation of 1,000,000 bytes and of one more; the
  estimate's literal; `RunQueue` stepped through a run, a failure of each kind, two runs in turn, Pause with an
  answer in flight, and Cancel with no generation.
- **Storage**, on real files: the step from the version before, with a finished run, an unfinished one and a
  transcription with none; every request of "Storage's requests"; a commit refused when the tail moved; a run
  stored as finished reading as paused after a page is added; a new claim written by Start, Continue, Add and
  Rerun, and cleared by Pause and by a finish; opening a file pausing the runs claimed here and clearing their
  claims; `ReadNextRequest` passing over an unread page written behind the last page read, until the run is
  continued; `RemoveRun` clearing the showing run and deleting a transcription left with no run and no page;
  files removed with their rows and swept when no row names them.
- **Hosts**: `host-shared`'s preparing on literal photos, one for each Exif orientation, a large one and a HEIC
  file: sizes, orientation and refusals out. Its decoding of the same photos at each of the four sizes: the sizes
  out, upright for each orientation, and a refusal for a file that is no photo. The Apple paths and cropping are
  checked on the Mac.
- **Drawing a photo**: in `drawing-vello`, a bitmap drawn on the processor target equals a stored image, and the
  graphics card target is `graphics-card-pixels`'; two display lists naming one bitmap are equal. `DecodedPhotos`
  against literal asks and answers: the size chosen for each drawn size, a smaller bitmap answered while a larger
  is decoded, two decodes out at once with the newest first, an ask dropped when no longer wanted, the 64 MB and
  the one bitmap of 2,576 with the one drawn longest ago let go, and a file written again. `place_bitmap`'s items
  as literal rectangles, and the page `bitmap` as a stored image.
- **Scripts on the test host**: choosing files, the grid's thumbnails drawn once decoded, a replaced page's new
  thumbnail and a missing file's "Photo unavailable", the two subtitles, the grid's reorder, replace and remove,
  quitting and finding the pages again, Discard; Start with the notes and blocks after each commit; a paragraph
  joined across requests and the join refused after an edit; Pause, each failure and Continue; `launch again`
  mid-run and the run paused; a second transcription behind a first; a typed undo before and after a commit; a
  rerun's hidden notes and its switch; Add; a key saved, refused, replaced and removed; a run with no key opening
  settings; the prompt editor's Done; the iPhone's abilities with background work ended.
- **A key never appears**: a script whose provider answers echo the key in a body, a header and an error asserts
  that no description, strip line or `pause_detail` holds it in any form.
- **`livetree task end-to-end`** gains transcribing two files against the recorded provider, which the real
  program reaches through an environment variable naming a folder of recorded replies, read by
  `model-providers-net` in a build with the feature `recorded` that only the tools turn on.
- **By hand**: `tools/transcribe-for-real` runs one page through a provider with the owner's key.

## Options weighed

- **Photos as rows.** One file to back up, and every upgrade step would copy gigabytes, every open would map them,
  and 4.4 would read a blob out of SQLite to send it.
- **The storage thread decoding photos.** It would put an image library under `notebook-store`, and a platform
  difference, ImageIO against `image`, outside a host.
- **Photos through the contract as bytes.** No folder for the host to know, and hundreds of megabytes in events.
- **A photo decoded in shared code**, by the `image` library everywhere. One decoder, and megabytes of it in the
  iPhone app beside ImageIO, which decodes at a reduced size without the whole photo in memory.
- **A photo as a view of the platform's laid over the frame**, as the paste control is. No decode in the app, and
  then nothing of ours could be drawn over it, the test host could not show it, and Linux has no such view.
- **A photo named in the display list by its file**, decoded by the renderer. The renderer would read files and
  hold a cache with rules, and a frame would wait for a decode or draw without saying what it left out.
- **A cache of thumbnails for the grid alone**, with 4.6 building the bitmap's other sizes. Two caches of the
  same files, or one whose rules change under its first user.
- **A crop baked into the page photo.** One file a page, and then Crop pages could not be changed for a rerun, a
  bad crop could not be put right, and 4.6 would have nothing to outline.
- **A cropped photo for each run.** It keeps a run's crops as they were, and costs a file for each page of each
  run for a result that the same original and the same corners always give.
- **A table of waiting pages apart from `transcription_pages`.** Two tables with the same columns, and Start and
  Add would move rows between them where they now clear a flag.
- **Finished worked out, never stored.** Then nothing says whether a run with unread pages is to go on by itself,
  and adding pages would start every run of the transcription.
- **The run on a thread of its own, behind a contract like sync's.** ADR 0019 exists so that another engine can
  take sync's place. Nothing is to take a run's place, a run's every step ends on the interface thread, at a save
  or a commit, and a pure state machine there is tested the same way with one less seam.
- **The provider seam above HTTP**, a trait with a method for each provider call. Tests could then not show the
  JSON a provider is sent, which the spec asks for, and a recorded reply would be our type and not the provider's.
- **A system prompt where a provider has one.** Three shapes of request, and an order of parts that depends on the
  model.
- **Keeping the answer of a paused request.** "Pause, Continue and Cancel".
- **Streaming replies**, so a call could be stopped and progress shown inside a request. A second way to read each
  of five providers, with errors that arrive after a 200. It waits: a row in `docs/not-yet.md`.
- **A guessed date part with no value.** "Dates".
- **Reading markdown's headings and bold from a reply.** The prompt asks for neither, and a model that adds them
  on its own would then format what the writer did not. It waits: a row.
- **The prompts kept on the run.** Continue could not pick up an edited prompt, which is the reason a person
  edits one mid-run.

## What 4.3 builds from this

Each row is a ticket: a vertical slice, built test first, on Linux first, that leaves `livetree task verify`
passing. Every ticket takes the spec's own blockers (#194): #185, #181 and #157. Ticket 17 was added after the
others had their numbers, when 4.6's note showed that the dialog needs it; it is built before ticket 12.

| Ticket | What it takes from this note | Blocked by |
|---|---|---|
| 1. The iPhone experiment | On a real iPhone, from the Rust host: the system camera kept open for several photos, the hand-declared photo picker, and `BGContinuedProcessingTask` with its limits. It builds nothing that ships, writes `docs/research/`, and corrects "What the host contract gains" and "Leaving the app" | |
| 2. Pages and their photos in storage | The whole upgrade step, for all three tables; `transcription_pages`' columns, `page_crops`, 4.2's inserts and scene lines writing the new columns with the scene words `photos`, `paused`, `cropped`, `one note` and `by`, `PhotoFolder`, the waiting pages' requests, files removed and swept | 4.2's ticket 4 |
| 3. Choosing and preparing photos on Linux | `photo_sources`, `ChoosePhotos`, `PhotoArrived`, `PreparePhoto`, `host-shared`'s preparing, the Linux file chooser, the HEIC refusal, the test host's steps | 2 |
| 4. The kit's grid, concealed field, menu on a hold and progress strip | "What the interface kit gains", the pages of `ControlsApp` | 4.1's kit tickets for the panel and the form |
| 5. The providers | `model-providers`: the five requests and replies, the failures, the lists of models, the limits, the price table with `model_name`, `remove_key`, the recorded provider; `model-providers-net` and its thread; a recorded reply of each provider through `tools/record-provider-reply` | |
| 6. The reply grammar | The default prompts with their hashes, `parse_reply`, which sets the flag 4 that 4.2's ticket 4 stores and reads, "Literal replies" | 4.2's ticket 4 |
| 7. A request | `plan_request`, the previous text, `ReadNextRequest` reading forward, the estimate | 2, 5, 6; 4.2's ticket 9 |
| 8. From a generation to notes | `plan_commit` with its limit on a generation's size, `preselect_alts` in `notebook-editing`, `ReadRunTail`, `CommitGeneration`, the open library taking it in, the undo cut | 6, 7; 4.2's tickets 5, 7 and 9 |
| 9. Provider keys in settings | The section, the check on Save, the key store requests, `ProviderKeys`, a key never shown | 4, 5; 4.1's settings pane ticket; #157 |
| 10. The prompt editor in settings | The two settings, the Development section, the editor, the field of many lines | 4.1's settings pane ticket |
| 11. The run | The use of `generation_runs`' columns, the claim written and cleared, `RunQueue`, Start, Pause, Continue, Cancel, `RemoveRun`, the failures, the runs claimed here paused at open, two runs in turn, `ReadRunQueue`, the strip in the notes sidebar and its details | 4, 8, 9 |
| 12. The transcription dialog | The dialog's Pages and Options, the settings of "The choices", "Models", the estimate's line, the new note button's menu, the Mac's File menu, Discard; the grid's thumbnails through `DecodedPhotos`, with the two expectations on bitmaps | 3, 4, 7, 9, 11, 17 |
| 13. Add Pages and Rerun | `AddPages`, `Rerun`, the dialog's two other ways in with their subtitles, the rerun's switch | 11, 12 |
| 14. Photos and cropping on the Mac and the iPhone | ImageIO's preparing and its `DecodePhoto`, `NSOpenPanel`, the camera, the photo picker and Files, `CropPhoto`, `page_crops`, the dialog's Crop pages, the camera's `Info.plist` key | 1, 12 |
| 15. Leaving the app on the iPhone | `background_work`, `BackgroundWork`, `BackgroundWorkEnded`, the two pauses | 1, 11 |
| 16. Closing checks | "Testing" in full, `livetree task end-to-end`, the tool that calls a real provider, the Mac and the iPhone, the rows for `docs/not-yet.md`, and the other notes brought in step | every other |
| 17. A photo in the display list | "Drawing a photo": `Bitmap` and `DisplayItem::Bitmap` on both targets; `DecodePhoto` in the contract, on Linux and on the test host; `DecodedPhotos` with its sizes, its two decodes at once and its 64 MB; `place_bitmap`; the page `bitmap`; the step `photos are decoded` | 3 |

Tickets 2, 4, 5 and 6 block nothing of each other and are built side by side, as are 9 and 10, and 14 and 15.

**What each ticket measures.**

| Ticket | Measures |
|---|---|
| 2 | The cold open on the large generated library with a transcription of 180 pages beside it stays within its budget: the step's tables add no read at launch |
| 3 | Preparing one 12-megapixel JPEG on the Linux machine, with its time written into this note |
| 5 | Building the body of a request of 8 photos of 2 MiB: its time, and the most memory held, written into this note |
| 6 | Parsing a reply of 8 pages, about 30 KB: its time |
| 8 | Writing a commit of 40 blocks in 3 notes on the storage thread, and taking it in on the interface thread, each held to the budgets `docs/design/sync.md` gives a remote change: 95 in 100 within 4 ms and within 2 ms. Saving 3 unsaved blocks while a run commits stays within 3 ms |
| 11 | `ReadRunQueue` and `ReadNextRequest`, reading forward, on a transcription of 3,000 pages with 400 generations: each within the 4 ms of a read of one screen. A frame with the strip showing costs what a frame without it does, within the scrolling budget |
| 12 | The grid scrolling 180 thumbnails: no frame over 16.7 ms on the test host, with thumbnails decoded off the interface thread, and at most 64 MB of decoded pixels held |
| 14, 15 | On the owner's iPhone: a photo's preparing and cropping times, decoding a page photo at each of the four sizes, and how long a run goes on off screen before the system ends it |
| 17 | Decoding a page photo of 2,576 by 1,932 on the Linux machine at 128, at 1,024 and whole, on the host's thread: provisionally within 25, 60 and 150 ms, each set from its first measurement and written into this note |

**Rows this note adds to `docs/not-yet.md`**, each by the ticket that leaves the thing out:

| Row | Ticket |
|---|---|
| A transcription's photos, runs and generations stay on the device that made them, until 4.4 | 2 |
| A camera screen of our own with a framing guide; the system's camera is used | 14 |
| Photos from the photo library on the Mac | 14 |
| HEIC photos on Linux | 3 |
| Cropping on Linux, which has no page detector | 14 |
| Putting a wrong crop right by hand | 14 |
| A request in flight when a run is paused or cancelled is abandoned, not stopped, and the provider bills it | 11 |
| Streaming a reply, to stop a request and to show progress inside one | 5 |
| The reply of a failed request is not kept; only the provider's or the parser's words are | 11 |
| A nested list in a reply comes out flat, and markdown's headings, bold and italics stay as characters | 6 |
| A day or a month the text does not show is not checked against the date mark; only the year is | 6 |
| Today is the day in UTC when a date part is filled in | 6 |
| Add Pages and Rerun have no menu item until 4.6 | 13 |
| Reordering or removing a page after Start | 12 |
| A run goes on off screen only as long as the iPhone allows; nothing runs it on the sync server (open question 0007) | 15 |
| Prices and models' names are compiled in and dated; a model newer than the build has no price and is named by its provider's id | 5 |
| A decoded photo is not kept on disk: a thumbnail is decoded again each time the app is opened | 17 |
| A cost for OpenRouter from its catalogue's own prices, and xAI's from the cost its reply states | 5 |
| A provider's rate limit is not waited out by the app; the person continues | 11 |
| The ChatGPT sign-in, audio and translation | 16 |

`docs/architecture.md` gains the four crates and the two libraries with the tickets that add them, and the bitmap
under `drawing` and `drawing-vello` with ticket 17,
`docs/design/host-contract.md` and `docs/design/controls.md` each gain a pointer to this note with the ticket that
changes what they describe, `docs/design/storage.md`'s "Rebuilding" gains nothing, since no value of this note is
worked out from blocks, and the row of `docs/not-yet.md` on transcribing photos from the toolbar is rewritten to
name the new note button.
