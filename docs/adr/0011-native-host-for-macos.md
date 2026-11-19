# A native host for macOS, on AppKit

macOS gets a host of its own, written in Rust on AppKit through objc2, as iOS has one on UIKit. The shared desktop
code, on winit, is the host for Linux. The owner decided this on 19 November 2026, after scrolling the walking
skeleton on macOS through the shared desktop code.

- **Scrolling.** A scroll view of the platform's owns the scroll position, as on iOS, so the bounce at an end, the
  scroll bars and the momentum are the platform's. Through winit the app adds up the trackpad's movements itself,
  and the notebook stops dead at an end.
- **Text input.** AppKit's text input asks our document for what it needs, which is the design (ADR 0007). winit
  can only push text at the input method (`docs/research/linux-text-input.md`).
- **The window and the platform's own parts.** A window with no title bar, the menu bar, context menus and the
  other things a Mac app is expected to have belong to AppKit. They reach shared code as host abilities and host
  services, as native parts do on iOS.
- **Speed, which is not yet shown.** Through winit the cold open on macOS took about 185 ms, and a later frame
  spent 13 to 30 ms reaching the screen (`docs/research/apple-skeleton.md`). The iOS host presents the same
  processor-drawn image natively with a median frame of 4.6 ms. Nothing has measured a native window on the Mac;
  the first ticket of the native host does.

This replaces the plan in `docs/architecture.md` that macOS starts on the shared desktop code, and Phase 1's spec,
which left a native host for macOS out of scope.

## Considered options

- **Stay on winit and make up what is missing in shared code.** A bounce the app makes behind a new host ability,
  a window without a title bar through winit's settings, and input methods through winit's events. Each copies
  something AppKit already does, the bounce would exist for macOS alone, and text input still could not ask our
  document anything.
- **A winit window with AppKit views put into it.** It gets the scroll view, but two owners then share one
  window's events, and the text input and the menu bar are still winit's.

## Consequences

- `host` gains a folder for macOS, listed in `layers.toml` as a place where `unsafe` may appear. What the two Apple
  hosts share goes in `apple/`. `desktop/` is the Linux host, and its macOS half goes once the native host runs
  the skeleton. Until then the macOS app runs on the shared desktop code.
- macOS reports that the host owns its scroller, as iOS does. No host is left that sends the platform's momentum
  for the app to follow, and the ticket that builds the native host says in the design note whether that way of
  scrolling stays in the host contract.
- Linux no longer stands in for the macOS host. Shared code is unaffected: the test host plays the macOS host's
  abilities on Linux, and the Apple hosts' code is still checked from Linux. But more host code now runs only on
  the Mac, which is only sometimes free.
- Drawing was unchanged at first: the app drew on the processor and the native host presented the image. Since
  ticket #78 the native host draws on the graphics card into a `CAMetalLayer`, inside its scroll view's commit
  (ADR 0010).
