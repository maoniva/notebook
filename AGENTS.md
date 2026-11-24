# Notebook

An app for writing notes that read as one continuous scroll, being rebuilt in Rust. Phase 2 of `docs/roadmap.md`,
the sidebars, is the current work, and Phase 3, sync, follows it.

## Read before you act

- `GLOSSARY.md`: the words for what Notebook is. Use its terms in code, tests, issues and docs. Each entry lists
  the words it replaces.
- `docs/architecture.md`: before adding a crate, a dependency between crates or a library, and before touching the
  host contract. It also defines the words for how the code is built, such as host and kit crate.
- `docs/adr/`: before changing how something fundamental works. A change that contradicts a record says so.
- `docs/not-yet.md`: before building something that looks missing.
- `docs/design/`: the design note for a contract or for storage, which is written before its code.
- `docs/research/`: how the old apps behaved, for a behaviour that should match.
- `docs/machines.md`: before running anything on the Mac, anything that opens a window or needs a display, or
  anything outside your worktree. It holds each machine's traps.

## Rules

- **Clean slate.** Justify every rule, table and crate on its own merits. The old apps are in `maoniva/notebook-v0`
  and are for reading: "the old app did it" is evidence about behaviour and never a reason for a design (ADR 0001).
- **Names.** Build a name from glossary terms and plain words, such as `note_height` or `viewport_offset`. Qualify
  a general word with what it belongs to.
- **Comments.** What a comment would say goes into a name or a test. `livetree task check` says which comments it
  allows.
- **Platform differences** go through a host ability (ADR 0006).
- **Deferrals.** A change that skips, stubs or simplifies something adds a row to `docs/not-yet.md`.
- **Open questions.** A design question that is weighed and put off is written as its own file in
  `docs/open-questions/`, with what would bring it up again, and listed in that folder's `README.md`.
- **Exceptions to a check** are one line in `exceptions.txt`, with the reason. Leave the code free of markers
  that switch a check off.
- **Tests** check behaviour through the highest seam that shows it, against literal values, with a fixed clock.
  Most belong in scripts on the test host, in the format of `docs/design/scripts.md`.
- **Checks and review.** `livetree task check` and `lint` enforce the architecture's mechanical rules, and each
  failure names its rule. A reviewer also checks `CODING_STANDARDS.md`.

## Commands

Run these from the repository root. `docs/tasks.md` says what each does in full, with its arguments.

