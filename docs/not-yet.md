# Not built yet

What the code deliberately leaves out, so that nothing is missing by accident.

- A ticket that skips, stubs or simplifies something adds a row here in the same change.
- A row says what is missing and where it would plug in.
- The change that builds the thing deletes its row and adds a test.
- A known bug is not a row. Fix it, or record it as an issue.

## Text

| Missing | Where it plugs in |
|---|---|
| Composing text that holds a line break, or that replaces text across blocks. `NotebookApp` leaves line breaks out of composing text, and deletes a range across blocks as an edit of its own before it composes at the caret, so undo takes that deletion back separately. | `notebook-app` |
| Keeping a composition while an input method replaces text in another block. Text replaced before or after the composing text in its own block keeps the composition; anywhere else the composition ends first. | `notebook-app` |
| Hiding the caret while composing. winit's `Preedit` with no selection asks for it hidden; the desktop host puts the caret at the end of the composing text instead. | `host` (desktop), `notebook-app` |
| Sentences in the text input document. `unit_boundary` takes `TextUnit::Sentence` as a block, since text layout finds no sentence boundaries. | `text-layout`, `notebook-app` |
| Right-to-left text: layout, caret movement and hit testing where the direction changes | `text-layout` |
| Chinese, Japanese, Indic and Thai layout and line breaks, and their fonts | `text-layout` |
| Font fallback beyond one fallback font per platform | `text-layout` |
| Vietnamese letters (U+1EA0 to U+1EF1) and their combining marks, which none of the bundled Inter files covers | `text-layout`, as a fallback font or a further Inter file |
| Input methods beyond plain composing and committing | `host-contract`, `host` |
| Spell checking | a host service |
| The numbers of a list that starts above the loaded blocks. `ListNumbering` counts from the first loaded block, so a numbered item whose list began in blocks not loaded yet is numbered too low until they load, when its layout is made again with the right number. | `notebook-library`, with a read of the kinds and indents before the loaded blocks |
| A tick drawn in a checked checkbox. None of the bundled Inter files has a check mark and the display list has no lines, so a checked box is filled and its text drawn in a lighter ink. | `drawing` (lines), or a check mark glyph |
| A caret at the end of a line that breaks inside a word. A text position has no affinity, so the text offset between such a line's last character and the next line's first is drawn at the next line's start, and a press past the end of such a line puts the caret before its last character. A line that breaks at a space is not affected: a press past its end puts the caret before the space. | `notebook-model` (an affinity on a text position), `text-layout` |
| A fallback font in the layout fingerprint. The fingerprint covers the bundled fonts, the layout library's version and a hand-raised number for the layout rules. | `text-layout`, with the fallback font |
| Input methods on X11 beyond plain composing: surrounding text, the selection, deleting around the caret, the caret's size, the content type and resetting a composition. winit's XIM drops them; IBus's D-Bus `InputContext` has them all (`docs/research/linux-text-input.md`). | `host` (desktop), talking to IBus beside winit |
| Stating the cause of a change on Wayland (`set_text_change_cause`), which text-input-v3 asks for and winit never sends | `host` (desktop), one call on winit's text input object |
| Dictation placeholders on iOS (`insertTextPlaceholderWithSize:`), which show where dictated text will land | `host-contract`, as a document call; `host` (iOS) |
| Images and stickers sent by an on-screen keyboard (Android `commitContent`) | `host-contract`, `notebook-model` |
| Text commands that move to a line's or a block's start and end, or by a sentence or the whole text. `TextCommand::Move` has a direction and a `TextUnit` but no way to say "to the boundary", so `action_for_text_command` takes a line backward as up and forward as down, and names no action for the other units; the native macOS host (`moveToBeginningOfLine:`, `moveToEndOfParagraph:`) needs them. | `host-contract`, `notebook-editor`, ticket #53 |
| Shortcuts on keyboard layouts without Latin letters, which need the key a shortcut means beside the key typed | `host-contract` (`KeyEvent`), `host` |
| Digit shortcuts with Shift, such as Mod+Shift+1 for a large heading, on layouts other than US. A key event names the character typed, not the key's place, so a digit chord matches the digit or the character Shift types with it on a US layout (`!` for `1`, `*` for `8`), and misses where Shift types another, as on a German or French layout. | `host-contract` (`KeyEvent`, with the key's place), `host`, `notebook-editor` (`ChordKey::Digit`) |
| Moving blocks with the keys under GNOME. GNOME binds Ctrl+Alt+Up and Ctrl+Alt+Down to switching workspaces (`org.gnome.desktop.wm.keybindings switch-to-workspace-up` and `-down`, set so on this Linux machine), so it takes them before the window sees them and the app's move blocks up and down never run there; under a bare X screen, as in the checks, the keys reach the app. The way out is a second chord for each in the action table that no desktop takes, or the person moving GNOME's workspace keys (`gsettings set org.gnome.desktop.wm.keybindings switch-to-workspace-up "['<Super>Page_Up']"`, and `-down` with `Page_Down`). | `notebook-editor` (`ACTIONS`), the owner's choice of chord |

