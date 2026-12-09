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

- The repository holds a second toolchain: pnpm, wrangler and the Worker's own tests, outside `cargo xtask check`
  and `verify`. A push of any branch whose commits change the server or the sync code runs one step
  of it all the same (below, "A push that changes sync code").
- The Rust client must match the Worker's requests and its encryption byte for byte. The scenarios the old client
  passed against the Worker are ported and run against it locally.
- Each rule of the Worker is still read and justified in the sync design note. One that has no reason of its own
  is changed.
- Photo storage is cut out of the copy and returns with transcription.
- If the Worker cannot run within Cloudflare's free plan, this record is reopened.

## A push that changes sync code

This part is the owner's decision of 23 November 2026, and replaces "outside `verify`" for such a push. Since
9 December 2026 GitHub checks every pull request in place of the pre-push hook, and its job `sync-worker`
(`.github/workflows/checks.yml`) runs, beside `verify`, the tests of `notebook-sync-net` against one local Worker
(`livetree task sync-worker-network-client`, about 40 s, with no display, and not the step of two real programs),
when the pull request changes `services/sync`, a crate listed under `sync-engine` in `layers.toml`,
`notebook-sync-contract`, or what runs those tests (`tools/sync-worker.sh`, `.config/nextest.toml`).
`cargo xtask touches-sync` makes that choice, and has tests of its own. A pull request that changes none of these
passes the job at once, and `verify` itself still leaves the Worker's toolchain out. When Node, pnpm or wrangler is
missing, the step fails and names `tools/setup-linux.sh` rather than skipping.

- **Why.** Faults between the client and the Worker show only against the real Worker, and the scenarios of the
  in-memory server cannot find them. Tying the step to the paths keeps the toolchain off every other push, where it
  could find nothing.
- **Why not the whole of `sync-worker`.** Its step of two real programs needs a virtual screen and a debug build of
  the desktop program, and takes minutes; `livetree task sync-worker` still runs it, by hand.
