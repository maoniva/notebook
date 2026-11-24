# Skia as the renderer in place of vello

Research for issue #282, a ticket of the map #279, done on 23 November 2026 on the Linux machine at commit
`fdce08a7`. The question: could Skia, through the `skia-safe` crate, replace vello behind `drawing::FrameRenderer`,
and should it? Nothing ran on the Mac or the iPhone. The scratch code was thrown away with its folder,
`/var/tmp/notebook-rust/skia-research/`; "To repeat it" at the end says what it held.

Words: "the processor" is the CPU and "the graphics card" the GPU, as in ADR 0010. "Ganesh" and "Graphite" are
Skia's two engines for the graphics card, the older and the newer.

## Verdict

- **Skia would work.** A scratch adapter of 230 lines drew the app's real frame from its display list, on the
  processor and on Vulkan, and the frame looks the same as vello's.
- **It is downloaded and linked, not compiled**, for every target we build, with Ganesh or with Graphite. A cold
  build of a program that depends on it took 16 s on Linux, and the Mac and iPhone builds on Linux link with it.
- **On this machine's Intel card it is much faster than vello_gpu.** A full screen of the large generated library,
  drawn and waited for: 3.3 ms against 8.6 ms at 1200 by 900, and 0.9 ms against 9.6 ms at an iPhone's 1179 by
  2556. vello_gpu's time is mostly the graphics card filling pixels: one opaque fill of the whole surface costs it
  5.7 ms at the iPhone's size.
- **It costs what ADR 0010 chose vello for.** Skia draws text with FreeType on Linux and Core Text on Apple, so the
  platforms' glyph pixels differ, and no prebuilt binary pins one of them everywhere. Its processor and graphics
  card pixels differ by up to 42 in a channel on a few hundred pixels of a frame, where vello's differ by at most 2.
  Every stored image changes, and each host gains its own Vulkan or Metal code in place of wgpu.
- **Recommendation: stay on vello until the iPhone is measured, and write the compositor's composing pass ourselves
  on wgpu.** If drawing content must then get faster, try a small renderer of our own on wgpu first and keep Skia
  as the proven second choice. The reasons and what is unknown are in "Recommendation".

## Versions

| What | Version |
|---|---|
| Machine | Intel Core i5-10400T, Intel UHD Graphics 630, Mesa 26.0.8 (`anv`, and `llvmpipe` as the software driver), Ubuntu 26.04 |
| Rust | 1.99.0, release builds |
| skia-safe, skia-bindings | 0.157.0, published 3 November 2026: Skia milestone 157. Tag `0.157.0` of `rust-skia/rust-skia`, commit `30669978` |
| Skia's binaries | Release `0.157.0` of `rust-skia/skia-binaries`, 152 files |
| vello_gpu, vello_cpu, wgpu | 0.4.0, 0.4.0, 30.0.2, as `crates/drawing-vello/Cargo.toml` pins them |
| ash | 0.38, for the Vulkan device given to Skia |
| FreeType on this machine | 2.14.2, which Skia's Linux binary links as a shared library |
| Apple SDKs on Linux | iPhoneOS 26.5 and MacOSX 26.5, copied by `tools/setup-apple-linux.sh` |

## 1. Prebuilt binaries

`skia-bindings`' build script downloads a file from `rust-skia/skia-binaries` named by the crate's commit, the
target and the sorted features, and builds Skia from source only when no such file exists
(`skia-bindings/build.rs`, `build_support/binary_cache/env.rs`). The file holds `libskia.a`, `libskia-bindings.a`
and the generated `bindings.rs`, so neither Skia's build tools nor bindgen run. This machine has no `ninja`, which
a source build needs, and every build below passed.

The crate's default features `pdf` and `jpeg` are part of the name, so they must stay on: the files are built with
them. The files for our targets in release 0.157.0 (`gh api repos/rust-skia/skia-binaries/releases/tags/0.157.0`):

