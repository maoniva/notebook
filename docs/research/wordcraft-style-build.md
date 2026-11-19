# WordCraft / PhotoCraft architecture, Rust style, fast builds

Researched 2026-11-18. Sources: shallow clones of `github.com/storytold/wordcraft` (HEAD 2026-11-18, v0.18.1) and `github.com/storytold/photocraft` (HEAD 2026-11-18, v0.23.1), read only and never built. Also `storytold/craft-libs` and `storytold/craft-common-actions` read through `gh api`, Zed's manifests, and the web. WordCraft is in the same org, `storytold`, which holds about 20 sibling `*craft` repos. **[unverified]** marks anything I could not confirm.

## Part A: WordCraft and PhotoCraft

### Verdict on the write-ups

| Claim | Reality |
|---|---|
| "20+ crates per app" | **PhotoCraft:** true. It has 21 crates, 4 apps and xtask. **WordCraft:** false. It has 14 crates, 3 apps and xtask. Both also pull 20 to 40 crates from `craft-libs`, a shared repo of about 200 crates pinned by git rev. |
| UI / engine facade / doc model / CPU+GPU / automation / codecs / io | True for PhotoCraft (`ui-egui`, `engine`, `doc`, `compose` (CPU), `gpu`, `automation`, `io`). Codecs live in craft-libs. WordCraft has no GPU backend: rendering is `vello_cpu`. |
| edition 2024, Rust >= 1.95 | True for both (`edition = "2024"`, `rust-version = "1.95"`, `resolver = "3"`). Neither has a `rust-toolchain.toml`. |
| "anything a user can do with a mouse can be scripted identically" | Mostly true. Every action is a string command id dispatched by the UI, the CLI, a TCP JSON control channel and MCP. Pointer painting and dialogs are the exceptions. |

### 1. Workspace layout

**WordCraft** (Rust lines, tests included; `xtask layers` enforces the layers):

```
L0  geom (2.4k)            units, rects                    <- craft-image-codecs, craft-tiff
    control-key (88)       control-port key files          (standalone)
L1  doc (29k)              document model + edit primitives <- geom
    fonts (8.9k)           font DB, harfrust shaping, Word font substitution
    [craft-proof]          spelling/hyphenation (craft-libs, aliased wordcraft-proof)
L2  layout (47k)           line break, pagination, tables, hit test, display list <- doc, fonts, proof
    docx (16k)             OOXML <- doc (+craft-docx/xml/zip)
    docbin (0.4k)          .doc  <- doc
    formats (2.4k)         TXT/MD/HTML/RTF/ODT/LaTeX <- doc, docx (+~15 craft-* crates)
L3  render (5.9k)          vello_cpu raster of the display list <- layout
    pdf (6k)               krilla PDF <- layout
L4  engine (95k)           Session, undo, command registry, io dispatch <- everything below
L5  mcp (2.7k), zotero (2.4k)  <- engine
L6  ui-egui (106k)         ribbon UI, canvas, dialogs, control channel <- engine, layout, render
apps: wordcraft (8k, eframe+wgpu), wordcraft-cli (2.7k), wordcraft-web (1.2k, wasm)
```

**PhotoCraft** (from `AGENTS.md` §2 and the manifests):

```
L0  geom (2k), color (1.8k), raster (8.8k: COW 256² tiles), tablet (1.9k, the one crate allowed unsafe)
L1  doc (6.3k)             layers, masks, adjustments: pure data
L2  ops (2.2k: History), paint (13.5k), algo (93k: filters), text (20.5k: parley), vector (6.5k)
L3  compose (27k: CPU compositor, "the oracle"), gpu (17.7k: wgpu), format (11k: .pcraft)
L4  io (71k: PSD/flat formats), plugins (2.1k: wasmi sandbox)
L5  engine (247k)
L6  ui-egui (249k), automation (15k: rmcp MCP server)
    raw (13.6k), ipp (3 lines: re-export), testkit (0.4k)
apps: photocraft (12.6k), photocraft-cli (5k), photocraft-web (2k), photocraft-web-boot (0.5k)
```

