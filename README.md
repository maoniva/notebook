# Notebook

An app for writing notes that read as one continuous scroll. This repository rebuilds it in Rust: one codebase that
lays out, draws and edits a notebook itself, behind a thin host per platform.

**Status:** the plan is written and nothing is built yet. Phase 0, the foundations, is next. While it is in
development the app is called "Notebook Rust" and keeps its data apart from the earlier apps.

## Where things are

| File | What it holds |
|---|---|
| `GLOSSARY.md` | The words for what Notebook is |
| `docs/architecture.md` | How the code is divided, and the rules that keep it that way |
| `docs/roadmap.md` | The phases |
| `docs/not-yet.md` | What is deliberately unbuilt |
| `docs/adr/` | Why the large choices were made |
| `docs/research/` | How the earlier apps behaved, and a survey of Rust libraries |
| `AGENTS.md` | The rules for anyone, person or agent, who changes this repository |
| `assets/` | The bundled fonts and the app icon |

Work is tracked in this repository's GitHub issues.

The earlier versions (the Swift app, the Solid rewrite and the TypeScript editor) are in `maoniva/notebook-v0`.
