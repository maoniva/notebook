# The app sees sync through a contract, and the engine owns its merge and its tables

The sync engine, which talks to the server, merges and remembers what was agreed, can be replaced without changing
the app, the editor, the library's own behaviour or the sidebars. The owner decided this on 22 November 2026, after
Phase 3's design note was written and before any of the engine was built, so that a later change of server or of
merge is the work of one part and not of the whole app. Three things follow, each in `docs/design/sync.md`.

- **A sync contract.** `notebook-app` depends on a small crate, `notebook-sync-contract`, and on no crate of the
  engine. The contract is the messages between the two: the lifecycle, saved, a remote change and its answer, the
  key store requests and answers, and the sync status. The program makes the engine and hands the app its end.
- **The merge is the engine's alone.** `notebook-library` does not call `notebook-merge`. A change from another
  device never meets unsaved edits: the library saves them first, storage refuses what the save changed, and the
  engine merges again against the saved row.
- **The engine's tables are its own, in the library file.** `notebook-store` gains file parts, by which another
  crate owns tables with a version of their own, and part work, which that crate runs on the storage thread in one
  transaction. Storage keeps what holds none of this engine's rules: the change queue with its triggers, and the
  request that writes a remote change with the engine's receipt in the same transaction.

Rule 12 of `docs/architecture.md` makes the first mechanical: the engine's crates are listed in `layers.toml`, and
only they, the programs and the test-only crates may depend on one.

## Considered options

- **Leave it as designed**: `notebook-app` depending on `notebook-sync` for its messages, the library merging an
  arriving slice with unsaved blocks, and storage holding the four sync tables and requests for each of the
  engine's reads and writes. It is less to build. Every one of those would be rewritten with the engine.
- **A trait for the server, with other backends behind it**, such as CloudKit, Convex or a CRDT's relay. The owner
  ruled it out. Those differ in what they merge and what they remember, not only in their routes, so a trait wide
  enough for all of them would shape this engine around servers nobody is building. `SyncServer` in `sync-protocol`
  stays this server's protocol, with the network client and the in-memory server behind it. Another backend is
  another engine behind the sync contract.
- **The contract inside an existing crate.** In `notebook-store` it would give storage the status, the key store and
  the lifecycle, which no table holds. In `notebook-library` the engine and the notes sidebar would depend on the
  whole open library to name a message. The host contract is a kit crate and cannot hold a notebook's types.
- **Hiding the engine by layers alone, or as adapters.** `sync-protocol` and `notebook-merge` sit below the library,
  so the layer rule lets any crate above depend on them. Making the engine's crates adapters would hide them, and
  would drop them from the check that they compile for the web and Android. A list of the engine's crates and a
  rule of its own says what is meant.
- **Merging with unsaved edits in the library**, in memory, as first designed. It saves one early save and one
  visit to the sync thread, in a case that needs two devices changing one note within the 800 ms before a save. It
  puts the engine's rules in the library and runs them in two places against two bases.
- **The change queue as the engine's table too**, with the engine's own triggers on `notebooks`, `notes` and
  `blocks`. The engine would then name storage's tables and columns, would have to know which columns are
  rebuildable, and would lose its triggers silently whenever a storage step makes one of those tables again. The
  queue holds no rule of this engine, only that a notebook, note or block changed, so it is storage's. The engine's
  other three tables are its own.
- **Giving the engine storage's connection, or a file of its own.** A second connection would end "one writer", and
  a second file would end "queued in the same transaction": a crash could leave a base that does not match its
  row.

## Consequences

- `notebook-store` runs code it does not know on the storage thread. Part work is short by its own rule, at most 64
  rows, and the speed check measures saves while a pull is applied; nothing but review keeps a part's statements to
  its own tables.
- Rule 4 gains a second place for database queries, the engine's module of statements for its own tables.
- A change from another device to a note being typed in waits for a pause of a few milliseconds in the typing.
- The contract is shaped for an engine that brings in whole notebooks, notes and blocks between saves. One that
  merged inside the editor keystroke by keystroke would need a different contract; this one is not made to fit it.
- `notebook-app` no longer reaches the cryptography and JSON libraries. Only the engine's crates do, and the
  test-only crates that run it.
- The tickets of Phase 3 not yet built change where they name crates, tables and requests; the behaviour each asks
  for does not.
