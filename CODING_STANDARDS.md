# Coding standards

What a reviewer checks in a diff beyond what `livetree task check` and `livetree task lint` already fail on. Each
standard is a judgement call that no check could make. When a finding comes back in two reviews, turn it into a
check if it can be one, or add it here.

The rules in `AGENTS.md` and `docs/architecture.md` bind too; this file does not repeat them.

## Docs say what is there

- A crate's `//!` doc, an item's `///` doc and a `Cargo.toml` description say what the code does now. What is
  planned goes in `docs/not-yet.md`, not in a doc.
- A change that skips, stubs, simplifies or silently drops something has its row in `docs/not-yet.md`. Look for
  the quiet ones: an early return, a frame dropped with no word, a case matched and ignored.
- A design note or decision record the change contradicts is updated in the same change, or the change says why
  not.
- A `// SAFETY:` note gives the real reason the block is sound, for this call.

## Names

- Glossary terms, and none of the words an entry says to avoid, in the senses it avoids them: "offset" on its own,
  "spacing" for margins, "task" for a checkbox list item.
- One glossary term is one type, or the types' names say what each adds to the term.
- Test folders, fixtures and scratch paths are named after the crate or behaviour, never after a ticket.
- A view timed with `View::timed`, and each view inside it, is named apart from every timed part and from the view
  it sits in, since the speed report places each part under its parent by name alone.

## Where code sits

- What input means (keys and gestures to actions) lives in `notebook-editor`, and what scrolling input means (wheel
  lines to pixels, a finger's drag, momentum) in the interface kit's `KitScroller` (ADR 0015); `notebook-app` puts
  the parts together, and gives the notebook's scroller its line length.
- One concept has one conversion, in the crate that owns it: pixels and float to integer in `geometry`, not a
  workaround in each crate that needs one.
- Design values (sizes, margins, colours) come from the theme, not from literals beside the code that uses them.

## Tests

- A test's devices, libraries and fixtures come from `notebook-test-support`, whose crate doc lists them, such as
  `sync_harness` for several devices; a stepper or fixture of a test's own beside them is a finding.
- A test reads what the host sees: the frames, the display list and the requests the contract carries. A public
  accessor that only tests call is a finding; where the behaviour cannot be seen from outside, the smallest such
  accessor stays and the test says why.
- Expected values are literals, not worked out in the test or captured earlier in the same run. A test that
  something stays the same, or changes, may compare two readings of one run.
- A self-report is a finding: an expectation that says what the app drew, or a test that checks a drawing, by
  reading a record the app keeps of what it meant to draw, so that the app's belief about itself is checked against
  itself. It reads the frame's display list. In the script runner `cargo xtask check drawn-expectations` (rule 23 of
  `docs/architecture.md`) catches a record named with `drawn`; a reviewer catches the rest, such as a record named
  otherwise.
- A change to what an existing test, script or stored image expects is a finding unless its commit holds a line
  `Expected value:` saying why the old value was wrong, and the reason given is a good one. The pull request's
  check `commit-messages` asks for the line when a stored image, a script's `expect` line or an assertion in a test
  changes; a reviewer judges whether the reason is good. A test that fails is fixed in the code it tests, or shown to have expected the wrong thing.

## Measurements and pictures

- A new measurement, such as a scenario that reads places off a film, is shown to fail on a known bad case before its
  result is reported or a decision rests on it: the fault put in by hand, or the build from before the fix. The ticket
  or the pull request gives both readings, bad and good. A reviewer looks for the bad one, and asks what the
  measurement reads when the thing it measures is hidden or missing. On #1090 the search field's foot was read off the
  button beside it, so the owner was told that the keyboard never covered the field, where it covered up to 27 of its
  46 points.
- A question to the owner that rests on a measurement says how that measurement was shown to fail.
- Every picture handed to the owner is opened first, and shows what its name says.

## Style

- The Rust API Guidelines and Microsoft's Pragmatic Rust Guidelines, beyond what clippy enforces.
- Small duplication that has a natural shared home is a finding; say where it should live.

## Tickets and design notes

- Tickets that can be built at the same time name the seams they share (a version number, a piece of the test
  harness, a type of a protocol), and one blocks the other where both would change the same seam.
- Design notes written at the same time are read against each other and against the tickets before code starts:
  two that decide the same thing differently, or one that changes what a ticket asks, is a finding for the owner.
