# A prototype: ways of drawing faster on Apple silicon

**This is a prototype, never part of the app.** It is the evidence behind `docs/research/apple-renderers.md` and lives
only on the branch `research/apple-renderers`. Its crate has a workspace of its own, so no command at the repository's
root builds, tests or checks it.

It takes the app's real frames from the test host, scene by scene, and draws them off the screen with one of Skia's
engines and with a small Metal renderer of its own, whose text, paths and shadows Skia's processor rasteriser makes.

| File | What it holds |
|---|---|
| `src/scenes.rs` | The app's frames: notes, a scroll, typing, sidebars sliding, settings, and an iPhone's screens |
| `src/counts.rs` | What each scene's frames are made of, by items and pixels |
| `src/shapes.rs`, `src/tiles.rs`, `src/small_renderer.rs`, `src/shapes.metal` | The small renderer: a display list as one array of shapes, the atlas, the Metal calls and the shaders |
| `src/measuring.rs`, `src/command_times.rs` | The times, on the main thread and as Metal gives the graphics card's |
| `src/mixed.rs` | One frame drawn by Skia and the small renderer in turns, and a frame with items left out to find the dear ones |
| `src/piled.rs` | Many frames handed over at once, so that the card runs at its full speed |
| `patches/` | Changes to the app's own crates that some runs need, against dd366e7fd |

| Patch | What it does | On top of |
|---|---|---|
| `0001` | Raises skia-safe to 0.159 | `main` |
| `0002` | Logs where each frame's time goes, in the Mac app and the measuring build, with `NOTEBOOK_FRAME_LOG` set | `0001` |
| `0003` | Draws the app's window with Graphite, with its options, saving of keys and precompiling read from the environment. Its C++ shim needs `clang++` and Skia's headers, whose folder `SKIA_SOURCES` names | `0002` |
| `0004` | Draws the app's window with the small renderer; first copy its four files to `crates/drawing-skia/src/small/`, name their modules in a `mod.rs`, and take out `SmallRenderer::pixels` | `0002` |
| `0005` | Lets the app's renderer draw over another's frame, for the feature `mixed` | `0002` |

To run it on the Mac, or cross-built from Linux as `docs/research/apple-check-from-linux.md` describes:

```sh
cargo build --release --features ganesh      # or graphite, or mixed; Linux builds only `count`, with no feature
apple-renderers-prototype time /var/tmp/a-copy/large.sqlite
```

The library is always a copy of a generated one, under `/var/tmp`: the program types into it, and it refuses the
folders in `tools/protected-data-folders.txt`. What it measures is its first argument: `count`, `time` (flat out),
`paced` (one frame a refresh), `busy` (with the graphics card kept at its full speed), `passes`, `passes-paced`,
`first`, `first-use`, `pictures`, and with the feature `mixed` also `mixed`, `dear` and `piled`.

The last change was neither built nor timed: the frame's background as the pass's clear colour
(`Shapes::take_background`), a shader of its own for plain fades, and `src/piled.rs` as a file of its own. Every figure
in the report is from before it. The patches were written against 444f3174, where every run was made, and moved to
dd366e7fd afterwards, where only `0001` and `0002` were built.
