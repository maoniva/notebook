# Notebook

An app for writing notes that read as one continuous scroll, being rebuilt in Rust. Phases 0 and 1 of
`docs/roadmap.md` are the whole of the current work.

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
- **Comments.** The only comments are `///` docs on public items, the `//!` doc at the top of a crate's root file
  (`lib.rs`, `main.rs`, a `src/bin` file, `tests/main.rs`, `build.rs`) and `// SAFETY:` notes on `unsafe` blocks. What
  another comment would say goes into a name or a test.
- **`unsafe`** belongs only where Rust talks to code outside Rust.
- **Platform differences** go through a host ability (ADR 0006).
- **Deferrals.** A change that skips, stubs or simplifies something adds a row to `docs/not-yet.md`.
- **Exceptions to a check** are one line in `exceptions.txt`, with the reason. Leave the code free of markers
  that switch a check off.
- **Tests** check behaviour through the highest seam that shows it, against literal values, with a fixed clock.
  Most belong in scripts on the test host, in the format of `docs/design/scripts.md`.
- **Style.** rustfmt with default settings, the Rust API Guidelines and Microsoft's Pragmatic Rust Guidelines.

## Commands

Run these from the repository root. The tasks are named in `.ltconf`.

| Command | What it does |
|---|---|
| `tools/setup-linux.sh` | Installs what the Linux machine lacks: system packages, the pinned toolchain and `cargo-nextest`. Safe to run again. |
| `tools/setup-mac.sh` | Installs what the Mac lacks: the pinned toolchain with the simulator target, and `cargo-nextest`. It prints the `PATH` to build with, since the Mac's own `cargo` is not rustup's. Safe to run again. |
| `tools/sync-mac.sh [--work-tree] <folder>` | Run on Linux: checks the current branch out on the Mac in a folder under `/var/tmp/notebook-rust/`, with the crates it needs, since the Mac cannot reach crates.io. On the Mac, `. tools/mac-env.sh` from that folder sets the `PATH` to build with. |
| `tools/bundle-ios.sh [--device] <binary> <bundle.app>` | Makes the simulator app from a `notebook-ios` built with `IPHONEOS_DEPLOYMENT_TARGET=17.0 livetree task --heavy -- cargo build --release -p notebook-ios --target aarch64-apple-ios-sim` on the Mac, or with `--device` the iPhone app, signed for development, from one built for `aarch64-apple-ios` |
| `tools/in-login-session.sh <command>` | Runs a command on the Mac in the owner's logged-in session, where signing for the iPhone can use the login keychain |
| `tools/install-iphone.sh [--replace-library] <bundle.app> <library>` | Installs the iPhone app on the paired iPhone, copies the library into its container if none is there, and launches it. `docs/installing.md` has the whole sequence. |
| `tools/bundle-mac.sh <binary> <bundle.app>` | Makes "Notebook Rust.app" from a `notebook-desktop` built in release on the Mac |
| `tools/install-mac.sh [--replace-library] <bundle.app> <library>` | Installs it in `/Applications` and copies the library into its data folder if none is there |
| `livetree task build` | Builds every crate and target |
| `livetree task test` | Runs the tests through `cargo-nextest`. Arguments after `--` go to `cargo nextest run`. |
| `livetree task check` | Runs every check of the architecture's rules (`cargo xtask check`). `cargo xtask check <name>` runs one, and `cargo xtask` lists them. |
| `livetree task platforms` | Checks the shared crates for the web and Android targets, and the shared crates and adapters for macOS and iOS (`cargo xtask check platforms`, which `livetree task check` also runs) |
| `livetree task lint` | Checks formatting, then runs clippy with every warning treated as an error |
| `livetree task format` | Formats the workspace |
| `livetree task verify` | Runs formatting, clippy, every check and the tests in turn, stopping at the first that fails. A push to `main` or a phase branch runs it first, through `.githooks/pre-push`, which `tools/setup-linux.sh` turns on. |
| `livetree task screenshot` | Runs the program on a copy of the large generated library under a virtual X screen, saves screenshots of the first screen, of the screen after ten clicks of the wheel, of the caret after a click on the text, of the caret after the arrow keys, of the text after typing with a Return, of the selection after a drag and of it made bold by the toolbar to `/var/tmp/notebook-rust/screenshots/` (or the folder given after `--`), and fails if a frame is presented while nothing happens, the click or the keys move no caret, typing shows no text, the drag selects nothing or the toolbar formats nothing |
| `livetree task drive` | Runs the scripts against the real program under a virtual X screen, through the script driver (`docs/design/driving-a-host.md`), saving every frame it presents with its frame log and a report to `/var/tmp/notebook-rust/driven/<script>/`. Fails when an expectation is wrong. `livetree task drive -- <script-name> ...` runs the ones named. |
| `livetree task input-method` | Composes 你好 with IBus's pinyin engine in the real program on the small generated library, under a virtual X screen and under a headless GNOME session on Wayland, each on a session bus and IBus of its own, and fails unless the frame log shows the committed text in the surrounding text the host gave the input method. `livetree task input-method -- x11` or `-- wayland` runs one. Logs go to `/var/tmp/notebook-rust/input-method/`. |
| `livetree task window-place` | Runs the program on a small generated library under a virtual X screen of its own, resizes its window in steps and moves it, closes it and opens it again, and fails unless it opens at that size and place, the library file holds the place, and every frame presented was drawn for the size of its window, from the frame log. It writes to `/var/tmp/notebook-rust/window-place/` (or the folder given after `--`). |
| `livetree task speed` | Builds the program in release and measures it under a virtual X screen of its own, against the budgets in `docs/architecture.md`: the cold open, scrolling fast and reading from storage. Fails when one is over its budget. `speed-cold-open`, `speed-scrolling` and `speed-reading` measure one each. Run it only when a change could affect speed: it takes about two and a half minutes under a quiet lease. `cargo xtask speed <measurement> --logs <folder>` reports logs already taken. |
| `livetree task large-library` | Makes the large generated library at `/var/tmp/notebook-rust/generated-libraries/version-<n>/large.sqlite`, in a folder for the library file version. `cargo run -p notebook-test-support --bin generate-library -- <small\|large> [--path <file> \| --if-missing]` makes either recipe anywhere outside an app's data folder and prints its path; `--if-missing` keeps one already at the default path. |

