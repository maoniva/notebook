# Tasks and tools

Every command, with what it does in full. `AGENTS.md` lists them in one line each. Run them from the repository
root; the tasks are named in `.ltconf`, and `docs/machines.md` says which machine each needs.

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

