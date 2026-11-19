# A clean rewrite; the old apps are reference only

Notebook has been built three times before: a Swift app, a Solid rewrite and a TypeScript editor, all in
`maoniva/notebook-v0`. This repository starts again in Rust and carries nothing over except the research reports in
`docs/research/`, the Inter font files and the app icon. The old code is read to learn how a behaviour works, and
behaviour that should match is matched by porting the old tests by hand.

The old schema, rules and plan carry constraints from the browser and from Swift that no longer apply, so every
table, rule and crate here has to earn its place on its own merits.

## Considered options

- **Port the TypeScript engine line by line.** Fast to start, but it would bring the browser's workarounds and the
  old schema with it.
- **Compare the new engine against the old one automatically.** It would catch drift early, but it ties the new
  design to the old one's quirks and forces the two to share a file format.

## Consequences

- A rule or design is never justified by "the old project had it".
- `docs/research/` describes the old apps. It is evidence, not a specification.
