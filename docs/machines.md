# The machines

What an agent needs to know to build, test and run things on the Linux machine and on the Mac. Each fact was true
when written; check it still holds before relying on it, and fix this file when one no longer does.

## Both machines

- Run every build, test and other heavy command through `livetree task`, for example
  `livetree task --heavy -- cargo test`. Read `livetree task --agents-md` once: it explains queueing, exit code 75
  and the quiet lease for speed measurements. Several agents build at once, so expect to wait.
- `livetree` runs only inside a git worktree. To run something in a scratch folder under `/var/tmp`, start
  `livetree` from your worktree and `cd` inside the command:
  `livetree task -- sh -c 'cd /var/tmp/notebook-rust/<behaviour> && ./run.sh'`.
- A `git push` runs no checks: git runs no hooks of this repository. GitHub runs `verify`, `drive`, `end-to-end`,
  the sync Worker's tests when sync changes, the commit-message check and the instruction counts on every pull request
  (`.github/workflows/checks.yml`), fewer on one that changes only docs (`docs/tasks.md`), and a pull request merges only when they pass. A job there takes longer than
  here: the runners have 4 cores. When one fails, read its log (`gh run view <run> --log-failed`) and rerun only
  the failing test or script here.
- To wait for a long command, run it in the background and wait on it (`t3_background_wait`, loaded through
  ToolSearch first), or wait for a condition with Monitor and an `until` loop. A plain `sleep` is refused.
- Scratch data, experiment code, generated libraries and large build folders go under `/var/tmp/notebook-rust/`,
  in a folder named after the behaviour or crate the work is about, never after a ticket (`CODING_STANDARDS.md`,
  "Names"): `/var/tmp/notebook-rust/<behaviour>/`.
- Each worktree's tests, scripts and tools write what a run makes under a folder of that worktree's own,
  `/var/tmp/notebook-rust/worktrees/<worktree>/` (`docs/tasks.md`, "What each task leaves on disk"), so a clean-up
  there reaches no other worktree's runs. In what is still shared, `/var/tmp/notebook-rust/` outside your own
  worktree's folder, such as `generated-libraries/` and `runtime/`, remove only a folder you name in full, never by a
  pattern such as `scripts/3*`. On 23 November 2026, before each worktree had its folder, one such clean-up ran during
  another worktree's `drive` and removed the folders of the scripts it was running.

### Stopping what you started

- Stop a job you queued or started with `livetree jobs stop <token>`; `livetree jobs` lists them with their tokens.
- Stop a process you started by its id, or by its process group when it starts others (`kill -- -<group id>`),
  never by a pattern: `pkill -f` matches its own shell, which then exits with 144, and any other agent's process
  of the same name, such as another worktree's `wrangler dev`.
- A queued job builds the tree as it is when the job starts, not when it was queued: leave the sources whole while
  a job of yours waits, or it compiles a half-written edit.
- `gdb` and `strace` cannot attach to a running process as the agent's user, because
  `/proc/sys/kernel/yama/ptrace_scope` is 1 on the Linux machine. To see where a hung test stands, attach as root,
  which the setting leaves free: `sudo gdb -p <process id> -batch -ex "thread apply all backtrace"`. Or start the
  program under `gdb` or `strace` in the first place.
- A quiet lease (`livetree quiet acquire`, which the speed tasks take) blocks every agent's heavy and medium jobs
  from starting while it is held, and nothing else: jobs already running finish first, which the lease waits for
  (`--drain-max`), so one stalled job holds it back; light jobs, and processes outside `livetree` such as a Worker
  left running or the owner's own programs, still run under it. Read the load average beside a measurement before
  trusting it. Take the lease only for a measurement, inside a `livetree task` job, and never for a build or a test.

## The Linux machine

