# Driving a host from a script

What a host offers so that a script can be run against the real program: the real window, the real presenting path
and the real storage thread, with the script's input in place of the platform's. It is written beside
`docs/design/host-contract.md` and changes nothing in that contract: the app sees the same events, requests and
queries, and cannot tell a driven window from a window a person uses. Ticket #59 builds it for the Linux host,
ticket #53 for the native macOS host (ADR 0011).

## Why

A script on the test host (`docs/design/scripts.md`) proves the app's behaviour, but not the host's: the units it
turns the platform's events into, the renderer it keeps, the pixels it presents. Driving the real host closes that
gap without the operating system's help. The program posts no event to the system and takes no picture of the
screen: it hands the host its input where the platform's events would arrive, and it keeps each image the host
presents. On macOS that needs neither the Accessibility nor the Screen Recording permission, which an agent's
session lacks (`docs/research/apple-skeleton.md`).

What it leaves unchecked is the last step: the system delivering a real wheel, key or pointer event to the window.
On Linux `tools/screenshot-linux.sh` sends real events under a virtual screen; on macOS that step is checked by hand.

## The driven window

A host that can be driven offers a **driven window**: one window it opens and presents to as it always does, but
whose event loop the caller turns, whose clock the caller moves and whose input the caller gives. The caller is the
driver program, which runs one script.

| The driven window | What it does |
|---|---|
| Opening it | Makes the event loop and opens the window with its drawing surface at the size asked, then starts the app, as the host does at launch. The host's own abilities and preferences are what the app is sent. |
| Its clock | Host time starts at zero when the app starts and moves only when the driver moves it, waking the app at each time it asked for on the way, as the test host does. Every event the driver passes in carries the clock's time. |
| A screen refresh | When the app asked for a frame, the host asks the platform to redraw, turns the event loop until the platform asks for the window's content, and then draws and presents the frame through its usual path. It hands the driver the image it presented. When the app asked for none, nothing is drawn. |
| A forced frame | The same, whether or not the app asked, as when the platform needs the window's content again |
| Input | Given in the platform's units, to the same entry points the platform's events reach: on the Linux host, the pointer's place in device pixels, a mouse button pressed or released at it, a key pressed or released with the modifier keys held, a wheel turned by lines or by device pixels, and the window gaining or losing the keyboard's focus. The host turns them into host events as it turns the platform's, and shows the pointer shape the app asks for on the window. |
| Launching again | The host drops the app and starts a new one in the same window, at the clock's time, as a program quit and launched again would. winit allows one event loop in a process, so the window stays. |
| A new app area | The host asks the platform for a surface of the new size, and tells the app of it as it would the platform's report |
| Requests | Every request the app made, kept in order for the driver to read, beside the host acting on each as usual |
| Host services | Left to the driver: the host answers none of the app's service requests itself, and passes on the reply the driver gives, as the platform's service would, so a script decides when and how the clipboard answers |
| The frame log | The host writes its frame log to a file the driver names, and the driver writes each step it takes into the same file, so the log reads as steps and the frames each one caused |

While a window is driven, the host passes on none of the platform's own input, resizes, focus, occlusion,
appearance, redraws or services: the script owns them all, so a stray event cannot change what a script sees. The host
notes each one it drops in the frame log, a request to close the window among them.

Nothing in the app or the host contract changes for a driven window, and the code that turns the platform's units
into host events is the code the program runs. The driven window lives in the host beside the event loop it
replaces, and shares everything else with it.

## Where each host provides it

- **The Linux host (`host::desktop`).** winit can turn its event loop from outside (`pump_app_events`). The driven window opens the window from inside one turn, asks for
  a redraw with `request_redraw` and turns the loop until `RedrawRequested` arrives. Its input goes to
  `WindowHost`, which the event loop also feeds.
- **The native macOS host (ADR 0011).** The driver runs `NSApplication` itself, taking events with
  `nextEventMatchingMask:untilDate:inMode:dequeue:` until the view's next draw, and passes input to the same methods
  the view's event handlers call. Since that host owns its scroller, input moves the scroll view, whose delegate
  reports the move, as on iOS. Ticket #53 builds it. Until then the driver builds on macOS and runs no script there:
  it reports each one as not run, with the reason (`docs/not-yet.md`). The driver picks its host for the platform
  in `main.rs`, the one place outside `host` that checks the platform, which `exceptions.txt` excuses until then.
- **iOS.** `UIApplicationMain` never returns, so the driver cannot turn its loop from outside: the driver would run
  inside the app, started by the scene. Driving the iOS program by script is left to the tickets that build the
  iOS host (`docs/not-yet.md`).

## The driver and the runner

The steps of a script mean one thing on every host. The script runner in `notebook-test-support` takes them against
a **script host**, a trait with the few things a step needs: the app to read, the state the host reports, a
refresh and a forced frame, the clock, scrolling input at the middle of the app area, a move of the host's
scroller, a new app area, the mouse moved, pressed or released at a point, a key pressed or released, the window's focus, a new app in place of
the old, the requests the app made, the answer to a service request and an image of the last frame. The test host is one script
host, built in `notebook-test-support`. The driven window is the other, built in the driver program,
`notebook-script-driver` in `apps/script-driver`, so that `notebook-test-support` never reaches the host's
windowing libraries and `notebook-desktop` never reaches the runner.

- **The scene's host must be this host.** A script names the host abilities it runs under. The driver refuses a
  script whose abilities and preferences differ from what the real host reports, since a driven window cannot
  pretend to be another platform. A script that names several hosts runs under the one this host is, and a script
  that names none of them is reported as not run on this host, not as failed.
- **Images.** The driver keeps every image the host presents, as `frame-<n>.png`, numbered in the order presented.
  `expect frame like` compares the last one with the stored image. Stored images are drawn at one image pixel per
  pixel, so the driver compares only at a scale of 1 and fails the expectation at another (`docs/not-yet.md`).
- **Frames only when something changed.** After the last step, the driver turns the event loop for half a second
  with nothing happening, refreshing as the screen would, and fails if a frame is presented then. A script ends with
  the app at rest.
- **The report.** The driver writes where its frames and input came from: each frame with the step that presented
  it, and each input with the host entry point it was given to.
