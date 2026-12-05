# Drawing on the graphics card on Linux

How the Linux host draws its frames on the graphics card, what it does where no graphics card can present, where it
keeps what the graphics card compiled, and how each task that runs the real program runs. It is ticket #79's design,
written before its code, and it applies ADR 0010 to the Linux host. `docs/design/host-contract.md`, "Who turns a
display list into pixels", holds the seam.

## A surface from the window

- **One renderer, one surface.** The Linux host draws every frame with `drawing-vello`'s graphics card target,
  `GraphicsCardRenderer`, behind `drawing::FrameRenderer`, onto a `GraphicsCardSurface` made from its winit window.
  `drawing-vello`'s feature `vulkan` builds wgpu with its Vulkan backend, and `host-linux` turns it on for Linux, as the
  Apple hosts turn on `metal` for Apple targets. Both features turn on the one feature `graphics-card`, which builds the
  graphics card target; only the surface constructors differ.
- **X11 and Wayland the same way.** `GraphicsCardRenderer::surface_on_window` takes the window as a raw window and
  display handle, and wgpu makes the Vulkan surface of the kind the handles name: an Xlib or XCB surface on X11, a
  Wayland surface on Wayland. It needs no `unsafe`: wgpu's safe constructor keeps the window alive as long as the
  surface. winit picks Wayland when `WAYLAND_DISPLAY` is set, and X11 otherwise, as before.
- **Made ready before the window.** On Vulkan the instance needs no display handle, so `RendererPreparation` makes
  the device and compiles the shaders on a thread of its own from the first line of `host_linux::run`, while winit
  connects to the window system, opens the window and the storage thread reads the first screen. The host waits for
  it once the window is open, and asks the adapter whether it can present to the window.
- **Colours and presenting.** The surface draws `Bgra8Unorm`, which the Vulkan drivers of this machine offer on X11
  and Wayland; the host checks the surface's formats and refuses a surface without it. It asks for an opaque surface
  where the surface offers one. Frames are presented with `Mailbox` where the surface offers it, which never tears
  and never waits for the screen's refresh, and with `Fifo` otherwise, which every Vulkan surface offers. There is
  no transaction to present inside on Linux: a frame is presented as soon as it is drawn, in the redraw winit
  delivers, after `pre_present_notify`, so that on Wayland the compositor's frame callbacks pace the redraws. With `Fifo` the first
  speed run measured every frame waiting up to a refresh inside the drawing on Wayland, about 17 ms, for pacing that
  winit already does; so `Mailbox` is preferred.
- **A frame that does not reach the window** (no texture from the surface: `Outdated`, `Lost`, `Timeout`) writes
  `frame not presented: ... reason=...` to the frame log, and the host asks for a redraw; the surface is set up
  again before the next texture.

## With no usable graphics card

- **The software driver.** Where the graphics card cannot present to the window, or there is no graphics card the
  graphics library can use, the host makes the renderer again on the software driver, `force_fallback_adapter`,
  which on this machine is Mesa's lavapipe: the same vello_gpu, the same Vulkan, drawn on the processor by the
  driver. It is slow, and it is what the app runs on in a virtual X screen: Xvfb has no DRI3, and Mesa's Intel driver
  needs it to present ("No DRI3 support detected").
- **The frame log says so.** `graphics card ready: <times> software_driver=true|false adapter="..." driver="..."
  kept_pipelines=... device_ms= renderer_ms=`, with the field `software_driver` written by `FrameLog` right after the
  times, which `input-method` reads, for each renderer made, and `drawing with the software driver: <why>`
  before the second one.
- **No software driver either.** The program stops with "the graphics card cannot draw". Drawing on the processor
  in the apps is deferred (`docs/not-yet.md`, the processor renderer as an option for the apps).

## Where compiled pipelines are kept

- **Two caches.** Mesa keeps the machine code it compiled in its own cache, `~/.cache/mesa_shader_cache` (or
  `MESA_SHADER_CACHE_DIR`). wgpu's pipeline cache, which only Vulkan has, keeps the driver's pipelines as one file per
  adapter. Phase 0 found both matter on the Intel card (`docs/research/renderer-cold-open.md`).
- **The pipeline cache lives in the app's own cache folder:** `$XDG_CACHE_HOME/com.maoniva.notebook/` or
  `~/.cache/com.maoniva.notebook/`, under `graphics-card-pipelines/`, in a file named by wgpu's
  `pipeline_cache_key` for the adapter, such as `wgpu_pipeline_cache_vulkan_32902_16027`. The program finds the
  folder with `host::window::cache_folder` and passes it in `WindowOptions`. The renderer hands the file to the
  device before it compiles its shaders, and writes the cache back after, only when it changed, through a file it
  renames into place. wgpu checks the file's header against the adapter and driver and ignores a file that does not
  match, so a driver update compiles everything once more. Losing the folder costs one slower launch.
- **On the Mac** the host draws with Skia on Metal (ADR 0020), which is given no cache of its compiled pipelines;
  the field is passed and not read (`docs/not-yet.md`).

## How each task runs

The tests need no graphics card and no driver: `livetree task verify` runs on the processor target only. Every task
that runs the real program runs it on the renderer of the app, the graphics card target, either on the Intel card or
on the software driver, and none names a renderer of its own.

| Task | Where | Renderer, and why |
|---|---|---|
| `test`, `verify` | No screen | Skia's processor target, through the test host and the tests of `drawing-skia`. `host-linux` builds vello's graphics card target on Linux, so the tests link wgpu, but no test makes a device. |
| `graphics-card-pixels` | No screen | The graphics card target off the screen, on the Intel card and on the software driver, each against the processor target: how far their pixels differ, which the other rows rely on |
| `screenshot`, `drive`, `clipboard`, `window-place`, `end-to-end` | Xvfb, X11 | The software driver, which the host falls back to because the Intel card cannot present to Xvfb. They check behaviour and frames, not speed. They are the tasks that show the app opens with no usable graphics card. |
| `input-method` | Headless GNOME Shell on the Intel card: X11 through Xwayland, and Wayland | The Intel card. Opening, scrolling, typing and composing on the graphics card on both window systems, and the check that the frame log names the card, not the software driver |
| `speed` | Headless GNOME Shell on the Intel card, Wayland | The Intel card, for numbers of the app as a person runs it |

- **Stored images.** `expect frame like` in a driven script and the end-to-end check compare a frame of the
  software driver's with a stored image. The stored images are drawn by Skia's processor target, as the
  test host draws, and the real program still draws with vello, so these comparisons fail until the Linux host draws
  with Skia (#300, `docs/not-yet.md`). Then they allow the difference between the graphics card target and the
  processor target that `docs/design/scripts.md` gives, so the same stored images serve the test host and the real
  program.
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