- The processor clocks down between frames, so the same work took from 3 to 11 ms after an idle moment. `livetree task
  speed` and `drawing-scenarios` hold the `performance` power profile while they hold the quiet lease, through
  `powerprofilesctl launch`, which gives it up when the run ends or is killed, and there the same work took 3 to 5 ms
  (26 December 2026). Hold it for a measurement made by hand: `powerprofilesctl launch -p performance <command>`. The
  times are then those of the code: a person's first frame after a pause can take longer.
- A quiet lease does not hold back work started outside `livetree`, such as another project's development server, and
  such work can double a time. `livetree task speed` says when a measurement met any.
- 12 cores, 15 GB of memory, Intel UHD 630 graphics. `sudo` needs no password. `tools/setup-linux.sh` installs what
  the machine lacks. Other agents may hold the `apt` lock: pass `-o DPkg::Lock::Timeout=600`.
- The one real display is the owner's and is asleep, and `livetree` will not wake it, so a display lease
  (`--requires-display`, or `requiresDisplay` in `.ltconf`) is never granted and waits without end. A program run
  under a virtual screen of its own (`Xvfb`, or a headless GNOME session) needs no lease: run it as an ordinary
  `livetree task`. The `screenshot`, `drive`, `input-method`, `window-place`, `clipboard`, `end-to-end` and `speed`
  tasks do this already.
- `livetree task drive`, `screenshot`, `input-method`, `window-place`, `clipboard` and `end-to-end` each write to a
  folder of their own for each run, `/var/tmp/notebook-rust/worktrees/<worktree>/<task's folder>/<time>-<process>/`,
  so runs at once in one worktree or in several do not touch each other (`docs/tasks.md`). Each prints its folder.
- The program draws on the graphics card through Vulkan. Under Xvfb the Intel card cannot present (no DRI3, Mesa says
  "No DRI3 support detected"), so the program draws with the software driver, lavapipe, and its frame log says
  `drawing with the software driver`. To use the card, run a headless GNOME Shell (`gnome-shell --wayland --headless
  --virtual-monitor WxH --wayland-display <name>`) on a session bus of its own, as `input-method` and `speed` do.
  Its traps:
  - Start the session bus itself with the session's `XDG_*` folders in its environment (`dbus-run-session` under
    `env`, or `dbus-daemon` given them): the services it starts, dconf among them, take their folders from the bus,
    not from the caller, so a `gsettings set` otherwise writes the owner's own `~/.config/dconf`.
  - A Wayland socket's path must fit in 108 bytes: keep `XDG_RUNTIME_DIR` short, not under a worktree.
  - Leave out `--no-x11` for X11: Xwayland's display is in the shell's log (`Using public X11 display :N`) and its
    `XAUTHORITY` is `$XDG_RUNTIME_DIR/.mutter-Xwaylandauth.*`.
  - IBus names its address file after `WAYLAND_DISPLAY`, so run `ibus` with it set, also for an X11 client.
  - `xdotool` reaches no window there, which has no keyboard focus from it. Send input through Mutter's
    RemoteDesktop interface (`tools/remote-desktop-input.py`), from one process for the whole session: a new
    session's keyboard loses an X11 client's composing, and a new pointer reaches a window only after it moved in it.
  - The shell opens in its overview: press Escape first. The pointer starts in the top left corner, the hot corner,
    so its first move opens the overview again: turn hot corners off with `gsettings set
    org.gnome.desktop.interface enable-hot-corners false` on the session bus before starting the shell.
  - A window too large for the virtual monitor is maximised: give the monitor room for the window and the top bar.
- Generated libraries are kept in a folder per library file version,
  `/var/tmp/notebook-rust/generated-libraries/version-<n>-<tables>/`, where `<tables>` is the fingerprint of the
  tables a new file is made with (`library_file_tables_fingerprint`), so a branch that raises the version makes its
  own, and so does a branch that took the same version number for other tables.
- systemd-tmpfiles deletes a file under `/var/tmp` 30 days after it was last used, file by file. What must last, such
  as the iOS SDK copied from the Mac, lives in the home folder instead (`~/.local/share/notebook-rust-apple/`).

### Build folders