PhotoCraft has 830k Rust lines; WordCraft has 337k. The key structural fact is concentration. In PhotoCraft, `engine` plus `ui-egui` hold 60% of the code. In WordCraft they hold 60% too (95k plus 106k). The many small crates sit underneath, and nearly all feature work lands in the two giants.

### 2. Dividing lines and key types

**What a command is.** It is a static table entry, essentially the same in both apps:

```rust
// wordcraft-engine/src/lib.rs
pub struct CommandSpec {
    pub id: &'static str, pub label: &'static str, pub location: &'static str,
    pub shortcut: &'static str, pub params: &'static str /* prose JSON hint */, pub mutates: bool,
    pub enabled: fn(&Session) -> Option<&'static str>,
    pub run: fn(&mut Session, &Value) -> CmdResult,   // Value = serde_json::Value
}
pub type CmdResult = Result<Value, CmdError>;  // Unknown | Params | Disabled | Failed
// photocraft-engine/src/cmd.rs: same shape, plus `menu: &[&str]`, `journal: bool`,
// `enabled: fn(&Session) -> Result<(), String>`, and a `cmd!` macro to declare entries.
```

There are about 675 `CommandSpec::new` entries in WordCraft. Ids are strings such as `text.insert` and `format.bold`.

**Dispatch.** WordCraft uses `Session::run(&mut self, id, &Value)`. It looks up the registry, checks `enabled`, applies document protection, records macros and Repeat, snapshots both undo stacks, runs `run` inside `catch_unwind`, and restores everything on `Err` or panic. That makes every command transactional. PhotoCraft's equivalent is `Session::execute(&mut self, id, Value)`. Its commands call `s.edit(label, |doc, active| …)`.

**Validation.** Each command parses its own `serde_json::Value` by hand. There is no schema. A test named `hostile_params_never_panic` (WordCraft) or `panic_hunt` (PhotoCraft) fuzzes every command with junk params.

**Undo.** Undo is a whole-document snapshot, not inverse operations. WordCraft's `Document.body` is `Vec<Arc<Block>>` and its style sheets are `Arc`, so a step costs one pointer per block. It adds typing coalescing (`typing_open`) and drag joining (`join_next_undo()`). PhotoCraft's `History { undo: VecDeque<HistoryState { doc: Arc<Document>, .. }>, redo, max_bytes }` relies on `Arc` tiles, so a snapshot is O(layers).

**How the UI observes state.** egui is immediate mode, so the UI simply reads `&Session` fields every frame. There is no event or observer layer. WordCraft's `Session` has 87 fields and 59 of them are `pub`.

**One path for UI, scripting and tests.** The ribbon, shortcuts, command palette, CLI (`wordcraft-cli run --cmd format.bold`), the TCP control channel (`engine.execute`, `ui.screenshot`) and MCP all call `run(id, params)`. Tests also drive keys through the same commands (`engine/src/tests/typing.rs`).

**Doc versus reality.** PhotoCraft's `docs/architecture.md` §4 describes a seam with `dispatch(...) -> JobHandle`, `CommandInvocation`, `schemars::Schema` params, an `arc-swap` `Arc<DocSnapshot>`, `events()`, `ViewModels`, a `Tool` trait, and crates named `photocraft-tools` and `photocraft-viewport`. **None of it exists.** There is no `dispatch`, no `CommandInvocation`, no Tool trait and no such crates. `arc-swap` is declared in workspace deps but unused. `ops` has no `Op`/`Transaction` types, only snapshot history. Treat that document as an early design, not a description of the code.

### 3. UI stack

