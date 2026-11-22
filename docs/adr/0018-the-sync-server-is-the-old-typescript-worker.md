# The sync server is the old TypeScript Worker

The sync server is the Cloudflare Worker written for the Solid rewrite, copied into this repository and kept in
TypeScript, without its photo storage. Only the client is new, in Rust. ADR 0001 says the old apps are for reading
and that "the old app did it" is never a reason, so this is stated as an exception with its own reasons: the Worker
stores encrypted bytes and knows nothing about notes, so none of the old app's model comes with it; it is about
2,300 lines with tests that pause a request midway to force races; and the goal of one Rust codebase is about the
app, not about a small service the app talks to over HTTP.

## Considered options

- **Convex.** Its server functions must be TypeScript too, and its Rust client is built on an async runtime, which
  ADR 0008 keeps out of the core. It gives a reactive query where the Worker has a socket, and nothing else we
  need.
- **The same Worker rewritten in Rust.** Possible, since a Worker can be compiled from Rust. It would spend the
  phase on a server that already exists, to no gain a person would see.

## Consequences

- The repository holds a second toolchain: pnpm, wrangler and the Worker's own tests, outside `cargo xtask check`.
- The Rust client must match the Worker's requests and its encryption byte for byte. The scenarios the old client
  passed against the Worker are ported and run against it locally.
- Each rule of the Worker is still read and justified in the sync design note. One that has no reason of its own
  is changed.
- Photo storage is cut out of the copy and returns with transcription.
- If the Worker cannot run within Cloudflare's free plan, this record is reopened.
