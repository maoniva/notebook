# A key press to the glass

Issue #87, 22 November 2026. The owner asked: "Can we paint before next screen refresh? Also the key press to frame
numbers feel like they're more than a frame. Is it possible to get the numbers down so they paint the very next
frame?" The speed tables stop their clock when a frame is presented to the layer or the surface. This note follows a
key further, to the refresh at which its frame reaches the screen, on each host. It says where the time goes and
what was tried. iOS changed. The Mac did not. Linux changed with ticket #120, which keeps drawn glyphs in vello's
glyph atlas between frames ("Linux, with the glyph atlas" below).

## The answer, per platform

| Platform | Today | The very next refresh? |
|---|---|---|
| Mac | The frame is drawn at once, with no wait for a tick. It reaches the glass at the **third** refresh after the key for about half the keys and at the fourth for most of the rest: a median of 47 to 50 ms. | **No**, not on the path that keeps the frame and the scroll view in one commit. Even an empty frame, drawn in 3 ms, reaches the glass at the second refresh at the soonest: the window server needs at least 17.5 ms from the present to the glass, and 34 ms is typical. Drawing faster can save about one refresh. |
| iOS (the simulator) | The frame waited for UIKit's next update, a whole refresh after the key. Its commit targeted the **second** refresh after the key for 96 to 98 keys in 100. | **Mostly yes, since this change.** A turn in which the person types now runs the layout pass before Core Animation commits, and 95 to 96 keys in 100 have their commit target the next refresh. The phone has to confirm it. |
| Linux (the Intel card, headless GNOME) | The frame is drawn at once, and presenting does not wait for the refresh. Drawing took 20 ms, nearly all of it on the processor building vello_gpu's scene. Since ticket #120 glyphs are drawn from the glyph atlas, and drawing and presenting a key's frame takes 5.5 to 5.8 ms at the median, so the frame is presented about 8 ms after the key. | **Within reach, not measured.** The frame is now ready well inside one refresh, so a key that arrives early enough in the interval can make the next one. Which refresh it reaches was not measured, since winit and wgpu give no presentation feedback. |

## Method

A throwaway prototype on the branch `key-to-glass-prototype` (not merged) logged more than the frame log does, when
`NOTEBOOK_KEY_TO_GLASS` was set:

- **When a frame reached the glass**, on Apple's platforms: a patched copy of wgpu-hal 30.0.2 added a presented
  handler to each Metal drawable and logged its `presentedTime`, the host time at which the display showed it, with
  the drawable's ID. wgpu keeps the drawable private, so this needs a patched wgpu-hal and cannot stay.
- **Where drawing goes**: the time of each step of `GraphicsCardRenderer::draw_frame`, taking the surface's texture,
  building vello_gpu's scene from the display list, vello_gpu's render, the submit and the present, and with
  `NOTEBOOK_KEY_TO_GLASS_GPU` the time until the graphics card finished.
- **Keys at random points of a refresh**:
  - On the Mac, the prototype typed inside the real program, not the driven window: a timer posted a key down
    and up `NSEvent` to the window with `sendEvent:`, 40 to 70 ms apart at random, so that each key came through
    `keyDown:`, `interpretKeyEvents:` and `insertText:` and AppKit chose when to lay out.
  - In the simulator, idb sent hardware keyboard keys the same distance apart.
  - On Linux, `livetree task speed-typing` typed through Mutter's RemoteDesktop interface, 50 ms apart.
- **Refreshes counted from the key**. A frame's refresh is the one at which it reached the glass. With display sync,
  every presented time fell on one 60 Hz grid (a phase coherence of 0.998 to 1.000). The count starts with the first
  refresh after the key: 1 is the very next refresh.
- **The simulator shows no presented time**: its drawables answer neither `drawableID` nor `addPresentedHandler:`,
  and the glass would be the Mac's window anyway. There the prototype logged instead each refresh of a
  `CADisplayLink`, with the `targetTimestamp` it was working towards, and the end of each run loop turn whose commit
  carried a frame. The count is the refresh whose target is the first after that commit. That is the soonest the
  frame can be shown, not a measured glass.

Every Mac run was on the M1's built-in display marked for agents (60 Hz, a scale of 2), leased alone, in a 1200 ×
900 window on the large generated library, typing into block 4,100 of the 8,200-block note. The owner's installed app
was running all the while and was left alone. Another agent used the simulator between runs. The simulator was the
iPhone 17 Pro in iOS 26.5 at a text size of 17. Linux was the Intel UHD 630 under a headless GNOME Shell at 60 Hz.

## The Mac