- **Framework.** Both use **egui 0.37 / eframe on wgpu**, through the org's own forks of egui and winit pinned by rev in `[patch.crates-io]`. WordCraft's code handles `ImeEvent::DeleteSurrounding`, which suggests the fork adds IME features **[not audited]**.
- **Shared kit.** `craft-ui` holds egui components (tabs, docking, toolbar fitting, icon buttons, font stack). `craft-window` owns the title bar and frame. PhotoCraft uses a `craft` facade crate: "one feature per crate", re-exporting `craft::egui` plus a framework (`craft-ui-contract`, `-shell`, `-canvas`, `-widgets`, `craft-host`, `craft-theme`). These framework crates exist at PhotoCraft's pinned rev but not on craft-libs' default-branch tree **[unverified why]**. A `clippy.toml` `disallowed-types` entry bans `egui::ComboBox` in favor of `craft_ui::ComboBox`, which is a nice trick.
- **WordCraft text.** Document text does not use egui text. The engine is in-house: `layout` covers paragraph layout, line breaking (`unicode-linebreak`), bidi, pagination, tables, floats and hit testing, over `fonts` (skrifa outlines plus harfrust shaping). Layout is incremental ("an edit relayouts only what changed (1.4 ms on a 188-page document)", self-reported). It emits a display list. `render` rasterizes pages on the CPU with vello_cpu, caches them per page, and the egui canvas paints them as textures. PDF export walks the same display list. The caret and selection are engine `Selection` state. IME preedit and commit events from egui become engine commands (`ui-egui/src/keys/canvas.rs` and `engine/src/ime.rs`).
- **PhotoCraft text** uses parley 0.11.
- **Platforms shipped.** Packaging exists for Linux, macOS, Windows and FreeBSD, plus a web/wasm build (eframe web runner, WebGPU with WebGL2 fallback). **No iOS or Android.** No mobile packaging or cfg code was found.

### 4. Platform abstraction

There is no platform trait crate. OS code lives in the **app binary**, behind `cfg(target_os)` dependencies:
- macOS: objc2-app-kit, Apple events.
- Linux: zbus portals, wl-clipboard-rs, x11rb.
- Windows: windows, clipboard-win.
- All platforms: rfd for dialogs and arboard for the clipboard.

The app injects these into the UI through a struct of optional closures, `ui_egui::Services { pick_open: Option<Box<dyn Fn(&str) -> Option<String>>>, clipboard_text, set_clipboard_rich, print, download, … }`. The web app fills it differently. "Never break wasm" is enforced by `cargo xtask wasm`, which runs `cargo check --target wasm32-unknown-unknown` over the L0 to L5 crates. It is crude but effective, and it costs one struct per app.

### 5. Build setup (identical pattern in both)

- **Root `Cargo.toml`.**
  - `resolver = "3"`, globbed members `crates/*`, `apps/*`, `xtask`, plus `default-members`.
  - Every internal and external dependency is declared in `[workspace.dependencies]`.
  - `[workspace.lints]` is tiny: `rust.unsafe_code = "forbid"` and clippy `cognitive_complexity`, `too_many_arguments`, `wildcard_imports` = deny; `dbg_macro`, `todo` = warn. No pedantic.
  - Crate roots add `#![deny(clippy::unwrap_used, expect_used, panic, unimplemented, todo, unreachable)]`.
- **Profiles (both repos):**
  ```toml
  [profile.dev.package."*"]  opt-level = 2, debug = false
  [profile.dev]              opt-level = 1, debug = "line-tables-only"
  [profile.release]          lto = "thin", codegen-units = 16 (WordCraft) / 1 (PhotoCraft)
  ```
  PhotoCraft's comments record **measured** results:
  - `line-tables-only` "roughly halves link time and PDB size".
  - `[profile.test.package.photocraft-ui-egui] opt-level = 0` cut the Windows CI build from 18.9 to 15.4 min.
  - At opt-level 2 the craft UI framework "took 38 of the 77 build minutes … rustc shares no generic instantiations across crates at 2 (it does at 0 and 1)". So they drop about 25 framework crates to opt-level 0 or 1 in the test profile.
  - A `wasm-release` profile tunes opt-level per crate for size.
