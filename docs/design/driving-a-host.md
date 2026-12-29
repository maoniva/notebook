# Driving a host from a script

What a host offers so that a script can be run against the real program: the real window, the real presenting path
and the real storage thread, with the script's input in place of the platform's. It is written beside
`docs/design/host-contract.md` and changes nothing in that contract: the app sees the same events, requests and
queries, and cannot tell a driven window from a window a person uses. Ticket #59 builds it for the Linux host,
ticket #74 for the native macOS host (ADR 0011).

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
| Requests | Every request the app made, kept in order for the driver to read, beside the host acting on each as usual. A growth of the window the app asks for is made on the platform's window and reported to the app as the new size at once, as the platform's report of it would be, since the platform's own report is dropped. |
| Host services | Left to the driver: the host answers none of the app's service requests itself, and passes on the reply the driver gives, as the platform's service would, so a script decides when and how the clipboard answers |
| The frame log | The host writes its frame log to a file the driver names, and the driver writes each step it takes into the same file, so the log reads as steps and the frames each one caused |

While a window is driven, the host passes on none of the platform's own input, resizes, focus, occlusion,
appearance, redraws or services: the script owns them all, so a stray event cannot change what a script sees. The host
notes each one it drops in the frame log, a request to close the window among them.

Nothing in the app or the host contract changes for a driven window, and the code that turns the platform's units
into host events is the code the program runs. The driven window lives in the host beside the event loop it
replaces, and shares everything else with it.

## Where each host provides it

- **The Linux host (`host-linux`).** winit can turn its event loop from outside (`pump_app_events`). The driven window opens the window from inside one turn, asks for
  a redraw with `request_redraw` and turns the loop until `RedrawRequested` arrives. Its input goes to
  `WindowHost`, which the event loop also feeds. It lives in `host-driving`, built from `host_linux::parts`, the
  pieces the real window is made of, so the program that ships holds none of it. It draws on the graphics card, or on the software driver under
  Xvfb, keeps each frame readable, and hands the driver the frame presented, read back.
- **The native macOS host (ADR 0011).** The macOS host's driven window, in `host-driving` and built from
  `host_macos::parts`, makes the host's own views, the drawing layer
  under a transparent `NSScrollView`, in a window that ignores the mouse and is shown without becoming the key
  window, so none of the person's input reaches it. It opens on the display leased for agents, in the region
  `HOST_WINDOW_REGION` names, and joins the active Space there, as a scroll trace's window does: a window that
  cannot be seen gets no drawable from the graphics card. Its event loop is turned with
  `nextEventMatchingMask:untilDate:inMode:dequeue:`, passing on AppKit's own events and dropping input. A refresh runs
  the host's layout pass, the same function the content view's `layout` runs, and presents to the drawing layer, a
  `CAMetalLayer` drawn on the graphics card. The driven window keeps each frame readable, so the image it hands the
  driver is the frame presented, read back from the graphics card (ADR 0010).
  It reports `menus: Drawn` where the program reports `Platform`, since the loop of an open `NSMenu` would hold the
  driver, and `alerts: Drawn` too, since the driver has no step that presses a button of an `NSAlert` or types in its
  field. So its scripts run with the kit's menus and dialogs.
  Since the host owns its scrollers, a move of a scroller puts the scroll view of that name where the step says, with
  the motion it names, and the host tells the app as its layout pass does. A scroll event is made as the system makes
  one, in both axes, and given to the `scrollWheel:` of the scroll view under the mouse. Keys, the mouse and text input go to the host's own handling, the
  functions the content view's `keyDown:`, `mouseDown:` and `NSTextInputClient` calls run, with the app area's point
  for the mouse. A key the text input system takes is turned into text or a command by `AppKit`'s standard key
  bindings for a keyboard layout that composes nothing, not by the input source the person chose, and an input
  method's steps are given as `NSTextInputClient`'s calls (`docs/not-yet.md`). The window takes the appearance and
  the scale the script names, in place of the system's, so a script that names Light runs while the Mac is in Dark
  mode and its frames compare with the stored images drawn at a scale of 1. It asks the app where to open before it
  makes the window, and reports a `window placed` step's place to the app, keeping the window in its region. It
  waits for the window server to show the window before drawing, since a window not yet shown gets no drawable.
- **Both desktop hosts offer the same calls**, through `host_driving::driven`, so the driver never asks which platform it
  runs on: a call one host cannot take, such as a move of a scroller on Linux, which owns none, is answered as that
  host would answer it.
- **iOS.** `UIApplicationMain` never returns, so the driver cannot turn its loop from outside: the driver would run
  inside the app, started by the scene. Driving the iOS program by script is left to the tickets that build the
  iOS host (`docs/not-yet.md`).

## The driver and the runner

The steps of a script mean one thing on every host. The script runner in `notebook-test-support` takes them against
a **script host**, a trait with the few things a step needs: the app to read, the state the host reports, a
refresh and a forced frame, the clock, scrolling input at the middle of the app area, a move of the host's
scroller, a new app area, the mouse moved, pressed or released at a point, a key pressed or released, the window's focus, a new app in place of
the old, the requests the app made, the answer to a service request, and an image of the last frame at one image pixel per pixel and another as a screen of its scale shows it. The test host is one script
host, built in `notebook-test-support`. The driven window is the other, built in the driver program,
`notebook-script-driver` in `apps/script-driver`, so that `notebook-test-support` never reaches the host's
windowing libraries and `notebook-desktop` never reaches the runner.

