# Draw on the processor, with vello_cpu, in the apps and in tests

The apps and the tests turn display lists into pixels with vello_cpu, on the processor, and the host presents the
pixels. There is no renderer on the graphics card. We chose this by measurement (`docs/research/renderer-cold-open.md`).

- **Cold open.** On Linux, vello_cpu presents the first frame in about 34 ms. The fastest graphics card renderer,
  vello_gpu, needs 104 to 178 ms for a later launch, and 287 to 452 ms for a launch that has to compile its shaders
  first.
- **Steady drawing.** After the first frame, vello_cpu with four worker threads redraws a screen of text faster than
  vello_gpu does on the machine's Intel graphics card.
- **Tests.** Tests see the same pixels the apps present, with no graphics card or driver in the daily loop.

This partly replaces the plan in `docs/architecture.md` for two drawing crates, one on the graphics card for the
apps and one on the processor for tests. Only `drawing-cpu` exists.

## Considered options

- **Classic vello on the graphics card.** The iOS prototype used it. Its first launch takes 0.9 s on the Intel card
  and 4.7 s on the software driver. Even with every cache filled, its first frame makes the kernel allocate 90 ms of
  graphics memory.
- **vello_gpu on the graphics card, vello_cpu for tests.** It came second. Every launch pays 15 to 33 ms for the
  device, 31 ms for graphics memory on the first draw, and the shader compile whenever the driver's cache is empty.
  It also brings two renderers whose pixels differ, so a test would not show the app's pixels.
- **vello_cpu for the first frame, then vello_gpu.** It needs both renderers, and two ways of presenting to one
  window. The gain is the gap between 34 ms and about 104 ms, and vello_cpu alone already has it.

## Consequences

- A frame crosses the host contract as a display list, and the host turns it into pixels with `drawing-cpu` and
  presents them. The contract carries neither pixels nor a graphics device, so a renderer on the graphics card can
  be added inside the host without changing it (`docs/design/host-contract.md`, which corrected this line: it first
  said the contract carries pixels).
- `wgpu`, `naga` and the shader compilers leave the build and the program.
- The speed budgets can assume no first launch penalty on any platform that draws on the processor.
- **Big screens are the risk.** A 4K screen, or 120 Hz, is not measured. When a measured frame misses its budget, the
  answers come in this order: cache glyph outlines between frames, redraw only what changed, and only then add a
  renderer on the graphics card (vello_gpu) as an adapter beside `drawing-cpu`, behind the same display list. That
  renderer is a row in `docs/not-yet.md`.
- Apple platforms are not measured. They start on this decision. A measurement on the iOS simulator or the Mac that
  misses a budget reopens it for that platform only.
