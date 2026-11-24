# Checks and gates held in prose

[Research: which checks and gates are held in prose and could be deterministic code](https://github.com/maoniva/notebook/issues/311),
24 November 2026, read at commit `fdce08a7` of `main`. The owner asked which rules, gates and numbers in this
repository are held by a markdown table, a list in a document or a sentence a reviewer is asked to remember, where
code could hold them instead. Every claim below was checked against the code at that commit: the `xtask` crate,
`tools/`, `.githooks/`, `.ltconf`, `layers.toml`, `clippy.toml`, `exceptions.txt` and the crates' manifests.
Nothing was changed.

The speed budgets are the first case and are already ticketed in
[Speed budgets as code](https://github.com/maoniva/notebook/issues/310). This report does not repeat that ticket; it
says below what the ticket leaves out.

## The answer

- **Only two places read a rule out of a document.** The speed budgets, which
  [Speed budgets as code](https://github.com/maoniva/notebook/issues/310) moves, and the check `layer-picture`, which
  reads the picture under "Layers" in `docs/architecture.md`. The second is sound: the picture is the output, checked
  against `layers.toml`, and a reworded heading fails loudly. A third place reads a number out of Rust source with
  `sed`: `tools/share-iphone.sh` takes `LIBRARY_FILE_VERSION` from `crates/notebook-store/src/library_file.rs`.
- **One number has already drifted.** `tools/end-to-end-linux.py` allows a channel difference of 2 and says it is
  `drawing_vello::GRAPHICS_CARD_CHANNEL_DIFFERENCE`, which is 4. `docs/tasks.md` says the end-to-end check allows
  `GRAPHICS_CARD_CHANNEL_DIFFERENCE`. The library file version (12) and its application id are copied into Python
  in two tools.
- **The rule that protects the owner's notes has gaps in the tools.** The program and `generate-library` refuse a
  library in an app's data folder, through links, from one list in Rust. Two tools copy a library file with no such
  check, and the two install scripts check only the path's text, not where its links lead.
- **Most of the architecture's rules have checks already.** Rules 1 to 11 each have one, and the exceptions file is
  checked for form and for lines that match nothing. What is left is smaller: manifest settings every crate relies
  on, the clock, the docs' own indexes and paths, and rule numbers written twice.
- **Most of `CODING_STANDARDS.md` should stay prose.** It says so itself, and the counts below bear it out: a
  check of glossary words in names would fail on hundreds of legitimate uses.

## What already holds a rule

So that nothing below proposes a check again. `cargo xtask` lists these with their rule numbers.

| Check or gate | What it holds | Where |
|---|---|---|
| `layers-file` | `layers.toml` places every crate once | `xtask/src/checks/layers_file.rs` |
| `layer-order` | Rule 1, a crate depends only on lower layers, adapters and test-only crates as placed | `layer_order.rs` |
| `kit-crates` | Rule 2 | `kit_crates.rs` |
| `heavy-libraries` | Rule 3, from the `[[heavy]]` tables of `layers.toml` | `heavy_libraries.rs` |
| `layer-picture` | The picture in `docs/architecture.md` matches `layers.toml` (the one check with `reads_docs`) | `layer_picture.rs` |
| `database-queries` | Rule 4 | `database_queries.rs` |
| `platform-checks` | Rule 5, from `platform-crates` in `layers.toml` | `platform_checks.rs` |
| `unsafe-folders` | Rule 6, from `unsafe-folders` in `layers.toml` | `unsafe_folders.rs` |
| `platforms` | Rule 7, clippy for the web, Android, macOS and iOS | `platforms.rs` |
| `source-size` | Rule 8, 500, 800 and 20,000 lines | `source_size.rs` |
| clippy and `clippy.toml` | Rule 9, 60 lines, 4 arguments, a complexity of 15, every warning an error | `livetree task lint` |
| `lint-markers` | Rule 9, nothing switched off at the spot in the code | `lint_markers.rs` |
| `comments` | Rule 10 | `comments.rs` |
| `scroller-requests` | Rule 11 | `scroller_requests.rs` |
| The runner | An exception has three fields, names a known check, gives a reason and matches a failure | `xtask/src/runner.rs`, `exceptions.rs` |
| A test of the library file | The tables cannot change without a new `LIBRARY_FILE_VERSION` | `crates/notebook-store-sqlite/tests/library_file.rs` |
| The program and `generate-library` | A library in any folder starting `com.maoniva.` or `com.avinoam.`, by its path or through links, is refused | `notebook_store::APP_DATA_FOLDER_PREFIXES`, with tests in `notebook-app`, `notebook-test-support` and `apps/desktop` |
| `tools/install-mac.sh`, `tools/install-iphone.sh` | The bundle's identifier is `com.maoniva.notebook`; the library's path names no app's data folder | a `case` on the path's text |
| `tools/share-iphone.sh` | Tailscale Funnel is never used | `refuse_funnel` |
| `tools/mac-agent-display.sh` | A window on the Mac opens only on the display marked for agents | `on_agent_display`, `run_on_agent_display` |
| `.githooks/pre-push` | A push to `main` or a phase branch runs `livetree task verify`, or `check --docs` for Markdown alone | turned on by `tools/setup-linux.sh` |

## 1. Commands that read a rule or a number from a document or from source

### 1.1 The speed budgets

Already covered by [Speed budgets as code](https://github.com/maoniva/notebook/issues/310). `xtask/src/speed/budgets.rs`
reads the second cell of the row whose first cell starts with a given text, under "## Speed budgets" in
`docs/architecture.md`. A reworded row fails with "has no row starting"; a row reworded so that it still starts the
same way, but means another measurement, passes silently.

What that ticket leaves out, which its implementer may want to fold in:

- **Measurement settings beside the budgets.** The prose under "Speed budgets" states how each run is taken: 200
  keys 50 ms apart into block 4,100, the wheel at about 240 clicks a second, a 1920 × 1080 virtual monitor, a 1200
  × 900 window, the median of 10 launches. The code holds each again: `tools/speed-mac.sh` has
  `save-viewport-anchor large ... 121 4100` and `cold_open_launches=10`, and `xtask/src/speed/` and
  `notebook-test-support`'s measuring programs hold the rest. These are not budgets, so the ticket does not ask
  for them, but they drift the same way. They could sit beside each budget in `xtask/src/speed_budgets.rs` as the
  measurement's settings, read by the same commands.
- **`docs/tasks.md`'s row for `livetree task speed`** names every measurement by hand, and the list of `speed-*`
  tasks is written three times: in `.ltconf`, in `docs/tasks.md` and in `docs/architecture.md`. Once the budgets
  are a typed list, `cargo xtask` can print the measurements, and the documents can point to it.

### 1.2 The layer picture

`layer-picture` reads the code block under "### Layers" in `docs/architecture.md` and compares it, with spaces
folded, to a picture built from `layers.toml`. It fails when the heading or the block is missing and prints the
picture it expects. The rule lives in `layers.toml`; the document holds a copy that the check keeps true. **Keep
it.** This is the right direction: code is the source and the document is checked against it.

### 1.3 The library file version and its application id, in the tools

- `tools/share-iphone.sh` takes the version with
  `sed -n 's/^pub const LIBRARY_FILE_VERSION: i64 = \([0-9]*\);$/\1/p'` from
  `crates/notebook-store/src/library_file.rs`. Writing the constant as `12_i64`, adding a doc attribute on the
  same line, or moving it, gives an empty version, and the Python after it then compares the starter library with
  an empty number and refuses every library.
- The same script's Python holds `library_application_id = 0x4E625273`, the private `APPLICATION_ID` of
  `notebook-store`.
- `tools/end-to-end-linux.py` holds `LIBRARY_FILE_VERSION = 12` and checks the upgraded file against it. When the
  version is raised, the end-to-end check fails until someone edits the script, which is noisy but not silent.
- **Could code hold it?** Yes. A program that already links `notebook-store`, such as `generate-library` in
  `notebook-test-support`, can print the version and check a file (`generate-library --check <file>` or a small
  `library-file` program beside it): it opens the file's pragmas and says whether this build reads it. The
  scripts then call it instead of copying the numbers. On the Mac the same program builds from the checkout.
- **Cost:** small. **False failures:** none new. **Lost:** nothing.

### 1.4 The frame comparison's channel difference

- `crates/drawing-vello/src/lib.rs` has `GRAPHICS_CARD_CHANNEL_DIFFERENCE = 4`, raised from 2 to 3 to 4 for emoji
  edges. `host_driving::driven::FRAME_CHANNEL_TOLERANCE` takes it, so the script driver follows.
- `tools/end-to-end-linux.py` has its own `GRAPHICS_CARD_CHANNEL_DIFFERENCE = 2`, with a comment that says it is
  the Rust constant. It was set when the constant was 2 and was not raised with it.
- `docs/design/scripts.md` writes "at most 4" as a literal beside the constant's name, and `docs/machines.md`
  writes "allowing 4 in a channel".
- **Could code hold it?** Yes. Either the end-to-end tool asks a program for the number, as in 1.3, or, if 2 is
  meant (the end-to-end frames draw no emoji, and allowing 2 is stricter), the Rust side names a second constant for
  it and the script reads that. The owner chooses which; today the comment says one thing and the code another.
  The documents then name the constant and drop the literal.
- **Cost:** small. **False failures:** none if the stricter number is kept. **Lost:** nothing.

## 2. Rules that only a reader holds

Each entry says where the rule is written, how it is held, and whether code could hold it.

### 2.1 The owner's data folders

- **Where:** `AGENTS.md` ("never read or write them"), `docs/architecture.md` ("Identity"), the owner's standing
  instructions about the Mac's library.
- **Held by code:** the program and `generate-library`, from `APP_DATA_FOLDER_PREFIXES`, following links, with
  tests. The two install scripts, by a `case` on the path's text.
- **Not held:**
  - `tools/share-iphone.sh --library <file>` reads the file and copies it into the iPhone build as its starter
    library, with no check of where it lies. Named with a path in `com.maoniva.notebook` or `com.avinoam.notebook`,
    it reads the owner's notes into a shared build.
  - `tools/mac-app-linux.sh install <library>` and `first-frame <library>` copy the file to the Mac with `scp`
    before anything checks it. `tools/install-mac.sh` then checks the copy's path on the Mac, which is always under
    `/var/tmp/notebook-rust/`, so the source's path is never checked.
  - The install scripts' `case` does not follow links: a link named `notes.sqlite` that points into a data folder
    passes. The Rust guard follows links and has a test for exactly that.
  - The list of prefixes is written three times: in Rust and in each install script.
- **Could code hold it?** Yes. One sourced shell file, `tools/app-data-folders.sh`, with a function that resolves
  the path with `realpath` and refuses any folder whose name starts with a prefix, called by every tool that takes
  a library; and a test in `notebook-store` (or an `xtask` check) that reads that file's prefixes and compares them
  with `APP_DATA_FOLDER_PREFIXES`, so the two lists cannot drift. Or the tools call a Rust program that uses
  `app_data_folders_holding` itself, which needs a build before each tool runs.
- **Cost:** small to medium. **False failures:** none expected; no tool is meant to take such a path.
  **Lost:** nothing.

### 2.2 Each crate's manifest settings

- **Where:** `AGENTS.md` ("Each library crate has one test program, `tests/main.rs` ... no unit tests or doc
  tests"), rule 9 ("the linter runs with every warning treated as an error", which needs each crate to take the
  workspace's lints), and `docs/not-yet.md`, which already has the row "A check that every crate's `Cargo.toml`
  takes its lints from the workspace and switches none off".
- **Held by:** nothing. Every manifest holds the settings today by copying: 34 manifests, each with `[lints]
  workspace = true`; every library with `[lib] test = false` and `doctest = false`; 32 with `autotests = false`
  (`host` and `host-ios-scenarios` have no `tests` folder, so they need none yet). A new crate that leaves out
  `autotests = false` turns each file in `tests/` into a program of its own; one that leaves out `test = false`
  makes a unit test program; and a `#[cfg(test)]` module in `src` compiles and never runs, since the library's own
  tests are off.
- **Could code hold it?** Yes, as an `xtask` check, `crate-manifests`, from `cargo metadata`, which
  `xtask/src/dependency_graph.rs` already runs: each package takes its lints from the workspace and sets none of
  its own, has `autotests = false` when it has a `tests` folder, has no library test or doc test target, and has at
  most one test target, at `tests/main.rs`; and no `#[cfg(test)]` appears under `src`. It closes the row in
  `docs/not-yet.md`.
- **Cost:** small. **False failures:** a crate that one day needs a second test program takes an
  exception line. **Lost:** nothing.

### 2.3 Time and randomness come from outside

- **Where:** `docs/architecture.md` ("Time and randomness are passed in from outside, so a test can run the whole
  path with a fixed clock and fixed ids") and `AGENTS.md` ("with a fixed clock").
- **Held by:** a reviewer. Today `Instant::now`, `SystemTime::now` and `UNIX_EPOCH` appear only in the programs, the
  hosts and adapters, `host-shared`'s frame log, `notebook-test-support` and `notebook-app/src/program.rs`, the
  launch, which reads the wall clock once and passes it in.
- **Could code hold it?** Yes, as an `xtask` check like `scroller-requests`: the clock and random sources
  (`Instant::now`, `SystemTime::now`, `getrandom`, `rand::`) appear only in kit crates' hosts, adapters, test-only
  crates, tools and programs. `notebook-app/src/program.rs` takes one exception line, with the reason that it is
  the launch.
- **Cost:** small. **False failures:** a shared crate that measures its own time for a log would need an
  exception, which is the point. **Lost:** nothing.

### 2.4 Rule numbers and limits written twice

- **Rule numbers.** Each check has `rule: <n>`, and most also pass the number again as a literal:
  `line_violation(8, ...)` or a message starting `"rule 3: ..."`, 17 places in all. The numbered list "Rules a check
  enforces" in `docs/architecture.md` is a third copy. Renumbering the list leaves every message wrong, and nothing
  fails.
- **Limits.** `source-size`'s `summary` says "500 lines ... 800 ... 20,000" as text beside the constants
  `SOURCE_FILE_LIMIT`, `TEST_FILE_LIMIT` and `CRATE_LIMIT`. Rule 8 and rule 9 state the same numbers in
  `docs/architecture.md`, and rule 9's ("under about 60 lines and 5 parameters") are `clippy.toml`'s.
- **Crate lists.** Rule 3, rule 5, rule 6 and the "Libraries" table name crates by hand that `layers.toml`
  already lists. They agree today. `layer-picture` guards only the picture.
- **Could code hold it?** Yes. One typed list of rules in `xtask` (`rules.rs`): each rule's number and one
  sentence. A check names its `Rule`, and `line_violation` and the messages take the rule from the check, so the
  number is written once. `cargo xtask` already prints each check's rule; it would print the rules too. The source
  size summary is built from the constants (a test that the summary names each constant's value is the cheap form).
  `docs/architecture.md` keeps the reasons for each rule and points to `cargo xtask` and `layers.toml` for the
  numbers and the lists, instead of repeating them.
- **Cost:** medium. **False failures:** none. **Lost:** the rules can no longer be read with every number in one
  document; `cargo xtask` gives them instead. This is the owner's choice, in the same spirit as
  [Speed budgets as code](https://github.com/maoniva/notebook/issues/310).

### 2.5 The docs' indexes and the paths they name

- **Where:** `docs/research/README.md` ("Each Phase 0 experiment adds its verdict here"),
  `docs/open-questions/README.md` and `AGENTS.md` ("listed in that folder's `README.md`"), the numbered ADRs and
  open questions.
- **Held by:** a reader. At this commit `docs/research/README.md` does not list `apple-skeleton.md`, and two of its
  rows, `emoji.md` and `ios-caret-drag.md`, sit after the table's closing paragraph, so they render as stray
  lines and not as rows. The open questions' index is complete.
- **Paths.** Outside `docs/research/`, which describes other repositories in their own paths, three backticked
  paths name nothing: `docs/not-yet.md` names `crates/host/src/apple/main_thread_wake.rs`, which is now
  `crates/host-apple/src/main_thread_wake.rs`; `docs/design/host-crates.md` names
  `crates/host/tests/recording_app.rs` as it was before the split it describes; `docs/design/sync.md` names
  `tools/sync-library-key.py`, a tool its spec plans.
- **Could code hold it?** Yes, as a check with `reads_docs`, so a push of Markdown alone runs it: every file in
  `docs/research/`, `docs/open-questions/` and `docs/adr/` is named in its folder's index (the ADRs have none
  today, so that part needs an index or is left out), every name in an index exists, numbers are unique, and every
  backticked path into `crates/`, `apps/`, `tools/`, `docs/`, `xtask/` or `assets/` in a document outside
  `docs/research/` exists.
- **Cost:** small to medium. **False failures:** a path to a planned file, or to one in a historical "before"
  account, like the two above; each takes an exception line or is reworded. **Lost:** nothing.

### 2.6 A program holds a `main` and no logic

- **Where:** `CODING_STANDARDS.md` ("A program holds a `main` and no logic") and ADR 0016.
- **Held by:** a reviewer. `apps/desktop`, `apps/ios` and `apps/ios-scenarios` each hold under 70 lines, and the
  measuring programs in `notebook-test-support` one function each. `apps/script-driver` holds about 1,100 lines of
  logic beside its `main.rs`: `driven_host.rs` (482 lines, 35 functions), `scroll_traces.rs`, `timed_typing.rs`,
  `traced_app.rs` and `presented_frames.rs`.
- **Could code hold it?** A check that a program's crate (layer 6 but `xtask`) holds only `src/main.rs`, within a
  few dozen lines, would hold it. It fails today on the script driver, so it comes with either moving that code
  into a test-only crate such as `host-driving`, or a decision that a test tool's program may hold logic, written
  into `CODING_STANDARDS.md`.
- **Cost:** medium, most of it the move. **False failures:** none once the decision is made. **Lost:** a reviewer's
  room to accept a small helper in a program.

### 2.7 The Mac's owner is not using the program

- **Where:** `docs/machines.md` ("Before a run that opens a window, check that the owner is not using the program:
  `pgrep -x notebook-desktop`. Never stop it.").
- **Held by:** `tools/first-frame-mac.sh` and, for installing, `tools/install-mac.sh`. Not by
  `tools/drive-mac.sh`, `tools/speed-mac.sh` or `tools/compare-scrolling-mac.sh`, which open windows too.
- **Could code hold it?** Yes: `run_on_agent_display` in `tools/mac-agent-display.sh`, which every one of those
  tools already calls, refuses while the owner's program runs.
- **Cost:** small. **False failures:** an agent's own `notebook-desktop` left running blocks the next run, which is
  the safe answer. **Lost:** nothing.

### 2.8 No address or tailnet name in the repository

- **Where:** `docs/machines.md` ("keep both, and the link, out of the repository, commits, issues and logs") and
  the standing rule that no email address appears in what is written.
- **Held by:** a reader. At this commit no tracked file holds an email address or a `.ts.net` name.
- **Could code hold it?** For files, yes: a check with `reads_docs` that scans tracked text files for an email
  address and a tailnet name, so it runs on every push to `main` or a phase branch. Commit messages, issues and logs
  stay with the writer.
- **Cost:** small. **False failures:** an address in a test fixture or a quoted licence, which takes an exception
  line. **Lost:** nothing.

### 2.9 Numbers the tools repeat

- **The lowest iOS version, 17.0,** is in `tools/build-apple-linux.sh`, `tools/apple-linux.sh`,
  `tools/bundle-ios.sh`, `tools/ios-info-plist.py`, `tools/share-iphone.sh` and `docs/tasks.md`. Raising it in one
  and not the others makes the binary, the plist and the icon disagree. One value in a file the tools
  source, such as `tools/apple-linux.sh` on Linux and `tools/mac-env.sh` on the Mac, holds it. Small.
- **`/var/tmp/notebook-rust/`** is written in about 25 tools. It has not changed and is unlikely to; leave it.
- **Screen sizes** (`1200x900`, `1600x1200`) are each tool's own choice and differ on purpose. Leave them.
- **The Mac tools' scratch folders.** `tools/bundle-ios.sh`, `tools/bundle-mac.sh`, `tools/in-login-session.sh`
  and `tools/install-iphone.sh` make theirs with a bare `mktemp -d`, outside `/var/tmp`, against `AGENTS.md`'s
  "Scratch data ... go under `/var/tmp`". Small, and a reviewer can catch it; a check that every `mktemp` in
  `tools/` names a folder would hold it for little.

### 2.10 The script format and its document

- **Where:** `docs/design/scripts.md`, "Extending the format": a new step is added to the document and the runner
  in the same change.
- **Held by:** a reviewer. The runner in `notebook-test-support/src/script/` matches words by hand, across about 30 files,
  so there is no list of step forms to compare with the document.
- **Could code hold it?** Only after the runner keeps its step forms in one table, which is a large change for a
  rule that reviews catch. Not worth a ticket now.

### 2.11 Writing rules that live only in briefs

- "Refer to an issue by its title wrapped in its link", "no em dashes", and the sections an issue has (Parent,
  Blocked by, What to build, Acceptance criteria) are not written in the repository at all: they live in the
  owner's briefs to agents and in the skills. `docs/agents/issue-tracker.md` covers only `gh` commands.
- An em dash check over Markdown is cheap, but three research files hold em dashes today, some quoting other
  code. Issue bodies are not in the repository, so no check here sees them.
- **What to do:** write the rules down first, in `docs/agents/issue-tracker.md`. A check can follow if they are
  broken often.

### 2.12 The push gate

- `.githooks/pre-push` runs `verify` only where `core.hooksPath` is set, which `tools/setup-linux.sh` does and
  `tools/setup-mac.sh` does not; `git push --no-verify` skips it. GitHub's branch protection needs a paid plan for
  a private repository, and running `verify` on hosted runners would need the virtual screens and the Apple
  targets. With "free services only", the local hook is the gate. A one-line `git config core.hooksPath .githooks`
  in `tools/setup-mac.sh` closes the Mac's gap. Small.

## 3. What stays prose

These need judgement, and a check would either fail on legitimate code or check a shadow of the rule.

- **Names from the glossary.** `GLOSSARY.md` has 73 `_Avoid_` lines, but most avoided words have legitimate senses
  in code: at this commit `paragraph` appears in 699 identifiers (parley's API), `delta` in 236 (scroll deltas),
  `offset` in 1,868 and `position` in 1,374, and `cursor` in 65 (the pointer's cursor). A list check would fail on
  most of them. The words with no legitimate use (`vault`, `spine`, `goal_column`, `sticky`) appear nowhere already.
- **Docs say what is there**, deferrals have their row in `docs/not-yet.md`, a contradicted design note is updated,
  and a `// SAFETY:` note gives the real reason: each asks whether a sentence is true.
- **Where code sits**: what input means in `notebook-editor`, one conversion per concept, design values from the
  theme. A check of numeric literals in drawing code is possible but would flag every layout constant that is not
  a design value.
- **How tests are written**: through the highest seam, against literals, no accessor only tests call. A reviewer's
  call; the clock part is in 2.3.
- **The Rust guidelines** and small duplication with a natural home.
- **Process rules**: clean slate, free services only, heavy commands through `livetree task`, the Mac used only
  when needed, open questions written as files, decisions recorded. They govern what an agent does, not what the
  code is.
- **Results in `docs/machines.md`** such as build times and how long `drive` takes are measurements, not rules.

## Ranked list

Ranked by what each protects against its cost. Each is sized as one ticket; small is a check or a script change
with its test, medium touches several files or needs a decision first.

1. **Every tool that takes a library file refuses one in an app's data folder, through links, from one list.**
   Small to medium. Closes the gaps in `share-iphone.sh --library` and `mac-app-linux.sh`, and ties the shell list
   to `APP_DATA_FOLDER_PREFIXES` with a test (2.1).
2. **The end-to-end check takes its channel difference from the code.** Small. It differs today: 2 in the script,
   4 in Rust. The owner decides which number the end-to-end frames are held to (1.4).
3. **Tools ask a program for the library file's version and application id instead of copying them.** Small.
   Ends the `sed` over Rust source in `share-iphone.sh` and the copies in two Python blocks (1.3). Can share its
   print command with the one [Speed budgets as code](https://github.com/maoniva/notebook/issues/310) adds.
4. **A check of every crate's manifest: lints from the workspace, one test program, no unit or doc tests.** Small.
   Closes an existing row of `docs/not-yet.md` (2.2).
5. **A check that only the hosts, adapters, programs and tools read the clock.** Small, with one exception for the
   launch (2.3).
6. **A docs check: each folder's index lists its files, and the paths a document names exist.** Small to medium.
   Finds today's missing research row, the two stray rows and a moved path in `docs/not-yet.md` (2.5).
7. **The Mac's tools refuse to open a window while the owner's program runs.** Small, in
   `tools/mac-agent-display.sh` (2.7).
8. **The architecture's rules as one list in `xtask`, and the document points to it for numbers and crate lists.**
   Medium, and a choice of the owner's about what `docs/architecture.md` keeps (2.4).
9. **A check that no tracked file holds an email address or a tailnet name.** Small (2.8).
10. **The script driver's logic moves into a test-only crate, and a check holds each program to a `main`.**
    Medium, after the owner decides whether test tools' programs are held to the rule (2.6).
11. **The lowest iOS version in one place for every tool, and the Mac turns on the push hook.** Small; two lines of
    housekeeping that could share a ticket (2.9, 2.12).
12. **Write the issue-writing rules into `docs/agents/issue-tracker.md`.** Small, prose only; a check comes later if
    they are broken (2.11).

Not proposed: a check of glossary words in names, a check of design values as literals, a list of the script
format's steps, and a single constant for `/var/tmp/notebook-rust/` (3, 2.9, 2.10).
