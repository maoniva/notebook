# Drawing on the graphics card on Linux

How the Linux host draws its frames on the graphics card with Skia, what it does where no graphics card can present,
and how each task that runs the real program runs. It was ticket #79's design for the renderer before Skia (ADR 0010),
and is ticket #300's for Skia (Phase 3.1); it applies ADR 0020 to the Linux host, and ADR 0010's presenting stands.
`docs/design/host-contract.md`, "Who turns a display list into pixels", holds the seam.

## A swapchain of our own

- **One renderer, one swapchain.** The Linux host draws every frame with `drawing-skia`'s graphics card target,
  `GraphicsCardRenderer`, Skia's Ganesh engine on Vulkan, behind `drawing::FrameRenderer`, onto a
  `GraphicsCardSurface` that holds a swapchain made from its winit window. `drawing-skia`'s feature `vulkan` builds
  Skia's Vulkan files and the Vulkan code, and `host-linux` turns it on for Linux. The Vulkan code is `drawing-skia`'s
  own, through `ash`: the instance, the window's surface, the choice of card, the device and its one queue, the
  swapchain, each of its images held as a Skia surface, presenting, and the swapchain made again. Its `unsafe`, at
  each hand-over to the device, is in `crates/drawing-skia/src/vulkan/`, which `layers.toml` lists.
- **X11 and Wayland the same way.** `GraphicsCardRenderer::surface_on_window` takes the window as a raw window and
  display handle and makes the Vulkan surface of the kind the handles name: an Xlib or XCB surface on X11, a Wayland
  surface on Wayland, each only when the Vulkan loader offers that surface's extension. The swapchain keeps the
  window alive as long as the surface. winit picks Wayland when `WAYLAND_DISPLAY` is set, and X11 otherwise.
- **Made ready before the window.** On Vulkan the instance needs no window, so `RendererPreparation` loads Vulkan and
  makes the instance and the device on a thread of its own from the first line of `host_linux::run`, while winit
  connects to the window system, opens the window and the storage thread reads the first screen. The host waits for
  it once the window is open, makes Skia's context on the device, and asks whether the device's queue can present to
  the window.
- **The choice of card.** The device is the fastest one Vulkan lists that draws, offers a swapchain and Vulkan 1.1: a
  graphics card of its own before one built into the processor's package, and never one whose device type is the
  processor's (`VK_PHYSICAL_DEVICE_TYPE_CPU`), which is the software driver.
- **Colours and presenting.** The swapchain's images are `B8G8R8A8_UNORM`, or `R8G8B8A8_UNORM` where a surface offers
  only that, and Skia draws into them with no colour space, as it draws on the processor. It asks for an opaque
  surface where the surface offers one. Frames are presented with `MAILBOX` where the surface offers it, which never
  tears and never waits for the screen's refresh, and with `FIFO` otherwise, which every Vulkan surface offers. There
  is no transaction to present inside on Linux: a frame is presented as soon as it is drawn, in the redraw winit
  delivers, after `pre_present_notify`, so that on Wayland the compositor's frame callbacks pace the redraws.
- **One frame.** The host acquires the next image, waiting on a fence until the window lets it go, wraps it as a
  Skia surface, draws the display list, flushes it with the image left ready to present, waits until the graphics
  card has drawn it, and presents it. Waiting on the processor keeps the code to one fence and no semaphores; whether
  it costs a frame's time is for the speed budgets of #301 to show.
- **Composed from kept images.** The host sets `LayerGroupDrawing::FromKeptImages` on every renderer it makes, the
  software driver's too, so each frame is composed as `docs/design/frame-layers.md` says. Kept images are textures of
  the one Skia context and live in it, not in the swapchain: a swapchain made again, as for a resized window, keeps
  them, and the resize draws the root again because its covered rectangle changed. They go with the context: when the
  graphics card is lost or given up for the software driver, the host has the renderer let go of every one and give up
  its context (`GraphicsCardRenderer::give_up_the_graphics_card`) before it makes the next, and a frame Skia could not
  draw or flush lets go of them all, since their own drawing may not have run. `graphics-card-pixels` checks both, the
  swapchain on a Vulkan surface that presents to no window, and `window-place` checks the real window's resize.
- **What it did with them** is in the frame log, after each frame presented: `frame <n> kept images: drawn_again=
  drawn_ahead= only_composed= bytes_kept=`, counted over all the frame's stretches (`drawing::KeptImageCounts`).
  A frame drawn but not presented has no such line, only `frame not presented`, and the frame drawn in its place counts
  the images the first drew as only composed.
