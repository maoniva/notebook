# Draw on the graphics card in the apps, and on the processor in tests

**Partly replaced by ADR 0020, "Draw with Skia".** Its renderer, vello_gpu in the apps and vello_cpu in the tests,
with "Which vello renderer" below, gives way to Skia. How a host presents, inside its scroll view's layout pass and
at most once in a commit, stands.

The apps turn display lists into frames on the graphics card with vello_gpu, on every platform. The tests and the test
host turn them into pixels on the processor with vello_cpu, because a test must run with no graphics card and no
driver. Both are targets of one adapter, `drawing-vello`, which turns a display list into vello's drawing calls once:
vello_cpu and vello_gpu take the same calls and share `vello_common` and `glifo`, so only the last step differs. Both adapters stand behind one seam,
`drawing::FrameRenderer`: a host draws a frame the same way whichever it chose, and names its adapter in one place.
This is the owner's decision of 19 November 2026. It replaces the earlier decision of this record, which drew on the
processor in the apps too (below, under "Considered options").

- **Why.** Ticket #74 traced the native macOS host scrolling beside `NSTextView`
  (`docs/research/macos-scrolling.md`): every frame of a trackpad drag reached the screen one refresh late, 60 of 60
  against 1 of 60, though the app's own work for a frame was 3.3 ms at the median. That host drew on the processor
  and set a new 2400 × 1740 image of 16.7 MB as a layer's contents in each layout pass. The Rust iOS prototype drew
  with vello on Metal into a `CAMetalLayer` whose `presentsWithTransaction` was set, once in each layout pass of its
  scroll view, so its frame landed in the same commit as the scroll view's move, and its scrolling felt smooth
  (`docs/research/prototype.md`, section 2 and lesson 2). The owner expects the graphics card to be the better choice
  nearly everywhere, and where it is slower on some machine, that is accepted.
- **How a host presents.** The adapter draws onto a surface of the graphics card that the host made from its own
  window or layer, and presents it there. Only where it makes that surface does the adapter hold anything one
  platform's graphics library alone allows: its drawing is the same on Metal and on Vulkan. On Apple platforms the
  surface is a `CAMetalLayer` with `presentsWithTransaction` set, drawn in the scroll view's layout pass. A second
  frame presented within one commit never reaches the screen, which keeps the first, so the iOS host presents at
  most one frame in each commit and holds a later one for a layout pass at the next refresh (`OnePresentPerCommit`).
  A layout pass that holds its frame builds none and applies none of the app's scroller or text input changes
  (`LayoutPassWork`): applying them made UIKit lay out again within the same commit, which then never ended.
- **Which hosts.** Ticket #78 built the adapter, the seam and the macOS host, and ticket #79 the Linux host, on
  Vulkan, on X11 and Wayland (`docs/design/drawing-on-linux.md`). The iOS host follows in ticket #55; until then it
  draws on the processor through the same seam (`docs/not-yet.md`).
- **With no usable graphics card** the Linux host draws with the software driver, the same adapter on the processor
  through Vulkan, and says so in its frame log. That is what it does under Xvfb, where the real-program tasks run.
- **The contract does not change.** A frame crosses it as a display list, so a renderer is chosen inside the host
  (`docs/design/host-contract.md`).

## Which vello renderer: vello_gpu

The apps draw with vello_gpu 0.4. It takes the same drawing calls as vello_cpu and shares `vello_common` and `glifo`
with it, so `drawing-vello` turns a display list into vello's calls once for both targets, and the tests' pixels stay
a fair stand-in for the app's: on the Mac, vello_gpu's frame differs from vello_cpu's by at most 1 in any channel of
any pixel. It runs on Vulkan as on Metal, which the Linux host needs next.

Measured on the Mac on 19 November 2026, on the built-in display at 60 Hz and a scale of 2
(`docs/research/macos-scrolling.md`, "Drawing on the graphics card", with the commands), each filling the same
`CAMetalLayer` in the same commit:

| Way | Trackpad drag, frames late (app, `NSTextView`) | Wheel | Scroll bar | A frame, median and slowest | First launch | Later launch |
|---|---|---|---|---|---|---|
| Before: an image as a layer's contents | 60 of 60, 1 of 60 | 20 of 20, 1 of 20 | 59 of 59, 5 of 57 | 3.3 ms, 9.5 ms | 171 ms | 182 ms |
| vello_gpu | 1 of 60, 1 of 60 | 1 of 20, 1 of 20 | 17 of 59, 30 of 45 | 5.2 ms, 9.9 ms | 1,266 ms | 162 ms |
| classic vello | 1 of 60, 2 of 60 | 1 of 20, 1 of 20 | 1 of 59, 25 of 45 | 4.9 ms, 15.7 ms | 729 ms | 193 ms |
| the processor-drawn image | 1 of 60, 2 of 60 | 2 of 20, 1 of 20 | 4 of 59, 25 of 44 | 6.4 ms, 13.3 ms | 224 ms | 189 ms |

- **Classic vello was not chosen.** It met the frames-late criterion too, and compiles its shaders in about 0.57 s
  against vello_gpu's 1.12 s, but it has a scene of its own and cannot draw without a graphics card, so the tests
  would need a second translation of the display list to keep.
