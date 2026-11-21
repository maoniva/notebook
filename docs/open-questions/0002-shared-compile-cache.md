# A shared compile cache for the Linux machine's checkouts

**Comes up again when:** worktrees often start from a `Cargo.lock` or toolchain the primary checkout has not built,
so a warm copy of its `target` (`tools/warm-worktree.sh`) leaves many crates from the registry to compile; or a
compile cache learns to cache incremental builds of the workspace's own crates.

**The idea:** sccache 0.19 as `RUSTC_WRAPPER` for every build on the Linux machine, with its cache under `/var/tmp`,
so a crate one checkout compiled is not compiled again in another.

**Measured** (21 November 2026, `cargo nextest run --locked --workspace --no-run` in a new worktree at `b000908`,
through `livetree task --heavy` while other agents built, at load averages of 10 to 25 on 12 cores, so the times
are rough):

| Start | Time | Compiled | Cache hits |
|---|---|---|---|
| Empty `target`, no sccache | 294 s | 278 units | none |
| Empty `target`, sccache with an empty cache | 381 s | 278 units | 0 % |
| Empty `target`, sccache with the cache the run above filled | 230 s | 278 units | 87 % |
| As above with `CARGO_INCREMENTAL=0`, cache filled from another path | 225 s | 278 units | 81 % |
| Warm copy of the primary checkout's `target/debug`, no sccache | 21 to 51 s | 22 units | none |

**For it:**

- Registry crates hit across worktrees: their paths, under `~/.cargo/registry`, are the same in every checkout.
- It would help after a change to `Cargo.lock`, which every worktree then compiles on its own.

**Against it:**

- sccache passes 95 of the 382 compiler calls through uncached: 47 programs, 40 incremental builds of the
  workspace's own crates and 15 procedural macros, which is where most of the remaining time goes.
- `CARGO_INCREMENTAL=0`, which would let it cache the workspace's crates, slows the edit loop of the crate being
  changed, and gains nothing across worktrees: the cache key holds the checkout's path, and it holds cargo's
  environment, so even setting the variable missed every entry the incremental runs had stored.
- A warm copy compiles only the workspace's own 22 crates, which sccache would not cache either, so with warm copies
  it has almost nothing left to do.
- It needs a seam of its own: `build.rustc-wrapper` in the repository's `.cargo/config.toml` breaks the Mac and any
  machine without sccache, a task's `env` in `.ltconf` misses ad hoc `livetree task -- cargo ...` commands, and
  `~/.cargo/config.toml` would wrap every other Rust project on the machine.