- **The size of a frame.** The swapchain is made for the size the host asks, or the window's own where its window
  system sets it, as X11 does; it is made again before the next frame when the host asks another size. On a resize in
  steps every frame is drawn for the size the swapchain was last made at.
- **A frame that does not reach the window** (no image from the swapchain: `OutOfDate`, `SurfaceLost`) writes
  `frame not presented: ... reason=...` to the frame log, and the host asks for a redraw. The swapchain is made again
  once at once and the image asked for again; a surface that was lost is made again from the window first. A frame
  that fails after its image was acquired (Skia cannot wrap, read back or flush it) marks the swapchain to be made
  again before the next, which gives the image back, so a failure that repeats never runs out of images. A surface
  or swapchain that cannot be made again is left out, and the next frame tries again, after `SurfaceLost` when the
  surface was lost meanwhile; no Vulkan call is made on a surface that is not there. While the window has no area,
  as when it is minimised, no swapchain is made and no frame drawn (`reason=window_has_no_area`), and no redraw is
  asked for until the window's next resize.
- **A graphics card that is lost or refuses every frame.** Vulkan's `ERROR_DEVICE_LOST` from any call of a frame, or
  Skia's context abandoned after a refusal, is `reason=device_lost`, and the 120th frame refused in a row (two seconds
  at 60 Hz) `reason=refused_every_time frames=120`. A swapchain out of date or a lost surface, as while the window is
  resized, is counted apart, and only its 600th frame in a row (ten seconds) is `reason=refused_every_time
  frames=600`; a window with no area starts both counts again. Neither failure asks for a redraw with the same
  renderer. The host makes the renderer again on the software driver, writing `drawing with the software driver:
  <why>`, and draws the frame again; when the software driver itself stops so, the program stops with the reason.

## With no usable graphics card

- **The software driver.** Where the graphics card cannot present to the window, or there is no graphics card Vulkan
  can use, the host makes the renderer again on the software driver, the device whose type is the processor's, which
  on this machine is Mesa's lavapipe: the same Skia, the same Vulkan code, drawn on the processor by the driver.
  There is no second way to present. It is slow, and it is what the app runs on in a virtual X screen: Xvfb has no
  DRI3, and Mesa's Intel driver needs it to present ("No DRI3 support detected").
- **A pipeline that cannot be kept** in the cache folder, as when the disk is full, has its half-written file
  removed and writes `pipeline not kept: <file> is not written: <why>` to the frame log, after the warm-up step or
  the frame that compiled it; the program draws on.
- **The frame log says which card drew.** `graphics card ready: <times> software_driver=true|false card="..."
  driver="..." device_ms= renderer_ms=`, with the field `software_driver` written by `FrameLog` right after the
  times, which `input-method` reads, for each renderer made, and `drawing with the software driver: <why>` before
  the second one. Every frame after the last of these lines is drawn by the card it names, and each `frame <n>
  presented:` line ends with the same `software_driver=` field. `renderer_ms` is the time
  Skia took to make its context, which compiles no pipeline yet: Skia compiles them at their first use.
- **No software driver either.** The program stops with "the graphics card cannot draw". Drawing on the processor
  in the apps is deferred (`docs/not-yet.md`, the processor renderer as an option for the apps).

## Where compiled pipelines are kept

