# One way to change content: edits that produce patches

Every change to a notebook's content is an edit, stated as data, that produces a patch with an inverse. Typing,
actions and undo all go through this one path, and sync will too. Nothing else writes blocks. From the first commit
each block also has an id made on the device and an order key.

Sync is several phases away, but it needs three things that are expensive to add afterwards: ids that cannot collide
between devices, an order that never renumbers neighbours, and one point that every change passes through. Building
them in now costs little; adding them later would mean rewriting storage and undo.

## Considered options

- **Change blocks directly and keep snapshots for undo.** Less code at first, but there would be no single place to
  record what changed, and no way to replay or merge a change.
- **Ids handed out by the database.** Simple and compact, but two devices would hand out the same id.
- **A numbered place for each block in its note.** Inserting a block would renumber every block after it, and two
  devices inserting at once would conflict.

## Consequences

- An edit is planned by a pure function: the same edit on the same blocks always gives the same patch. That makes
  edits cheap to test with generated input.
- A patch names blocks by id, so an undo step stays valid when blocks around it change, unless making it would
  leave a note with no block, or it meets one let go of for that (`docs/design/sync.md`, "Undo").
- The database may still keep a small number per row for its own speed. It never leaves the storage crate.
