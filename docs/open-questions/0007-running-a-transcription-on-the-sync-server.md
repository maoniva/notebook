# Running a transcription on the sync server

**Comes up again when:** generation runs on the iPhone are often paused because the system ended the app's time in
the background; or the owner wants to start a run and close the Mac; or the sync server is rewritten or replaced
(ADR 0018).

**The idea:** the device uploads a photo transcription's pages and its options, the sync server calls the provider,
and each generation comes down through sync. The device no longer has to stay awake for a run.

**For it:**

- A run goes on with the app closed, on any device, with no background task on the iPhone.
- One place runs every request, so a run started on one device is seen to progress from another.

**Against it:**

- ADR 0017 says the server sees only sealed records. To call a provider the server would hold the photos and the
  provider key in the clear on every request. The generation could still be sealed to a key of the device's, but
  what the server is trusted with would grow.
- The server would need a job that outlives a request, a Durable Object or a queue, written into the TypeScript
  Worker that ADR 0018 took over as it was.
- Photos would have to be on the server before a run could start, so Phase 4.3 would wait on Phase 4.4's photo
  storage.

**Decided for now** (#172, 22 November 2026): the device runs it. The Mac does not suspend a running app, and the
iPhone asks the system for a continued processing task. Nothing in how a generation is kept (#181) stands in the way
of a server run later.