- Each worktree has its own `target` folder. Built cold, the test programs take about five minutes (294 s, 278 crates,
  6.7 GB). Run `tools/warm-worktree.sh` first in a new worktree: it makes a reflink copy of each build folder of the
  primary checkout's `target`, `debug`, `release` and each other target's, such as `aarch64-apple-ios/debug`, in about
  5 s, which owns no disk of its own until it builds, then trims from the copies every build the latest builds of the
  workspace's crates do not reach, in about 6 s more. Its first build then compiles only the workspace's own 22
  crates, whose paths differ from the primary checkout's: about 20 to 50 s, and about 5 GB of its own after a
  `verify`. Every crate from the registry stays fresh. A branch whose `Cargo.lock` differs from the primary checkout's
  compiles what changed on top. Run again, it keeps each folder that is there and copies the others; it holds cargo's
  locks in each source folder while it copies that folder, so a build there waits a few seconds; and where no reflink
  copy can be made it refuses rather than copy for real.
- Measured on 21 November 2026 in new worktrees at load averages of 8 to 12 on 12 cores: `livetree task verify`
  took 343 s with only `target/debug` copied, 232 s of it the architecture's checks compiling for iOS, macOS, the
  web and Android, and 153 s with every folder copied, 31 s of it those checks; `cargo build --release -p
  notebook-desktop` compiled 251 crates in 186 s from cold and 18 in 10 s from the copy. On 5 December 2026, after
  the Linux host moved to Skia and vello, wgpu and naga were removed (#306), the same build from cold, into an empty
  `CARGO_TARGET_DIR` under `/var/tmp` through `livetree task --heavy`, compiled 249 crates in 148 s and 141 s at load
  averages of 7 to 12.
- `.ltconf` runs it as `livetree init`'s script, which T3 Code runs for each new worktree of this project.
- `livetree init` reads the `init` section from the primary checkout's `.ltconf`, `/home/avinoam/code/notebook-rust`,
  not the worktree's own, while `livetree task` reads the worktree's. Keep the primary checkout on `main`, fast-forwarded
  to `origin/main`: on 2 December 2026 it was switched to a `main` from before the `init` section, and every
  `livetree init` then failed with ".ltconf must define an init section".
- The disk is btrfs, mounted `noatime`, so a file's access time says nothing about its use, and tools that trim by
  it, such as `cargo sweep`, would remove builds still in use. Cargo keeps every build of a crate it ever made, one
  for each set of dependencies, so a `target` grows without end: the primary checkout's reached 42 GB in two days,
  32 GB of it builds nothing reaches. `tools/trim-build-folders.py` removes those, from cargo's fingerprints, and
  the systemd user timer `notebook-rust-trim-build-folders.timer` runs it every day at 04:00 on every worktree.
  `systemctl --user list-timers` shows it, and `journalctl --user -u notebook-rust-trim-build-folders` its reports.
  `tools/trim-build-folders.py --dry-run` reports what it would remove now. Files a reflink copy shares with another
  `target` free no space until the other copy lets them go too.
- There is no shared compile cache: sccache was measured and left off (`docs/open-questions/0002-shared-compile-cache.md`).

### Building the iPhone app and the Mac app on Linux

- `tools/mac-app-linux.sh build` builds and bundles the Mac app here, with no Mac, after
  `tools/setup-apple-linux.sh macos`; `tools/mac-app-linux.sh install <library>` then copies it to the Mac over
  `ssh` and installs it (`docs/installing.md`). The macOS SDK is beside the iOS one, under the same permission.
- `tools/share-iphone.sh` builds, signs and shares the iPhone app here, with no Mac, after
  `tools/setup-apple-linux.sh ios` (`docs/installing.md`). Apple's SDK and the owner's signing key are on this
  machine with the owner's permission; keep both, and the link, out of the repository, commits, issues and logs.
- `cc-rs` refuses an `SDKROOT` with `..` in it and then fails looking for `xcrun`: give it a plain absolute path.
- Built without `-platform_version`, `rust-lld` records an SDK version of its own in the binary in place of the SDK's,
  and iOS and AppKit then give the app older behaviours. It was 17.0 for iOS and 13.0 for macOS when it was measured,
  while the least iOS version was 17.0. `tools/build-apple-linux.sh` passes `-platform_version`, with the lowest system
  version a build on the Mac records: 17.4 for iOS, and Rust's default, 11.0, for macOS.
- `rcodesign verify` reports a CMS error on every ad hoc signature, also a valid one: only the Mac's `codesign`
  checks the Mac app's signature in full.
- The Mac's `tar` writes `SCHILY.fflags` headers, and GNU `tar` warns once for each unless given
  `--warning=no-unknown-keyword`.

### Tailscale on Linux

- `tailscale` is on the `PATH`, and this user is Tailscale's operator, so `tailscale serve` needs no `sudo`. The
  machine's name on the tailnet is the first of `CertDomains` in `tailscale status --json`.
- The owner's Serve entries are on ports 443, 4443, 8443 and 10443: leave them exactly as they are. Foreground
  sessions (`Foreground` in `serve status --json`) come and go as other agents' previews start and stop.
  `tools/share-iphone.sh` uses 47443 to `127.0.0.1:47480`, as on the Mac. Never use Funnel.

## The Mac

`ssh avinoam.local`. The owner shares it and may be using it: use it only for a ticket that needs the Mac, never
stop or close anything of the owner's, and do every part that needs no Mac on Linux first. If the Mac stops
answering or is too busy, finish the Linux part and say exactly what is left for the Mac.

### A checkout there

`tools/sync-mac.sh <folder>` checks the current branch out on the Mac in a folder under `/var/tmp/notebook-rust/`,
for example `/var/tmp/notebook-rust/<behaviour>`. Run again, it moves that checkout to the branch's new commit and
leaves its `target` folder. `tools/sync-mac.sh --work-tree <folder>` copies the files as they are, with what is not
committed, into a checkout made the first way, for a quick try.

The Mac cannot resolve `index.crates.io`, so builds there are offline, from crates vendored in
`/var/tmp/notebook-rust/vendor` and named by `/var/tmp/notebook-rust/.cargo/config.toml`, which every checkout under
`/var/tmp/notebook-rust/` picks up. The script vendors again whenever `Cargo.lock` has changed. It copies Skia's prebuilt files
for the Mac, the iPhone and the simulator to `/var/tmp/notebook-rust/skia-binaries` too, and the same file points
`SKIA_BINARIES_URL` there (`tools/skia-binaries.sh`). A checkout synced
from an older `Cargo.lock` may then miss a crate: sync it again.

### Shell and toolchain

`. tools/mac-env.sh`, from the checkout's root, sets the `PATH` to build with: the pinned toolchain first (the Mac's
`~/.cargo/bin/cargo` is a plain cargo that ignores `rust-toolchain.toml`), then `livetree`, Homebrew and `idb`,
none of which is on an `ssh` command's `PATH`.