**What happens between the key and the present.** `keyDown:` hands the key to the app through
`interpretKeyEvents:` and `insertText:`, and `with_running` marks the content view as needing layout. AppKit runs that
layout pass in the same turn of the run loop, before it waits again. The frame's app part started a median of 0.35 ms
after the key was handled (95 in 100 within 1.4 to 3.5 ms). The pass draws the frame onto the `CAMetalLayer`, whose
`presentsWithTransaction` makes wgpu wait until the command buffer is scheduled and then present the drawable with
the turn's Core Animation commit. Nothing waits for a refresh before the present.

**Where the time goes.** These are the medians of four runs of 200 keys with the program as it is:

| Step | Milliseconds |
|---|---|
| Handling the key and the frame's app part | about 1.5 |
| Taking the layer's next drawable | 0.1 |
| Building vello_gpu's scene from the display list, on the processor | 12.0 to 14.5 (95 in 100 within 17 to 18) |
| vello_gpu's render, the submit and the present | 1.0 |
| The key to its frame presented, as the frame log measures | 16.3 to 18.4 |
| The graphics card, from the submit to finishing the frame | 2.7 |
| The present to the glass | median 29 to 33, at least 16 to 17.5 |
| **The key to the glass** | **median 46.7 to 49.9** |

| Run | Refreshes from the key to the glass |
|---|---|
| The program as it is, four runs | the 2nd 5 to 10 in 100; the 3rd 42 to 60; the 4th 30 to 46; the 5th or later 3 to 13; never the 1st |
| Laid out at once after `keyDown:` (`layoutSubtreeIfNeeded`), two runs | the 2nd 4 to 5; the 3rd 44 to 75; the 4th 20 to 48: no change, since AppKit already lays out in the key's turn |
| Presented without the transaction, through the command buffer, two runs | the 2nd 2 to 5; the 3rd 48 to 62; the 4th 30 to 45: no change |
| An empty frame, drawing nothing, three runs (the floor) | the 2nd 40 to 43; the 3rd 45 to 51; the 4th 9 to 13; never the 1st; the key to the glass a median of 36 to 40 ms |

**No variant reaches the very next refresh.** From the present to the glass took at least 16 to 17.5 ms in every
run, so a drawable handed over just before a refresh was shown at the refresh after it, at the soonest, and usually
one later. So the most drawing faster can save is about one refresh. The floor run moved the median from about 48 ms to
about 37.

**One lead that could not be measured.** With `displaySyncEnabled` turned off (wgpu's `Immediate` present mode) and
no transaction, the drawable's `presentedTime` came 4.6 ms after the submit and fell anywhere in the refresh (a phase
coherence of 0.08). That is when the window server took the drawable, not when the glass showed it. The frame could
reach the glass a refresh sooner, or the timestamp could mean something else in that mode, and it could tear. It would
also part the frame from the scroll view's commit (ADR 0010). Without a camera it stays open:
`docs/open-questions/0003-macos-present-without-display-sync.md`.

## The iOS simulator

**What happens between the key and the present.** UIKit delivers a hardware key to `pressesBegan:withEvent:`. Text
then comes through `insertText:`, `deleteBackward` or `setMarkedText:selectedRange:`, and each marks the root view as
needing layout. The iOS 26.5 simulator ran that layout pass at UIKit's next update, a refresh later: the frame started
a median of 16.1 to 16.3 ms after the key arrived (95 in 100 within 19 to 21 ms). The pass drew the frame in 3.2 ms and
presented it with that update's commit. So the "UIKit lays out at the end of that turn" in the host contract no longer
holds for a key.

| Run, 200 keys each | Key to frame started | Key to present | Key to commit | Commit targets, from the key |
|---|---|---|---|---|
| The program as it is, five runs | 16.1 to 16.3 | 19.2 to 19.5 | 19.9 to 20.0 | the 1st 1 to 2 in 100; the 2nd 96 to 98 |
| `layoutIfNeeded` inside `insertText:`, four runs | 3.5 to 3.6 | 7.0 to 7.2 | 11.7 to 11.9 | the 1st 93 to 94; the 2nd 5 to 6 |
| The layout pass before Core Animation's commit, in every turn, two runs | 8.3 | 11.7 | 11.9 to 12.0 | the 1st 95 to 96; the 2nd 4 to 5 |
| The same, only in a turn with typing, one run | 8.2 | 11.7 | 12.0 | the 1st 95; the 2nd 5 |
| The branch as kept, three runs | 8.5 | 11.8 to 11.9 (99 in 100 within 30.9 to 35.5) | not logged | not logged |

All times are medians in milliseconds.

- **Laying out inside `insertText:`** is as fast, but it calls back into UIKit's text input, for the input system's
  selection and the edit menu, from inside UIKit's own call. That risks autocorrection and composing text.