| Target | Ganesh | Graphite | Files in all |
|---|---|---|---|
| `x86_64-unknown-linux-gnu` | `ganesh-jpegd-jpege-pdf-vulkan` | `graphite-jpegd-jpege-pdf-vulkan` | 16 |
| `aarch64-apple-darwin` | `ganesh-jpegd-jpege-metal-pdf` | `graphite-jpegd-jpege-metal-pdf` | 16 |
| `aarch64-apple-ios` | `ganesh-jpegd-jpege-metal-pdf` | `graphite-jpegd-jpege-metal-pdf` | 12 |
| `aarch64-apple-ios-sim` | `ganesh-jpegd-jpege-metal-pdf` | `graphite-jpegd-jpege-metal-pdf` | 12 |

- **No file has Ganesh and Graphite together**, and none for Linux has `embed-freetype` with Vulkan. Either
  combination would build Skia from source.
- The Linux binaries need glibc 2.31 and libstdc++ of GCC 10 or later (rust-skia's `README.md`). The Apple ones
  were built for macOS 11.0 and iOS 14.0 (`LC_BUILD_VERSION` of their objects), below our 11.0 and 17.0.
- `wasm32-unknown-unknown` has no file. `cargo xtask check platforms` compiles no adapter for the web or Android
  (`xtask/src/checks/platforms.rs`, `checks_adapters: false`), so a Skia adapter would not be built there.

**Tried.** A scratch project with one dependency, `skia-safe = "=0.157.0"` with `ganesh` and `vulkan`:

| Build on Linux for Linux, release | Time |
|---|---|
| Cold, empty `target`, 50 crates, the binary downloaded | 16.2 s, 55 s of processor time |
| After a change to the program | 0.2 s |
| With nothing changed | 0.07 s |

`livetree task --heavy -- sh -c 'cd /var/tmp/notebook-rust/skia-research/skia-link && cargo build --release
--features vulkan -vv'`. The build log says `TRYING TO DOWNLOAD AND INSTALL SKIA BINARIES ... DOWNLOAD AND INSTALL
SUCCEEDED`. Most of the 16 s is compiling bindgen, which is a build dependency though it does not run, and the
1.3 MB `bindings.rs`.

## 2. The Mac and iPhone builds on Linux

The repo cross-builds with `rust-lld` against the SDKs copied from the Mac (`tools/build-apple-linux.sh`). The
scratch project was built the same way, with the same variables and `-platform_version`, with `ganesh` and `metal`,
and a call into Skia's Metal code so the linker had to resolve it.

| Target | What happened |
|---|---|
| `aarch64-apple-darwin` | Downloaded and linked at the first try, in 5.9 s. A Mach-O arm64 executable of 3.1 MB. |
| `aarch64-apple-ios` | Downloaded, then failed to link: `undefined symbol: _OBJC_CLASS_$_NSError`, `_OBJC_CLASS_$_NSString`, `_NSLog`, from Skia's `GrMtl*.o`. rust-skia names no Foundation framework for iOS (`build_support/platform/ios.rs`), though it does for macOS. With `-C link-arg=-framework -C link-arg=Foundation` it linked, in 5.8 s. The app links Foundation already through objc2. |
| `aarch64-apple-ios-sim` | Downloaded, then failed to link because this machine has no simulator SDK: `libc++.tbd ... is incompatible with arm64 (iOS Simulator17.0)`. The repo builds for the simulator on the Mac only. |

Neither binary was run: that needs the Mac. Two things to settle there:

- The Mac builds offline from vendored crates because it cannot resolve `index.crates.io` (`docs/machines.md`).
  Whether it can reach `github.com` for the binaries was not tried. The build script takes another place to
  download from in `SKIA_BINARIES_URL`, which may be a `file://` path, so the files can be copied over.
- `cargo check` for the Apple targets on Linux (`docs/research/apple-check-from-linux.md`) runs the same build
  script, which the two builds above show works there.

## 3. What changes in the hosts

Today one `GraphicsCardRenderer` holds wgpu's instance, adapter, device and queue and vello_gpu's renderer, and
makes a `GraphicsCardSurface` from a `CAMetalLayer` or a winit window (`crates/drawing-vello/src/graphics_card.rs`,
`graphics_card/platform_surface/`). wgpu owns the swapchain, the drawable and the presenting. `host-apple`'s
`LayerDrawing` owns the layers and sets `presentsWithTransaction`; `host-linux`'s `WindowDrawing` owns the window.
Skia draws through Metal and Vulkan itself and presents nothing, so the adapter would own what wgpu owns now:

| Host | Holds today | Would hold with Skia |
|---|---|---|
| macOS and iOS (`host-apple`, `host-macos`, `host-ios`) | `GraphicsCardRenderer` and one `GraphicsCardSurface` for each `CAMetalLayer` | An `MTLDevice`, an `MTLCommandQueue` and one Skia `DirectContext` made from them (`gpu::mtl::BackendContext::new`, `gpu::direct_contexts::make_metal`). For each frame: the layer's `nextDrawable`, its texture wrapped as a Skia surface (`backend_render_targets::make_mtl`, `gpu::surfaces::wrap_backend_render_target`), the drawing, `flush_and_submit`, then our own command buffer presents the drawable. This is rust-skia's `examples/metal-window`, which sets `presentsWithTransaction` to false; with it true the host commits the command buffer, waits until it is scheduled and calls the drawable's `present`, inside the transaction, as wgpu-hal does for us now (`wgpu-hal/src/metal/mod.rs`, `present_with_transaction`). Nothing in Skia stands in the way of ADR 0010's and 0015's presenting: it never sees the drawable's presenting. The layer needs `framebufferOnly` off for Skia's blend modes, the example says. |
| Linux (`host-linux`) | The same renderer and a surface from the winit window, X11 or Wayland | Our own Vulkan code: the instance, the `VkSurfaceKHR` from the window's raw handles, the choice of card, the device, the swapchain with `Mailbox` or `Fifo`, its images wrapped as Skia surfaces for each frame, `vkQueuePresentKHR`, and the swapchain made again when the window resizes or the surface is lost. rust-skia's `examples/vulkan-window` does this with vulkano; the scratch program made an off-screen device with ash in 60 lines. wgpu gives all of it today in `surface_on_window`'s 40 lines. |
| The software path under Xvfb | wgpu's `force_fallback_adapter`, which is lavapipe | The same lavapipe, chosen by its device type among Vulkan's devices. Measured below: Skia on lavapipe draws the 1200 by 900 frame in 8.8 ms. Or Skia's own processor target into a buffer shown through X11, which needs no Vulkan but is a second way to present. |
| Tests (`host-test`, scripts) | `ProcessorRenderer`, vello_cpu into an `Image` | Skia's processor target, `surfaces::raster_n32_premul`, into the same kind of image. |

- **Crates for Vulkan.** Skia takes raw handles and a function that resolves Vulkan's functions by name
  (`gpu::vk::BackendContext::new_builder`, `GetProc`), so any binding serves. ash 0.38 is the thin choice and the
  one rust-skia's off-screen example uses; vulkano is what its window example uses and is far heavier. Skia has no
  swapchain of its own for a client to use. `raw-window-handle` gives the window's handles, as now.
- **Could Skia share a device with wgpu?** wgpu 30 can be made from a raw device and gives its raw handles back
  (`Adapter::create_device_from_hal`, `Device::as_hal`, `Texture::as_hal`, `Device::create_texture_from_hal`, all
  `unsafe`, in `wgpu/src/api/`). So one Vulkan or Metal device could serve both, with a texture one drew wrapped
  for the other. Nothing here tried it. Each library tracks image layouts and its own command buffers and assumes
  the other does nothing behind its back, so every hand-over needs care on both sides. It is the costliest way to
  have Skia and should be the last one tried.
- **Graphite against Ganesh in skia-safe 0.157.** Both are features, and a Vulkan or Metal backend must name one
  (`skia-safe/Cargo.toml`). Ganesh's wrappers for Vulkan and Metal are complete. Graphite's context can be made
  for both, but its "backend type wrappers (Metal and Vulkan `TextureInfo`, precompile, `ImageProvider`)" are not
  yet wrapped (`skia-safe/README.md`). Skia's own build has Graphite off by default (`gn/skia.gni`,
  `skia_enable_graphite = false`), and Graphite needs iOS 14. Measured below, Graphite was slower than Ganesh on
  this card on every count. Ganesh is the one to take today.
