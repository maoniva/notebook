# Not built yet

What the code deliberately leaves out, so that nothing is missing by accident.

- A ticket that skips, stubs or simplifies something adds a row here in the same change.
- A row is one or two sentences: what is missing, what happens in its place, and where it would plug in. Reasons
  and measurements go in the design note or research note the row names.
- The change that builds the thing deletes its row and adds a test.
- A known bug, or a budget that is not held, is not a row. Fix it, or record it as an issue.
- A feature that no phase has planned is not a row. It goes under "After Phase 4" in `docs/roadmap.md`.

## Text

| Missing | Where it plugs in |
|---|---|
| A bounded typeface cache in drawing with Skia. `Typefaces` keeps every font file's typeface and every place its variation axes were set at for as long as the renderer lives, and finds one by searching its lists from the start. | `drawing-skia` (`typefaces.rs`) |
| Splitting text an older build stored or synced with a vertical tab, a form feed, U+0085, U+2028 or U+2029 into blocks. Reading it puts a space in each place, which is written back when the block is next saved, and a note preview made from it keeps the character until then. | `notebook-model` (`BlockParts::with_older_line_breaks_as_spaces`), `notebook-store`, `notebook-sync` |
| Composing text that holds a line break. Applying `Compose` leaves line breaks out. | `notebook-editor` (`interface_model/composing.rs`) |
| Keeping a composition while an input method replaces text in another block. The composition ends first. | `notebook-app` |
| Hiding the caret while composing, which winit's `Preedit` with no selection asks for. The Linux host puts the caret at the end of the composing text. | `host-linux`, `notebook-app` |
| The end of an announced keyboard move in a window that does not fill the screen. `KeyboardFollowing::announced_move` converts the screen's rectangle from the window's coordinates, which agree only while the window fills the screen, as on the iPhone; an iPad in split view or Stage Manager would want the screen's coordinate space. | `host-ios` (`keyboard_following.rs`) |
| Clauses of composing text on iOS. The host takes `setMarkedText:selectedRange:` alone, so the app draws one underline. | `host-ios` (`text_input_view.rs`), with `setAttributedMarkedText:selectedRange:` |
| Input methods on X11 beyond plain composing: surrounding text, the selection, deleting around the caret, the caret's size, the content type and resetting a composition, which winit's XIM drops (`docs/research/linux-text-input.md`). | `host-linux`, talking to IBus beside winit |
| Stating the cause of a change on Wayland (`set_text_change_cause`), which winit never sends. | `host-linux` |
| Dictation placeholders on iOS (`insertTextPlaceholderWithSize:`). | `host-contract`, as a document call; `host-ios` |
| Sentence boundaries. `UnitBoundaries::boundary` takes `TextUnit::Sentence` as a block. | `text-layout`, `notebook-editor` |
| Right-to-left text, and Chinese, Japanese, Indic and Thai layout and line breaks. | `text-layout` |
| Font fallback. A character Inter lacks is drawn as its glyph 0, a box: Hebrew, Arabic, Chinese, Japanese, Korean, Thai, Hindi, and the Vietnamese letters U+1EA0 to U+1EF1. A symbol the emoji font has, such as ❤ without U+FE0F, is drawn as a colour emoji (`docs/research/emoji.md`). | `text-layout`, with fallback fonts or the platform's fallback list named by the host |
| Inter's optical size. parley leaves the `opsz` axis at 14 where Core Text sets it to the point size, so text is a little wider than in `NSTextView` (`docs/research/emoji.md`). | `text-layout`, as a font variation set from the text size |
| The emoji font wherever the system keeps it. The Linux host opens Noto Color Emoji at the paths of Debian, Ubuntu and Arch, the Apple hosts open Apple Color Emoji at its known path, and emoji are boxes when it is not there. | `host-linux`, `host-shared` (`emoji_font.rs`), `host-apple` with `kCTFontURLAttribute` |
| Noto Color Emoji on the Mac. Core Text draws its bitmaps (CBDT) blank, so the scripts' emoji, drawn with it, are blank in the Mac's driven window, and the skipped stored images hide it; the app itself draws Apple Color Emoji. | `drawing-skia` (`typefaces.rs`), or the scripts' emoji font named by the host |
| A tick drawn in a checked checkbox. Inter has no check mark, so a checked box is filled and its text drawn in a lighter ink. | `notebook-drawing`, with `DisplayItem::StrokePath` |
| Text commands that move to a line's or a block's start or end, or by a sentence or the whole text, and deleting by those units. `TextCommand` cannot say "to the boundary", so the macOS host drops the selectors `AppKit` sends for ⌃A, ⌃E and the other Emacs keys. | `host-contract`, `notebook-editor` (`action_for_text_command`) |
| Moving up or down a line through UIKit's `positionFromPosition:inDirection:offset:`, as the keyboard's trackpad does, with a caret goal. | `host-ios`, or a vertical `TextUnit` in the contract |
| The platform's own undo on iOS: the three finger swipe, shaking and an iPad keyboard's undo key reach an `undoManager` that holds nothing. | `host-ios`, with an `NSUndoManager` that sends `TextCommand::Undo` and `Redo` |
| Shortcuts on keyboard layouts without Latin letters. | `host-contract` (`KeyEvent`), each host |
| Digit shortcuts with Shift, such as Mod+Shift+1, on layouts other than US. A key event names the character typed, not the key's place. | `host-contract` (`KeyEvent`, with the key's place), `notebook-editor` (`ChordKey::Digit`) |
| Presses by a finger or a pen on the text where the host leaves the selection gestures to the app, as a touch screen on Linux would. Only a mouse's primary button places the caret and selects. | `notebook-app`, `notebook-editor` |
| Touches and pens on Linux, the pointer entering and leaving the window, and the presses winit makes up for keys held when the window gains the focus. | `host-linux` |
| Following a selection the platform moves behind the keyboard, such as by dictation on iOS. Only the caret the app moves itself is revealed. | `notebook-app` |

## Platforms and hosts