## Platforms

| Missing | Where it plugs in |
|---|---|
| Native controls on iOS, such as the toolbar. The owner may want to try them later. | a host ability, with the action table handed to the host |
| Screen reader support | `host-contract`, `interface-kit`, `notebook-editor` |
| Hosts for Android, the web and Windows | `host` |
| Lines and clips in the display list. It holds filled rectangles, rectangles with rounded corners and glyph runs. | `drawing`, `drawing-cpu` |
| Images of frames at their scale in tests. The test host's `draw_image` draws at one image pixel per pixel whatever the frame's scale; the desktop host draws at the surface's scale with `Renderer::draw_at_scale`, so the script driver fails `expect frame like` at any scale but 1. | `host-test`, and stored images at each scale for the script driver |
| Glyph outlines kept between frames. `Renderer::draw` prepares every glyph again for each image. | `drawing-cpu` |
| More than one window, each with its own app area | `host-contract`, `host` |
| More than one scrolled region in a host that owns its scroller (`Scrolling::HostScroller`). The contract has one. | `host-contract`, `host` |
| Reading the Linux desktop's own settings: double click time, caret blink, dark mode and reduced motion. The Linux host reports fixed fallbacks (`docs/design/host-contract.md`). | `host` (desktop) |
| The platform's preferred text size, such as Dynamic Type on iOS, which would change the text layout environment | `host-contract` (`Preferences`), `text-layout` |
| Momentum from a trackpad on X11. winit reports every scroll there as `ScrollSource::Unknown` with no touchpad phases, so the desktop host sends a trackpad's scrolling as `Wheel` and the app makes no momentum after it; only Wayland reports `Finger` phases. | `host` (desktop), reading XInput2's scroll classes or libinput beside winit |
| Pointer presses and `hit_kind` during a bounce. While a host's scroller bounces past an end, the frame is drawn the bounce's distance further on, but `hit_kind` and a pointer press find the block under a point as though it were not, so they are off by the bounce. Neither Apple host sends pointer events yet. | `notebook-app`, with touch (ticket #47) |
| An animated `Reveal` and the `Animating` motion on iOS and macOS. Both Apple hosts apply a `Reveal` as a jump, at once and stopping any motion, so that no move of its own is reported back as `ScrollerMoved`, and it never reports `Animating`. The app sends `Reveal` only while a selection is dragged past the viewport, as a move each frame. | `host` (iOS, macOS), with a way to tell the animation's moves from the person's, proven in the simulator and on the Mac |
| A `Jump` that stops the momentum on macOS. AppKit has no call that stops a momentum under way, and its momentum is a stream of scroll events, so a `Jump` sent while the scroll view moves is applied and the momentum carries on from the new place. The app sends `Jump` only when it opens, before anything scrolls. | `host` (macOS), such as by ignoring the momentum events of the gesture that was under way |
| `KeepAnchor` during a drag on iOS. The run in `docs/research/apple-skeleton.md` showed the platform's motion carrying on from a `KeepAnchor` only while the scroll view decelerated; no `KeepAnchor` was seen while a finger was down. On macOS a drag carries on from a `KeepAnchor` (the same note). | `host` (iOS), shown in the simulator |
| The pointer shape, closing, and `Lifecycle::CloseRequested` in the iOS host. `HostRequest::PointerShape` and `HostRequest::Close` are ignored, since the skeleton has no pointer and an iOS app does not close itself, and `CloseRequested` is never sent, since the system ends an iOS app without asking. A pointer over an iPad would bring the shape back. | `host` (iOS) |
| Recovering from a frame an Apple host cannot present. When Core Graphics cannot make an image of a frame's pixels, the frame is dropped, the last frame stays on screen until the next one, and the frame log writes `frame not presented` with the reason. Nothing asks for the frame again. | `host` (`apple/`) |
| A notebook taller than `u32::MAX` pixels on a host that owns its scroller. `NotebookApp` caps the extent and the offset it sends in `SetScroller` at `u32::MAX`, since `geometry` has no conversion from `u64` to `f64` that keeps whole pixels exact. | `geometry`, `notebook-app` |
| Reading at launch while the host opens its window. The text width comes from the app area's size, so the app sends the launch read when `Started` arrives; only opening the file runs beside the window. Measured cost (`livetree task speed`): the event loop and the window take 20 ms before the read is sent, and the first frame then waits for it, so a first launch is up to 15 ms slower and a later launch up to 3 ms. | `notebook-app`, with the program stating the window's first size |
| Reading blocks without the interface thread waiting. `NotebookApp` waits for every read it sent when it draws a frame (`draw_frame`), handles a scroll and handles a change of the app area's size, each through `bring_view_up_to_date`, because the contract has no event that wakes the app when a reply from the storage thread arrives (`docs/design/storage.md`, "When the app waits"). Measured cost (`livetree task speed`): scrolling fast, about 4 frames in 100 read and lay out blocks, taking a median of 3 ms in the app; one screen read takes a median of 0.15 ms of that on a later launch and 0.4 to 1.3 ms on a first. Every frame over 16.7 ms was one of them, with up to 22 ms in the app. | `host-contract`, `notebook-app` |
| One theme for every design value, which `docs/architecture.md` asks for. The interface kit's `Theme` holds the controls' sizes, corners, fade timings, label type and colours, in `crates/interface-kit/src/theme.rs`. The notebook view's sit apart, since `notebook-drawing` is beside the kit and cannot read it: the colours in `notebook_drawing::Theme`, the type sizes, spacing and list marker sizes in `notebook_drawing::Typography`, the note view margins and note separator in `notebook_drawing::NOTE_VIEW_MARGINS`, and the room for the new note control in `notebook_drawing::NEW_NOTE_CONTROL_ROOM`, all in `crates/notebook-drawing/src/theme.rs`; and the text sizes, side margin, longest text width and screens loaded in `crates/notebook-app/src/settings.rs`. | `interface-kit`, `notebook-drawing` |
| When the toolbar shows and where it sits, and its controls beyond the five formats. It shows while the selection holds characters, whatever made it, and hides at a caret, in the middle of the bottom of the app area; the toolbar's place ignores the covered parts of the app area and the on-screen keyboard (ticket #44). | `notebook-toolbar`, `notebook-app` |
| Moving the keyboard's focus to a control. The interface kit draws a focused control with a ring, but no key moves the focus into the toolbar or between its controls, and no key presses the focused one. | `interface-kit`, `notebook-app` |
| The new note control under a pen. A host whose primary pointer is a pen keeps the room for the control, but only a mouse's moves fade it in, so a pen never shows it. | `notebook-app`, with a host on a pen's platform |
| Animation in the interface kit beyond a fade. A `Fade` shows and hides a control at a steady speed with no easing, and only the new note control fades; the toolbar shows and hides at once, and a control's hover, hold and on looks change at once. | `interface-kit`, `notebook-toolbar` |
| Drawn pictures on controls. A toolbar control's label is a letter set in its format (B, I, U, S, and a highlighted A), and the new note control's is the character +, because the display list draws no lines or paths. | `drawing`, `interface-kit`, `notebook-toolbar` |
| Redrawing only the part of a frame that changed. Every frame is drawn whole; the renderer can compare a display list with the last one, so the contract needs no change. | `drawing-cpu`, `host` |
| The platform's edit and context menus, the macOS menu bar beyond its one item, Quit, and platform undo gestures, which need the app's undo state | `host-contract`, `host` |
| Host services beyond the clipboard and haptics: opening a link, and the primary selection on Linux | `host-contract`, `host` |
| Haptics on a real host. The iOS host reports `haptics: NotPlayed` and plays none until ticket #55; the macOS host could play the trackpad's (`NSHapticFeedbackManager`) and plays none | `host` |
| Pulling past the end to make a note on a host that leaves momentum to the app, such as a touch screen on Linux or Android. The pull is read only from the moves of a scroller the host owns. | `notebook-app`, `notebook-editor` |
| Drag and drop between the app and other apps | `host-contract`, `host` |
| Text input on the web in browsers without `EditContext` | `host` (web) |
| A renderer on the graphics card. The apps draw on the processor (ADR 0010). vello_gpu 0.4 is the measured runner-up, for when caching glyphs and redrawing only what changed still miss a frame budget on a large or fast screen. | a new adapter beside `drawing-cpu` |
| Anything measured on a real iPhone. The app is installed on the owner's iPhone (`tools/install-iphone.sh`), but every check and number is the simulator's. | none |
| Touches, keys and text input in the iOS host. Its scroll view takes every gesture, so the app is sent no `PointerEvent`, no key and no `TextCommand`, `hit_kind` is never asked, and no view answers `UITextInput`. | `host` (iOS) |
| Keys, pointer presses, pointer shapes and text input in the macOS host. Its scroll view takes the scrolling and nothing else reaches the app: no `PointerEvent`, no key, no `TextCommand`, `HostRequest::PointerShape` and `HostRequest::TextInput` are ignored, and no view answers `NSTextInputClient`. | `host` (macOS), ticket #53 |
| Host services in the iOS and macOS hosts. Every service request is answered `Failed(Unavailable)` when the layout pass ends, the clipboard included. | `host` (iOS, macOS) |
| Wakes in the iOS and macOS hosts. `HostRequest::WakeAt` is ignored, so no `Wake` is sent; the skeleton asks for none. | `host` (`apple/`), with a timer on the main run loop |
| Reading iOS's own settings beyond light and dark: reduce motion, and the double tap interval. The iOS host reports the same fallbacks as the desktop. | `host` (iOS) |
| Reading the caret blink on macOS. AppKit publishes no API for it, only user defaults of its own, so the macOS host reports the 500 ms fallback. It reads the appearance, the double click interval and reduced motion. | `host` (macOS) |
| The on-screen keyboard's place in the iOS host. `AppArea::keyboard` is always `None`, since no keyboard shows without text input. | `host` (iOS), from `keyboardLayoutGuide` |
| Keeping what a person must read out of the covered parts of the app area. The iOS host reports the safe area in `AppArea::covered`, and the macOS host the band of the window's buttons; `NotebookApp` ignores both, and its top margin happens to clear the status bar and the buttons. | `notebook-app`, with the interface kit's layout |
| A frame time from the display. The iOS and macOS hosts draw in a layout pass and gives the host's current time in `FrameRequest`, not the time the frame will reach the screen. | `host` (iOS, macOS), with `CADisplayLink` once something animates |
| The iOS app in TestFlight or the App Store, or on a phone the team's profile does not list. `tools/bundle-ios.sh --device` signs for development with an Xcode-managed profile already on the Mac, and its version stays 0.0.0. | `tools/` |
| The macOS app on another Mac: signing with a Developer ID and notarising. `tools/bundle-mac.sh` signs ad hoc, which Gatekeeper refuses in a copy downloaded on another Mac. | `tools/` |
| Putting a library on an iPhone or a Mac from inside the app. `tools/install-mac.sh` and `tools/install-iphone.sh` copy a library file into the app's data folder from the Mac. | `notebook-store`, with sync |
| Touches and pens on Linux. `WindowHost` passes the wheel, the mouse's moves and the presses and releases of its buttons, keys, modifiers, the window's size, scale, focus and visibility and closing, and winit's input method events; the pointer entering and leaving the window is not passed, nor are the presses winit makes up for keys held when the window gains the focus. | `host` (desktop) |
| Host services in the desktop host. Every service request is answered `Failed(Unavailable)` once the turn ends, the clipboard included. | `host` (desktop) |
| The app leaving the screen on Wayland. winit reports no `Occluded` there, so the desktop host sends no `Background` or `Foreground` on Wayland. | `host` (desktop) |
| A title in the window's own decorations on Wayland. winit's `wayland-csd-adwaita-notitle` is used because drawing the title loads fontconfig and scans the system's fonts (`docs/research/renderer-cold-open.md`). | `host` (desktop) |
| The window's place on macOS. `App::window_place_at_open` and `HostEventKind::WindowPlaced` are in the contract and the Linux host uses them; the macOS host neither asks where to open its window nor reports where it is. | `host` (macOS) |
| Saving the window's place on its own. The place is saved with the next save: after an edit, when the app goes to the background and before it closes. A program killed after the window was moved and before any of these loses the move. | `notebook-app`, with a save due a short delay after the place changes |

## Storage

| Missing | Where it plugs in |
|---|---|
| Upgrading a library file from one version to the next. Until real data exists, a file with a different version number is refused. | `notebook-store` |
| Undo that survives closing the app | `notebook-editing`, `notebook-store` |
| Choosing which notebook opens at launch when a library holds several. Launch opens the one with the smallest row number (`docs/design/storage.md`). | `notebook-store`, `notebook-library` |
| Saving the selection, so the caret comes back where it was on reopening. Only the viewport anchor is saved. | `notebook-store`, `notebook-library` |
| A second instance of the app on one library file. Each would save over the other's blocks and viewport anchor without knowing, and nothing stops a second launch (spec question 18). | the program, with a lock on the library file, or `notebook-store` |
| Saving when the program is stopped by a signal, such as `SIGTERM` at logout on Linux or a `kill`. Only `Background` and `CloseRequested` save at once, so edits from the last 800 ms are lost (spec question 18). | the desktop host, as a `Lifecycle` event |
| Telling the person a save failed. A refused save is tried again every 5 s without end, and nothing is shown. A close request while storage refuses saves tries once more and closes all the same, losing what was unsaved, as the old app did. | `notebook-app`, with a way to show it |
| A read that starts at a note after a refused save showing the blocks made since. Going to a notebook end or Select All sends the unsaved blocks to be saved before the read, so the read finds them; if storage refuses that save, the read gives the note as it was stored, with the unsaved versions of the blocks it holds put over it and removed blocks left out, but without the new blocks. They stay unsaved and are saved on the next try. | `notebook-library` |
| Shortening order keys that have grown long. Keys only grow, slowly (`docs/design/storage.md`). | `notebook-editing`, as an ordinary edit |
| Two devices making the same order key in one note. Sync gives one of the blocks a new key with an ordinary patch. | sync, `notebook-editing` |
| Telling the person when the library cannot be opened or read. The app draws a blank viewport. | `notebook-app`, with a way to show it |
| Moving a scroll bar or a dragged scroller far from the loaded blocks at once. Only the start and the end of the notebook are reached at once, by a read that starts at a note; any other viewport far from the loaded blocks is reached by reading one screen of blocks after another from the nearer end of those loaded. | `notebook-library`, `notebook-app`, with a read that starts at a block anywhere |
| Block tops that stay put inside a partly laid out note. `notebook-view` puts the rest of such a note's estimated height above its laid out blocks when they reach the note's end, and half above when they do not, so loading or letting go of blocks at the end of a long note moves every block top in it. The screen stays still, since the anchor is kept, but on iOS each one is a `KeepAnchor` move of the scroll view, and its indicator jumps. | `notebook-view` |
| Saved note heights and a saved viewport anchor in a generated library. It opens as a library on its first launch does, at its newest block, with every note height unknown. | `notebook-test-support`, once `text-layout` can measure a note |

## Content

| Missing | Where it plugs in |
|---|---|
| Undoing a step that changes several notes when they are not all loaded. `OpenLibrary::read_to_undo` and `read_to_redo` read the whole of the first note the step names in place of the loaded blocks, so such a step is ignored until the rest are loaded too. Deleting across notes makes such a step. | `notebook-library`, with loaded blocks in more than one run or a read of a run of notes |
| Keeping the list item rule past the loaded blocks. An edit that lowers the indent of a note's last loaded list item, when more of the note may follow unloaded, is refused, since the list items after it might need lowering too. Deleting is then ignored at that block. Indent and outdent of a list item whose child blocks reach the end of the loaded blocks are refused the same way. | `notebook-editing`, with a read of the blocks after it |
| Blocks that hold other blocks, such as a table (ADR 0002) | `notebook-model`, with a new decision |
| Marks on text beyond the five formats, such as a link or a date | `notebook-model` |
| A title or a preview for a note. Defined when the list of notes is planned. | `notebook-model` |
| Formatting kept when pasting from other apps | `notebook-editing` |
| Plain text with other apps. Copy and cut write a fragment's plain text as the texts of its blocks with a line break between each two, with no tabs for indents and no heads for list items, and a paste reads only the app's own format, so plain text from another app pastes nothing (ticket #40). | `notebook-editing` (`fragment_plain_text`), `notebook-app` (`take_service_reply`) |
| A copy or cut the clipboard refuses. Nothing tells the person, and cut deletes the selection at once, before the clipboard answers its write, so a write the clipboard refuses still deletes; Undo brings it back. | `notebook-app`, deleting once the write is answered, with a way to show it |
| Presses by a finger or a pen. `NotebookApp` places the caret and selects only with the primary button of a mouse; touch is ticket #47. | `notebook-app`, `notebook-editor` |
| Keeping a caret's block loaded, and letting go of the blocks between a selection and a viewport far from it. The loaded blocks are one run, so `OpenLibrary::unload` keeps a selection that is not a caret loaded by keeping every block from it to the viewport, and lets go of a caret's block like any other, so that the run does not stretch from the caret to wherever the viewport goes; the caret is drawn again once its block is read back. Until then a key that moves the caret is ignored, and nothing scrolls back to it. Select All loads the whole of the caret's note and keeps it loaded while it is selected, laying out every block of it, 8,200 in the large generated library. | `notebook-library`, with loaded blocks in more than one run |
| Extending the selection to the start or the end of the notebook, with Shift and the keys for them. They name no action, since the selection would keep every block between loaded. | `notebook-editor`, once loaded blocks can be in more than one run |
| The pointer shape when the notebook view moves under a still pointer. `NotebookApp` works out the shape when the pointer moves or enters, so scrolling text under a still pointer leaves the shape it had. | `notebook-app` |

## Checks

| Missing | Where it plugs in |
|---|---|
| A check for duplicated code | `xtask` |
| Queries built from pieces at run time, or written in a macro. The query check reads whole string literals and `.sql` files. | `xtask`, `database-queries` |
| Platform checks made at run time other than `std::env::consts`, such as a build script reading `CARGO_CFG_TARGET_OS` | `xtask`, `platform-checks` |
| Docs written inside a macro, which the comment check cannot follow to the item the macro makes. Such a file would need an exception, and none has one: the id types are written out. | `xtask`, `comments` |
| A check that every crate's `Cargo.toml` takes its lints from the workspace and switches none off | `xtask`, `lint-markers` |
| The Apple targets `x86_64-apple-darwin` and `aarch64-apple-ios-sim` in the platforms check. Their code paths match the two it checks, and each costs about 40 seconds cold. | `PLATFORMS` in `xtask/src/checks/platforms.rs`, and `targets` in `rust-toolchain.toml` |
| `notebook-store-sqlite` in the platforms check for macOS and iOS. It builds SQLite in, whose C cannot be compiled for Apple on Linux, so `exceptions.txt` excuses it and only the Mac compiles it for Apple. The built-in SQLite stays on purpose, so that every platform runs the SQLite the storage tests ran on: Apple's own SQLite is not the way to close this. | a way to compile C for Apple on Linux, then delete its two lines in `exceptions.txt` |
| Measuring the budgets for a keystroke, a key press to its frame, drift while scrolling and saving 3 unsaved blocks. The skeleton has no editing and never saves, so they stay provisional (`docs/architecture.md`, "Speed budgets"). | `xtask` (`cargo xtask speed`), with Phase 1's editor |
| Speed measured on Wayland, after a real reboot, and on screens larger than 1200 × 900, and speed checked on the Mac and the iOS simulator. `cargo xtask speed` measures under Xvfb on Linux, and drops the kernel's page cache to stand for a reboot. The Apple numbers in `docs/research/apple-skeleton.md` were taken once by hand, with no budget; scrolling on macOS was measured with drags sent inside the program, and the platform's momentum by hand was not measured. | `xtask` (`cargo xtask speed`) |
| The system delivering a real wheel, key or pointer event to the macOS app, checked from an agent's session. macOS refuses to post input events to another app or capture its window without the Accessibility and Screen Recording permissions, which the agent's tools lack and only the owner can grant (`docs/research/apple-skeleton.md`). The owner scrolled it by hand for Phase 0 and for the native host. Ticket #66 sent drags to the host's own scroll view from inside the program with a throwaway library, which shows the host's side but not the platform's momentum, which the system makes only from a real trackpad. The script driver gives a host its input and saves its own frames, which needs neither permission, so what is left is the system's own event reaching the window: the owner checks it by hand. | a check by hand |
| Driving the native macOS host by script. The script driver drives the Linux host alone: on macOS it builds, and reports every script as not run, because the native host offers no driven window yet (`docs/design/driving-a-host.md`). `exceptions.txt` excuses the driver's choice of host for its platform. | `host` (macOS), with a driven window, in ticket #53; then delete the driver's line in `exceptions.txt` |
| Driving the iOS program by script. `UIApplicationMain` never returns, so the script driver cannot turn the iOS event loop from outside, and the iOS host offers no driven window (`docs/design/driving-a-host.md`). | `host` (iOS), with a driver started inside the app by its scene, in the tickets that build the iOS host |
| Checking each program for its own platform: `notebook-ios` for iOS, `notebook-desktop` for macOS. The platforms check leaves the programs out. | `xtask/src/checks/platforms.rs` |

## Later phases

Everything under "After Phase 1" in `docs/roadmap.md`.