### Building

- A `--heavy` job can wait without end for memory while the owner's apps run. Build with
  `livetree task --medium -- cargo ... -j 2` (about 70 s for a release build of the desktop program).
- Signing for the iPhone needs the login keychain, which an `ssh` shell cannot use: run it through
  `tools/in-login-session.sh`. `docs/installing.md` has the whole install sequence.
- The Mac app the owner opens is built on Linux and installed over `ssh` (`tools/mac-app-linux.sh`), so a busy Mac
  does not hold it up. What it keeps there is in `/var/tmp/notebook-rust/mac-app-from-linux/`.

### What an agent cannot do there

- `livetree` there grants no quiet lease, even to a job of its own: `livetree quiet acquire` answers that the process
  is not inside a running job (26 December 2026). `tools/speed-mac.sh` and `tools/drawing-scenarios-mac.sh` take none
  and lease the display alone instead, so other agents' builds may start beside them: read the load average before and
  after. `tools/graphite-comparison.sh` asks for one, so it stops there until `livetree` is mended.
- Agent sessions lack the Accessibility and Screen Recording permissions: no synthetic scroll or key events to a
  macOS app, and no `screencapture` of another app's window. Only the owner can grant them, in System Settings.
  The app saves its own frames and takes scripted input instead (`docs/design/driving-a-host.md`).