- **`.cargo/config.toml`.** Only `xtask` aliases, plus a Windows `/DELAYLOAD:opengl32.dll`. There is **no** mold, wild or lld setting, no cranelift, no `-Zthreads` and no sccache locally. They rely on the default lld on x86_64 Linux.
- **`rustfmt.toml`:** `max_width = 150` (WordCraft) or 160 (PhotoCraft), with `use_small_heuristics = "Max"`.
- **`clippy.toml`:** `allow-unwrap/expect/panic/indexing-in-tests`, `cognitive-complexity-threshold = 30`.
- **Not present:** `deny.toml`, `rust-toolchain.toml` and fuzzing infrastructure, except two cargo-fuzz dirs in PhotoCraft (`format`, `raw`).
- **CI.** Each repo's workflow calls `storytold/craft-common-actions/.github/workflows/gate.yml@main`. That workflow runs `cargo xtask ci` (fmt, clippy `-D warnings`, nextest 0.9.150, doctests, asset attribution, layers, wasm). It also uses rust-cache, optional **sccache** for workspace crates, nextest partition shards, and separate lint legs.
- **Tests.**
  - Each crate has a single integration binary (`tests/it/main.rs`).
  - egui_kittest UI tests run on a CPU canvas.
  - GPU tests sit in a nextest group capped at 4 and run on lavapipe in CI.
  - **CPU versus GPU parity tests exist and are real** (`crates/gpu/tests/it/parity.rs`: `special_eight_fill_matches_cpu`, …).
  - proptest is used only lightly (5 blocks in WordCraft).
  - Real-file corpora are fetched at sha256 pins.
  - **No committed golden images.** Screenshots are reviewed by eye.
  - WordCraft keeps a parity floor that only rises.
- **Agent docs.**
  - `AGENTS.md` per repo: house rules synced from `craft-contrib` with sha-stamped blocks, layering, "never crash", clean-room rules.
  - Agents work in parallel, each with its own `CARGO_TARGET_DIR` ("each target dir is about 10 GB").

### 6. Worth copying versus weak

**Copy:**
1. A layer table checked by an `xtask layers` test over `cargo metadata`, including "nothing below L6 may depend on egui/winit/rfd". This is the Rust equivalent of your oxlint import rules.
2. One command registry as the single API for UI, CLI, MCP and tests, with transactional `run` (snapshot, run, roll back on error). Add a fuzz-every-command test.
3. Persistent `Arc` structure for cheap snapshot undo. For a notes editor, `Arc<Block>` per block maps directly onto it.
4. A CPU reference renderer with parity tests against GPU.
5. A UI that receives platform services as injected values. An L0 to L5 wasm check in CI.
6. The **measured** profile tuning: deps at opt-level 2, `line-tables-only`, test-profile overrides, `tests/it/main.rs`, nextest groups.

**Weak or sloppy:**
1. Stringly typed commands with `serde_json::Value` params and a prose `params` hint. There is no compile-time checking, and each command hand-parses its params. Prefer a typed `enum Command` with serde for the wire format.
2. God objects:
   - WordCraft's `Session` has 87 fields, 59 of them `pub`.
   - `run_command` is about 230 lines despite "cognitive_complexity = deny" (threshold 30).
   - There are 117 `#[allow(clippy::too_many_arguments)]` in PhotoCraft despite the deny.
3. Two 100k to 250k-line crates where all the churn happens. `docs/architecture.md` says "split `algo` … once any module passes about 10k lines". `algo` is 93k. The rule was never applied.
4. Architecture docs that describe code that does not exist (PhotoCraft §4), and a WordCraft `layers.rs` comment copy-pasted from PhotoCraft ("`raster` builds on `color`…").
5. Comments everywhere: 11% of lines, many of them issue-number changelogs (`#3703`, `#582`) inside `Cargo.toml` and code. AGENTS.md files over 200 lines. No `deny.toml` despite a licence allowlist.
6. Very wide `max_width` (150/160).
7. Git-rev pins to forks of egui and winit across 20 repos. This is a heavy maintenance tax.

