# A note is a flat run of blocks; nesting is an indent number

A note holds its blocks as one flat sequence, ordered by order key. Nesting is a whole number from 0 to 8 stored on
each block, and a parent block is worked out from kinds and indents, never stored. We chose this so that every block
can be saved, undone and synced on its own: changing one block never changes the meaning of another.

## Considered options

- **Blocks that hold other blocks.** Nesting would be explicit, but every move rewrites links, and two devices
  moving blocks at the same time can produce a loop that sync then has to detect and repair.
- **An indent stored relative to the block before.** A yes-or-no flag cannot say how far to come back out, and
  deleting one block would shift every block after it.

## Consequences

- The rules that keep indents sensible live in the edits, not in the storage: a list item is never more than one
  deeper than the block before it, and other blocks can take any indent.
- Dragging or indenting a list item moves its child blocks with it, so those edits work on a run of blocks.
- Real containment is added when the first kind that truly holds blocks exists, such as a table whose height
  includes its rows. That will be a new decision, not a change to this one.
