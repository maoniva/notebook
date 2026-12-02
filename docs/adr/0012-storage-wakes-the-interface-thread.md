# Storage wakes the interface thread, and waits are named

The storage thread wakes the interface thread through the host whenever a reply is ready, and the interface thread
takes the reply in then, without waiting. A frame never waits for storage while the notebook scrolls: blocks are read
ahead of the scroll, further the faster it goes, and where they are not in yet the frame shows the note's paper. The
interface thread still waits for storage at a few named places, each because it cannot act until it has the answer:
at launch, for a save, at close, where a key or an edit needs a block before it can act, and for a remote change
from another device, which Phase 3 added (#153)
(`docs/design/storage.md`, "When the app waits"). The owner decided the first part on 19 November 2026, once the
scrolling budget failed at the default text size of 13 px.

This changes a consequence of ADR 0008, which said that nothing on the interface thread waits for storage except
once at launch. That was never what the code did: until now the app waited in every frame that read blocks, because
the host contract had no way for another thread to wake it. The rest of ADR 0008 stands: plain threads that pass
messages, and no async runtime.

- **Why a wake.** Without one, a reply that comes between two inputs sits until the next input, so the app had to
  wait for it where it was sent. The host contract gains a `ThreadWaker` that any thread can call and an event that
  the host delivers on the main thread (`docs/design/host-contract.md`, "Wakes from another thread"). Every platform
  has a way to wake its main thread from another thread, so no host is left out.
- **Why some waits stay.** A save is a fraction of a millisecond, and waiting for it means the app knows whether it
  was written before it closes or decides anything else. A key that moves the caret into a block not loaded, or goes
  to a note far away, cannot act on a block it does not have. Each of these happens once per key or per save, never
  in every frame.
- **Determinism.** A script must give the same result on every run, so the test host decides when a reply is ready:
  at once unless the script holds replies back (`docs/design/scripts.md`).

## Considered options

- **Wait in every frame that reads, as before.** Simple, and the same on every run, but every slow scrolling frame
  was one of them, and at 13 px they were too many for the budget.
- **Poll for replies on a timer.** The app would ask for a wake every few milliseconds while a read is out. It needs
  no change to the host contract, but it costs a turn of the event loop when nothing has come, and a reply waits for
  the next tick.
- **No waits at all.** Saves, closing and keys would each need a way to act later on an answer, such as a key held
  until its block comes. That is much more state for cases that take a millisecond, and it is not needed for the
  scrolling budget.

## Consequences

- The host contract gains `ThreadWaker`, `App::wake_from_threads_with` and `HostEventKind::WokenByThread`, built in
  the Linux, macOS and iOS hosts and the test host.
- A reply can come in any frame, so taking one in must never move what is on screen: the rule of
  `docs/architecture.md`, "Geometry", already promises that, and the drift budget checks it.
- Laying out what a reply brings is spread over frames, at most a stated number of blocks in one frame.

ADR 0013 changes what a frame draws while a place far from the loaded blocks is read: the last frame, kept, in
place of paper alone.
