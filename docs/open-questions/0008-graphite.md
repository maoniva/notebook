# Graphite in place of Ganesh

**Comes up again when:** rust-skia wraps Graphite fully and a measurement shows it faster than Ganesh; or the display
list gains a new kind of item, or a view becomes much heavier to draw than today's; or skia-safe is raised to a
version whose Graphite changed; or a frame budget or a first use budget fails with Ganesh.

**The idea:** the apps draw with Graphite, Skia's newer engine for the graphics card, in place of Ganesh, which
ADR 0020 chose.

**For it:**

- Graphite is the engine Skia is building for the future, with Metal and Vulkan first. Ganesh is kept, not grown.
- It can compile its pipelines ahead of their first use (precompiling), where Ganesh compiles each when it is first
  used and can only keep the result between launches.

**Against it:**

- skia-safe 0.157 makes Graphite's context for Metal and Vulkan, but does not yet wrap its backend types: Metal's
  and Vulkan's `TextureInfo`, precompiling and `ImageProvider` (`skia-safe/README.md`).
- On the Linux machine's Intel card Graphite was slower than Ganesh on every count: a whole frame of 1200 by 900 took
  5.6 ms against 3.3 ms, and one of an iPhone's 1179 by 2556 took 3.2 ms against 0.9 ms
  (`docs/research/skia-as-the-renderer.md`, on the branch `research/skia-as-the-renderer`).
- No prebuilt file of Skia holds Ganesh and Graphite together, so the app could not hold both to compare them.

**Decided for now** (#291, 24 November 2026): the app draws with Ganesh. Graphite is compared off the screen, in a
program of its own (#305).

## Results

Filled in by #305, the comparison on the Mac and the iPhone.
