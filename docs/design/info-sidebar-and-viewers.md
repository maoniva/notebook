# The info sidebar and the transcription viewer

How a transcription shows beside its notes and what opens from there: the transcription row in the info sidebar and
its menu, the transcription viewer with its text, photos and replies, the gallery with its zoom, how a photo is
drawn at all, previewing and switching generation runs and following a switch, and Split Note Here and Merge with
Previous Note. It is the design note Phase 4.6's spec asks for (#193), written before any of its code.

The owner's decisions of 23 November 2026 govern it and are in the spec; this note does not repeat their reasons.
It settles what the spec lists under "Left to the design note and the tickets" and everything else the interface
needs decided, and says where it narrows or adds to the spec ("Where the design departs from the spec").

4.6 is the last sub-phase and mostly interface over the five before it. It uses their notes as written:
`docs/design/settings.md` (4.1, branch `phase-4-settings-design-note`), `docs/design/generated-text.md` (4.2,
`phase-4-model-text-design-note`), `docs/design/transcribing.md` (4.3, `phase-4-transcribing-design-note`),
`docs/design/transcriptions-across-devices.md` (4.4, `phase-4-across-devices-design-note`) and
`docs/design/alts-mode.md` (4.5, `phase-4-review-design-note`). "What the other notes change" lists the few places
where 4.6 needs one of them to say more.

The design is fresh (ADR 0001). `docs/research/old-app-library.md`, section 5, and the reading report "the Swift
app's review side" on #169 say how the Swift app's info pane and viewers behaved. The owner wants the main
interface to look like the Swift app, as a soft requirement; where this note agrees with it, the reason given here
is the reason.

**What it assumes of Phases 2 and 3**, as `phase-3-sync` has them: the info sidebar's headers and their placing,
the Note Actions menu, the kit's menu, dialog, list, header button and text field (`docs/design/sidebars.md`,
`docs/design/controls.md`); the interface model and its one function (ADR 0014); scroll views (ADR 0015); remote
changes and the multi-device harness (`docs/design/sync.md`).

**No decision record.** Nothing here contradicts one. Every change to content is an edit (ADR 0003); the two
differences between platforms it meets, decoding a photo and a pinch, are a host service and an event with a kind
of place (ADR 0006); every control is the kit's (ADR 0009); what is open changes only by an action (ADR 0014);
every region that scrolls is a kit scroll view, and the gallery, which pans by a transform, has none (ADR 0015);
the hosts keep one window, so the viewer is drawn in the app area (`docs/not-yet.md`).

## The decisions in one table

| Question the spec left | Answer | Where |
|---|---|---|
| The row's sizes and the picture's | A row 48 / 56 tall, a picture 32 by 40 / 36 by 46, a label of up to two lines, the Note Actions button's twin | "The transcription row" |
| How pinned rows lie beside the note headers | Under the note's header, each row at its text's top, never above the reading line 4 below the header, stacked 4 apart, clipped under whatever is above it | "Where a row lies" |
| Where a row's label comes from | One read of a note's sources, not waited for, kept by the shell until a save, a commit or a remote change touches the note | "What a row reads" |
| The viewer's sizes | The room less 32 on each side, at most 1280 by 900; side by side from 720 wide, tabs under that; a sheet with a finger | "The transcription viewer" |
| How the viewer's text is laid out | The notebook view's block layout and drawing, read only, over a column of the viewer's own: `notebook-drawing` for the blocks, a small pure module for the places | "The text" |
| Where the read only popovers sit | By 4.5's placing rules, inside the text side | "Annotations in the text" |
| How a photo is drawn | A bitmap in the display list, decoded by the host off the interface thread at the size it is drawn | "Drawing a photo" |
| The gallery's zoom limits | From the fit to 3 device pixels for each pixel of the page photo, and at least 4 times the fit | "The gallery" |
| How the photo side follows the reading line | It moves only when the page at the reading line changes; a person's own scroll of it is left alone until then | "The photos" |
| How the follow rule finds its note fast | 4.2's page order of one run's notes, through `notes_of_run`: the cost is the run's notes, never the library's | "Following a switch" |
| What is stored | Nothing. No table, no column, no saved choice | "What is kept where" |
| Where the code lives | One new crate, `notebook-transcription-viewer`, in layer 4; the row in `notebook-info-sidebar` | "Which crate owns what" |

## Where the design departs from the spec

Each is this note's decision, with its reason at the place named.

1. **Dividers in the viewer's text are of two kinds.** The spec has a divider before each note's first text. Where
   the model began an entry and no note begins, as after a merge or a note deleted for good, a plain line stands
   ("The text").
2. **A pinch on a photo in the list opens the gallery** and goes on as its zoom, so that one place holds a zoom
   ("The photos").
3. **The arrow keys pan a zoomed photo.** At the fit, Left and Right are previous and next, as the spec says; Page
   Up and Page Down are previous and next always ("The gallery").
4. **Following applies to the note being read too**, when the caret is elsewhere, and to a switch that arrives by
   itself: a finished rerun and a switch from another device ("Following a switch").
5. **A row's picture is never fetched for**: it shows the photo when the device holds it and a drawn page
   otherwise (open question 0011).
6. **A Reply section has a Copy button** beside its selectable text, and its usage line ends with the cost when
   one is known ("The replies").
7. **The text's right click menu holds Cut, Copy and Paste** above Split Note Here, since no such menu exists yet
   ("Split Note Here").
8. **Show Alts stays in the Note Actions menu** as 4.5 built it, beside the row's item (open question 0012).
9. **Continue also shows for a run that is quiet on another device** (4.4), which the spec, written for the states
   of 4.3, calls paused ("The menu").

## Words this note uses

`GLOSSARY.md` holds transcription viewer, generation run, generation, photo transcription page, alts mode and the
rest. These are for how the code is built, and stay out of the glossary; 4.3's page photo, original and cropped
photo are used as that note defines them.

- **Row**: the transcription row of the spec, one for each transcription a note's blocks point into.
- **Reading line**: in the info sidebar, the line 4 below the bottom of a note's header; in the viewer's text, the
  line 96 below the top of the text.
- **Entry**: the text of a generation run from one parsed block that starts a note to the next.
- **Piece**: a parsed block, or the part of one that lies on one page, as the viewer lays it out.
- **Gallery**: the surface over the viewer that shows one page at a time and zooms.
- **The fit**: the size at which a whole page photo lies inside the gallery's room.
- **Bitmap**: decoded pixels, as the display list carries them.
- **Viewed run**: the run the viewer shows, which is the showing run until another is previewed.

Sizes are in pixels of the app area, written "mouse / finger" as `docs/design/controls.md` writes them.

## Which crate owns what

One crate is added, in layer 4 beside the sidebars, the toolbar, `notebook-settings-pane`,
`notebook-transcription-dialog` and `notebook-alts-mode`. No layer changes.

| Crate | What it gains |
|---|---|
| `drawing` | `Bitmap`, and `DisplayItem::Bitmap` |
| `drawing-vello` | Drawing a bitmap on both targets, by the paint it already draws an emoji's picture with |
| `host-contract` | `ServiceRequest::DecodePhoto`, `HostEventKind::Magnify`, `HitKind::Zoomable`, a read only text input field |
| `host-shared`, the hosts | Decoding with the library 4.3 prepares photos with; the pinch on each platform |
| `interface-kit` | `ZoomView`; placing a bitmap to fit or to cover; a dashed outline; a text field that is read only |
| `model-providers` | `model_name`, a model's name for a person, beside each row of the compiled price table |
| `notebook-transcribing` | The words of a row's label, a run's two lines, a usage line and the viewer's header; the items of a run's text; the pages a note's sources cover |
| `notebook-editing` | The edits `SplitNote` and `MergeNotes` |
| `notebook-store` | The reads of "Storage's reads" |
| `notebook-library` | The whole of a note read for a split or a merge; a note that became hidden reported with what hid it |
| `notebook-editor` | The viewer's field of the interface model, the actions of "Actions", the gap's gesture |
| `notebook-info-sidebar` | The rows: their places, what they draw, and their menu |
| `notebook-transcription-viewer`, new, layer 4 | The transcription viewer: its header, the text, the replies, the photos and the gallery, built from the kit's controls and `notebook-drawing` |
| `notebook-transcription-dialog` | The subtitles of Rerun and Add Pages |
| `notebook-toolbar` | Split Note Here in the more bar |
| `notebook-app` | Holds the viewer and the read only popovers, keeps the rows' answers and the decoded photos, routes input, follows a switch |
| `host-macos` | The pinch, and no menu bar item |
| `notebook-test-support` | The steps and scene lines of "Scripts"; a generated transcription with photos |

- **Why the viewer is a crate of its own.** It is a part of the app as the settings pane and the transcription
  dialog are: kit controls and rules with literals to test, seen by `notebook-app` alone. In `notebook-app` it
  would put a layout, three scroll views and a gallery into the shell.
- **Why it does not hold the popovers.** A crate of layer 4 never depends on another. The viewer answers which
  annotation was pressed and where it lies; `notebook-app` shows `notebook-alts-mode`'s popover there with
  `PopoverUse::ReadOnly`, as 4.5 planned.
- **Why the row is `notebook-info-sidebar`'s.** It is placed by the same geometry as the note's header, in the
  same column, drawn in the same frame from the same viewport offset.
- **Why the words are `notebook-transcribing`'s.** "Pages 12–19 of 180" and "Claude Sonnet 5.5 · High thinking"
  are pure functions of numbers and options, read by the row, the menu, the viewer and the dialog's subtitle. In
  layer 2 each of the four reaches them, and their tests are tables of literals.