- **Pipelines are compiled when first used.** Skia's first flush took 20 to 90 ms, and the first use of a new kind
  of drawing later cost up to 16 ms once. Ganesh can keep compiled pipelines between launches
  (`GrContextOptions::fPersistentCache`), but skia-safe's `ContextOptions` has that field private with no way to set
  it (`src/gpu/ganesh/context_options.rs`), and Graphite's precompile is not wrapped. vello_gpu compiles all its
  shaders when the renderer is made, off the interface thread.

## 4. Glyphs

- **Glyph runs.** Skia takes exactly what the display list holds: `Canvas::draw_glyphs_at(glyphs, positions,
  origin, font, paint)` draws glyph ids at positions, with a `Font` made from a `Typeface` and a size. A typeface
  comes from font bytes in memory with `FontMgr::new_from_data(data, index)`, and a variable font's axes are set with
  `Typeface::clone_with_arguments`. It takes each axis's own value, not the normalized coordinates the display list
  carries, so the adapter converts through the font's `fvar` and `avar` tables. The scratch adapter did this for
  `fvar`, and the bundled Inter drew at the right weights. Skia keeps its own glyph atlas, on both targets; ours
  would go.
- **Font backends.** In rust-skia's builds, Linux uses FreeType and macOS and iOS use Core Text
  (`build_support/platform/linux.rs`, `macos.rs`, `ios.rs`: `uses_freetype`). On Apple the FreeType features are
  dropped as "redundant" (`build_support/platform.rs`). `FontMgr::custom_empty()`, the FreeType font manager that
  scans no system fonts, returns `None` where Skia has no FreeType; there `FontMgr::new()` is Core Text's.
  Skia has a third backend, Fontations, in Rust (`include/ports/SkTypeface_fontations.h`), off by default
  (`gn/skia.gni`, `skia_use_fontations = false`); rust-skia builds none of it and wraps none of it.
