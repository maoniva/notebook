# The host contract

The interface between the shared code and every host: what passes between them, in which direction, and what each
side promises. This note fills in the points that `docs/architecture.md` settles under "The host contract", using the
verdicts on the renderer (`docs/research/renderer-cold-open.md`, ADR 0010) and on text input on the Linux desktop
(`docs/research/linux-text-input.md`). Ticket #12 builds the `host-contract` crate and the test host from it, so this
note makes every choice that ticket would otherwise have to make. The last section is the crate's surface.

The design is fresh (ADR 0001). `docs/research/prototype.md` describes what the iOS prototype proved; where this note
agrees with it, the reason given here is the reason.

## The shape

There are two sides and three paths between them.

- **The app** is `notebook-app`, or any other value that implements the trait `App`. The trivial app of ticket #12
  is one.
- **The host** owns the window, the drawing target and the platform's input system, and calls the app.

1. **Events in.** The host calls `App::handle_event` with one `HostEvent` at a time: input, changes to what the host
   reports, replies from host services, wake-ups, wakes from another thread and the lifecycle.
2. **Requests out.** The app never calls the host. It queues `HostRequest`s, and the host takes them with
   `App::drain_requests` after every call it makes to the app. A request is a message: a frame wanted, a wake-up, a
   host service, a change to text input, a move of a scroller the host owns.
3. **Queries in.** A few questions need an answer at once, because the platform asks them and waits: everything the
   platform's input system asks of the text (`App::text_input`, which hands out a `TextInputDocument`), the frame
   itself (`App::draw_frame`), what lies under a point (`App::hit_kind`), which row a finger rests on and where a
   row lies (`App::held_row`, `App::place_of_row`) and, once before the window opens, where to
   open it (`App::window_place_at_open`). The host is the only one that asks.

Everything runs on the host's main thread, which is the interface thread of `docs/architecture.md`. The app need not
be `Send`. The host never calls the app from inside another call to the app, and it handles the requests it drains
only after the platform's own call that led to them has returned. That rule is what keeps a host from telling the
platform about a change while the platform is still making it, which the prototype found UIKit cannot bear.

The contract is a kit crate: it holds no Notebook types. Words such as block and note never appear in it, and
`notebook-app` translates between the contract and the glossary's terms.

## Units and the types the contract takes from below

`host-contract` depends on `geometry` and `drawing` and nothing else, apart from `std`. It needs from them:

| Crate | Type | What it is |
|---|---|---|
| `geometry` | `Point { x: f32, y: f32 }` | A place in the app area |
| `geometry` | `Vector { x: f32, y: f32 }` | A distance with a direction, such as a scroll delta |
| `geometry` | `Size { width: f32, height: f32 }` | |
| `geometry` | `Rect { origin: Point, size: Size }` | |
| `geometry` | `Insets { top: f32, right: f32, bottom: f32, left: f32 }` | How far in from each edge |
| `geometry` | `Scale(f32)` | Device pixels per pixel: 1.0, 2.0, 3.0, or a fraction such as 1.25 |

`Vector`, `Insets` and `Scale` were added to `geometry` by ticket #12.
| `drawing` | `DisplayList` | Plain data, built by tickets #13 and #16. The contract only carries it. |

- **Pixels do not depend on the screen's density**, as `geometry` promises. A device pixel appears only through
  `Scale`, and only the renderer multiplies by it.
- **Coordinates are app area coordinates**: the origin is the top left corner of the app area (below), x grows to
  the right and y grows down. The host converts to and from the window's or the screen's coordinates. Every point
  and rectangle in this note is in app area coordinates unless it says otherwise.
- **Lengths along a scroller** are `f64`, because a notebook height can pass the 16,777,216 pixels where `f32` stops
  holding whole numbers. They cross the contract as the host has them, fractions included. Rounding to whole pixels,
  as `docs/architecture.md` asks of heights and offsets, is `notebook-view`'s business, not the contract's.
- **Time** is `HostTime`, a `Duration` since the host started: monotonic, never the wall clock. Every event carries
  one, and so does every frame request. The test host starts at zero, or on a relaunch at the time the one before it
  had reached, and moves only when the test says. The wall clock and randomness, which the app needs for ids and for
  when a note was created, are handed to `notebook-app` when the program constructs it. They are not the host's:
  nothing on the host's side would vary them in a test. The host's clock may stand still while the device sleeps, so
  the app reads the wall clock again at `Started` and at each lifecycle event (`NotebookApp::with_wall_clock`) and
  counts on from there with the host's. The time away is counted by the wall clock alone, and one set back counts as
  no time away.

## What the host reports: `HostState`

A responsive interface needs to know the room it has and what is in the way, and to hear when that changes. The
host gathers everything it reports into one value, `HostState`, sends it in the first event (`Started`) and sends the
whole value again (`StateChanged`) whenever any part of it changes, such as when a window is resized, moves to a
screen of another density, an on-screen keyboard rises or the person switches to dark mode. The app keeps the latest
value and compares it with the one before. The layout rules that use it belong to Phase 1; the contract only promises
that every value below is reported and kept current.

```
HostState
  area:        AppArea
  abilities:   HostAbilities
  preferences: Preferences
  gesture_values: GestureValues     // the distances and times that tell gestures apart
  sheet:       Option<SheetArea>    // while a platform sheet shows (docs/design/platform-sheet.md)
```

### `AppArea`: the room the app has

| Field | What it is | Linux desktop | macOS | iOS |
|---|---|---|---|---|
| `size: Size` | The size given to the app: the window's inside on the desktop, the whole screen or the app's part of it on iOS. It may be fractional when the scale is. | winit's inner size divided by the scale | the window's content view's bounds, which reach the top of the window | the root view's bounds |
| `scale: Scale` | The screen's density | winit's scale factor | the window's `backingScaleFactor` | `UIScreen` and trait collection scale |
| `covered: Insets` | How far in from each edge the platform draws over the app area or makes it unsafe to use: the status bar, the home indicator, a notch, rounded corners, window controls drawn over the content. The app may draw there, but nothing a person must reach or read goes there. | zero | the title bar's band at the top, where the window's buttons sit over the content: the content view's height less the height of the window's `contentLayoutRect` | the safe area insets |
| `keyboard: Option<Rect>` | The part of the app area that an on-screen keyboard covers, clipped to the area. `None` when no on-screen keyboard shows, which includes a hardware keyboard, and while the one that shows belongs to the platform sheet: that one is told in `SheetArea::covered` (`docs/design/platform-sheet.md`). A floating keyboard on a large screen is a rectangle that touches no edge. | always `None` | always `None` | from `keyboardLayoutGuide`, read at each screen refresh while the keyboard moves (under "Settled by the iOS editor") |

- **`window_buttons: Option<Rect>`**, a fifth field, is the rectangle of the window's own buttons where the platform
  draws them over the app area: the three buttons at the top left of a macOS window, and `None` in full screen,
  where they are gone. Linux and iOS report `None`. The app keeps its own controls clear of it: the button that
  opens the notes sidebar sits beside it (`docs/design/sidebars.md`). Ticket #126 adds the field.
- **The keyboard while it moves.** While the platform animates the keyboard in or out, the host reports
  `StateChanged` once for each frame in which the keyboard's rectangle changed, with the rectangle as it is in that
  frame. The app therefore follows the keyboard by ordinary state, frame by frame, as the prototype's caret did
  (it stayed exactly 76 points above the keyboard). Here the caret stays as far above the keyboard as the toolbar
  reaches below a caret, 65 pixels on a phone, and the notebook view keeps that much room below the last note.
  There is no animation curve in the contract.
- **One app area per host.** The inside of a platform sheet is a second area beside it
  (`docs/design/platform-sheet.md`). A second window is a row in `docs/not-yet.md`.

### `Preferences`: settings the person chose on the platform