- **In the app's cache folder, when asked.** `drawing-skia` hands Ganesh a persistent cache of our own, a folder:
  each pipeline Skia compiles is a file named after its key, holding the key's length, the key and the pipeline, and
  `GraphicsCardRenderer::keep_pipelines` writes Vulkan's own pipeline cache there too when Skia compiled something
  since it last did, which the host calls inside each frame's drawing. A file whose key does not match, or that is
  damaged, is not read, and the pipeline is compiled again. The Linux host keeps them in
  `<cache folder>/pipelines/graphics-card/` and, on the software driver, `<cache folder>/pipelines/software-driver/`.
  skia-safe leaves the cache unwrapped, so the object is laid out by hand as the C++ ABI of x86-64 lays it out, and
  pipelines are kept on x86-64 only (rust-skia/rust-skia#1400, `docs/not-yet.md`).
- **A warm-up with the app's views, when asked.** Once the first frame is presented, the host asks the app for its
  views to warm up with (`App::warm_up_display_list`), one a step while the app is idle (`host_shared::WarmUp`),
  and draws each with `FrameRenderer::warm_up`: off the screen, into a texture of the swapchain's colour type at the
  window's size, flushed without waiting for the graphics card. It writes how long each took, how many kept
  pipelines were read and each program Ganesh compiled to the frame log. The warm-up also composes a kept image in each
  way a frame does. The first frame is composed before any of it, so it compiles the programs it composes with itself.
- **Which the program does** is `host_shared::FirstUse`, which `notebook-desktop` takes from `NOTEBOOK_FIRST_USE`
  (`nothing`, `warm-up`, `kept-pipelines` or `both`) and otherwise sets to `warm-up`. Measured by
  `livetree task speed -- first-use-arrangements`, the warm-up alone keeps every frame after the first within two
  refreshes after an install, and the kept pipelines add nothing to it (`docs/speed-measurements.md`, "A first use
  on Linux"): Mesa keeps the machine code it compiled in its own cache, `~/.cache/mesa_shader_cache` (or
  `MESA_SHADER_CACHE_DIR`), so a later launch is already quick, and after an install the kept pipelines are gone too.

## How each task runs

The tests need no graphics card and no driver: `livetree task verify` runs on the processor target only. Every task
that runs the real program runs it on the renderer of the app, the graphics card target, either on the Intel card or
on the software driver, and none names a renderer of its own.

| Task | Where | Renderer, and why |
|---|---|---|
| `test`, `verify` | No screen | Skia's processor target, through the test host and the tests of `drawing-skia`. `host-linux` builds Skia's graphics card target on Linux, so the tests link Skia's Vulkan files, but no test makes a device. |
| `graphics-card-pixels` | No screen | `drawing-skia`'s graphics card target off the screen, on the Intel card and on the software driver, straight through and from kept images, each held to the processor target drawing straight through under the counted pixel rule, which the other rows rely on |
| `screenshot`, `drive`, `clipboard`, `window-place`, `end-to-end` | Xvfb, X11 | The software driver, which the host falls back to because the Intel card cannot present to Xvfb. They check behaviour and frames, not speed. They are the tasks that show the app opens with no usable graphics card. |
| `input-method` | Headless GNOME Shell on the Intel card: X11 through Xwayland, and Wayland | The Intel card. Opening, scrolling, typing and composing on the graphics card on both window systems, and the check that the frame log names the card, not the software driver; then colour emoji in the driven window (`emoji-are-whole-characters`), compared with its stored image under the counted pixel rule: Noto Color Emoji drawn by FreeType on the card in a real window |
| `speed` | Headless GNOME Shell on the Intel card, Wayland | The Intel card, for numbers of the app as a person runs it |

- **Stored images.** `expect frame like` in a driven script and the end-to-end check compare a frame of the
  software driver's with a stored image drawn by Skia's processor target, as the test host draws, under the counted
  pixel rule (`docs/design/scripts.md`, "Stored images"), so the same stored images serve the test host and the real
  program. The end-to-end check stores its images from the real program's frames drawn again on the processor
  (`NOTEBOOK_PROCESSOR_FRAME`), never from the screen.
- **Emoji.** Colour emoji from Noto Color Emoji, drawn by FreeType through Skia, are checked against stored images
  drawn on the processor in three places: `graphics-card-pixels` draws the renderer test's two lines of emoji off
  the screen on the Intel card and on the software driver; `drive` runs `emoji-are-whole-characters` in a window on
  the software driver under Xvfb; and `input-method` runs the same script in a window on the Intel card, on X11 and
  on Wayland. Each compares under the counted pixel rule (`docs/design/scripts.md`, "Stored images").
- **Input under GNOME Shell.** A headless GNOME Shell gives no keyboard focus to a window that `xdotool` presses keys
  at, and Wayland has no `xdotool`. The tasks under it press keys and turn the wheel through Mutter's RemoteDesktop
  D-Bus interface, which takes the compositor's own input path to the focused window, X11 or Wayland
  (`tools/remote-desktop-input.py`), from one RemoteDesktop session started once the window is open. The shell's
  hot corners are turned off first, in the session's own settings: the pointer starts in the top left corner, and
  its first move would open the overview.
- **Speed under GNOME Shell.** The virtual monitor is larger than the 1200 × 900 window, so the window is never
  maximised; each measurement runs one GNOME Shell of its own, on a session bus of its own, and waits for it to
  settle before the first launch. The window system differs from the Xvfb the budgets were set on, so every budget is
  set again from three runs, with the first launch after an install (both caches empty) apart from later launches.