- **Can one backend be pinned everywhere?** Not with the prebuilt binaries. FreeType on Apple, or Fontations
  anywhere, means building Skia from source with rust-skia's build script changed, for every target, which gives up
  section 1. So text would be drawn by FreeType in the tests and on Linux and by Core Text on the Mac and the
  iPhone: other outlines' hinting, other edges, other pixels. On Linux the binary also links the machine's own
  FreeType (`ldd` shows `libfreetype.so.6`), so two Linux machines can differ; `embed-freetype` fixes that only
  with a source build.
- **A way round it:** keep rasterising glyphs ourselves, as vello's shared code does today, into an atlas image of
  ours, and have Skia draw its cells with `Canvas::draw_atlas`. Glyph pixels would then match everywhere, and
  Skia's font code would go unused. Not tried.
- **Colour emoji.** Core Text draws Apple Color Emoji itself, from the file the host names, so the code that reads
  `sbix` strikes and decompresses `emjc` pictures (`crates/drawing-vello/src/sbix.rs`, `emjc.rs`, lzfse_rust) would
  go on Apple. The typeface should be made from the file's path (`Data::from_filename`), not from a copy of its
  192 MB. On Linux FreeType draws Noto Color Emoji's `CBDT` pictures; the machine's FreeType links libpng. Sizes
  and places stay ours, since the app lays emoji out (`docs/research/emoji.md`). None of this was run: the frame
  measured holds no emoji.

## 5. Tests

ADR 0010 chose vello because vello_cpu and vello_gpu share their rasterising, so the tests' processor pixels stand
in for the app's: they differ by at most 1 on the Mac, and the checks allow 2 to 4
(`GRAPHICS_CARD_CHANNEL_DIFFERENCE`). Skia's two targets share less. Measured on the app's frame, Skia on the
processor against Skia on the graphics card, largest difference in a channel and how many pixels:

| Frame | Against Ganesh on the Intel card | Against Ganesh on lavapipe | Against Graphite on the Intel card |
|---|---|---|---|
| 1200 by 900, scale 1, 1,080,000 pixels | 42; 89,581 differ, 278 by over 2, 131 by over 4, 20 by over 16 | 52; 90,048 differ, 516 by over 2, 357 by over 4, 92 by over 16 | 35; 89,659 differ, 209 by over 2, 160 by over 4, 22 by over 16 |
| 1179 by 2556, scale 3, 3,013,524 pixels | 26; 69,470 differ, 4 by over 2 | 26; 68,353 differ, 4 by over 2 | 26; 69,470 differ, 4 by over 2 |

- Glyphs agree to within 2: both targets rasterise them on the processor. The pixels far apart are few and sit on
  edges of shapes, which the two targets cover differently. The 1200 by 900 frame has the sidebars' shadows, rounded
  fields and stroked icons; the iPhone's frame has none of them, and 4 pixels differ.
