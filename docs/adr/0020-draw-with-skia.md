# Draw with Skia

The apps and the tests draw display lists with Skia, through skia-safe, in one adapter crate, `drawing-skia`, behind
`drawing::FrameRenderer`. The apps draw with Ganesh, Skia's engine for the graphics card: on Metal on the Mac and the
iPhone, and on Vulkan on Linux, through a swapchain of our own, on a graphics card or on the software driver. The tests
and the test host draw with Skia's processor target, from the same drawing calls. The owner decided this on 23
November 2026 (#285), and how it is done on 24 November 2026 (#291, with its amendment). It replaces the renderer part
of ADR 0010: vello_gpu in the apps and vello_cpu in the tests. ADR 0010's presenting stands: a host presents inside
its scroll view's layout pass, at most once in a commit. ADR 0022 amends it: the renderer also keeps frame layers.

- **Why.** On the owner's iPhone 13 mini a whole frame took vello 13.7 ms, 5.2 ms of the main thread and 8.5 ms of
  the graphics card, and Skia with Ganesh about 3.5 ms. Redrawing the whole app area at every refresh, vello missed
  32 of 301 refreshes and Skia none of 300 (#283). On the Linux machine's Intel card Skia drew an iPhone-sized frame
  in 0.9 ms against vello_gpu's 9.6 ms, whose time was the graphics card filling pixels
  (`docs/research/skia-as-the-renderer.md`, on the branch `research/skia-as-the-renderer`). A faster renderer speeds
  up every frame whose content changes, typing and scrolling among them, which kept layers never would.
- **Ganesh, not Graphite.** skia-safe 0.157 wraps Ganesh fully on Metal and Vulkan, and Graphite only in part, and
  Graphite was slower than Ganesh on the Linux card on every count. `docs/open-questions/0013-graphite.md` says what
  brings Graphite up again.
- **Glyphs are drawn by each platform's own font machinery**: FreeType on Linux and in the tests, Core Text on the
  Mac and the iPhone, with Skia's glyph atlas, the platform's colour emoji drawn natively, and hinting off, glyphs
  placed at parts of a pixel. Text on the Mac and the iPhone then looks as it does in other apps there. Layout stays
  ours (ADR 0005): Skia is given glyph ids and places, and never measures or shapes, so positions are the same
  everywhere and only the pixels of a glyph differ between platforms.
- **The counted pixel rule.** A frame from the graphics card is compared with a stored image by counting the pixels
  that differ by more than 4 in a channel, which may number at most a set count, taken from a measured run with a
  margin. Skia's processor and graphics card targets cover the edges of shapes differently, by up to 42 in a channel
  on a few hundred pixels of a frame, where vello's two targets differed by at most 2. Tests on the processor stay
  exact, and stand in less closely for the apps' pixels.
- **Skia comes prebuilt.** skia-bindings' build script downloads a file of `rust-skia/skia-binaries` named by the
  crate's commit, the target and the sorted features, so neither Skia's build nor bindgen runs. The default features
  `pdf` and `jpeg` stay on, since the files are built with them. The setup scripts fetch the files once, for Linux,
  the Mac, the iPhone and the simulator, into a folder outside the checkout, check each against
  `tools/skia-binaries.sha256`, and point `SKIA_BINARIES_URL` at it in cargo's configuration, so that no build needs
  the network (`tools/skia-binaries.sh`). `tools/sync-mac.sh` copies the Apple files with the vendored crates.

## Considered options

- **Stay on vello.** The research recommended it until the iPhone was measured; the measurement above is why it was
  not kept.
- **A renderer of our own on wgpu.** Not measured, and ours to write and to get right, where Skia is proven and
  measured on the phone.
- **One font machinery everywhere**, FreeType on Apple or Skia's Fontations. Either means building Skia from source
  for every target, which gives up the prebuilt files.

## Consequences

- vello, wgpu, naga, vello_gpu, vello_cpu, our glyph atlas and the `sbix` and `emjc` readers leave the workspace in
  the phase's last ticket. Until then both adapters are built, never both as a setting in the app.
- Every stored image is made again, and the tests' literal device pixels are worked out again.
- Each host holds code of its own for its graphics library, in `drawing-skia`'s module for its surface, where wgpu
  held it before.
- `drawing-skia` holds C++ through skia-bindings, and `unsafe` where it hands Skia a device or a surface.
- rust-skia follows Skia's milestones and breaks its interface between them; skia-safe is pinned to one exact
  version, and an upgrade is a ticket of its own, with its checksums.
- Pipelines are compiled on first use. Whether they are kept between launches, the renderer is warmed up, or both, is
  decided by measuring a first launch after an install and a later launch (#290). On Linux #301 measured a warm-up
  frame of every kind of item and kept pipelines and kept neither, since neither beat doing nothing by more than the
  spread between runs. #497 warms up instead with the app's own views, drawn off the screen after the first frame,
  which holds no stutter after an install on Linux, and the programs keep that alone, on Linux, the Mac and the
  iPhone; Skia keeps no pipelines on Metal, and a host can still keep them on Linux when asked
  (`docs/design/drawing-on-linux.md`, `docs/speed-measurements.md`). This changes what #303 kept on the Mac, nothing.