- **The scene's host must be this host.** A script names the host abilities it runs under. The driver refuses a
  script whose abilities and preferences differ from what the real host reports, since a driven window cannot
  pretend to be another platform. The checker of spelling is the one difference allowed: the window reports the
  script's, since the runner plays the checker as it plays the clipboard. A script that names several hosts runs under
  the one this host is, and a script that names none of them is reported as not run on this host, not as failed. So is a
  script with a step that only the test host can take: one telling the app what a real platform decides itself, such as
  its appearance or how far its window can grow, or input that no driven window passes, such as a mouse's leave of the
  window or a finger's touch.
- **Images.** The driver saves the images the host presents, as `frame-<n>.png`, numbered in the order presented:
  the first 100 as they come, and of a script that presents more, such as a scroll across the large library, only
  the last 10 besides, kept in memory and saved when the script ends, passed or failed. The report names every frame
  and says which were saved. `expect frame like` compares the last one with the stored image. Stored images are
  drawn at one image pixel per pixel, so the driver compares only at a scale of 1 and fails the expectation at
  another (`docs/not-yet.md`). The image comes from the graphics card target, on the Mac's graphics card or on Linux's
  software driver, not from the processor target the stored images were drawn with; `docs/design/scripts.md` says
  how far the two may differ.
- **Frames only when something changed.** After the last step, the driver turns the event loop for 100 ms, six of the
  screen's refreshes, with nothing happening, refreshing as the screen would, and fails if a frame is presented then.
  The host's clock stays still meanwhile and no thread's wake is passed, so no timer, caret blink or reply can start
  a frame. On Linux every platform event is dropped too, so only a frame the app goes on asking for can show, which
  the first refresh catches; on the Mac the window still takes AppKit's own events, such as a change of the screen's
  scale, which could show later in the rest. A frame equal to the one on screen, which the macOS host does not draw
  again, is not presented. A script ends with the app at rest.
- **The report.** The driver writes where its frames and input came from: each frame with the step that presented
  it, and each input with the host entry point it was given to.

## Scroll traces on macOS

A script runs on the host's clock, which moves only with the script, so it cannot say whether a frame was late for
the display. A **scroll trace** runs the program on the wall clock instead, as a person uses it, and records what
the scroll view and the screen did. `notebook-script-driver trace` records one; `tools/compare-scrolling-mac.sh` runs
the same scroll on the program and on the platform's own `NSTextView` with the same library's text, and prints
where the two traces differ. `docs/research/macos-scrolling.md` holds the first comparison.

| Entry | When it is written |
|---|---|
| `refresh` | At each refresh of the display, from a `CADisplayLink` of the window, with the time the platform gives for it and the time between refreshes |
| `scroll-event` | When a scroll event reaches the scroll view's `scrollWheel:`, at the time the event was made, with its gesture and momentum phases and its distance in points |
| `knob-dragged` | When the trace drags the scroll bar's knob, with the pointer's place along the track |
| `selection-dragged` | When the trace drags a selection past an end of the scroll view, with how far past the bottom the pointer is, negative above the top |
| `scroller-moved`, `scroller-extent` | When the clip view's bounds change, and when the length that scrolls or the height shown changes |
| `frame-drawn` | When the app finishes drawing and presenting a frame, with how long it took |
| `committed` | At the end of the event loop's turn, after Core Animation's commit, when the scroll view is somewhere new, with the knob's place |
| `menu` | In the scroll `menu-openings`, when a menu is asked for by the release of the click on its button, first shown, dismissed with Escape, and gone |

The scroll a trace plays is given inside the program, one input at each refresh that calls back within its first half.
A window on a display other than the main one is called back on the main display's beat, and an input that came later
in a refresh would leave the app too little of it to draw. An input waits for four refreshes at most and is then given
late, and a rest never waits. A trace does not record the waits. The inputs are trackpad events made as the
system makes them and given to `scrollWheel:`, wheel clicks the same way, and mouse events posted to the program's
own queue for a drag of the knob. A selection drag presses the view under the middle of the scroll view, then moves
the pressed mouse past an end and holds it there: `NSTextView`'s own tracking loop takes drags posted to the queue,
and the app's view is given them. None needs a permission from macOS. `NSScrollView` ignores momentum it did not make,
so momentum is traced only from a person's own scroll, the scroll `by-hand`, which plays nothing and ends when the
window is closed.

The scroll `menu-openings` opens the note list filter's menu and dismisses it eleven times, to compare the platform's
menus with the kit's on one host. A trace runs the program as it ships, with the platform's menus, where a script's
driven window has the kit's; with `NOTEBOOK_TRACED_MENUS=kit` the app is told that its host has no menus, and nothing
else differs. A menu the kit draws is shown at the commit of the first frame that draws any of it, though faint, and
gone at the commit of the first that draws none. A menu of the platform's is shown while the window server lists a
menu's window of the program's that is not clear. A thread of its own asks for that about every millisecond, only
between an input and what it waits for, since the main thread is inside the menu's own loop. The times to compare are
therefore to a menu's first sight, and leave out how long it takes to be fully there. The two ends are not quite the
same: the kit's frame is committed up to a refresh before the screen shows it, so a difference of less than a refresh
says nothing.

The refreshes missed are those of which the main thread was not told in time, from the click to Escape and from Escape
to the next click. They say that the main thread was held up, by whichever menu. They do not say whether the platform's
menu, which the main thread does not draw, moved smoothly, nor whether the graphics card finished a frame of the kit's
late, which the trace's `frame-finished` and `frames-lost` entries hold.

A comparison counts a frame as late when it reached the screen at a later refresh than the first refresh after the
earliest input it showed, and it compares where the scroll view was after each input, how far it went past each end,
how often the length that scrolls changed, how far the knob was from the pointer while it was dragged, and how far
the scroll view moved while a selection drag was held past an end. The parts that need no AppKit, the trace's text,
the scrolls and the comparison, are in `host_driving::scroll_trace` on every platform and tested on Linux.