- **Why `ZoomView` is the kit's.** A scale and an offset kept inside limits, changed by a pinch, a wheel, a drag
  and keys, know nothing of pages. In the kit it has a page of `ControlsApp` and scripts of its own.

The viewer's interface is small in the sense of `mattpocock-skills:codebase-design`: the shell tells it the room,
hands it what storage and the photos answered, passes it events and time, and reads back what the person asked.
The two arrangements, the items and their places, the following of the photo side, the gallery and its zoom stay
behind that.

```rust
impl TranscriptionViewer {
    pub fn open(opening: ViewerOpening, theme: Theme, fonts: &mut Fonts) -> Self;   // the run, where to open, the pointer
    /// The room it may lie in. Sent again whenever the app area changes.
    pub fn lay_out(&mut self, room: Rect, fonts: &mut Fonts);
    /// What storage answered: the run's outline and text, the replies asked for, the transcription's runs.
    pub fn take(&mut self, answer: ViewerAnswer, fonts: &mut Fonts);
    /// A page's photo as it is now: a bitmap, being fetched, being decoded, unavailable or not here.
    pub fn set_photo(&mut self, page: PageId, photo: PagePhotoState);
    pub fn handle_event(&mut self, event: &HostEvent) -> ViewerResponse;
    /// The reads, the photos at their sizes and the frames it wants now.
    pub fn drain_wants(&mut self, wants: &mut Vec<ViewerWant>, requests: &mut Vec<HostRequest>);
    /// The annotation a read only popover is asked for, and where its stretch lies in this frame.
    pub fn pressed_annotation(&self) -> Option<PressedAnnotation<'_>>;
    // close, hit_kind, advance, is_still, draw, describe
}

pub enum ViewerAsk {
    Close,
    GoToNote(NoteId),
    PreviewRun(GenerationRunId),
    UseViewedRun,
    CopyText(String),
}

pub enum ViewerWant {
    RunText(GenerationRunId),
    Replies(Vec<GenerationId>),
    Photo { page: PageId, longest_edge: u32 },
    FetchAgain(PageId),
}
```

The names are a starting point for the tickets; what is behind the interface and what the shell is told is the
decision.

## The transcription row

A note shows one row for each transcription its blocks point into (4.4's word: `block_generations` holds a row for
the block and a generation of the transcription), in the info sidebar, under the note's header.

| Part | Size and place | What it is |
|---|---|---|
| The row | 48 / 56 tall, the sidebar's content wide | A `Group` labelled "Transcription" |
| The picture | 32 by 40 / 36 by 46, 16 in from the content's left edge, centred in the row's height, corners of radius 4, with the sidebar's hairline around it | The note's first page of that transcription, scaled to cover the rectangle about its middle. A `Button` labelled "View Page 12" |
| The label | 8 after the picture, up to the badge; at 12 on 16 / 13 on 18, in the ink at 70 in 100; one line, or two where one does not fit, the second cut with an ellipsis | A `Button` labelled by its words |
| The badge | 6 after the label's last word, on its first line: a spinner 12 across, or a filled circle 8 across in `unresolved_alt_underline`'s orange | `text "Running"` or `text "Paused"` |
| The three dots | The kit's `HeaderButton`, 28 by 26, 8 in from the sidebar's edge, centred in the row's height: the Note Actions button's twin | `menu button "Transcription Actions"` |

At the sidebar's narrowest, 230, the label has 116: "Pages 12–19 of 180" takes one line and "Transcribed · not on
this device yet" two.

**The label** is `notebook_transcribing::pages_label(pages_of_the_note, pages_in_all)`, where the note's pages are
the places, from 1, of the pages its sources and its alts' own sources cover among the transcription's pages that
do not wait:

| The note's pages | Label |
|---|---|
| Every page, and more than one | "8 pages" |
| Every page, of one | "1 page" |
| One page | "Page 37 of 180" |
| Pages in a row | "Pages 12–19 of 180", with an en dash |
| Any other set | "9 of 180 pages" |

**The picture** shows the page photo when the device holds its file, decoded at 128 ("Drawing a photo"). When it
does not, the row draws a page in outline, a picture of the kit's, and asks for no fetch: a person scrolling a
notebook would otherwise download a whole page photo, megabytes, for each row passed
(`docs/open-questions/0011-fetching-a-photo-for-a-transcription-row.md`). The row follows `PagePhotos` (4.4), so
once the viewer or a run has fetched the page its photo shows.

**The badge** shows on one row only: the row of the showing run's last note, which is 4.2's "the run's last note",
where new pages continue. It is the spinner while the showing run is active, on this device or another, and the
orange circle while it is paused, for any reason. A finished run shows none.

**Presses.**

| On | What it does |
|---|---|
| The label | `ShowTranscriptionText { note, transcription }`: scrolls so that the top of the transcription's first text in the note lies at the reading line. The selection stays |
| The picture | `OpenTranscriptionViewer { transcription, at: Page(that page) }` |
| The three dots | Opens the menu, as Return, Space or Down do while the button has the keyboard's focus |

The row is one stop of the keyboard's focus after its note's header, and Left and Right move among its three
controls, as in the header's group.

**A row with none of its text left** is one whose transcription the note points into only through alts whose text
was replaced, so that no source of the note names it. It is drawn at half opacity, and a press anywhere on it
opens its menu. Its label still counts the pages its alts stand on.

**A row whose records are not here.** A note that holds a source or an alt naming a generation this device does
not hold gets one row for all such generations, since nothing tells their transcriptions apart: the drawn page, the
label "Transcribed · not on this device yet", no badge, and a menu in which only Show Alts can be chosen. It is
what a device shows between a note's blocks arriving and its generations (4.4, "Hidden notes"), and for a note
copied from another library. When the generations arrive, the remote change that writes them asks for the row
again.

### Where a row lies

`notebook-app` gives `notebook-info-sidebar`, beside where each note's text lies on screen, where each row's text
lies: `row_text_top`, the top of the first block that holds text from the transcription, and `row_text_bottom`,
the bottom of the last. A block that is not laid out is outside the viewport, above it or below by its order key
against the laid out blocks of its note, and counts as far on that side.

With H the top of the note's header as `docs/design/sidebars.md` places it, h the row's height, and the note's
rows in the order of their `row_text_top`, rows with no text left last:

- **The reading line** is `line = H + 44 + 4`.
- **A row's floor** is `floor(1) = line`, and `floor(i) = max(line, top(i − 1) + h + 4)`.
- **A row's top** is `top(i) = min(max(row_text_top(i), floor(i)), max(row_text_bottom(i) − h, row_text_top(i)))`.
  So a row sits beside its text's first line, is held at the reading line while its text runs past it, and leaves
  with its text's last line.
- **A row with no text left** takes `row_text_top = row_text_bottom = text_bottom − h`, the note's end.
- **It is drawn** only while `row_text_bottom` is below `line` and `row_text_top` above the bottom of the app area,
  and it is drawn clipped to below its floor. So a row leaving with its text slides under the row above it, or
  under the note's header, and two rows never share a pixel.

Worked: a note whose header is pinned, H = 54 with a mouse, has `line` 102. Its one row, whose text runs from far
above to `row_text_bottom` 400, lies at 102. When the text's last line has risen to 130 the row's top is 82, and
the 20 above its floor are clipped. A second transcription whose text starts at 300 has its row at 300 while the
first is at 102, at `102 + 48 + 4 = 154` once its text has risen that far, and at 102 when the first has gone.

The margins of a note view are at least 200 each, so a short note's rows run into its own bottom margin and never
reach the next note's header.

### What a row reads

Two reads, neither waited for, as a search is not. `notebook-app` keeps their answers in one place, `RowAnswers`,
and the info sidebar draws a row from the frame its answer is in.

- **`ReadNoteTranscriptions(note)`**, for each note whose text is in view while the info sidebar shows at all: the
  rows of the note ("Storage's reads"). Asked again for a note after a save that wrote one of its blocks whose
  sources or annotations were not empty before or after, after a generation's commit or a remote change that
  wrote one of its blocks, and after a remote change that wrote a generation. The row therefore follows a save:
  text deleted from a page changes the label when the save is answered.
- **`ReadTranscription(transcription)`**, for each transcription a row in view names: its pages, its runs and the
  showing run's last note. Asked again after anything that wrote a transcription, a run, a generation or a page:
  a commit, `RunQueue`'s stored steps, a switch, and a remote change of one of 4.4's four kinds.

A closed info sidebar asks for neither, as it builds nothing (`docs/design/sidebars.md`). An answer for a note no
longer in view is dropped after 200 notes are held.

## The menu

The kit's `Menu`, opened from the three dots, labelled "Transcription Actions". Its items, in the spec's order:

| Item | Second line | Can be chosen | What it does |
|---|---|---|---|
| Show Alts | | Always | `ShowAltsIn(note)` (4.5): turns alts mode on and goes to the first stop in this note |
| Preselect Obvious Alts | | While the records are here | `PreselectObviousAlts(showing run)` (4.5) |
| Add Pages… | | While the records are here and no run of the transcription is active | `AddPagesTo(transcription)` (4.3) |
| Continue | "Page 121 of 180": the place of the first page the run has not read, of the pages in all | Shown only while the showing run is paused, or active on another device and quiet (4.4) | `ContinueRun(showing run)` (4.3), which opens the dialog at Options |
| View Transcription | | While the records are here | `OpenTranscriptionViewer { transcription, at: Note(note) }` |
| Runs | | While the records are here | A submenu, below |
| a section line | | | |
| Rerun… | | While the records are here and no run is active | `RerunOf(transcription)` (4.3) |