| Command | What it does |
|---|---|
| `livetree task build`, `test`, `lint`, `format` | Build, test through `cargo-nextest`, check formatting and clippy, format |
| `livetree task check` | Every check of the architecture's rules; `cargo xtask check <name>` runs one |
| `livetree task verify` | Formatting, clippy, every check and the tests; a push to `main` or a phase branch runs it first |
| `livetree task screenshot`, `drive`, `input-method`, `window-place`, `clipboard` | Run the real program under a virtual screen of its own and fail when what it shows is wrong |
| `livetree task end-to-end` | Go through what a person does in the real program on Linux, from clicking and typing to closing and reopening, and fail when a step's library rows, text or frame differ from what is expected |
| `livetree task speed` | Measure against the budgets in `docs/architecture.md`: the cold open, scrolling with drift, reading, typing and saving; only when a change could affect speed |
| `livetree task generated-runs` | Run 300 generated multi-device runs of sync, beyond the fixed seeds `test` runs, each failure shrunk to a script |
| `livetree task large-library` | Make the large generated library |
| `livetree task sync-worker-test`, `sync-worker-dev`, `sync-worker`, `sync-worker-network-client` | Check the types and run the tests of the sync Worker in `services/sync`, on its own toolchain of pnpm and wrangler; start it locally under `wrangler dev`; run the contract scenarios of `sync-test-server` against it; run only `notebook-sync-net`'s tests against one local Worker, which a push that changes sync code runs after `verify` |
| `tools/deploy-sync-worker.sh` | The owner's wizard that deploys the sync Worker to Cloudflare and writes its address; never run by an agent. `livetree task deploy-sync-worker-test` runs it against a local stand-in |
| `tools/setup-linux.sh`, `tools/setup-mac.sh` | Install what the machine lacks |
| `tools/warm-worktree.sh` | On Linux, run first in a new worktree: copy the primary checkout's compiled `target` folders by reflink, debug, release and each other target's, so the first build of any of them compiles only the workspace's own crates |
| `tools/trim-build-folders.py --dry-run` | Report what the daily trim of every checkout's `target` would remove; without `--dry-run`, remove it |
| `tools/sync-mac.sh <folder>` | Check the current branch out on the Mac |
| `tools/bundle-*.sh`, `tools/install-*.sh`, `tools/in-login-session.sh` | Bundle and install the app on the Mac and the iPhone (`docs/installing.md`) |
| `tools/share-iphone.sh` | Build, sign and share an iPhone build of the current branch by a link that only the tailnet reaches, for a phone not connected to the Mac; on Linux or on the Mac (`docs/installing.md`) |
| `tools/mac-app-linux.sh build`, `install <library>` | Build and bundle the Mac app of the current branch on Linux, then copy it to the Mac over `ssh` and install it there (`docs/installing.md`) |
| `tools/mac-signing-profile-wizard.sh` | The owner's step, once: make the Mac development profile in Xcode and bring it to Linux, so the Mac app reaches iCloud Keychain |
| `tools/setup-apple-linux.sh ios`, `macos` | Copy from the Mac, once, what building the iPhone app or the Mac app on Linux needs: the SDK and the compiled icon |

- The toolchain is pinned in `rust-toolchain.toml`. The lint settings are in `[workspace.lints]` in `Cargo.toml`,
  and the limits on function length, parameters and branching are in `clippy.toml`.
- Each library crate has one test program, `tests/main.rs`, which holds its tests as modules. A crate has no unit
  tests or doc tests, because each would be another program to link.

## The machines

- Run builds, tests and other heavy commands through `livetree task`, on Linux and on the Mac, for example
  `livetree task --heavy -- cargo test`. It queues work so the machine stays usable. `docs/machines.md` has the rest.
- iOS means the simulator, but for the iPhone checks of `docs/installing.md`, such as `tools/sync-check-iphone.sh`,
  which drive the paired iPhone.
- Scratch data and generated libraries go under `/var/tmp`.
- Use free services only.
- The app's data folder is named `com.maoniva.notebook`. The folders of `com.avinoam.notebook` and
  `com.avinoam.notebook2` belong to the old apps and hold the owner's real notes, and `com.avinoam.notebook-rust`
  is this app's folder from before its identifier changed: never read or write them.
- The Mac is only sometimes free. Queue what needs it and carry on with Linux work.
- The owner tests on the Mac and the iPhone only. Develop and check every change on Linux first, and build polish
  that also applies to the Mac on Linux first. Polish that only improves Linux waits.

## How work moves

- One spec per phase, and tickets that are vertical slices with blocking edges, all as GitHub issues.
- A ticket is built test first, in its own worktree, on a branch off the phase branch.
- A phase lands as one pull request from its phase branch into `main`. The agent running the phase merges it after
  code review.
- The process runs on the mattpocock skills: `grilling` and `domain-modeling` for decisions, `prototype` for
  experiments, `research`, `codebase-design` for a crate's interface, `tdd`, `code-review` and `pr`.
- A ticket says what to build and leaves the choice of model to whoever picks it up.
- The owner has approved Phase 2's tickets. Phase 3 starts from the spec that a ticket of Phase 2 writes.

## Agent skills

### Issue tracker

Issues and specs live as GitHub issues on `maoniva/notebook`, through the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

The five default labels: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` at the repo root and decisions in `docs/adr/`. See `docs/agents/domain.md`.