Overall these are productive, test-heavy agent codebases with real guardrails, and the shape is good. The interior quality is uneven: big files, drift between docs and code, rules declared and then `allow`ed.

## Part B: Rust style guide

**Candidates:**
- **Rust Style Guide / rustfmt.** The formatting standard. Non-negotiable; run `cargo fmt` defaults.
- **Rust API Guidelines.** Naming (`as_`/`to_`/`into_`, `iter`/`iter_mut`), common trait impls (`Debug`, `Clone`, `Default`), `C-` checklist. Library-facing, slightly dated, still the base.
- **Microsoft Pragmatic Rust Guidelines** (v2026.6, `microsoft.github.io/rust-guidelines`). Builds on the API Guidelines. Adds:
  - universal rules (e.g. M-UPSTREAM-GUIDELINES), library UX, resilience, unsafe/FFI, project layout;
  - an **AI section with an agent-condensed `agents/all.txt`**;
  - canonical errors as structs, `#[expect]` over `#[allow]`, panic only for bugs, a strong lint baseline.

  This is the most practical modern choice, and it fits agent-built code.
- **Google** (Comprehensive Rust, Chromium/Fuchsia/Android). Mostly unsafe and FFI policy (`// SAFETY:` justification, minimal unsafe, cxx for interop) and a preference for `cargo fmt` defaults. Useful for the unsafe policy only.
- **Zed.** A flat `crates/` (255 crates), `[workspace.lints]`, `anyhow` in app code, few macros. **Bevy.** Plugin-oriented, a strict `[workspace.lints]` (`unsafe_op_in_unsafe_fn`, `undocumented_unsafe_blocks`, `allow_attributes_without_reason`), and `config_fast_builds.toml`.
- **Errors.** Use **thiserror** enums in library and engine crates, one error type per crate, never boxed-dyn across public APIs. Use **anyhow** (or `eyre`) only at binaries and top-level glue. Keep it out of the engine.
- **Unsafe.** `forbid` workspace-wide. Allow it only in a named platform crate, set `deny` there, plus `unsafe_op_in_unsafe_fn`, and wrap each block in a tiny safe function whose name and types carry the invariant.
- **Modules and naming.**
  - `foo.rs` plus `foo/` (2018 style, no `mod.rs`).
  - Crate name equals folder name with a prefix (`nb-doc` in `crates/doc`).
  - Types are nouns, commands are verbs, no `get_` prefix.
  - Your 500-line cap pushes modules toward one concept per file, which is good.

**Recommendation.** Adopt rustfmt defaults, the API Guidelines and Microsoft Pragmatic Guidelines as the written guide, give agents its `agents/all.txt`, and enforce it with the lints below.

**No-comments rule and rustdoc.** Doc comments are comments, so you must not turn on `missing_docs`, `clippy::missing_errors_doc`, `missing_panics_doc`, `missing_safety_doc` or `undocumented_unsafe_blocks`. The last two would require `SAFETY:` comments, so encode the invariant in a safe wrapper's name and keep unsafe in a single exempt platform crate. `allow_attributes_without_reason` is fine: `reason = "…"` is a string in an attribute, but it is comment-like, so prefer having no allows at all. Generated rustdoc still works from signatures alone. Leave the `rustdoc::` lints at their defaults; they only matter if docs exist. Enforce "no comments" for Rust with a tiny xtask check that rejects `//` and `/*` outside string literals.