- The toolchain is pinned in `rust-toolchain.toml`. The lint settings are in `[workspace.lints]` in `Cargo.toml`,
  and the limits on function length, parameters and branching are in `clippy.toml`.
- Each library crate has one test program, `tests/main.rs`, which holds its tests as modules. A crate has no unit
  tests or doc tests, because each would be another program to link.

## The machines

- Run builds, tests and other heavy commands through `livetree task`, on Linux and on the Mac, for example
  `livetree task --heavy -- cargo test`. It queues work so the machine stays usable. `docs/machines.md` has the rest.
- iOS means the simulator.
- Scratch data and generated libraries go under `/var/tmp`.
- Use free services only.
- The app's data folder is named `com.avinoam.notebook-rust`. The folders of `com.avinoam.notebook` and
  `com.avinoam.notebook2` belong to the old apps and hold the owner's real notes: never read or write them.
- The Mac is only sometimes free. Queue what needs it and carry on with Linux work.

## How work moves

- One spec per phase, and tickets that are vertical slices with blocking edges, all as GitHub issues.
- A ticket is built test first, in its own worktree, on a branch off the phase branch.
- A phase lands as one pull request from its phase branch into `main`. The agent running the phase merges it after
  code review.
- The process runs on the mattpocock skills: `grilling` and `domain-modeling` for decisions, `prototype` for
  experiments, `research`, `codebase-design` for a crate's interface, `tdd`, `code-review` and `pr`.
- A ticket says what to build and leaves the choice of model to whoever picks it up.
- The owner approves Phase 1's tickets before they start, and work pauses after Phase 1.

## Agent skills

### Issue tracker

Issues and specs live as GitHub issues on `maoniva/notebook`, through the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

The five default labels: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` at the repo root and decisions in `docs/adr/`. See `docs/agents/domain.md`.