- **Laying out before the commit** happens at the end of the turn, outside any UIKit call. It is done by a run loop
  observer ordered just before Core Animation's (order 1,999,999 against 2,000,000). It is as fast to the commit.
- **Only a turn with typing lays out early**, so a scroll, a tap or a storage reply keeps UIKit's timing. A reply
  can still never make two frames for one refresh.
- **Text input**: the eight text input scenarios (`tools/ios-scenarios/run-all.sh`) gave the same results with the
  change as without it. The app's dumps of s1 and s7, the two with differences from `UITextView` (`docs/research/ios-text-input.md`), were equal byte for
  byte with and without it.
- **No second frame for a refresh**: in the run that counted it, one commit carrying a frame shared its refresh with
  another, with the change and without it.
- **The glyph and the caret stay in one frame**: a key's frame is the app's frame after the edit, as before.
- **Scrolling** takes the same path as before, since a turn without typing is untouched.
- **Keys that miss**: 4 to 5 in 100 still had their commit target the second refresh.

**Kept**: `host_ios::TypingTurn`, with its tests in `crates/host-ios/tests/typing_turn.rs`, and the observer in
`HostScrollView::lay_out_typing_turns_before_commit`. Whether the frame reaches the phone's glass a refresh sooner is
for the owner to see on the iPhone, and the phone may run at 120 Hz.

## Linux

**What happens between the key and the present.** winit hands the key over in `window_event`. `after_events`
asks for a redraw, and on Wayland winit delivers `RedrawRequested` in the same turn of the event loop when no frame
callback is pending, which it never was between keys 50 ms apart. The key to its frame presented equals the work for
the key plus drawing, with no wait between them. The surface presents with `Mailbox`.

| Step, two runs of 200 keys | Median ms | 95 in 100 within |
|---|---|---|
| Taking the surface's texture | 0.12 | 0.16 |
| Building vello_gpu's scene from the display list | 18.5 | 20.0 |
| vello_gpu's render | 0.4 | 0.4 |
| The submit | 0.5 | 0.6 |
| The present | 0.17 | 0.21 |
| The graphics card, from the submit to finishing | 2.7 | 2.8 |
| The key to its frame presented | 21.7 to 22.4 | 24.4 |

**The 20 ms is not the present call blocking on the refresh**: the present takes 0.17 ms. It is the processor
building vello_gpu's scene, which turns every glyph and path on the screen into strips again for each frame.

**The very next refresh is out of reach** while that holds: a key's frame is ready on the card about 25 ms after the
key. So it reaches the virtual glass at the second refresh after the key at the soonest. Which refresh it does reach was
not measured, since winit and wgpu give no presentation feedback.
Another present mode would change nothing.

Building the scene must fall below a few milliseconds first, by keeping glyph outlines between frames or by drawing
only what changed (both rows in `docs/not-yet.md`). The key would then be ready about 6 ms after it arrives, which
beats the next refresh for keys that arrive early enough in the interval. How many depends on Mutter's deadline.

## Linux, with the glyph atlas

Ticket #120, 22 November 2026. vello_cpu and vello_gpu 0.4.0 can keep each glyph they draw in a glyph atlas, a
texture of drawn glyphs, and draw it from there in later frames as a small image instead of turning its outline into
strips again. `drawing-vello` now asks for it for every font on both targets with `.atlas_cache(true)`; until then
only fonts with colour pictures used it. On the graphics card it needs vello_gpu's `full_image_support` feature
(`GpuGlyphRunBackend::atlas_cache` asserts it), which the phase branch had already turned on for emoji.

**How it was measured.** `livetree task speed` on the same machine as the rest of this section, under a quiet lease,
three times before and three times after, alternating. The first two runs of each were on an earlier head of the
phase branch without `full_image_support`, and the third pair on the head that has it, so the third pair shows the
atlas alone. Each run types 200 keys 50 ms apart into block 4,100 of the 8,200-block note, presses Bold 40 times with
the toolbar shown and 40 with it hidden, scrolls fast through 200 notes and opens the program cold.