- **The processor-drawn image shown through the same layer is about as timely.** Presenting inside the commit is
  what removed the late frames, not the graphics card. The graphics card cuts a scrolled frame's work on the main
  thread only from 6.4 ms to 5.2 ms at the median, and costs about 1.1 s on a first launch after an install, while
  it compiles shaders; the processor-drawn image's first launch is 224 ms.

## Measured on Linux

Measured on 19 November 2026 by ticket #79 on the Linux machine's Intel UHD 630 (Mesa 26.0.8, `anv`), in a headless
GNOME Shell 50.1 on Wayland at 60 Hz and a scale of 1, the program in a 1200 × 900 window on the large generated
library at 13 px, three runs of `livetree task speed` against the processor renderer's numbers from tickets #52 and
#77 (under Xvfb, four worker threads). The graphics card is slower on this machine on every count; the owner accepted
that, and the budgets in `docs/architecture.md` were set again from these runs.

| What | Processor (before) | Graphics card (after) |
|---|---|---|
| Cold open, a first launch after an install (shader caches empty) | no shaders: as a later launch | 282 to 292 ms |
| Cold open, after a reboot | 68.8 ms | 192 to 195 ms |
| Cold open, the first launch on a library file | 57.2 to 57.6 ms | 116 to 119 ms |
| Cold open, a later launch | 46.8 ms | 117 to 119 ms |
| A key press to its frame, 99 in 100 within | 14.5 ms | 25.5 to 29.6 ms |
| Scrolling fast, frames over 16.7 ms | 0.00 in 100 | 3.9 to 8.0 in 100 |
| The app's part of a scrolled frame, the longest | 7.2 to 7.4 ms | 14.0 to 17.7 ms |
| A scrolled frame, the median | not recorded | 8.0 to 8.3 ms |

- **Where the cold open goes.** The device takes about 45 to 50 ms and is made on a thread of its own while the
  window opens. Compiling the shaders takes 156 ms on a first launch after an install and 10 ms once the pipelines
  kept in the app's cache folder are found: wgpu keeps a pipeline cache on Vulkan, unlike on Metal. The first frame's
  drawing takes about 43 ms on every launch, nearly all of it the kernel making graphics memory ready, as Phase 0
  found (`docs/research/renderer-cold-open.md`).
- **Where a frame goes.** Drawing is mostly the processor's work of building vello_gpu's scene and preparing every
  glyph again: about 20 ms for a key's frame of a full screen of the large library, against about 6 ms for the
  processor renderer with four worker threads. Keeping glyph outlines between frames is the way to cut it
  (`docs/not-yet.md`). Presenting with `Fifo` added up to a refresh more inside each frame on Wayland, so the host
  presents with `Mailbox` where the window offers it.
- **Scrolling** presents about 5,400 frames where Xvfb took about 15,700, because the compositor paces them at
  60 Hz; each frame takes in more, so the app's part of the longest doubled.

## Considered options

- **Draw on the processor in the apps too, with vello_cpu.** This record chose it first, from Phase 0's measurements
  on Linux (`docs/research/renderer-cold-open.md`, 19 November 2026):
  - *Cold open.* vello_cpu presented the first frame in about 34 ms. The fastest graphics card renderer, vello_gpu,
    needed 104 to 178 ms for a later launch and 287 to 452 ms for a launch that had to compile its shaders first.
  - *Steady drawing.* With four worker threads, vello_cpu redrew a screen of text in 3.6 ms at 1200 × 900 and
    9.3 ms at twice the density, against 9.7 ms and 15.5 ms for vello_gpu on the machine's Intel UHD 630.
  - *Tests* saw the same pixels the apps presented, with no graphics card or driver in the daily loop.

  It was not kept because presenting, not drawing, decides how scrolling feels: on the Mac every processor-drawn
  frame handed to the screen as an image arrived a refresh late. The cost of the graphics card is the first launch,
  which compiles shaders, and a later launch's device and first draw; the record measures them on the Mac below, and
  ticket #79 on Linux. The processor renderer as an option for the apps is a row in `docs/not-yet.md`.
- **Classic vello on Linux.** Its first launch took 0.9 s on the Intel card and 4.7 s on the software driver, and
  even with every cache filled its first frame made the kernel allocate 90 ms of graphics memory.
- **vello_cpu for the first frame, then the graphics card.** It needs both renderers in the app, and two ways of
  presenting to one window.

## Consequences

- `drawing-vello`'s graphics card libraries (wgpu, naga, vello_gpu) are built for the hosts that ask for them: Apple
  targets after ticket #78, until ticket #302 moved them to Skia (ADR 0020), and Linux after ticket #79, so a build
  of the workspace on Linux compiles them. No test
  makes a device; the one check of the graphics card's pixels is its own task, `graphics-card-pixels`.
- Tests no longer see the apps' own pixels. A script's frame on the test host comes from the processor target; a driven
  window's frame is read back from the graphics card, on Linux under Xvfb from the software driver, and the two
  renderers' pixels may differ by the amount `docs/design/scripts.md` records, 2 in any channel.
- The speed budgets in `docs/architecture.md` were set for the processor renderer on Linux; ticket #79 set them
  again on the graphics card, above.
