# Renderer and cold open on Linux: verdict

The verdict of Phase 0's renderer experiment (issue #6), measured on 19 November 2026 on the Linux machine. The
question: from process start to the first presented frame, where does the time go for each of three renderers? The
three are classic vello on the graphics card, vello_gpu (vello's newer and simpler graphics card renderer), and
vello_cpu presenting into the window. The experiment's code was thrown away. This report records what it found, and
the commands and versions needed to repeat it.

## Verdict

- **The apps draw with vello_cpu.** It presents the first frame in a median of **34 ms** under Xvfb and **35 ms** on
  GNOME Shell. The fastest graphics card renderer, vello_gpu, needs **104 to 178 ms** for a later launch and **287
  to 452 ms** for the first launch. vello_cpu has no first launch: with no shaders to compile, the first launch costs
  the same as every other.
- **The tests draw with vello_cpu too.** It runs with no graphics card and no driver, so a test's frame is made of
  the same pixels the app presents. Under Xvfb, the graphics card renderers fall back to the software driver
  lavapipe, which is 5 to 140 times slower to the first frame.
- **vello_cpu also keeps up after the first frame on this machine.** With four worker threads, a full redraw of the
  screen of text takes **3.6 ms** at 1200 × 900 and **9.3 ms** at twice the density. vello_gpu on the Intel UHD 630
  takes **9.7 ms** and **15.5 ms**. What this does not show is a 4K screen or a 120 Hz one. The section "Risks of the
  choice" covers them.
- **Classic vello is ruled out.** Its first launch takes **0.9 s** on the real graphics card and **4.7 s** on the
  software driver. A later launch still takes 162 ms, because its first frame makes the kernel allocate 90 ms of
  graphics memory.
- **Proposed cold open budget for Linux:** **60 ms** from process start to the first presented frame, as the median
  of 10 later launches under Xvfb. After a reboot, when the program and its libraries are not yet in memory,
  **120 ms**. See "A cold open budget for Linux".

The choice is recorded in `docs/adr/0010-draw-on-the-graphics-card.md`.

## Versions

| What | Version |
|---|---|
| Machine | Intel Core i5-10400T (6 cores, 12 threads), Intel UHD Graphics 630 (Comet Lake GT2), 15 GB of memory |
| System | Ubuntu 26.04.1 LTS, kernel 7.0.0-43-generic |
| Rust | rustc 1.99.0 (b940084d7 2026-09-28), release build with `debug = 1`, then stripped |
| vello | 0.12.0, `RendererOptions { antialiasing_support: AaSupport::area_only(), num_init_threads: None, .. }` |
| vello_gpu | 0.4.0, default features |
| vello_cpu | 0.4.0, features `multithreading` (on top of the defaults `std`, `png`, `text`, `u8_pipeline`) |
| vello_common | 0.4.0 |
| glifo | 0.5.0 (glyph runs for vello_gpu and vello_cpu) |
| wgpu | 30.0.2 (wgpu-hal and naga 30.0.2), Vulkan backend |
| winit | 0.31.0-beta.4, `default-features = false, features = ["x11", "wayland", "wayland-dlopen"]`, plus `wayland-csd-adwaita` or `wayland-csd-adwaita-notitle` |
| softbuffer | 0.4.8 (presents vello_cpu's pixels) |
| parley | 0.13.0, `default-features = false, features = ["std"]` (fontique 0.13.0, skrifa 0.49.0) |
| Font | Noto Sans Regular (512 KB), compiled in with `include_bytes!` and registered without a system scan |
| Mesa | 26.0.8-1ubuntu0.3: `anv` for the Intel card, `lavapipe` (LLVM 21.1.8) as the software driver |
| Xvfb | 21.1.22-1ubuntu1.3 |
| GNOME Shell | 50.1, run as `gnome-shell --wayland --headless --no-x11 --virtual-monitor 1920x1080` |
| libxkbcommon | 1.13.1 |

## What was measured

One program, run once per launch, opens a 1200 × 900 window and draws one screen of laid-out text: ten paragraphs
of 17 px Noto Sans on a 1.5 line height, 3,740 glyphs, black on white. It does every step on the main thread, in
order, and records the time of each step on `CLOCK_MONOTONIC` and the process's processor time beside it. The runner
reads the clock just before it starts the process and passes the value in, so "start to main" includes `exec`,
loading the libraries and Rust's start-up.

"Presented" means the frame has been handed to the window system: `Queue::present` for wgpu and
`Buffer::present` for softbuffer. For the graphics card renderers, the program then waits for the card to finish.
That wait was under 3 ms except for classic vello on the Intel card (62 to 74 ms), and it is not counted.

The steps:

| Step | What it covers |
|---|---|
| start to main | From just before the process starts to the first line of `main` |
| event loop | `EventLoop::new()`: the connection to the window system |
| window | `create_window` until it returns |
| fonts and layout | Registering the font from memory, and laying out and breaking every paragraph |
| graphics instance, adapter and surface, device | wgpu's `Instance`, `create_surface`, `request_adapter` and `request_device`. For vello_cpu, softbuffer's context and surface. |
| surface set-up | Configuring the surface, and loading the wgpu pipeline cache from a file |
| renderer | Creating the renderer. For the graphics card, this compiles every shader. |
| scene | Turning the glyph runs into the renderer's scene |
| draw | Drawing and submitting. For vello_cpu, rasterising and copying into the window's buffer. |
| present | Handing the frame to the window system |

Three kinds of launch:

- **First launch**: the Mesa shader cache and the wgpu pipeline cache are deleted first. This is the launch after an
  install or after a driver update. For vello_cpu, which has no caches, it is the same as a later launch.
- **Later launch**: both caches are filled by an earlier launch. The program and its libraries are in memory.
- **Later launch after a reboot**: caches filled, but the kernel's page cache is dropped first
  (`echo 3 > /proc/sys/vm/drop_caches`), so the program and every library is read from disk again.

Two places to present:

- **Xvfb with the software driver**: an X server with no screen, and lavapipe as the Vulkan driver. This is where
  the speed checks will run.
- **The real graphics card**: the Intel UHD 630 through `anv`, presenting to a headless GNOME Shell on Wayland. The
  owner's own screen was asleep, and LiveTree does not wake a display, so the compositor ran on a virtual monitor.
  The app's side of presenting is the same: the frame goes to the compositor through Vulkan's Wayland path.

Each first launch was repeated 5 times (3 for the variant without a window title), each later launch 10 times, and
each launch after a reboot 3 times, after one discarded warm-up launch. The runner waited 1.5 s before every launch:
started back to back, a launch under Xvfb waits 10 to 30 ms for the X server to finish with the one before. Every
measured run held a LiveTree quiet lease, so no other agent's build ran at the same time.

## Results

Medians in milliseconds. The total is the time at which the frame was presented, with the fastest and slowest run
in brackets. "–" means the renderer has no such step.

### Xvfb with the software driver (lavapipe)

| Renderer | Launch | Start to main | Event loop | Window | Fonts and layout | Instance | Adapter and surface | Device | Surface set-up | Renderer | Scene | Draw | Present | **Total** |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| vello_cpu | first | 5.1 | 13.1 | 0.4 | 1.1 | – | 0.3 | – | 0.0 | 1.5 | 8.5 | 3.4 | 0.0 | **33** (33–57) |
| vello_cpu | later | 5.0 | 13.4 | 0.4 | 1.2 | – | 0.3 | – | 0.0 | 1.6 | 8.6 | 3.5 | 0.0 | **34** (32–60) |
| vello_cpu | after reboot | 40.4 | 18.9 | 0.4 | 1.1 | – | 0.3 | – | 0.0 | 1.7 | 8.6 | 3.6 | 0.0 | **74** (68–78) |
| vello_gpu | first | 5.1 | 12.9 | 0.4 | 1.1 | 10.3 | 1.2 | 32.9 | 0.5 | 109.4 | 8.5 | 0.7 | 269.5 | **452** (448–577) |
| vello_gpu | later | 5.0 | 12.8 | 0.4 | 1.1 | 10.3 | 1.1 | 14.8 | 0.5 | 105.5 | 8.5 | 0.7 | 16.6 | **178** (172–204) |
| vello_gpu | after reboot | 32.9 | 19.7 | 0.4 | 1.1 | 32.5 | 1.5 | 30.3 | 0.6 | 108.5 | 8.8 | 0.7 | 23.0 | **260** (248–274) |
| vello | first | 4.8 | 13.1 | 0.4 | 1.2 | 10.9 | 1.1 | 33.4 | 0.7 | 103.3 | 0.0 | 4,511 | 0.1 | **4,682** (4,631–4,752) |
| vello | later | 5.5 | 13.8 | 0.4 | 1.2 | 10.6 | 1.1 | 14.8 | 0.5 | 90.8 | 0.1 | 114.0 | 0.1 | **256** (242–294) |
| vello | after reboot | 38.4 | 21.7 | 0.4 | 1.1 | 32.8 | 1.5 | 30.6 | 0.8 | 88.2 | 0.1 | 125.3 | 0.1 | **349** (322–354) |

### The Intel UHD 630, on GNOME Shell with winit's default window title

| Renderer | Launch | Start to main | Event loop | Window | Fonts and layout | Instance | Adapter and surface | Device | Surface set-up | Renderer | Scene | Draw | Present | **Total** |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| vello_cpu | first | 5.4 | 2.2 | 24.6 | 1.3 | – | 0.5 | – | 0.0 | 1.7 | 9.3 | 3.5 | 0.0 | **49** (44–90) |
| vello_cpu | later | 5.2 | 1.1 | 20.5 | 1.3 | – | 0.5 | – | 0.0 | 1.7 | 9.6 | 3.9 | 0.0 | **44** (39–91) |
| vello_cpu | after reboot | 20.7 | 3.8 | 41.0 | 1.2 | – | 0.5 | – | 0.0 | 1.6 | 9.1 | 3.8 | 0.0 | **79** (76–106) |
| vello_gpu | first | 5.6 | 1.2 | 21.6 | 1.3 | 4.3 | 3.4 | 26.2 | 2.5 | 185.8 | 8.6 | 31.9 | 0.6 | **291** (289–345) |
| vello_gpu | later | 5.2 | 1.2 | 22.5 | 1.2 | 4.2 | 3.2 | 19.2 | 3.2 | 14.0 | 8.8 | 31.3 | 1.1 | **117** (110–180) |
| vello_gpu | after reboot | 39.6 | 4.1 | 42.6 | 1.3 | 18.0 | 5.2 | 19.3 | 4.6 | 14.0 | 8.8 | 31.0 | 1.1 | **190** (174–196) |
| vello | first | 5.4 | 1.0 | 24.1 | 1.2 | 4.4 | 3.4 | 26.0 | 2.5 | 752.8 | 0.1 | 91.3 | 0.9 | **919** (902–955) |
| vello | later | 5.5 | 1.2 | 21.1 | 1.3 | 4.3 | 3.3 | 19.2 | 3.8 | 8.8 | 0.0 | 92.8 | 1.0 | **162** (161–168) |
| vello | after reboot | 32.7 | 3.9 | 45.1 | 1.2 | 19.1 | 5.7 | 20.0 | 5.0 | 9.5 | 0.0 | 93.3 | 0.8 | **238** (218–242) |

### The Intel UHD 630, on GNOME Shell with `wayland-csd-adwaita-notitle`

| Renderer | Launch | Start to main | Event loop | Window | Fonts and layout | Instance | Adapter and surface | Device | Surface set-up | Renderer | Scene | Draw | Present | **Total** |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| vello_cpu | first | 5.1 | 1.2 | 8.7 | 1.4 | – | 0.6 | – | 0.0 | 1.7 | 10.8 | 3.8 | 0.0 | **33** (31–102) |
| vello_cpu | later | 5.0 | 1.1 | 9.3 | 1.3 | – | 0.7 | – | 0.0 | 1.8 | 10.5 | 4.5 | 0.0 | **35** (28–73) |
| vello_cpu | after reboot | 37.5 | 3.8 | 12.3 | 1.3 | – | 0.5 | – | 0.0 | 1.7 | 9.2 | 3.6 | 0.0 | **68** (58–88) |
| vello_gpu | first | 5.5 | 0.8 | 8.1 | 1.5 | 4.7 | 3.4 | 26.8 | 2.8 | 188.7 | 8.8 | 32.5 | 0.6 | **287** (277–302) |
| vello_gpu | later | 5.2 | 1.4 | 9.4 | 1.4 | 4.4 | 3.2 | 19.0 | 4.0 | 13.8 | 8.8 | 31.1 | 1.1 | **104** (101–147) |
| vello_gpu | after reboot | 34.5 | 3.5 | 11.0 | 1.3 | 20.4 | 6.9 | 19.0 | 4.0 | 14.7 | 8.8 | 32.2 | 1.1 | **155** (149–188) |

### After the first frame

The same screen drawn 20 more times in a running program, median of three launches of 20 frames each, on the
Intel machine. For vello_cpu this covers the scene, rasterising and the copy into a window-sized buffer. For
vello_gpu it covers the scene, drawing and submitting, and waiting for the card to finish, into a texture off the
screen. Neither caches glyphs between frames. Twice the density is a 2400 × 1800 frame drawn at a scale of 2.

| Renderer | 1200 × 900 | 2400 × 1800 |
|---|---|---|
| vello_cpu, one thread | 9.1 ms | 16.5 ms |
| vello_cpu, four worker threads | 3.6 ms | 9.3 ms |
| vello_gpu on the UHD 630 | 9.7 ms | 15.5 ms |

The worker threads also shorten the cold open: under Xvfb, a launch with four threads presented after a median of
**30 ms**, against 33 ms with one.

## Where the time goes

**Shaders, on the graphics card.** Creating a renderer compiles every shader it has.

- vello_gpu needs 186 ms on the first launch on the Intel card, and 14 ms once the caches are filled.
- Classic vello needs 753 ms on the first launch, and 9 ms afterwards. It compiles on several threads, so it burns
  1.5 s of processor time in those 753 ms.
- On lavapipe, the caches barely help, because LLVM compiles each shader into machine code on every launch. A
  profile of a later launch spends 49% of its samples in `libLLVM` for vello_gpu and 81% for classic vello.
- Classic vello's first launch on lavapipe spends 4.5 s more inside its first draw. That is where lavapipe compiles
  its compute shaders.
- naga, which translates the shaders from WGSL, took under 1% of the samples. Caching its output would not help.

**Both caches matter, and Mesa's matters most.** The wgpu pipeline cache works only on Vulkan. On `anv` it holds
123 KB for vello_gpu and 641 KB for classic vello. On lavapipe it holds 96 bytes, so there Mesa's own cache does all
the work. Mesa keeps its cache under `~/.cache/mesa_shader_cache` unless `MESA_SHADER_CACHE_DIR` says otherwise. The
first launch after a driver update compiles everything again.

**Graphics memory, on the first draw.** On the Intel card, vello_gpu's first submit spends **31 ms** and classic
vello's **93 ms**. Nearly all of it is processor time in one `DRM_IOCTL_I915_GEM_EXECBUFFER2` call. A profile puts
67% (vello_gpu) and 78% (classic vello) of the whole launch's samples in the kernel, mostly allocating and clearing
the pages behind new graphics buffers (`shmem_get_folio_gfp`, `kernel_init_pages`). The i915 driver allocates that
memory the first time the card uses a buffer. Every launch pays it, because it does not depend on any cache.
Shrinking vello_gpu's glyph atlas from 4096 to 1024 pixels made no difference that stood out from the noise.

**The device.** `request_device` takes 15 to 33 ms on every launch, before any shader is compiled.

**What every renderer pays.**

- **Start to main** is about 5 ms with the program in memory. After a reboot it is 20 to 40 ms, spent reading the
  16 MB program, which holds all three renderers, and its libraries from disk.
- **The event loop on X11** costs 13 ms, nearly all of it processor time. A profile shows it parsing the compose
  tables for the locale twice: once in `xkb_compose_table_new_from_locale`, and once in Xlib's own input method
  (`_XimLocalOpenIM`, `XStringToKeysym`). On Wayland the event loop costs about 1 ms.
- **The window on Wayland** costs 21 to 25 ms with winit's default decorations. GNOME Shell does not draw window
  decorations for an app, so winit draws its own through `sctk-adwaita`. To draw the title, `sctk-adwaita` loads
  fontconfig and scans the system's fonts. With `wayland-csd-adwaita-notitle`, the window costs 8 to 9 ms. That is
  the round trips to the compositor until the window is configured.
- **Layout** is about 1.2 ms for the screen, after 0.05 ms to register the font. That matches the font experiment
  (`docs/research/fonts-without-system-scan.md`).
- **The scene** is 8.5 to 10 ms for vello_cpu and vello_gpu, nearly all of it preparing glyph outlines with hinting,
  with no glyph cache. Classic vello records its scene in 0.1 ms and does that work inside its draw.
- **vello_cpu's draw** is about 1 ms to rasterise. Another 2.5 ms swaps red and blue into softbuffer's `0RGB`
  format, and a few tenths of a millisecond is softbuffer handing out its buffer.

## A cold open budget for Linux

The budget table then in `docs/architecture.md`, now `xtask/src/speed_budgets.rs`, was provisional until the last ticket of Phase 0 measures the walking
skeleton. This report proposes the numbers that ticket should start from:

| What | Proposed budget | Measured here |
|---|---|---|
| Cold open on Linux, a later launch: median of 10 under Xvfb, from process start to the first presented frame | **60 ms** | 34 ms (one thread), 30 ms (four threads) |
| Cold open on Linux after a reboot, with the page cache dropped | **120 ms** | 74 ms |

- The 26 ms between 34 and 60 is room for what the skeleton adds: opening the library file and reading one screen
  of blocks, which the architecture runs on the storage thread at the same time as the window opens, and laying out
  real blocks.
- With vello_gpu the same budget would have to be about 200 ms under Xvfb (178 ms measured) and about 450 ms for a
  first launch. The current provisional 150 ms would be met by vello_cpu everywhere and by no graphics card renderer
  under Xvfb.
- The budget is for Xvfb, where the checks run. On the real Wayland desktop the window takes about 9 ms where Xvfb's
  event loop takes 13 ms, so the totals are about the same.

## Risks of the choice

- **Large and fast screens are not measured.** A full redraw at 2400 × 1800 takes 9.3 ms with four threads. A 4K
  screen has about twice those pixels, which projects to about 18 ms, more than a 60 Hz frame. The ways out, in
  order of cost: cache glyph outlines between frames (the scene is most of today's frame), redraw only what
  changed, then add vello_gpu as a renderer on the graphics card behind the same display list. That last way is a
  row in `docs/not-yet.md`.
- **Presenting copies the frame.** softbuffer hands the compositor a shared-memory buffer, and the compositor uploads
  it to the graphics card. At 1200 × 900 the app's side of that is under 1 ms. At 4K and 120 Hz it is about 4 GB of
  copying a second.
- **Battery use** was not measured.
- **Apple platforms are not measured.** The iOS prototype drew with classic vello (`docs/research/prototype.md`):
  about 406 ms for a warm cold open on the simulator, and 1.7 to 2.2 s on the first launch after an install. Drawing
  on the processor there means presenting a pixel buffer through Core Animation. It avoids the shader compilation,
  but how well it keeps up at 120 Hz on a large screen is unknown.

## What the host should know

These findings are for the host contract (`docs/design/host-contract.md`, issue #11) and the host itself:

- **A frame is pixels.** With vello_cpu, the host receives a buffer of premultiplied RGBA8 pixels and presents it.
  It needs no graphics device. softbuffer wants `0RGB` in a `u32`, so red and blue are swapped on the way.
- **Turn off winit's window title on Wayland.** The default `wayland-csd-adwaita` feature scans the system's fonts
  through fontconfig, against the architecture's launch rule, and costs 12 ms. Use `default-features = false` with
  `wayland-csd-adwaita-notitle`. The window still has decorations, without a title.
- **X11 pays 13 ms in `EventLoop::new`** for compose tables. Nothing in winit's interface turns it off.
- **vello_cpu's worker threads** come from its `multithreading` feature (rayon). They live inside `drawing-cpu` and
  do not change the two threads of ADR 0008 that the app's own code runs on.

## Steps to repeat

The code lived in `/var/tmp/notebook-rust/ticket-6/coldopen` (a git repository of its own, never pushed) and is
not kept. To repeat it:

1. Make a binary crate with the dependencies and versions above, and Noto Sans Regular from
   `/usr/share/fonts/truetype/noto/` beside it.
2. In `ApplicationHandler::can_create_surfaces`, create the window, lay out paragraphs with parley until they fill
   900 px, then follow one of three paths:
   - **vello**: create a wgpu device, `vello::Renderer::new`, `render_to_texture` into an `Rgba8Unorm` storage
     texture, then copy it to the surface with `wgpu::util::TextureBlitter`.
   - **vello_gpu**: create a wgpu device, `vello_gpu::Renderer::new_with` (passing the pipeline cache through
     `RenderSettings::with_pipeline_cache`), and `render` straight into the surface texture.
   - **vello_cpu**: create a softbuffer surface, `RenderContext::new_with`, `glyph_run(..).fill_glyphs(..)`, and
     `render` into a `Pixmap`, then copy into the softbuffer buffer.

   Print the time of each step, and exit.
3. Build with `livetree task --heavy -- cargo build --release`, then `strip` the binary.
4. Software driver: `Xvfb :96 -screen 0 1920x1080x24 -nolisten tcp &`, then run with `DISPLAY=:96` and
   `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`.
5. Real graphics card: start a compositor with its own runtime folder:

   ```sh
   XDG_RUNTIME_DIR=/var/tmp/x/xdg dbus-run-session -- \
     gnome-shell --wayland --headless --no-x11 --virtual-monitor 1920x1080 --wayland-display nb-ticket6
   ```

   Then run with `XDG_RUNTIME_DIR` set to that folder, `WAYLAND_DISPLAY=nb-ticket6` and
   `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/intel_icd.json`. Give `XDG_RUNTIME_DIR` only to the measured program:
   the `livetree` command finds its daemon through it.
6. Run each launch inside `livetree task`, with `livetree quiet acquire --pid <pid>` held only around the measured
   runs. Point `MESA_SHADER_CACHE_DIR` at a folder of the experiment's own, and delete that folder and the pipeline
   cache file before each first launch. Drop the page cache with `sudo sh -c 'echo 3 > /proc/sys/vm/drop_caches'`
   before each launch after a reboot. Wait 1.5 s before each launch.
7. Profiles: `sudo perf record -F 4000 -g -- sudo -u $USER env ... ./coldopen --renderer gpu`, then
   `perf report --sort dso,sym`. The kernel call was found with `strace -f -T`.