```toml
[workspace.lints.rust]
unsafe_code = "forbid"
unsafe_op_in_unsafe_fn = "deny"
unreachable_pub = "warn"
unused_qualifications = "warn"
unused_lifetimes = "warn"
elided_lifetimes_in_paths = "warn"
let_underscore_drop = "warn"
missing_debug_implementations = "warn"
rust_2018_idioms = { level = "warn", priority = -1 }

[workspace.lints.clippy]
all = { level = "deny", priority = -1 }
pedantic = { level = "warn", priority = -1 }
module_name_repetitions = "allow"
must_use_candidate = "allow"
missing_errors_doc = "allow"
missing_panics_doc = "allow"
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
todo = "deny"
unimplemented = "deny"
unreachable = "deny"
dbg_macro = "deny"
print_stdout = "deny"
print_stderr = "deny"
exit = "deny"
indexing_slicing = "warn"
string_slice = "deny"
get_unwrap = "deny"
mem_forget = "deny"
allow_attributes = "deny"
allow_attributes_without_reason = "deny"
as_conversions = "warn"
clone_on_ref_ptr = "warn"
rc_buffer = "warn"
str_to_string = "warn"
unused_result_ok = "warn"
wildcard_imports = "deny"
too_many_arguments = "deny"
cognitive_complexity = "deny"
large_futures = "warn"
cargo_common_metadata = "allow"
```

The `rust_2018_idioms` and `[workspace.lints]` priorities need Rust 1.74 or later. Every crate needs `[lints] workspace = true`.

`clippy.toml`:
```toml
allow-unwrap-in-tests = true
allow-expect-in-tests = true
allow-panic-in-tests = true
allow-indexing-slicing-in-tests = true
too-many-arguments-threshold = 5
cognitive-complexity-threshold = 15
too-many-lines-threshold = 50
disallowed-methods = [{ path = "std::thread::sleep", reason = "use the scheduler" }]
```

These thresholds mirror your TypeScript gate: params 5, cognitive 15, 50-line functions. Add `too_many_lines = "deny"` to the lints if you want the 50-line cap enforced.

`rustfmt.toml`: leave it empty or delete it (stable defaults, `edition` from Cargo). If you want, add `style_edition = "2024"`. Do not widen `max_width` to dodge the 500-line cap. The nightly-only `imports_granularity` and `group_imports` require a nightly rustfmt, so skip them unless you pin nightly for fmt.

## Part C: fast compilation, with evidence

**What the evidence says:**

1. **Crate splitting helps through parallelism and rebuild fan-out, not through count.** rustc compiles one crate largely serially in the frontend; codegen is split across `codegen-units`. More crates mean more parallelism, but only across *independent* crates. A deep chain such as `geom → doc → layout → engine → ui → app` serializes. A change at the bottom rebuilds every dependent, and a change in a 250k-line crate recompiles all of it, incrementally, but its frontend queries still run. matklad's "Fast Rust Builds" and "Large Rust Workspaces" give the guidance:
   - a flat `crates/` with a virtual manifest;
   - keep the graph wide, not deep;
   - put monomorphization and generics at the leaves;
   - avoid giant leaf crates;
   - one integration test binary per crate (`tests/it/main.rs`), because each test file is a separate link.

   The Craft repos show the failure mode: 20+ crates, but the churn lands in two giants, so incremental edits still recompile 100k to 250k lines.
2. **Costs of too many crates.**
   - Each crate adds a rustc process, metadata (`rmeta`) and link inputs.
   - Generic code is re-instantiated in each crate that uses it. With optimization at opt-level 2 and above there is no share-generics, which PhotoCraft measured.
   - Cross-crate inlining needs `#[inline]`.
   - Tiny crates with one or two files add overhead. Zed sets `codegen-units = 1` for single-file crates.

   In practice 30 to 300 crates is fine (rust-analyzer about 40, Zed 255, Bevy about 50). Thousands of micro-crates is not.