| Missing | Where it plugs in |
|---|---|
| The iOS host's layout pass before Core Animation's commit for input other than typing. A tap that places the caret and a storage reply wait a refresh for UIKit's next update (`docs/research/key-to-glass.md`). | `host-ios` (`HostScrollView::note_typing`) |
| The pointer shape, closing, and `Lifecycle::CloseRequested` in the iOS host, which ignores the two requests and never sends the event. | `host-ios` |
| Reading the platform's settings. Linux reports fixed fallbacks for the double click time, the caret blink, dark mode and reduced motion; iOS for reduced motion and the double tap interval; macOS for the caret blink, which `AppKit` has no API for. | each host |
| The person's preferred text size, such as Dynamic Type. The iOS host reports 17 and the desktop hosts 13, whatever the setting. | each host (`Preferences::body_text_size`) |
| The person's time zone, language and first day of the week. The note list and the info sidebar write dates in English with a 12-hour clock and count days in UTC, and the calendar is in English with the week starting on Sunday. | `host-contract` (`Preferences`), `notebook-notes-sidebar`, `notebook-info-sidebar` (`date_words`), `notebook-app` |
| The platform's edit and context menus beyond iOS's, the macOS menu bar beyond Quit, New Note and the two sidebar items, and the platform's undo gestures. A mouse's toolbar has no more control. | `host-contract`, each host |
| A menu bar on Linux. The Linux host ignores `SetMenuBar`; the keys reach the same actions. | `host-linux` |
| Host services beyond the clipboard and haptics: opening a link, and the primary selection on Linux. | `host-contract`, each host |
| Haptics on the Mac for `Armed`, `Disarmed` and `Lifted`. Only `PlaceChanged` plays. | `host-macos` |
| The middle, back and forward mouse buttons and a Force Touch trackpad's pressure on the Mac. | `host-macos` |
| The clipboard on Linux beyond X11. Wayland reaches it only through XWayland, a read runs on the event loop's thread and can stall the window for 500 ms, what the app wrote is gone when it quits, and a failed read looks like an empty clipboard. | `host-linux`: a Wayland clipboard behind `PlatformClipboard`, read on its own thread |
| `Background` and `Foreground` on Wayland, where winit reports no `Occluded`. | `host-linux` |
| A title in the window's own decorations on Wayland. Drawing it would scan the system's fonts (`docs/research/renderer-cold-open.md`). | `host-linux` |
| Opening the desktop window at the Swift app's first size, 1060 by 720. It opens at 1200 by 900, the size the speed budgets are measured at. | `apps/desktop` (`WINDOW_SIZE`), with the budgets measured again |
| Saving the window's place on its own. It is saved with the next save, so a program killed before one loses the move. | `notebook-app` |
| Recovering from a frame an Apple host cannot present. The frame is dropped, the frame log says `frame not presented`, and nothing asks for it again. | `host-apple` |
| A frame time from the display. The Apple hosts give the current time in `FrameRequest`, not the time the frame will reach the screen. | `host-ios`, `host-macos`, with `CADisplayLink` |
| Reading at launch while the host opens its window. The launch read is sent when `Started` arrives, which costs a first launch up to 13 ms; every cold open budget passes. | `notebook-app`, with the program stating the window's first size |
| Laying out at most a frame's amount when a key or an edit takes replies in. It lays out every loaded block not yet laid out, so a key during a fast scroll can take a frame longer (`docs/design/storage.md`, "Reading ahead of a scroll"). | `notebook-app` |
| A notebook taller than `u32::MAX` pixels on a host that owns its scroller. Its extent and offset are capped. | `geometry`, `notebook-app` |
| Keeping what a person must read out of the covered parts of the app area. The app uses `AppArea::covered` only to reveal the caret below the top band and above a keyboard, not clear of the home indicator. | `notebook-app`, with the interface kit's layout |
| The pointer shape when the notebook view moves under a still pointer. It keeps the shape it had. | `notebook-app` |
| The new note control under a pen. Only a mouse's moves fade it in. | `notebook-app` |
| One theme for every design value, which `docs/architecture.md` asks for. The kit's `Theme` holds the controls' values; the notebook view's are in `notebook-drawing`'s `theme.rs`, each sidebar's and the chrome's in a `theme.rs` of its crate, and input tolerances and motion constants sit beside the code that reads them. | `interface-kit`, `notebook-drawing`, `notebook-editor`, the sidebars' crates, `notebook-app` |
| Clips to any shape but a rectangle with rounded corners, and dashed lines, in the display list. | `drawing`, `drawing-skia` |
| No stutter on a first use on the Mac and the iPhone, and budgets for a first use on the Mac and the iPhone. The macOS host warms up with the app's views, which after an install takes away the notes sidebar's first opening's stutter. On a later launch the frame in which the notes sidebar vanishes took 40 to 174 ms in about one launch in four with nothing, Metal compiling on the main thread a program for an antialiased clip edge where the sliding sidebar's frames fell; square clips now fall on whole device pixels, which Ganesh cuts with the scissor, but that frame still compiles a `FillRectOp`'s program in about one later launch in ten to fifteen, 67.6 to 142.8 ms, in either arrangement (`docs/speed-measurements.md`, "The frame in which the notes sidebar vanishes, on the Mac"). Which program it is is not known: Ganesh names programs only on Vulkan, where the warm-up check finds none, and naming them on Metal would take a persistent cache handed to Ganesh there, as on Vulkan. No budget holds a first use on the Mac: `tools/first-use-mac.sh` prints the frames and fails on none. The iOS host warms up as the macOS host does (#508), and in the iOS simulator after an install the notes sidebar's first opening still took 47.0 to 48.6 ms on the main thread with the warm-up, and with #517's 46.1 to 49.4 ms in five runs back to back with five of #508's that took 46.9 to 55.0 ms, against 254.1 to 265.2 ms with nothing, in three runs each; a later launch drew no frame over 12.9 ms in either. After an install the warm-up's steps no longer block a touch for long: the macOS and iOS hosts draw each view first on a renderer of a thread of their own and on the main thread only once Metal has compiled it there (#521), and in the simulator the 26 steps took 53 to 55 ms in all, none over 8.1 ms, the toolbar with its controls on 7.0 to 7.8 ms, against 356 to 421 ms with #517; on the Mac the 30 steps took 97 to 126 ms, none over 9.7 ms. The notes sidebar's first opening after an install still took 37.3 to 38.7 ms in the simulator, over two refreshes. Of the views before the looks, 20 are the sidebars' slides of Linux and the Mac, and whether those show on iOS what a pan of the strip shows is not checked (`docs/speed-measurements.md`, "The warm-up's looks a step each in the simulator", "The shadow drawn from an image in the simulator" and "Each view readied on a thread of its own", `docs/open-questions/0015-ios-warm-up-views.md`). Two steps came after those runs and a finger host takes them too, the toolbar's row scrolled and the written day's calendar, and no run in the simulator has measured them (#497). No budget holds a first use in the simulator, which is over two refreshes either way, and no run on the iPhone has measured one: the owner tries it on the phone. The Mac's vanishing frame is brought up again by a way to name the programs Metal compiles after the warm-up (#497). | `host-macos`, `host-ios`, `host-apple`, `drawing-skia` (`metal/renderer.rs`) |
| Screenshots of the Mac app with Skia from the agent display: a generated library opened, scrolled and typed into, with text and a colour emoji, for #302. An agent session on the Mac has no Screen Recording permission, so `screencapture` cannot take the bundled app's window; only the script driver's driven window saves the frames it presents (`frame-<n>.png`), and `gh` cannot attach an image to an issue. | `tools/` (a Mac tool like `screenshot`), `notebook-script-driver` (`presented_frames.rs`) |
| Drawing the next frame while the graphics card draws the last. The Linux host waits on the processor for each swapchain image (a fence) and for each frame to be drawn (`SyncCpu::Yes`) before presenting it, with no semaphores (`docs/design/drawing-on-linux.md`, "One frame"); whether that costs a frame's time is for the speed budgets of #301 to show. | `drawing-skia` (`vulkan`) |
| A lost graphics card on Linux checked in the running program. The rule that a lost device, or the 120th frame refused in a row or the 600th with the swapchain out of date, stops drawing again at once is tested on `NotPresented` alone, since no working device can be made to fail so; that a presented frame resets both counts, and the host's change to the software driver, which keeps no pipelines, have never run. A graphics card that comes back is not drawn with again until the program starts again. | `drawing-skia` (`graphics_card.rs`), `host-linux` (`window_drawing.rs`, `event_loop.rs`) |
| Telling of a graphics card lost while the Linux host destroys its swapchain, its surface or its device, on closing or making the swapchain again: the wait for the card to finish is not checked there, since a lost device runs nothing more and its objects may still be destroyed. A loss while a swapchain is made again is written to the frame log as the frame not presented. | `drawing-skia` (`vulkan`) |
| A check of the pixels of Skia's Metal target against the processor's. `graphics-card-pixels` runs on Linux's Vulkan target only; on the Mac, `host-apple`'s `layer_drawing` tests check a fill and a colour emoji. | `drawing-skia` (`metal`), `host-apple` |
| Frames of the Mac's real program compared with stored images. Core Text draws the glyphs there and a stored image holds FreeType's, so `drive` on the Mac skips every comparison with one (`docs/design/scripts.md`, "Stored images"). | `stored-images`, `host-driving`, with stored images of the Mac's own |
| Skia's compiled pipelines kept between launches in the program on Linux. The Linux host keeps them when `NOTEBOOK_FIRST_USE` asks, but measured beside the warm-up they add nothing to it, after an install or later, so the program keeps none and Mesa's own shader cache keeps what was compiled (`docs/speed-measurements.md`, "A first use on Linux", #301, #497). | `host-linux`, `notebook-desktop` |
| Kept pipelines on any target but x86-64. The shim that hands Ganesh its persistent cache lays out the C++ object as x86-64 passes it, so elsewhere no pipeline is kept, until rust-skia wraps the cache (rust-skia/rust-skia#1400). | `drawing-skia` |
| Trimming the folder of kept pipelines. Nothing in `<cache folder>/pipelines/` is ever removed, nor emptied when Skia, the driver or the card changes: a file whose key no longer comes up stays until the cache folder is emptied. | `drawing-skia`, `host-linux` |
| The notebook view's scroll on the Mac held to 1 refresh without a frame in 100. The owner's main display runs at 75 Hz and the display marked for agents at 60 Hz, and the trace's display link calls back on the 75 Hz beat, from 0 to 13 ms after its refresh: a wheel click played at a late callback is committed after the next refresh. `tools/speed-mac.sh` counted 1 to 25 of about 310 refreshes on 5 December 2026 after #501, and up to 15.5 in 100 before it, so `MAC_REFRESHES_WITHOUT_A_FRAME` stays at 19 in 100 (`docs/speed-measurements.md`). Input played from a timer standing in for a person's input waits for the same beat, since AppKit's display cycle runs on it (open question 0014); whether a person's wheel, trackpad or keys do is for the owner to check by hand (#501). | `host-driving` (`macos/scroll_tracing.rs`), `xtask` (`speed_budgets.rs`), `host-macos` |
| Every view, sidebar and gesture in the warm-up. The app warms up with its sidebars sliding open, wholly open and sliding shut, the note order menu, a note dialog, and a step for each look of the new note control and the toolbar that the host's pointer shows: fading, wholly shown, hovered and held where it is not a finger, the new note row pulled on where it is, and the toolbar on and held, and in half its room where the pointer is not a finger, the toolbar's row scrolled by a control and by part of one, and the written day's calendar, each drawn whole, cut by a clip on whole pixels, one item of each kind alone and each inside a rounded clip with a corner of the clip crossing it, but not with a note with each kind of block, the info sidebar's other panes, nor, where the pointer is a finger, the toolbar in less than its room: nothing narrows it on an iPhone, and in the simulator the step compiled nothing the whole toolbar had not, but an iPad's narrower window could, which no run has measured. The renderer keeps each program it compiles in memory for the session, so Ganesh builds a program again for another clip, batch or render pass without compiling it. `livetree task warm-up-check` still finds programs the warm-up never readied in 1 of the 265 scripts it drives, so it fails: the written day's picker's tessellated path, `tessellate_MiddleOutShader` and `tessellate_SimpleTriangleShader` (`written-day-set-by-the-keyboard-alone`), which the calendar's view does not draw. The programs kept in memory are not on the Mac, where Skia keeps no pipelines. Brought up again by a frame over its budget on a first use, or by the check passing but for these (#497). | `notebook-app` (`sidebars/warm_up.rs`), `drawing-skia` (`warm_up`, `vulkan/kept_pipelines.rs`) |
| A dragged sidebar's width in device pixels. A drag of a sidebar's inner edge steps in whole points, the width saving stores, so on a screen of scale 2 the edge moves by two device pixels at a time, though a sidebar sliding open or shut is shown to each device pixel. Brought up again by saving widths finer than a point, or by a drag that feels coarse on a Retina screen (#497). | `interface-kit` (`sidebars/edge_drag.rs`), `notebook-app` (`keep_sidebars_for_saving`) |
| A test of when each host's event loop takes a warm-up step. `WarmUp::steps_now` holds the rule, that a step waits while the app wants a frame or a layout pass or a wake is due, and is tested in `host-shared`; but the Linux host applies it in winit's `about_to_wait` and wakes on a poll in `new_events`, and the macOS host in a run loop source after each layout pass, neither of which runs under a test host. Brought up again by a host that takes a step while the app is busy, or a seam for driving an event loop's turns in a test (#497). | `host-linux` (`event_loop.rs`), `host-macos` (`host_view/warming_up.rs`) |
| A frame drawn on the processor for the end-to-end check on the Mac. `NOTEBOOK_PROCESSOR_FRAME` is read by the Linux host alone; the macOS host's `processor_frame_file` writes nothing. | `host-macos` |
| A screen that shows the app's licences. The Linux build puts Skia's notice in `LICENSES.txt` beside the program, the Mac and iPhone bundles carry it as `Licences/Skia-LICENSE.txt` from `assets/licences`, two copies of one notice, and nothing in the app shows it. | `notebook-app`, each program's bundle, one file for both |
| Telling of glyphs `drawing-skia` leaves blank: a glyph run whose font Skia cannot read, and a glyph whose id is beyond 65,535. They are left blank and not counted. | `drawing-skia` (`display_list_drawing.rs`), the frame log |
| Hinting on Linux at scale 1. `drawing-skia` draws every glyph unhinted at parts of a pixel (ADR 0020), so text on a screen of scale 1 is softer than hinted text. | `drawing-skia` (`display_list_drawing.rs`), with the scale choosing the hinting |
| Redrawing only the part of a frame that changed. Every frame is drawn whole. | `drawing-skia`, each host |
| Shaders kept compiled across an install on the Mac and the iPhone. Skia is given no persistent cache of the pipelines it compiles on Metal, so a first launch after an install compiles them again; Metal's own cache keeps them between later launches. On the Mac the first launch after an install opens in 631 to 1192 ms against about 215 ms later, and its first opening of the notes sidebar takes one frame of 105 to 123 ms in either arrangement for a first use (`tools/first-use-mac.sh`); on the iPhone it is not measured. | `drawing-skia` (`metal/renderer.rs`), with Skia's persistent cache in the app's cache folder |
| The processor renderer as an option for the apps. Skia's processor target draws for tests only (ADR 0020); unfinished work that redraws only what changed is on the branch `ticket-76-redraw-only-changes`. | each host, `drawing-skia` |
| Compiling the app icon on Linux. `tools/setup-apple-linux.sh` has `actool` compile it on the Mac, so a changed icon needs the Mac once. | `tools/` |

## Scrolling

| Missing | Where it plugs in |
|---|---|
| A finger's drag that scrolls the notebook view on a host without scrollers, such as a Linux touch screen. A finger there presses and selects as a mouse does. | `notebook-app` |
| Pulling past the end to make a note on a host that leaves momentum to the app. The pull is read only from a scroller the host owns. | `notebook-app`, `notebook-editor` |
| Moves by device pixels in the kit's own momentum. `ScrollView` moves by whole pixels, so slow momentum steps several device pixels at a scale above 1 (`docs/design/scroll-view.md`). | `interface-kit`, `notebook-app` |
| An animated move and a bounce in the kit's own scroll view. It applies `ScrollerMove::Animate` at once and stops at either end. | `interface-kit` |
| An animated `ScrollerMove::Animate` and the `Animating` motion on iOS and macOS. Both hosts apply an `Animate` as a jump. | `host-ios`, `host-macos`, with a way to tell the animation's moves from the person's |
| A `Jump` that stops the momentum on macOS. The momentum carries on from the new place. | `host-macos` |
| Scrollers side by side on the Apple hosts. Every scroller after the first is laid inside it as its child. | `host-ios`, `host-macos` |
| Momentum from a trackpad on X11, and a sideways swipe that follows the fingers. winit reports a trackpad there as a wheel, so no momentum follows, and a swipe opens or closes a sidebar in one step. | `host-linux`, reading XInput2's scroll classes or libinput beside winit |
| Stopping a wheel or a trackpad from scrolling what lies under a dialog on a host that owns its scrollers (`docs/open-questions/0004-scrolling-behind-a-dialog.md`). | `host-contract`, `host-macos` |
| Edge scrolling 1 and 2 points above the Mac's top edge at `NSTextView`'s speed, which is 11 to 19 % faster there (`docs/research/edge-scrolling.md`). | `host-macos`, `notebook-editor` (`SELECTION_DRAG_SCROLL_SPEED`) |
| Edge scrolling on a real iPhone compared with `UITextView`. Every comparison ran in the simulator (`docs/research/edge-scrolling.md`). | a check by hand, `host-ios` (`handle_edge_scrolling.rs`) |
| The selection a handle held at the edge leaves on the iPhone, as `UITextView` leaves it. The app's runs to the text under the finger; `UITextView`'s stops sooner. | `host-ios` (`handle_edge_scrolling.rs`) |
| The app's s20 figures in the simulator at the floating caret's new speeds. `docs/research/ios-space-bar-caret.md` gives the app's as measured at `UITextView`'s speeds, before the floating caret took a selection handle's, and no run has measured them again. | `tools/ios-scenarios/s20-space-bar-edges.sh`, `host-ios` (`edge_scrolling.rs`) |
| The bounce as `NSTextView` makes it, 6 points further past the start and 11 past the end than `NSScrollView`'s. The cause is not known. | `host-macos`, if the owner feels the difference |

## The toolbar

| Missing | Where it plugs in |
|---|---|
| A highlight control. The owner asked on 21 November 2026 to take it off; its action and keys stay, so nothing highlights with a finger. | `notebook-toolbar` (`controls.rs`) |
| Showing the toolbar from the keyboard alone. Escape hides it and no key shows it. | `notebook-editor`, `notebook-app` |
| Keys inside the toolbar while it has the keyboard's focus. Left and Right move among its controls; Return and Space press none. | `interface-kit`, `notebook-toolbar`, `notebook-app` |
| A right-click away from the text, which does nothing. | `notebook-app` |
| Showing the toolbar again when the platform's edit menu closes. The host contract reports no closing, so it shows at the next selection. | `host-contract`, `host-ios`, `notebook-app` |
| When the toolbar hides at the start of a selection handle's drag, compared with iOS's edit menu, which was not watched in the simulator. | `host-ios`, `docs/design/toolbar.md` |
| The side a finger's toolbar takes as iOS's edit menu takes it: the side with more room. Ours goes above whenever it fits (`docs/research/ios-edit-menu-placement.md`). | `notebook-toolbar` (`placement.rs`) |
| The toolbar floating only in the room between the sidebars. Near an open sidebar it may lie over it. | `notebook-app`, from `Sidebars::places` |
| Select All in the toolbar for a note only partly loaded. | `notebook-app` |
| Following the clipboard while the toolbar shows. A copy in another app shows in Paste only with the next selection. | `host-contract`, `notebook-app` |
| The Paste word in the app's font on iOS. It is UIKit's `UIPasteControl` in the system font. | `host-ios` |
| The more menu on the kit's `Menu`. It still opens its own bar of one worded control. | `notebook-toolbar`, `notebook-app` |
| Pictures beyond the toolbar's and the plus. The headings' segments read T1, T2 and Aa in letters. | `interface-kit`, `notebook-toolbar` |
| Pictures and letters on whole device pixels. Only the plus is; the others are within a device pixel of their place (`docs/design/toolbar.md`). | `interface-kit`, `notebook-toolbar` |
| A blur behind the toolbar. The bar is the paper's colour at 92 %. | `drawing`, `drawing-skia`, `interface-kit` |
| The cost of a shadow blurred again in each frame. `drawing-skia` keeps a shadow's image while its rectangle only moves by whole device pixels or stretches along a side long enough to stretch; a shadow inside a changing scale, such as the toolbar growing or shrinking under a finger, the menu or the calendar panel, or one moved by a fraction of a device pixel, blurs a new image on the processor in nearly each frame, about 425 by 460 pixels at a scale of 3 with a deviation of 24 pixels, and uploads it as a new texture. No frame of such an animation was measured against the frame budgets (#521). | `drawing-skia` |
| The first keyboard opening before the warm-up has ended. In the simulator the first keyboard opening after a launch moves the text by no more than the keyboard's own step once the warm-up has ended, but a keyboard opened in the first 1.6 to 2.4 s after the program starts, before the warm-up has readied the toolbar's view, was not measured (`docs/speed-measurements.md`, "The first keyboard opening after a launch"). | `host-ios`, `host-apple` |
| Carrying a spring's speed when a finger's toolbar is turned back mid grow or shrink, and shrinking it away at its old place while it grows at a new one (`docs/research/ios-edit-menu-animation.md`). | `interface-kit` (`bar_motion.rs`), `notebook-app` (`toolbar.rs`) |

## The interface kit

| Missing | Where it plugs in |
|---|---|
| Animation beyond a fade and the chrome's eased levels. The toolbar shows and hides at once, and a control's hover, hold and on looks change at once. | `interface-kit`, `notebook-toolbar` |
| The text field: undo, a blinking caret, and rectangles for the platform that follow a write to its text input document before the next event or frame (`docs/design/controls.md`, "The text field"). | `interface-kit` (`text_field`) |
| The text field's selection on a host that runs the selection gestures. No host's own gestures were tried on it. | `interface-kit` (`text_field`), `host-ios` |
| The list: a fade for the action under the mouse, and keys for a row's actions and menu, so deleting from the note list needs a pointer or a finger (`docs/design/controls.md`, "The list"). | `interface-kit` (`list.rs`) |
| The type of the kit's list and menu following the person's text size. | `interface-kit` (`theme.rs`), with settings |
| A menu taller than its room that scrolls. It is cut to its room (`docs/design/controls.md`, "The menu"). | `interface-kit`, `host-contract`, each host |
| The calendar in a dialog: a focus ring, a width under seven days of 40, which no iPhone needs, and on the iPhone a sheet rising from the foot as the Swift app showed it. | `interface-kit` (`calendar`, `dialog/`) |

## Storage

| Missing | Where it plugs in |
|---|---|
| Upgrading a library file of version 1, 2 or 3. It is refused; no real notes were kept in one. | `notebook-store` |
| Telling the person that something failed. A library that cannot be opened shows a blank page, a refused save is tried every 5 s with nothing shown, a close then loses what was unsaved after 5 s, and a refused cut or copy says nothing. | `notebook-app`, with a way to show it |
| Switching notebooks while storage refuses a save. The app stays in its notebook, saying nothing. | `notebook-library` (`OpenLibrary::open_other_notebook`), `notebook-app` |
| A read after a refused save that shows the blocks made since. It gives the note as stored with the unsaved versions put over it, without the new blocks. | `notebook-library` |
| Saving the selection. Only the viewport anchor is saved. | `notebook-store`, `notebook-library` |
| A second instance of the app on one library file. Each would save over the other, and nothing stops a second launch. | the program, with a lock on the library file |
| Saving when the program is stopped by a signal, such as `SIGTERM` at logout. Edits from the last 800 ms are lost. | `host-linux`, as a `Lifecycle` event |
| Shortening order keys that have grown long (`docs/design/storage.md`). | `notebook-editing`, as an ordinary edit |
| Loaded blocks in more than one run. A selection keeps every block from it to the viewport loaded, so a far viewport is reached a screen at a time, Shift with the keys for the notebook's start and end names no action, and Select All loads and lays out its whole note, about 1.05 s for 8,200 blocks. | `notebook-library`, `notebook-editor` |
| A bound on the actions that read the rest of a note: indenting or moving a list item whose child blocks reach past the loaded blocks, and the keys for a note's start and end. About a second for 8,200 blocks. | `notebook-app` (`ReadFirst::RestOfNotes`), `notebook-library` (`read_rest_of_notes`) |
| A long search, copy or delete off the storage thread, or in slices. A copy of the 8,200-block note holds it 0.9 s, and a save sent meanwhile waits (`docs/design/storage.md`, "Searching"). | `notebook-library`, `notebook-store` |
| Search that ranks its hits, chooses the best block of a note, shows words from the blocks beside a hit, takes more than 8 words, and splits Chinese, Japanese and Thai into words (`docs/design/storage.md`, "Searching"). | `notebook-store` |
| Notebook names compared without regard to case beyond A to Z. `Élan` and `élan` are two notebooks. | `notebook-model`, `notebook-store` |
| The written order's day in the person's own time zone. A note with no written day is placed by its created day in UTC (`docs/design/storage.md`, "The note order"). | `notebook-store`, with sync |
| A library that stops once storage refuses a read or its thread ends. The person is told nothing, no edit after it is saved, and a close waits 5 s, trying the save every 500 ms, then closes and loses those edits (the script `a-failed-library-keeps-an-edit-unsaved-at-close`). With nothing unsaved, no save waits and a close is at once (`a-failed-library-with-nothing-unsaved-closes-at-once`). | `notebook-library`, `notebook-app` |
| A note preview worked out again after an edit, Undo or Redo of a note whose first loaded block is the first of the loaded blocks. Its row in the note list keeps the preview it was read with until the notebook is read again (`notebook-library`, `follow_previews`; the generated undo run reads the note list after a launch). | `notebook-library` |
| A note preview cut between whole letters. The cut at 60 characters can fall inside a flag or an accented letter. | `notebook-store` |
| Telling apart why a `ROLLBACK` after a failed transaction failed. Its failure is dropped and the transaction's own answered, so were the connection left inside the transaction, the next request would fail at `BEGIN` (`docs/design/storage.md`, "Writing"). | `notebook-store` (`library_file.rs`, `in_transaction`), with a `Database` call that says whether a transaction is open |
| Removing the copies of a library file kept before an upgrade, and keeping a copy before a file part's step (`docs/design/storage.md`, "Upgrading a file"). | `notebook-store` |

## Content and editing

| Missing | Where it plugs in |
|---|---|
| Rich text to and from other apps. Copy, cut and paste carry the app's own format and plain text only. | `notebook-app` (`clipboard.rs`), `notebook-editor` (`interface_model/named.rs`), `notebook-editing`, with a fragment as HTML |
| Numbering in plain text out. Every numbered item is written `1. `. | `notebook-editing` (`fragment_plain_text`) |
| List markers drawn at a finger's size. A marker takes a touch from 12 pixels left of it but is drawn at a mouse's size. | `notebook-editor`, `notebook-drawing` |
| A list drag over a list that reaches past the loaded blocks of its note. Such an item is not lifted. | `notebook-editing` (`lift_list_item`), `notebook-editor` |
| Sliding a lifted list item sideways and laying it out at its new indent. It takes the new width when it drops, and the blocks below jump. | `notebook-editor`, `notebook-app` |
| Paper under a lifted list item on iOS. Its text and the text it passes show through each other. | `notebook-drawing`, `notebook-app` |
| A blank note that vanishes when it is scrolled away, as the Swift app's did after 150 ms out of view without the keyboard's focus (`docs/design/sidebars.md`, "Blank notes"). | `notebook-editor`, `notebook-app` |
| Undo across a blank note that vanished, and in a note brought back from Recently Deleted. The undo steps that changed the note are let go of. | `notebook-editing` (`UndoSteps::forget_note`), `notebook-library` (`delete_note`) |

## The sidebars

| Missing | Where it plugs in |
|---|---|
| The Mac window's own buttons fading with the chrome. The host contract has no request for it. | `host-contract`, `host-macos` |
| A hidden chrome region refusing presses. A pen, or a press with no move before it, would press a control it cannot see (`docs/design/sidebars.md`, "When chrome fades"). | `notebook-app` (`sidebars_take_pointer`) |
| One open menu held by the app. The notebook switcher, the notes sidebar's header, a note list row and Note Actions each hold their own. | `notebook-app` (`sidebar_menus.rs`), the sidebars' crates |
| A Note Actions menu or calendar that follows its header. Each stays where it opened when the notebook view scrolls. | `notebook-app` (`note_actions.rs`), `notebook-info-sidebar` |
| The named actions "new notebook", "rename notebook" and "delete notebook". The dialogs open only from the notebook switcher's menu, with no key or menu bar item. | `notebook-editor`'s action table, `notebook-app` |
| Selecting and copying a date in the info sidebar's header. A press only switches how dates read. | `notebook-info-sidebar` |
| Growing the window on its other side when a screen's edge stops the side asked for. The text column narrows. | each host's `GrowWindow` |
| Growing the window on Linux along the sidebar's spring, and learning at once that the platform ignored a growth. The window jumps wide, and the app narrows the text column only when the spring settles, about 0.4 s later. | `host-linux` |
| Following a change of the primary pointer while the app runs, as an iPad that gains a trackpad would. | `notebook-editor`'s arrangement, `notebook-app` (`open_sidebars`) |
| As the Swift app drew them (`docs/research/old-app-library.md`): the Mac's search field compact until hovered, the closed book in the notebook switcher, the 8 deep fade at the top of the strip, and on the iPhone's notes sidebar the spinner and the name shrinking to fit. | `notebook-notes-sidebar`, `interface-kit`, `notebook-app` |
| The strip checked in the simulator: the platform's selection handles and caret moved with it, and a row swiped where the platform's scroll view takes the finger first. | `host-ios` |
| The strip's pan and scrolling smooth on the iPhone. Each frame draws the whole app area, so 2 to 8 frames in 100 of a pan take two refreshes in the simulator. | `host-apple` (`layer_drawing.rs`), `host-ios`, with frame layers |
| Laying out the notebook switcher's title on the strip only when its words or size change. | `notebook-notes-sidebar` (`notebook_switcher/title.rs`) |

## Sync

| Missing | Where it plugs in |
|---|---|
| Part work within 64 rows in every case. Storage runs whatever it is sent; joining queues the whole library in one piece, a slice that holds a notebook reads every notebook, a pulled deletion of a note reads all its blocks, dropping the starter notebook reads every notebook and every block of its notes, and a pull from 0 marks every row of `sync_records` in one statement. | `notebook-sync` (`JoinLibrary`, `ReadForMerge`, `part_work.rs`), `notebook-store` |
| A note left with no block by a slice while a block of it is still to come in a later one, as when the other device moved the note's last block into another note before writing a new one in it. The note is given an empty body block, which it keeps beside the new one. | `notebook-sync` (`merging/given_blocks.rs`) |
| Syncing a record sealed past 1,048,576 bytes, such as a block of about a million bytes of text. It stays queued and is never pushed. | `notebook-sync` (`pushing.rs`), with blobs on the server |
| Holding a pulled record that cannot be read or is of a newer format, in `sync_held` (#276). It is dropped; a local edit to such a record is pushed once a round, refused `conflict`, and stays queued. | `notebook-sync` (`pulling.rs`, `rounds`) |
| A script step that gives a device a copy of another device's library file. A copied file is tested in `notebook-sync`'s own tests, on files the harness syncs, and not by a script of several devices. | `notebook-test-support` (`script/devices_run.rs`) |
| Merging text by grapheme cluster. Two edits can meet inside a cluster. | `notebook-merge` |
| Repairing the list item rule after a merge of indents from two devices. | `notebook-merge` or `notebook-editing` |
| Keeping undo steps a remote change touched, by rebasing them. The history is cut there. | `notebook-editing`, `notebook-library` |
| Showing the person what a plain field lost when both devices changed it. The server's value wins silently. | `notebook-sync`, `notebook-app` |
| Telling the person that the device joined another library, or that its library was gone. The status reads "Syncing…". | `notebook-app`, with the settings sheet |
| Telling the server's limits and failures apart. Over the quota, over a daily limit and the server down all show "Sync unavailable". | the Worker, `notebook-sync` |
| "Syncing…" during one request that takes more than a second. The line changes once the request is answered. | `notebook-sync-net` (`sync_thread.rs`), with requests off the sync thread |
| A tie between `sync-protocol`'s `FETCH_NAMES` and `fetchNames` in `services/sync/src/Protocol/Limits.ts`, or the upper side of `PULL_PAGE_BYTES` and `pullPageBytes`. No contract scenario can show the fetch limit, since `FetchRequest::new` refuses more than 64 names before a request is sent, and scenario 42 shows a page cut by bytes but not the exact limit. Each side holds the number on its own. | `sync-protocol` (`limits.rs`), with a check or test that reads `Limits.ts`, as `sync-test-server`'s tests read `wrangler.toml` |
| `Backoff` kept out of `notebook-sync-net`'s exports. Its tests step the waits between attempts through it, since the sync thread reads the system's clock for them; `exceptions.txt` excuses it from `sync-exports`. | `notebook-sync-net` (`backoff.rs`, `sync_thread.rs`), with the sync thread's waits on its `SyncThreadClock` |
| A push at `Background` of the rows a failed round left in the change queue. They wait for the next `Saved` or `Foreground` (`docs/design/sync.md`, "Rounds"). | `notebook-sync-net` (`sync_thread.rs`), asking for a round at `Background` when the queue holds rows |
| Reconnecting the moment the network returns. Retries back off to at most 60 s. | a host ability for reachability, `notebook-sync` |
| A library larger than a day's rows written on Cloudflare's free plan, about 33,000 records (`docs/research/cloudflare-free-plan.md`). | `notebook-sync`, or a paid plan |
| A frame on the socket that the device does not know, such as one a newer Worker sends. The socket reads past it. | `notebook-sync-net` (`server_socket.rs`) |
| `parent_id` for records agreed before version 2 of the sync part, so a deleted note brings none of those blocks back. No library has synced outside the tests. | `notebook-sync` (`sync_tables.rs`) |
| The key store answered off the main thread. A slow keychain would hold a frame. | `host-apple`, `host-linux` |
| A cap on the bytes of a push reply's conflicts. The Worker sends each conflict's whole server copy, and a reply past 16 MiB is refused by the device as a broken protocol, so that push waits from 30 s to 15 minutes. | the Worker (`services/sync/src/Records.ts`) |
| Naming the field of a refused body by its path, as the Worker does. `sync-protocol` gives a line and column. | `sync-protocol` |

## The interface model

| Missing | Where it plugs in |
|---|---|
| Giving an empty library its first note as an action. The shell applies the note's `AddNote` to the library itself, outside `InterfaceModel::apply`. | `notebook-editor`, `notebook-app` (`give_empty_library_its_first_note`) |
| Putting a dragged list item back as part of `Cancel`. The shell asks the list drag first, since the slide back is the shell's. | `notebook-editor`, `notebook-app`, once the list drag's animation is read from the model |
| Ending the composition inside applying a named action, a press, a paste arriving and a cut written. `NotebookApp` applies `FinishComposing` first, as its own action. | `notebook-editor`, once `LoadedNotebook` gives the layouts as an action's earlier edits leave them |
| One action for a checkbox click and the key for it. The key gives `Named(ToggleChecked)` and a click `ToggleCheckedAt(BlockId)`. | `notebook-editor`, with a named action that can act on a block other than the selection's |
| Telling the platform when composing text is dropped, as over a block that is not loaded. The action is reported taken and asks nothing. | `notebook-editor` (`interface_model/composing.rs`), with `Ask::EndPlatformComposing` |
| The typing format as formats alone. It still keeps the caret it was set at (`TypingFormat::caret`). | `notebook-editor` |
| The toolbar's rules for input that is not an action: a mouse move, a scroll and a finger touching down. The shell decides from them (`docs/design/interface-model.md`, "What the shell still decides about the toolbar"). | `notebook-app` (`toolbar.rs`, `pointer.rs`, `notebook_view_scrolling.rs`), `notebook-editor` |

## Checks

| Missing | Where it plugs in |
|---|---|
| Clippy on the Graphite comparison's code. `verify`'s clippy runs on the workspace as it builds, so the code behind `drawing-skia`'s `graphite-vulkan` and `graphite-metal` features and all of `notebook-graphite-comparison`, which is empty without an engine's feature, is never linted, and is built only by `tools/graphite-comparison.sh` and the tests `docs/tasks.md` names under "Its build switch", which nothing runs on its own. | `tools/verify.sh`, `.ltconf` |
| A check for duplicated code. | `xtask` |
| A check that keeps a file part's statements to its own tables. Only review sees a statement in `notebook-sync`'s `sync_tables.rs` that names a table of storage's (ADR 0019). | `xtask`, `database-queries` |
| Queries built from pieces at run time, or written in a macro. | `xtask`, `database-queries` |
| Platform checks made at run time other than `std::env::consts`, such as a build script reading `CARGO_CFG_TARGET_OS`. | `xtask`, `platform-checks` |
| Docs written inside a macro, which the comment check cannot follow. | `xtask`, `comments` |
| A check that every crate's `Cargo.toml` takes its lints from the workspace and switches none off. | `xtask`, `lint-markers` |
| Tuples in the tuple check as a closure's parameters, behind a type alias, and in a function a macro writes. | `xtask`, `tuple-parameters` |
| The 56 functions that took a tuple before the tuple check. Each takes a struct or separate parameters when its file is next changed, and its `exceptions.txt` line goes. | the functions `exceptions.txt` names under `tuple-parameters` |
| The script driver's logic in a crate below it. `exceptions.txt` excuses `apps/script-driver/src/main.rs` from `program-main`. | `apps/script-driver`, `notebook-test-support` |
| `notebook-test-support` split along a concept, such as its script runner, now that it holds over 20,000 lines of Rust. `exceptions.txt` excuses it from `source-size`. | `notebook-test-support`, a new test-only crate |
| App identifiers and names starting `Notebook` put together at run time or by a macro, such as `concat!("com.maoniva", ".notebook")`. | `xtask`, `app-identifiers` |
| Knowing that a script passes each path it handles to the guard of the protected data folders. The check sees only that the script calls the guard, and a folder name built from pieces passes. The Mac's own runs keep the real `HOME`, which the keychain needs, and name a library file. | `xtask`, `protected-data-folders` |
| A drawing record of `notebook-app` whose name lacks the word `drawn`, which `drawn-expectations` does not catch. | `xtask/src/checks/drawn_expectations.rs` |
| In the platforms check: the targets `x86_64-apple-darwin` and `aarch64-apple-ios-sim`, at about 40 seconds each cold, and the programs `notebook-ios` and `notebook-desktop` for their own platforms. | `xtask/src/checks/platforms.rs`, `rust-toolchain.toml` |
| `notebook-store-sqlite` in the platforms check for macOS and iOS. Its C cannot be compiled for Apple on Linux; the built-in SQLite stays on purpose. | a way to compile C for Apple on Linux, then its two lines in `exceptions.txt` go |
| The sync Worker's migration tags in the shared-numbers check, until a second migration is planned. | `xtask/src/number_claims.rs` |
| In `sync-exports`: what a `pub use` of a glob or a `pub mod` exports, a name another crate reaches through a glob import or inside a macro's body, a crate imported under another name, and public methods, fields and variants. A name counts only through the crate's own path, such as `sync_protocol::Route` or `use sync_protocol::{Route}`. | `xtask/src/checks/sync_exports.rs` |
| In `named-dependencies`: a dependency is named by any identifier of its name, so a local variable `geometry` names the crate `geometry`, and a name under `tests/` counts for an entry of `[dependencies]` as well as `[dev-dependencies]`; a crate renamed in `Cargo.toml` or given another library name is not read. | `xtask/src/checks/named_dependencies.rs` |
| In `not-yet-rows`: a reason in `exceptions.txt` that puts something off in words other than until, for now, later, yet, waits on and put off, which is left to review. | `xtask/src/checks/not_yet_rows.rs` |
| In `glossary-names`: of the functions that give a `TextOffset`, only those named exactly `offset` or `offsets` fail; a name such as `start_offset` or a variable `offset` is left to review. | `xtask/src/checks/glossary_names.rs` |
| In `database-queries`: under `tools/`, only the names `sync_library`, `sync_records` and `sync_held` are read, written into the check, so a table the engine adds is not caught until the check names it. | `xtask/src/checks/database_queries.rs`, from `SYNC_FILE_PART`'s steps |

## Tests and scripts

| Missing | Where it plugs in |
|---|---|
| Images of frames at their scale. The test host draws one image pixel per pixel, so the script driver fails `expect frame like` at any scale but 1. | `host-test`, with stored images at each scale |
| The touch under a finger's pan on the test host. `finger pans` moves the scrollers and sends the app no touch for a pan some scroller begins. | `host-test`, `notebook-test-support` |
| Trackpad gestures on the test host's scrollers. Only a wheel's turn is played, at 10 pixels a line whatever the platform. | `host-test`, `notebook-test-support` |
| The test host's Mac in full screen. No step takes the window's own buttons away, so only `interface-kit/tests/sidebars.rs` shows the sidebar buttons back at the corners. | `notebook-test-support`, with a step for full screen |
| A `host macos desktop` line on 19 of the sidebar scripts written for Linux. Each needs the Mac's values, as a script named `-on-macos` or a stored image per host: the window's buttons move the sidebar buttons in 4, a stored image differs in 7, the wheel's line in 2, and 4 are not looked into; 2 take window steps only the test host takes. | `notebook-test-support` (`scripts/`) |
| Scripts on a page of controls through the script driver. They run on the test host only. | `apps/script-driver`, `host-driving` |
| The keyboard's focus on the `controls menu` page, which has none of its own; the app's notebook switcher checks focus after Escape. | `host-test-apps` (`menu_page.rs`), when 3.2 rebuilds `ControlsApp` |
| Scripts for what the app cannot be brought to: the note list's "No Notes", and the info sidebar's width kept over a relaunch after a drag that grew the window (#364). | `notebook-test-support` (`scripts/`) |
| Expectations read from the frame alone. These still read the app's record: a block's text offset, the place of a block that draws no glyphs, a toolbar that is hidden or at opacity 0, the new note control a pull draws, the paper in place of blocks, and the chosen heading's fill. | `notebook-test-support` (`script/drawn_blocks.rs`, `script/run/`), with labels on the items |
| The check after every frame in both directions, and for blocks a bounce moves out of the viewport (#374). It checks that what the app records is in the display list, not the reverse. | `notebook-test-support` (`script/run/frame_record_checks.rs`) |
| The display list reading at its finest: a glyph's ink at the instance drawn, a stroke's at its line, a clip's rounded corners, and the caret told from other fills by more than its width. | `notebook-test-support` (`drawn_items/`, `script/drawn_fills.rs`) |
| Reading a font's tables through `skrifa` in place of the hand parser. A new dependency goes through the architecture's review first. | `notebook-test-support` (`drawn_items/font_tables.rs`), `drawing` (`font_variation.rs`), which reads `fvar` and `avar` by hand too |
| A check of how opaque a new note's row is drawn as it fades in. | `notebook-test-support`, with `expect drawn in` |
| Literal checks for `livetree task screenshot`'s wheel, typing, reopened window and list drag, which pass on any change in the screen's bytes. | `tools/screenshot-linux.sh`, reading the frame log or the library file |
| Gathering every real-app check into `livetree task end-to-end`. It goes through a person's steps on X11 on Linux only; `input-method`, `window-place`, `screenshot` and `drive` stay their own tasks. | `tools/end-to-end-linux.py` |
| The graphics card under a real X.org server. X11 on the graphics card is checked only through Xwayland; Xvfb draws with the software driver. `drive` and `end-to-end`, which run under Xvfb, compare their frames on the software driver only; on the Intel card only `graphics-card-pixels` and `input-method`'s emoji script compare frames with stored images. | `tools/` |
| A real wheel, key or pointer event delivered by macOS to the app from an agent's session. That needs the Accessibility and Screen Recording permissions, which only the owner can grant, so the owner checks it by hand (#53's report). | a check by hand |
| The Mac's driven window as the real one. Keys go through `AppKit`'s standard key bindings, not the person's input source; a `window placed` position is not applied; `move scroller` cannot go past an end, so the bounce is checked by a scroll trace; and it builds no menu bar (`docs/design/driving-a-host.md`). | `host-macos`, `host-driving` |
| Momentum in a scroll trace played inside the program. `NSScrollView` ignores momentum events it did not make, so momentum is traced only from the owner's own scroll. | a check by hand |
| Scripts whose app area is taller than the Mac's agent display, such as `storage-reply-wakes-the-app` at 480 by 1600. `AppKit` keeps the driven window inside the 900-point display, its frame comes out 480 by 870, and the script fails in the Mac's `drive`. | `tools/drive-mac.sh`, with a taller display, or the script at a height that fits |
| A check by machine of a selection in the iOS simulator, drawn with our layer over the platform's selection views. #302 selected a word there by two `idb ui tap`s started 0.12 s apart (`docs/machines.md`) and looked at its screenshots by eye, in the light and dark appearances; no script holds it. | `tools/ios-scenarios/`, a check by hand |
| Driving the iOS program by script. `UIApplicationMain` never returns (`docs/design/driving-a-host.md`). | `host-ios`, with a driver started inside the app by its scene |
| On iOS, a check by machine that the caret and the selection handles stay on their text while it scrolls, and a check of the host's wake from another thread. The screenshots of `s9-scrolling.sh` are looked at by eye. | `tools/ios-scenarios/`, `host-ios` |
| Saved note heights, a saved viewport anchor and written days in a generated library. | `notebook-test-support` (`content.rs`), once `text-layout` can measure a note |
| Generated multi-device runs of undo, formats, list kinds and indents, moving or copying a note, deleting a notebook, the written day, a launch with edits unsaved, pages of more than one slice, and `changesAvailable`; and shrinking a run on the real Worker (`docs/design/sync.md`, "Generated multi-device runs"). | `notebook-test-support` (`generated_run`) |
| The Worker's order among a device's challenges issued in the same millisecond. Beyond eight, the in-memory server drops the oldest issued, and the Worker keeps eight of the latest expiry in an order SQLite leaves open; scenario 37 issues them a millisecond apart. | `sync-test-server`, once the Worker orders its challenges by when it issued them |
| The in-memory server's rules on request bodies and sockets. It never answers `tooLarge` or `badRequest`, and has no hello deadline or ping; the Worker's own tests cover them. | `sync-test-server`, with requests as text |
| A test of the 10 s connect and 30 s request timeouts. They are constants that no test can make short. | `notebook-sync-net` (`network_server.rs`, `server_socket.rs`), with the timeouts passed in |
| TLS checked by a test. The local Worker is plain HTTP. | `notebook-sync-net`'s tests, with a certificate the test makes |
| The key store in a window a script drives. It answers unavailable, so a script on a real window cannot sync. | `host-driving` |

## Speed measurements

| Missing | Where it plugs in |
|---|---|
| The Graphite comparison on the Mac with every launch's shader cache empty. Metal's shader caches are the system's, which the tool leaves alone, so only each engine's first launch met them empty; the later runs' first frames were drawn on a filled cache (`docs/open-questions/0013-graphite.md`). | `tools/graphite-comparison.sh` |
| The Graphite comparison on the iPhone. It ran on Linux, on the Mac and in the simulator; no run of the measuring build's section has been made on the paired iPhone. | `tools/graphite-comparison.sh`, `notebook-measuring-build` |
| Speed on X11 on the graphics card, on a real screen with its own refresh, after a real reboot, on screens larger than 1200 × 900, in the iOS simulator beyond the measuring build's two frame budgets, and on the Mac beyond typing, saving, the cold open after an install and later, and a frame's drawing and the refreshes left without a frame in a scroll of the notebook view, a scroll of the note list and typing. | `xtask` (`cargo xtask speed`), `tools/speed-mac.sh` |
| The phone's speed checked against budgets. The measuring build runs on the iPhone (`docs/installing.md`, "The measuring build") but no run of it is held to a budget, and every budget for a frame on iOS is the simulator's. The run already made is the proof that the phone keeps up: Skia drew a full-screen frame of the real display list in 3.5 ms on the iPhone 13 mini and missed no refresh of 300. | `tools/iphone-measuring.sh`, `xtask/src/speed_budgets.rs`, a check by hand |
| When a frame reached the screen. A scroll trace counts a frame at the first refresh after the platform's commit; the Metal drawable's `presentedTime`, which `host-apple` holds, is not read (`docs/research/key-to-glass.md`). | `host-apple` (`layer_drawing.rs`), `host-macos`, `cargo xtask speed` |
| The note list as the real program presents it. `measure-note-list` times the app's part on the test host, which draws no pixels. | `xtask`, `tools/speed.sh` |
| Reading a frame back after presenting it in the Linux host's driven window. Linux's `GraphicsCardSurface` reads it back inside the frame (`read_back` in `graphics_card.rs`) and the Mac's after presenting (#501), so a frame's time through the two driven windows does not compare (`docs/speed-measurements.md`). | `drawing-skia` (`graphics_card.rs`), `host-linux`, `host-driving` |
| A remote change of new blocks timed, and the changes over 15 ms counted (`docs/design/storage.md`, "What sync will need"). | `xtask speed` (`slice_writing.rs`) |
| The Mac's and the simulator's budgets for a scroll and for a frame, and the Mac's for a cold open, tied to their measurement by the compiler. `xtask speed-budget` prints them by name, and `notebook-script-driver compare` and `frames` check the Mac's names for a scroll and a frame only when they run on the Mac, `tools/speed-mac.sh` the cold opens' only when it runs, and `tools/measuring-listener.py hold` the simulator's only when `tools/measuring-simulator.sh` runs it. | `xtask` (`speed_budgets.rs`), `notebook-script-driver` (`scroll_traces.rs`), `tools/measuring-listener.py`, with the comparison and the hold run from `xtask` |
| The measuring build shown in no window, tested. When the app is shown with no window above its scroll view, `show_screen` lays no measuring screen and only writes a line to standard error, so the build sits on the app with no runs and no listener hears of it; no test shows it, since that needs UIKit in a scene without a window. | `notebook-measuring-build` (`controller.rs`) |
| The measuring build's other test draws of the old measuring branch: three images Skia keeps on the graphics card composed at moving offsets, as frame layers would draw them, and each frame waiting for the graphics card before the next. Each needed code in `drawing-skia` and `host-apple` that only the measuring build runs, so the build keeps only the full redraw, which the host draws through its frame watcher. | `notebook-measuring-build`, with a seam in `host-apple` (`layer_drawing.rs`) a test-only crate can draw kept images through |

## Building

| Missing | Where it plugs in |
|---|---|
| One window of the host that the real window and the driven window both open. Each puts `host_linux::parts` or `host_macos::parts` together itself (`docs/design/host-crates.md`). | `host-linux`, `host-macos`, `host-driving` |
| Warm copies and trimming of build folders on the Mac. `tools/warm-worktree.sh` and `tools/trim-build-folders.py` run on Linux only. | `tools/` |
| A worktree's own scratch folder for the tests of `notebook-sync`, `host-linux`, `drawing-skia` and `stored-images`, and for `pnpm run measure` in `services/sync`. They write to folders under `/var/tmp/notebook-rust/` that every worktree shares. | `worktree_scratch_folder`, moved to a crate they can depend on |
