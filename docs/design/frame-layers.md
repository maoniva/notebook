# Frame layers

How the renderer keeps the parts of a frame that the interface kit declares as layers, and composes a frame from them,
so that a part that moves, fades or turns, or stands still beside one that changes, is not drawn again. It is the design
of Phase 3.3 (#307), under ADR 0022. `docs/architecture.md` defines the words: layer group, content number, frame layer,
kept image, layer piece, band, compositor and memory limit. `docs/design/components.md` says which views declare a
layer, and how a layer's key and content number are made.

The design is written before its code. `docs/not-yet.md` says which parts are not built.

## Who decides what

- **The kit declares, the renderer keeps.** Every layer group in the display list is a frame layer. Nothing in the
  renderer chooses which groups to keep: the key does.
- **All of it lives in `drawing-skia`**, behind `drawing::FrameRenderer`, with the same code for Skia's processor target
  and for its graphics card targets. No host and no app code knows of it but for the memory warning.
- **A renderer that keeps nothing draws the same picture.** Drawing a layer group **straight through**, as the plain
  group with the same items, is always right, and is what the renderer falls back on.

## The kept table

Each renderer has one table, from a layer group's key to what is kept of it: the content number, the covered rectangle
and the device scale it was drawn with, and its layer pieces. A piece that draws something is one kept image, or one for
each of its bands drawn so far where the layer is larger than the frame ("Bands"). Each image has its
place in the layer in device pixels, the frame it was drawn in and the frame it was last shown in.

A layer is **drawn again**, every piece of it, when any of these holds:

- its content number changed,
- the device scale changed,
- its covered rectangle changed, for a layer kept whole; a layer kept as bands keeps every band ("Bands"),
- its pieces are cut otherwise than they were, by other inner layers, told by their keys and in their order, or by a
  plain group around one that starts or stops fading,
- it was let go, or never kept.

Each piece is then drawn in the first frame in which it shows ("Memory"), so one that a clip hides, or that lies in a
group scaled or faded to nothing, as an animation's view does in its first frame, takes no drawing and no memory yet.

The same key, content number, covered rectangle and scale draw nothing of a layer kept whole. One kept as bands then
draws only bands it does not hold, or that may hold something else than now since the covered rectangle moved, as they
come to show and ahead of a move.

## A kept image

- **It holds the piece at the device's scale, in the group's own coordinates**, with no scaling and no turn. The
  group's offset, scaling, turn and opacity are applied as it is composed, so a change to any of them draws no
  kept image again. A move may bring into sight, or near it, bands of a large layer that were not drawn yet. A group scaled above 1 is composed from an enlarged image, a little soft, while it runs.
- **Its pixels lie on the device pixels of the group's own coordinates**: the image starts a whole number of device
  pixels from the group's origin. A group whose origin falls on a whole device pixel is then copied pixel for pixel.
- **It is as large as the ink of its items**, worked out from the items as they are drawn: a shadow with its blur, a
  line with its pen's width, a glyph with its own bounds, each cut by the clips around it. The covered rectangle is not
  used for the size, since the kit adds it up from the views' rectangles, and a shadow or a focus ring reaches beyond
  its view. The covered rectangle says when to draw again, and for a layer larger than the frame that it is kept as
  bands, how they lie and how far ahead they are drawn.
- **An image Skia cannot make**, such as one larger than the card's textures, is not kept: the piece is drawn straight
  through in its place, on every frame.

## A layer inside a layer

- **The inner layer is kept apart.** A layer group's own items are cut into layer pieces: what is drawn before its first
  inner layer group, between each two, and after the last. Pieces are numbered from 0, from back to front. A piece with
  no ink has no image, so a spinner on a still screen is one large image below and one small one that turns.
- **Views nest, so an inner layer sits inside plain groups and clips.** A piece holds each of its items inside the plain
  groups and clips around it, drawn into the image with it. The inner layer is composed under the same groups and
  clips.
- **A plain group that fades and holds an inner layer** is a cut of its own: what it holds is composed into a scratch
  image and faded as one, so a piece ends before it and another starts after it. One faded to nothing is passed over:
  it cuts nothing, and nothing in it is drawn.
- **A layer that comes or goes draws every piece around it again.** As an animation starts its view comes to be a layer,
  and as it ends it stops being one, so the layer around it is drawn again whole in the first frame and in the last, and
  in none between. The scripts `toolbar-fade-draws-no-kept-image-again`, `inner-layer-fades-with-its-parent-as-one-picture`
  and `iphone-keeps-the-root-once-per-stretch` show it. Drawing only the pieces that changed was weighed and put off
  (#313): it would save two frames of each animation, each at most the whole redraw that every frame is without kept
  images. It comes up again when a frame that starts or ends an animation takes longer than a refresh to draw in a
  measured scenario, and the same frame does not with the animations' kind off. No frame of the toolbar's fade or of a
  sidebar sliding did in #318's runs of the list that stays.
- **What lies at the top level of the list, in no layer group, is drawn straight through**, with the layer groups inside
  it composed.

## Composing

For each stretch, the compositor draws each layer's kept images and inner layers in the order of the display list, onto
the frame's target:

- **An image whose place falls on whole device pixels**, unscaled and unturned, is copied with no sampling between
  pixels. Any other is sampled linearly, with its edges smoothed.
- **A layer group with an opacity below 1** that is one kept image is drawn at that opacity. One that holds more is
  composed into a scratch image and faded as a whole, as drawing it straight through does, so that its parts never show
  through one another.
- **A plain group that fades and holds no layer** is drawn by way of a texture no larger than its ink, found as a layer
  piece's is. One of the frame's size for each such part took the Mac over its drawing budget as typing started
  (`docs/speed-measurements.md`, "The frames drawn as typing starts").

### How close the pixels are

A layer group at whole device pixels, with no scaling and no turn, was meant to give exactly the pixels of drawing it
straight through. On Skia's processor target it does so only in part (#312, at scales 1, 2 and 3, with 600 random
places and sizes for each kind of item):

- **Exactly the same**: text, emoji, shadows and rectangles on whole device pixels that lie on opaque paper of the
  layer's own, an inner layer of them under clips with square corners among them; a shadow, an emoji or one see-through
  rectangle in a layer with nothing behind it; and a layer of text or rectangles that fades, which is one picture
  either way.
- **Off by at most 2 in a channel**: text, rectangles between device pixels, and overlapping see-through items, in a
  layer with no paper of its own. Blending an item into a clear image and the image onto what lies beneath rounds once
  more than blending the item there.
- **Further off along the edges of paths and rounded rectangles**, on opaque paper too. The largest found, at 6000 more
  places for each, is 166 for a filled path, 70 for a line and 65 for a rounded rectangle, and up to 360 pixels of one
  item differ. Skia's processor target covers the smooth edge of the same path otherwise when the path moves by whole
  pixels, or is cut by the edge of what it is drawn onto or by a clip. The filled path that gives 166 differs by 188
  between two frames drawn straight through, one moved by whole pixels.
- **Further off along a clip's rounded corner**, by 38 in the worst case measured, where a layer's items hide one
  another. Straight through, the corner's smooth edge cuts each item by itself, so a little of a hidden item shows
  there. Composed, it cuts the finished image once, and nothing hidden shows. The composed corner is the truer one.

On the Intel card, Skia's graphics card target composes a page of text, emoji, shadows, rounded shapes and lines within
1 in a channel of drawing it straight through, at scales 1 and 2, whole, under a fading parent and scrolled through
bands (#316). At most 511 of 236,800 pixels differ, and in most frames 4 or fewer.

So the two ways are compared under the counted pixel rule on every frame. The rule's count, 995 pixels, is set for a
graphics card's frame, and a frame with many lines and rounded shapes in moved layers, such as the toolbar's pictures,
uses some of it up here. On the scripts it is enough for every frame but those of one case (#313):

- **A layer group that is scaled or turned**, or lies in a group that is, may differ in 2,705 pixels. Composed from a
  scaled image, its edges and glyphs are a little soft. Three scripts have a frame that needed it, each while the
  toolbar or a menu of it grows or shrinks: `toolbar-more-menu-closes` differs in 1,803 pixels in frame 12,
  `toolbar-grows-and-shrinks-with-a-finger` in 1,452 in frame 5, and
  `toolbar-hides-while-the-platform-drags-the-selection` in 1,052 in frame 6. The count is half again the largest.

## Stretches

- **The stretches of one renderer share one table**, so a layer that moves from under a platform view to over it is not
  drawn again.
- **The root is kept once per stretch**, where its kind is on. `DisplayList::split_at_slots` gives the part of a layer
  group that lies in each stretch after the first a key of its own, worked out from the group's key and the stretch's place, so a key is unique
  among the stretches of a frame. The first stretch keeps the group's own key.
- **Where a split falls is part of the content number.** The kit does not raise the root's content number when a slot
  comes, goes or moves to between other items, since the root's own content is the same; but each stretch's part is not.
  A view or an overlay that holds a slot is the exception: it gets no layer of its own, so what it draws counts in the
  layer around it, which may be the root's, and that layer's content number changes when the view comes to hold the
  slot or no longer does. A pane hands its layer on to the views inside it that do not hold the slot
  (`docs/design/components.md`, "Slots").
  So the split works each part's content number out from the group's and from where among the items the slots before and
  after the stretch lie, counting the items that draw something. A slot that only moves on the screen changes neither,
  and a slot with nothing before it or nothing after it cuts nothing off, so it draws nothing again. An item that comes
  to lie before a slot without raising the root's content number, as an inner layer group may, draws the part after the
  slot again though that part is the same; that is accepted, since it is rare and only costs the drawing.
- **One Skia context holds every stretch's surface** on the iPhone, in `host-apple`'s `LayerDrawing`. Kept images belong to the context and never
  to a swapchain or a drawable: a resized window or a new drawable keeps them, and losing the device or the context lets go of them all. On Metal
  nothing tells a lost device from another failure, so any frame Skia does not draw or hand over lets go of them all.
  So does a frame whose commands fail on the graphics card after it was handed over ("Failed commands").

## Bands

A layer larger than the frame along one axis is kept as bands along it, fixed in the layer's own coordinates, so that a
scroll draws only the bands that newly show. `frame_layers/bands.rs` holds which bands there are and what each lacks.

- **How they lie.** A layer whose covered rectangle is taller than the frame is cut into bands one below another, each
  256 points tall, and one wider than the frame into bands side by side, each 256 points wide. #318 chose the size
  from runs at 128, 256 and 512 (`docs/speed-measurements.md`, "A band's length").
  A layer larger both ways has bands along its height (`docs/not-yet.md`). Each layer piece has bands of its own, named
  by their numbers: band 0 starts at the layer's origin and band -1 ends there.
- **What a band holds** is the piece's ink inside it, so a shadow that reaches past the covered rectangle is kept too.
- **A band that shows is always drawn in that same frame**, straight through where the memory limit leaves no room for it, so nothing is ever blank or blurred. What shows is worked
  out from the clips around the layer.
- **When the covered rectangle moves and the content number stays**, every band is kept, inside the new rectangle or not,
  until memory lets it go ("Memory"). The content number promises the same pixels only inside what the layer covered then
  and covers now. So a band drawn under another rectangle is drawn again when it shows ink, its own or the piece's now,
  outside either: when it lacks a part, still holds one that is gone, or holds a shadow that reaches past the edge.
  A device pixel covered only in part counts as outside. Where a piece's ink is wider than the covered rectangle, as
  with a shadow at its side that no clip cuts, each band is drawn again once after each move of that rectangle.
  Inside both the renderer relies on the content number, also for an item that arrives outside them and reaches in, such
  as a shadow; the check of the content number finds one that the number does not tell of.
- **When other inner layers cut the pieces, or a plain group around one starts or stops fading**, the bands are drawn again as they show, though the content number stays: a
  piece is then another part of the layer's items.
- **Ahead of a scroll**, a layer that moved since it was last composed draws the nearest band it lacks, up to the
  frame's length past what shows, on the side the move brings into sight. Nothing outside the covered rectangle is drawn
  ahead, and a frame, or a stretch of one, draws one band ahead at most, over all its layers. A layer that did not move
  draws none.
- **Between device pixels**, scaled or turned, the bands that show are first joined into one image, which is then sampled,
  so that no seam shows between two of them. That image is made in each such frame, as large as the bands that show, and
  is reported neither as drawn again nor as drawn ahead (`docs/not-yet.md`).
- **A layer that comes to be larger than the frame, or no longer is**, is drawn again, since its pieces are kept the other
  way.

With the kit's own list one layer is larger than the frame: the iPhone toolbar's while it fades, whose row is wider than
the screen (`docs/speed-measurements.md`, "Bands joined between device pixels"). The kinds below that are kept as bands
are off ("The two switches"). What follows holds where they are turned on.

The kit's scroll view and its list give their content a covered rectangle that reaches one viewport's length past each
end of the viewport along the axis they scroll, cut at the content's ends and only as far across as the viewport, and
move it only when the viewport comes within half its length of an end of it (`docs/design/components.md`, "What shows").
The content number stays as it moves (#875). The notebook view covers as much of its notes by the same rule, cut where
the laid out blocks end, so its rectangle too is larger than the frame, and is kept as bands
(`docs/design/components.md`, "The notebook view's leaf"). A band at that cut is drawn again once the blocks past it are
laid out (#878).

The layer wider than the frame is the content of the toolbar's row on an iPhone
(`toolbar-row-scroll-draws-only-the-bands-that-newly-show`,
`toolbar-row-band-that-lacked-controls-is-drawn-again-as-it-shows`). A pane of the strip is at most as wide and as tall
as the app area, so it is kept whole, but for the notebook view's: with that view's own kind off its pane holds the notes,
of which the first and last that show reach past the app area, and is kept as bands. A pan of the strip that only moves
the panes draws none of them again
(`panning-the-strip-draws-no-kept-image-again`).

## Memory

- **The memory limit** is two screens' worth of bytes (`docs/architecture.md`, "Frame layers"): twice the
  frame's width times its height times four, over every stretch of one renderer, counting kept images only. The
  scenarios set it (#318, #323). `MemoryLimit` sets another, for tests and scripts.
- **An image shows** when any of its pixels lands inside the frame after clips. The renderer tells it by the
  rectangles of the image and of the clips, so one that only a clip's rounded corner hides counts as showing. A layer
  faded to nothing shows none.
- **Over the limit**, what was shown longest ago goes first, and among what was last shown in the same frame the bands
  farthest from what shows of their layer. Then images kept whole go, the last composed first. Nothing goes that the
  frame shows.
- **When one frame shows more than the limit**, images are kept in the order they are composed, which is the display
  list's, until one does not fit. That one and all after it are drawn straight through, small ones too, so what is kept
  stays the same from one frame to the next. It goes image by image and not layer by layer: a layer may have its first
  pieces or bands kept and the rest drawn straight through. Between device pixels its bands are still joined into one
  image, with the ones not kept drawn into it, so no seam shows. An image that an earlier stretch of the frame showed is
  still composed after that, since it is kept and counted already.
- **A band drawn ahead** counts as shown in the frame it was drawn in, and in each later frame that moves towards it. One
  is drawn ahead only where there is room for it beside what the frame before showed, what this one newly shows and the
  nearer bands already held ahead. So no band is drawn ahead only to be let go before it shows.
- **The limit holds between frames.** Letting go comes after the frame's last stretch, once it is known what the whole
  frame shows, so while a frame is drawn the images it newly draws lie beside those of earlier frames, at most twice the
  limit while the frame keeps its size. Just after it got smaller, what the larger frame kept may be more. A frame given
  up before its last stretch has its letting go done when the next one starts.
- **The stretches of a frame are one frame here**: a host that draws more than one tells the renderer how many, through
  `FrameRenderer::start_frame_in_stretches`, before it draws the first. An image that shows in two of them counts once.

On the iPhone the middle of a pan between the notes sidebar and the notebook view shows the sidebar, its list, what lies
over that and the notebook view's pane, about a screen each, where the kinds of scrolled content, the panes and the
notebook view are on. They fit in four screens without the root's paper. In three, the bands of the notes that find no
room are drawn straight through in each frame until the pan ends
(`iphone-pan-over-the-memory-limit-draws-the-notes-straight-through`). The two screens a renderer holds are for the
kit's list, which has those kinds off, so turning them on again means setting the limit from the scenarios again.

Skia's own textures and glyphs are not counted. With the kit's list the textures are steady over every scenario
(`docs/speed-measurements.md`, "Skia's own caches"); with the notebook view's kind on they grow as it scrolls (#905).

### The memory warning

- `HostEventKind::MemoryWarning` tells the app; a host whose platform has no such warning never sends it. The app does
  nothing on it in this phase.
- The host tells its own renderer, through `FrameRenderer::let_go_of_kept_images`, to let go of everything the last
  frame did not show, or of everything (`KeptImagesToLetGo`). A graphics card renderer then also has Skia free the
  textures it would keep to use again. On Metal it first waits for the frames handed to the graphics card, since those
  hold the images they show until they are drawn, and Skia would give their memory back only with a later frame.
- **What each host lets go and when.** The test host does as the Mac does, for the script step `memory warning`.

  | Host | What the last frame did not show | Everything |
  |---|---|---|
  | iPhone | On `UIApplication`'s memory warning | When the app goes to the background, and when the graphics card failed commands ("Failed commands") |
  | Mac | When the system's memory pressure comes to its warning or its critical level, heard through a dispatch source | When the graphics card failed commands ("Failed commands"), and never otherwise: hiding the app or covering its window lets go of nothing by itself, and a warning that comes meanwhile is taken as any other |
  | Linux | Never | Never, but for a lost device |

- **On the Mac the warning has not been seen to arrive yet.** Raising it needs an administrator's password (#904), so that
  the dispatch source hears it is unconfirmed (`docs/not-yet.md`).
- **The layer over the selection views is only hidden** while its stretch is empty. The drawables it was given stay
  allocated then, after a warning and in the background too, and are no kept images (`docs/not-yet.md`).
- Each Apple host writes `memory warning` to its frame log when it takes the warning, and `kept images let go: which=
  bytes_kept_before= bytes_kept= graphics_card_bytes_before= graphics_card_bytes=` when its renderer has let go, the last
  two being all the program holds on the graphics card, as Metal counts it.

### Failed commands

Metal tells that commands failed only once the graphics card has ended them, after `draw_frame` returned. An image drawn by
them may hold wrong pixels under a content number that is still right, so on the Mac and the iPhone:

- **Every command buffer of the renderer that presents is watched**, not those of the warm-up's thread. `drawing-skia`
  hands Skia and `host-apple` a command queue that stands for Metal's and adds to each buffer it gives a handler that
  tells how it ended (`CommandWatcher`). Skia's need watching, since the one that presents the frame completes though
  Skia's before it failed.
- **The host is woken** for a layout pass by the first failure, so that an idle app is drawn again too. The pass lets
  go of every kept image and of what Skia keeps on the graphics card, its glyphs among it, and no longer takes the
  frame on screen for the app's, so an equal one is drawn (`host_apple::FrameOnScreen`).
- **Redraws end.** The third frame to fail in a row, and each after it, is not drawn again at once but when the app
  next wants a frame. A frame presented whose commands all complete starts the count again
  (`host_apple::FailedFrames`). A frame that was handed over and not presented, as when Skia tells at once that its
  commands failed, is not drawn again after the third either. One a hidden window gave no drawable for stays owed. An
  iPhone app in the background draws nothing, and draws afresh once it is back.
- **The frame log** has `frame failed: after=` with `DrawAgain` or `WaitForTheApp`, and then the line `kept images let
  go` above.

`host-apple`'s tests fail commands on the Mac's graphics card and hold the rule. That each host is woken and draws
again while the app is idle was seen by hand on 26 December 2026 (#907), in a trial build that failed commands in the
Mac app, and in one that told the iPhone host in the simulator, with no frame watcher, that they had failed: a failure
alone gave one frame, and failures of every frame gave two and then none.

## The two switches

- **The renderer's switch**, `LayerGroupDrawing`, says whether a frame is drawn straight through or from kept images. Drawn
  straight through, a frame neither reads the table nor changes it. It is a setting of the renderer and not of the app. Every
  app's host sets it to draw from kept images.
- **The kit's switch**, `interface_kit::LayersOff`, names the kinds of layer that are off, any of `LayerKind`'s. An app
  that is given none has `LayersOff::TAKEN_OFF` off, the kinds that made a scenario slower (`docs/architecture.md`,
  "Frame layers"): the root, scrolled content, a leaf's content, which is the notebook view's, and the panes. A view
  of an off kind draws its group with no key, into its parent's layer: its stamps, what it covers and the views that came
  or went inside it count there, and a move of it raises that layer's content number. An app is given the switch before a
  host starts it (`with_layers_off`), and it does not change after.
  - **An overlay's own layer** is a kind too. With overlays off, an overlay is drawn in the root's layer as one that holds
    a platform view slot is, and which overlay it is counts in the root's content number. With the root off and overlays
    on, an overlay keeps its layer. A view that comes into or goes out of sight, or a leaf that
    draws another part of its content, in the root or in an overlay drawn in its layer raises the root's content number
    where the root and the overlays drawn in its layer together cover the place in both frames.
  - **With the root off** the root's group has no key, so what lies in no other layer is drawn straight through in every
    frame, and the layers inside it are kept as before. With every kind off a frame holds no layer group at all, so the
    renderer keeps nothing.
  - **Rounding** follows the layer a view is in, so a view inside an off layer may lie a device pixel away from where it
    does with the layer on, while the layer is moved by part of a device pixel.

Neither is an app setting: turning either off is for the test host, the measuring build and the measuring programs to set.
`measure-layer-scenarios`, the program built with the feature `layer-switches` on Linux and on the Mac
(`docs/architecture.md`, rule 31), and the script driver built with it, whose scroll traces drive the Mac app, take
both on the command line, `--layers-off <kind>[,<kind>...]`, which adds to the kinds the kit has off,
`--layers-on <kind>[,<kind>...]`, which turns some of those on, and `--straight-through`, with `--band-length <points>` for
the length of a band (`notebook_app::FrameLayerSwitches`), and `livetree task layer-scenarios`, or
`tools/layer-scenarios-mac.sh` on the Mac, runs both. The measuring build with that feature takes the same options as
its program's arguments, and `tools/layer-scenarios-simulator.sh` runs it both ways in the simulator. The script runner's layer checks set the renderer's switch for a drawing of their own, and a script sets either with a scene
line, `layers off`, `layers on` or `frames drawn from kept images` (`docs/design/scripts.md`).

## What the table reports

For the layer checks and the scenarios, `FrameLayers` says which kept images the last frame drew again and which it only
composed, each named by its layer's key, its piece's number and its band's, if it is one, in the order they were
composed, which band it drew ahead, which images it let go of, in the order they went, what it drew straight through for
want of room or of an image, and the bytes kept. A host that draws a frame in stretches reads it after each.

`FrameLayers::kept_image_counts` gives how many images the whole frame, over all its stretches, drew again, drew ahead and only
composed, with the bytes kept now. A graphics card renderer hands it to its host as `drawing::KeptImageCounts`, which
the frame log writes for each frame presented (`FrameLog::frame_kept_images`), so a run of the real program shows it on
every platform.

What a frame drew again cannot be seen in its pixels, so scripts read it, through the renderer of the layer checks:
`expect kept images drawn again` names each by the view that declared the layer and the piece's number, and `expect no
kept image drawn again` expects none, and `expect kept images drawn ahead` and `expect no kept image drawn ahead` do so
for a band drawn ahead, and `expect kept images let go` and `expect no kept image let go` for those let go (`docs/design/scripts.md`, "Expectations"). What a frame only composed, what
it drew straight through and the bytes kept are read by no script, since the pixels are the same whichever way they were
drawn: `drawing-skia`'s tests read them, `host-apple`'s read what was composed and the bytes, and the frame log writes
both.

## The two checks

Both are the script runner's, on the test host (#313), and run after every frame of every script but one that
counts instructions. `docs/design/scripts.md`, "The layer checks", says how; `notebook_test_support::LayerChecks` is them.

- **Both ways.** Every frame is drawn straight through and from layers, and the two compared under the counted pixel
  rule (ADR 0020), as "How close the pixels are" says. Stored images come from the straight-through drawing.
- **The content number.** When a layer group has the key and the content number it had in the frame before, its items
  from each frame are drawn straight through and must not differ at all inside both covered rectangles. The inner
  layers are left out of the items, since each is checked by its own number. The kit's own check compares the items of
  each view instead, so it names the view and not only the layer, but cannot see a view that comes into sight. Of a leaf
  that says what it drew, once its drawing ran again, it compares what the leaf says and not its own items, which this
  check alone then holds to the number (`docs/design/components.md`, "The checks on the test host").

That composing itself is checked was shown by hand (#313): with the place of each composed image off by one device
pixel in `frame_layers/compositor.rs`, 884 of 891 scripts failed, naming the frame and the layer group.

## The warm-up

Composing asks the graphics card for programs of its own. A graphics card renderer's warm-up therefore also composes a
small layer group from a kept image, made in a table that is thrown away: whole, cut by a clip, crossed by a rounded
corner, faded, moved by part of a device pixel, scaled and turned.
