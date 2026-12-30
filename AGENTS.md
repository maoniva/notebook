# Notebook

An app for writing notes that read as one continuous scroll, being rebuilt in Rust. The start of
`docs/roadmap.md` says what is built and what the current work is.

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
- **Measurements and pictures.** Show a new measurement failing on a known bad case before you report its result or
  rest a question to the owner on it, and give both readings. Open every picture before you hand it over, and see that
  it shows what its name says.
- **A failing scenario.** Reproduce the failure with the shortest script of your own that shows it, fix it against that,
  and run the whole scenario once at the end. Suspect the scenario early: open its picture, read the simulator's log and
  try the same steps without your change. Call a failure the scenario's own only once they fail there too or, for
  something your change adds, once the same steps work by hand. After 30 minutes on one that may be the scenario's own,
  report what you know to the agent that gave you the work, or in your answer where there is none, and go on with the
  rest.
- **After a small fix**, rerun what it can reach, and a few scenarios more where it changed a part many use, such as the
  keyboard or how the app opens. A change to words or docs needs no simulator.
- **Time in a check.** Move the clock on instead of waiting out a time limit: `device sleeps for` in a script, `awayfor:`
  in an iPhone scenario.
- **Checks and review.** `livetree task check` and `lint` enforce the architecture's mechanical rules, and each
  failure names its rule. A reviewer also checks `CODING_STANDARDS.md`.

## Commands

Run these from the repository root.

| Command | What it does |
|---|---|
| `livetree task build`, `test`, `lint`, `format` | Build, test through `cargo-nextest`, check formatting and clippy, format |
| `livetree task precheck` | After each change and before each push: formatting, the checks that read sources, clippy on the changed crates, with `--base` the commit messages, and on a changed script whether each script `drive` skips says why in its scene, reporting every failure in one run |
| `livetree task check` | Every check of the architecture's rules; `cargo xtask check <name>` runs one |
| `livetree task verify` | Formatting, clippy, every check and every test, as the `verify` job runs them; for running by hand |

GitHub checks every pull request (`.github/workflows/checks.yml`): `verify`, `drive`, `end-to-end`, the sync Worker's
tests when sync changes, each commit's message, and the instruction count of each user interaction (`cargo xtask
instruction-counts`). One that changes only docs runs no tests, clippy, scripts or counts. A pull request into `main`,
a `phase-*` or a `spec-*` branch merges only when all pass, and those branches take no plain pushes. So run `livetree
task precheck` after each change, push, open the pull request and let GitHub run the rest; don't run `verify`, `drive`
or `end-to-end` in full yourself.
When a job fails, read its log (`gh run view <run> --log-failed`) and rerun only the failing test (`livetree task --
cargo nextest run -p <crate> <test>`) or script (`livetree task drive -- <script>`) here until it passes, then push
again.

`docs/tasks.md` has every other task and tool, each in full with its arguments: running the real program under a
virtual screen (`drive`, `end-to-end`, `screenshot`), measuring speed, the sync Worker, generated libraries and runs,
setting up a machine, and building, installing and sharing the Mac and iPhone apps. Read its row before running one.

- The toolchain is pinned in `rust-toolchain.toml`. The lint settings are in `[workspace.lints]` in `Cargo.toml`,
  and the limits on function length, parameters and branching are in `clippy.toml`.
- Each library crate has one test program, `tests/main.rs`, which holds its tests as modules. A crate has no unit
  tests or doc tests, because each would be another program to link.

## The machines

- Run builds, tests and other heavy commands through `livetree task`, on Linux and on the Mac, for example
  `livetree task --heavy -- cargo test`. It queues work so the machine stays usable. `docs/machines.md` has the rest.
- An agent whose session has a virtual machine of its own, such as Claude Code's cloud (`CLAUDE_CODE_REMOTE` is
  `true`), uses no `livetree`: it runs the command behind the task (`.ltconf`) through `tools/cloud-agent.sh run`, for
  example `tools/cloud-agent.sh run tools/precheck.sh`. `target` is inside that container, so read a log there with
  `tools/cloud-agent.sh run cat <path>`. It leaves the Mac, the iPhone and speed measurements to the Linux machine's
  agents, and the `sync-worker` tasks to them or to GitHub, since the image has no Node.
- iOS means the simulator, but for the iPhone checks of `docs/installing.md`, such as `tools/sync-check-iphone.sh`,
  which drive the paired iPhone.
- Scratch data and generated libraries go under `/var/tmp`.
- Use free services only.
- The app's data folder is named `com.maoniva.notebook`. It and the old apps' folders, all listed in
  `tools/protected-data-folders.txt`, hold the owner's real notes: never read or write them; test on stand-ins under
  `/var/tmp`. Tools refuse them through that file's guards.
- The Mac is only sometimes free. Queue what needs it and carry on with Linux work.
- The owner tests on the Mac and the iPhone only. Develop and check every change on Linux first, and build polish
  that also applies to the Mac on Linux first. Polish that only improves Linux waits.

## How work moves

- Work too big for one ticket has a spec, and tickets that are vertical slices with blocking edges, all as GitHub
  issues.
- A spec is built on its own branch, named `spec-` and a short name, such as `spec-tables`. A branch named `phase-*` is
  an older spec branch and keeps its name.
- A ticket is built test first, in its own worktree, on a branch off the spec branch.
- A spec lands as one pull request from its spec branch into `main`. After code review, the agent running the spec
  merges it once the owner says so, or without asking where the owner has said that this spec may merge by itself.
- The process runs on the mattpocock skills: `grilling` and `domain-modeling` for decisions, `prototype` for
  experiments, `research`, `codebase-design` for a crate's interface, `tdd`, `code-review` and `pr`.
- A ticket says what to build and leaves the choice of model to whoever picks it up.
- `docs/roadmap.md` says which specs the owner has approved and the order they are built in.

## Agent skills

### Issue tracker

Issues and specs live as GitHub issues on `maoniva/notebook`, through the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

The five default labels: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` at the repo root and decisions in `docs/adr/`. See `docs/agents/domain.md`.