- A window opens only on the display the owner marked for agents (`livetree display` lists it as `agent`: the
  built-in display, 60 Hz at a scale of 2), never on the owner's own. Lease it with
  `livetree task --requires-display agent [--exclusive] -- <command>`, add `--exclusive` for a timing run, and set
  `HOST_WINDOW_REGION` from the lease's `LIVETREE_DISPLAY_REGION`: the macOS host opens its windows in that
  region. `tools/mac-agent-display.sh` does both, and checks each window with `livetree display check --pid`; the
  tools below use it. LiveTree cannot move an `ssh` session's windows itself, which lacks Accessibility. Open a
  window only when an acceptance criterion needs it, close it afterwards, and never run the desktop program's tests
  in a way that opens a window.
- **Never take the owner's keyboard or clipboard.** On 30 December 2026 the owner lost keystrokes to menus an agent
  opened from its own window while they typed in another app: an `NSMenu` that tracks takes the keyboard of the whole
  session. For every window an agent opens there:
  - Nothing takes the keyboard: do not activate the app, make its window key or leave a menu tracking. Read the
    `NSMenu` the app builds, choose with `performActionForItemAtIndex:` without opening it, and hand keys to your own
    window.
  - A step that needs the app active or a menu truly open runs only after 10 minutes with no input
    (`wait_until_the_mac_is_unused` in `tools/mac-agent-display.sh`). When the wait runs out, leave the step out and
    say it was not tried.
  - During such a step watch for real input: `CGEventSourceSecondsSinceLastEventType` with
    `kCGEventSourceStateHIDSystemState`, which events posted inside your own program leave alone. At the first, close
    the menu and quit. Keep the step to a few seconds, and end the program between two. The one exception is
    `tools/menu-openings-mac.sh`, which does not watch yet (`docs/not-yet.md`).
  - Use a private pasteboard (`pasteboardWithUniqueName`), never the general one. Tell the owner if a step
    overwrote theirs.

### What an agent can drive there, and what needs the owner's hand

- `livetree task drive [-- <script-name> ...]` on the Mac runs the scripts through the macOS host's driven window
  (`tools/drive-mac.sh`): one window per script on the leased agent display, which ignores the mouse, never takes
  the keyboard and closes when its script ends. It draws at the scale the script names, 1, and in its appearance,
  with Skia on Metal and glyphs by Core Text, so every comparison with a stored image, which holds FreeType's glyphs,
  is skipped there and counted in the last line (`docs/design/scripts.md`, "Stored images"). A script whose app area
  is taller than about 860 points fails there: the display has 900, and `AppKit` keeps the window inside it.
- `host-ios`'s tests have to be started inside the simulator, or they stop with "DYLD_ROOT_PATH not set": `livetree
  simulator run --light --wait -- sh -c 'CARGO_TARGET_AARCH64_APPLE_IOS_SIM_RUNNER="xcrun simctl spawn
  $LIVETREE_SIMULATOR_UDID" cargo nextest run --locked -p host-ios --target aarch64-apple-ios-sim'`.
- The iPhone app's own controls have no accessibility labels in the simulator, so a scenario presses them by place.
- 8 of `drawing-skia`'s processor tests fail on the Mac, on the commit before #302 and after it alike: the stored
  image tests of glyphs, the variable font tests, a scaled group's shadow and two Noto Color Emoji tests, which
  hold pixels drawn on Linux. Read those 8 failures as known; the tests of drawing on Metal are
  `host-apple`'s, in `tests/layer_drawing.rs`.