- **"The records are here"** is the row having an answer of `ReadTranscription` that names a showing run.
- **An active run** is one active on any device (4.4). Add Pages… and Rerun… are disabled then, where 4.3's dialog
  would refuse them with "Wait for this transcription to finish, or pause it."
- **Show Alts does not toggle.** It reads the same while alts mode is on and goes to the note's first stop again.
  The Note Actions item of 4.5, which reads Hide Alts while the mode is on, stays as it is
  (`docs/open-questions/0012-show-alts-in-two-menus.md`).

**Runs** lists the transcription's runs, oldest first, the showing one checked. An item's two lines are
`notebook_transcribing::run_title` and `run_details`:

| Line | Parts, joined by " · " | Example |
|---|---|---|
| Title | The model's name; the thinking, as "Low thinking", "Medium thinking" or "High thinking"; "Cropped" when the run crops pages; "One note" when it does not split into notes | "Claude Sonnet 5.5 · High thinking · Cropped · One note" |
| Second line | The day the run was made, as "Oct 15", with the year when it is not this year's; the cost, when every generation of the run has one; "1 note" or "6 notes", the run's notes that are not deleted; "180/200 pages", only when the run has not read every page | "Oct 15 · $4.46 · 6 notes · 180/200 pages" |
| Second line of an active run | | "Running" |

- **The model's name** is `model_providers::model_name(provider, model)`: the name beside the model's row in the
  compiled price table (4.3), and the provider's own id for a model the build does not know.
- **The cost** is the sum of the generations' `cost_microdollars`, shown in dollars and cents, rounded half up:
  4,460,736 reads "$4.46". A sum under one cent reads "<$0.01".
- **Choosing a run** that is not the showing one applies `ShowRun { transcription, run }` ("Switching runs"). The
  items other than the checked one are disabled while a run of the transcription is active.

## Drawing a photo

Nothing before 4.6 says how a photo reaches the screen: the display list holds shapes and glyphs, and 4.3's grid
"draws a thumbnail" without saying with what. The row, the viewer and that grid need the same three things.

**A bitmap in the display list.**

```rust
/// Decoded pixels: `width × height × 4` bytes, red, green, blue and alpha, the colours multiplied by the alpha.
pub struct Bitmap { pub id: BitmapId, pub width: u32, pub height: u32, pub pixels: Box<[u8]> }
pub struct BitmapId(pub u64);       // made with the bitmap and never reused while the program runs

DisplayItem::Bitmap { bitmap: Arc<Bitmap>, rect: Rect }
```

- The item draws the whole bitmap into `rect`, scaled, with the sampling `drawing-vello` already gives an emoji's
  picture. A part of a bitmap, a rounded corner or a zoom is the item inside a `Clip`, which exists.
- **Two display lists that name the same bitmap are equal by its id**, so a test compares a frame without
  comparing megabytes, and the pixels are asserted through a stored image where they matter.
- **On the graphics card** the renderer keeps one texture for each id, made the first time a frame names it, and
  lets go of the textures whose bitmaps no `Arc` holds any more when a frame ends. On the processor the pixels are
  the paint's.
- **It is plain data**, as the rest of the list is: nothing in `drawing` decodes anything.

**A host service that decodes.**

| Added to the host contract | What it is |
|---|---|
| `ServiceRequest::DecodePhoto { file: PathBuf, longest_edge: u32 }` | Decode this photo so that its longer edge is `longest_edge` device pixels, or its own size where that is smaller, off the interface thread |
| reply `PhotoDecoded(Arc<Bitmap>)` | The pixels, upright |
| reply `Failed(Refused)` | The file is missing or cannot be decoded |

| Host | With |
|---|---|
| iOS, macOS | ImageIO in `host-apple`: `CGImageSourceCreateThumbnailAtIndex` with the transform and the size, which decodes at a reduced size without the whole photo in memory |
| Linux, the test host | The `image` library in `host-shared`, as 4.3's preparing: a JPEG decoded at the nearest of its eighths above the size, then `resize` with `Triangle` |

It is a host's because decoding is where the platforms differ, as preparing is (4.3, "Options weighed": "the
storage thread decoding photos"). The test host answers when a script says `photos are decoded`.

**Decoded photos, kept by `notebook-app`.** `DecodedPhotos` is the one place that holds bitmaps. It is asked for
a page's photo at a size, answers the bitmap it holds or none, and sends `DecodePhoto` when it holds none.

- **Sizes** are four: 128, 512, 1,024 and 2,576 on the longer edge. A photo is asked for at the smallest that is
  at least the device pixels it is drawn at. While a larger one is decoded, a smaller one already held is drawn
  scaled up, so a photo sharpens and is never blank once it has shown.
- **At most two decodes are out at once**, the newest ask first, and an ask whose photo is no longer wanted when
  its turn comes is dropped. So a fast scroll past fifty rows decodes the few that are in view when it rests.
- **It holds at most 64 MB of pixels**, and at most one bitmap of 2,576, which is up to 26.5 MB. Past that it lets
  go of the bitmap drawn longest ago, never one the last frame drew. A row's picture is 65 KB at most, a page in
  the viewer's list 4 MB at most.
- **Which file.** The page photo, `<page id>.jpg`, whose path is `PhotoFolder`'s (4.3). `PagePhotos` (4.4) says
  whether it is here.

## The transcription viewer

`TranscriptionViewer`, in `notebook-transcription-viewer`: a `Panel` (4.1) titled "Transcription", which
`notebook-app` keeps as it keeps the settings pane and the transcription dialog. It shows one generation run, the
viewed run, which is the showing run when it opens.

| | Where the primary pointer is not a finger | Where it is |
|---|---|---|
| The panel | `Centred`: the room less 32 on each side, at most 1,280 by 900 | `Sheet` |
| The body | Side by side when it is at least 720 wide, tabs when narrower | Tabs |

The arrangement of the body is chosen by its width and never by the pointer, so a narrow window on the Mac reads
as a phone does.

**The header**, the panel's, 48 / 56 tall:

| At | What |
|---|---|
| Its leading end | The run menu: a `MenuButton` reading the viewed run's model's name, with two chevrons, described as `menu button "Generation Run"` whose value is the name |
| Its middle | `notebook_transcribing::viewer_header`: "180 pages · 6 notes · $4.46", the pages the viewed run has read, its notes that are not deleted, and its cost only when every generation has one. Left out where the header is too narrow for it and the run menu |
| Its trailing end | Done |

**Side by side.** The photos take the trailing side: `clamp(0.42 × W, 300, 560)` of the body's width W, behind a
hairline. The rest is the text side, with a band 40 tall at its top holding a `Choice` of "Text" and "Reply", 12
in from its leading edge, and under it what was chosen.

**Tabs.** A band 48 tall under the header holds a `Choice` of "Text", "Photos (12)" and "Reply", 16 in from each
side, and the body shows the one chosen. The number is the viewed run's pages.

**Opening.** `OpenTranscriptionViewer { transcription, at }` opens it on the showing run, at one of:

| `at` | Where the text is scrolled to |
|---|---|
| `Note(note)` | The divider of that note, at the top; the run's start when the note has none in this run |
| `Page(page)` | That page's caption, at the top; under tabs the viewer opens on Photos, at that page |

While the run's text has not been answered the body reads "Loading…" in the secondary ink, centred.

**Keys.** The panel takes every key while it shows (4.1). Tab goes round its controls. With the focus on the text,
the photos or the replies, Up, Down, Page Up, Page Down, Home and End scroll that list. Escape closes, in this
order: an open read only popover, the gallery, an open menu, the viewer.

**Nothing in it changes a note**, by the glossary. Its one way to change the library is Use This Run, which is a
switch of the showing run ("Switching runs").

### The text

The run's text as its generations wrote it: the parsed blocks kept in each generation (4.2, "The generation's
text"), in the order of the pages they read, never the notes' blocks.

`notebook_transcribing::run_text(generations, notes, pages)` is a pure function from what `ReadRunText` answers to
the **items** of the text, in order:

| Item | Where | Look |
|---|---|---|
| A named divider | Before the place a note of the run has its first generated text | A hairline across the text, 28 below what is above it and none above the first; 8 under it, on one line, the note preview at 13 on 18 / 15 on 20, weight 600, cut with an ellipsis at 6 tenths of the text's width, and 8 after it the note's written day in the secondary ink, as "Jun 17, 2024", with the year left out when it is this year's; 8 below |
| A plain divider | Before a parsed block that starts a note where no note of the run has its first text | The hairline alone, with 14 above and below |
| A caption | Before the first text of each page | "Page 12" at 11 on 14 in the secondary ink, 10 above and 4 below |
| A piece | Each parsed block, cut where a page starts inside it | The block as the notebook view draws one |

- **A named divider's note** is found by 4.2's page order: each note of the run is placed by the generation and
  the text offset of its first generated text, and the divider stands before that place.
  - A note that is in a notebook view **links to it**: the divider ends with a chevron, is described as
    `button "June 17th"` whose value is the day, takes the pointer's shape `hand`, and a press or Return on it
    asks `GoToNote`, which closes the viewer and goes to the note as the note list does.
  - A note in Recently Deleted reads "In Recently Deleted" in place of its day and links nowhere.
  - A hidden note, which every note of a previewed run is, shows its day and links nowhere.
- **Why two kinds of divider.** The generations' own entries and the library's notes agree until a person splits,
  merges or deletes for good. A line where the model began an entry shows the text as the generations wrote it; a
  name where a note begins shows where that text lives now. A note that takes text from two runs after a merge is
  named only in the run it belongs to (4.2); in the other run its text stands under a plain divider.
