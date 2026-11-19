# The walking skeleton on macOS and in the iOS simulator

What ticket #20 ran on the Mac on 19 November 2026: the skeleton on macOS through the shared desktop host, and in
the iOS simulator through the new iOS host, with the cold open and scrolling measured on each. Apple platforms have
no speed budgets (ADR 0010); these numbers are reported, not checked.

## Verdict

- **iOS: works.** The app opens the large generated library in the simulator, draws it on the processor at the
  screen's scale of 3, and scrolls it with `UIScrollView`'s own momentum. Not one frame of 1,241 went
  over 16.7 ms while swiping fast. The cold open is about 890 ms from `simctl launch`, of which the app's own part is
  under 10 ms: UIKit takes about 420 ms in the simulator before the app delegate hears that it launched.
  Screenshots of the first screen and after a swipe: `apple-skeleton/ios-first-screen.png` and
  `apple-skeleton/ios-scrolled.png`.
- **iOS: `KeepAnchor` works on `UIScrollView`.** Setting `contentOffset` while it decelerates keeps the momentum
  going from the new offset (`docs/design/host-contract.md`, "Settled by the iOS skeleton").
- **macOS: opens, and scrolls when the owner scrolls it.** The program opens the large generated library in a
  window and presents frames at the Retina scale of 2, with a cold open of about 185 ms. Scrolling it and taking a
  screenshot of it could not be done from an agent's session: macOS refuses both posting input events and capturing
  another app's window without the Accessibility and Screen Recording permissions (`CGPreflightPostEventAccess` and
  `CGPreflightScreenCaptureAccess` both `false`, over ssh and inside a `livetree task`). Granting them is the
  owner's choice in System Settings. On 19 November 2026 the owner opened the app installed in `/Applications`,
  scrolled it by hand and took `apple-skeleton/macos-scrolled.png`: it works and scrolls. The owner found two
  things to change in Phase 1, both rows in `docs/not-yet.md`: the notebook does not bounce at an end as macOS
  scroll views do, and the window has a title bar that should not be there.
- **The test suite passes on the Mac**: 234 of 234 under `livetree task test`, the exact stored image tests
  included, so the processor renderer gives the same pixels on the M1 as on x86.

## Numbers

| Measurement | macOS (1200 × 900 window, scale 2) | iOS simulator (375 × 812 points, scale 3) | Linux budget, for comparison |
|---|---|---|---|
| Cold open, first launch on a library file, median of 10 | 182 ms (126 to 195) | 887 ms (878 to 904) | 70 ms |
| Cold open, later launch, median of 10 | 185 ms (177 to 196) | 886 ms (849 to 895) | 50 ms |
| From the program's start to the first frame, a later launch | 167 ms | 505 ms | |
| Frames over 16.7 ms while scrolling fast | not measured | 0 of 1,241 | 0.5 in 100 |
| A frame while scrolling, median (app, image, presenting) | not measured | 4.6 ms (0.03, 3.2, 1.0); 99th percentile 7.0 ms, slowest 9.0 ms | |

A cold open is measured from just before the program is spawned (macOS) or `xcrun simctl launch` is called (iOS)
to the `unix_ms` of the frame log's `frame 1 presented`, as `cargo xtask speed` does on Linux. Where the time goes
on a later launch, from the program's start:

| Moment | macOS | iOS simulator |
|---|---|---|
| The app made (fonts and fingerprint, storage thread started) | 1.1 ms | 0.4 ms |
| The event loop made (macOS) or the app delegate told it launched (iOS) | 68 ms | 421 ms |
| The window opened | 155 ms | 498 ms |
| The first frame presented: app, image, presenting | 167 ms: 1.3, 2.8, 1.9 | 505 ms: 1.9, 2.3, 1.0 |

- On iOS the time before the program starts (about 380 ms) is `simctl` and the simulator's `launchd`, and the 420 ms
  inside UIKit is the simulator loading UIKit; a real device was not measured (`docs/not-yet.md`).
- On iOS "presenting" is setting the layer's contents; the frame reaches the screen at the commit that follows.
- On macOS two more frames follow unasked while the window settles, at 30 ms and 200 ms after the first, with
  presenting at 13 and 30 ms: softbuffer copies 2400 × 1800 device pixels and presents through CoreGraphics. It would
  matter while scrolling, which could not be measured here.
- macOS's first launch is not slower than a later one, unlike Linux's 49 against 36 ms: writing the text layout
  environment into the file costs little on APFS next to the 150 ms of AppKit and the window.

## What the iOS host does

`crates/host/src/ios/`: `scroller_host.rs` keeps the contract's rules without UIKit and is tested on Linux
(`crates/host/tests/scroller_host.rs`); the rest talks to UIKit through objc2 0.6.5 and objc2-ui-kit 0.3.2 with
default features off.

- The scene's root view holds a plain view the frames are drawn into, with a transparent `UIScrollView` over it.
  Every layout pass of the scroll view reports its place to the app (`ScrollerMoved`, with `Dragging`,
  `Decelerating` or `Settled`), draws a frame if the app asked for one, turns it into a `CGImage` and sets it as the
  drawing view's layer contents, and applies the app's `SetScroller` to `contentSize` and `contentOffset`.
