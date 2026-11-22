# A note is a flat run of blocks; nesting is an indent number

A note holds its blocks as one flat sequence, ordered by order key. Nesting is a whole number from 0 to 8 stored on
each block, and a parent block is worked out from kinds and indents, never stored. We chose this so that every block
can be saved, undone and synced on its own: changing one block never changes the meaning of another.

## Considered options

- **Blocks that hold other blocks.** Nesting would be explicit, but every move rewrites links, and two devices
  moving blocks at the same time can produce a loop that sync then has to detect and repair.
- **A parent pointer on each list item**, in place of an indent (weighed on 20 November 2026, and again for sync on
  22 November). Indenting an item would be one write, and an item could never sit more than one deeper than its
  parent. But the order of the blocks and the pointers would be two records of one structure that every move, list
  drag, paste and Return must keep agreeing, on every device; a merge would have to repair a tree, and a bug there
  hides or misorders blocks. Drawing a block would need a count of ancestors that may not be loaded. A wrong indent
  after a merge only looks odd and loses no text.
- **An indent stored relative to the block before.** A yes-or-no flag cannot say how far to come back out, and
  deleting one block would shift every block after it.

## Consequences

- The rule that keeps indents sensible lives in the edits, not in the storage, and limits only the edits that ask
  for an indent: indenting a list item, or dropping one after a list drag, never puts it more than one deeper than
  the block before it, or above 0 when it is the first block of its note. Other blocks can take any indent. A
  selection indents as one within each note: when its first list item may go one deeper and every list item it
  holds can, each block of it goes one deeper; otherwise none does, body blocks included, so that its shape is kept.
- No edit changes the indent of a block it does not touch, other than the child blocks that move with a list item.
  Deleting a parent block leaves its child blocks where they are, so a list item can be more than one deeper than
  the block before it, and drawing and numbering take any indent. Until the round of fixes after Phase 1, every
  edit lowered the list items it left too deep, which changed blocks past the loaded blocks and so was refused
  there (issue #85). A parent pointer on each list item was weighed in its place and set aside
  (above).
- Dragging or indenting a list item moves its child blocks with it, so those edits work on a run of blocks, and
  read the rest of the note when the child blocks reach past the loaded blocks.
- Real containment is added when the first kind that truly holds blocks exists, such as a table whose height
  includes its rows. That will be a new decision, not a change to this one.