3. **Proc macros and heavy generic deps.** serde derive, clap derive, wgpu, vello and egui are slow because of monomorphization and macro expansion. Keep them out of the crates you edit most. Put `#[derive(Serialize)]` types in a leaf "wire" crate, or hand-write small impls. Zed builds its proc macros and `syn`/`quote` at `opt-level = 3`, because macros run during every build and optimizing them pays off.
4. **Profile tuning.**
   - Use `debug = "line-tables-only"` (stable since 1.71) or `"limited"` in dev. PhotoCraft measured that this roughly halves link time.
   - Use `split-debuginfo = "unpacked"` (Zed).
   - Build deps at opt-level 2 or 3 so tests and app runs are fast, while your own crates stay at 0 or 1 for fast incremental builds.
   - Set `[profile.dev.build-override]` to match, otherwise build-time deps compile twice (Zed's comment: "~400 crates twice").
5. **Linkers.**
   - rust-lld is the default on x86_64-unknown-linux-gnu since **1.90** (Rust blog, 2025-09).
   - mold is usually faster still on big binaries. wild is faster again but less mature.
   - For a large egui or wgpu binary, link time dominates incremental builds, so measure lld against mold on yours.
6. **Cranelift** (`codegen-backend = "cranelift"`) is still **nightly-only** (`rustc-codegen-cranelift-preview`). The 2026 project goal reports an average 10 to 15% per-crate gain over LLVM in codegen, and Zed's February 2026 benchmark showed about 5%. Worth trying on a nightly dev toolchain, not as a dependency.
7. **Parallel frontend** (`-Zthreads=N`) is still nightly. Nightly began enabling it by default in November 2026, ahead of stabilization (Phoronix, 2026-11-16; project goal 2026).
8. **sccache** helps CI and clean builds, not incremental builds. It does not cache incremental artifacts or linking. Craft CI uses it for workspace crates.
9. **cargo-hakari (workspace-hack)** fixes *feature unification thrash*. Building `-p a` and then `-p b` with different feature sets of a shared dep rebuilds it. Resolver 2 and 3 already separate dev, build and target features. Hakari helps big workspaces where you often build subsets; Zed does not use it **[from memory]**. A cheaper first step: always build the same set (`cargo build` with `default-members`) so features stay stable.
10. **Dynamic linking of a big dependency in dev** (Bevy's `dynamic_linking` feature: `bevy_dylib` as a `dylib`) turns relinking a huge static dependency into a cheap shared-library load. It is worth it only if one dependency dominates link time (egui plus wgpu might). It is dev-only and does not apply on iOS or wasm.
11. **nextest** runs test binaries in parallel, one process per test. Pair it with few test binaries.
12. **`cargo check` loops.** Use rust-analyzer or `bacon` for check-on-save, and give RA its own target dir so it never fights `cargo build`.
13. **Avoid `build.rs`.** It forces a compile, run and rebuild step and can invalidate on env changes. Craft uses it for embedding i18n and resources; prefer `include_bytes!`.
14. **Incremental** is on by default in dev. Keep it on. Use `cargo build --timings` (stable) to find the critical path.
15. **Newer cargo settings.** `build.build-dir` separates intermediates from final artifacts; I believe it is stable since 1.91 **[not re-verified]**. `hints.mostly-unused` (for crates such as the `windows` bindings) is still **nightly** (Inside Rust, 2025-07). The `-Zshare-generics` default (on at opt-level 0 and 1) is the reason PhotoCraft lowers opt-levels for test builds.

**Rule of thumb for crate granularity.** Split where the split buys one of three things:
1. **Rebuild isolation:** files that change often are kept away from heavy stable code (deps, macros, generics).
2. **Parallelism:** two crates that do not depend on each other.
3. **An enforced boundary:** layering, or no UI in the engine.

Aim for crates of about 2k to 20k lines and split anything above about 30k. Never create a crate below about 500 lines unless it is a boundary (types-only crates are fine). Keep the depth of the dependency DAG at about 6 or less, and keep the frequently edited UI and feature crates **at the top**, depending on stable lower layers. This is a measurable decision: check `cargo build --timings` after a one-line edit in the crate you edit most.

So "as many crates as possible" is wrong. "As many crates as give independent, stable boundaries" is right.

**Suggested layout:**
```
Cargo.toml (virtual)  crates/
  nb-geom nb-text-model (doc) nb-store (SQLite/SQL) nb-layout nb-render nb-engine (Session, commands, undo)
  nb-sync nb-transcribe nb-platform (traits) nb-platform-linux/-macos/-ios (impls, allow unsafe)
  nb-ui (widgets/canvas) nb-app (binary)  nb-cli  xtask
```
Use `[workspace.dependencies]` for everything and an `xtask layers` test. Keep heavy deps (wgpu, serde derive) out of `nb-text-model` and `nb-engine` where you can.

**Starter dev config (Linux):**
```toml
# Cargo.toml
[profile.dev]
opt-level = 0
debug = "line-tables-only"
split-debuginfo = "unpacked"
incremental = true

[profile.dev.package."*"]
opt-level = 2
debug = false

[profile.dev.build-override]
opt-level = 3
debug = false

[profile.dev.package.proc-macro2]
opt-level = 3

[profile.dev.package.quote]
opt-level = 3

[profile.dev.package.syn]
opt-level = 3

[profile.test]
inherits = "dev"

[profile.release]
lto = "thin"
codegen-units = 16
debug = "line-tables-only"

[profile.dist]
inherits = "release"
lto = "fat"
codegen-units = 1
```
```toml
# .cargo/config.toml
[target.x86_64-unknown-linux-gnu]
linker = "clang"
rustflags = ["-C", "link-arg=-fuse-ld=mold"]

[alias]
xtask = "run -p xtask --"
```
Optional nightly-only experiment, kept in a separate config you pass with `--config`:
```toml
[unstable]
codegen-backend = true

[profile.dev]
codegen-backend = "cranelift"

[build]
rustflags = ["-Zthreads=8"]
```

Pin stable in `rust-toolchain.toml` with `components = ["rustfmt", "clippy"]`. Use nextest. Use sccache in CI only. Benchmark lld against mold with `--timings` before committing to either.

## Sources

- https://github.com/storytold/wordcraft (`Cargo.toml`, `AGENTS.md`, `docs/architecture.md`, `crates/engine/src/{lib.rs,session.rs,session/run.rs,session/history.rs}`, `xtask/src/layers.rs`, `crates/ui-egui/src/services.rs`)
- https://github.com/storytold/photocraft (`Cargo.toml` profile comments, `AGENTS.md`, `docs/architecture.md`, `docs/development.md`, `.config/nextest.toml`, `crates/engine/src/cmd.rs`, `crates/ops/src/lib.rs`, `crates/gpu/tests/it/parity.rs`)
- https://github.com/storytold/craft-libs (`crates/ui/README.md`, `crates/craft/README.md` at rev 18ffc075), https://github.com/storytold/craft-common-actions (`gate.yml`)
- Zed: https://github.com/zed-industries/zed/blob/main/Cargo.toml, `.cargo/config.toml`
- matklad: https://matklad.github.io/2021/09/04/fast-rust-builds.html, https://matklad.github.io/2021/08/22/large-rust-workspaces.html
- https://blog.rust-lang.org/2025/09/01/rust-lld-on-1.90.0-stable, https://blog.rust-lang.org/2025/09/18/Rust-1.90.0/
- https://rust-lang.github.io/rust-project-goals/2026/improve-cg_clif-performance.html, https://rust-lang.github.io/rust-project-goals/2025h2/production-ready-cranelift.html
- https://rust-lang.github.io/rust-project-goals/2026/parallel-front-end.html, https://www.phoronix.com/news/Rust-Nightly-Parallel-Frontend
- https://blog.rust-lang.org/inside-rust/2025/07/15/call-for-testing-hint-mostly-unused
- https://microsoft.github.io/rust-guidelines (and `/agents/all.txt`), https://rust-lang.github.io/api-guidelines/, https://doc.rust-lang.org/style-guide/, https://google.github.io/comprehensive-rust/
- Bevy fast builds: https://bevy.org/learn/quick-start/getting-started/setup/ (`dynamic_linking`, `config_fast_builds.toml`), not re-fetched in this session