| Milliseconds, three runs each | Before | After |
|---|---|---|
| A key's frame: drawing on the graphics card and presenting, the median | 7.2, 18.8, 19.3 | 5.7, 5.5, 5.8 |
| The same, 99 in 100 within | 23.2, 20.8, 21.1 | 8.6, 6.7, 8.1 |
| A key press to its frame, the median | 7.9, 20.5, 21.1 | 8.1, 7.8, 8.2 |
| A key press to its frame, 99 in 100 within | 25.4, 22.6, 23.1 | 12.0, 9.0, 12.0 |
| Bold with the toolbar shown: a key press to its frame, 99 in 100 within | 24.1, 25.9, 27.1 | 10.8, 9.3, 10.7 |
| Select All: drawing its frame and presenting it | 6.8, 6.5, 6.6 | 2.1, 2.0, 2.1 |
| Scrolling fast: drawing and presenting a frame, the median | 7.2, 7.3, 7.4 | 3.6, 4.1, 4.4 |
| Scrolling fast: drawing and presenting a frame, 99 in 100 within | 15.6, 20.8, 21.6 | 9.0, 8.7, 8.7 |
| Scrolling fast: frames over 16.7 ms, in 100 | 1.39, 5.35, 6.20 | 1.05, 1.18, 1.22 |
| Scrolling fast: frames presented | 5,818, 5,706, 5,520 | 6,292, 6,379, 6,463 |
| Cold open after an install, the median of 5 | 292.2, 298.9, 304.8 | 305.7, 309.5, 300.8 |
| Cold open on a first launch, the median of 10 | 118.9, 118.0, 122.7 | 119.0, 120.4, 119.7 |
| Cold open on a later launch, the median of 10 | 114.8, 116.8, 124.3 | 122.9, 120.7, 118.0 |
| Cold open after a reboot, the median of 5 | 194.5, 194.5, 200.8 | 197.8, 192.9, 192.5 |
| Cold open: compiling the shaders after an install | 169.5, 166.2, 180.9 | 179.5, 178.2, 177.8 |
| Cold open: the shaders from the kept pipelines | 11.4, 11.4, 14.0 | 13.9, 14.0, 14.2 |
| Cold open: drawing the first frame and presenting it, after an install | 46.0, 44.4, 44.1 | 44.4, 45.1, 42.7 |

**A key's frame.** Every key's frame was drawn in about 20 ms before, and in about 6 ms since: 99 keys in 100 reach
their frame within 9 to 12 ms where they took 23 to 25. The first run before is the odd one: about half its keys
drew in 7 ms and the rest in 18 to 21, so its median fell in the fast half while its 99 in 100 matched the others.

**Scrolling.** Drawing a frame takes about half as long, the compositor took 8 to 17 in 100 more frames in the same
scroll, and frames over 16.7 ms fell from 1.4 to 6.2 in 100 to 1.1 to 1.2.

**The cold open** is unchanged by the atlas. The third pair, which differs only in it, measured 304.8 and 300.8 ms
after an install and 124.3 and 118.0 on a later launch. What `full_image_support` costs shows in the first two pairs:
about 11 ms more compiling the shaders after an install (166 to 170 against 178 to 181) and about 2.6 ms more on a
later launch, when they come from the kept pipelines. The first frame draws in the same 41 to 46 ms, since every
glyph on it is new to the atlas.

**What grew with it, and is not understood.** In all three pairs the app's own part grew where the atlas plays no
part. Handling a typed key, the edit, took 1.87, 1.67 and 1.75 ms for 95 keys in 100 before and 2.35, 2.10 and 2.16
after, which leaves the work for one keystroke 2.52 to 2.74 ms against its budget of 3. The app's part of a frame
while scrolling took 4.8, 6.7 and 7.5 ms for 99 frames in 100 before and 11.3 to 11.6 after, and its longest 10.7 to
18.2 before and 18.1 to 21.4 after, against a budget of 24. The machine runs `intel_pstate` in `powersave` with
`balance_performance`, so one guess is that the processor runs at a lower clock once each frame asks less of it.
Nobody has tested that; it needs the governor fixed, which needs root.

**What the frames show.** A glyph drawn from the atlas lands on the same rows of pixels as before, since hinting
already rounded each glyph's baseline to a whole pixel, and the atlas keeps four places across a pixel, so a glyph
moves sideways by under a quarter of a pixel, and by an eighth or less unless it starts in the last eighth of
one. Every stored frame of text changed, and only inside text: by at most
59 of 255 in a channel at the edges of glyphs, in `drawing-vello`'s paragraph, in the scripts' frames drawn on the
processor and in the end-to-end frames drawn on the software driver. Looked at enlarged, the text is as sharp as
before, light on dark and on the highlight too; emoji pictures are pixel for pixel the same. The graphics card and
the software driver still draw what the processor draws within `GRAPHICS_CARD_CHANNEL_DIFFERENCE` (3), at scales 1
and 2. At a scale above 1 the scale is part of the font size, so the atlas keeps glyphs at that size; only a glyph
over 128 pixels per em, or one that finds the atlas full, is drawn from its outline as before.

## What would show more

- Refreshes to the glass in the speed tools need the drawable's presented time, which wgpu does not expose. It stays
  out of the tables (`docs/not-yet.md`).
- A slow-motion video of the phone or the Mac, a key and the screen in one picture, would settle the iPhone's gain and
  the Mac's lead without display sync.
