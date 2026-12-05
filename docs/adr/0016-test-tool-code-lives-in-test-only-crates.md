# Code only test tools run lives in test-only crates

Code that only a test or a test tool runs, such as a driven window, a trace of scrolling recorded inside the
program or a comparison with the platform's own text view, lives in a crate that `layers.toml` places under
`test-only`. The programs that ship, `notebook-desktop` and `notebook-ios`, cannot depend on such a crate, so they
neither compile nor contain that code. Where the real host must let it in, the host offers the smallest seam that
does: a watcher it tells of what it does, or the parts its window is made of. The owner decided this on 21 November
2026, with the split of the `host` crate (`docs/design/host-crates.md`).

- **Why.** The owner's words: the diagnostic, comparison and driving code "should be with the tests and not the
  source". A shipped program that holds a driven window or a scroll trace carries code no person runs, which grows
  it, and which a change to the host can break without a person ever seeing it.
- **Why crates and not the `tests` folder.** A crate's tests are one program that sees only the crate's public
  interface, and the script driver, another program, runs the driving and tracing code, so that code cannot live in
  a `tests` folder.
- **Why not a Cargo feature.** A feature that only the test tools turn on keeps the code out of a program built
  alone, but `cargo build --workspace` unifies features and builds the host once with it for every program, and the
  code stays in the host's source. `layers.toml` already keeps a test-only crate out of the programs, with no new
  check.

## Considered options

- **Keep the code in the host crates**, as before. No seam, but the shipped programs compile and contain it.
- **A Cargo feature on each host crate.** No new public items, but the code stays in the host's source and a check
  would have to read Cargo's features.
- **Test-only crates, with a seam in the host.** Chosen.

## Consequences

- `host-driving` holds the driven windows of Linux and macOS and the Mac's scroll traces. `host-linux` and
  `host-macos` each offer a module `parts`, the pieces their real window is made of, from which `host-driving`
  builds the driven window, so a driven window still runs the host's own code.
- `host-macos` tells a `WindowWatcher` of each window it opens, each scroll event, each move of its scroll view and
  each frame drawn; with no watcher, the four calls do nothing.
- `host-test-apps` holds the small apps the hosts' tests run, which four test programs share.
- A host's public interface grows by its `parts` and its watcher, which only test tools use.
- The frame log stays in the shipped programs: it measures the real program, which the speed budgets are set on.
- The processor frame stays in the Linux host too (ticket #300): with `NOTEBOOK_PROCESSOR_FRAME` set, the host draws
  each frame it presents again on the processor and writes it as a PNG, from which the end-to-end check stores its
  images. A stored image must be drawn by Skia's processor target, never taken from the screen, and must be the real
  program's own frame, whose display list only the real program holds; a watcher in a test-only crate cannot do it,
  since the shipped program cannot depend on that crate. The seam is one field of `WindowOptions` and some thirty
  lines that draw with the processor renderer `drawing-skia` already holds, so it adds no library. The macOS host
  has the field too, because the program builds one `WindowOptions` on every platform, and writes nothing.
- The `platforms` check lints the test-only crates that hold a platform's code for the Apple targets, as it lints
  the adapters, so their Apple code is checked from Linux.