- `NotebookApp` now follows a scroller the host owns: it jumps the scroller to the viewport offset at its first
  frame, sends `KeepAnchor` whenever the notebook height or the viewport offset changes without the scroller
  moving it (heights found above or below the viewport, or a new size), and moves the viewport where the scroller
  is. While the scroller bounces past an end, the app remembers where the scroller is apart from the viewport
  offset, so a `KeepAnchor` sent then leaves the bounce where it was. A bounce past an end leaves the notes still (`docs/not-yet.md`).
- The bundle is 7.3 MB and links UIKit, QuartzCore, CoreGraphics, CoreFoundation, Foundation and the system's
  libraries, nothing else.

While swiping, the app sent `KeepAnchor` in 552 of 1,241 frames, often with the notebook height unchanged. They come
from `notebook-view` placing the blocks of a note it has only partly laid out: the rest of the note's estimated
height goes above them when the laid out run reaches the note's end, and half above when it does not, so loading or
letting go of the blocks at the end of a long note moves every block top in it. The screen stays still, since the
anchor is kept, but the scroll indicator moves with each one. It is a row in `docs/not-yet.md`.

## After the code review

The review of ticket #20 changed the iOS host and the app (branch `ticket-20-review-fixes`):

- A `Reveal` is applied as a jump, at once and stopping any motion, since an animated one would reach the app as
  moves of the scroll view and never as `Animating` (`docs/not-yet.md`).
- The app remembers where the scroller reported it is apart from the viewport offset, so a `KeepAnchor` sent
  while the scroll view bounces keeps it as far past the end as it was. This is proven on the test host
  (`crates/notebook-app/tests/host_scroller.rs`) only.
- The host's Objective-C classes are `HostAppDelegate`, `HostSceneDelegate` and `HostScrollView`, and the bundle's
  `Info.plist` names `HostSceneDelegate`.

The simulator ran the new build once on 19 November 2026 (`review_fixes_run.py` beside the other drivers, same
simulator and library): the app launched with the renamed classes, presented 453 frames, and scrolled with
momentum through 16 swipes. The scroll view was reported past the end 229 times, but no change of the notebook
height came during a bounce, so no `SetScroller` was sent then and the bounce fix was not exercised there. No
`KeepAnchor` came while a finger was down either, so that case stays unshown. No frame failed to present.

On macOS, the window opens without taking the keyboard's focus when launched from a script. Whether the system
activates the app when it is launched from the Finder or the Dock has not been checked.

## Steps to repeat

On Linux the throwaway drivers are in `/var/tmp/notebook-rust/ticket-20/mac/` (`ios_run.py`, `macos_run.py`,
`mac_drive.swift`, `analyse.py`); copy them to `/var/tmp/notebook-rust/ticket-20/` on the Mac.

1. A checkout under `/var/tmp/notebook-rust/` on the Mac, made a git work tree so `livetree task` works, then
   `tools/setup-mac.sh` and the `PATH` it prints. The Mac could not resolve `index.crates.io` on the day, so the
   crates were vendored on Linux (`cargo vendor --locked`) and named in `/var/tmp/notebook-rust/.cargo/config.toml`.
2. `livetree task test`.
3. `livetree task --medium -- cargo build --locked --release -j 2 -p notebook-desktop`, and
   `IPHONEOS_DEPLOYMENT_TARGET=17.0 livetree task --medium -- cargo build --locked --release -j 2 -p notebook-ios
   --target aarch64-apple-ios-sim`, then `tools/bundle-ios.sh` on the binary. As heavy jobs they waited without end
   for 4 GB of memory the Mac could not free while the owner's apps ran.
4. `livetree task --medium -- cargo run --locked --release -j 2 -p notebook-test-support --bin generate-library --
   large`.
5. `livetree task --requires-display -- python3 ios_run.py <folder>`: it installs the app on `nb2-rustproto2`,
   launches it on a copy of the large library with `SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1`, takes screenshots with
   `simctl io`, swipes with `idb ui swipe --duration 0.12`, opens it 20 times and swipes 40 times, then uninstalls
   it. `simctl launch --stderr` cannot write under `/var/tmp` from the simulator, so the logs go to
   `~/Library/Caches` and are moved afterwards. `livetree simulator` leases only its own devices and allows one, which
   the booted `nb2-rustproto2` took, so the driver uses `simctl` directly.
6. `livetree task --requires-display -- python3 macos_run.py <folder>`, which needs the two permissions above to
   scroll and to take screenshots, and `python3 analyse.py <folder>` for the numbers.

## Versions

| Part | Version |
|---|---|
| Mac | Apple M1, macOS 26.6.2 (25G83), Xcode 26.6 |
| Simulator | `nb2-rustproto2`, iPhone 13 mini, iOS 26.5 (23F77) |
| Rust | 1.99.0 through Homebrew's rustup 1.29.0, targets `aarch64-apple-darwin` and `aarch64-apple-ios-sim` |
| cargo-nextest | 0.9.152 |
| objc2, objc2-ui-kit and the other bindings | 0.6.5, 0.3.2 |
| winit, softbuffer | 0.31.0-beta.4, 0.4.8 |