- **A piece.** A page start that falls inside a parsed block cuts it there, moved to the end of an annotation it
  would fall inside. The second piece, and block 0 of a generation whose flag 4 says it joins the text before it,
  is drawn with no paragraph spacing above it and no first line indent, so the paragraph reads on.
- **Numbered items** are numbered over the whole run's pieces by `notebook-model`'s list numbering, so a list that
  runs across two generations counts on.

**Laying it out.** A piece is laid out and drawn by `notebook-drawing`, exactly as a block of a note is: the same
kinds, list markers, formats and section breaks, in the text layout environment of the notebook view but for the
width, which is the text side's less 24 on each side, at most 640, centred in the side. It draws no caret and no
selection, and takes no text input.

- **The column's places are the viewer's own**: a pure module that holds each item's height, laid out or
  estimated by `notebook-drawing`'s estimate from the piece's bytes, and gives tops, the items in view and an
  anchor. It is the arithmetic `notebook-view` does for a notebook, and not that crate, which is keyed by notes
  and blocks with ids, margins and separators a run's text has none of.
- **A piece is laid out before it can be seen**: those within one viewport's height of the viewport, nearest
  first, at most 16 in a frame, as the notebook view does (`docs/design/storage.md`, "Reading ahead of a scroll").
  When heights above the viewport change, the item at the top keeps its place.
- **It scrolls** in a kit scroll view named `viewer text`, with the platform's bar.
- **The text cannot be selected** in 4.6: a row in `docs/not-yet.md`. A selection would need the gestures of
  `notebook-editor` over a second document.

### Annotations in the text

Each piece's annotations are drawn by `notebook-drawing`'s underlines (4.5, "How annotations are drawn"), always,
whatever alts mode is: in a generation every alt is unresolved and every date part shown or guessed, so every
underline has the unresolved look or the date's.

- **A press or a tap** inside an annotation's rectangle, which are 4.5's "the rectangles a press finds", makes it
  the pressed annotation. `notebook-app` then shows 4.5's `AltPopover` or `DatePopover` with
  `PopoverUse::ReadOnly`: the readings, most confident first, or the three parts, and no control that changes
  anything.
- **Where it sits.** By 4.5's "Where it lies": above the stretch's first line, else below its last, with the room
  being the text side's rectangle less 12 / 16 on each side. It is drawn after the panel, and follows its stretch
  as the text scrolls.
- **It closes** on a press anywhere outside it, which is then the press it would have been; on Escape; when no
  part of its stretch is in the text's viewport; when the viewed run changes; and when the viewer closes. It takes
  no other key.
- **It is the viewer's own**, in none of the interface model's fields: 4.5's open popover is the notebook view's,
  with rules about the selection that the viewer has none of.
- Each annotation in view is described as a `Button` inside `text area "Transcription Text"`, as 4.5 describes one
  in the notebook view, with the value `unresolved` or `guessed`.

### The replies

One section for each generation of the viewed run, in the order of their pages, in a kit scroll view named
`viewer replies`:

| Part | What |
|---|---|
| The heading | "Page 4", "Pages 1–3", or "Pages 1–3, 7" for pages not in a row: the places of the generation's pages. At the menu's label type, weight 600, 20 above and 4 below |
| The usage line | `notebook_transcribing::usage_line`: "12.4 s · 4,210 in · 1,830 out · 950 thinking · $0.21", each part only when the generation holds its number; the seconds to one decimal, the counts with thousands separated by commas. In the secondary ink, 6 below. With no number at all the line is left out |
| A Copy button | A `HeaderButton` labelled "Copy Reply" at the heading's trailing end, which writes the raw reply to the clipboard as plain text |
| The reply | `raw_text`, unchanged, in the kit's monospaced type, in a text field of many lines (4.3's prompt editor's) that is read only |

- **A read only field** is the kit's `TextField` with a new state, `ReadOnly`: its text can be selected and
  copied, by the pointer and by the keys, it draws no caret and takes no typed text, and it is as tall as its
  text, with no scroll view of its own. On a host that handles the selection's gestures it is a text input
  document the platform may select in and not type into: `TextInputRequest`'s field gains `read_only: bool`, as
  4.3 gave it `concealed`.
- **Replies are read as they are needed.** The outline gives each section's bytes and lines, which give its
  height before it is read. `ReadGenerationReplies` is sent for the sections within one viewport of the viewport
  that are not held, and a section's field is laid out when its reply arrives. The viewer holds at most 24
  replies, letting go of the one furthest from the viewport.
- A selection lives in one section's field and does not cross into the next.

### The photos

A list of the viewed run's pages, the pages its generations name, in their order, in a kit scroll view named
`viewer photos`:

- **A page** is a caption, "Page 12" as in the text, 12 above and 4 below it, and under it the page photo, as wide
  as the side less 16 on each side, as tall as the page's stored size gives (4.3's `photo_width` and
  `photo_height`), with corners of radius 4. So the list is laid out before any photo is decoded.