- `notebook-script-driver`'s test `a_script_asking_for_reduced_motion_is_not_run_and_says_so` fails on the Mac: its
  script is for `linux desktop` alone, so the driver there turns it away for its host abilities before it reaches
  reduced motion.
- `tools/sync-mac.sh` copies the vendored crates with `rsync --checksum`: compared by size and time alone, as plain
  `rsync -a` does, a vendored file differed on the Mac on 4 December 2026 although the copy on Linux was right, and
  every build there failed with "the listed checksum ... has changed".
- From a batch started with `nohup`, `livetree task drive` fails before running any script: it refuses to nest the
  display lease `tools/drive-mac.sh` takes inside its own task. Run `tools/drive-mac.sh [script-name ...]` directly
  there, which leases the display itself.
- `tools/compare-scrolling-mac.sh [scroll ...]` runs a scroll on the program and on `NSTextView` and prints where
  their traces differ (`docs/design/driving-a-host.md`, "Scroll traces on macOS"). It plays trackpad drags, wheel
  clicks, drags past either end and a drag of the scroll bar's knob inside the program, with no permission, on the
  agent display, leased alone. Numbers from different displays do not compare: say which display, refresh and
  scale a number was taken on.
- The owner's main display runs at 75 Hz and the agent display at 60 Hz (5 December 2026). A display link for a
  window on the agent display reports its 60 Hz refreshes but calls back on the 75 Hz display's beat, and AppKit's
  display cycle, which lays the program out and applies a wheel's scroll, follows the same beat: input a timer plays
  between two beats waits up to 13 ms for the next (`docs/speed-measurements.md`, #501).
- Momentum needs the owner's hand: `NSScrollView` ignores momentum it did not make. The owner runs
  `tools/compare-scrolling-mac.sh by-hand`, which opens its windows on the owner's own display with no lease,
  scrolls each of the two windows with the trackpad and closes it with its red button.
- Before a speed run, see that the Mac is on its charger (`pmset -g batt`) and that nobody is using it (`HIDIdleTime` in
  `ioreg -c IOHIDSystem`, and `ps -Ao pcpu,comm -r`). `tools/speed-mac.sh` warns of a Mac on battery.
  `docs/speed-measurements.md` ("At the end of the sidebars' new layout") has runs that were in doubt for it.
- Before a run that opens a window, check that the owner is not using the program: `pgrep -x notebook-desktop`.
  Never stop it.
- A first launch after an install is measured by emptying `com.apple.metal` and `com.apple.metalfe` in
  `$(getconf DARWIN_USER_CACHE_DIR)`, the Metal shader caches every unbundled program shares, as
  `tools/speed-mac.sh` and `tools/first-use-mac.sh` do; any other unbundled program's next launch compiles its
  shaders again too. Never empty the app's own folders in `tools/protected-data-folders.txt` for it.
- On 5 December 2026, partway through a run of `tools/first-use-mac.sh`, the windows of several launches in a row
  opened on the owner's display although `HOST_WINDOW_REGION` named the agent display, and the next run, on the
  same code, kept every window on the agent display; the cause is not known. The tool now stops the whole run at
  the first window `livetree display check` finds elsewhere: watch a measurement's first launches all the same.
- A file copied to a checkout on the Mac with `rsync -a` keeps its time on Linux. Copied after the Mac built, it
  can be older than that build, and cargo then builds without it: `touch` what was copied, or copy everything at
  once with `tools/sync-mac.sh --work-tree`.
- The macOS host draws on the graphics card, which gives no drawable to a window that cannot be seen. A window
  opened over `ssh` belongs to an app that is not active, so other windows can cover it. A covered window presents
  only its first frames, and its frame log says `frame not presented: ... status=Occluded`; it draws its frame
  again once it can be seen.
- A batch started over `ssh` keeps running on the Mac after the connection drops. Run a long one with `nohup`, poll
  a line it prints at its end, and check `pgrep -fl` for your own runs before starting another.

### Tailscale on the Mac

- The command line is `/Applications/Tailscale.app/Contents/MacOS/Tailscale`, which is not on any `PATH`.
- The Mac's name on the tailnet is the first of `CertDomains` in `tailscale status --json`. Two Serve entries of the
  owner's are keyed by an older name of the Mac, on ports 10000 and 8443: leave them exactly as they are.
- Port 443 is held by a foreground Serve session that is not ours (`Foreground` in `serve status --json`):
  `serve --bg --https=443` fails with "foreground listener already exists for port 443". Serve to the tailnet takes
  other HTTPS ports; `tools/share-iphone.sh` uses 47443. Never use Funnel, which would publish to the internet.
- This Linux machine (`thinker`) is on the tailnet, so a link served from the Mac can be fetched from here.

### The iOS simulator

- `livetree simulator` allows two iOS simulators at once and leases only its own, so two agents can each run scenarios.
  Drive one with `xcrun simctl` and `idb` inside `livetree task --requires-display`.
- Run scenarios from Linux with `tools/run-ios-scenarios.py run --library <file> <scenario>...` (`docs/tasks.md`). It
  waits for the Mac, on battery or not, builds the app there, gives each scenario a lease of its own and keeps it, goes
  on when the connection drops, and brings the results back. Give it a script of your own for a look at one screen.
- `livetree simulator run` takes `--light`: without it the job waits for more memory than the Mac has free while the
  owner's apps run. Its lease ends 20 minutes after the last `livetree simulator` action, whatever `simctl` and `idb`
  do meanwhile, and stops the command: a command of your own that runs longer calls `livetree simulator keepalive`
  every few minutes.
- Two runs of one scenario at once, in two simulators, share its log under `~/Library/Caches/`, and the first to end
  removes the other's.
- The Mac's `python3`, which the scenarios' scripts run on, is 3.9.6 (30 December 2026). These pass on Linux and fail
  on the Mac: `zip(..., strict=True)`, `match`, and `X | None` in a class or a function without `from __future__ import
  annotations`.
- `simctl launch --stderr=<path>` cannot write under `/var/tmp`; write under `~/Library/Caches/` instead.
- `simctl launch --stderr=<path>` adds to a file already at `<path>` rather than starting it again: remove it before a
  launch whose frame log is read alone, or the lines of earlier launches come first.
- `idb ui tap` starts a process for each tap, so two taps run one after the other come too far apart for a double
  tap. Two started in the background 0.12 s apart land as one, and select a word with the platform's highlight and
  handles (6 December 2026):
  `idb ui tap --udid "$udid" <x> <y> & sleep 0.12; idb ui tap --udid "$udid" <x> <y> & wait`.
- `xcrun simctl pbcopy <udid>` puts text on the simulator's clipboard, and a second tap on the caret shows the app's
  toolbar with Paste: the way to put colour emoji in, which `idb ui text` does not type.
- A simulator new to the pool shows iOS's one-time tips, such as the one for undoing with three fingers, which failed
  `s27` on its first run. Open the picture, and run the scenario again (29 December 2026).
- An app launched while iOS counts a hardware keyboard as attached shows no on-screen keys (`keys: []`), whatever the
  app did. iOS did so after `hw:` or `chord:`, and in a simulator that had just started. `hid.sh` now disconnects it
  after those steps and `scenario.sh launch` before each launch. If keys are still missing, look for `Setting keyboard
  minimized = YES` in the simulator's log (`xcrun simctl spawn <udid> log show`) before you look at the app (29 December
  2026).
- `chord:` with Shift or Command loses the modifier in every launch of the app but the first after the simulator's input
  server started: Shift+Tab comes as Tab, and ⌘→ not at all, with the caret in the text too. Call
  `hear_modifiers_again` (`tools/ios-scenarios/env.sh`) before the launch that needs one (30 December 2026).
- Leave the simulator as you found it: uninstall what you installed, and delete your build folders, since the Mac's
  data volume is small.
