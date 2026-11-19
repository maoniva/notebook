# Draw on the graphics card in the apps, and on the processor in tests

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
  surface is a `CAMetalLayer` with `presentsWithTransaction` set, drawn in the scroll view's layout pass.
- **Which hosts.** Ticket #78 built the adapter, the seam and the macOS host. The Linux host follows in ticket #79,
  and the iOS host in ticket #55. Until then each draws on the processor through the same seam
  (`docs/not-yet.md`).
- **The contract does not change.** A frame crosses it as a display list, so a renderer is chosen inside the host
  (`docs/design/host-contract.md`).

## Which vello renderer

Chosen by measuring both on the Mac, with the processor-drawn image shown through the same Metal layer in the same
commit beside them, so that the record shows what the graphics card itself buys. Both renderers also run on Linux's
Vulkan, which the Linux host needs next. The measurements and the choice follow.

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

- `drawing-vello`'s graphics card libraries (wgpu, naga, vello_gpu) are built only for the hosts that ask for them: on Apple targets
  after ticket #78. The daily loop of tests never links them.
- Tests no longer see the apps' own pixels. A script's frame on the test host comes from the processor target; on the Mac a
  driven window's frame is read back from the graphics card, and the two renderers' pixels may differ by the amount
  `docs/design/scripts.md` records.
- The speed budgets in `docs/architecture.md` were set for the processor renderer on Linux; ticket #79 sets them
  again on the graphics card.