- **It is always the page photo**, never the cropped photo (#193: "the prepared page each time").
- **What a page shows** follows `PagePhotos` (4.4) and `DecodedPhotos`:

| The page's photo | Drawn |
|---|---|
| Here, and decoded | The bitmap |
| Here, being decoded | A larger or smaller bitmap already held, else `secondary_fill` |
| Being fetched | `secondary_fill`, with a spinner and "Downloading…" centred |
| `Unavailable` | "Photo unavailable" and under it a worded button "Try Again", which asks `PagePhotos` again |
| `NotHere`, or the page's record not here | "Not on this device yet" |

- **A photo is asked for when its page comes within one viewport of the photos' viewport**: fetched when it is not
  here (4.4, "Fetching"), then decoded at the size it is drawn. One that leaves that band before its fetch began
  is not fetched.
- **The crop outline.** On a page of which this device holds the original, when the viewed run crops pages and
  the page has corners in `page_crops` (4.3), the four corners are drawn over the photo as a closed outline. Each
  corner is its two fractions times the photo's drawn width and height, which holds because the page photo is the
  upright original scaled. The outline is dashes 6 long and 4 apart, 1.5 wide, in white, over the same dashes 3
  wide in black at 35 in 100, so it reads on a light page and a dark table. The dashes are short strokes of one
  path, made by a function of the kit's, since the display list has no dashed line (`docs/not-yet.md`).
- **It follows the text.** The page at the reading line is the page of the last caption at or above the line 96
  below the top of the text. When that page changes, the photos scroll so that its caption is at their top, over
  180 ms. Nothing else moves the photos but the person, so a person who scrolls them to compare two pages keeps
  their place until the text reaches another page. Under tabs, choosing Photos opens them at the page at the
  text's reading line, at once.
- **A press on a caption in the text** scrolls the photos to that page the same way, and under tabs chooses
  Photos first. A caption is described as `button "Page 12"`.
- **A double click or a double tap on a photo** opens the gallery at that page. So does a pinch that starts on a
  photo, which then goes on as the gallery's zoom about the fingers: the list holds no zoom of its own. A photo
  answers `HitKind::Zoomable` for that ("What the host contract gains").

### The gallery

A surface over the whole of the viewer's panel, filled with black at 90 in 100 in both appearance modes, which
shows one page of the viewed run at a time. It fades in and out over 150 ms.

| Part | Where | What |
|---|---|---|
| The page | The gallery's room: its rectangle less 16 on each side and 48 at its top | The page photo, at the fit until zoomed, with its crop outline when it has one, and the states of the list's table |
| The counter | Centred in the top 48 | "3 / 12", white, at the menu's label type; `text "Page"` whose value is "3 / 12" |
| Close | 28 by 26 / 44 by 44, 12 from the top trailing corner | `button "Close"` |
| Previous, Next | 36 / 44 across, round, with the toolbar's glass, centred on the leading and trailing edges, 12 in | `button "Previous Page"`, `button "Next Page"`, each disabled at its end |

**The zoom is the kit's `ZoomView`**: a scale and an offset of a content rectangle in a room.

```rust
impl ZoomView {
    pub fn new(limits: ZoomLimits) -> Self;
    /// The room and the content's size at the fit. A change of either goes back to the fit.
    pub fn lay_out(&mut self, room: Rect, content: Size);
    pub fn handle_event(&mut self, event: &HostEvent, keys: KeyConventions) -> ZoomResponse;   // taken, redraw
    /// Where the content is drawn now.
    pub fn content_rect(&self) -> Rect;
    pub fn scale(&self) -> f32;                       // 1 at the fit
    pub fn fit(&mut self);
}
```

- **Limits.** The scale runs from 1, the fit, to the larger of 4 and `3 × photo pixels ÷ (fit pixels × the
  screen's scale)` along the longer edge: three device pixels for each pixel of the page photo. A pinch does not
  go under 1.
- **Where the page may lie.** Along an axis on which it is larger than the room, neither of its edges comes
  inside the room's; along one on which it is smaller, it is centred.

| Input | What it does |
|---|---|
| A pinch (`Magnify`) | Multiplies the scale by the event's change, about its point; the point's own move pans |
| Cmd and scroll, Ctrl on Linux | Multiplies the scale by `2^(−y ÷ 240)` for pixels, by 1.1 for each line, about the pointer |
| A scroll with no modifier, a drag with the primary button, a finger's drag | Pans, while zoomed |
| A double click or a double tap | At the fit, zooms to 2.5 about the point; zoomed, goes back to the fit |
| Cmd+= and Cmd+−, Ctrl on Linux | Multiplies and divides the scale by 1.25, about the room's middle |
| Cmd+0, Ctrl+0 | The fit |
| Left, Right, Up, Down | Zoomed: pans by 80. At the fit: Left and Right are the previous and the next page |
| Page Up, Page Down | The previous and the next page, always |
| A finger's sideways drag at the fit | Past 60, or let go faster than 250 a second: the previous or the next page |
| Escape, Close | Closes the gallery |

- **A page that comes** starts at the fit. The gallery asks for its photo as the list does, at the size the fit
  draws, and for 2,576 once the scale passes what that bitmap holds.
- **It has no scroll view.** Pan and zoom are one transform, and two platform scrollers could not make it. So the
  gallery answers `HitKind::Zoomable` over itself: no scroller under it takes a pan that starts there, and the
  fingers reach the app as `PointerEvent`s and `Magnify`. A pan has no momentum after the finger lifts
  (`docs/not-yet.md`).
- **Its state is the viewer's own**: the page, the scale and the offset are in no model and saved nowhere.

## Switching runs

A switch is 4.2's: the edit of "Switching which run shows", one undo step, refused while the transcription has an
active run. `ShowRun { transcription, run }` plans it, from two places: an item of the row's Runs submenu, and Use
This Run.

**Previewing.** The run menu in the viewer's header lists the runs as the Runs submenu does, the viewed one
checked. Choosing one applies `PreviewRun(run)`, which changes the viewed run and nothing else: the viewer reads
that run's text and shows it from its start, or from the divider or the page it was opened at when the run has
it. No note changes.

**The strip** shows while the viewed run is not the showing run: a band under the header, across the panel, 40
tall, or as tall as its words wrapped where they do not fit, filled with `secondary_fill`:

- "Previewing Claude Opus 5.5. Your notes still use Claude Sonnet 5.5.", and for a run that has not read every
  page, "120 of 180 pages transcribed." after it. When the two runs' models have one name, each is followed by
  its day: "Previewing Claude Sonnet 5.5 of Nov 2. Your notes still use Claude Sonnet 5.5 of Oct 15."
- A worded button **Use This Run** at its trailing end, disabled while a run of the transcription is active. It
  applies `ShowRun` for the viewed run. The viewer stays open, the strip goes, and the dividers' links come.

### Following a switch

When a switch hides the note a person is in, the app goes to the note of the run now showing that holds the same
place (#193). One rule, in the shell, for every way a switch arrives: `ShowRun`, its Undo and Redo, a rerun that
finishes (4.3) and a switch from another device (4.4).

1. The open library reports the notes that became hidden with what hid them, as 4.2's save, 4.3's commit and
   4.4's remote change answer them.
2. When the note holding the caret is among them, or, with the caret elsewhere, the note being read (the note of
   the viewport anchor's block), `notebook-app` asks **`ReadFollowNote { hidden_note, run }`** for the run now
   showing, and waits.
3. Storage answers **the last note of that run, in page order, whose first generated text is on the hidden note's
   first page or an earlier one**; when there is none, the run's first note; when the run has no note, none.
   - Each run's notes follow one another through the pages, so the last note that starts at or before a page is
     the note that covers it. That is the spec's "the shown note covering the same first page, else the shown
     note with the latest page before it" as one comparison.
   - **Why it is fast.** The notes come from `notes_of_run` and are ordered by 4.2's one query of a run's notes in
     page order, which `ReadRunDates` shares. The cost is that run's notes, a few hundred at most, however long
     the library.
4. `notebook-app` applies `FollowHiddenNote { to, caret }`: with `caret`, a caret at the start of the note's first
   block, as `GoToNote` places one, and the note's top where `GoToNote` puts it; without, only the viewport goes
   there. It is not an undo step. With no note answered, the caret goes where it goes when its note is deleted.

- **Undo of a switch** puts the showing run back and restores the selection from before the step, as every undo
  does, so the person is back in the note they left with no follow needed. The step reads its notes first
  (`ReadFirst::UndoStep`).
- **A switch that arrives by itself** is no undo step (4.3, 4.4), and following it is none either. A person typing
  in a note when a rerun finishes has their edit saved first, by the commit's own rule, and finds the caret at the
  start of the new run's note for the same page.

## Rerun and Add Pages

The operations are 4.3's, opened by its actions `RerunOf` and `AddPagesTo`. 4.6 gives them their menu items and
the dialog's subtitle, a line at the top of the dialog's first part in the secondary ink:

| Opened by | Subtitle, from `notebook-transcribing` |
|---|---|
| Rerun… | "Makes a new run of this transcription's 180 pages. Your notes stay as they are until it finishes." |
| Add Pages… | "New pages continue “June 17th”, the last note of this transcription, with Claude Sonnet 5.5.": the note preview of the showing run's last note, cut at 40 characters with an ellipsis, and the name of the model of the run's options as they stand |

- A rerun's notes are hidden while it runs and it shows itself when it finishes (4.3); the follow rule above then
  applies. The strip's "Rerun finished · now showing" is 4.3's.
- After Add Pages the other runs' items read "180/200 pages", by `run_details`, and each can be continued once it
  shows: its Continue item appears, since a run stored as finished with unread pages reads as paused (4.3).
- Reordering or removing a page after Start stays a row in `docs/not-yet.md`, which 4.3 adds.

## Split Note Here

For every note. The edit `SplitNote { at: TextPosition }`, new in `notebook-editing`, one `Alone` edit and one
undo step.

- **Where.** `at` is the caret, or the selection's start. Inside a block's text the block is split there by the
  plan that splits a block, with 4.2's "Split" for its sources and annotations, and the second half begins the
  lower note. At a block's start that block begins the lower note whole; at a block's end the next block does. No
  empty block is made.
- **The lower note** is a new note in the same notebook: created one millisecond after the upper note, with the
  upper note's written day when one was set by hand, and modified at the edit's time, as the upper note is. The
  blocks that move keep their ids and their order keys, and are put with the new note.
- **The lower note's first block** takes indent 0 when it is a list item, by the glossary's rule for a note's
  first block; no other block's indent changes.
- **It needs the whole note.** `apply` asks `ReadFirst::WholeNote(note)` when the note's blocks are not all
  loaded, as copying a note reads them.
- **The selection afterwards** is a caret at the start of the lower note's first block.
- **It cannot be chosen** at a note's very start or very end, where one half would be empty, nor while `at` lies
  inside an alt's stretch or a written date annotation's, both ends not counted.
- **By 4.2** each half keeps the sources and annotations that lie in it, and each note belongs to the run of its
  own first generated text: the store works that out as it puts the blocks. A second written date annotation
  cannot arise, since a note holds one.

**Where it is asked for.**

| Place | How |
|---|---|
| The named action `SplitNote`, "split note here", with no key | Scripts, and the two places below |
| The toolbar's more bar | A worded control "Split Note Here" beside the platform's edit menu item. The more control therefore shows on every host, where until now it showed only on a host with an edit menu (`docs/design/toolbar.md`, "What it holds") |
| The text's right click menu | New: a secondary press on a block's text opens the kit's menu at the point, labelled "Text Actions", with Cut, Copy, Paste, a section line and Split Note Here. Cut and Copy are disabled with no selection |

- **A secondary press** that lands outside the selection first places the caret there, as a primary press does,
  so Split Note Here splits where the person pointed. One that lands inside a selection leaves it.
- **With a finger** there is no right click: the more bar is the way, and the platform's own menus stay as they
  are.

## Merge with Previous Note

For every note but a notebook's first. The edit `MergeNotes { upper, lower }`, new in `notebook-editing` (in code
`note_merge`, apart from sync's merge), one `Alone` edit and one undo step.

- **What it does.** Every block of the lower note is put with the upper note, after its last block, each with a
  new order key in the order they had. No two blocks are joined: the lower note's first block stays a block. The
  lower note is removed outright, never through Recently Deleted. The upper note keeps its created time and its
  written day, and is modified at the edit's time.
- **A second written date annotation** is dropped with its text kept, by 4.2's rule for a block moved into a note
  that holds one. So the merged note's written day is the upper note's on every path.
- **It needs both notes whole**: `ReadFirst::WholeNote` for each that is not.
- **The selection** stays where it was; its blocks keep their ids.
- **By 4.2** the merged note belongs to the run of its first generated text. Text of the lower note from another
  run stays in view when that run hides, and the note gains a second row.

**Where it is asked for.** The gap between two note views: from the upper note's last block's bottom to the lower
note's first block's top, across the text column.

- With a mouse, a secondary press in the gap opens the kit's menu at the point, labelled "Note Actions", with the
  one item Merge with Previous Note.
- With a finger, a touch that stays within 10 of where it went down for 400 ms opens the same menu, with the
  haptic a list item's lift plays. `hit_kind` answers `Background` there, so no gesture of the platform's begins.

**It asks first**, in the app's one dialog, titled "Merge Notes?", with Cancel and Merge and the focus on Merge.
A and B are the upper and the lower note's previews, each cut at 40 characters with an ellipsis, and "New Note"
for a blank note. Its message is these sentences, in order:

| When | Sentence |
|---|---|
| Always | "“B” will be added to the end of “A” as one note. It keeps “A”'s created date." |
| Either note holds generated text: its summary names a run, or a loaded block of it holds a source or an annotation | "Each part keeps its link to its photos." |
| Both summaries name a run, and not the same one | "It will show with “A”'s run." |

Notes in different notebooks are never side by side in a notebook view, so no rule is needed for them. A hidden
note is never the previous note: the previous note is the one shown above.

## Actions

The interface model gains one field, the transcription viewer: closed, or open on a transcription with its viewed
run. It is never saved. The tab chosen, the three scrolled places, the pressed annotation, the gallery and its
zoom are the viewer's own, as no rule outside it reads them.

One named action joins the table in `notebook-editor`:

| Action | Name | Keys | What applying it does |
|---|---|---|---|
| `SplitNote` | "split note here" | none | "Split Note Here", at the selection's start. Not taken where it cannot be chosen |

Actions without a name:

| Action | Sent by | What applying it does |
|---|---|---|
| `OpenTranscriptionViewer { transcription, at }` | The row's picture, View Transcription | Opens the viewer on the showing run: ends an open composition and the open undo step, hides the toolbar, puts a dragged list item back. The keyboard's focus moves into the panel, so `FocusNotebookView(false)` closes an open popover (4.5) |
| `CloseTranscriptionViewer` | The panel answering `closed` | Closes it; the focus goes back where it was |
| `PreviewRun(run)` | The viewer's run menu | Sets the viewed run |
| `ShowRun { transcription, run }` | A Runs item, Use This Run | 4.2's switch as one `Alone` edit. Not taken while a run of the transcription is active, or for the run that shows |
| `GoToNoteFromViewer(note)` | A named divider | Closes the viewer, then `GoToNote` |
| `ShowTranscriptionText { note, transcription }` | A row's label | Reads around the block first; asks for that block's top at the reading line |
| `FollowHiddenNote { to, caret }` | The shell, after `ReadFollowNote` | "Following a switch" |
| `MergeNotes { upper, lower }` | The dialog's Merge | "Merge with Previous Note" |

`ShowAltsIn`, `PreselectObviousAlts` (4.5), `AddPagesTo`, `ContinueRun` and `RerunOf` (4.3) are named by the
menu's items as those notes built them. 4.2's script step `show generation run <n>` stays, and now names what a
Runs item sends.

**The order of Escape** (`docs/design/sidebars.md`) is unchanged: the viewer is a panel, which takes Escape before
it is an action, in step 1.

## What is kept where

| What | Where | Why |
|---|---|---|
| Sources, annotations, generations, runs, pages, which run shows | Storage, as 4.2, 4.3 and 4.4 keep them | Content |
| A row's label, its pages and its picture's page | `RowAnswers` in `notebook-app`, read again when a note or a transcription is written | Worked out from blocks and generations; a table of them would be one more value to keep in step for a label |
| Whether the viewer is open, and its viewed run | The interface model, never saved | A rule reads them: what an action may do under an open panel |
| The viewer's items, heights, scrolled places, tab, pressed annotation, replies held, gallery and zoom | The viewer | Private to a control |
| Decoded photos | `DecodedPhotos` in `notebook-app`, at most 64 MB | A cache of files |
| Page photos fetched | Files, by 4.4 | |

Nothing of 4.6 is stored: no table, no column, no saved choice, no record. The viewer opens each time on the
showing run, on Text, at the note or the page it was asked for.

## Storage's reads

All in `notebook-store`, on the storage thread. None writes.

| Request | Answer |
|---|---|
| `ReadNoteTranscriptions(note)` | For each transcription the note's blocks point into: its id, the places of the pages the note's sources and alts cover, the pages in all, the id of the first of those pages and whether its page photo's file is here, and the first and the last block that hold a source naming it, each with its order key, or none. And whether any block names a generation that is not here |
| `ReadTranscription(transcription)` | Its pages that do not wait; the showing run; the showing run's last note with its note preview; and each run: id, created, state as every read of a run gives it (4.3, 4.4), provider, model, thinking, whether it crops and splits, pages read, notes not deleted, generations, and the sum of their costs or none when any has none |
| `ReadRunText(run)` | The run's generations in the order of their first pages: id, the places of its pages, `parsed`, and for the replies' outline the bytes and the lines of `raw_text` and the five numbers of 4.2. The run's notes in page order, each with its id, note preview, written day, whether it is deleted or hidden, and the generation and text offset of its first generated text. The run's pages in order: id, place, size, and corners or none |
| `ReadGenerationReplies(generations)` | Each generation's `raw_text` |
| `ReadFollowNote { hidden_note, run }` | "Following a switch" |

- **The pages a note covers.** For each block of the note that `block_generations` names, its sources and its
  alts' own sources give stretches of generations; a generation's page starts, at the end of its `parsed`, turn a
  stretch into pages (4.2: "a stretch's pages are those whose text it meets"); `generation_pages` gives their ids
  and the pages' order their places. The function from stretches and page starts to places is
  `notebook-transcribing`'s; the store reads and calls it.
- **Why a read and not a table.** A table of each block's pages would be kept by every put of a block and by
  every generation that arrives after its blocks (4.4), for a value two controls show. The read touches one
  note's blocks that hold generated text and the generations they name. If its budget does not hold on a long
  note, the fallback is that table, rebuildable, kept where `block_generations` is.
- **`ReadRunText` answers a whole run.** A run of 180 pages holds about 600 KB of `parsed`; one of 3,000 pages
  about 10 MB, held while the viewer is open. Raw replies, as large again, are read by section.
- A generation whose `parsed` this app cannot read (4.2) is answered with its pages and no blocks, and the viewer
  shows "This part was written by a newer version of Notebook." under its captions.

## What the host contract gains

| Added | What it is | Each host |
|---|---|---|
| `ServiceRequest::DecodePhoto`, reply `PhotoDecoded` | "Drawing a photo" | Above |
| `HostEventKind::Magnify { phase, change, position }` | A pinch: `phase` is `Start`, `Change`, `End` or `Cancel`; `change` multiplies the size since the event before; `position` is the point between the fingers, which moves as they do | macOS: `magnifyWithEvent:`. iOS: a pinch recogniser of the host's, which begins only where `hit_kind` answers `Zoomable`. Linux: winit's pinch gesture on Wayland; none on X11, where Ctrl and scroll zooms. The test host: a script's `pinch` |
| `HitKind::Zoomable` | Over a photo in the viewer's list and over the gallery: a pinch may begin here. For every other gesture it is `Toolbar`: no text gesture of the platform's begins, and no scroller under it takes a pan that starts there, but for the list's own scroller over a photo in the list | Hosts that run no gestures of their own never ask |
| `TextInputRequest`'s field gains `read_only: bool` | The platform may select in the field and not type into it, and raises no keyboard | iOS: a `UITextInteraction` for a text that cannot be edited. Elsewhere the kit selects by itself |

- **Why `Magnify` is an event and not a scroll with a modifier.** A trackpad's pinch and two fingers on glass are
  the same gesture to a person, and Cmd and scroll is a third way to the same zoom. The kit's `ZoomView` takes all
  three, so no host turns one into another.
- **Why a kind of place and not a region.** The host already asks what lies under a point before a gesture of its
  own begins. A region would be a second way to say where things are, sent every frame as the list scrolls.
- **Scrolling input no scroller takes reaches the app** (`docs/design/sidebars.md`), which is how a wheel and a
  trackpad pan and zoom the gallery on a host with its own scrollers. `Sidebars` is offered nothing while a panel
  shows.
- A bitmap crosses the contract inside the frame's display list, shared by its `Arc`: megabytes are not copied
  for a frame.

## What the interface kit gains

Each is built once in the kit, shaped as `docs/design/controls.md`, "How a control is shaped", with scripts on
`ControlsApp`.

| Added | What it is |
|---|---|
| `ZoomView` | "The gallery". Not described: its user describes what it shows |
| `place_bitmap(bitmap, rect, BitmapPlacing::Fit \| Cover)` | The display items that draw a bitmap inside a rectangle whole, or covering it about its middle inside a clip, with rounded corners |
| `dashed(path, on, off)` | A path of straight lines cut into dashes, as one path of short strokes |
| A read only `TextField` | "The replies"; the state `ReadOnly`, word `read only` |
| A page in outline | The `Picture` a row draws for a photo that is not here |

What the viewer needs of 4.1's `Panel` beyond that note's words, each of which 4.3's transcription dialog and
prompt editor need first: a size its user gives; an item at the header's leading end; and a body its user lays
out, in place of the panel's one scroll view. "What the other notes change" names it.

`ControlsApp` gains the pages `bitmap`, a literal photo drawn to fit, to cover and with a dashed outline, and
`zoom`, a `ZoomView` over a rectangle of a fixed size.

## Speed and memory

The budgets of `docs/architecture.md` hold with rows in the info sidebar and with the viewer open, and a closed
info sidebar costs nothing: no row is read, placed or drawn, and no photo decoded. Nothing of 4.6 is read at
launch, so the cold open is as it was.

| What | Budget | Why it should hold |
|---|---|---|
| Scrolling fast with the info sidebar open through the generated transcription | The budgets there are: at most 12 frames in 100 over 16.7 ms, 24 ms for the app's part, no drift | A row is placed by four comparisons from tops the frame already has; its reads and its picture are not waited for |
| `ReadNoteTranscriptions` for a note of 180 pages in 23 generations | Provisional: 95 in 100 within 4 ms on the storage thread, the budget of a read of one screen | The note's blocks with generated text, and 23 values of `parsed` walked to their page starts |
| `ReadTranscription` on 3,000 pages, 400 generations and 4 runs | Provisional: within 4 ms | Counts and sums over two indexes; no large value is read |
| Opening the viewer on a run of 180 pages: from the action to the frame that shows its text, the app's part on the test host, with `ReadRunText` | Provisional: 95 in 100 within 50 ms, the budget of switching notebooks | One read of about 600 KB, the items built in one pass, one screen of pieces laid out |
| The same on 3,000 pages | None: measured and written down, with the bytes held | Opened rarely; the layout is still one screen |
| Scrolling the viewer's text through 180 pages | No frame's app part over 16.7 ms on the test host | At most 16 pieces laid out in a frame |
| A switch with its follow, on a run of 200 notes | Provisional: 95 in 100 within 50 ms | 4.2 measures the switch and the walk of a run's notes; this adds one read |
| Decoding a page photo of 2,576 by 1,932 on the Linux machine, at 128, at 1,024 and whole | Provisional: within 25, 60 and 150 ms, on the host's thread | Measured by ticket 1 and written here |
| A pinch's change to the end of the app's part of its frame | Within 2 ms | One transform; nothing is decoded or laid out |
| Decoded pixels held | At most 64 MB, and one bitmap of 2,576 | `DecodedPhotos`' rule, asserted by a test that scrolls 180 pages |
| Split Note Here and Merge with Previous Note with 100 blocks moved | Provisional: within 12 ms from the action to the end of the app's part | A plan over loaded blocks and one patch |

A provisional budget is set from its first measurement, leaving room above the slowest run, as the others were.
`livetree task large-library` gains photos for the generated transcription 4.2 and 4.5 measure with, one literal
photo for every page, and `livetree task speed` a measurement for each row but the Mac's.

## Scripts

`docs/design/scripts.md` gains these with the tickets that need them. Most of 4.6 is reached by the steps there
are: every control of the row, the menu and the viewer has a role and a label, given in the sections above, so a
script presses `menu button "Transcription Actions"`, chooses `menu item "Rerun…"` and expects
`button "Pages 12–19 of 180" in group "Transcription"`.

**Scene lines**, beside 4.2's and 4.3's:

| Line | Meaning |
|---|---|
| `generation run cropped`, `generation run one note`, after `generation run` and before `paused` | The run crops pages, or does not split into notes |
| `generation pages <a> to <b> ... by "<provider>" "<model>" thinking <level>` | The generation's provider, model and thinking, which its run takes when it is the newest |
| `... took <ms> ms tokens <in> <out> <thinking> cost <microdollars>` | The generation's five numbers; each may be `none` |
| `... reply "<file>"` | Its `raw_text`, from `notebook-test-support/provider-replies/`; without it the raw text is the parsed blocks' texts |
| `page <n> has its original`, `page <n> crop <eight numbers>` | The original's file is in the transcription's folder, and `page_crops` holds those corners |

**Steps and expectations:**

| Step or expectation | Meaning |
|---|---|
| `photos are decoded` | Answers every open `DecodePhoto` by decoding with `host-shared`'s code. Only the test host takes it |
| `pinch at <x> <y> by <factor>`, `pinch at <x> <y> by <factor> moving <dx> <dy>` | A `Magnify` from `Start` to `End` at that point |
| `scroll at <x> <y> by <n> with command`, `with control` | A scroll with that modifier |
| `expect transcription row <n> of note <m> at <y>` | The top of the note's `n`th row in the app area; `expect transcription row <n> of note <m> clipped at <y>` where it is cut |
| `expect viewer text <item>, ...` | The items of the viewer's text in its viewport, in order: `divider "<note preview>" "<day>"`, `divider "<note preview>" in recently deleted`, `divider plain`, `page <n>`, and a piece as a block line is written, with its annotations |
| `expect viewer photos page <n> <state>, ...` | The pages in the photos' viewport, each `shown`, `downloading`, `unavailable` or `not here` |
| `expect crop outline on page <n> <eight numbers>`, `expect no crop outline on page <n>` | The outline's corners in the app area |
| `expect gallery page <n> of <m> scale <s> at <x> <y>, <w> by <h>`, `expect no gallery` | The gallery's page, its scale to two decimals and where the page is drawn |
| `expect bitmap drawn page <n> at <x> <y>, <w> by <h>` | The last frame drew that page's bitmap there, wherever it is: a row, the list or the gallery |
| `expect decoded pixels at most <n> MB` | What `DecodedPhotos` holds |
| `expect viewer popover reads "<reading>" <confidence>, ...` | The read only alt popover's readings, in order; `expect no viewer popover` |

- The viewer's own controls need no step of their own: `expect menu button "Generation Run" reads "Claude Opus
  5.5"`, `click button "Use This Run"`, `expect text "Page" reads "3 / 12"`, `click button "June 17th" in text
  area "Transcription Text"`.
- Split and merge are asserted by `expect note <n> blocks`, by the notes' created times and written days through
  the info sidebar's described dates, and by 4.2's `expect note <n> blocks` words for sources and annotations.
- Fetching is 4.4's steps, with the viewer as what asks: `on B: click button "View Page 1"`, `sync B`,
  `expect viewer photos page 1 shown`.
- Stored images: the row with each badge, the menu with its Runs submenu open, the viewer side by side and under
  tabs with a preview's strip, and the gallery zoomed, each in light and in dark, and `livetree task screenshot`
  gains those frames.
- On the script driver the steps mean what they mean on the test host. `photos are decoded` and `pinch` fail
  there, as the finger steps do.

## Testing

By #193's testing decisions, through the highest seam that shows each, with a fixed clock and seeded ids, over
literal libraries written with 4.2's and 4.3's scene lines and 4.3's recorded provider.

- **`notebook-transcribing`'s test program**: `pages_label` for each row of its table; `run_title` and
  `run_details` with every part present and absent, a run this year and last, an active run; `usage_line` with
  each number missing; the subtitles; the pages a set of stretches covers, a stretch across a page start
  included; `run_text` for a named divider of a live, a deleted and a hidden note, a plain divider, a block cut
  by a page start, a cut moved past an annotation, flag 4, and a numbered list across two generations.
- **`notebook-editing`'s test program**: `SplitNote` and `MergeNotes` over literal notes, typed and transcribed:
  the notes and blocks afterwards, created times and written days, sources and annotations in each half, a second
  written date annotation dropped, and each inverse restoring the notes exactly.
- **`notebook-editor`'s test program**: each action with the model and the asks as literals: `ShowRun` refused
  while a run is active; `SplitNote` not taken at a note's start, its end and inside each annotation; the viewer's
  field through open, preview and close.
- **Storage tests**: each read of "Storage's reads" on a real file, with a note that covers one page, pages in a
  row and scattered pages, a note with only alts left, a generation that is not here, runs in each state, and
  `ReadFollowNote` for a covering note, a note before the page, and a run with no note.
- **`interface-kit`'s test program and the pages `bitmap` and `zoom`**: the limits, the page kept inside the room,
  each row of the gallery's table of input as literal rectangles, the dashes of an outline as literal strokes.
- **`drawing-vello`**: a bitmap drawn on the processor target equals a stored image; the graphics card target is
  `graphics-card-pixels`'.
- **`host-shared`**: decoding the literal photos at each size: the sizes out, upright for each Exif orientation,
  and a refusal for a file that is no photo.
- **Scripts on the test host**, under `linux desktop`, `macos desktop` and `ios`:
  - rows: each label; two transcriptions in one note, stacked and each leaving with its text; the badge on the
    last note only, active and paused; a row with no text left; a row whose generations are not here; the picture
    with and without its file; the label's press;
  - the menu: each item's presence and state in each state of the run, and that each starts its operation, with
    the dialog's subtitles;
  - the viewer: the text as the generations wrote it after the notes were edited, split, merged and deleted; a
    link followed; the read only popovers; the Reply sections, their usage lines and Copy; a photo decoded,
    downloading, failing and tried again; the photo side following the text and a caption's press; the crop
    outline with and without the original; both arrangements;
  - the gallery: opening by a double click and by a pinch, each key, the limits, the pages' ends;
  - switching: a preview that changes no note; Use This Run and a Runs item as one undo step; both refused while
    active; the follow rule from the caret's note and from the note being read, to a covering note and to an
    earlier one; Undo back into the note left;
  - rerun: hidden notes while it runs, the switch and the follow when it finishes, none when it is paused;
  - Add Pages: the run going on, and another run reading "180/200 pages" with Continue once shown;
  - split and merge: an ordinary note and a transcribed one, each place they are asked for, the disabled cases,
    the three sentences, Undo.
- **The multi-device harness**: a row on B before its generations arrive and after; the viewer on B fetching each
  photo it shows and none it does not; a switch on A followed on B; a merge on A and an edit of the lower note
  on B.
- **`livetree task end-to-end`** gains opening the viewer from a row, previewing a run, using it, and splitting
  and merging a note, with the library's rows afterwards.

## Options weighed

- **The viewer's text as a notebook view over a notebook made of the generations.** It would reuse selection,
  search and every gesture. But a notebook view is the open library's: its blocks have ids, are saved, undone and
  synced, and a second one that must refuse all of that is a mode in every one of those paths.
- **The viewer's text as one text view of the kit's.** The kit knows no kind, list marker or annotation, and the
  text would look unlike the notes it is compared with.
- **A table of each note's pages, kept by the store.** "Storage's reads".
- **A photo decoded in shared code**, by the `image` library everywhere. One decoder, and megabytes of it in the
  iPhone app beside ImageIO, which decodes at a reduced size without the whole photo in memory.
- **A photo as a view of the platform's laid over the frame**, as the paste control is. No decode in the app, and
  then nothing of ours could be drawn over it, the test host could not show it, and Linux has no such view.
- **A photo named in the display list by its file**, decoded by the renderer. The renderer would read files and
  hold a cache with rules, and a frame would wait for a decode or draw without saying what it left out.
- **A zoom in the photos list itself.** Two zooms to keep in step, and a scroll view whose content changes size
  under a pinch on a host that owns its scrollers.
- **The gallery on a scroll view for each axis.** ADR 0015 would have it for a region that scrolls, but a pinch
  changes both extents and both offsets in one frame, which two platform scrollers apply in two.
- **A thumbnail synced in each page's record**, so a row's picture needs no fetch. Open question 0011.
- **Following by the pages each note covers**, worked out from every note's sources. Exact where two notes of a
  run share a page, at the cost of reading each note's blocks; the first pages give the same note but for that
  shared page.
- **The viewed run outside the model**, private to the viewer. Use This Run and the dividers' links would then be
  rules in a control about what an action may do.
- **Merging two notes by joining their boundary blocks.** The spec adds one note to the end of the other; a join
  would change a paragraph nobody pointed at.
- **Split Note Here in the info sidebar's Note Actions menu.** It needs a place in the text, which that menu does
  not have.

## What the other notes change

4.6 uses the five notes as written, with these additions. None changes a byte, a table or a rule of theirs.

| Note | What 4.6 needs | Why |
|---|---|---|
| 4.3 | **How a photo is drawn.** Its grid draws thumbnails "decoded off the interface thread" and names neither a display item nor a service. "Drawing a photo" here defines both, and 4.3's ticket for the dialog (#227) needs them before 4.6 exists. Either 4.3's note takes that section and its ticket 4 (#219) or 12 (#227) builds it, or ticket 1 below is built on 4.3's phase branch before #227 | Two ways of drawing a photo would otherwise be built |
| 4.3 | `model-providers` gains `model_name`: a name for a person beside each row of the compiled price table | The Runs items, the viewer's run menu, the strip and the subtitle name a model, on devices that never asked for a list of models |
| 4.3 | Its scene lines `generation run` and `generation pages` take the words of "Scripts" | A script must write a run that crops, a generation's numbers and its reply |
| 4.3 | The transcription dialog shows a subtitle at the top of its first part for Rerun and Add Pages | #193 words them; 4.3's "a line names the model" becomes this line |
| 4.2 | "The generation's text" says the viewer draws "starts a note" as its dividers. Here those are the plain dividers, and a named divider stands where a note begins | #193 has a divider name its note |
| 4.1 | `Panel` with a size its user gives, an item at the header's leading end and a body its user lays out | The viewer has two scroll views side by side; 4.3's dialog and prompt editor need the same first |
| 4.4 | Nothing. `PagePhotos` is asked by the viewer and asked again by Try Again; the row asks it only whether a file is here | |
| 4.5 | Nothing. Both popovers are used with `PopoverUse::ReadOnly`, the underlines over a laid out piece, and the Note Actions item stays | |

## What 4.6 builds from this

Each row is a ticket: a vertical slice, built test first, on Linux first, that leaves `livetree task verify`
passing. Every ticket also takes the blockers of its spec (#194): #188 and #191. A ticket of 4.4 is named by its
number in `docs/design/transcriptions-across-devices.md`, "What 4.4 builds from this", since it has no issue yet.

| Ticket | What it takes from this note | Blocked by | What it measures |
|---|---|---|---|
| 1. A photo in the display list | `Bitmap` and `DisplayItem::Bitmap` on both targets; `DecodePhoto` on Linux and the test host; `DecodedPhotos` with its sizes, its two decodes at once and its 64 MB; `place_bitmap`; the page `bitmap`; `photos are decoded`. To be built before #227 if 4.3 does not take it ("What the other notes change") | #218 | Decoding a page photo at 128, at 1,024 and whole; the pixels held after 180 pages |
| 2. The transcription row | "The transcription row" and "Where a row lies": `ReadNoteTranscriptions`, `ReadTranscription`, `RowAnswers`, `pages_label`, the picture, the badge, a row with no text left, a row whose records are not here, `ShowTranscriptionText` | 1; #207, #208, #226; 4.4's tickets 4 and 6 | Both reads; scrolling fast with the info sidebar open through the generated transcription |
| 3. The row's menu | "The menu": every item and its states; `model_name`, `run_title`, `run_details`; `ShowRun` from a Runs item as one undo step, refused while active; the subtitles of Rerun and Add Pages; the scene lines for a run's options and a generation's numbers | 2; #228, #235, #238; 4.4's ticket 8 | Opening the menu to its frame, within the budget of a key press to its frame |
| 4. Following a switch | "Following a switch": the hidden notes reported with what hid them, `ReadFollowNote`, `FollowHiddenNote`, after `ShowRun`, a finished rerun and a remote switch, and Undo | 3; 4.4's ticket 4 | A switch with its follow on a run of 200 notes |
| 5. The viewer and its text | The crate; the model's field and the actions; the panel in both arrangements; `ReadRunText`, `run_text`, the items and their places; links; the header; opening at a note and at a page; underlines and the read only popovers | 3; #197, #232, #239 | Opening the viewer on 180 pages and on 3,000; scrolling its text |
| 6. The viewer's photos | "The photos": the list, each state with 4.4's fetch and Try Again, following the reading line, a caption's press, the crop outline with `dashed` and the scene lines for an original and corners | 1, 5; #217; 4.4's ticket 6 | Scrolling 180 photos: no frame over 16.7 ms on the test host, and the pixels held |
| 7. The gallery | `ZoomView` and the page `zoom`; `Magnify` and `Zoomable` in the contract, the test host and the Linux host; the gallery's parts, input and limits; a pinch from the list | 6 | A pinch's change to its frame; one bitmap of 2,576 held |
| 8. The replies | "The replies": the sections, `usage_line`, `ReadGenerationReplies`, the read only field under a mouse, Copy | 5; #225 | Laying out a reply of 30 KB: its time, written down |
| 9. Previewing a run | The viewer's run menu, `PreviewRun`, the strip, Use This Run | 4, 5 | Nothing new |
| 10. Split Note Here | "Split Note Here": the edit, the action, the more bar's item on every host, the text's right click menu | #205, #208 | A split with 100 blocks moved |
| 11. Merge with Previous Note | "Merge with Previous Note": the edit, the gap's press and hold, its menu, the dialog's sentences | #205, #208 | A merge with 100 blocks moved |
| 12. The Mac and the iPhone (needs both) | `DecodePhoto` by ImageIO; `Magnify` on macOS; the pinch recogniser and `Zoomable` on iOS; the read only field as a text input document on iOS; the sheet and its tabs on a real phone | 7, 8; #229 | On the owner's iPhone: decoding a page photo at each size, and a pinch's frames |
| 13. Closing checks (needs the owner) | "Testing" in full, the stored images and `livetree task screenshot`, `end-to-end` and `speed` with their new steps and rows, each provisional budget set, the rows for `docs/not-yet.md`, the other notes brought in step | every other | Every row of "Speed and memory" |

Tickets 10 and 11 block nothing of the others and are built beside them from the start. Tickets 6, 8 and 9 are
built side by side once 5 has landed, and 4 beside 5.

**Rows this note adds to `docs/not-yet.md`**, each by the ticket that leaves the thing out:

| Row | Ticket |
|---|---|
| Deleting a transcription or a generation run by hand. The hidden notes of runs that are not showing keep a transcription from being deleted for good (4.4) | 3 |
| A transcription row's picture is a drawn page until the device holds its first page's photo; the row fetches none (open question 0011) | 2 |
| A model newer than the build is named by its provider's id in the Runs items and the viewer | 3 |
| Show Alts stands in both the Note Actions menu and the transcription row's menu (open question 0012) | 3 |
| The viewer's text cannot be selected or copied; the reply can | 5 |
| A note that holds text of two runs is named by a divider only in the run it belongs to | 5 |
| The follow rule compares first pages: where two notes of a run share a page it goes to the later one | 4 |
| A selection in the replies does not cross from one generation's reply into the next | 8 |
| A pan of a zoomed photo has no momentum after the finger lifts, and the page does not bounce at its edges | 7 |
| A pinch on Linux under X11; Ctrl and scroll zooms there | 7 |
| The viewer's place, its tab and the gallery's zoom are not kept when it closes | 5 |
| The side by side split of the viewer cannot be dragged | 6 |
| Comparing two runs side by side, retranscribing one page, and exporting or sharing a photo | 13 |
| Merge with Previous Note and Split Note Here have no key, and Merge has no way in by the keyboard alone | 11 |
| The text's right click menu holds Cut, Copy, Paste and Split Note Here alone; a finger has none | 10 |
| A decoded photo is not kept on disk: a row's picture is decoded again each time the app is opened | 1 |

The row on splitting a note from the toolbar (`docs/not-yet.md`, "Splitting a note and transcribing photos from
the toolbar") is removed by ticket 10, 4.3's row "Add Pages and Rerun have no menu item until 4.6" by ticket 3,
and the row on dashed lines in the display list gains "the kit cuts a path into dashes" with ticket 6.

**The other notes, brought in step by the ticket that changes what they describe**: `docs/architecture.md` gains
`notebook-transcription-viewer` in its table, its picture and `layers.toml` (5), the bitmap under `drawing` and
`drawing-vello` (1), and the rows of "Speed and memory" (13); `GLOSSARY.md`'s **Interface model** gains the
transcription viewer and its viewed run (5), and **Info sidebar** "and a row for each transcription a note came
from" (2); `docs/design/host-contract.md` gains `DecodePhoto` (1), `Magnify` and `Zoomable` (7) and the read only
field (12); `docs/design/controls.md` gains `ZoomView`, the bitmap's placing, the dashes and the read only field
(1, 6, 7, 8); `docs/design/sidebars.md` gains a pointer here from "The info sidebar follows the notebook view"
(2); `docs/design/toolbar.md` gains the more bar's second item (10); `docs/design/scripts.md` gains the lines and
steps of "Scripts".
