# Text offsets count UTF-8 bytes

A text offset is counted in UTF-8 bytes, the unit of a Rust string, both in memory and in storage. Rust and the text
layout library both work in UTF-8, so nothing inside the core ever converts. Apple's text input counts in UTF-16
units, as the old apps did, so a host that needs UTF-16 converts at its own edge.

This is hard to change later because every stored span holds text offsets.

## Considered options

- **UTF-16 units everywhere.** It matches Apple's text input and the old apps' stored data, but every string
  operation in the core would need a conversion, and so would every call into text layout.
- **Count characters as a person sees them.** It sounds natural, but what counts as one character changes between
  Unicode versions, so stored offsets could shift under an upgrade.

## Consequences

- A text offset always falls on a character boundary. Code that makes one from outside input has to check that.
- A host converts on each call from the platform's text system. A block is paragraph-sized, so this is cheap.