| Field | What it is | Where the host gets it |
|---|---|---|
| `appearance: Appearance` | `Light` or `Dark` | The platform's setting. Linux through winit's theme, `Light` when winit does not know. macOS from the program's effective appearance and iOS from the window scene's, which `SetAppearance` does not change (#199). |
| `double_click_interval: Duration` | The longest gap between two clicks or taps that count as one double click | The platform's setting where it has one, 500 ms otherwise. macOS from `NSEvent.doubleClickInterval`. |
| `caret_blink_interval: Option<Duration>` | How long the caret stays on, and then off. `None` means it does not blink. | The platform's setting where it has one, 500 ms otherwise |
| `reduce_motion: bool` | The person asked for less animation | The platform's accessibility setting, `false` where there is none. macOS from `NSWorkspace.accessibilityDisplayShouldReduceMotion`. |
| `body_text_size: u16` | The size, in points, the platform sets body text at: the default of the `text_size` setting, which a library and a notebook with no text size of their own lay out at, and which the key for the default text size goes back to by clearing the value | 17 on iOS, the size of UIKit's body text at the default Dynamic Type setting, and the old app's default on the iPhone; 13 on macOS, `NSFont.systemFontSize`, and on Linux, the old app's default on the Mac (`docs/research/old-app-library.md`) |
| `time_zone: TimeZoneOffsets` | Where the person is: the offset from UTC at the start of 1970 and each time it changes up to 2100, which turns a time into the person's local day and hour (`docs/design/settings.md`, "Dates") | The platform's zone. The Linux host reads it as the C library does (`TimeZoneFiles`): the zone file `TZ` names, by its whole path or in the folder `TZDIR` names (`/usr/share/zoneinfo` when it is not set), when `TZ` is set, or else `/etc/localtime`, turned into offsets by `host-shared`'s `zone_file`; an empty `TZ` and a zone whose file does not read are UTC. It reads the zone again each time its window gains the keyboard's focus, and sends the state again before the focus when the zone changed. The macOS and iOS hosts walk Foundation's local zone (`NSTimeZone`) from 1970 to 2100 with `host-apple`'s `system_time_zone_offsets`, which asks for each next change (`nextDaylightSavingTimeTransitionAfterDate`) and the offset there (`secondsFromGMTForDate`) and builds the list with `host-shared`'s `zone_walk`; they read it at start and again on `NSSystemTimeZoneDidChangeNotification`, after resetting the system's zone, and send the state again. A driven window, on Linux or macOS, gives UTC. The test host gives UTC unless a script's `time zone` line or step sets another. |
| `replaces_misspelled_words: bool` | The platform's own switch for putting the right spelling in place of a misspelled word just typed | macOS from `NSSpellChecker.automaticSpellingCorrectionEnabled`, sent again on `NSSpellCheckerDidChangeAutomaticSpellingCorrectionNotification`. `false` on Linux, iOS and a driven window. The test host gives what a script's `platform replacement corrected words` step says, `false` until one. |
| `capitalizes_sentences: bool` | The platform's own switch for a capital at the start of a sentence, which the app follows until the person chooses otherwise in Notebook (`docs/design/spelling.md`, "The capitals switch") | macOS from `NSSpellChecker.automaticCapitalizationEnabled`, sent again on `NSSpellCheckerDidChangeAutomaticCapitalizationNotification`. iOS from the keyboard's own defaults, at launch and on each return to the screen, and `true` where they hold nothing (`docs/design/spelling.md`, "The capitals switch"). `false` on Linux and a driven window. The test host gives what a script's `platform replacement capitals` step says, and until one `true` under `host ios` and `false` elsewhere. |

The Linux host cannot yet read the desktop's own settings through winit, so it reports the fallbacks. That is a
row in `docs/not-yet.md`. macOS keeps its caret blink in user defaults that AppKit does not publish as an API, so
the macOS host reports the fallback for it, which is a row too. `body_text_size` is the platform's size, not yet the person's: the iOS host
reports 17 whatever the Dynamic Type setting, which is a row too.

- **`Clone`, not `Copy`.** The time zone holds a list, so `Preferences`, and `HostState` with it, are `Clone` and
  not `Copy`. The list is shared, so a clone does not copy it; a host keeps its state and lends it, cloning it
  only into the event that sends it, the app's shell and the kit each keep the state they last saw in an `Rc` that
  they lend, and the app's reactive host value holds a copy it takes on each change of state. The macOS and iOS
  hosts build their preferences anew on each layout pass, so each keeps the zone it last read and clones it there,
  and walks the zone only at start and on the system's notice of a new one.
- **Why a preference and not a `cfg`.** The phone and the desktop open at different text sizes, as the old app did
  (17 on the iPhone, 13 on the Mac), and ADR 0006 sends such a difference through the host. The size is a setting of
  the platform's, which Dynamic Type lets the person change on iOS, so it is a preference rather than an ability,
  and reading Dynamic Type later changes only where the iOS host gets the number. A text size the library holds
  wins over it, and a program or a script that names a default text size (`NotebookApp::with_default_text_size`)
  wins over it too, so scripts keep the size their literals were worked out at.

### `GestureValues`: the distances and times that tell gestures apart

One `PointerGestureValues` for a `finger` and one for a `mouse`, which a pen shares. Each value is `None` where the
platform has none, and then the kit's own counts (`GestureValuesInEffect` in `interface-kit`).

| Field | What it is | iOS, a finger | The kit's own, a finger | The kit's own, a mouse |
|---|---|---|---|---|
| `drag_distance: Option<f32>` | How far the pointer goes before it drags | 10 | 10 | 4 |
| `hold_time: Option<Duration>` | How long it rests before it holds | 0.5 s | 0.5 s | 0.5 s |
| `hold_movement: Option<f32>` | How far it may move and still hold | 10 | 10 | 4 |
| `double_tap_distance: Option<f32>` | How far apart, in a straight line, two taps of a double tap may be | 45 | 45 | 4 |

Linux and macOS give none, and iOS none for a mouse. The double tap's time is `Preferences::double_click_interval`.
Where iOS's come from, and which gestures take them, is in `docs/design/gestures.md`, "Gesture values". The test host
gives its platform's, or those a script's `gesture value` lines name.

### `HostAbilities`

See "Host abilities" below. They live in `HostState` because some of them can change while the app runs: a tablet
gains a trackpad, a laptop's touch screen is touched.

## Lifecycle and time

| Event | When | What the app does |
|---|---|---|
| `Started(HostState)` | Always the first event, once the window and its drawing target exist | Keeps the state, and requests its first frame |
| `StateChanged(HostState)` | Whenever any part of the state changes | Lays out again where the change requires |
| `Lifecycle(Background)` | The app is about to leave the screen: iOS moves it to the background, a desktop window is minimised | Saves what is unsaved and when it was left. A host may be stopped after this without another event. |
| `Lifecycle(Foreground)` | The app is back | Requests a frame. Where the primary pointer is a finger, after a time away of five minutes or more, it opens at a new note and asks for the keyboard. |
| `Lifecycle(CloseRequested)` | The person asked to close the window | Saves, with when it was left, and sends `HostRequest::Close` once the save is done. The host closes only then. iOS never sends it. |
| `WindowFocus(bool)` | The window gained or lost the keyboard's focus. A window has no focus until the first `WindowFocus(true)`, so a host sends one when its window opens with the focus, also when the platform reports that focus before the app has started, as AppKit can. | Draws and blinks the caret only while focused, and hides it while unfocused, as the platforms' own text views do; the selection is drawn either way. A host that draws the caret (`draws_caret`) shows or hides its own. |
| `Wake` | The time the app asked for with `WakeAt` has come | Runs its timers: the caret blink, a delayed save, the end of a double click |
| `SheetDismissed` | The person dismissed the platform sheet, or the platform took it away or could not show it, and it is gone (`docs/design/platform-sheet.md`). The state sent last before it has no sheet. | Takes the sheet's views away, as if it had closed the sheet |
| `WokenByThread` | A thread of the app's called the `ThreadWaker` the host gave it (below) | Takes in what its threads left, such as replies from storage, and asks for a frame if that changes what it draws |

- **`WakeAt(HostTime)`** asks for one `Wake` event at or after that time. The app keeps its own timers and asks only
  for the earliest. A later `WakeAt` replaces the one before. `Wake` is not used for animation: an animation asks
  for frames.
- **The host's clock is the only clock** the app sees for anything that moves on screen, so a test that advances the
  test host's clock gets the same frames on every run.

### Wakes from another thread

The app has threads of its own, such as the storage thread (ADR 0008), whose answers it takes in on the main thread.
A thread that has an answer ready must be able to wake the app without waiting for the person's next input, so the
host hands the app a way to be woken from any thread:

```
App::wake_from_threads_with(&mut self, waker: ThreadWaker)    // called once, before Started
ThreadWaker::wake(&self)                                      // from any thread, at any time
HostEventKind::WokenByThread                                  // on the main thread, later
```

- **`ThreadWaker`** is `Clone`, `Send` and `Sync`. Its `wake` never waits and never calls the app: it only asks the
  host's main thread to deliver `WokenByThread` soon. It may be called before `Started`, from inside a call the host
  made to the app, and after the window has closed, when it does nothing.
- **Wakes are merged.** Any number of `wake` calls since the last `WokenByThread` make one `WokenByThread`, and a
  `wake` is never lost: at least one `WokenByThread` comes after the last `wake`. The app treats the event as "look
  at what your threads left for you", so a merged or a spare event costs it nothing.
- **Never inside another call.** The host delivers `WokenByThread` as it delivers any event: on the main thread,
  between the platform's own calls, never from inside a call to the app. A wake made during a call to the app is
  delivered after that call returns.
- **No reply and no time.** The event carries nothing. The app answers it as any event, with requests: a frame when
  what it took in changes what it draws.

Each host builds the waker from its platform's own way of waking the main thread:

| Host | `wake` | `WokenByThread` is delivered from |
|---|---|---|
| Linux desktop | sets a flag and calls winit's `EventLoopProxy::wake_up`, which merges its own calls | `ApplicationHandler::proxy_wake_up`, when the flag is set |
| macOS, iOS | sets a flag, signals a `CFRunLoopSource` added to the main run loop, and wakes the main run loop, both of which Core Foundation allows from any thread | the source's `perform` callback, on the main thread, when the flag is set, and also with no flag set when the checker of spelling has answered; the host then asks for its layout pass if the app asked for a frame or a move of the scroller. UIKit lays out at its next update, which the iOS 26.5 simulator ran about a refresh after a key (`docs/research/key-to-glass.md`). AppKit lays out only at its next display cycle, which is also when the next input of a drag arrives, so the macOS host runs the layout pass at once (`layoutSubtreeIfNeeded`): a reply that comes between two refreshes reaches the screen at the next one |
| Test host | sets a flag | right after the call to the app during which the flag was set, and whenever the test passes the wakes made outside a call (`TestHost::pass_thread_wakes`), so a test sees every wake at a point of its own choosing |

A host that also checks the flag after each call it makes to the app, as the test host does, delivers a wake made
inside that call without a round trip through the platform; the Linux host's driven window does this too, so a
script runs the same on it.

## The window's place

On the desktop the person resizes and moves the window, and expects it to open where they left it. The app keeps
the place, since it is the person's own state on this device and lives in the library file beside the saved
viewport anchor (`docs/design/storage.md`). The host knows the place and opens the window, so the place crosses
the contract twice: the host asks for it once before the window exists, and reports it whenever it changes.

```
WindowPlace    { size: Size, position: Option<ScreenPosition>, maximised: bool }
ScreenPosition { x: i32, y: i32 }

App::window_place_at_open(&mut self) -> Option<WindowPlace>      // a query, asked once
HostEventKind::WindowPlaced(WindowPlace)                         // an event, whenever it changes
```

| Field | What it is | Linux desktop |
|---|---|---|
| `size` | The size of the window's inside, in pixels, as `AppArea::size`. While the window is maximised, the size it had before, which it takes again when it is no longer maximised. | the surface size divided by the scale |
| `position` | Where the top left corner of the window's frame is, in the platform's own screen coordinates. The app keeps it and gives it back, and never reads it, so it may be in device pixels or in points, with the origin wherever the platform puts it. `None` where a program cannot learn or choose where its window is. While maximised, the position it had before. | winit's outer position, in device pixels; `None` on Wayland |
| `maximised` | Whether the window fills the screen's work area at the platform's request | winit's `is_maximized` |

- **A query before the window, not a request after it.** The window must open at its place, never open at
  another size and then jump, and the first frame is drawn for the size it opens at. The host therefore needs the
  place before it makes the window, which is before `Started`, before any event, and so before the app could send
  a request. It is the only call a host makes before `Started`. A host with no window of its own, such as iOS, never
  asks.
- **Without slowing the cold open.** The app reads the place from the library file, and it asked storage to open
  the file when it was made, which the program does before it starts the host. Storage therefore opens the file and
  reads the one row while the host connects to the window system and makes its event loop, and the answer waits
  only for what is left of that. `livetree task speed-cold-open` measures it.
- **`None` means the host's own choice**: the size the program gave the host and the position the platform picks.
  The app answers `None` when nothing is saved, and the trait's default answers `None` for every other app.
- **What the host does with the answer.** It opens the window with its inside at `size`, at `position` where the
  platform lets a program place its window, and maximised when `maximised` says so. A position the host cannot
  honour is left to the platform: on Wayland the size alone is restored, and maximising, which the compositor does
  on request. A position on a screen that is no longer connected is the platform's to correct, as X11 window
  managers do.
- **`WindowPlaced`** is sent once after `Started`, and again whenever any field changes: a move, a resize, a
  maximise, the end of one. Not every platform says when a window moves: winit on X11 reports a move only from a
  window manager's own message, so with no window manager it reports none. The host therefore also asks the
  platform where the window is just before it sends `Lifecycle(Background)` or `Lifecycle(CloseRequested)`, and
  sends `WindowPlaced` first if the place changed, so the save those events make always holds the place as it is. A resize also changes `AppArea` and is reported in `StateChanged` first, so the app lays
  out for the new size before it learns the place. Moving the window draws nothing, so the app requests no frame
  for it.
- **The app saves the latest place** with its next save, which it always makes when it goes to the background and
  before it closes, so the place is never written on every step of a drag.

### Resizing draws for the size shown

While the person drags an edge of the window, every frame presented must be drawn for the size it is shown at, and
what is on screen stays still. The host keeps it this way:

- It passes each new surface size to the app in `StateChanged` as soon as the platform reports it, before it draws.
- It asks the app for a frame only at a screen refresh, after every event of the batch has been passed in, and
  renders that frame into the size the surface has then, so the frame's `Frame::size` and the surface agree.
- The frame log records, for each frame presented, the size it was drawn for and the size of the surface it was
  presented to, in device pixels, so a run can check that they never differ.

The app keeps the viewport anchor still across a change of size, as it does for any change of heights.

### The window's least size and growing it

The sidebars need two things of a desktop window that only the app can work out: how small the person may make it,
and more room when a sidebar opens with none beside the text (`docs/design/sidebars.md`, "Where the text column
lies"). Ticket #126 adds them to the contract, to every host and to the test host.

```
HostRequest::SetMinimumWindowSize(Size)
HostRequest::GrowWindow { left: f32, right: f32, motion: WindowGrowthMotion }
WindowGrowthMotion { AtOnce, Spring { response: Duration, damping: f32 } }
HostAbilities::window_growth: WindowGrowth          // EitherSide, RightSide, Never
```

**`SetMinimumWindowSize(size)`** sets the least size of the window's inside, in pixels, as `AppArea::size` counts.

- The app sends it after `Started` and whenever the size changes, which is when a sidebar opens, closes or is
  resized. It replaces the one before. Until the first, the host's own least size holds.
- The host keeps the person from resizing the window below it. A window that is smaller when the request comes is
  enlarged at once to it, keeping its top left corner, and the new size is reported in `StateChanged` like any
  resize.
- A size larger than the screen allows is cut to what the screen allows. The app lays out for whatever size it is
  given, so nothing breaks when the window stays smaller.
- A lower least size never shrinks the window.
- A host with no window of its own, such as iOS, ignores it. A maximised or full screen window keeps it for when it
  is neither.

**`window_growth`** says whether the host can widen its window when the app asks, and on which side. It is an
ability because the answer changes while the app runs, and the app must know before it asks: it lays out
differently where no room can come.

| `WindowGrowth` | What the host can do |
|---|---|
| `EitherSide` | Move either side edge of the window outwards and keep the other where it is on the screen |
| `RightSide` | Move only the right edge outwards: the platform does not let a program move its window, so its left edge stays where the platform has it |
| `Never` | Nothing: there is no window, or it is maximised, tiled or full screen. The host reports this in a `StateChanged` when the window becomes so, and its usual value again when it no longer is. |

**`GrowWindow { left, right, motion }`** asks the host to widen the window's inside by `left` on its left side and
by `right` on its right, both in pixels and neither negative, keeping the rest of the inside where it is on the
screen: after a growth of `left`, what the app drew at x is on the screen where the app now draws x + `left`.

- **Sent only for a side the host can grow**: `left` is 0 for a host whose `window_growth` is `RightSide`, and the
  request is never sent to a host whose `window_growth` is `Never`.
- **No reply.** The room arrives as `StateChanged` with a wider `AppArea::size`, and then `WindowPlaced`, as for
  any resize. The app takes a widening that follows its request as that request's, and decides for itself when to
  stop waiting: when its sidebar's motion settles.
- **Less is allowed, the other side is not.** The host grows each side by as much of what was asked as the screen
  allows, and by nothing when it can give nothing. It never grows the other side in its place: the app works out
  the pointer's place in a drag from which side it asked for.
- **`motion`** says how the app would like the growth made. `AtOnce` is one step. `Spring` is the spring the app
  moves its sidebar on, as the time one undamped swing takes and the share of the damping that would just stop an
  overshoot; a host that animates moves the window's frame on it and reports each step's size in a `StateChanged`
  before the frame drawn for it, as for a resize by the person. A host may make every growth at once.
- **A second request while one is being made** adds to what is left of the first.
- **The height never changes.**

| | Linux desktop | macOS | iOS | Test host |
|---|---|---|---|---|
| `SetMinimumWindowSize` | winit's `set_min_inner_size`, and `request_inner_size` when the window is under it | the window's `contentMinSize`, and `setContentSize:` when the window is under it | ignored | kept, for a test to read, and not kept to: a script's app area may be smaller, as a phone-sized area is. The script driver's window does the same. |
| `window_growth` | `EitherSide` on X11; `RightSide` on Wayland, where a program cannot place its window; `Never` while winit says the window is maximised or full screen. A window a tiling window manager holds reports `EitherSide` and ignores the request (`docs/not-yet.md`). | `EitherSide`; `Never` while the window's style mask holds full screen, read at each layout pass and reported in a `StateChanged` when it changes | `Never` | what the test's `HostState` says |
| `GrowWindow` | `request_inner_size` with the wider size and, for `left` on X11, `set_outer_position` moved left by as much, in one turn of the event loop. It is made at once whatever `motion` says (`docs/not-yet.md`). | `setFrame:display:` within the screen's `visibleFrame`: at once for `AtOnce`, and for `Spring` stepped by a timer every 8 ms along the spring, worked out in closed form from the time since the growth began (`WindowGrowing`), each step a resize the layout pass reports before the frame drawn for it; a second request adds to the edges still to come and begins the spring again from where they are | never sent | the area is widened at once and reported, up to the widest area the test set, and the request is kept for the test to read; a request it must never get, such as one under `Never`, panics |

## Frames

### What crosses the contract

A frame crosses the contract as **a display list**, in pixels that do not depend on density, together with the size
and scale it was drawn for:

```
App::draw_frame(&mut self, request: FrameRequest) -> Frame

FrameRequest { time: HostTime }
Frame        { size: Size, scale: Scale, display_list: DisplayList }

DisplayItem::PlatformViewSlot(PlatformViewSlot)
PlatformViewSlot { key: SlotKey, view: PlatformView, rect: Rect, takes_presses: bool }
PlatformView {
    SelectionViews,
    PasteControl(PasteControlColours { ink: Colour, fill: Colour }),
    SegmentedControl(Arc<SegmentedControlContent { label: &'static str, segments: Vec<&'static str>, chosen: Option<usize> }>),
}

DisplayList::slots() -> Vec<LaidPlatformView>
LaidPlatformView { key: SlotKey, view: PlatformView, place: ClippedPlace, opacity: u8, scaling: Scaling, takes_presses: bool }
ClippedPlace { rect: Rect, clips: Vec<RoundedClip { rect: Rect, corner_radius: f32 }> }
```

- **A frame is one display list.** Where a view of the platform's goes over the app's drawing, the list holds a
  **platform view slot**: it names the view, the host's own, and the rectangle it takes, and its place in the list is
  its depth. What the list draws before a slot lies under the view, and what it draws after it over the view. A renderer
  draws nothing for a slot. A host that lays views of the platform's splits the list onto the surfaces it needs around
  them (`SurfaceSplitter` in `drawing-skia`, `docs/design/native-views.md`, "Surfaces"); a host that lays none draws the
  whole list onto one. The slots and these types live in `drawing`, beside the list that holds them, and `host-contract`
  names them from there.
- **A slot is moved, clipped, scaled and faded by the groups and clips it lies in**, as what they draw is.
  `DisplayList::slots` works out what they add up to for the host, in the coordinates of the list's top level: the app
  area's, or for the sheet's list those of the sheet from its own corner (`docs/design/platform-sheet.md`). `place` is
  the whole rectangle at its whole size, with the clips around it, the outermost first: one that another
  keeps the view inside of is left out, and two with square corners are made one where they overlap. `opacity`, from 0
  to 255, is what the fades leave, and `scaling` is the scalings made one, about a point, which moves the place and the
  clips.
- **A slot's key** (`SlotKey`) is the same from frame to frame and unique among the slots of a list, so a host with
  several controls of one kind in an area follows each by it, also once one before it has scrolled out of sight and has
  no slot. The kit makes it from the view's place in the tree, so a view that is taken down and set up again in its
  place has the key it had. The test host fails a frame that gives two slots of a list one key.
- **Where a slot may sit.** Anywhere but inside a group that is turned, since a host lays its view unturned, or inside a
  layer group below the top level, the root's, which a renderer that keeps layers keeps per stretch. The display list
  refuses both in debug builds, as an item is pushed. A fading group around the selection views' slot is drawn in
  parts, one on each side of the slot, so where the parts overlap the one behind shows through.
- **Only a host with the view is given its slot.** The app emits a slot only where `HostAbilities` say the host has the
  view: the selection views where `draws_selection` is `true`, and the paste control where `paste_control` is
  `Platform`, and a segmented control where `segmented_controls` is. On the Mac and Linux a frame holds no slot, and the
  host draws it onto one surface. The test host fails a frame that gives it a slot for a view it does not have.
- **The selection views' slot** comes right after the view whose leaf holds the platform's text input, the notebook
  view's content or a focused text field, with that view's whole rectangle, clipped by the clips around it as any slot
  is. The host's highlight, handles, caret and loupe lie at that depth in the list, so what is drawn after the slot, the
  toolbar among it, lies over the selection as it lies over the app's own drawing (`docs/design/toolbar.md`). The iOS
  host takes only the slot's depth: UIKit places its selection views itself, from the geometry the text input reports,
  and the slot's place waits for a host that lays them by it.
- **The paste control's slot** comes right after the view it lies over, in that view's group, on a host whose
  `paste_control` is `Platform`. The toolbar's lies over its Paste button, so it scrolls with the row, is clipped to the
  bar, and fades and scales with the toolbar, by the groups around it. `ink` and `fill` are the colours the app draws
  its own words in and behind, `fill` opaque, so the platform's control follows the app's appearance rather than
  resolving the platform's colours itself. The frame holds no such slot when there is no control to lay or none of it
  would show. An area may hold several.
- **A segmented control's slot** lies where the kit's platform version of the control does, on a host whose
  `segmented_controls` is `Platform`. It says the control's label, for a screen reader, the words of its segments and
  which is chosen, which the control shows whatever the person last did in it. A choice comes back as
  `HostEventKind::PlatformSegmentChosen` with the slot's key and the segment's place, and the next frame's slot says
  what is chosen then: the kit asks for that frame after every choice, also one it sends nothing for, as when the last
  frame had no such control taking presses or a dialog is open over it. The app asks for the control's natural size
  with `MeasureSegmentedControl` once the control is set up and whenever the appearance or the text size of
  `Preferences` changes, and lays out with the last size, or at first with the drawn version's, until the answer comes.
  A change of the mode in effect sends `SetAppearance` before the requests to measure, so a host that takes them in
  order measures in the new appearance. A control with other words is another control and is measured anew.
- **Whose a finger is.** `takes_presses` is `false` for a view that is coming, going or out of reach, as the paste
  control's is until the toolbar has come wholly and while it goes: the host's view then takes no touch, which goes
  where it would without the view. Where it is `true`, the host asks `App::leaves_finger_to_platform_view` as a finger
  goes down on its view. The app says no where a view of its own that takes a finger lies over it; one that only draws
  leaves the finger to the platform's view. The host asks only at a view in place, so not of the selection views, and
  elsewhere the answer means nothing: the kit's app says the finger is the app's. A press on the paste control comes
  back as `HostEventKind::PlatformPasteControlPressed`.
- `FrameRequest::time` is when the frame is expected to reach the screen, as well as the host can tell; the host's
  current time if it cannot. Animations compute their state from it.
- `Frame::size` and `Frame::scale` repeat the `AppArea` the app drew for. A host that is in the middle of a resize
  can tell a frame drawn for the size before, and present it as it is, clipped or with the background beyond it,
  rather than stretch it.
- The display list covers the whole app area and starts by filling it with the background. Nothing outside the
  display list reaches the screen.
- **Display items.** A display list holds fills, a fill that fades to clear, rounded rectangles and their shadows,
  filled paths, glyph runs, strokes, clips, groups and platform view slots, from back to front. A `Clip` draws its
  items only inside a rounded rectangle. A `Group` holds its items in coordinates of its own and draws them turned
  about a point, scaled about a point, both in its own coordinates, and moved by its offset into the coordinates of
  what holds it, as one picture laid over what is behind it at its opacity. Groups nest, and clips and groups nest in
  each other.
- **Layer groups.** A group with a `Layer` is a layer group: it carries a key, the same on every frame and unique
  within one, a content number, which changes only when its content does and stays when the items draw another part of
  the same content, and the rectangle its items cover in its own coordinates. A renderer may keep a layer group as one
  image, and draws it otherwise exactly as the plain group with the same items. Every renderer draws every group
  straight through and reads no key, content number or covered rectangle (ADR 0023); the kit gives the keys
  (`docs/design/components.md`).

### Who turns a display list into pixels

**The host does**, with a renderer adapter behind the seam `drawing::FrameRenderer` (ADR 0010): the host hands it
the display list and the scale, and a target that knows its own size in device pixels. Each adapter has its own
target:

- `drawing-skia`'s graphics card target, Skia's Ganesh engine, draws on Linux onto a swapchain of our own that the
  host made from its winit window, on X11 or Wayland, through Vulkan, and presents each frame when it is drawn; where
  the graphics card cannot present to the window it draws with the software driver through the same Vulkan code
  (`docs/design/drawing-on-linux.md`).
- `drawing-skia`'s Metal target, Skia's Ganesh engine, draws on the Mac and the iPhone onto a Metal texture: the texture
  of the next drawable of a `CAMetalLayer` that `host-apple` holds, with `framebufferOnly` off, which Skia's blend modes
  need. The adapter holds a Metal device, a command queue and one Skia context made from them; for each frame it wraps
  the texture as a Skia surface, draws, and hands Skia's commands to the queue. Glyphs are drawn by Core Text, and a
  font mapped from a file, such as Apple Color Emoji, is opened from its file. Skia never sees the drawable's
  presenting: the macOS and iOS hosts draw in their scroll view's layout pass, inside a Core Animation transaction, and
  `host-apple` then commits a command buffer after Skia's, waits until it is scheduled and presents the drawable, whose
  layer presents with the transaction, so the frame reaches the screen in the same commit as the scroll view's move (ADR
  0010, ADR 0015). A frame goes onto a main surface and as many see-through upper ones as it needs over the iPhone's
  selection views and paste controls, all presented with the same commit (`docs/design/native-views.md`, "Surfaces").
- `drawing-skia`'s processor target, Skia's, draws onto an `Image` in memory, on the calling thread. No app draws
  with it: the test host draws this way only when a test asks for an image, and the Linux host only when
  `livetree task end-to-end` asks for each frame drawn again for its stored images.

A host names its adapter in one place, where it makes the renderer and its target, and draws every frame through
the seam. It keeps the renderer between frames, so whatever the renderer caches, such as glyph outlines or compiled
shaders, lives as long as the window.

The display list, `host-contract` and every `notebook-` crate never see pixels or a graphics device, so a renderer
is chosen or replaced without touching shared code. Two other places were weighed and rejected:

- **The app renders and hands over pixels.** The app would have to depend on an adapter, which `layers.toml`
  forbids (an adapter is used only by the programs and by tests), and the contract would carry pixels. A renderer on
  the graphics card draws onto a surface the host owns, so it would then need a second kind of frame, and every app
  would change.
- **A seam that gives back an image.** The renderer on the graphics card has no image to give: its frame stays on
  the graphics card. A seam of "give me an image" would make it read every frame back. The seam is "draw this display
  list onto this target" instead, and each adapter names its target as an associated type.

**This refines ADR 0010.** The contract carries neither pixels nor a graphics device: it carries a display list, and
pixels exist only inside the host, between the renderer and its target.

- **Redrawing only what changed** needs no change here either: the display list is plain data that can be compared,
  so a renderer can compare a frame's list with the last one and redraw only what differs. It is a row in
  `docs/not-yet.md`.

### When frames are drawn

- **On demand.** The app sends `HostRequest::Frame` when something it draws has changed. The host calls `draw_frame`
  once, in the platform's next pass: winit's `request_redraw` and the redraw it delivers, which on Wayland comes at
  once unless a frame callback is pending; AppKit's layout pass, which runs before the turn of the run loop ends; and
  on iOS the display link or UIKit's layout pass at its next update, about a refresh later. A turn in which the person
  typed on iOS runs the layout pass before Core Animation commits instead (`host_ios::TypingTurn`), so that a key's
  frame is presented with the commit of the turn that handled it (`docs/research/key-to-glass.md`). Many `Frame`
  requests before one pass make one frame. An animation sends
  `Frame` again from each `draw_frame` until it ends. Nothing redraws while nothing changes.
- **The host may also draw unasked** when the platform needs the window's content again: the first time it shows, a
  resize, a window that was covered. The app can always draw.
- **Never inside a batch.** A host draws only after it has passed in every event of a batch the platform delivered
  together. On Wayland a commit of composing text is followed within a few milliseconds by its own clearing, and a
  frame between them would show the text twice (`docs/research/linux-text-input.md`). The same holds for Android's
  batch edits and for a Wayland `done` group.

## Input events

### Pointer

```
PointerEvent {
    pointer:   PointerId,        // a mouse is always PointerId(0); each touch gets its own number
    kind:      PointerKind,      // Mouse, Finger or Pen
    phase:     PointerPhase,     // Enter, Move, Down, Up, Cancel, Leave
    position:  Point,
    button:    Option<PointerButton>,   // Primary, Secondary, Middle, Back, Forward; on Down and Up only
    modifiers: Modifiers,
    told_late_by: Duration,      // how long before the event's time the pointer did this
}
```

- **An event's time is when the host tells the app of it, and `told_late_by` says how long before that the pointer did
  it**, by the platform's own time (#989). iOS tells the host of a touch's moves when the screen refreshes, so the gaps
  between their events are not those between the moves: worked out by them, the same swipe's speed came out from 39%
  less to 51% more than it was (`docs/research/ios-paged-scroll-view.md`). Work out a pointer's speed by
  `PointerEvent::done_at`, and start animations at the event's time, which never goes back. iOS gives
  `UITouch.timestamp` and macOS `NSEvent.timestamp`; winit gives no time, so Linux says zero.
- Every event names its own `PointerKind`, so a mouse and a finger can be used side by side. `HostAbilities::
  primary_pointer` says which one the interface should be sized for.
- **The app counts clicks**, with `Preferences::double_click_interval`. Linux gives no click count, so the app counts
  everywhere and every platform behaves the same.
- **`Cancel`** means the platform took the pointer away, for example because one of its own gestures recognised the
  touch. The app drops whatever the pointer had started.
- A desktop host keeps sending a pointer's moves while its button is down, even outside the window, as winit does.

### Keys

```
KeyEvent {
    key:       Key,              // Character(String) or Named(NamedKey)
    state:     KeyState,         // Pressed or Released
    repeat:    bool,             // the platform's own key repeat
    modifiers: Modifiers,        // shift, control, alt, command
    text:      Option<String>,   // what the key would type, if it types
}
```

- `Modifiers` is a set of `ModifierKey`s (`Shift`, `Control`, `Alt`, `Command`): `Modifiers::NONE`,
  `with(key)` and `contains(key)`. Four `bool` fields would fail the linter's limit of three in a struct.

- `NamedKey` holds the keys an editor names: `Enter`, `Tab`, `Backspace`, `Delete`, `Escape`, the four arrows,
  `Home`, `End`, `PageUp`, `PageDown`, and `Unidentified` for any other key without text.
- `command` is the ⌘ key on an Apple keyboard and the Super or Windows key elsewhere.
- **Keys the input system used never reach the app.** While an input method composes, its keys are its own. winit
  already holds back such presses, but on Wayland and X11 it delivered their releases with no press before them; the
  host drops every release whose press it did not deliver, so the app may rely on a release following a press.
- **`text` holds only what can be typed.** `can_be_typed(text)`, beside `KeyEvent`, says so: some text, with no control
  character in it, such as the ones a platform gives for Backspace, Return, Tab or Escape. A host leaves out any other
  text a platform reports, so such a key's event has none. A shortcut may still have text: the Linux host passes on
  the "a" winit reports for Control+A, where the Mac's gives none, so the app reads the modifiers too.
- **Typed text goes through the text input document**, never through the key event. `handle_event` returns
  `EventOutcome::Handled` or `EventOutcome::Ignored`. When the app ignores a pressed key that has `text`, and text
  input is started, the host replaces the selection with that text through `TextInputDocument::replace_range`, the
  same path an input method's commit takes (ADR 0007). When no text input is started, the host drops it. An ignored
  key with no text goes back to the platform, so its own shortcuts, such as quitting, still work.
- Which keys move by word or by line, and which modifier makes a shortcut, differ by platform. The app learns them
  from `HostAbilities::key_conventions` and maps keys to actions itself.
- A shortcut is matched on `key`. On a keyboard layout without Latin letters that misses shortcuts such as Ctrl+C,
  which is a row in `docs/not-yet.md`.

### Commands from the input system

Some platforms send named editing commands instead of keys: macOS's `doCommandBySelector:`, iOS's `deleteBackward`
and its standard edit actions, Android's key events and editor actions, the web's `beforeinput` types. The host turns
each into a `TextCommand` event:

| `TextCommand` | Examples |
|---|---|
| `InsertLineBreak` | macOS `insertNewline:`, Android `KEYCODE_ENTER` and `performEditorAction`, web `insertParagraph` |
| `Delete { direction, unit }` | macOS `deleteBackward:`, `deleteWordBackward:`, `deleteToBeginningOfLine:` (a line backward, to the line's start); iOS `deleteBackward`; Android `KEYCODE_DEL`; web `deleteContentBackward`, `deleteWordForward` |
| `Move { direction, unit, extend }` | macOS `moveLeft:`, `moveWordRightAndModifySelection:`, `moveToEndOfParagraph:` |
| `SelectAll`, `Cut`, `Copy`, `Paste`, `Undo`, `Redo` | iOS and Android menus, macOS selectors, web `historyUndo` and clipboard events |
| `ToggleBold`, `ToggleItalic`, `ToggleUnderline` | iOS `toggleBoldface:`, macOS font panel, web `formatBold` |

`direction` is `Forward` or `Backward`; `unit` is a `TextUnit` (below). A command the host cannot place is dropped.
The Linux host never sends one: winit has none, and the app maps the keys.

### Scrolling input

```
ScrollEvent {
    delta:     ScrollDelta,      // Lines(Vector) or Pixels(Vector)
    phase:     ScrollPhase,      // Wheel, FingerStart, FingerMove, FingerEnd
    position:  Point,
    modifiers: Modifiers,
}
```

- **A positive `y` moves the viewport towards the end** of what is scrolled, so the delta is what to add to the
  offset. The host applies the platform's natural scrolling setting before it sends the event.
- `Lines` come from wheels that click; the app turns lines into pixels. `Pixels` come from trackpads and smooth
  wheels.
- `Wheel` is a wheel with no gesture around it. `Finger…` is a trackpad gesture while the fingers are down.
  Nothing moves after the fingers lift unless the app makes the momentum (below).
- On Linux, winit reports `Finger` phases only on Wayland. On X11 every scroll arrives as `Wheel`, so a trackpad
  there gets no momentum (`docs/not-yet.md`).

## Scrolling

Who supplies momentum is a host ability, `HostAbilities::scrolling`:

| `Scrolling` | The host sends | The app |
|---|---|---|
| `AppMomentum` (Linux) | `ScrollEvent`s | Moves the viewport offset by each delta and, after `FingerEnd`, makes the momentum itself with frames |
| `HostScroller` (macOS and iOS) | No `ScrollEvent`s for what a scroller takes. The host owns a platform scroller, such as `NSScrollView` or `UIScrollView`, that takes the gestures, and reports where it is with `ScrollerMoved`. What no scroller takes reaches the app (below). | Reports its extent and its own moves with `SetScroller` |

Phase 0 had a third way, `HostMomentum`, for macOS through winit: the host sent the platform's momentum as
`ScrollEvent`s with phases of their own, and the app followed each delta and made none itself. Ticket #66 removed
it and its three momentum phases. Since macOS has a host of its own (ADR 0011), no host sends them, and a way
that nothing sends cannot be tested against a real platform. A platform that delivers its momentum as events, if
one comes, gets a way designed for it then.

For a host with its own scrollers, since ticket #103 (`docs/design/scroll-view.md` holds the design and its
reasons). Until then the code had one unnamed scroller, moved by `SetScroller { extent, scroller_offset, reason }`
with the reasons `KeepAnchor`, `Reveal` and `Jump`, which became `KeepMotion`, `Animate` and `Jump`; the sections
below that were settled before it keep the old names.

```
HostRequest::SetScroller(Scroller)
HostRequest::RemoveScroller(ScrollerName)
HostEventKind::ScrollerMoved { scroller: ScrollerName, scroller_offset: f64, motion: ScrollerMotion }
                                                    // Dragging, Decelerating, Animating, Settled

Scroller { name: ScrollerName, axis: ScrollAxis, region: Rect, extent: f64, scroller_offset: f64,
           scroll_bar: ScrollBar, moved: ScrollerMove }
ScrollerName(&'static str)                          // chosen by the app, such as "notebook" or "toolbar row"
ScrollAxis   { Vertical, Horizontal }
ScrollBar    { Shown, Hidden }                      // Shown: the platform's own bar, following the person's setting
ScrollerMove { KeepMotion, Animate, Jump }
```

- **A scroller is a region of the app area that scrolls along one axis**, and the host keeps one platform scroller,
  such as an `NSScrollView` or a `UIScrollView`, for each name. It lives from the first `SetScroller` that names it to
  the `RemoveScroller` that names it, and while it lives it takes the gestures that start in its region. The host
  never invents a name, and reports moves only of a scroller that lives. When a view that keeps a scroller gives way to
  another that keeps one of the same name, the kit asks for the removal before the new one is set.
- **Every `SetScroller` describes the scroller whole**, so the platform scroller never shows a region, an extent or
  an offset from one layout beside another from the next. The app sends one whenever anything in it changed, which
  for a scroller that floats beside the selection is every frame, and the host changes only what differs.
- **On iOS the bar lies at the right edge of the region of a scroller that scrolls up and down**, and the region may
  reach past the app area, so the app moves the bar off the screen by moving the region. The host puts the window's first
  scroller's bar there by the insets of its indicator, and a child's scroll view is as large as its region. The macOS
  host reads no region for the window's first scroller's bar, since that region is always the whole app area there,
  and frames a child's scroll view at its region too. A host without scrollers, such as Linux's, shows no bar.
- **The extent** is the full length that scrolls along the axis; for the notebook's scroller, `notebook-app` works it
  out from the notebook height and the margins. **The offset** is how far the scroller is moved from its start;
  `notebook-app` turns the notebook scroller's offset into the viewport offset.
- **One writer, per scroller.** Only the app moves an offset on its own initiative, and each move says how it is
  applied. The person moves it through the platform scroller. The host applies a `SetScroller` and does not report
  it back as a `ScrollerMoved`; it reports only the moves the person and the platform's momentum make, with the
  motion they are in. The one exception is a platform that rounds the offset it is given, as UIKit does to a device
  pixel: it reports the rounded offset once, as a settled move, and the app takes that for no scroll by the person
  (`docs/design/scroll-view.md`, `only_rounded`). The offset reported may lie outside `0..extent` while the platform
  bounces at an end, and the app draws there too.
- **A removed scroller reports nothing more.** After `RemoveScroller`, an Apple host drops whatever the scroller's old
  platform view still reports, such as the end of a motion it was in, also when a new scroller has the same name.
- **`ScrollerMove`** tells the host how to apply a change of the offset. Why the app moved it is the app's business:
  the notebook view's reasons (keep the anchor, reveal, jump) map onto these. A change of the region, the extent or
  the bar alone moves nothing.

| `ScrollerMove` | How the host applies it | The notebook view sends it |
|---|---|---|
| `KeepMotion` | At once, without stopping a drag or momentum in progress: the platform scroller's motion carries on from the new offset. The scroller must learn a new extent whatever caused it. | When heights above or below the viewport changed, or the app area changed size, while the viewport anchor stays where it was; only heights above move the offset |
| `Animate` | Animated, in the platform's own way; `ScrollerMoved` with `Animating`, then `Settled`. Both Apple hosts apply it as a `Jump` for now (under "Settled by the iOS editor"). | When the caret or a selection must come into view |
| `Jump` | At once, stopping any motion | When it opens at the saved viewport anchor, or goes to a place |

- **Scrollers nest by region.** A scroller whose region lies wholly inside the region of one set before it, which
  still lives, is that one's child: the host lays it over its parent, and a gesture that starts on the child across
  the child's axis goes to the parent, as nested scroll views behave on iOS, except a finger's pan that starts where
  `hit_kind` answers `Toolbar`, which goes to no parent (under "`hit_kind`"). Any other two scrollers do not overlap.
  On iOS a child is a subview of its parent's `UIScrollView`, put at its region plus the parent's offset in each
  layout pass, and UIKit passes the parent a pan across the child's axis by itself. On macOS a sideways
  `NSScrollView` swallows up-and-down scrolls, so the child's scroll view hands the parent's every event of a
  gesture whose first move is mostly across its axis, deciding once per gesture, and each wheel click that is
  (`docs/research/scroll-view-prototype.md`).
- **What no scroller takes reaches the app.** A gesture that starts on a scroller across its axis, with no parent
  on that axis to take it, is the app's, on a host with scrollers as on one without. The sidebars are opened and
  closed by such gestures (`docs/design/sidebars.md`), and since ticket #126 the hosts pass them on:
  - **A trackpad's gesture or a wheel's click** reaches the app as `ScrollEvent`s, with the phases and deltas of
    "Scrolling input". The host decides once for a gesture, at its first event that moves, by whether that move is
    mostly across the axis, as it decides for a child and its parent, and keeps the decision to the gesture's end.
    The platform's momentum after such a gesture is dropped: nothing moves after the fingers lift unless the app
    moves it. On macOS the window's `NSScrollView` keeps what it leaves to the app (`AcrossAxisGestures`, since
    ticket #139): a `FingerStart` at the gesture's first move, followed by that move, then each move, and a
    `FingerEnd` as the fingers lift, in points, or a `Wheel` in lines for a wheel's click; the next layout pass passes
    them on, and the driven window passes them on as soon as its scroll event is taken.
  - **A finger's pan** is already the `PointerEvent`s of its touch. The scroller's own pan does not begin for it,
    so the touch is not cancelled and its moves keep coming. On iOS the scroll view's
    `gestureRecognizerShouldBegin:` refuses its pan when the finger's travel so far is further across the axis
    than along it, the notebook's as each child's, and the notebook's also where it starts outside the region the
    app gave it or over a child scroller that scrolls up and down. A touch on the text or the paper goes to the
    platform and to the app both; the first move the app answers `Handled` makes it the app's, and the platform is told
    it was cancelled (#140). The host also ends each of the platform's gestures over the text that the touch is in, for
    every finger it follows, by turning it off and on: the tap recognizer would take a touch that goes some 40 points
    for a tap and cancel it as the finger lifts, so that the app heard `Cancel` and not `Up` (#988). So it is for any
    move the app takes, and no drag of the selection begins with a finger the app has taken. Where the platform runs
    the selection gestures, a text field of the kit, a dialog's too, takes a finger's `Down` on its text or a selection
    handle, for the focus, and ignores its moves and its lift, which are the platform's (#1010).
  - The app answers `EventOutcome` as for any event, and an ignored one goes nowhere else.
  - The test host plays this rule with the nesting rule: scrolling input and a finger's pan that no scroller of
    its own takes are passed to the app.
- **The layout pass draws every scroller's moves.** On iOS the host's root view, which does not scroll, runs the
  layout pass, and each scroller's `scrollViewDidScroll:` marks it as needing layout, so a move of any scroller is
  drawn in the commit that shows it. On macOS the content view's pass is marked by a move of any clip view.
- **Touches and presses on a scroller reach the app** as pointer events of the app area, as on the notebook's. On
  iOS a scroller's pan, once it begins, cancels the touch, which reaches the app as `Cancel`.
- With `AppMomentum` the app owns every offset outright, and no scroller request is sent. The same three ways of
  applying a move still apply inside the app, so a test can tell every move the app made apart.
- **Pulling past the end.** The host reports `Dragging` while the person's finger moves a scroller and another
  motion from the moment it lifts, so the offsets reported past the extent while `Dragging` are how far the person
  pulls the notebook past its end, and the first move in another motion is letting go. The app makes a new note
  from that pull, so the host needs nothing more for it than these moves.

## Text input

ADR 0007 makes text input a document that the platform queries. The app implements `TextInputDocument` for whatever
has the keyboard's focus: the notebook view's editor, or a text field of the interface kit, which takes exactly the
same path. `App::text_input()` returns it, or `None` when nothing that takes text has focus. The host asks the
document whatever its platform asks, changes it as its platform changes it, and tells its platform when the app has
changed it.

### The input text

The document exposes **the input text**: a stretch of the app's text around the selection, which the app chooses.

- **Offsets are UTF-8 bytes** from the start of the input text (ADR 0004), as an `InputOffset(usize)`. An
  `InputRange { start, end }` has `start <= end`. An `InputSelection { anchor, head }` keeps the glossary's
  selection anchor and selection head, so the head may come before the anchor; a caret has both equal.
- **Blocks are joined by one `"\n"`**, and so are the last block of a note and the first of the next. A replacement
  that contains `"\n"` splits a block, and one that removes a `"\n"` joins two; what that means is
  `notebook-editor`'s. The document takes `"\r\n"` and each other character of `Block::LINE_BREAKS` in replaced
  text as `"\n"`: a carriage return, a vertical tab, a form feed, a next line (U+0085), a line separator (U+2028)
  and a paragraph separator (U+2029). Composing text leaves them out.
- **The input text is a stretch, not the whole notebook.** A notebook can hold millions of bytes in blocks that are
  not loaded, and no platform needs it whole. The input text covers at least the selection and the blocks on screen.
  When the selection moves near its edge, the app moves the stretch, and every offset shifts: that is reported as a
  change of text and selection for another reason (below), which every platform already handles. The app never
  moves the stretch while a composition is in progress. How large the stretch is, and when it moves, is
  `notebook-editor`'s choice in Phase 1. The Wayland host cuts its own excerpt of at most 4,000 bytes around the
  caret from it.
- **The document maps between input offsets and text positions.** An input offset is how a text position looks to
  the platform; it never leaves the contract's side of `notebook-app`.
- **Every offset the document returns lies on a character boundary** and within the input text. An offset given to
  it that falls inside a character is moved back to that character's start, and one beyond the end is moved to the
  end. The test host checks the first promise on every answer.
- **UTF-16.** macOS, Android and the web count in UTF-16 code units, and so may the iOS host, as the prototype
  did. The host converts, with
  two pure functions in `host-contract`, `utf16_from_input_offset(text, offset)` and
  `input_offset_from_utf16(text, units)`, over text it reads from the document. The input text is small enough
  that reading it to convert is cheap.
- **Rectangles are in app area coordinates.** A host whose platform wants another space, such as the screen on
  Wayland or a scroller's content on iOS, converts.

### The calls

Queries take `&self`; changes take `&mut self`. `unit` is a `TextUnit`: `Character`, `Word`, `Sentence`, `Line`,
`Paragraph` (one block) or `Document` (the whole input text). `direction` is a `TextDirection`: `Forward` or
`Backward`.

| Call | What it answers or does |
|---|---|
| `text_len() -> InputOffset` | Where the input text ends |
| `text_in_range(range) -> String` | The text in a range |
| `selection() -> InputSelection` | The selection, composing text included |
| `composing_range() -> Option<InputRange>` | Where the composing text is, if any |
| `line_rects(range) -> Vec<RangeRect>` | One rectangle for each line the range touches, with the part of the range on that line. The first is macOS's `firstRect`, all of them are iOS's selection rects. |
| `character_rects(range) -> Vec<RangeRect>` | One rectangle for each character in the range, with its range. The host repeats a rectangle for each UTF-16 unit where its platform counts units. |
| `caret_rect(offset) -> Rect` | The caret's rectangle at an offset, as the app would draw it |
| `offset_at_point(point) -> InputOffset` | The offset nearest a point. A point above or below the input text gives its start or end. |
| `unit_boundary(offset, unit, direction) -> Option<InputOffset>` | The nearest boundary of a unit strictly after (`Forward`) or before (`Backward`) the offset, or `None` at the input text's end. Because it is strict, walking by it always moves, which the prototype found UIKit's line walk depends on. |
| `writing_direction(offset) -> WritingDirection` | `LeftToRight` or `RightToLeft` at an offset. Always `LeftToRight` until right-to-left text exists (`docs/not-yet.md`). |
| `has_step_to_undo() -> bool`, `has_step_to_redo() -> bool` | Whether `TextCommand::Undo` or `Redo` would do something for what has the focus, for a platform whose own undo asks before it offers one. The notebook view answers from the app's undo steps, where composing text is a step to undo and leaves none to redo, and a text field, which keeps none, answers no. |
| `replace_range(range, text)` | Replaces a range with text, ends any composition, and puts the caret after the new text |
| `replace_range_as_own_step(range, text)` | The same, for a word the platform puts in place of another, which is an undo step of its own and keeps the word's formats. By default it calls `replace_range` (`docs/design/spelling.md`, "The iPhone"). |
| `set_composing(Composition { range, text, selection_in_text, clauses })` | Replaces a range with composing text, which becomes the composing range. `range` is the composing range if there is one, otherwise the selection, unless the platform names another. `selection_in_text` is the selection within the composing text, relative to its start. `clauses` are `ComposingClause { range, active }`, relative to its start, and may be empty. Empty text removes the composition, and doing so when there is none does nothing. |
| `end_composing()` | Keeps the composing text as ordinary text, and there is no composition any more |
| `set_selection(selection)` | Moves the selection |

The app draws the composing text: one underline under it when `clauses` is empty, and an underline for each clause,
heavier on the active one, when it is not.

**When a change happens.** An event carries the host's time, and the platform's text input calls carry none. A host
therefore asks for the document with `App::text_input_at(now)`, giving its time now, and the app times a change made
through it then, as it times a change an event at `now` made, such as a note's modified time. `App::text_input()`
gives the same document untimed, and is what `text_input_at` falls back to in an app that ignores the time. Every host
asks with the time: the test host, the Linux host for its input method's commits, and the iOS and macOS hosts
through `ScrollerHost::with_text_input_at`.

### What the app tells the host

```
HostRequest::TextInput(TextInputRequest)

TextInputRequest::Start { content_type: InputContentType, scroller: Option<ScrollerName> }
                                            // text input is wanted, by this kind of text
TextInputRequest::Stop                      // nothing takes text any more
TextInputRequest::Changed(InputChanges)     // the app changed the text, the selection or where they sit on screen
TextInputRequest::EndComposing              // the app needs the composition to end, keeping its text
TextInputRequest::RaiseKeyboard             // the person is to type now: raise an on-screen keyboard

InputContentType { multiline: bool, autocorrect: bool, spellcheck: bool, capitalize: Capitalize, return_key: ReturnKey }
    Capitalize: None, Words, Sentences
    ReturnKey:  NewLine, Done
InputChanges     { text: bool, selection: bool, geometry: bool }
```

- **`Changed` covers only changes the platform did not make.** A change made through the document is never reported
  back. The app reports a change of its own: an action such as undo, a click that moves the caret, the stretch of
  input text moving, a scroll or a new layout that moves the text on screen (`geometry`). A change the app adds of
  its own to one the platform makes, such as a typed list marker that goes as its list starts, is reported with the
  next frame that finds no composition open, since a host drops a `Changed` that comes during the platform's call.
- **`EndComposing`** is for a change the app must make while a composition is open, such as the person clicking
  elsewhere. The host tells its platform to let go of the composition, then calls `end_composing` itself, so the
  composing text stays, even on a platform whose way of letting go throws the text away.
- `Start` while text input is already started changes the content type.
- **`RaiseKeyboard`** is for a place the person is to type in at once without having tapped the text, such as a note
  just made, the first note an empty library gets, a blank note a launch opens to, or the start or end of a note the
  person tapped the paper above or below. The kit also sends it for a tap on the field that takes the text input after
  `TextInputEnded`, as the field keeps the focus and the platform's gestures leave it a tap beside its text (#972). A
  finger that is taken away or moves off raises nothing. It comes only while text input is started. A host whose
  platform raises an on-screen keyboard only on a tap on the text raises it as that tap would; every other host already
  takes the keys once text input is started, and does nothing.
- **`TextInputEnded`** is the other way round: the platform ended text input the app has not stopped, as when the person
  dismisses the on-screen keyboard wholly (#948). The selection then ends: it becomes a caret at its selection head that
  nothing draws, the toolbar hides, and composing text stays as text. The app does the same as the notebook view sends
  `Stop` to a host whose platform runs the selection gestures, as for a pan to a sidebar or a dialog without a field,
  and that host sends no `TextInputEnded` for it. A host never takes the end from the keyboard's height, since a
  hardware keyboard leaves no height too. The caret is drawn again once the selection is set, also where it was, so a
  host whose text input is taken up again with a caret sets that caret anew.
- **`Start` names the scroller the input text scrolls with**, or none for a field of the kit that does not scroll. A
  host whose platform draws the caret keeps its text input view inside that scroller, so the caret and the selection
  move with the text in the platform's own commit (under "Settled by the iOS text input"). The iOS host has one text
  input view, in the notebook's scroller, for a field too: it draws the caret and the selection of a field anew when
  that scroller moves, and scrolls nothing at an edge for a drag of the field's selection (#1010).

### Rules for the host

- A host that pushes instead of being asked (Wayland, X11, the web, parts of Android) reads the document after
  every `Changed` and every change its platform made, and pushes what its platform takes: the surrounding text with
  the selection, the caret rectangle, the content type.
- A platform's "insert at the composing range, or else at the selection" is the host's to resolve with
  `composing_range` and `selection` before it calls `replace_range` or `set_composing`.
- winit's `DeleteSurrounding { before_bytes, after_bytes }`, measured from the selection's ends in the text without
  the composing text, becomes up to two `replace_range` calls with empty text, measured from the composing range's
  ends while there is one, since the input method's selection sits where the composing text starts. A replacement
  that lies wholly before or after the composing text keeps the composition, as winit asks. When a `Commit` comes in the same batch, the deletion is applied first and
  the commit second, the protocol's order.
- winit sends `Ime::Enabled` twice and several empty `Preedit`s in a row. The host passes every `Preedit`, since an
  empty `set_composing` with no composition does nothing, and takes `Enabled` only as a reason to push again.
- The desktop host pushes once after all the changes of a turn, and only what differs from what it pushed last: an
  input method may answer an update with events of its own, and on Wayland pushing the same again never ends.
- The surrounding text a push carries leaves out the composing text, with the selection where the composing text
  starts, and is cut to fewer than 4,000 bytes around the selection head on character boundaries.

### Checked against the five platforms

Each row is one call of the contract. Each column names what that platform's input system calls or receives for it:
iOS `UITextInput`, macOS `NSTextInputClient`, Android `InputConnection` and `InputMethodManager`, Linux through
winit (Wayland's text-input-v3, and X11's XIM), and the web's `EditContext`. "Push" means the host sends the value
unasked. "Not asked" means the platform has no such question, so the host never makes the call and nothing is
missing. The last column is the gap, and how it is resolved.

| Contract call | iOS | macOS | Android | Linux (winit) | Web | Gap |
|---|---|---|---|---|---|---|
| `text_len` | `endOfDocument` | Not asked | `getExtractedText` (length) | Not asked | push: `updateText` | None |
| `text_in_range` | `textInRange:` | `attributedSubstringForProposedRange:actualRange:` (the host adds no attributes; `attributedString`, which is optional, is not answered) | `getTextBeforeCursor`, `getTextAfterCursor`, `getSelectedText`, `getSurroundingText`, `getExtractedText` | Wayland: push of an excerpt of at most 4,000 bytes, `ImeRequestData::surrounding_text`. X11: winit drops it. | push: `updateText` with the changed range | X11 drops it: a row in `docs/not-yet.md` (IBus over D-Bus) |
| `selection` | `selectedTextRange` | `selectedRange` | `getExtractedText` selection, push: `updateSelection` | Wayland: push, cursor and anchor in the surrounding text. X11: dropped. | push: `updateSelection` | X11: the same row |
| `composing_range` | `markedTextRange` | `markedRange`, `hasMarkedText` | push: the candidates range of `updateSelection` | Not asked: winit's composing text sits at the caret | Not asked: `EditContext` tracks its composition | None |
| `line_rects` | `firstRectForRange:`, `selectionRectsForRange:` | `firstRectForCharacterRange:actualRange:` (the first rect, and its range as the actual range) | Not asked | Not asked: winit carries one rectangle, the caret's | push: `updateSelectionBounds` (the lines' union) | None |
| `character_rects` | Not asked | Not asked | push: `CursorAnchorInfo` character bounds for the composing text, after `requestCursorUpdates` | Not asked | push: `updateCharacterBounds`, on `characterboundsupdate` | None |
| `caret_rect` | `caretRectForPosition:` | `firstRectForCharacterRange:` of an empty range | push: `CursorAnchorInfo` insertion marker | Wayland: push, `cursor_area`, exact. X11: winit sends only the rectangle's bottom right corner. | push: `updateSelectionBounds` of an empty selection | X11 gets a point: the IBus row |
| `offset_at_point` | `closestPositionToPoint:`, `closestPositionToPoint:withinRange:` (the host clamps), `characterRangeAtPoint:` (with `unit_boundary` by `Character`) | `characterIndexForPoint:` | Not asked | Not asked | Not asked | None |
| `unit_boundary` | `tokenizer` (`positionFromPosition:toBoundary:inDirection:`, `rangeEnclosingPosition:withGranularity:inDirection:`, `isPosition:atBoundary:inDirection:`, `isPosition:withinTextUnit:inDirection:`), `positionFromPosition:inDirection:offset:` | Not asked: AppKit sends moves as commands | `getCursorCapsMode` (the host reads the text before the caret, as `TextUtils.getCapsMode` does), `deleteSurroundingTextInCodePoints` (by `Character`) | Not asked | Not asked | None |
| `writing_direction` | `baseWritingDirectionForPosition:inDirection:`; `setBaseWritingDirection:forRange:` is ignored | Not asked | Not asked | Not asked | Not asked | Right-to-left text is already a row |
| `has_step_to_undo`, `has_step_to_redo` | `canUndo` and `canRedo` of the text input view's `undoManager` | Not asked: the app's keys reach its own Undo and Redo | Not asked | Not asked | Not asked | None |
| `replace_range` | `insertText:` (at the composing range or the selection), `insertDictationResult:` (joined into one text) | `insertText:replacementRange:` (`NSNotFound` means the composing range or the selection) | `commitText` (then `set_selection` for its `newCursorPosition`), `deleteSurroundingText`, `deleteSurroundingTextInCodePoints` (as empty replacements) | `Ime::Commit` at the composing range or the selection; `Ime::DeleteSurrounding` (Wayland only), deletion first; a key's text when no input method took it | `textupdate` (`updateRangeStart`, `updateRangeEnd`, `text`, then `set_selection` from `selectionStart`, `selectionEnd`) | X11 never deletes around the caret: the IBus row |
| `replace_range_as_own_step` | `replaceRange:withText:`, and `replace:`, which iOS's menu of suggestions sends (`docs/design/spelling.md`, "The iPhone") | Not asked: the app asks for replacements itself (`docs/design/spelling.md`) | Not asked | Not asked | Not asked | None |
| `set_composing` | `setMarkedText:selectedRange:`, `setAttributedMarkedText:selectedRange:` (clauses from its underlines) | `setMarkedText:selectedRange:replacementRange:` (a clause for each run of the marked string's `NSUnderlineStyle`, the active one underlined more heavily than single) | `setComposingText` (its caret at the start or end of the text), `setComposingRegion` (the existing text, read with `text_in_range`, becomes composing) | `Ime::Preedit(text, Some((begin, end)))`; `None` puts the selection at the end. No clauses. | `textupdate` while composing; `textformatupdate` gives the clauses, and the host calls `set_composing` again with the same text | Linux sends no clauses: the app draws one underline. X11 reports the caret inside composing text in the wrong place: covered by the row for input methods beyond plain composing. |
| `end_composing` | `unmarkText` | `unmarkText` | `finishComposingText` | Not asked: a composition ends with a `Commit` | `compositionend` | None |
| `set_selection` | `setSelectedTextRange:` | Not asked | `setSelection` | Not asked: text-input-v3 cannot move the selection | after `textupdate`, as above | None |
| `Start` | Lets the view become first responder, which it does when the person taps the text (under "Settled by the iOS text input"), with `UITextInputTraits`: `keyboardType`, `autocorrectionType`, `spellCheckingType`, `autocapitalizationType`, `returnKeyType` | `makeFirstResponder:`; no content type | `showSoftInput`, `onCreateInputConnection` with `EditorInfo.inputType` and `imeOptions` | `ImeRequest::Enable` with `ImeHint` and `ImePurpose`; X11 drops the content type | attach the `EditContext` and focus, with `inputmode` and `enterkeyhint` | X11 drops the content type: the IBus row |
| `Stop` | `resignFirstResponder` | The host stops passing keys to the input context, and `discardMarkedText` | `hideSoftInputFromWindow` | `ImeRequest::Disable` | detach the `EditContext` | None |
| `RaiseKeyboard` | `becomeFirstResponder` unless the view is first responder already | Nothing: `Start` made the view first responder | `showSoftInput` | Nothing: the window takes the keys once input is enabled | Nothing: `Start` focused the `EditContext` | None |
| `Changed { text, selection }` | `inputDelegate` `textWillChange:` and `textDidChange:`, `selectionWillChange:` and `selectionDidChange:`, each pair sent together after the change | `NSTextInputContext.invalidateCharacterCoordinates` | `InputMethodManager.updateSelection`; `restartInput` when the text changed | `ImeRequest::Update` with surrounding text and caret rectangle. winit cannot state the cause, which text-input-v3 asks for (`set_text_change_cause`). | `updateText`, `updateSelection` | Wayland's missing cause: a row. iOS's pairs: under "Settled by the iOS text input". |
| `Changed { geometry }` | Not asked: UIKit asks for rectangles when it needs them; the host has `UITextSelectionDisplayInteraction` draw the caret and selection again | `invalidateCharacterCoordinates` | `updateCursorAnchorInfo`, when the input method asked with `requestCursorUpdates` | `ImeRequest::Update` with the caret rectangle | `updateControlBounds`, `updateSelectionBounds` | None |
| `EndComposing` | `unmarkText` on the document, then `textDidChange:` | `NSTextInputContext.discardMarkedText`, then the host calls `end_composing` itself | `InputMethodManager.restartInput` | `ImeRequest::Disable` then `Enable`, which throws winit's composition away, so the host calls `end_composing` itself | detach and attach the `EditContext` | X11 through IBus would send `Reset`: the IBus row |
| `TextCommand` event | `deleteBackward`, `insertText:("\n")` (taken as `replace_range`), standard edit actions (`copy:`, `cut:`, `paste:`, `selectAll:`, `toggleBoldface:`) | `doCommandBySelector:`; a selector the contract has no command for, such as `insertTab:` or `moveToBeginningOfLine:`, is dropped | `sendKeyEvent`, `performEditorAction`, `performContextMenuAction` | Not sent: keys arrive as `KeyEvent`s and the app maps them with `key_conventions` | `beforeinput` input types, `cut`, `copy`, `paste` | None |
| `EditMenuWanted` event | `editMenuForTextRange:suggestedActions:`, answered with an empty menu, or for a field in the platform sheet with UIKit's own and no event; `after_tap_in_place` from a gesture recognizer that recognizes nothing and watches every touch on the text input view | Not sent: AppKit has no edit menu of its own beside the text | Not sent | Not sent | Not sent | None |
| `PlatformSelectionDragStarted`, `PlatformSelectionDragEnded` events | The same watching gesture recognizer: started once one finger's touch drives a gesture of UIKit's over the text that has begun or changed, such as a selection handle's drag or the loupe, and ended when that finger lifts or is cancelled | Not sent: the app runs the selection gestures | Not sent | Not sent | Not sent | None |
| `KeyboardCaretFloatStarted`, `KeyboardCaretFloatEnded` events | `beginFloatingCursorAtPoint:` and `endFloatingCursor`, while the keyboard's space bar is held and dragged | Not sent: no keyboard floats the caret | Not sent | Not sent | Not sent | None |
| `TextInputEnded` event | `resignFirstResponder` of the text input view, but after `Stop` | Not sent: no on-screen keyboard to dismiss | `onFinishInput`, when the person dismisses the keyboard | Not sent | `blur` of the element, when the person dismisses the keyboard | None |
| No call: batches | `inputDelegate` brackets | Not applicable | `beginBatchEdit`, `endBatchEdit` | text-input-v3 `done`, which winit delivers as consecutive events | Not applicable | Resolved by the rule that a host never draws inside a batch |
| Not in the contract | `insertTextPlaceholderWithSize:`, `removeTextPlaceholder:` (dictation placeholders), `textStylingAtPosition:inDirection:` (optional; the default is used) | `validAttributesForMarkedText` (the host answers the underline and the marked clause segment), `fractionOfDistanceThroughGlyphForPoint:`, `baselineDeltaForCharacterAtIndex:`, `windowLevel` (optional; defaults) | `commitContent` (images and stickers), `commitCorrection`, `performPrivateCommand`, `reportFullscreenMode` (ignored) | None | `EditContext` exists in Chromium-based browsers only | Dictation placeholders, content from the keyboard, and the web's other browsers: rows. The rest are optional calls whose defaults are right for a plain text editor. |

What the Linux verdict asked of the contract is met: the document lives on the app's side and is asked or read,
winit's push-only shape stays inside the Linux host, and what winit delivers becomes replacements of ranges, the same
path as typing. The research suggested a host ability "the input system reads the text around the caret" for X11.
It is not needed: the document always answers, and a host whose platform never asks simply never calls. No shared
code behaves differently on X11.

## Host services

Anything the app asks of the platform that is not drawing, input or scrolling is a host service, and it **answers
by message**:

```
HostRequest::Service { id: RequestId, service: ServiceRequest }
HostEventKind::ServiceReply { id: RequestId, result: ServiceResult }
```

- `RequestId(u64)` is chosen by the app and never reused. **Every service request gets exactly one reply**, later,
  as its own event, never from inside the call that drained the request. A test therefore decides when and how a
  service answers, and the app cannot come to rely on an answer arriving at once.
- `ServiceResult::Failed(ServiceFailure)` is the reply when the platform refused (`Refused`) or has no such service
  (`Unavailable`).

Phase 1 needs two services, the clipboard and haptics, and Phase 3 adds the key store:

| `ServiceRequest` | Reply | Notes |
|---|---|---|
| `WriteClipboard(ClipboardContent)` | `ClipboardWritten` | What cut and copy carry |
| `ReadClipboard { formats: Vec<String> }` | `ClipboardRead(ClipboardContent)` | What paste reads |
| `PlayHaptic(Haptic)` | `HapticPlayed` | Sent only to a host whose `haptics` is `Played` (below). The app waits for nothing in the reply. |
| `ReadSecrets { store }`, `WriteSecret { store, account, bytes }`, `DeleteSecret { store, account }` | `SecretsRead(Vec<Secret>)`; `SecretWritten` or `SecretAlreadyThere(bytes)`; `SecretDeleted` | The host's key store, which never overwrites a secret: `docs/design/sync.md`, "The host's key store" |
| `CheckClipboard { formats: Vec<String> }` | `ClipboardChecked(bool)` | Whether the clipboard holds any of the formats, without reading it, so the platform does not ask the person to allow a paste. Asked for a finger's toolbar, which shows Paste only while it is `true` (`docs/design/toolbar.md`). Asked too as the context menu opens, which dims Paste only when it is `false`. A host that cannot tell answers `Failed(Unavailable)`. |
| `FindMisspelledWords { text }` | `MisspelledWordsFound(Vec<Range<usize>>)` | The misspelled words of a block's text, as UTF-8 bytes of it, in order. Sent only to a host whose `spell_checker` is not `None` (`docs/design/spelling.md`). |
| `SuggestSpellings { text, word }` | `SpellingsSuggested(Vec<String>)` | The spellings suggested for one word of a block's text, best first, or none. Sent only to a host whose `spell_checker` is not `None`. |
| `ReplaceTyped { text, replaceable: Range<usize>, corrected_words: CorrectedWords, with_capitals: bool }` | `TypedReplaced(Vec<PlatformReplacement>)` | What the platform puts in place of the text just typed, `replaceable` of a block's text: each a range within it and the text put there, in order and not overlapping. A corrected word is among them only where `corrected_words` allow it: `NoWord`, or `AllBut` the words named, each matched as it is written. A capital at a sentence's start is among them only `with_capitals`. Every other kind follows the platform's own switch, which the host reads as it answers (`docs/design/spelling.md`, "Platform replacements"). Sent to a host with `FindsAndSuggests` too, only while the person has chosen capitals on, which answers with the capital at a sentence's start alone ("The capitals switch" there). |
| `LearnSpelling { word }` | `SpellingLearned` | The word is put in the person's own dictionary. Sent only to a host whose `spell_checker` is `FindsAndReplaces`. Every `FindMisspelledWords` sent after it knows of it. |
| `ShowMenu(PlatformMenu)` | `MenuClosed { chosen: Option<usize> }` | A menu of the platform's, answered when it closes. Sent only to a host whose `menus` is `Platform` or `PlatformWithButtonRows` (under "Menus the platform shows"). |
| `ShowAlert(Box<PlatformAlert>)` | `AlertAnswered(AlertAnswer)` | An alert of the platform's, answered when it closes. Sent only to a host whose `alerts` is `Platform` (under "Alerts the platform shows"). |
| `ShowDayPicker(PlatformDayPicker)` | `DayPicked(Option<DaysSinceEpoch>)` | A day picker of the platform's, answered when it closes. Sent only to a host whose `day_pickers` is `Platform` (under "Day pickers the platform shows"). |
| `MeasureSegmentedControl { segments: Vec<&'static str> }` | `SegmentedControlMeasured(Size)` | How large the platform's own segmented control is by itself with these words, in the text size and appearance as they are now. Sent only to a host whose `segmented_controls` is `Platform`. |

```
ClipboardContent        { representations: Vec<ClipboardRepresentation> }
ClipboardRepresentation { format: String, bytes: Vec<u8> }
PLAIN_TEXT_FORMAT       = "text/plain;charset=utf-8"
```

What is copied travels as **named representations**: the same content in several formats, each named by a MIME
type or by the app's own name, so a reader takes the richest one it understands. A write carries every
representation the app offers; a read names the formats the app can use, most wanted first, and its reply holds those
the clipboard has, in that order, and no others. A clipboard holding none of them answers with no representations.

- **Plain text** is `PLAIN_TEXT_FORMAT`, in UTF-8. The app always writes it, so other apps can paste. Each host turns
  it into its platform's plain text: `UTF8_STRING` and `text/plain;charset=utf-8` on X11, `public.utf8-plain-text`
  on Apple platforms.
- **The app's own format** for Notebook is a fragment, named `com.maoniva.notebook.fragment`. The contract does
  not look inside it, and a host carries it under its own name where the platform allows any name. A copy that holds a
  note date adds its text without the dates, `com.maoniva.notebook.text-without-note-dates` (`docs/design/settings.md`,
  "The note date in a selection").
- **Rich text** with other apps, which is wanted and not built, is one more representation, such as `text/html`: the
  app writes and asks for it, and a host maps the name to its platform's rich text type. Neither the request nor the
  reply changes shape for it, and a host passes on a name it does not know as it passes the app's own.

### Haptics

A haptic is named for what the person's gesture did, not for how a platform plays it, so each host chooses the feel
its platform gives that moment:

| `Haptic` | When | iOS | macOS | Android |
|---|---|---|---|---|
| `Armed` | A gesture went past the distance from which letting go acts, such as the pull past the end that makes a note | `UIImpactFeedbackGenerator`, medium | none | `GESTURE_THRESHOLD_ACTIVATE` |
| `Disarmed` | The gesture came back inside that distance, so letting go will do nothing | `UIImpactFeedbackGenerator`, light | none | `GESTURE_THRESHOLD_DEACTIVATE` |
| `Lifted` | A drag picked something up, such as a list item lifted by its list marker | `UIImpactFeedbackGenerator`, light, and the selection generator below is prepared | none | `DRAG_START` |
| `PlaceChanged` | Where the dragged thing would land changed by one step: another place among the others, or another depth, such as a list item's gap or indent | `UISelectionFeedbackGenerator`, prepared again after each | `NSHapticFeedbackManager`'s `alignment`, now | `SEGMENT_TICK` |
| `Caught` | A dragged value landed on a place that holds it lightly, such as a slider's default | `UIImpactFeedbackGenerator`, light | `NSHapticFeedbackManager`'s `alignment`, now | `SEGMENT_TICK` |

- **Why these feels.** Apple's guidance names selection feedback for "movement through a series of discrete values"
  (`UISelectionFeedbackGenerator`) and impact feedback for "a view snaps into place"; a drag through a list's places
  and depths is the first. On the Mac, the trackpad's `alignment` pattern is the one Apple gives for "an object the
  user is dragging around" coming into line, and it plays only while a finger is on a Force Touch trackpad, so a
  mouse feels nothing. AppKit gives no pattern for picking something up, nor for a threshold, so the Mac plays
  none for the other three.
- **Prepared before the first step.** A feedback generator that is not prepared can play late, so the iOS host
  prepares the selection generator as it plays `Lifted`, which comes before the first `PlaceChanged` of a drag, and
  again after each `PlaceChanged`.

- **Only a host that says it can play them gets one.** `HostAbilities::haptics` is `Played` on such a host, and
  the app sends any other host no `PlayHaptic`, so no host answers `Unavailable` many times a second.
- A haptic is played at once or not at all: the host answers `HapticPlayed` once it has asked the platform, and a
  haptic that comes too late to match the gesture is no use, so the app never tries one again.
- A simulator plays none. How a haptic feels is checked on a device.

Opening a link and the primary selection on Linux will be services of the same shape, each a row in
`docs/not-yet.md`.

### Menus the platform shows

ADR 0024 gives iOS and macOS their own menus. The app describes every menu as data already, for the kit's menu view
(`docs/design/components.md`, "The menu"). On a host whose `menus` is `Platform` or `PlatformWithButtonRows`, that view
hands the data over instead of drawing it:

```
ServiceRequest::ShowMenu(PlatformMenu)
PlatformMenu { label: String, entries: Vec<PlatformMenuEntry>, anchor: MenuAnchor }
PlatformMenuEntry::Item(PlatformMenuItem) | Submenu { label, entries } | ButtonRow(Vec<PlatformMenuButton>) | Separator
PlatformMenuItem { label: String, second_line: Option<String>, picture: Option<MenuPicture>, checked: bool,
                   enabled: bool, destructive: bool }
PlatformMenuButton { item: PlatformMenuItem, short_label: String }
MenuPicture::Plus | Pencil | TrashCan
MenuAnchor::Control { rect: Rect, gap: f32 } | Point(Point) | PointOverText(Point)
ServiceResult::MenuClosed { chosen: Option<usize> }
HostRequest::CloseMenu(RequestId)
```

- **It is a service** because it has the shape of one: asked once, answered once, later. The reply comes when the
  menu closes, however long that takes. `chosen` is the place of the item among all the menu's items, from 0, counted
  top to bottom with a submenu's in the place of the line that opens it (`PlatformMenu::items`). It is `None` when the
  menu closed with nothing chosen. A place, and not a name, since two items may read the same, as two notebooks may.
  The places follow the data, wherever the platform shows an item, as iOS shows a row of buttons first.
- **A `ButtonRow`** (#1105) is a row of buttons side by side, each its item's picture over `short_label`. The item's
  `label` stays the whole one, which a screen reader reads. Only a host whose `menus` is `PlatformWithButtonRows` is
  handed one. For every other the kit lists the row's items in its place, without those the app keeps out of a list, so
  no host has to tell the two apart (`docs/design/components.md`, "The menu").
- **A picture** is named by what it shows, and a host that shows it chooses the drawing, as iOS and macOS do a system symbol
  (`host_apple::menu_symbol_name`).
- **The menu opens after the host's call has returned.** `AppKit` runs a loop of its own inside the call that opens a
  menu, until it closes. Opened while the host still holds the app, it would keep every wake, reply and frame waiting.
  So the host keeps the request, and opens the menu from a turn of its main loop in which it holds nothing.
- **Everything but the menu's own input goes on while it is open**: wakes, thread wakes, replies, frames and changes of
  state all reach the app, so saving and sync go on.
- **The menu's input is the platform's.** The pointer and the keys the menu takes are not sent, nor is the press outside
  that closes it. Which item is highlighted at the start, which keys move and what a letter finds are the platform's too.
- **A press that is down as the menu opens ends with a pointer `Cancel`**, since the platform follows it into the menu
  from then on: UIKit takes the app's touch away, and `AppKit` keeps the mouse's release. The app takes the
  `Cancel` as the end of its press, as it takes any other. The app keeps deciding when a press or a hold opens a menu,
  except for a held row, where a platform that lifts it decides (under "Rows the platform lifts").
- **The app plays no haptic for a menu**, also not for one a held finger opens, so that none comes twice. iOS plays
  its own as it lifts a held row. That is not checked here, since a simulator plays none (#1075).
- **`CloseMenu`** closes a menu whose opener is gone, such as a note row a sync removed. The request is still answered, with
  `chosen: None`. A menu that waits to open is then never opened. One for a menu that closed already does nothing, since the
  two can cross, and the app ignores a reply about a menu whose opener is gone.
- **One menu is open at a time.** A host asked for a second opens it once the first closed.
- **The warm-up waits** while a menu waits or is open (`AppActivity::shown_by_platform_open`), since a warm-up's view that
  shows other sidebars drops the menu's opener, which would close the menu under the person's pointer.
- **A menu the host cannot place**, as with no window or no screen, is answered `Failed(Unavailable)`, which the kit takes
  as closed with nothing chosen.
- **`anchor`** lies in the app area. The platform places the menu beside a control's rectangle or at the point, and may
  let it leave the window. `gap` is how far the kit's theme keeps a menu from its control, so that the host holds no
  size of its own. On iOS the same rectangle is where an empty `UIButton` goes whose `performPrimaryAction` opens the
  menu, a new one for each opening, which leaves its view once its menu has gone from the screen: one button moved to
  the next place while its last menu still closes takes that menu along, and the next flies in from there (#1086), and a
  point gets a button 2 points wide around it (`docs/research/ios-native-menus.md`). There the close is heard from
  `willEndForConfiguration`, after a chosen item's own handler, so the host knows then what to answer. UIKit puts the
  menu over its button or beside it, so iOS leaves `gap` out, and the entries keep the app's order also where the menu
  opens upwards, in place of iOS's own, which puts the first nearest the finger. A row of buttons is the exception: iOS
  shows it at the menu's top wherever the app lists it and whichever way the menu opens, with a line under it, as the
  menus of iOS's own apps do. UIKit opens the menu from the button's place as Core Animation last committed it, so the
  host commits the new place before it opens one. The commit may lay out, and the app may close the menu in that pass,
  so the host takes the menu only after it (`ScrollerHost::next_menu_to_open`). When the app closes a menu just as the
  host takes it, one that waits behind it opens in a turn of its own, after a button is placed for it. The button is an
  accessibility element, with the menu's label, only while its menu shows. UIKit says that a menu displays before
  `performPrimaryAction` returns, on iOS 26.5 in the simulator, and the host relies on it: a menu not said to display by
  then is answered as not shown.
- **`PointOverText`** is a point over the text the menu acts on, which is what the text input document has selected. The
  Mac opens such a menu with `popUpContextMenu`, so that `AppKit` adds what it adds to a text view's: AutoFill, and
  Services while text is selected. The content view gives a service the selected text as plain text
  (`validRequestorForSendType:returnType:`), and puts what the service gives back over the selection by
  `replace_range_as_own_step`. Services in the Mac's own menus reach the selection of a focused text field of the
  app's the same way, since it is the document's selection too. A choice among `AppKit`'s own items is told as nothing
  chosen. Every other host takes it as `Point`.
- **A menu the app wants as the kit's** on this platform is never asked for (`docs/design/components.md`, "The menu").
- **A host whose `menus` is `Drawn`** gets no `ShowMenu`, and the kit draws the menu.

| | Linux desktop | macOS | iOS | Test host |
|---|---|---|---|---|
| `menus` | `Drawn` | `Platform`: `NSMenu` | `PlatformWithButtonRows`: `UIMenu` | either; a script's host line says which |
| A ticked, greyed and destructive item | | the item's `state`, `isEnabled` false, and its label in `systemRedColor`, but over the highlight in the colour of every label there | the action's `state`, and its `Disabled` and `Destructive` attributes | kept for a script to read |
| A second line | | the item's `subtitle`, from macOS 14.4; left out before. `AppKit` puts it after the label in the item's accessibility label, as "Journal, 3 notes": seen once on macOS 26.6.2, in a program outside Notebook | the action's `subtitle`, which `UIKit` puts after the title in the accessibility label, as "Journal, 3 notes" (`tools/ios-scenarios/s50-platform-menus.sh` checks it) | kept for a script to read |
| A row of buttons | | never handed one | an inline `UIMenu` whose `preferredElementSize` is `Medium`, each action titled with the short label, its `accessibilityLabel` the whole one without its ellipsis | kept for a script to read, on a host that shows rows |
| An item's picture | | the item's `image`, the system's symbol `plus`, `pencil` or `trash`, which `AppKit` draws in the ink of the menu's words, over the highlight too; the host colours only the words of a deletion red. In a menu with a picture, each line without one has an empty `image` of the widest one's size, since `AppKit` lines words up only between two separators | the action's `image`, the system's symbol `plus`, `pencil` or `trash` | kept for a script to read in a row of buttons |

### Rows the platform lifts

On a host whose `held_rows` is `LiftedByPlatform`, the platform times a finger held on a row of a list, raises the row
and opens its menu beside it (#1092, ADR 0024). The app keeps saying which row that is, what it looks like and what its
menu holds:

```
App::held_row() -> Option<HeldRow>
App::place_of_row(HeldRowId) -> Option<Rect>
HeldRow { id: HeldRowId, rect: Rect, corner_radius: f32, display_list: DisplayList }
HostEventKind::HeldRowLifted { id: HeldRowId, at: Point }
HostEventKind::LiftedRowBack
```

- **`held_row`** is the row a finger rests on whose menu would open, and `None` once the finger has scrolled, swiped or
  panned. The host asks as the platform starts to follow the finger, before anything is lifted. The host keeps the rule
  that one menu opens at a time: it lifts nothing while a menu, an alert or a day picker of the platform's is open or waits to
  open, and looks again just before it sends `HeldRowLifted`, since another finger may have opened one meanwhile. The display
  list holds what the app draws for the row, with its background.
- **`HeldRowLifted`** comes as the platform opens the menu. The app takes the finger's press as ended, asks for the
  menu with `ShowMenu`, in this call or in the frame the host draws right after it, and leaves the row out of its
  frames. The host shows that menu beside the row and passes over the menu's anchor. When the app asks for none, as
  when the row has gone, the host opens nothing and sends `LiftedRowBack` at once.
- **`LiftedRowBack`** comes as the platform puts the row back, after `MenuClosed`, and the app draws the row again. What the
  platform still shows of the row fades over it.
- **`place_of_row`** says where the row lies as of the last frame, for the platform to put it back there and to keep it
  over its place while the strip or the list still moves. It is `None` once the row has left its list, or lies so far
  out of sight that the list keeps no view of it.
- **The iOS host** has one `UIContextMenuInteraction` on the root view. UIKit copies no Metal layer into what it lifts,
  so the host draws the row off the screen, reads the picture back, and gives UIKit an image view that lies over the
  row's place. As the menu closes that view goes behind the app's drawing, the app draws its row again, and UIKit is
  given an empty view in the row's place to fade to (`docs/research/ios-native-menus.md`, "The row lifted by iOS").
  It closes the menu as the app goes to the background, where UIKit would leave the row up. A row held while the last
  one still fades is lifted as any other: the host ends the last lift then. The last row's picture stays behind the app's
  drawing until UIKit is done, and no longer follows the list or the strip.

### Alerts the platform shows

ADR 0024 gives iOS and macOS their own alerts too. The app describes every dialog as data already, for the kit's dialog
view (`docs/design/components.md`, "The dialog"). On a host whose `alerts` is `Platform`, that view hands the data over
instead of drawing it, as the menu view does, but for the two kinds of dialog at the end of the list below:

```
ServiceRequest::ShowAlert(Box<PlatformAlert>)
PlatformAlert { title: String, message: Option<String>, field: Option<AlertField>, buttons: Vec<AlertButton> }
AlertField { text: String, placeholder: String, label: String, check: AlertFieldCheck }
AlertFieldCheck::Accepted | Refused { problem: Option<String> }
AlertButton { label: String, kind: AlertButtonKind }
AlertButtonKind::Cancel | Default | Destructive
HostEventKind::AlertTextChanged { alert: RequestId, text: String }
HostRequest::AlertFieldChecked(RequestId, AlertFieldCheck)
ServiceResult::AlertAnswered(AlertAnswer)
AlertAnswer { button: Option<usize>, text: Option<String> }
HostRequest::CloseAlert(RequestId)
```

- **It is a service**, for the reasons a menu is one. The reply comes when the alert closes: `button` is the place of
  the button pressed among `buttons`, from 0, and `text` is all the text its field held then. `button` is `None` when
  the alert closed with no button pressed, which the kit takes as a press of `Cancel`. So it does `Failed(Unavailable)`,
  the reply for an alert the host cannot place, as with no window.
- **The alert opens after the host's call has returned**, and everything but its own input goes on while it is open:
  wakes, replies, frames and changes of state reach the app, so saving and sync go on. The host never runs an alert in a
  loop of its own.
- **The alert's input is the platform's.** While it is open no pointer or key reaches the app, and the app takes no text
  input: it sends `Stop` in the call it asks in, or before. Which of the two comes first in that call's requests does
  not matter, since the alert opens after the call has returned. A press that is down as the alert opens ends with a
  pointer `Cancel`. A press outside the alert does nothing.
- **Which key presses what:** Escape presses the `Cancel` button. Return presses a `Default` button that is not
  disabled, and never a `Destructive` one. In an alert with no `Default` button UIKit's Return would press the
  `Destructive` one, so `host-ios` makes `Cancel` the preferred action there, which Return then presses and iOS draws
  as the emphasized one. `host-macos` gives `AppKit` the keys itself, and gives Return to no button there; Space presses
  the focused button, which is `Cancel`. Return and Escape typed in the field press the same buttons. The kit's own
  dialog differs: there Return on a focused `Destructive` button presses it.
- **The field** opens with the keyboard's focus and `text` selected. The host sends `AlertTextChanged` with all the text
  the field holds each time it changes, however it was changed: typed, composed, pasted or dictated. The app answers
  with `AlertFieldChecked` among the requests of that same call, so the host never shows a check of older text. An
  Apple host shows a check only as that answer, and one sent in any other call shows nothing. While it is `Refused` the
  `Default` button is disabled (`PlatformAlert::disables`), and `problem`, when there is one, shows in the alert.
  `AlertField::check` is the check of the text it opens with: a dialog may open refusing its text with no problem to
  show yet. The app checks what it is answered once more, and trusts no host to have disabled a button.
- **The Mac's menu bar** stays in reach while an alert is open. Cut, Copy, Paste, Select All, Undo and Redo then act on
  the alert's field, and every other item of the app's is greyed, but for Quit, which closes the alert and quits.
- **`CloseAlert`** closes an alert whose opener is gone, as when a sync takes the note or the notebook away, or the app
  comes back after long away. The request is still answered, with `button: None`. The app asks for it
  before it starts text input again in the same call. An alert that waits to open is then
  never opened. One for an alert that closed already does nothing, since the two can cross.
- **An answer the app refuses:** a dialog stays open until its opener closes it. When the opener keeps it open after an
  answer that was not `Cancel`, the kit asks for the alert again, with the text it was answered.
- **One alert is open at a time.** A host asked for a second opens it once the first closed. One asked for by a menu's
  item opens after that menu closed, and a menu asked for while an alert is open opens after that alert closed. When
  both are asked for in one call the menu opens first, whichever was asked first, and the alert once it closed.
  Nothing in the app asks for both. The rule is there so that every host does the same: `host-apple` keeps it for iOS
  and macOS, and the test host does as they do.
- **An Apple host opens an alert once it has followed what the app asked of text input** (`ScrollerHost::take_alert_to_open`),
  so that UIKit and AppKit find no text of the app's with the keyboard, which they would give it back to afterwards. The
  app asks for the keyboard again itself where the kit's dialog would leave it up.
- **It follows the app's own appearance**, as asked with `SetAppearance`, and shows over a platform sheet, which stays
  open behind it.
- **The warm-up waits** while an alert waits or is open, as for a menu (`AppActivity::shown_by_platform_open`).
- **A dialog with no `Cancel` button** is never asked for: the kit draws it on every host, since an alert that
  closed with no button pressed would leave it unanswered.
- **A dialog the app wants as the kit's** on this platform is never asked for either (`docs/design/components.md`, "The
  dialog").

| | Linux desktop | macOS | iOS | Test host |
|---|---|---|---|---|
| `alerts` | `Drawn` | `Platform`: `NSAlert` as a sheet on the window, `Cancel` left of the other button, and under it where a label is too long for half the alert | `Platform`: `UIAlertController`, over whatever shows then, such as the platform sheet | either; a script's host line says which |
| The field | | one `NSTextField` as the alert's `accessoryView`, in its single-line mode, so that a line break pasted becomes a space, as in the kit's. The host also follows its editor's selection, since `AppKit` tells of no change made by composing text or by undo | the alert's own, from `addTextFieldWithConfigurationHandler:`, with no capitals, correction or spelling of the platform's, as the kit's | its text, and whether it is all selected |
| The problem with the text | | in place of the alert's message, and the alert grows to hold it | in place of the alert's message | kept for a script to read |
| `CloseAlert` | | ends the sheet, as a press of `Cancel` does | closes it with no animation, so that a sheet the app closes in the same call can go too | closed at once |

### Day pickers the platform shows

On the iPhone the owner asked for a note's written day to be set in iOS's own calendar (#1097, ADR 0024). An alert holds
no calendar, so a host has a second ability for it. On a host whose `day_pickers` is `Platform` the kit's `day_picker`
view (`docs/design/components.md`, "The calendar") draws nothing where the app wants the platform's, as it does on iOS,
and hands the host what it shows:

```
ServiceRequest::ShowDayPicker(PlatformDayPicker)
PlatformDayPicker { label: String, day: DaysSinceEpoch }
DaysSinceEpoch(i32)
ServiceResult::DayPicked(Option<DaysSinceEpoch>)
HostRequest::CloseDayPicker(RequestId)
```

- **It is a service**, answered when the picker closes: with the day it showed when the person pressed Done, or with
  `None` when they pressed Cancel, dragged it down or pressed outside it, or when the app closed it. A day tapped is told to nobody before
  Done. `Failed(Unavailable)`, the reply for a picker the host cannot place, counts as `None`.
- **A day has no time and no time zone.** It is counted from 1 January 1970 by the Gregorian calendar, whatever calendar
  the person's region uses to show it. The host turns the day tapped into that count, so that it is the same day in any
  time zone, around midnight and where the clocks change. `host-ios` works in the time zone the picker opened in, also
  if the device's changes meanwhile: it gives the platform the noon of the day to open on and counts the day of the
  moment the platform gives back by that zone's offset then (`day_in_zone.rs`).
- **Any day can be picked**, as in the kit's calendar, so the picker has no limits. The platform marks today itself and
  takes the week's first day and the names from the person's region.
- **It opens and closes by the rules of an alert** (above): after the host's call has returned, with wakes, replies and
  frames going on meanwhile; with no pointer or key reaching the app and the app taking no text input, for which it sends
  `Stop` in the call it asks in or before; a press that is down ends with a pointer `Cancel`; and it follows the
  app's own appearance. `CloseDayPicker` works as `CloseAlert` does, and comes before a `Start` of text input in the same call.
  They differ in one case, a close the app asks for while the sheet still goes down after a press: an alert answers with
  the button pressed, and a day picker with no day, though Done was pressed.
- **One menu, alert or day picker is open at a time.** A day picker asked for while a menu or an alert is open opens
  once that closed, and when several are asked for in one call the menu opens first, then the alert, then the picker.
- **The warm-up waits** while a day picker waits or is open, as for an alert.
- **It is no platform sheet** (`docs/design/platform-sheet.md`), though iOS shows it in one: the app draws nothing in
  it, so it has no area of the app's.

| | Linux desktop | macOS | iOS | Test host |
|---|---|---|---|---|
| `day_pickers` | `Drawn` | `Drawn`: the owner chose the kit's calendar beside the note | `Platform`: a `UIDatePicker` in its inline style in a sheet as tall as six weeks need, in which the calendar scrolls where the screen is lower, as with the iPhone on its side, under a bar with the label, Cancel and Done. The month and the year change by a swipe, the arrows or the platform's wheels. `CloseDayPicker` closes it with no animation, as an alert | either; a script's host line says which |

### Requests that are not services

| Request | What it asks |
|---|---|
| `Frame` | A frame at the next screen refresh |
| `WakeAt(HostTime)` | One `Wake` event at or after that time |
| `PointerShape(PointerShape)` | `Arrow`, `Text`, `Hand`, `Grab`, `Grabbing` or, since ticket #126, `ResizeSideways`, the shape over an edge that drags left and right: winit's `EwResize`, AppKit's `resizeLeftRightCursor`. Hosts without a pointer to shape ignore it. |
| `SetMinimumWindowSize(Size)`, `GrowWindow { left, right, motion }` | As under "The window's least size and growing it" |
| `SetWindowButtonsOpacity(f32)`, `SetWindowEdgeOpacity(f32)` | How opaque the window's own buttons, where `AppArea::window_buttons` says, and the window's bright edge are drawn from now on, each from 0 to 1. Both are at 1 until the first. The app asks for each opacity of a fade, at most one of each a frame however many events come between, and for none once it has ended (`docs/design/sidebars.md`, "When chrome fades"). The host may draw them at 1 whatever was asked. Only the macOS host carries them out; every other ignores them. |
| `TextInput(TextInputRequest)` | As under "Text input" |
| `SetScroller(Scroller)`, `RemoveScroller(ScrollerName)` | As under "Scrolling" |
| `Close` | Close the window, after `CloseRequested` |
| `ShowSheet { height }`, `CloseSheet` | Show a platform sheet for views of the app, and close it (`docs/design/platform-sheet.md`). Sent only to a host whose `sheets` is `Shown`. |
| `ShowEditMenu` | Show the platform's edit menu at the selection, without cut, copy, paste and select all. Sent only to a host whose `edit_menu` is `OnRequest` (below, and `docs/design/toolbar.md`). |
| `LookUp(TextToLookUp)` | Show the platform's panel of what it knows of a text, such as its definition: `text`, where it starts on its first line's baseline (`baseline_start`), or where the pointer was pressed when that lies outside the app area or is not laid out, and `text_size`, since the Mac draws the text again, lit, over the app's. Sent only to a host whose `text_look_up` is `Panel`. |
| `SetMenuBar(MenuBar)` | As under "The menu bar" |
| `CloseMenu(RequestId)` | Close the menu this `ShowMenu` asked for (under "Menus the platform shows"). Its reply still comes. |
| `CloseAlert(RequestId)` | Close the alert this `ShowAlert` asked for (under "Alerts the platform shows"). Its reply still comes. |
| `CloseDayPicker(RequestId)` | Close the day picker this `ShowDayPicker` asked for (under "Day pickers the platform shows"). Its reply still comes. |
| `AlertFieldChecked(RequestId, AlertFieldCheck)` | What the app says of the text in an alert's field, in answer to `AlertTextChanged` (under "Alerts the platform shows") |
| `SetAppearance(AppearanceAsked)` | As under "The appearance the platform draws in" |

None of these has a reply. Their effect shows in later events.

### The appearance the platform draws in

The person can choose to have the app light or dark whatever the platform is (#199, `docs/design/settings.md`). The app
draws its frames itself, and the platform draws the title bar, the scroll bars, the edit menu and the on-screen keyboard:

- **`SetAppearance`** is sent as the app starts and whenever the person's mode changes, with `AppearanceAsked`:
  `PlatformsOwn` under System, and `Always(Light)` or `Always(Dark)` under the other two.
- **`Preferences::appearance` stays the platform's own** whatever was asked, so that the app can go back to it.
- **An Apple host gives its window an appearance for `Always` and none for `PlatformsOwn`.** The request says which, as
  the host cannot tell Dark chosen on a dark platform from System on one: the first has to stay dark as the platform
  turns light, and the second has to follow. A window with an appearance of its own hears nothing of the platform's
  changes, which change nothing it shows; the layout pass that follows a request reads the platform's again.
- **The Linux host gives its window the appearance to draw in for either**, since winit sends no change of theme on
  Linux, and on X11 takes no theme for a dark one.

| | Linux desktop | macOS | iOS | Test host |
|---|---|---|---|---|
| `SetAppearance` | winit's theme for the window, which its frame follows where winit draws it | the window's `appearance` | the window's `overrideUserInterfaceStyle` | kept for a script to read |

### The menu bar

Ticket #139 adds the platform's menu bar, which the Mac has and the other platforms do not:

```
HostRequest::SetMenuBar(MenuBar)
MenuBar { application_menu: Vec<MenuBarItem>, menus: Vec<MenuBarMenu> }
MenuBarMenu { title: String, entries: Vec<MenuBarEntry> }
MenuBarEntry::Item(MenuBarItem) | Submenu(MenuBarMenu) | Separator
MenuBarItem { label: String, key: Option<MenuBarKey>, action: String, enabled: MenuBarItemEnabled, checked: bool }
MenuBarKey { character: char, shift: bool, alt: bool }
MenuBarItemEnabled::Always | Never | WhileClipboardHolds(Vec<String>)
HostEventKind::MenuBarItemChosen { action: String }
```

- **The app says what its menus hold**, after the platform's own application menu. That menu keeps Quit, and the app's
  `application_menu` items lie at its top over a separator: "Appearance…" since #199. The app sends the
  whole menu bar after `Started` and again whenever any of it changes, such as an item that reads Hide in place of
  Show once its sidebar opens. Each request replaces the one before.
- **An item names an action** of the action table (`notebook-editor`), by its name, such as `"show or hide notes
  sidebar"`. Choosing it, by the pointer or by its key, sends `MenuBarItemChosen` with that name, and the app runs the
  action as a key naming it would: New Note, the sidebars' items, the Spelling submenu's and Find act wherever the
  keyboard's focus is, and the other items of the menu bar's Edit menu act on what has the focus. The contract holds no
  Notebook type: the name is a string the app gave.
- **`key`** is the key that chooses the item with the platform's command modifier held, `n` for ⌘N, and with Shift or
  Alt (Option on the Mac) where it says so. On the Mac the menu bar takes the key before the window does, so the app
  hears the choice and not the key, and acts once; the action is the same.
  The macOS host gives `AppKit` a key held with Shift as its capital letter: with the small letter and Shift in the
  mask, ⇧⌘Z and ⌥⇧⌘V went past the menu to the window (seen on the Mac, 20 December 2026).
- **`enabled`** (#700) greys an item whose action can do nothing. The app knows its own steps and selection, and sends
  the menus again when an item turns from `Always` to `Never` or back. It does not know the clipboard, which another app
  can fill without Notebook hearing of it: an item that pastes names the formats it reads (`WhileClipboardHolds`), and
  the host looks at which types the clipboard holds, not at its contents, as the menu opens and as the item's key
  arrives. A clipboard that cannot tell leaves the item enabled, so no paste is refused on an older answer or a guess,
  and so does a host with no clipboard to ask, or one asked while it is still busy with another event.
- **`Submenu`** (#715) is a line that opens a menu of its own, titled as that menu is. Choosing an item in it, and
  asking whether one is enabled, go as for any other item.
- **`checked`** (#715) puts a check mark beside an item, as for a switch that is on. The app sends the menus again when
  it changes. Tried on the Mac on 25 December 2026, with no window: an item of the submenu sent its action, and the
  menus sent again moved the check marks in the menus already shown.
- **The Spelling submenu** (#715) ends the menu bar's Edit menu on a host whose `spell_checker` is `FindsAndReplaces`.
  It holds Check Spelling While Typing and Correct Spelling Automatically, each checked while it is on. They are enabled
  and act wherever the keyboard's focus is (`docs/design/spelling.md`, "The two switches").
- **The menu bar's Edit menu** (#700) holds Undo, Redo, Cut, Copy, Copy as Markdown, Paste, Paste and Match Style,
  Select All and Find, and the Spelling submenu. All but the submenu act on what has the keyboard's focus: the notebook
  view, or an open dialog or a text field, where the app takes a choice as a press of the item's key. Undo and Redo
  follow `has_step_to_undo` and `has_step_to_redo` of the text input document, so the menu and the iPhone's undo
  gestures agree. A field has no use for Undo, Redo, Copy as Markdown and Paste and Match Style, as it keeps no steps
  and holds plain text; a dialog with no field focused has none for any of the items, and Find is disabled under any
  dialog. The open settings pane counts as a dialog here. With the focus on another control, such as the note list, Find
  is enabled, and so are Undo and Redo while there is a step, so that a note deleted from the note list comes back from
  there (#693). The keys of the other items are ignored there.
- **No reply.** A host with no menu bar ignores the request, and the app's keys reach the same actions there.

| | Linux desktop | macOS | iOS | Test host |
|---|---|---|---|---|
| `SetMenuBar` | ignored: the window has no menu bar (`docs/not-yet.md`) | each menu an `NSMenu` after the application menu, each item an `NSMenuItem` with the key as its key equivalent and the action's name as its represented object, sending `menuBarItemChosen:` to the content view, which answers `validateMenuItem:` with whether it is enabled, and `state` as its check mark. A submenu is the `submenu` of its line. Menus that hold the same entries as those shown are changed in place, so an open menu and the items `AppKit` adds to a menu titled Edit stay. The application menu's items go at the top of the `NSMenu` that holds Quit, and are changed in place too | ignored | kept for a script to read and choose from |

## What lies under a point

```
App::hit_kind(&self, point: Point) -> HitKind       // Text, TextTakingTaps, SelectionHandle, Control,
                                                    // ControlLettingPans, Toolbar, KeepsPans or Background
App::is_bare_paper(&self, point: Point) -> bool     // by default, whether hit_kind answers Background
App::leaves_finger_to_platform_view(&self, point: Point) -> bool    // by default true; under "Whose a finger is"
App::scroller_may_take_finger(&self, point: Point, scroller: ScrollerName) -> bool    // by default true; docs/design/gestures.md
App::contest_of_finger(&self, finger: PointerId) -> ContestOfFinger    // by default LeftToThePlatform; docs/design/gestures.md
```

A host whose platform runs its own gestures over the text (`handles_selection_gestures`, iOS's
`UITextInteraction`) asks this before letting such a gesture begin, so a tap on the toolbar reaches the app and a
tap on a note reaches the platform's selection gestures. Hosts that run no gestures of their own never ask.

The app answers `TextTakingTaps` over a misspelled word whose tap opens its spelling bar (`docs/design/spelling.md`,
"The iPhone"). It is text, and the platform's gestures begin there but for its single tap, which the host refuses, so
the tap is the app's and brings no menu of the platform's. The host tells by the recognizer's name.

The app answers `Toolbar` over the toolbar and its menu, and over the spelling bar, so a host lets no text gesture
of the platform begin there, and a finger's pan that starts there scrolls the notebook nothing, whatever its direction
(the owner's rule, 21 November 2026). Over the toolbar's row or the spelling bar's, a scroller of its own, the row takes
a pan along its axis and none goes on to its parent; over the parts of the toolbar no scroller covers, such as its menu,
the scroller under it lets no pan begin. On iOS the notebook's scroll view refuses its own pan wherever one starts over
`Toolbar`. A wheel's or a trackpad's scroll over the toolbar keeps the nesting rule under "Scrolling".

The app answers `KeepsPans` over a surface of its own that lies over scrollers and scrolls none of them, as the header
of the kit's sheet does, and the view behind the sheet, which shows above it and where a drag has moved it
down from; the sheet's body answers `Control` where no view in it says otherwise. A finger's pan that starts there
begins on no scroller, whichever lie under it and whatever its direction, so no scroller takes the finger from the app
and its moves keep coming: on iOS the notebook's scroll view and each child refuse their pan there, and a touch whose
`Down` the app does not take is watched, so the app is offered its moves as it is those of a touch on a control. In the
simulator, before there was this answer, the note list's scroll view behind the sheet took a drag down the sheet's
header, and the sheet did not close (#203). A wheel's or a trackpad's scroll keeps the nesting rule there too.

The app answers `SelectionHandle` on each end of a selection that is no caret, as far around it as `UITextView` lets a
finger take hold of its handle (`docs/research/ios-selection-handles.md`), whatever else lies there: text, the paper
above a note's first line or below its last, or a list marker. The platform's selection gestures may take a finger
there, and no scroller's pan begins there. The host sends the app the touch as it does one on `Text`, so that a tap on
a short selected word closes the toolbar's More menu, and the app takes none of it: no pane moves, and a list marker
there is not pressed. The app answers it only for what holds the text input: the notebook view, or a text field of the
kit, a dialog's too, which answers it inside its own rectangle alone and not over its clear button (#1010). From
`PlatformSelectionDragStarted` to `PlatformSelectionDragEnded` the finger is the platform's: the host lets no
scroller's pan of the notebook begin, ends one under way, and moves the notebook only by its own edge scrolling, and
the app's panes let go of the finger (#947). With no pan of the notebook, the keyboard is not pulled down either.

The app answers `Control` over the new note control and over a list marker, which a finger holds for 400 ms to drag its
list item, and `Text` over any other part of a block, both where the last frame drew them, a bounce included. A finger
the app takes reaches it as `PointerEvent`s with a pointer of its own; a second finger that touches down while the
first holds a list item puts the item back, as a `Cancel` of the first does.

The app answers `ControlLettingPans` over a control that scrolls with the content of the scroller it lies in, as a note
info header's date lines and its Note Actions button do in the info sidebar, whose drag up and down scrolls the notebook
view. The control takes the finger's press as on `Control`, but the scroller's pan may still begin, and the app is then
sent the finger's `Cancel`, so the control does nothing, as a button in a `UIScrollView` lets go. On iOS the app's hold
of a touch otherwise keeps every pan of the notebook's scroll view from beginning, so a drag from a date line scrolled
nothing (#1039); `s43-pan-from-a-note-info-headers-buttons` in `tools/ios-scenarios/` shows it. The rows of the note
list need no such answer: a child scroll view's pan takes a touch the app holds.

On iOS a view that holds text input has gestures of `UITextInteraction`, and those that wait for a second tap keep a
finger's lift from the view for 0.3 s. A finger the app takes over that view, as on the info sidebar's buttons, is
taken from them as it goes down, so the app hears of the lift at once (#1089), as
`s56-finger-answers` in `tools/ios-scenarios/` measures. A gesture that has begun, such as a drag of the selection, or
that has another finger on it, goes on. A control over a child scroll view, such as the new note control over the note
list, never had them.

A host whose title bar lies over the app area, the macOS one, asks `is_bare_paper` whether a drag from a point may move
the window. It is a question of its own since `hit_kind` says more of some bare points: the paper beside the text is
`Text`, as a tap there places the caret, and an open sidebar is `Control` all over, as it keeps the pointer from the
notebook view under it. The paper beside the text column, a sidebar's own surface and what a dialog dims around its
panel are bare. Text between the column's sides, the buttons, rows and fields on a sidebar, a sidebar's edge and the
toolbar are not.

## Host abilities

Shared code never asks which platform it runs on (ADR 0006), but for the interface kit's one picking function, which
reads `host_platform` (ADR 0026). Shared code reads `HostAbilities`, which the host reports in
`HostState`. These are the abilities Phase 1 needs:

| Ability | Values | Linux desktop | macOS | iOS | What shared code does with it |
|---|---|---|---|---|---|
| `primary_pointer: PointerKind` | `Mouse`, `Finger`, `Pen` | `Mouse` | `Mouse` | `Finger` | Sizes controls to be hit, chooses touch behaviour such as handles over a selection, and whether a hover shows anything |
| `draws_caret: bool` | | `false` | `false` | `true`, through `UITextInteraction` | When `true`, the display list leaves out the caret and the app runs no blink |
| `draws_selection: bool` | | `false` | `false` | `true`: the highlight, the handles and the loupe | When `true`, the display list leaves out the selection highlight and handles, which the host draws over the frame, and holds the slot of its selection views, after which comes what goes over them |
| `handles_selection_gestures: bool` | | `false` | `false` | `true`: tap, double tap, long press and handle drags | When `true`, the app starts no selection gesture of its own; the platform moves the selection through `set_selection` |
| `scrolling: Scrolling` | `AppMomentum`, `HostScroller` | `AppMomentum` | `HostScroller` | `HostScroller` | As under "Scrolling" |
| `haptics: Haptics` | `Played`, `NotPlayed` | `NotPlayed` | `Played`: `NSHapticFeedbackManager` | `Played`: `UIImpactFeedbackGenerator` and `UISelectionFeedbackGenerator` | When `Played`, the app asks for a haptic as a gesture arms and disarms, and as a list drag lifts and changes where it would land (under "Haptics") |
| `paste_control: PasteControl` | `Drawn`, `Platform` | `Drawn` | `Drawn` | `Platform`: a `UIPasteControl` | When `Platform`, and the kit picks the platform's version (`paste_control_version_on`, `docs/design/native-views.md`), the toolbar leaves its Paste control's word to the platform's own paste control, whose place each frame gives in the slot for it, and a press on it comes as `PlatformPasteControlPressed`, which a focused text field of the kit's takes as Paste, in the app area or the platform sheet, and which the app otherwise takes as a press on the toolbar's Paste (`docs/design/toolbar.md`). It takes what the clipboard holds in the formats the app last asked to read or check the clipboard for, and plain text |
| `segmented_controls: SegmentedControls` | `Drawn`, `Platform` | `Drawn` | `Drawn` | `Platform`: a `UISegmentedControl` | When `Platform`, a form's segmented control is the platform's own where the app wants it (`docs/design/native-views.md`), laid at its slot and measured with `MeasureSegmentedControl`, and a choice in it comes as `PlatformSegmentChosen` |
| `menus: Menus` | `Drawn`, `Platform`, `PlatformWithButtonRows` | `Drawn` | `Platform` | `PlatformWithButtonRows` | When not `Drawn`, the kit's menu view draws nothing and asks for the menu with `ShowMenu`, but for a menu its use wants drawn on that platform (under "Menus the platform shows") |
| `held_rows: HeldRows` | `TimedByApp`, `LiftedByPlatform` | `TimedByApp` | `TimedByApp` | `LiftedByPlatform`: a `UIContextMenuInteraction` | When `LiftedByPlatform`, a list times no finger's hold itself, and opens a row's menu when the host says the row is lifted (under "Rows the platform lifts") |
| `alerts: Alerts` | `Drawn`, `Platform` | `Drawn` | `Platform` | `Platform` | When `Platform`, the kit's dialog asks for the alert with `ShowAlert` and draws nothing, but for a dialog with no `Cancel` button and one whose use wants the kit's version there (under "Alerts the platform shows") |
| `day_pickers: DayPickers` | `Drawn`, `Platform` | `Drawn` | `Drawn` | `Platform` | When `Platform`, the kit's day picker asks for the platform's with `ShowDayPicker` and draws nothing, but for one whose use wants the kit's calendar on that platform, as every use does but on iOS (under "Day pickers the platform shows") |
| `edit_menu: EditMenu` | `None`, `OnRequest(name)` | `None` | `None` | `OnRequest("Open iOS Menu")` | When `OnRequest`, the toolbar's more control offers the platform's edit menu under that name and sends `ShowEditMenu`; the host never shows that menu by itself in the app area, only beside a field in the platform sheet, and sends `EditMenuWanted` at each moment the platform would have shown it, saying whether a short tap that left the selection as it was came just before (`docs/design/toolbar.md`) |
| `text_look_up: TextLookUp` | `None`, `Panel` | `None` | `Panel`: `showDefinitionForAttributedString:atPoint:` | `None` | When `Panel`, the context menu offers Look Up, which sends `LookUp` (`docs/design/toolbar.md`, "The context menu") |
| `covered_top: CoveredTop` | `Backed`, `TextOnly` | `Backed` | `Backed` | `TextOnly`: the status bar draws nothing behind its text | When `TextOnly`, the app fades the notes out into the paper over the band `covered.top` reports, evenly from the paper alone at the top of the app area to none half the band's depth below it |
| `secrets: Secrets` | `Shared`, `DeviceOnly`, `Unavailable` | `DeviceOnly`: files in the data folder | `Unavailable` until it is signed with a profile | `Shared`: iCloud Keychain | When `Unavailable`, the app starts no sync and holds no sync status (`docs/design/sync.md`, "The host's key store") |
| `key_conventions: KeyConventions` | `CommandKey`, `ControlKey` | `ControlKey` | `CommandKey` | `CommandKey` | Which keys move and select by word and by line, and which modifier makes a shortcut: `CommandKey` is ⌘ for shortcuts, ⌥ for words and ⌘ for line ends; `ControlKey` is Ctrl for shortcuts and words, and Home and End for line ends |
| `sheets: Sheets` | `NotShown`, `Shown` | `NotShown` | `NotShown` | `Shown`: a `UISheetPresentationController` | Whether the app may show views of its own in a sheet of the platform's, which adds a second area beside the app area (`docs/design/platform-sheet.md`) |
| `window_growth: WindowGrowth` | `EitherSide`, `RightSide`, `Never` | `EitherSide` on X11, `RightSide` on Wayland, `Never` while maximised or full screen | `EitherSide`, `Never` in full screen | `Never` | Whether to ask for room with `GrowWindow` when a sidebar opens with none beside the text, and on which side; where none can come, the text column narrows instead (under "The window's least size and growing it") |
| `spell_checker: SpellChecker` | `None`, `FindsAndSuggests`, `FindsAndReplaces` | `None` | `FindsAndReplaces`: the shared `NSSpellChecker` | `FindsAndSuggests`: a `UITextChecker`, asked in each of the person's languages | When not `None`, the app asks for the misspelled words of the blocks near the viewport and underlines them, and for the spellings to suggest for one. With `FindsAndSuggests` a finger's tap on one opens the app's menu, and the platform's keyboard replaces typed text (`docs/design/spelling.md`) |
| `settings_platform: &'static str` | At most 16 characters of `a-z0-9`, never empty | `linux` | `macos` | `ios` | The name a setting's value is stored and sent under when it goes only to the devices of one platform, such as the font weight. It is data: shared code compares it with stored names and never with a literal, and never branches on it (`docs/design/settings.md`, "What the host contract gains") |
| `host_platform: HostPlatform` | `Ios`, `Macos`, `Linux` | `Linux` | `Macos` | `Ios` | Which version of an adaptive component the app wants. Only the interface kit's one picking function reads it (rule 32 of `docs/architecture.md`, `docs/design/native-views.md`) |

- The test host reports whatever mix a test asks for, so iOS's behaviour can be tested on Linux.
- An ability that changes while the app runs comes in a `StateChanged`, like any other part of `HostState`.
- The values in the iOS column are what the prototype did, and what the iOS host reports; ticket #54 settled them
  (below).
- `haptics` is `Played` in the iOS column, and the iOS host plays them since ticket #55. The macOS host reports
  `Played` since the list drag's haptics (#87), and plays only `PlaceChanged` and `Caught`.

## The platform's emoji font

Emoji are drawn from the platform's own colour emoji font, which the app's bundled fonts leave out. Which file that
is, and how the platform's text system sizes its glyphs beside text, differ by platform, so the host says
(ADR 0006). It is not part of `HostState`: the font is part of the layout fingerprint the app reads saved note heights
by, so the program hands it to the app when it makes it, beside the data folder (`ProgramPlaces::emoji_font`,
`NotebookApp::with_emoji_font`), before the host starts the app.

```
EmojiFont
  file:   PathBuf
  sizing: EmojiFontSizing   TextSize | CoreText
```

| | Linux desktop | macOS | iOS |
|---|---|---|---|
| `file` | Noto Color Emoji at the first of the paths Debian, Ubuntu and Arch install it at | `/System/Library/Fonts/Apple Color Emoji.ttc` | `/System/Library/Fonts/CoreAddition/AppleColorEmoji-160px.ttc`, under `SIMULATOR_ROOT` in the simulator |
| `sizing` | `TextSize`: at the text's size, as wide as the font says | `CoreText`: as Core Text sizes Apple Color Emoji | `CoreText` |

- The host opens the file by its path and never scans the system's fonts; `None` when the file is not there leaves
  emoji drawn as boxes. `text-layout` maps the file into memory, so the 192 MB Apple font costs nothing at launch.
- `CoreText` is the rule measured in `docs/research/emoji.md`: below 24 points the glyph is drawn larger than the
  text, spaced by the font's `trak` table, each emoji a whole number of points wide.
- The test host's scripts draw emoji from a subset of Noto Color Emoji in `assets/fonts/test/`, at `TextSize`, so a
  script's frames do not depend on the machine.

## The platform's own font

The font "System" names in the settings pane, San Francisco on Apple's devices, is read from the platform's own files,
which the program hands the app as it hands the emoji font, and for the same reason (`ProgramPlaces::system_font_files`,
`NotebookApp::with_system_font_files`).

```
SystemFontFiles
  upright: PathBuf
  italic:  PathBuf
```

| | Linux desktop | macOS | iOS |
|---|---|---|---|
| `upright` | none | `/System/Library/Fonts/SFNS.ttf` | `/System/Library/Fonts/Core/SFUI.ttf`, under `SIMULATOR_ROOT` in the simulator |
| `italic` | none | `/System/Library/Fonts/SFNSItalic.ttf` | `SFUIItalic.ttf` beside it |

- The host looks whether both files are there and opens neither. The app opens them when text is first set in the
  font, which its labels always are and its notes unless EB Garamond is chosen, and draws Inter when there are none or
  one cannot be read (`docs/design/settings.md`, "The platform's font").
- A script's `system font stand-in` line has copies of EB Garamond's files stand in for them.

## What the iOS experiment could change

Ticket #10's verdict is in (`docs/research/ios-host-in-rust.md`): the iOS host can be written in Rust, with no
Swift layer. The experiment ported the prototype's host as it was, linked to the prototype's own core, so it tested
the host's language and none of the parts below. Each stays open until the iOS host is built to this contract far
enough to show it, and a change to any of them is a change to this note first.

### Settled by the iOS skeleton

Ticket #20 built the iOS host to this contract for the walking skeleton: one scene, a `UIScrollView` the host owns
(`Scrolling::HostScroller`), and frames drawn on the processor. It settled two points, with no change to the
contract (`docs/research/apple-skeleton.md` has the run):

- **`KeepAnchor` on `UIScrollView`.** The host applies `KeepAnchor` by setting the scroll view's `contentOffset`
  property, and the platform's momentum carries on from the new offset. Over 40 fast swipes through the large
  generated library, the app moved the scroll view 552 times to keep the viewport anchor while it decelerated, and
  it was still decelerating after every one of them. Of the 305 moves larger than one step of the momentum, the
  next place the scroll view reported was one step on from the new offset 241 times and from the old one 11 times;
  the rest fit neither, mostly where a new swipe began. `Jump` uses `setContentOffset:animated:` with `NO`, which
  stops the motion. Every move in the run came while the scroll view decelerated, so `KeepAnchor` during a drag was
  shown only by ticket #55 (below).
- **Frames inside the platform's commit.** The host draws in the scroll view's `layoutSubviews`, which UIKit runs
  for every change of the offset, and sets the drawn image as a layer's contents there, so a frame reaches the
  screen in the same commit as the offset it was drawn for. The order inside one pass is: report the scroll view's
  place with `ScrollerMoved`, draw the frame if one is wanted, then apply the app's `SetScroller`. The app sends
  `SetScroller` from `draw_frame`, after its layout and before it draws, so the frame is drawn for the offset the
  host applies straight after. The frame needs no other form, and nothing in the contract changed.

### Settled by the iOS text input

Ticket #54 built the iOS host's text input to this contract: a view that answers `UITextInput` from the app's
`TextInputDocument`, with `UITextInteraction` on it. It settled these points, with no change to the contract's
types. What the iOS and macOS hosts share of it is in `host-apple`: `Utf16Document`, the document counted in UTF-16
code units with the platforms' way of placing inserted and marked text, and the text input part of `ScrollerHost`.

- **Where the text input view lies.** The view is a subview of the scroll view, from the top of its content, as
  wide as it and as tall as the extent and one more viewport. What `UITextInteraction` draws on it (the caret, the
  highlight, the handles) therefore scrolls with the text in the platform's own commit, with no work per frame. The
  host turns a rectangle of the app area into the view's coordinates by adding the offset the app's viewport has
  the scroll view at (the `SetScroller` it asked for when one is not yet applied, else the place last reported),
  and a point of the view into the app area by taking it away, whatever scroller the text itself scrolls with: a point
  over a field of the kit lies as far down the view as the notebook is scrolled (#1010). While the scroll view
  bounces, the offset lies outside `0..extent` and the app draws the notes moved by the bounce, and answers the
  rectangles from the same picture, so the two agree. A caret or a selection the viewport does not show is answered
  where its laid out block lies, above or below the app area. The app draws the notes at the scroller's offset floored
  to a device pixel while the host adds the offset with its fraction, so the app asks for `Changed { geometry }` on
  every move of the scroller, including one within a device pixel that draws no frame: the platform's caret then steps
  with the drawn text and does not slide against it by the fraction.
- **Telling UIKit about the app's own changes.** The host tells UIKit after the change, never before:
  `Changed { text }` becomes `textWillChange:` and `textDidChange:` sent together around `selectionWillChange:` and
  `selectionDidChange:` sent together; `Changed { selection }` becomes the selection pair alone; and every `Changed`
  has `UITextSelectionDisplayInteraction` draw the caret and the selection again (`setNeedsSelectionUpdate`), which
  is all `Changed { geometry }` does, so a scroll never disturbs the keyboard's suggestions. The host follows the
  requests at the end of the scroll view's layout pass, once the app is free to be asked again. A command that
  UIKit's typing sends, `deleteBackward`, reaches the app as a `TextCommand`, and the `Changed` the app reports for
  it is not passed on: UIKit made the change and reads the document again itself. A command from a menu, such as
  `selectAll:`, is passed on as usual. A selection UIKit sets itself through `setSelectedTextRange:` is the one
  change of UIKit's own that is told back, with `selectionWillChange:` and `selectionDidChange:` around it: the
  keyboard works out whether to offer a capital only when told, and without them typed over a paragraph that a
  triple tap selected in lowercase. No scenario in the simulator showed UIKit needing the "will" earlier
  (`docs/research/ios-text-input.md`).
- **`UITextPosition` over a moving stretch.** A position holds a count of UTF-16 code units from the start of the
  input text and nothing else. The app moves the stretch only between compositions, and reports each move as a
  change of text and selection, which UIKit takes as a reason to ask for every position again. `InputOffset` does
  not change. The scenarios move the stretch between steps and showed nothing wrong; a handle drag that scrolls the
  stretch was not driven, and would reopen this point if UIKit held a position across it.
- **The platform's own undo (#695).** The text input view answers `undoManager` with a subclass of `NSUndoManager`
  that holds no history: `canUndo` and `canRedo` ask the text input document, and `undo` and `redo` each send the app
  one `TextCommand`, so the app's undo steps stay the only history. Shaking, the three finger gestures and an iPad
  keyboard's undo keys find it through the first responder, so they act only while the keyboard's focus is in the
  text, and do nothing in a text field. ⌘Z and ⇧⌘Z on a hardware keyboard do not go through it: the app takes the
  key press first, and a press it takes is not passed on to UIKit, so one press undoes once.
  `tools/ios-scenarios/s27-platform-undo.sh` shows the shake and the keys in the simulator. `idb` makes one touch at
  a time, so these are for the owner to try (#747): a three finger swipe left undoes and right redoes, a three finger
  tap's bar offers both, and an iPad keyboard's undo and redo keys work and light up once there is a step.
- **The iOS abilities.** `UITextInteraction` stays, so `draws_caret`, `draws_selection` and
  `handles_selection_gestures` are all `true` on iOS and stay three abilities: a platform could draw the caret and
  leave the gestures to the app.
- **`hit_kind` and `Cancel`.** UIKit asks the text input view's `gestureRecognizerShouldBegin:` before any gesture over
  it begins: its own text gestures, which `UITextInteraction` adds to it, and the gestures of the views it lies in, such
  as the scroll view's pan. The gate covers the text gestures only: the host lets one begin only where `hit_kind`
  answers `Text`, `TextTakingTaps` or `SelectionHandle` at the place the finger went down, and on `TextTakingTaps` not
  the one for a single tap. The scroll view's pan begins anywhere, on text as on a note's margin, a note separator or
  the paper below the last note, except where `hit_kind` answers `Toolbar` or `SelectionHandle` at the place the finger
  went down, while a gesture of the platform's drags the selection, and while the app holds a touch it took, but for one
  that went down on `ControlLettingPans`. UIKit asks about a pan once the finger has moved, so the host looks where it
  started. A touch that starts where `hit_kind` answers `Control` or `ControlLettingPans` goes to the app as
  `PointerEvent`s with `PointerKind::Finger` and a `PointerId` per touch; when the app ignores its `Down`, the touch
  goes on to UIKit. A touch that UIKit's gestures take from the view arrives as `touchesCancelled:` and reaches the app
  as `Cancel`. So does the lift of a touch on the text that tapped the caret in place, since the host answers that tap
  itself by asking for the edit menu (`docs/design/toolbar.md`, "A tap on the caret"). Before the lift of a watched
  touch that went down on `TextTakingTaps` the host has the keyboard make the correction it holds
  (`docs/design/spelling.md`, "The iPhone"). A touch that starts where `hit_kind` answers `Background` goes on to UIKit
  and also reaches the app, as its `Down` and then its `Up`, or its `Cancel` when the scroll view's pan takes it: the
  app takes the tap as a click in a note view's margin, which puts the caret at the note's start or end and so removes
  the selection (`tap-beside-notes-removes-the-selection`), and sends `RaiseKeyboard`, since UIKit's text gestures,
  which would raise the keyboard, do not begin there (`tap-beside-a-note-raises-the-keyboard-on-ios`). A lifted list
  item holds the scroll view still with nothing more from the host: the touch the app took never begins the scroll
  view's pan (under "Settled by the iOS editor").
- **When the keyboard rises.** `Start` lets the text input view become first responder and gives UIKit the content
  type, but does not make it first responder: the keyboard rises when the person taps the text and `UITextInteraction`
  makes the view first responder, as the old app did, or when the app sends `RaiseKeyboard`, also for a tap on a field
  of the kit's whose keyboard the platform put away, which makes it first responder unless it is already. The app may
  start text input at launch without the keyboard covering the notebook, and raises it at launch only when the launch
  opens to a blank note. `Stop` resigns first responder, which lowers the keyboard.
- **When the text input ends.** `resignFirstResponder` tells the app `TextInputEnded`, unless `Stop` made the view give
  it up. A drag of the text that takes the keyboard off the screen ends so, and one part way and back does not
  (`docs/research/ios-keyboard-dismissal-selection.md`). `UITextView` keeps its range undrawn there where the app's
  becomes a caret, and brings back an edit menu that showed, over nothing, where the app's toolbar stays hidden. After a
  drag part way and back `UITextView`'s menu comes back too, where the app's toolbar stays hidden, as after any scroll
  by the person (`docs/design/toolbar.md`). While the view is not first responder a tap near the caret is no tap on it,
  as the caret is not drawn: UIKit places the caret and raises the keyboard
  (`tools/ios-scenarios/s35-dismissed-keyboard-ends-the-selection.sh`).
- **Hardware keys.** The text input view sees each press first. While text is composed, and for a key that types or
  deletes with no ⌘ or ⌃ held, it hands the press to UIKit, so that autocorrection, capitals and the input methods see
  it as they see the on-screen keyboard, and the text arrives through `insertText:` and `deleteBackward`. Every other
  press, such as an arrow, Tab, Escape or a ⌘ shortcut, goes to the app as a `KeyEvent` first, and to UIKit when the app
  ignores it; its release follows it to the app. The app moves the caret with its own arrow keys, and tells UIKit with
  `Changed`. An arrow with ⇧ and no other modifier is the exception, settled by ticket #55: it goes to UIKit, which
  extends the selection through `positionFromPosition:inDirection:offset:` and `setSelectedTextRange:`, as in
  `UITextView`. When the app extended a selection backwards itself, UIKit set it to a caret straight after the app's
  `selectionDidChange:`, while ⇧ was held, as the frame log shows ("selection set by the platform" 10 ms after "change
  told to the platform"); with UIKit extending it, both directions are kept. ⌘V is the other: it goes to UIKit, which
  sends `paste:`, so that reading the pasteboard asks the person nothing (under "Settled by the iOS editor"). While a
  platform sheet shows with nothing of the platform's open over it, and no text input view is first responder, `UIKit`
  hands the presses to the window (`HostWindow`), which offers the app every key, also Return, Space and letters, since
  no text input is there to take them. So Tab and the arrows work among the sheet's controls (#1167). Without a sheet,
  from when the host dismisses it for the app, or under a menu or an alert, the app gets none of them.
- **The caret under a space bar drag.** The keyboard moves the selection itself while its space bar is held and
  dragged, by `closestPositionToPoint:` and `setSelectedTextRange:`, one character at a time, as for `UITextView`
  (`docs/research/ios-space-bar-caret.md`). A text input that answers `beginFloatingCursorAtPoint:`,
  `updateFloatingCursorAtPoint:` and `endFloatingCursor` is also told where the finger has taken the caret, and must
  draw that itself: UIKit draws no floating caret for a text input other than its own views. The host draws it, as
  it draws the platform's caret through `UITextInteraction` and the app knows nothing of it: a
  `UIStandardTextCursorView`, the platform's own caret view, in the text input view, centred on each point and as
  tall as the caret in the text, while the caret in the text is faded within 15 points of it and grey further away,
  as in `UITextView` on the caret's line (`host_ios::FloatingCaret`); `UITextView` keeps it faded with the floating
  caret on another line, and keeps the floating caret from going below the text's last line, where the host goes by
  distance alone and where the keyboard's point is, as the owner judged right on the phone. When the finger lifts, the floating caret settles onto the caret in
  the text over 0.06 s and goes. While it floats, the platform's own caret is hidden by switching its
  `UITextSelectionDisplayInteraction` off, and the host draws the caret in the text too, as a plain view in
  `UITextView`'s grey, the label colour at 30% opacity: UIKit puts back the look of its own cursor view whenever it
  lays it out, and a `UIStandardTextCursorView` keeps its own blue whatever tint it is given. The ghost fades in over
  0.13 s. The host tells
  the app with `KeyboardCaretFloatStarted` and `KeyboardCaretFloatEnded`, not as a drag of the selection, since iOS
  leaves its edit menu as it was (`docs/design/toolbar.md`), and does not tell the keyboard's input delegate of the
  selection moves the float makes. The keyboard's points are in the text input view, which scrolls with the text, so
  the floating caret scrolls with the text, as in `UITextView`. Brought near the top or the bottom of the text shown, it
  scrolls the scroll view from where `UITextView` does, which differs from a selection handle's, and at a selection
  handle's speeds, the same up and down, in place of `UITextView`'s, which race going down
  (`host_ios::FLOATING_CARET_EDGE_RULES`); whether it is held there is decided at each point the keyboard sends, so a
  finger that is never still stops the scroll once the text has carried the floating caret back inside. Meanwhile the
  host puts the caret in the text on the line at that edge, inside the text shown. It departs from `UITextView` in one
  way: after the text scrolled, a hit test the keyboard asks for outside the text shown leaves the caret in the text
  where it is, so that lifting the finger leaves the caret on screen where the person took it, where `UITextView` puts
  it back near where the hold began. Across notes nothing changes:
  the input text holds every block on screen, so the keyboard's hit tests reach the notes around the selection.

### Settled by the iOS editor

Ticket #55 built the rest of the iOS host to this contract and ran it in the simulator, with no change to the
contract's types but `Preferences::body_text_size` (under "`Preferences`"):

- **Drawing.** The host draws every frame on the graphics card with `apple::LayerDrawing`, whose main `CAMetalLayer` is
  a sublayer of the view under the scroll view, kept as large as it, and presents inside the scroll view's commit, as
  the macOS host does. The graphics card is made ready on a thread of its own from the start of `run`, while UIKit
  launches, and the scene's view draws once both are ready. The simulator's Metal device runs Skia's Ganesh as it does
  the Mac's. A frame equal to the last one presented is not drawn again, and stands for its commit's frame: a pass in
  the same commit that wants another waits for the next refresh, where laying out again at once would run thousands of
  passes in one commit and keep the keyboard's display link from the main thread (#507). Between `Lifecycle(Background)`
  and `Lifecycle(Foreground)` the host draws nothing: a frame the app asks for then is owed, and drawn once at the first
  layout pass after the scene is back, as is one the graphics card gave no drawable for.
- **The keyboard.** A hidden view in the root view reaches from the top of the root's `keyboardLayoutGuide`, with
  `usesBottomSafeArea` off, to the root's bottom. From `UIKeyboardWillChangeFrameNotification`, and from the moment the
  person starts to drag the scroll view, a `CADisplayLink` works out at each refresh where that view will be once the
  frame drawn for the refresh is on screen, and the host reports `AppArea::keyboard` in a `StateChanged` whenever its
  top moved, until it has stayed still for two refreshes (and the drag has ended). Where the view is now would be a
  frame late, and what the app draws at the keyboard's top would trail it by up to 30 points (#1090). The place comes
  from the `CASpringAnimation`s UIKit moves the view with (`SpringMove`), and is what the view's presentation layer
  shows now where UIKit moves it another way or a finger drags it. A device shows a frame at the refresh after the one
  it is drawn for; the simulator puts it together with the keyboard about 8 ms after its own, so the host counts with
  that there. A layout pass works it out too, before it draws, since UIKit can lay the view out in a refresh before the
  display link calls and then leaves the link out of it. The app itself eases nothing on top of the reported place. A
  keyboard raised for a field in the platform sheet is not reported there, where it is `None`, but in
  `SheetArea::covered` (`docs/design/platform-sheet.md`, "On iOS"). The `Reveal` the app asks for in that frame is
  applied in the same pass, so the caret stays 108 px above the keyboard's top as it rises. The scroll view lowers the
  keyboard interactively (`UIScrollViewKeyboardDismissModeInteractive`), and the guide follows the finger frame by frame
  while it drags. When a drag that stopped part way is let go, UIKit lays the guide out at the keyboard's end at once,
  with no animation, and animates only the keyboard the rest of the way, so the guide alone would jump (#507). A second
  hidden view therefore animates, at each notification, from where the keyboard shows to the end the notification gives,
  with its duration and curve; it is read in place of the guide's view while it runs and the guide's view is laid out
  where it shows, and the guide's view is read otherwise (`KeyboardTops`). A notification with no end or no duration,
  and the start of a drag, stop that animation. One with an end and no duration, as when the emoji keyboard takes the
  letters' place, is reported at once, since the keyboard is there in the very next frame, unless a finger drags the
  keyboard. The app reveals the caret only when the keyboard rises and no finger drags the text: a keyboard going down,
  or rising under a finger as it moves back up, leaves the text where the finger holds it, and so does a keyboard rising
  back over a caret that was already under it before the rise, as when a stopped drag is let go. Ending a drag does not
  reveal the caret by itself; typing does. Once the last finger has lifted, the text eases to where it lies without the
  keyboard (`docs/design/scroll-view.md`).
- **Paste.** No `UIPasteControl`: the toolbar has no paste control (spec question 9). Paste comes only through
  UIKit's `paste:`, from the platform's edit menu, which `UITextInteraction` shows beside the caret or a selection,
  and from ⌘V on a hardware keyboard, which the host hands to UIKit rather than to the app (below). `paste:` reaches
  the app as `TextCommand::Paste`; the app asks `ReadClipboard`, and the host reads `UIPasteboard` when that layout
  pass ends. iOS lets the app read then what another app copied without asking the person: in the simulator neither
  way asked, with the pasteboard written by `simctl pbcopy` or by another app's `UITextView`. When the app took ⌘V
  as a key and read the pasteboard for its own paste action, iOS asked "would like to paste from …" first, so that
  path is closed. Whether a phone asks is the owner's check.
- **Haptics** are played with `UIImpactFeedbackGenerator`s made for the scroll view, and written to the frame log.
- **The status bar.** The host draws nothing behind the status bar, and says so with `HostAbilities::covered_top`,
  `TextOnly`: the app fades the notes out into the paper over the band `covered.top` reports, evenly from fully shown
  half its depth below it to the paper alone at the top of the app area, as Apple's apps fade theirs, so that the clock
  and icons stay readable. A `UIVisualEffectView` of the system's material there showed a flat band: UIKit's materials
  do not sample the app's Metal layer, in the simulator with `framebufferOnly` on or off, while a UIKit view under one
  showed through blurred (the screenshots are under `/var/tmp/notebook-rust/implement-spec/status-bar-blur/`).
- **What the platform covers** is read from the root view, which the scroll view fills. UIKit tells the scroll view of
  its own insets only after the first layout pass, so read there, the first frames of an app that opened at the note
  list drew the filter button 62 points too high and the rows and the controls at the foot 34 too low (#1201).
- **Frame rate.** The bundle sets `CADisableMinimumFrameDurationOnPhone`, and from the start of a drag of the scroll
  view until its momentum ends, as while the keyboard moves or a selection handle scrolls the view at an edge, a
  display link asks for `MOVING_REFRESH_RATES`, 80 to 120 refreshes a second, so that UIKit runs the layout pass that
  draws each frame at the display's own rate on an iPhone with a display of 120 hertz.
- **Edge scrolling under the status bar and over the keyboard.** While a finger drags a selection handle, the host
  scrolls where `UITextView` would: from the status bar's bottom down, and from 23 points past the top of the home
  indicator or of the keyboard, whichever is higher (`EdgeScrolling`, `docs/research/edge-scrolling.md`).
- **Wakes.** `ScrollerHost::wake_at` is followed with an `NSTimer` on the main run loop in its common modes
  (`apple::WakeTimer`, shared with the macOS host), set after every call into the host and every layout pass.

The skeleton also left two scrolling points open, one since settled:

- **`KeepAnchor` during a drag** (settled by ticket #55). While the person dragged the keyboard down
  interactively, the app moved the scroll view 11 times with `KeepAnchor` as the room below the last note shrank,
  and each next place UIKit reported, still `Dragging`, was one step of the finger on from the new offset: a drag
  carries on from a `KeepAnchor` on `UIScrollView` too.
- **An animated `Reveal`.** `setContentOffset:animated:` with `YES` moves the scroll view through layout passes
  that the host cannot tell from the person's moves, so each would reach the app as a `ScrollerMoved`, breaking
  the rule that a `SetScroller` is not reported back, and none would say `Animating`. Until an animated reveal is
  built and proven in the simulator, the iOS host applies `Reveal` as a `Jump`. The app sends a `Reveal` when a key,
  typing or composing moves the caret out of view, and in each frame in which an on-screen keyboard rising over the
  caret moves it, so a keyboard's animation brings a `Reveal` with every frame it moves the caret in. It sends none
  while a finger drags the text, nor when the keyboard rises over a caret that was already under it before the rise,
  the toolbar's reach above the keyboard counted as under it: the text then stays where the finger left it until a
  key or typing reveals the caret.

Nothing above affects the desktop host or the test host, so ticket #12 builds them as written.

## The macOS host

ADR 0011 gives macOS a host of its own, written in Rust on AppKit through objc2. Ticket #66 builds it far enough to
run the walking skeleton, to this contract with one change: `HostMomentum` is gone (under "Scrolling"). Ticket #53 adds
keys, pointer presses, text input through `NSTextInputClient`, the clipboard, wakes and the window's place. It
follows the iOS host wherever AppKit allows, since both own a platform scroller.

- **The window.** One `NSWindow`, titled, closable, miniaturisable and resizable, with a full size content view, a
  transparent title bar and its title hidden. The content reaches the top of the window, and the window's three
  buttons sit over it. The band they sit in is reported as `covered.top`, and its height comes from AppKit (the
  content view's height less that of `contentLayoutRect`), not from a number in the host.
- **The window's corners** (#688). An empty `NSToolbar` in the `Unified` style, with no separator and nothing to
  customise, gives the window the larger corners of current Mac apps. On macOS 26.6 it moves the window's own buttons
  from 9 to 19 points in from the left and the top, and the band from 32 to 66
  (`docs/research/macos-window-edge-and-system-font.md`). The host takes the toolbar away before the window goes into
  full screen, so no strip of it shows there, and gives it back once the window is out, or could not go in: given
  back while the window is still leaving, AppKit lays the title bar out as if there were none. The app draws no fade
  under the band, as before.
- **The window's own buttons and its edge** (#689) are drawn as opaque as `SetWindowButtonsOpacity` and
  `SetWindowEdgeOpacity` last asked, and both at full strength while VoiceOver runs, which the host watches for
  itself. `HostWindow`, the host's `NSWindow`, has three parts to change, found by trying them
  (`docs/research/macos-window-edge-and-system-font.md`):
  - the buttons, by the `alphaValue` of the three `standardWindowButton`s;
  - the edge on the window's four sides, the rim in its shadow: `HostWindow` overrides the private method
    `shadowParameters` and scales each parameter whose name holds `RimDensity`, so the soft shadow stays, and turns the
    shadow off and on for AppKit to read them again, only when the opacity changed;
  - the fainter line along the top, by the `alphaValue` of the private `_NSTitlebarDecorationView`.

  It looks for each private part every time before it uses it, and leaves that part of the edge as the system draws it
  when it is missing. The opacity is set again after the host takes the toolbar away or gives it back, and once the
  window is in full screen, since AppKit may lay the title bar out anew then. The edge fades rather than switching at
  the fade's end, since the gaps between a fade's frames were no longer with it than without. The choice rests on that
  and not on a budget: the budget of a sidebar's fade counts the app's part of a frame alone, which holds it, and the
  host's change of the window on top would miss it (`docs/speed-measurements.md`, "The Mac window's own buttons and edge
  fading").
- **Moving the window.** AppKit moves a window dragged by any view in the title bar's height whose
  `mouseDownCanMoveWindow` is true, which with the taller title bar would take every drag in the top 66 points from
  the text. The host's views answer false, and the host starts the window's move itself, with
  `performWindowDragWithEvent:`, for a drag of 3 points or more from a press in the top 32 points where the app's
  `is_bare_paper` is true (under "What lies under a point"). The 32 is the host's own number: it is as high as the
  title bar is without a toolbar, which AppKit took drags in before, and which it reports nowhere once the window has
  one. Every press and drag on text or a control reaches the app, and so does every one lower than 32 points. In full
  screen the app gets them all.
  - A press that may move the window is held back from the app until the mouse is let go, and reaches it then, unless
    the window moved. When it did, neither the press, nor the rest of the drag, nor the release reaches the app. A
    press of the other button meanwhile sends the held press on first, so the app hears of both in order, and the
    drag no longer moves the window.
  - An inactive window's first press moves it too, as a title bar's does: the host's views answer `acceptsFirstMouse:`
    true where the press would be held, and false anywhere else, so a first press on text only activates the window. A
    first press that is held and moves nothing only activates the window as well.
  - A double-click there reaches the app as two presses and two releases, and the host zooms or minimises nothing. On
    macOS 26.6 the window did the same before it had a toolbar, for a double-click sent inside the program at text in
    the top 32 points. One on bare paper, with a real mouse, has not been tried (#747).
- **The scroll view.** The window's content view holds a view the frames are drawn into, a layer the host owns, and
  over it a transparent `NSScrollView` that takes the person's scrolling. This is the notebook's scroller; with named
  scrollers each scroller is such a scroll view, with its bar and its elasticity on its own axis, and a child hands
  its parent the gestures across its axis (under "Scrolling"). The scroll view bounces at either end of
  the vertical axis and never horizontally, and shows the platform's own scroll bar, which follows the person's
  setting for when it appears. Its document view is an empty flipped view, as wide as the scroll view and as tall as
  the extent. The scroll view's place is its clip view's bounds origin, which lies outside `0..extent` while it
  bounces.
- **One layout pass, as on iOS.** A move of the clip view, a resize, a change of scale or appearance, and any
  request of the app mark the content view as needing layout, and AppKit lays it out once before it commits the
  turn's changes to the screen. The pass keeps the iOS order: report the clip view's place with `ScrollerMoved`, draw
  the frame if one is wanted and set it as the drawing layer's contents with the layer's implicit animation turned
  off, then apply the app's `SetScroller` to the document view's height and the clip view's origin. The host learns
  of a move of the clip view from AppKit's bounds-changed notification, since `NSClipView` moves its bounds
  without calling `setBoundsOrigin:`. The frame and
  the scroll position it was drawn for reach the screen in one commit, and no frame is drawn in a pass where the
  app asked for none. A frame equal to the last one presented, as the app gives while it keeps its last frame
  (ADR 0013), is not drawn again: the layer already shows it.
- **Motion.** AppKit has no `isDecelerating`. The scroll view reads the gesture phase and the momentum phase of each
  scroll event as it passes the event on, and hears when each live scroll ends:

| What AppKit sent last | `ScrollerMotion` |
|---|---|
| A gesture that may begin, has begun or changed: fingers on the trackpad | `Dragging` |
| The gesture ended, or momentum began, went on or ended: the fingers lifted, and momentum or the bounce back may still move it | `Decelerating` |
| The live scroll ended, the gesture was cancelled, or a scroll event with no gesture, from a wheel that clicks | `Settled` |

- **Applying a move.** `KeepAnchor` sets the clip view's bounds origin and has the scroll view follow it. The
  platform's momentum on macOS is a stream of scroll events with deltas, so it carries on from the new place, as
  `KeepAnchor` asks. `Jump` is applied the same way, and so does not stop a momentum already under way, since AppKit
  has no call that does; the app sends `Jump` only when it opens, before anything has scrolled (`docs/not-yet.md`).
  A `Reveal` is applied as a `Jump`, as on iOS.
- **A drag of the scroll bar.** Each move of the knob can land far from the loaded blocks. The app reads around the
  new place without waiting and keeps its last frame until the blocks come (`docs/design/storage.md`, "Reading
  ahead of a scroll"). Storage answers in about a millisecond and wakes the app; the layout pass the wake runs at
  once draws the blocks, so the screen shows text all the way and never a frame of paper alone. The frame with the
  new place's blocks is still often a refresh late (`docs/not-yet.md`). The knob is AppKit's and follows the pointer; the app changes only the extent while the knob is dragged, as
  note heights become exact, which moves the knob by less than a thousandth of the track.
- **The bounce** is `NSScrollView`'s own: the clip view's origin goes past either end and the app draws the notes
  that far past it, once, with `ViewportPicture::bounce`. With a plain document view of the same length in the
  same scroll view, `NSScrollView` bounces exactly as it does over the app; `NSTextView` changes it by a few points
  (`docs/research/macos-scrolling.md`, "The bounce").
- **Closing and the lifecycle.** The window's close button and quitting the app, whether by ⌘Q, the one item of the
  app's menu, by the Dock or by logging out, send `Lifecycle(CloseRequested)`. The window closes and the program
  ends once the app sends `Close`; a quit the app has not agreed to is cancelled. The window
  becoming hidden, such as when it is miniaturised or covered, sends `Background`, and visible again `Foreground`,
  from AppKit's occlusion state. Becoming the key window and resigning it send `WindowFocus`.
- **Launching.** The app is a regular app with a Dock icon, and it does not take the keyboard's focus from another
  app when it is launched from a script or an agent, as the shared desktop code did not either.
- **Keys.** The content view is the first responder once the app starts text input. It sees each key press first,
  in `keyDown:`. While text is composed, and for a key that types or deletes with no ⌘ or ⌃ held, it hands the
  press to the text input system with `interpretKeyEvents:`, so that the input methods, dead keys and
  press-and-hold see it as they would in `NSTextView`, and the text arrives through `insertText:replacementRange:`
  and the edits through `doCommandBySelector:`. Every other press, such as an arrow, Tab, Escape or a ⌘ shortcut,
  goes to the app as a `KeyEvent` first, and to the text input system when the app ignores it, or back to `AppKit`
  while text input is stopped, so the menu's ⌘Q still quits; its release follows it to the app. The keys that type go
  to the app first too while it answers `takes_keys_before_text_input`, unless text is composed: the kit answers so
  while a menu or a calendar is open, and the app while the spelling bar is, since the text under it goes on holding
  text input, and Return would otherwise put a line break over the word selected under the menu (#717). The rest is the
  iOS host's rule (under "Settled by the iOS text input"), and the two share the text input part of `ScrollerHost` and
  `Utf16Document`. A key held with ⌘ or ⌃ has no `text`.
- **The mouse.** The content view takes `mouseDown:`, `mouseDragged:`, `mouseUp:`, the right button's and, through
  a tracking area over its visible rectangle while the window is the key window, `mouseMoved:`, `mouseEntered:` and
  `mouseExited:`, each at its place in the content view, which is the app area. The scroll view's document view
  passes presses on up the responder chain, so a press over the notes reaches the content view. A pointer shape is
  set as the cursor at once, as the cursor of the clip view, and again at `cursorUpdate:`.
- **Wakes.** `ScrollerHost` keeps the last `WakeAt`, and the content view sets one `NSTimer` for it on the main run
  loop in its common modes, so a wake comes during a live scroll too.
- **Menus.** `ScrollerHost` keeps each `ShowMenu` until the content view opens it, from a run loop source of its own,
  when it holds nothing of the app's. `popUpMenuPositioningItem:atLocation:inView:` then runs the menu's loop, in
  which the wake timer, the thread wakes and the layout passes go on, since each is in the run loop's common modes. The
  menu goes the anchor's gap below its control, or as far above it where the part of the screen windows may cover has no room below
  and has it above, with the control's leading edge as its own; a context menu's corner is at its point. It takes the
  window's appearance. Each item's tag is its place, which `platformMenuItemChosen:` gives the content view before the
  call returns, and `CloseMenu` calls `cancelTracking`. On macOS 26.6 the wakes and frames went on at their pace
  while a menu was open, and the arrows, a letter, Return and Escape did as in every menu of the Mac's.
- **The clipboard** is the general `NSPasteboard`, answered when the layout pass ends: plain text is
  `public.utf8-plain-text`, and every other format the pasteboard type of the same name.
- **The window's place.** The host asks the app where to open the window before it makes it, and gives the window's
  inside the size answered, puts the frame's top left corner where answered unless `HOST_WINDOW_REGION` names a
  region, which wins, and zooms it when it was maximised. A place on no screen connected now is centred on the main
  display. The position is in points, with the origin at the main display's top left corner and y running downwards,
  as `HOST_WINDOW_REGION` counts. `maximised` is `AppKit`'s zoomed. `WindowPlaced` is sent after `Started`,
  whenever the window moves, resizes or zooms, and before `Background` and `CloseRequested`.

What the two Apple hosts share lives in `crates/host-apple`. It is built on every platform, so its logic is
tested on Linux:

- `ScrollerHost`, the contract's rules for an app in a host that owns its scroller, without the scroller. Each host
  gives it its own abilities and calls it from its own layout pass. It is what the iOS host had alone in Phase 0,
  with closing added for macOS: iOS never asks to close.
- `LayerDrawing`, the app's frames drawn on the graphics card onto a `CAMetalLayer` for each surface, which present with
  Core Animation's transaction, so a frame drawn in a scroll view's layout pass reaches the screen with the scroll
  view's move, built for Apple only.
- The data folder under `~/Library/Application Support`.

Each host keeps only what talks to its own kit, and what it can say about its kit without the kit: the iOS host its
abilities, and the macOS host its abilities, the motion of the table above, and the covered band.

## What ticket #12 builds

The `host-contract` crate's surface, with docs on every public item. The names below are the names. Every type is
plain data, derives `Clone`, `Debug` and `PartialEq` where it can, and holds no platform type.

```rust
pub trait App {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome;
    fn draw_frame(&mut self, request: FrameRequest) -> Frame;
    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument>;
    fn takes_keys_before_text_input(&self) -> bool { false }
    fn hit_kind(&self, point: Point) -> HitKind;
    fn leaves_finger_to_platform_view(&self, point: Point) -> bool { true }
    fn is_bare_paper(&self, point: Point) -> bool { .. }
    fn held_row(&self) -> Option<HeldRow> { None }
    fn place_of_row(&self, row: HeldRowId) -> Option<Rect> { None }
    fn window_place_at_open(&mut self) -> Option<WindowPlace> { None }
    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {}
    fn warm_up_display_list(&mut self, number: usize) -> Option<DisplayList> { None }
    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>);
}

pub struct ThreadWaker { /* a shared function that any thread may call */ }
impl ThreadWaker { pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self; pub fn wake(&self); }

pub trait TextInputDocument {
    fn text_len(&self) -> InputOffset;
    fn text_in_range(&self, range: InputRange) -> String;
    fn selection(&self) -> InputSelection;
    fn composing_range(&self) -> Option<InputRange>;
    fn line_rects(&self, range: InputRange) -> Vec<RangeRect>;
    fn character_rects(&self, range: InputRange) -> Vec<RangeRect>;
    fn caret_rect(&self, offset: InputOffset) -> Rect;
    fn offset_at_point(&self, point: Point) -> InputOffset;
    fn unit_boundary(&self, offset: InputOffset, unit: TextUnit, direction: TextDirection) -> Option<InputOffset>;
    fn writing_direction(&self, offset: InputOffset) -> WritingDirection;
    fn has_step_to_undo(&self) -> bool;
    fn has_step_to_redo(&self) -> bool;
    fn replace_range(&mut self, range: InputRange, text: &str);
    fn replace_range_as_own_step(&mut self, range: InputRange, text: &str) { self.replace_range(range, text); }
    fn set_composing(&mut self, composition: Composition);
    fn end_composing(&mut self);
    fn set_selection(&mut self, selection: InputSelection);
}

pub struct Composition { pub range: InputRange, pub text: String, pub selection_in_text: InputRange, pub clauses: Vec<ComposingClause> }
pub struct ComposingClause { pub range: InputRange, pub active: bool }
pub struct RangeRect { pub range: InputRange, pub rect: Rect }
pub struct InputOffset(pub usize);
pub struct InputRange { pub start: InputOffset, pub end: InputOffset }
pub struct InputSelection { pub anchor: InputOffset, pub head: InputOffset }
pub enum TextUnit { Character, Word, Sentence, Line, Paragraph, Document }
pub enum TextDirection { Forward, Backward }
pub enum WritingDirection { LeftToRight, RightToLeft }

pub struct HostTime(pub Duration);
pub struct HostEvent { pub time: HostTime, pub kind: HostEventKind }
pub enum HostEventKind {
    Started(HostState),
    StateChanged(HostState),
    Lifecycle(Lifecycle),                       // Background, Foreground, CloseRequested
    WindowFocus(bool),
    Wake,
    WokenByThread,
    Pointer(PointerEvent),
    Key(KeyEvent),
    Scroll(ScrollEvent),
    ScrollerMoved { scroller: ScrollerName, scroller_offset: f64, motion: ScrollerMotion },
    TextCommand(TextCommand),
    EditMenuWanted { after_tap_in_place: bool },
    PlatformSelectionDragStarted,
    PlatformSelectionDragEnded,
    KeyboardCaretFloatStarted,
    KeyboardCaretFloatEnded,
    TextInputEnded,
    PlatformPasteControlPressed,
    PlatformSegmentChosen { control: SlotKey, segment: usize },
    SheetDismissed,
    HeldRowLifted { id: HeldRowId, at: Point }, // under "Rows the platform lifts"
    LiftedRowBack,
    ServiceReply { id: RequestId, result: ServiceResult },
    WindowPlaced(WindowPlace),
    AlertTextChanged { alert: RequestId, text: String },
}
pub enum EventOutcome { Handled, Ignored }

pub struct HostState { pub area: AppArea, pub abilities: HostAbilities, pub preferences: Preferences, pub gesture_values: GestureValues, pub sheet: Option<SheetArea> }
pub struct SheetArea { pub size: Size, pub covered: Insets }   // CORNER, place(), in_app_area_coordinates(), is_place_of()
pub struct AppArea { pub size: Size, pub scale: Scale, pub covered: Insets, pub keyboard: Option<Rect> }
pub struct HostAbilities {
    pub primary_pointer: PointerKind,
    pub draws_caret: bool,
    pub draws_selection: bool,
    pub handles_selection_gestures: bool,
    pub scrolling: Scrolling,                   // AppMomentum, HostScroller
    pub key_conventions: KeyConventions,        // CommandKey, ControlKey
    pub haptics: Haptics,                       // Played, NotPlayed
    pub covered_top: CoveredTop,                // Backed, TextOnly
    pub sheets: Sheets,                         // NotShown, Shown
    pub menus: Menus,                           // Drawn, Platform, PlatformWithButtonRows
    pub held_rows: HeldRows,                    // TimedByApp, LiftedByPlatform
    pub alerts: Alerts,                         // Drawn, Platform
    pub day_pickers: DayPickers,                // Drawn, Platform
    pub edit_menu: EditMenu,                    // None, OnRequest(name)
    pub paste_control: PasteControl,            // Drawn, Platform
    pub segmented_controls: SegmentedControls,  // Drawn, Platform
    pub spell_checker: SpellChecker,            // None, FindsAndSuggests, FindsAndReplaces
    pub text_look_up: TextLookUp,               // None, Panel
}
pub struct Preferences {
    pub appearance: Appearance,                 // Light, Dark
    pub double_click_interval: Duration,
    pub caret_blink_interval: Option<Duration>,
    pub reduce_motion: bool,
    pub body_text_size: u16,
    pub time_zone: TimeZoneOffsets,             // first_offset_seconds, changes: Arc<[TimeZoneOffsetChange]>
    pub replaces_misspelled_words: bool,
    pub capitalizes_sentences: bool,
}
pub struct GestureValues { pub finger: PointerGestureValues, pub mouse: PointerGestureValues }   // LEFT_TO_THE_KIT, of()
pub struct PointerGestureValues {               // LEFT_TO_THE_KIT
    pub drag_distance: Option<f32>,
    pub hold_time: Option<Duration>,
    pub hold_movement: Option<f32>,
    pub double_tap_distance: Option<f32>,
}

pub struct WindowPlace { pub size: Size, pub position: Option<ScreenPosition>, pub maximised: bool }
pub struct ScreenPosition { pub x: i32, pub y: i32 }

pub struct FrameRequest { pub time: HostTime }
pub struct Frame { pub size: Size, pub scale: Scale, pub display_list: DisplayList, pub sheet: Option<SheetFrame> }
pub struct SheetFrame { pub size: Size, pub display_list: DisplayList }

pub enum HostRequest {
    Frame,
    WakeAt(HostTime),
    PointerShape(PointerShape),
    TextInput(TextInputRequest),
    SetScroller(Scroller),                      // under "Scrolling"
    RemoveScroller(ScrollerName),
    ShowEditMenu,
    LookUp(TextToLookUp),
    Service { id: RequestId, service: ServiceRequest },
    ShowSheet { height: f32 },
    CloseSheet,
    CloseMenu(RequestId),
    CloseAlert(RequestId),
    CloseDayPicker(RequestId),
    AlertFieldChecked(RequestId, AlertFieldCheck),
    Close,
}
```

The event types `PointerEvent`, `KeyEvent`, `ScrollEvent`, `TextCommand`, the text input requests and the services
are as in their sections above. `HostAbilities`, `Preferences` and `AppArea` get no `Default`: a host states every
value, and the test host's constructor takes a `HostState` from the test, with a helper,
`host_test::linux_desktop_state(size)`, that returns the Linux desktop's values for a size. The helper lives in the
test host because the contract holds no platform's values; the Linux host states the same values itself.
`InputSelection::range()` gives the range a selection covers, whichever way round it is.

Two pure functions: `utf16_from_input_offset(text: &str, offset: InputOffset) -> usize` and
`input_offset_from_utf16(text: &str, units: usize) -> InputOffset`.

### The test host

`host-test` drives any `App` with no window. It plays the host's side of every rule in this note, so a script runs
against the same promises a real host keeps:

- **It is built from the app and a `HostState`**, asks the app for its window place before anything else and keeps
  the answer for the test to read, sends `Started` at time zero, and drains requests after every call.
- **Time moves only when the test says.** Advancing the clock delivers `Wake` when a requested time is reached.
- **Wakes from another thread** are delivered right after the call to the app in which they were made, and those made
  between calls when the test passes them, so they come at the same point on every run.
- **Scrollers:** it plays the platform's scrollers, one per name: it keeps each `SetScroller`, nests them by region,
  forgets one at `RemoveScroller`, and moves one when the test says, or as a wheel or a finger's pan that the test
  sends would move it, by the nesting rule and the toolbar's. A move of a name that does not live panics.
- **Input in:** pointer events, key presses and releases (dropping a release whose press it did not send), scroll
  events at a point, moves of a named scroller, text commands, and the input system's side of text input: typing
  text as `replace_range` over the selection, composing with `set_composing`, committing, deleting around the caret,
  moving the selection. A pressed key the app ignores, with text, is typed through the document, as on a real host.
- **The window's place:** the test can send `WindowPlaced` with any place.
- **The window's least size and growth:** it keeps the last `SetMinimumWindowSize` and every `GrowWindow` for the
  test to read, and widens its area at once for each growth, up to the widest area the test set, reporting the new
  size in a `StateChanged`. It does not widen an area under the least size, so a test may use any area. A `GrowWindow` its `window_growth` does not allow panics.
- **Full screen:** `enter_full_screen` takes away what the macOS host no longer reports there, the band at the top, the
  window's own buttons and the window's growth, and `leave_full_screen` gives them back. The area keeps its size.
- **The platform sheet:** on a host whose `sheets` is `Shown` it reports the sheet area as soon as the app asks for a
  sheet, takes it away as soon as the app closes it, and dismisses it when the test says, as the person does.
- **State changes:** the test can send a new `HostState`, with any mix of abilities, a new size, scale, covered
  insets or keyboard.
- **Frames out:** the screen refreshes only when the test calls `refresh`, which draws a frame if the app asked for
  one since the last, so a test never sees a frame drawn inside a batch. `force_frame` draws one unasked. Either
  comes back as a `Frame` holding its display list. An image of a frame, `host_test::draw_image`, through
  `drawing-skia`'s processor target on the calling thread alone, is drawn only when a test asks, at one image pixel per pixel.
- **Requests out:** every request the app made, in order, for the test to read. Services are answered when the test
  answers them; the key store's, from a `TestKeyStore` the test gives it, when the test asks it to answer them.
- **Menus of the platform's:** on a state whose `menus` is `Platform` or `PlatformWithButtonRows` it holds the menu a
  `ShowMenu` asked for as open until the test chooses an item or closes it, or the app sends `CloseMenu`. As on a real platform, a press outside it or
  Escape closes it, no pointer or key reaches the app while it is open, and a mouse button or finger that was down when
  it opened is cancelled. It opens as the call that asked for it is over. A `ShowMenu` on a state whose `menus` is
  `Drawn` panics, and so does one that holds a `ButtonRow` on a state whose `menus` is `Platform`.
- **Rows of the platform's lifting:** on a state whose `held_rows` is `LiftedByPlatform` it lifts the row `held_row`
  gives once the first finger down has rested for 500 ms, takes the menu asked for in that call or in the frame after
  it, and sends `LiftedRowBack` once that menu has closed.
- **Alerts of the platform's:** on a state whose `alerts` is `Platform` it holds the alert a `ShowAlert` asked for as
  open until the test presses a button of it, or the app sends `CloseAlert`. No pointer or key reaches the app
  meanwhile: Escape and Return press what "Alerts the platform shows" says, and text, Backspace and select all go to its
  field, whose caret stays at the end. One asked for while a menu or another alert is open opens once that closed. A
  press of a disabled button panics, as does a `ShowAlert` on a state whose `alerts` is `Drawn`, a changed text the app
  does not check, and text input that is started as an alert opens or while it is open.
- **Day pickers of the platform's:** on a state whose `day_pickers` is `Platform` it holds the day picker a
  `ShowDayPicker` asked for as open, with the day picked in it, until the test presses Done or gives it up, or the app
  sends `CloseDayPicker`. It takes every pointer and key meanwhile and does nothing with them. It panics as for alerts:
  on a `ShowDayPicker` where `day_pickers` is `Drawn`, and on text input started as one opens or while it is open.
- **Segmented controls of the platform's:** on a state whose `segmented_controls` is `Platform`, as `ios_state`'s is, it
  answers every `MeasureSegmentedControl` at once with the size of its stand-in, 200 by 32 whatever the words
  (`PLATFORM_SEGMENTED_CONTROL_SIZE`), and a test chooses a segment by the key of a slot of the last frame. It panics on
  the request where the ability is `Drawn`.
- **Checks on the app:** every offset the document returns is on a character boundary and within the input text, a unit
  boundary lies strictly on the side asked for, a `Frame`'s size and scale match the state last sent, a service request
  id is never used twice, `Close` comes only after `CloseRequested`, a change made through the document is never
  reported back with `TextInputRequest::Changed`, and a `SetWindowButtonsOpacity` or `SetWindowEdgeOpacity` lies
  from 0 to 1. A broken promise panics, which fails the test. The test reads the document through
  `TestHost::text_input`, which checks each answer.
- **Misuse by the test panics too:** answering a service twice, scrolling input to a host that owns its scroller, or
  input system changes while text input is stopped.

A real host's window can be driven by a script too, with the script's input in place of the platform's:
`docs/design/driving-a-host.md`.
