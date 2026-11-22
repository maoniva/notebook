# A parent pointer on each list item

**Comes up again when:** merged indents from two devices break lists in use, or indenting an item whose child blocks reach past the
loaded blocks turns out to be slow in use.

**The idea** (the owner's, 20 November 2026): each list item stores the id of its parent list item, or nothing when
it has none, in place of an indent.

**For it:**

- Indenting or outdenting an item with its child blocks is one write, and the child blocks follow. Nothing past the
  loaded blocks has to be read.
- An item is never more than one deeper than its parent, with no rule for edits to keep.
- Between devices, moving an item is a change to one block.

**Against it:**

- The order of the blocks and the pointers are two records of one structure and must agree: a child block comes
  after its parent and before the parent's next sibling. Moving blocks, a list drag, a paste and Return in the
  middle of a parent each have to repair it.
- Deleting a parent rewrites each of its direct child blocks, and those can lie past the loaded blocks.
- Drawing a block needs its indent, which becomes a count of ancestors that may not be loaded.
- A body block inside a list item has an indent today and would need a pointer too.
- It changes the library file, ADR 0002 and every edit planner in `notebook-editing`.

**Where it stands:** ADR 0002 keeps one indent on each block. The round of fixes after Phase 1 loosened the list
item rule instead, so that no edit changes the indent of a block it does not touch.

Sync's design (`docs/design/sync.md`, 22 November 2026) weighed it again and kept the indent: a block is one
record, and a merge of indents from two devices may break the list item rule, which `docs/not-yet.md` records.