- So tests could keep using the processor target, but `expect frame like` on a driven window could no longer allow
  "2 in any channel": it would need a rule such as "at most so many pixels by more than 4", or the driven window's
  images stored apart from the test host's.
- On Apple the tests' pixels would also not be the app's, because of the font backend (section 4).

**What a change of renderer changes in the tests**, counted with `grep` outside `target` and `docs`:

| What | Count |
|---|---|
| Scripts in all (`*.script`) | 344 |
| `expect frame like` | 61 lines in 43 files, 40 of them scripts |
| `expect over the selection like` | 4 lines in 2 files |
| Stored images of scripts (`crates/notebook-test-support/scripts/stored-images`) | 56 |
| Stored frames of the end-to-end task (`tools/end-to-end-frames`) | 23 |
| `expect control for ... ink at` | 9 lines in 6 scripts: rectangles of device pixels, which move with a glyph's edge |
| `expect device pixels at` | 2 lines in 1 script |
| `drawing-vello`'s own tests | 12 files with about 45 lines that read pixels, and 2 stored images |
| Other tests that read pixels | 4 files, 14 lines, mostly flat colours, which should hold |

Skia against vello_cpu on the same frame: 138,146 of 1,080,000 pixels differ, 101,481 by more than 4. Every stored
image would be made again and looked at, about 81 images, and the 11 lines of device pixels worked out again. The
other 300 scripts check positions, text and library rows, and do not change.

## 6. Speed: one real frame

The frame is the app's own: `NotebookApp` on the test host over a copy of the large generated library
(`livetree task large-library`), scrolled back from the end until the screen is full, its display list taken from
`TestHost::refresh`. Twice: as the Linux desktop, 1200 by 900 at scale 1 with the notes sidebar (115 rectangles,
200 glyph runs of 4,961 glyphs, 9 stroked paths, 7 clips, 3 fades, 2 shadows, 2 rounded rectangles), and as an
iPhone, 393 by 852 at scale 3, 1179 by 2556 device pixels (27 rectangles, 48 glyph runs of 812 glyphs). The whole
display list was translated; nothing was left out. Each line is 60 draws of the same frame onto an off-screen
surface, one after another on one thread: the first, then the median of the rest. "Waiting" is from the hand-over
until the graphics card has finished (`Device::poll(wait)`, Skia's `submit(SyncCpu::Yes)`).

Milliseconds, median (first):

| | 1200 by 900, scale 1 | 1179 by 2556, scale 3 |
|---|---|---|
| **vello_cpu**, one thread, as the tests draw | 7.3 (75) | 5.6 (64) |
| **Skia on the processor**, one thread | 4.0 (16) | 1.8 (11) |
| **vello_gpu**, Intel card: display list into its scene | 2.2 (3.2) | 0.3 to 0.9 (0.9) |
| vello_gpu: `render`, on the processor | 0.4 (29) | 0.1 to 0.2 (34) |
| vello_gpu: submit | 0.3 (1.8) | 0.2 to 0.3 (0.4) |
| vello_gpu: waiting for the graphics card | 5.7 (6.1) | 8.0 to 8.3 (9.0) |
| vello_gpu: the whole frame | 8.6 (40) | 8.6 to 9.6 (44) |
| **Skia Ganesh**, Intel card: display list into canvas calls | 0.5 (7.4) | 0.2 (3.4) |
| Ganesh: flush and submit, on the processor | 0.4 (21, and 90 with Mesa's shader cache empty) | 0.1 (9.7) |
| Ganesh: waiting for the graphics card | 2.2 (2.8) | 0.6 (0.8) |
| Ganesh: the whole frame | 3.3 (31) | 0.9 (14) |
| **Skia Graphite**, Intel card: the whole frame | 5.6 (189) | 3.2 (19) |
| Graphite: waiting for the graphics card | 3.7 | 2.3 |
| **vello_gpu on lavapipe**: the whole frame | 10.4 (96) | 7.2 (77) |
| **Skia Ganesh on lavapipe**: the whole frame | 8.8 (713) | 1.9 (22) |

The 95th of 100 was within a millisecond of the median on every line but vello_gpu's scene, which reached 4.2 to
5.1 ms at 1200 by 900. The numbers are of the third run; two earlier runs agreed within a tenth.

**Where vello_gpu's time goes.** On the processor it needs 2.9 ms at 1200 by 900 and about 1 ms for the iPhone's
frame, which agrees with the diagnosis on #265 (1.4 ms for two lists). The rest is the graphics card, and it is
filling pixels, not text:

| vello_gpu on the Intel card, waiting for the graphics card | 1200 by 900 | 1179 by 2556 |
|---|---|---|
| An empty display list | 0.11 | 0.11 |
| The frame's first item alone, the opaque paper over the whole app area | 2.2 | 5.7 |
| The whole frame | 5.7 | 8.0 to 8.3 |

- One opaque rectangle over the whole surface costs vello_gpu 5.7 ms of the card's time at the iPhone's size. Skia
  drew the whole iPhone frame, that rectangle included, in 0.6 ms, and one see-through fill of the whole surface in
  1.7 ms. vello_gpu's cost is per pixel covered and was the same with 812 glyphs or none.
- This explains the diagnosis's 18 ms for two full-screen surfaces: 8.6 and 9.7 ms were this, twice.
- The off-screen surface of `GraphicsCardRenderer` copies every frame into a buffer to be read back
  (`GraphicsCardSurface::off_screen` calls `keep_frames_readable`). The scratch copy turned that off, and the times
  above are without it, yet they match the diagnosis's, so the copy was not what it measured.

**What was not measured.**

- Anything on the Mac or the iPhone. The Intel UHD 630 is an old desktop card that fills pixels slowly; an
  iPhone's card is built differently, and vello_gpu's per-pixel cost may be far smaller there, or not. On the Mac,
  ADR 0010 records a vello_gpu frame of 5.2 ms at 2400 by 1740, which is not slow.
- Presenting to a window or a layer with Skia: every number here is off-screen.
- A cold open of the real program with Skia.
- vello_cpu with worker threads: ADR 0010 measured 3.6 ms with four for a screen of text at 1200 by 900.
- Emoji, and frames with the toolbar's blurs and fades in motion.
- Memory. Skia's caches for the graphics card have budgets that can be set; none was read.
- One unexplained result: in an earlier arrangement of the program, 492 see-through fills were drawn onto the
  Ganesh surface before the 60 frames, and the pixels read back after the frames were the fills, not the frame.
  With the fills on a surface of their own, the frame read back right, as the table in section 5 shows. It was not
  run down.

## 7. What Skia offers a compositor

Measured on the same two frames, median milliseconds:

| | 1200 by 900 | 1179 by 2556 |
|---|---|---|
| Recording the display list into an `SkPicture` | 0.28 (357 operations, 36 kB) | 0.06 (78 operations, 8 kB) |
| The picture replayed at an offset, on the processor | 1.8 | 1.6 |
| The picture replayed at an offset, Ganesh: calls, flush, waiting | 0.2, 0.3, 1.4 | 0.1, 0.3, 1.6 |
| Two kept surfaces drawn into a third at offsets, on the processor | 1.0 | 4.2 |
| The same, Ganesh, kept as textures: calls, flush, waiting | 0.03, 0.18, 1.1 | 0.05, 0.31, 3.1 |
| The same, Graphite: waiting | 1.6 to 1.9 | 4.2 to 4.8 |

- **`SkPicture`** is a kept list of drawing calls, replayed under any transform with `Canvas::draw_picture`. It
  saves building the calls, 0.3 ms here, and nothing on the graphics card: a replay draws every glyph and shape
  again. It is what `DisplayList` already is, kept.
- **A surface drawn into another.** A surface on the graphics card gives its content as an image with
  `Surface::image_snapshot` (Graphite: `graphite::surfaces::as_image`), which copies nothing while the surface is
  not drawn on again, and `Canvas::draw_image` draws it at any offset, whole pixels or parts of one, at the same
  cost. Composing two full-screen textures over a cleared surface cost 0.4 ms on the processor and 3.1 ms of this
  card's time at the iPhone's size: about 1.5 ms for each full-screen layer, close to the 1.7 ms of one see-through
  fill. That is the card's price for touching every pixel of a layer, and no renderer gets under it.
- Skia has no compositor, tiles or layer tree for a client: Chrome builds its own on top of these two calls. What
  it offers is that the two calls are cheap and already there.
- **vello_gpu's equal was not measured.** It can draw a texture it rendered into a later scene
  (`ImageSource::external_texture`, read from its source in the diagnosis). Whether that costs it as much for each
  pixel as its opaque fill does, 5.7 ms for a layer, is the number that decides whether vello_gpu can be the
  compositor. A composing pass of our own on wgpu, one textured rectangle for each frame layer, would cost what
  Skia's does.

## 8. Risks

- **Build time.** 16 s cold on Linux and about 6 s for each Apple target, once for each `target` folder, which
  `tools/warm-worktree.sh` then copies. It would replace wgpu, naga and vello_gpu in the 186 s cold release
  build of 251 crates that `docs/machines.md` records; their share of it was not measured. CI and `livetree task verify` would download a 5 to 23 MB file
  from GitHub's releases on a cold build, and fail without the network unless the files are kept nearby
  (`SKIA_BINARIES_URL`).
- **Binary size.** `libskia.a` is 23 MB for Linux and 12.8 MB for each Apple target, and the linker keeps what is
  used: the scratch program with Ganesh on Vulkan, text and paths was 5.9 MB, 4.6 MB stripped, and with Ganesh on
  Metal for iOS 3.1 MB. The apps are 14.1 MB for Apple and 22.7 MB for Linux today, with wgpu and vello_gpu in
  them. The owner does not mind the size.
- **Licence.** rust-skia is MIT. Skia is BSD 3-clause, and the binary ships `LICENSE_SKIA` beside it: its notice
  must go with the app. FreeType, libpng and the rest inside Skia have permissive licences of their own.
- **How often rust-skia breaks.** It follows Skia's milestones: 14 releases from 0.89.1 in October 2025 to 0.157.0 on
  3 November 2026, and binaries for 0.158 are published already. Its version is below 1.0, and Skia's own release
  notes for each milestone list removed and renamed calls (`RELEASE_NOTES.md`: flushing's result type changed in
  this one). The gradient call the scratch adapter used is already marked deprecated. The architecture's rule
  answers this as it does for vello: an exact version, one wrapping crate, an upgrade as its own ticket. The crate
  lists one author, who makes its releases, and the binaries come from that project's GitHub releases.
- **The architecture's rules** (`docs/architecture.md`, "Libraries" and rule 3). A heavy library is seen by one
  adapter crate, which fits: `drawing-skia` beside or in place of `drawing-vello`. But ash or Metal's objc2
  bindings would enter that crate, where today "only where it makes a surface does it hold what one platform's
  graphics library alone allows". It adds C++ code we cannot read as easily as Rust, `unsafe` at every device and
  surface hand-over, and a second linker's worth of trouble on each new platform. ADR 0010 would be replaced, and
  `docs/design/drawing-on-linux.md` and the host contract's "Who turns a display list into pixels" rewritten.
- **Text differs by platform** (section 4) and **the tests' stand-in weakens** (section 5). These are the two that
  touch what the app is, not only how it is built.

## 9. Recommendation

**Stay on vello for now, and do not start a move to Skia before the iPhone is measured.** In order:

1. **Measure the iPhone** (ticket 4 of the diagnosis's plan). What this report found is that vello_gpu's cost is
   the graphics card's time for each pixel it fills, on an old Intel card. If an iPhone shows the same, 8 ms for a
   full-screen surface leaves nothing of a 120 Hz refresh, for scrolling and typing as well as the pan. If it does
   not, vello is fast enough and the rest of this list is about layers only.
2. **Write the compositor's composing pass ourselves on wgpu**: one textured rectangle for each frame layer. Frame
   layers need it under any renderer, it is small, and it takes drawing out of a pan whatever the renderer costs.
   Measure vello_gpu's `external_texture` beside it before choosing, since that is the one number missing here.
3. **If content must then be drawn faster, try a renderer of our own on wgpu before Skia.** The display list is
   small: rectangles, rounded rectangles, glyphs, two fades, a shadow, a few strokes, clips and opacity. Skia was
   fast here because it draws these as a few rectangles and atlas cells and touches each pixel once, which a
   renderer of that shape on wgpu also does, as GPUI's does. Glyphs and strokes would still be rasterised on the
   processor by the code vello_cpu shares, into an atlas, so glyph pixels stay the same on every platform and in
   the tests, which is ADR 0010's reason and the thing Skia cannot keep. The hosts, wgpu, the surfaces and the
   presenting inside the transaction stay as they are, and it is the same code as the composing pass of step 2.
   Its cost is that it is ours to write and to get right, and it was not measured: this is a judgement, not a
   result.
4. **Keep Skia as the proven second choice.** If our own renderer overruns or draws badly, Skia with Ganesh is
   known to work, to be downloaded and linked on every target, and to be about three to ten times faster than
   vello_gpu on this machine. Its price is known too: text drawn by a different library on Apple than in the tests, about 81
   stored images made again, a looser frame comparison, Vulkan and Metal code of our own in three hosts, and
   compiled pipelines that skia-safe cannot yet keep between launches.

**Why not Skia now**, given that it measured best: none of its speed has been shown to matter on the devices the
owner uses, the Mac's vello_gpu frame is already 5.2 ms, and the move's costs fall on the parts ADRs 0005 and 0010
exist to protect, the same text everywhere and tests that see the app's pixels.

**Unknown until the iPhone is measured:**

- Whether vello_gpu's per-pixel cost on the graphics card shows there at all.
- What Skia's Metal backend costs there, and whether its first-use pipeline compiles show as dropped frames.
- Whether presenting two or more full-screen layers, the diagnosis's fault 1, is slow in itself, which no renderer
  changes and only composing into one layer does.

## To repeat it

Everything ran from the worktree through `livetree task --heavy -- sh -c 'cd /var/tmp/notebook-rust/skia-research/...'`.

- `skia-link/`: a package with `skia-safe = "=0.157.0"` and features `vulkan` (`ganesh` and `vulkan`) and `metal`
  (`ganesh` and `metal`); its `main` draws a rectangle on Skia's processor target and, never reached at run time,
  makes a Ganesh context so the graphics card code is linked. `cargo build --release --features vulkan -vv` for
  Linux. For Apple, the variables of `tools/build-apple-linux.sh` (`SDKROOT`, `CC_<target>=clang`,
  `AR_<target>=llvm-ar`, `CARGO_TARGET_<TARGET>_LINKER` as `rust-lld`, `-C linker-flavor=ld64.lld` and
  `-platform_version`), with `--features metal --target aarch64-apple-ios` or `aarch64-apple-darwin`.
- `frame-timing/`: a workspace whose program depends by path on `drawing`, `geometry`, `host-contract`,
  `host-test`, `notebook-app` and `notebook-store-sqlite`, on a copy of `crates/drawing-vello` with its feature
  `vulkan`, and on skia-safe with `vulkan` and one of `ganesh` or `graphite`, and ash 0.38. The copy of
  `drawing-vello` records, in `GraphicsCardRenderer::draw_frame`, the time after `draw_display_list`, after
  `render`, after `submit` and after `device.poll(wgpu::PollType::wait_indefinitely())`, and its off-screen surface
  keeps no frame readable. The program opens `NotebookApp` on `TestHost` with `linux_desktop_state(1200 by 900)`
  and with `ios_state(393 by 852)` at scale 3 covered 59 at the top and 34 at the bottom, as the diagnosis's
  `measure_strip_pan.rs` does, turns the wheel back 9 lines or pans a finger down 350 three times, and takes the
  last frame. Its Skia adapter maps each `DisplayItem` to one or two canvas calls: `draw_rect`, a linear gradient
  shader, `draw_rrect`, a blur mask filter inside `clip_rrect` with `ClipOp::Difference` for the shadow,
  `draw_glyphs_at` with a font from `FontMgr::custom_empty().new_from_data`, sub-pixel placed, anti-aliased and
  slightly hinted, a stroked `draw_path`, `clip_rrect`, `save_layer_alpha` and a scale about a point. The Vulkan
  device is ash's, chosen by name (`Intel` or `llvmpipe`), with no extensions.
- `frame-timing large.sqlite out` prints every line of sections 5 to 7; `TIMING_BASELINES=1` adds the empty list
  and the first item alone; `TIMING_DEVICE=llvmpipe` and the argument `vello_gpu_software` use the software driver;
  `--no-default-features --features graphite` builds the Graphite program.
