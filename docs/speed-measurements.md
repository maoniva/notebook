# Speed measurements

The runs the speed budgets were set from, with their dates, machines and the tickets that set them. The budgets
themselves are in `xtask/src/speed_budgets.rs`, and `docs/architecture.md`, "Speed budgets", says how one is set. Each
table names the entry of a budget in that file, where its limit is; a run recorded here keeps the numbers it was
measured with. A record that measures a commit other than its branch's, such as a base its branch grew from, keeps
the timing it carried onto that commit as a patch in `docs/measuring-patches/`, named after what it times and the
commit it applies to, and says in the record how to apply it. A patch there may also hold a change that was measured
and not merged, so that it can be measured again.

## On Linux

The measured budgets were set on 19 November 2026 from the walking skeleton on the Linux machine (Intel Core
i5-10400T, 6 cores), with the program in a 1200 × 900 window on Xvfb and the large generated library, at the text size
of 17 px the app then opened at. Since the same day the app opens at 13 px (spec question 11) on Linux and
the Mac, which fits more text on a screen, and since 20 November 2026 at 17 on the iPhone, the size the platform
reports in `Preferences::body_text_size` (`docs/design/host-contract.md`), and the column "At 13 px" holds one run of every measurement at it. Each budget
leaves room above what was measured, so that a change that slows the program down fails and the noise between runs
does not. `livetree task speed` measures them all and fails when one is over its budget; `livetree task
speed-cold-open`, `speed-scrolling`, `speed-strip-pan`, `speed-reading`, `speed-typing`, `speed-toolbar`, `speed-saving`, `speed-slice-writing`, `speed-saving-while-pulling`,
`speed-note-list`, `speed-notebooks`, `speed-layout-settings`, `speed-search`, `speed-sidebars`, `speed-animation` and `speed-unchanged-frame` measure one each, `speed-toolbar` holding a key's frame with the toolbar shown to the budget of a key
press to its frame, and `speed-note-list`, `speed-notebooks`, `speed-layout-settings`, `speed-search`, `speed-sidebars`, `speed-animation` and `speed-unchanged-frame` timing the app's part on the test host, as `speed-saving` does. They run
only when asked, when a change could affect speed, because all of them take about 14 minutes and hold a quiet lease that
stops every other job on the machine; one alone takes from a few seconds to six minutes. A budget known not to hold names the issue that holds it in its entry: the
command reports a miss of it with the issue and passes, fails only on a miss of a budget held, and says, without
failing, when a budget known not to hold holds.

Every budget was set again on 19 November 2026 by ticket #79, when the app moved onto the graphics card (ADR 0010),
from three runs on the Intel UHD 630 with Mesa 26.0.8's `anv` Vulkan driver, in a headless GNOME Shell 50.1 on Wayland
with a 1920 × 1080 virtual monitor at 60 Hz, at a scale of 1 and 13 px, with nothing else building. Keys and the wheel
go through Mutter's RemoteDesktop interface. The column "On the graphics card" holds those runs; the two before it are
the processor's, under Xvfb, kept for comparison. Each budget leaves about a fifth to a half above the slowest run.

The budgets for typing, drift and saving were set on 19 November 2026 from Phase 1's editor, on the same machine and
library, and the budgets set from the skeleton were measured again then, with every kind and format drawn. Typing is
measured in the real program: 200 keys typed 50 ms apart, into block 4,100 of the 8,200-block note,
where a saved viewport anchor opens the notebook with the caret. The host's frame log writes when each key arrived and
how long handling it took, and the program writes, for every frame, how far the block that drifted most moved by
other than the scroll.

Every row was measured again on 5 December 2026 by ticket #301, after the Linux host moved to Skia's Ganesh on a
Vulkan swapchain of its own (ADR 0020), in three runs of `livetree task speed` at one sitting under the quiet lease, on
the same machine, card and shell as ticket #79. The column "With Skia" holds them. The rows that time drawing were
set again by the rule, a fifth to a half above the slowest run, tightening only: a key press to its frame, scrolling
fast and the cold open after an install tightened, and the app's part of a frame and the other three cold opens kept
their budgets, which already sit within that range. Saving 3 unsaved blocks, which draws nothing, was over its budget
in all three runs, and is reported to the owner on #295 with its budget unchanged. Measured again at one sitting on 5
December 2026, alternating `main` before Skia and the phase branch three times each, under the quiet lease at a load
average of 2 to 12, `main` saved 95 in 100 within 2.99, 3.28 and 3.24 ms and the phase branch within 1.04, 3.24 and
3.31 ms: both are slow. That was put down to the machine; #919 found that it is the storage changes since #120, and the
processor's clock speed ("What made a save slower", below).

| What | Entry in `xtask/src/speed_budgets.rs` | Measured on the processor, under Xvfb | At 13 px, on the processor | On the graphics card, at 13 px (ticket #79) | With the glyph atlas, at 13 px (ticket #120) | With Skia, at 13 px (ticket #301) | With the component kit (ticket #343) |
|---|---|---|---|---|---|---|---|
| The work for one keystroke: edit, layout and display list, from the key arriving to the end of the app's part of its frame | `TYPING_WORK` | 95 in 100 within 1.57 to 1.67 ms over five runs of 200 keys; the slowest 2.4 ms | 95 in 100 within 1.72 ms; the slowest 2.11 ms | 95 in 100 within 2.14 to 2.35 ms over three runs | 95 in 100 within 2.52 to 2.74 ms over three runs | 95 in 100 within 2.49 to 2.80 ms over three runs | 95 in 100 within 2.96, 2.72 and 2.65 ms over three runs, the median 2.23 to 2.25 ms |
| A key press to its frame: from the key arriving to its frame presented, and how many frames it took | `KEY_TO_FRAME` | 99 in 100 within 12.1 to 14.3 ms over five runs, every key in one frame; the slowest 15.0 ms | 99 in 100 within 14.51 ms, every key in one frame | 99 in 100 within 25.5 to 29.6 ms over three runs, every key in one frame; the median 21.3 to 22.5 ms, of which drawing on the graphics card and presenting 19.3 to 20.4 ms | 99 in 100 within 8.97 to 12.04 ms over three runs, every key in one frame; the median 7.78 to 8.18 ms, of which drawing on the graphics card and presenting 5.48 to 5.78 ms | 99 in 100 within 10.00 to 10.78 ms over three runs, every key in one frame, and with the toolbar shown 13.69 to 16.22 ms; the budget tightened from 36 to 20 ms | 99 in 100 within 14.00, 9.62 and 11.09 ms over three runs, every key in one frame, and with the toolbar shown 14.38, 14.78 and 13.60 ms |
| Scrolling fast through 200 notes: the wheel turned about 240 clicks a second, three body lines each, 78 px at 17 px and 60 px at 13 px, from the end of the large generated library to its start, through all 240 of its notes, counting frames whose app part, drawing and presenting take over 16.7 ms | `SCROLLING_SLOW_FRAMES` | 0.28 to 0.43 in 100 over five runs of about 22,500 frames each, with kinds and formats drawn; 0.04 to 0.23 in 100 from the skeleton | 0.00 in 100, in 15,691 frames, reading ahead without waiting (ticket #77); 1.37 in 100 in 15,126 frames before it | 3.94 to 7.96 in 100 over three runs of 5,360 to 5,536 frames, which the compositor paces at 60 Hz; the median frame 8.0 to 8.3 ms | 1.05 to 1.22 in 100 over three runs of 6,292 to 6,463 frames; the median frame 4.6 to 5.6 ms | 2.62 to 3.65 in 100 over three runs in each note order, of 6,286 to 6,555 frames; the budget tightened from 12 to 5 in 100 | 2.73 to 3.33 in 100 over three runs in each note order, of 7,247 to 7,351 frames |
| Drift while scrolling: every block drawn in two frames one after the other, while scrolling fast through 200 notes | `SCROLLING_DRIFT_PIXELS` | 0 pixels in every one of 112,271 frames over five runs | 0 pixels in every one of 15,691 frames | 0 pixels in every frame of three runs | 0 pixels in every frame of three runs | 0 pixels in every frame of three runs in each note order | 0 pixels in every frame of three runs in each note order |
| Paper in place of blocks while scrolling fast: frames of the scrolling run that drew paper where blocks belong that storage had not sent yet or that were not laid out yet | `SCROLLING_PAPER_FRAMES` | not measured at 17 px | 0 frames in each of three runs of about 15,700 | 0 frames in each of three runs | 0 frames in each of three runs | 0 frames in each of three runs in each note order | 0 frames in each of three runs in each note order |
| The app's part of a frame while scrolling fast: the longest of the scrolling run, taking in replies, laying out at most a frame's amount of blocks and drawing the display list | `SCROLLING_APP_PART_MILLISECONDS` | not measured at 17 px | 7.2 to 7.4 ms over three runs | 14.0 to 17.7 ms over three runs | 18.1 to 21.4 ms over three runs | 18.7 to 22.9 ms over three runs in each note order; the budget stays at 24 ms, which a fifth above 22.9 would raise | 20.2 to 23.5 ms in eight of the nine, three runs in each note order, and **over the budget** in one, 24.2 ms in the created order; taken again, 21.0 to 22.4 ms. The budget raised from 24 to 26 ms on the owner's word (#307): 24 was less than a fifth above the slowest run the layers' branch set it from, 21.5 ms, and was missed at 25.0 ms in #314's run there and at 24.2 in #343's, the one named here. On `main` since, 18.1 to 20.2 ms, and 36.4 ms in one scroll of the same code before it merged, **over the budget** and unexplained ("What helps without frame layers", below) |
| The strip's pan: each frame's drawing, the main thread and the graphics card together, while the strip pans to each sidebar and back over the large generated library, drawn off the screen at an iPhone's size by `measure-strip-pan`, 1,000 frames | `STRIP_PAN` | none | none | none | none | none | On 26 December 2026, 95 in 100 within 5.80, 5.05 and 4.64 ms over three runs, the median 2.41 to 2.50 ms and the slowest frame 6.42 ms; at a steady clock 4.21, 4.23 and 4.21 ms, from which the budget, 6 ms, was set ("At a steady clock"); with the settle of #946, 4.10, 4.16 and 4.17 ms over three runs of five passes in place of four, since a settle takes fewer frames now, to keep about 1,000 |
| Cold open on Linux, the first launch after an install: the median of 5, with the program's kept pipelines and the driver's shader cache emptied, from process start to the first presented frame | `COLD_OPEN_AFTER_INSTALL_MILLISECONDS` | not measured on the processor, which compiles nothing | not measured | 282.3 to 291.6 ms over three runs; compiling the shaders 156 ms of it | 300.8 to 309.5 ms over three runs; compiling the shaders 178 to 180 ms of it | 141.3 to 175.3 ms over three runs in each note order, and 164.8 to 181.3 ms in `first-use`; the budget tightened from 350 to 240 ms | 107.2 to 140.8 ms over three runs in each note order, and 120.7 to 143.4 ms in `first-use` |
| Cold open on Linux, the first launch on a library file: the median of 10, from process start to the first presented frame | `COLD_OPEN_FIRST_LAUNCH_MILLISECONDS` | 53.8 ms with kinds and formats drawn; 49.2 to 50.0 ms over four runs from the skeleton | 57.2 to 57.6 ms over three runs; one earlier run measured 74.5 ms, its launches from 53.4 to 117.3 ms | 115.5 to 118.6 ms over three runs | 119.0 to 120.4 ms over three runs | 106.6 to 123.1 ms over three runs in each note order; the budget stays at 150 ms, a fifth above the slowest | 91.0 to 122.9 ms over three runs in each note order |
| Cold open on Linux, a later launch: the median of 10, from process start to the first presented frame | `COLD_OPEN_LATER_LAUNCH_MILLISECONDS` | 41.4 ms with kinds and formats drawn; 35.8 to 37.6 ms over four runs from the skeleton | 46.8 ms | 116.7 to 118.9 ms over three runs; the shaders 10 ms from the kept pipelines | 118.0 to 122.9 ms over three runs | 93.2 to 121.3 ms over three runs in each note order; the budget stays at 150 ms | 93.3 to 118.9 ms over three runs in each note order |
| Cold open on Linux after a reboot, with the page cache dropped: the median of 5 | `COLD_OPEN_AFTER_REBOOT_MILLISECONDS` | 65.0 ms with kinds and formats drawn; 56.1 to 56.5 ms over four runs from the skeleton | 68.8 ms | 192.3 to 194.7 ms over three runs | 192.5 to 197.8 ms over three runs | 183.4 to 190.8 ms over three runs in each note order; the budget stays at 240 ms | 171.2 to 176.3 ms over three runs in each note order |
| Reading one screen of blocks from storage: 36 blocks at 17 px and 46 at 13 px on the storage thread, from sending the request to taking in its reply, over every screen of the large generated library on a first and a later launch | `READING` | 95 in 100 within 1.33 ms with kinds and formats drawn; 1.0 to 2.8 ms over eight runs from the skeleton, the slowest read 4.9 ms | 95 in 100 within 1.44 ms, reading 46 blocks a screen; the slowest read 4.85 ms; 2.32 ms in an earlier run | 95 in 100 within 1.65 to 3.33 ms over three runs; it draws nothing | 95 in 100 within 1.57 to 3.74 ms over three runs; it draws nothing | 95 in 100 within 0.85 to 0.92 ms over three runs; it draws nothing | 95 in 100 within 0.86, 0.96 and 1.01 ms over three runs |
| Saving 3 unsaved blocks: the anchor's block of the 8,200-block note and the two after it, with the viewport anchor, from asking `notebook-library` for the save to taking in its answer, as the app waits for it on the interface thread, 100 saves | `SAVING` | 95 in 100 within 1.25 to 1.36 ms over five runs; the slowest 4.8 ms, the first save of a run | 95 in 100 within 1.32 ms; the slowest 4.54 ms, the first save | 95 in 100 within 1.27 to 1.31 ms over three runs; it draws nothing | 95 in 100 within 1.26 to 1.42 ms over three runs; it draws nothing | **Over the budget**: 95 in 100 within 3.31 to 3.40 ms over three runs, the first save 6.78 to 9.14 ms; it draws nothing, and is reported to the owner on #295 | **Over the budget**: 95 in 100 within 3.58, 3.33 and 3.65 ms over three runs, the median 2.03 to 2.23 ms, the first save 9.07 to 9.34 ms; over in six of nine later runs, 2.75 to 3.67 ms (#673); within it in six runs since #919, 2.23, 2.29, 2.30, 2.07, 2.03 and 2.01 ms ("What made a save slower", below) |
| Writing a remote change of one slice: one `ApplyRemoteChange` of as many changed blocks of the 8,200-block note as a slice holds, with the sync engine's receipt and every trigger of the library file, from sending the request to the storage thread to taking in its reply, 100 changes (`measure-slice-writing`; `docs/design/sync.md`, "Applying a slice") | `SLICE_WRITING` | At the slice size of 16, with the storage changes of #215: 95 in 100 within 2.07 to 4.75 ms over six runs under the quiet lease, and 2.65 to 3.97 ms in four of six runs on a loaded machine; the other two missed it, at 21.95 ms (before the storage thread waited 50 ms to count itself idle) and 98.72 ms (with a load average of 20 on 12 threads) (`docs/design/storage.md`, "What sync will need"; `docs/not-yet.md`); it draws nothing | not measured | not measured | not measured | 95 in 100 within 5.44 to 5.60 ms over three runs; it draws nothing | 95 in 100 within 5.22, 5.50 and 5.39 ms over three runs |
| The work for one keystroke while a pull is applied: a letter typed every 50 ms into block 4,100 of the 8,200-block note, with the frame after it, the app's part on the test host, while its sync engine, on a thread of its own, joins another device's library of 20,152 records and pulls and applies it, until the engine's round ends (`measure-saving-while-pulling`; `docs/design/sync.md`, "Applying a slice") | `TYPING_WHILE_PULLING` | 95 in 100 within 2.02, 2.28 and 2.53 ms over three runs of 153 to 158 letters under the quiet lease, the median 1.26 to 1.58 ms; it presents nothing | not measured | not measured | not measured | 95 in 100 within 2.07 to 2.10 ms over three runs; it presents nothing | 95 in 100 within 2.31, 2.78 and 2.42 ms over three runs |
| Saving while a pull is applied: the save that comes due after every 4 letters of that typing, from the host's tick that makes it to its answer, while the engine's part work and the remote changes share the storage thread with it | `SAVING_WHILE_PULLING` | **Not held**: 95 in 100 within 42.75, 8.27 and 36.36 ms over three runs of 38 or 39 saves, the median 3.55 to 3.77 ms. A save waits for the piece of the engine's part work under way, about 2 ms at the median for a read for a merge or of the change queue, and the slowest pieces take 40 to 53 ms (`docs/not-yet.md`); it presents nothing | not measured | not measured | not measured | **Not held**: 95 in 100 within 4.46, 16.21 and 26.77 ms over three runs; it presents nothing | **Not held**: 95 in 100 within 12.11, 4.93 and 6.41 ms over three runs |
| Taking in the sync engine's messages while a pull is applied: each wake of that run that finds messages from the engine, taking them in, which writes each remote change on the storage thread and waits for it, lays it out, and the frame after it: one slice's write, 8 ms, and 2 ms for the interface thread | `TAKING_IN_WHILE_PULLING` | 95 in 100 within 1.90, 2.07 and 2.28 ms over three runs of about 1,175 wakes, the slowest 22.4 to 24.1 ms; it presents nothing | not measured | not measured | not measured | 95 in 100 within 1.83 to 1.94 ms over three runs; it presents nothing | 95 in 100 within 2.23, 2.19 and 2.33 ms over three runs |
| Scrolling the note list: the wheel turned over the note list of the large generated library one row at a time from its end to its start, 226 rows, in a 1200 by 900 window with the notes sidebar open, each turn and the frame after it, the app's part on the test host (`measure-note-list`, ticket #127) | `NOTE_LIST_SCROLLING` | 99 in 100 within 0.68 to 0.96 ms over three runs, the median 0.53 to 0.55 ms; it presents nothing | not measured | not measured | not measured | 99 in 100 within 0.60 to 0.85 ms over three runs; it presents nothing | 99 in 100 within 0.92, 0.91 and 0.91 ms over three runs |
| Going to a note from the note list: a press and release on a row of the large generated library's note list every four rows down it, 60 presses, each with the read of the note's first screen it waits for and the frame after it, the app's part on the test host (`measure-note-list`, ticket #127) | `GOING_TO_A_NOTE` | 95 in 100 within 7.85 to 9.03 ms over three runs, the median 4.24 to 4.33 ms, the slowest 16.9 ms; it presents nothing | not measured | not measured | not measured | 95 in 100 within 8.12 to 9.97 ms over three runs; it presents nothing | 95 in 100 within 9.39, 8.79 and 10.76 ms over three runs |
| Switching notebooks: a press on the other notebook in the notebook switcher's menu, between the large generated library's notebook and the small one written beside it, 40 times, each with the save and the read of the other notebook's first screen it waits for and the frame after it, the app's part on the test host (`measure-notebook-switching`, ticket #129) | `SWITCHING_NOTEBOOKS` | 95 in 100 within 20.20 to 36.35 ms over three runs, the median 13.58 to 16.72 ms, the slowest 39.6 ms: about 7 ms into the small notebook and 16 to 34 ms into the large one; it presents nothing | not measured | not measured | not measured | 95 in 100 within 22.36 to 44.41 ms over seven runs, the median 19.4 to 21.4 ms: about 7 ms into the small notebook and 20 ms into the large one, with some switches 14 to 27 ms slower at random, the same in `main` before Skia at one sitting (20.24 to 42.40 ms); it presents nothing. #301's 1.17 to 1.34 ms timed no switch: since the note order menu came (#131) the first menu button was its button, so the program changed the note order 40 times; it now presses the notebook switcher and fails when a switch does not land. The budget is 55 ms, about a quarter above the slowest, 44.41 ms | 95 in 100 within 21.73, 20.74 and 43.76 ms over three runs |
| Changing a setting the notes are laid out at: in the settings pane, over the large generated library in a 1200 by 900 window, the font and the weight each chosen 20 times and the sliders of the line height, the text width, the paragraph spacing, the first line indent and the list item spacing each dragged 20 times between a quarter and three quarters of their way, each change with the frame that lays the notes out at it, the app's part on the test host (`measure-layout-settings`, tickets #201 and #202) | `CHANGING_A_LAYOUT_SETTING` | not measured | not measured | not measured | not measured | not measured | On 24 December 2026, over three runs, 95 in 100 within: the weight 7.50, 12.70 and 20.54 ms; the line height 6.50, 11.34 and 12.90 ms; the text width 7.64, 8.77 and 8.27 ms; the paragraph spacing 7.29, 6.95 and 9.91 ms; the first line indent 7.29, 7.29 and 7.19 ms; the list item spacing 7.06, 11.63 and 7.30 ms. The medians are 5.78 to 7.59 ms and the slowest change took 21.12 ms. The budget holds each setting on its own, and is about a fifth above the slowest, 20.54 ms. The font, added by #202 the same day, 8.27 ms in one run, its median 7.07 ms |
| Dragging a slider in the settings pane's sheet: a finger drags the line height 20 times between a quarter and three quarters of its way in the settings pane of an iPhone, 390 by 844, over the large generated library, each move with the frame that lays out the notes over the platform sheet at it, the app's part on the test host (`measure-layout-settings`, #710, #973) | `DRAGGING_A_SLIDER_IN_THE_SHEET` | not measured | not measured | not measured | not measured | not measured | Until #973 a sample of notes, the appearance preview, was laid out and drawn too, and the budget was called Dragging a slider over the appearance preview. On 25 December 2026, over three runs with other work on the machine, 95 in 100 within 5.97, 4.91 and 4.07 ms; the medians 3.15, 3.15 and 3.18 ms, and the slowest move 7.97 ms. The budget was 8 ms, about a third above the slowest. With the processor kept busy between the moves (#319), 2.88, 2.91 and 2.76 ms over three runs on the branch `phase-3.3-frame-layers`, and the budget tightened to 4 ms; one run on `main` took 2.77 ms ("What helps without frame layers", below). In the sheet, on 28 December 2026 with other work on the machine, 2.58 ms, the median 2.52 and the slowest move 3.55 ms, and the budget stays. The margin dragged in the same way (#1103), in place of the line height and by a change of the program made for the runs alone, on 29 December 2026 under the quiet lease: 2.95, 2.94 and 2.89 ms over three runs, the medians 2.70 to 2.83 and the slowest move 3.66 ms, beside 2.53, 2.59 and 2.56 ms for the line height |
| Searching: each letter typed into the notes sidebar's search field, to the frame that shows the answer to its search, typing `rendezvous`, `a`, `the`, `garden kept` and `resume` a letter at a time four times over in the large generated library, 124 letters, with the search on the storage thread, which the app does not wait for, and the frames drawn while it is out, on the test host (`measure-search`, ticket #136) | `SEARCHING` | 95 in 100 within 25.40 to 34.64 ms over three runs, the median 14.25 to 14.69 ms, the slowest 53.1 ms; it presents nothing | not measured | not measured | not measured | 95 in 100 within 21.83 to 23.58 ms over three runs; it presents nothing | 95 in 100 within 22.89, 23.19 and 27.49 ms over three runs |
| Opening and closing a sidebar: Ctrl+2 and Ctrl+1 opening and closing the info sidebar and the notes sidebar over the large generated library in a 1200 by 900 window, 20 times each, each frame while a sidebar slides, 2,800 frames, the app's part on the test host (`measure-sidebars`, the Phase 2 review) | `SIDEBARS` | 99 in 100 within 0.37 to 0.39 ms over three runs, the median 0.14 ms, the slowest 5.5 to 8.4 ms; it presents nothing | not measured | not measured | not measured | 99 in 100 within 0.34 to 0.36 ms over three runs; it presents nothing | 99 in 100 within 0.92, 1.04 and 1.03 ms over three runs, the median 0.14 ms |
| A frame with one animation running: the kit's animation page of the test app in a 400 by 360 app area, "Spring" pressed 40 times, each moving its box 200 pixels on the theme's spring until it rests, each frame of it, 1,760 frames at #345, the app's part on the test host (`measure-animation`, ticket #345) | `ANIMATION_FRAME` | not measured | not measured | not measured | not measured | 99 in 100 within 0.018, 0.032 and 0.033 ms over three runs on 5 December 2026 under the quiet lease, the median 0.010 ms, the slowest 0.049 to 0.133 ms; it presents nothing, and the budget, 0.05 ms, is half above the slowest run | Before ticket #675, **over the budget**: 99 in 100 within 0.094, 0.100 and 0.114 ms over three runs, of 1,720 frames, the median 0.021 to 0.024 ms. After it, 99 in 100 within 0.013 to 0.052 ms over thirteen runs, two of them over the budget, 0.051 and 0.052 ms, the median 0.005 to 0.006 ms, or 0.010 to 0.019 ms in a run that starts slow; 99 in 100 within 0.049 ms in #343's closing run ("A frame with one animation running within its budget again", below) |
| No stutter on a first use on Linux: the slowest frame after the first of 5 first launches after an install, each opening, scrolling with the wheel, typing and opening each sidebar (`first-use`, ticket #301) | `FIRST_USE_SLOWEST_FRAME_MILLISECONDS` | not measured | not measured | not measured | not measured | Not held by #301: 33.5, 45.1 and 36.5 ms over three runs, the notes sidebar's first opening; held since #497, with the app's views warmed up: 22.8, 25.7 and 24.2 ms over three runs; the budget is two refreshes, 33.3 ms | 27.8, 30.0 and 28.9 ms over three runs |
| No stutter on a later launch on Linux: the slowest frame after the first of 5 later launches, each opening, scrolling with the wheel, typing and opening each sidebar, with the caches the launch after an install filled (`first-use`, #497) | `FIRST_USE_LATER_LAUNCH_SLOWEST_FRAME_MILLISECONDS` | not measured | not measured | not measured | not measured | 23.0, 20.7 and 23.7 ms over three runs with the warm-up; 20 to 26 ms in every arrangement by #301; the budget is two refreshes, 33.3 ms | 28.2, 32.2 and 26.7 ms over three runs |
| A frame in which nothing changed: the large generated library in a 1200 by 900 window with both sidebars open, at rest, each frame drawn that the app did not ask for, with no time passing so that the caret does not blink, 1,000 frames after 1,000 not timed, the app's part on the test host (`measure-unchanged-frames`, ticket #343) | `UNCHANGED_FRAME` | not measured | not measured | not measured | not measured | not measured | 99 in 100 within 0.103, 0.137 and 0.099 ms over three runs, the median 0.082 to 0.083 ms, the slowest 0.127 to 0.172 ms; it presents nothing, and the budget, 0.18 ms, is about a third above the slowest run |

- The provisional budget for a cold open was 150 ms for every launch. A first launch is slower than a later one
  because its launch read adds the library file's text layout environment, which writes to the file and waits for
  the disk.
- The provisional budget for scrolling was at most 1 frame in 100 over 16.7 ms. The runs vary about fivefold, from
  0.04 to 0.23 in 100, because each slow frame was then a frame that waited for storage, so the
  measured budget was 0.5 in 100, about twice the slowest run, until ticket #79 set it to 12 in 100 for the graphics
  card (the last bullet).
- The provisional budget for reading one screen was 3 ms for every read. The measured budget lets 5 reads in 100
  go over it: a read is a fraction of a millisecond of work, but on a first launch, after the launch read has written to the
  file, the slowest of the 1,106 reads in a run reaches 4.9 ms, and one slow read in a thousand would otherwise fail the check
  on noise.
- The provisional budget for one keystroke was 95 in 100 within 4 ms. The measured 3 ms leaves almost twice the
  slowest run. Nearly all of it is handling the key, which edits the block and lays it out again; the frame's app
  part only places and draws, about 0.1 ms.
- The provisional budget for a key press to its frame was the next screen refresh. Xvfb has no refresh to wait for,
  so the budget stood for one at 60 Hz with 16.7 ms until ticket #79 set it to 36 ms for the graphics card (the
  last bullet), and it asks that each key is presented in one frame: the frame drawn after a key holds the edit and
  the caret together, so a key in one frame never shows its glyph without its caret. A key's own frame is the first
  presented after it whose work started after the key arrived, since the app handles a key and draws on one thread;
  the key is in one frame when no frame drawn before it was presented first. The time to its frame is to its own
  frame, and frames after it belong to other animations, such as the chrome fading as typing hides it (#138), so
  they are not counted against the key. It lets 1 key in 100 over the
  budget, because drawing and presenting are most of the time and a frame the platform is slow to take would
  otherwise fail the check on noise; on the processor the slowest of 1,000 keys took 15.0 ms.
- The provisional budget for saving was 5 ms. The measured budget is tighter for 95 saves in 100 and lets 5 in 100
  go over it, as reading does: a save is about a millisecond, but the first of a run, which finds the library file
  cold, reached 4.8 ms, and one slow save would otherwise fail the check on noise. It is measured by
  `measure-saving` through `notebook-library`, on the code the app runs when a save is due, and not in the real
  program, whose save shows only as part of a wake.
- Scrolling is slower with kinds and formats drawn, 0.28 to 0.43 frames in 100 against 0.04 to 0.23 from the
  skeleton, and still within its budget, though with less room than the budget was set to leave. Every slow frame was still one that read and laid out blocks while waiting
  for storage.
- Select All in the 8,200-block note has no budget. It takes 1.02 to 1.08 s from the key to its frame over five
  runs, nearly all of it in handling the key, which reads the whole note and lays out every block of it; a profile
  puts about three quarters of that in shaping and breaking the text into lines, and under 1 in 100 in SQLite
  (`docs/not-yet.md`).
- Two budgets failed at 13 px in one run, and neither was raised. Scrolling fast: every one of the 207 frames over
  16.7 ms was one of the 635 in which the app read and laid out a screen of blocks while waiting for storage, whose
  app part had a median of 7.3 ms. Since the app reads ahead of the scroll without waiting and lays out at most 16
  blocks in a frame (`docs/design/storage.md`, "Reading ahead of a scroll"), no frame of three runs went over
  16.7 ms, none drew paper in place of blocks, and the app's part of a frame took 7.4 ms at the longest. The budget
  for paper is 0 frames, since none of about 47,000 frames drew any; the budget for the app's part was 10 ms, a third
  above the slowest, until ticket #79 set it to 24 ms for the graphics card (the last bullet). Handing the input method its surrounding text and caret, which happens in about 9 frames in 10
  while scrolling, takes 0.02 ms a frame on average and 0.1 ms at most, so it costs nothing worth cutting. The cold
  open on a first launch: three runs measured 57.2 to 57.6 ms, so the one run at 74.5 ms carried a few slow launches
  and the budget holds.
- On the graphics card (ticket #79), what grew and why. A cold open waits for the graphics card: its device takes
  about 45 to 50 ms, the shaders 156 ms on a first launch after an install and 10 ms once the kept pipelines are
  found, and the first frame's drawing about 43 ms, most of it the kernel making the graphics memory ready, which
  every launch pays (`docs/research/renderer-cold-open.md`). A frame's drawing is mostly the processor's: building
  the old renderer's scene (ADR 0010) and preparing every glyph again, about 20 ms for a key's frame of a full screen of the large
  library, against about 6 ms for the processor renderer with its four worker threads, until ticket #120 kept
  drawn glyphs in the glyph atlas (the next bullet). Scrolling presents about 5,400 frames where Xvfb took about 15,700, since the
  compositor paces them at 60 Hz; fewer frames each take in more, so the app's part of the longest grew from 7.4 to
  14 to 18 ms. The owner accepted slower numbers on this machine (ADR 0010), and the budgets record them.
- With the glyph atlas (ticket #120), what changed and why. Both targets keep each drawn glyph in the old renderer's glyph atlas
  and draw it from there in later frames, instead of turning its outline into strips for every frame. A key's frame
  draws in about 6 ms where it took 20, and a frame of fast scrolling in about 4 where it took 7. The cold open is
  unchanged: the first frame's glyphs are all new to the atlas, and the shaders' feature it needs was already on for
  emoji. The budgets stay as ticket #79 set them, because the Mac and the iPhone, which share them, have not been
  measured with the atlas. The app's own part grew in every run with the atlas, though it does not touch it: the
  edit by about 0.4 ms for 95 keys in 100, and the longest app part while scrolling to 18 to 21 ms
  (`docs/research/key-to-glass.md`, "Linux, with the glyph atlas").
- With the info sidebar open (ticket #128). Since then the scrolling measurement opens the info sidebar with
  Ctrl+2 before the wheel turns, so every frame also places and draws a header of dates beside each note in view.
  On 22 November 2026, with other work on the machine, one run of 6,144 frames had 1.97 in 100 over 16.7 ms, the
  median frame 5.8 ms and the app's part 18.7 ms at the longest; a run the same hour with the key arriving after the
  wheel had started had 1.04 in 100. Every budget holds.
- With the note list on the kit's views (ticket #334), on 6 December 2026, each against `phase-3.2-component-kit` at
  one sitting. The first build laid out every row's lines each time the rows were given, where the kit's list had laid
  out only the rows that show, and the list's views, made again each time the sidebar opens, laid them out again:
  searching took 95 in 100 within 64.45 to 65.06 ms over three runs against the base's 22.43, switching notebooks
  91.03 to 107.96 ms against 32.46, opening and closing a sidebar 5.77 ms against 0.33, scrolling the note list 2.23
  to 2.32 ms against 0.79 and going to a note 16.70 to 21.79 ms against 8.60. A row now lays out its lines the first
  time it shows and keeps them while it stays the same, and the app gives the views the rows only when they changed.
  Then every budget holds: searching 22.65 to 23.76 ms, switching notebooks 16.27 to 38.36 ms, opening and closing a
  sidebar 0.97 to 1.47 ms, scrolling the note list 0.94 to 1.33 ms and going to a note 10.47 to 11.78 ms, the median
  5.07 ms against the base's 4.34. Going to a note is within a twelfth of its budget, and the sidebars still take three
  times the base, which work through the views each frame costs; neither is raised.
- With the notes sidebar's search a worker value and its search field the kit's text field (ticket #334), on 6
  December 2026, three runs each at one sitting, while another worktree built: scrolling the note list 0.93 to 1.16
  ms against its 2, going to a note 11.10 to 11.67 ms against its 12, switching notebooks 22.14 to 39.86 ms against
  its 55, and searching 36.17 to 37.30 ms against its 50. Every budget holds. Searching took 22.65 to 23.76 ms before
  the search was a worker value. The rise was not the load: the kit's app took in a worker's answer sent while an
  action ran only at the next wake, so the found notes reached the note list a wake late. With the answer taken in
  after the actions and before the stamp, three runs at one sitting under the quiet lease, at a load average of 3 to
  15 from work outside `livetree`, searched in 23.36 to 23.78 ms, the median 10.32 to 10.98 ms, as before.
- With the sidebars' views in the kit's side panels and the strip's in its panes (ticket #336), on 7 December 2026,
  three runs of `speed-sidebars` at one sitting: opening and closing a sidebar took 99 frames in 100 within 1.04, 0.98
  and 1.02 ms against its 2, the median 0.34 to 0.35 ms and the slowest 1.45 to 1.62 ms, against 0.97 to 1.47 ms for
  99 in 100 with the note list on the kit's views (#334). The budget holds. Each frame of a slide now draws none of
  the sidebar's views again; the frame that first shows it draws them all.
- With the toolbar drawn by the kit's views in an animation view (ticket #337), on 7 December 2026, three runs of
  `speed-toolbar` at one sitting: a key press to its frame with the toolbar shown took 99 in 100 within 14.33, 13.36
  and 14.68 ms against its 20, and the toolbar added 0.47 to 0.53 ms at the median to the app's part of a key's frame
  and 0.94 to 1.00 ms from the key to its frame. The budget holds.
- With the notebook view a leaf of the view tree (ticket #340), on 7 December 2026, with the leaf in the strip's
  middle pane and holding the notebook's text input document, three runs each at one sitting, beside the base,
  `phase-3.2-component-kit`, built in a worktree of its own. Typing: the work for one keystroke took 95 in 100 within
  4.81, 4.87 and 4.68 ms at a load average of 2 to 6, and 4.80, 4.86 and 4.93 ms at a load average under 1, against
  the base's 4.53, 5.24 and 4.60 ms and then 4.69, 5.46 and 4.73 ms in the same hour, so the branch and its base are
  both over the budget of 3 ms by the same amount, on a quiet machine too: the work for a keystroke has grown since
  Skia measured 2.49 to 2.80 ms, before this ticket, and the leaf is not the cause. A key press to its frame took 99
  in 100 within 11.68, 11.32 and 11.82 ms, then 11.78, 11.66 and 12.05 ms, against its 20, every key in one frame.
  Scrolling fast through 200 notes, three runs in each note order: in the written order 2.86, 2.18 and 2.94 frames in
  100 over 16.7 ms within 5, the app's part at most 25.5, 22.1 and 21.2 ms against 24; in the created order 2.01,
  2.04 and 2.51 in 100, at most 22.7, 19.4 and 19.5 ms; in the edited order 2.76, 2.64 and 2.89 in 100, at most 23.9,
  21.1 and 22.5 ms. The first run, at a load average of 4 to 6, had one frame whose app part took 25.5 ms, over the
  budget; the two after it, at a load average under 3, held it, and a fourth, on the head that moves the leaf's
  document by the scroller's fraction too, took 2.21, 2.46 and 2.46 frames in 100, the app's part at most 22.0, 21.1
  and 22.2 ms, holding it in every order. Drift was 0 pixels and paper in place of blocks 0 frames in every run. The
  budget for the work of a keystroke is not raised: it goes to the owner with the phase, since Linux's budgets were
  to be set again with frame layers, which stay out of the app (ADR 0023), and a keystroke's cost is #413's.
- With a typed key's frame timed part by part (tickets #547, #548, #549 and #543), on 8 December 2026: three runs
  of `livetree task speed-typing` at one sitting on `phase-3.2-component-kit` with all three slices in, the build
  switch `part-timing` on, under the quiet lease, at a load average of 6.3 to 9.7 from work outside `livetree`.
  Each part and what no part holds is in "The parts of a typed key", below.
- With the kit's frame parts (ticket #555) and the Linux host's parts (#556) timed too, on 8 December 2026: three
  runs of `livetree task speed-typing` at one sitting by ticket #558, under the quiet lease, at a load average of 3.0
  to 7.2 from work outside `livetree`. The frame's app part is now in parts but for 0.03 ms; 1.4 to 1.5 ms of
  handling a typed key is still in no part, likely the edit itself in the host's `type_over_selection`. This is in
  "Where a typed key's work outside the parts goes", below.
- The time limit on a derived value's own time, 4 ms in a debug build (ticket #334, 6 December 2026): over every
  script on the test host, in the test profile, which leaves the workspace's crates unoptimised and builds the
  libraries they use at `opt-level = 2` (`[profile.dev.package."*"]` in `Cargo.toml`), timed on the wall clock with the scripts' fixed clock set aside, 310 runs took over 50 µs,
  the slowest 1.29 ms, laying out text in the kit, then 0.57 ms for the name field, the 99th in 100 0.57 ms; on the
  notes sidebar the slowest was 0.13 ms, its note order's view, and each note row's values under 0.09 ms. The limit
  stays at 4 ms, about three times the slowest.
- What the measurements leave out is in `docs/not-yet.md`: X11 on the graphics card, the Mac's scrolling and
  reading, a real reboot and screens beyond 1200 × 900.
- The time to a key's frame on Linux is drawing, not waiting for a refresh (`docs/research/key-to-glass.md`, 22
  November 2026): nothing waits between handling the key and drawing, the present takes 0.17 ms, and building
  the old renderer's scene from the display list on the processor takes 18.5 ms of the 20; the graphics card then needs 2.7
  ms. A key's frame could not reach the refresh after the key until building the scene was several times faster.
  Since ticket #120 it draws in about 6 ms, so it can; which refresh it reaches is not measured.

### The parts of a typed key

Measured on 8 December 2026 by ticket #543, three runs of `livetree task speed-typing` at one sitting under the
quiet lease, on `phase-3.2-component-kit` with the part timing of #547, #548 and #549 in and its build switch
`part-timing` on, at a load average of 6.3 to 9.7 from work outside `livetree`. In each run 200 keys were typed and
200 had timed parts, each presented in one frame, with 2 stamps per key at the median and for 95 in 100. The work for
one keystroke took 95 in 100 within 4.72, 4.94 and 4.93 ms, over its budget of 3 ms as measured in #340, the median 4.23,
4.21 and 4.28 ms, and a key press to its frame 99 in 100 within 13.27, 12.59 and 11.18 ms against its 20.

Each run's two tables as printed, the key times and the parts, with the lines printed under them:

Run 1, at a load average of 9.38 before it and 6.89 after:

| Milliseconds | Median | 95 in 100 within | 99 in 100 within | Slowest |
|---|---|---|---|---|
| Handling the key: the edit | 2.25 | 2.57 | 3.00 | 3.46 |
| The frame's app part: layout and display list | 1.95 | 2.35 | 2.76 | 2.82 |
| The work for one keystroke | 4.23 | 4.72 | 5.57 | 5.86 |
| Drawing on the graphics card and presenting | 4.16 | 6.16 | 6.91 | 9.22 |
| A key press to its frame | 8.51 | 10.89 | 13.27 | 15.68 |

| Parts of a typed key, milliseconds | Median | 95 in 100 within |
|---|---|---|
| apply_key | 0.574 | 0.641 |
| stamp_values inside apply_key | 0.079 | 0.104 |
| draw_notebook_view_when_due inside stamp_values inside apply_key | 0.001 | 0.001 |
| stamp_values | 0.250 | 0.339 |
| draw_notebook_view_when_due inside stamp_values | 0.187 | 0.245 |
| layout | 0.274 | 0.385 |
| view_tree_update inside layout | 0.034 | 0.050 |
| display_list | 0.305 | 0.443 |

Each is the sum of a part's runs for one key, or 0 when it did not run, and holds the parts inside it; the parts of a frame after its last apply_key go to that key. Keys with timed parts: 200. Stamps per key: median 2.0, 95 in 100 within 2

Keys: 200, of which 200 were presented in one frame each

Run 2, at a load average of 6.89 before it and 9.68 after:

| Milliseconds | Median | 95 in 100 within | 99 in 100 within | Slowest |
|---|---|---|---|---|
| Handling the key: the edit | 2.21 | 2.53 | 2.94 | 3.55 |
| The frame's app part: layout and display list | 1.99 | 2.36 | 2.83 | 2.92 |
| The work for one keystroke | 4.21 | 4.94 | 5.36 | 6.19 |
| Drawing on the graphics card and presenting | 4.15 | 5.55 | 6.58 | 8.16 |
| A key press to its frame | 8.43 | 9.99 | 12.59 | 17.56 |

| Parts of a typed key, milliseconds | Median | 95 in 100 within |
|---|---|---|
| apply_key | 0.574 | 0.661 |
| stamp_values inside apply_key | 0.080 | 0.109 |
| draw_notebook_view_when_due inside stamp_values inside apply_key | 0.001 | 0.001 |
| stamp_values | 0.253 | 0.357 |
| draw_notebook_view_when_due inside stamp_values | 0.190 | 0.274 |
| layout | 0.270 | 0.375 |
| view_tree_update inside layout | 0.035 | 0.051 |
| display_list | 0.300 | 0.418 |

Each is the sum of a part's runs for one key, or 0 when it did not run, and holds the parts inside it; the parts of a frame after its last apply_key go to that key. Keys with timed parts: 200. Stamps per key: median 2.0, 95 in 100 within 2

Keys: 200, of which 200 were presented in one frame each

Run 3, at a load average of 9.68 before it and 6.31 after:

| Milliseconds | Median | 95 in 100 within | 99 in 100 within | Slowest |
|---|---|---|---|---|
| Handling the key: the edit | 2.30 | 2.63 | 2.96 | 3.13 |
| The frame's app part: layout and display list | 1.96 | 2.49 | 2.71 | 2.89 |
| The work for one keystroke | 4.28 | 4.93 | 5.29 | 5.76 |
| Drawing on the graphics card and presenting | 4.14 | 5.88 | 6.60 | 10.62 |
| A key press to its frame | 8.52 | 10.47 | 11.18 | 14.92 |

| Parts of a typed key, milliseconds | Median | 95 in 100 within |
|---|---|---|
| apply_key | 0.582 | 0.707 |
| stamp_values inside apply_key | 0.081 | 0.117 |
| draw_notebook_view_when_due inside stamp_values inside apply_key | 0.001 | 0.001 |
| stamp_values | 0.251 | 0.355 |
| draw_notebook_view_when_due inside stamp_values | 0.187 | 0.271 |
| layout | 0.281 | 0.395 |
| view_tree_update inside layout | 0.034 | 0.055 |
| display_list | 0.299 | 0.415 |

Each is the sum of a part's runs for one key, or 0 when it did not run, and holds the parts inside it; the parts of a frame after its last apply_key go to that key. Keys with timed parts: 200. Stamps per key: median 2.0, 95 in 100 within 2

Keys: 200, of which 200 were presented in one frame each

- **How to read the drawing's rows.** `draw_notebook_view_when_due` is recorded for every stamp, drawn or not, and
  summed per key. Of a key's 2 stamps, the one inside `apply_key` has no drawing due and returns at once, 0.001 ms;
  the one after it, in the frame, draws the notebook view, 0.187 to 0.190 ms at the median, three quarters of that
  stamp's 0.250 to 0.253 ms.
- **What no part holds.** The four top rows, `apply_key`, `stamp_values`, `layout` and `display_list`, sum at their
  medians to 1.403, 1.397 and 1.413 ms, against the work for one keystroke's median of 4.23, 4.21 and 4.28 ms in
  each run's table of key times, the app's own work for the key, handling it and its frame's app part, which the
  parts divide: 2.83, 2.81 and 2.87 ms of a key's work is in no part, two thirds of it. Of that, 1.68, 1.64 and
  1.72 ms is in handling the key outside `apply_key` (its median 2.25, 2.21 and 2.30 ms against `apply_key`'s 0.574,
  0.574 and 0.582 ms), where on Linux the host drains the kit's requests and the typed text is taken; and 1.12, 1.17
  and 1.13 ms is in the frame's app part outside its stamp, layout and display list (its median 1.95, 1.99 and 1.96
  ms against their 0.829, 0.823 and 0.831 ms), which holds the rest of a stamp in `notebook-app` and the host's own
  work for the frame. Medians do not add, so these are near and not exact. What no part times is in the row "Timing
  the parts of a keystroke's frame" of `docs/not-yet.md`.
- **The Select All key.** The `apply_key` of over a second that #547's closing log held just before `select all
  stopped` is there in each run: the handling time shows it in runs 1 and 2, and `apply_key` in run 3. No quiet
  machine was to be had, so these runs were on a loaded machine, at the load average above, as #547's was;
  whether it is there on a quiet machine is not measured. It is the Select All key itself, whose handling took 1081.5,
  1129.5 and 1083.9 ms, at or a little above Select All's earlier cost in the 8,200-block note, 1.02 to 1.08 s from
  the key to its frame (above), which has no budget. Each run wrote over the last one's log, so only the third run's
  log was there to read: it shows the key as `apply_key_ms=1081.223` on frame 232's parts line, with the stamp
  inside it 0.029 ms, so that second is spent in handling the key, not in a stamp, layout or the display list. The
  report leaves it out as not typed.

### Where a typed key's work outside the parts goes

Measured on 8 December 2026 by ticket #558, three runs of `livetree task speed-typing` at one sitting under the quiet
lease, on `phase-3.2-component-kit` with the kit's parts of #555 and the Linux host's parts of #556 in, before #546's
timed views merged, and the build switch `part-timing` on, at a load average of 3.0 to 7.2: 3.02 before run 1 and 7.20
after, 6.79 before run 2 and 4.82 after, 4.82 before run 3 and 3.35 after. Run 1 built the program first, so the
7.20 after it may be partly its own build; the rest is work outside `livetree`. In each run 200 keys were typed and
200 had timed parts, each presented in one frame, with 2 stamps per key. The work for one keystroke took 95 in 100
within 5.29, 5.14 and 5.21 ms, the median 4.32, 4.26 and 4.19 ms, and a key press to its frame 99 in 100 within
12.16, 13.00 and 11.48 ms against its 20.

| Milliseconds, runs 1, 2 and 3 | Median | 95 in 100 within | 99 in 100 within | Slowest |
|---|---|---|---|---|
| Handling the key: the edit | 2.32, 2.25, 2.19 | 2.86, 2.71, 2.65 | 3.42, 3.26, 3.24 | 3.74, 3.55, 3.43 |
| The frame's app part: layout and display list | 2.01, 2.01, 1.93 | 2.62, 2.42, 2.65 | 2.87, 2.56, 2.91 | 3.02, 3.14, 3.15 |
| The work for one keystroke | 4.32, 4.26, 4.19 | 5.29, 5.14, 5.21 | 5.95, 5.58, 5.93 | 6.35, 6.69, 6.45 |
| Drawing on the graphics card and presenting | 4.13, 4.07, 4.06 | 6.15, 5.51, 5.61 | 6.82, 7.14, 6.36 | 8.98, 8.80, 6.99 |
| A key press to its frame | 8.57, 8.40, 8.31 | 11.35, 10.51, 10.63 | 12.16, 13.00, 11.48 | 13.91, 15.44, 12.86 |

#599 renamed two parts: `advance_wrapped_and_scrollers` is now `advance_leaves_and_scrollers`, and
`tell_wrapped_of_views_and_end_stale_focus_wait` is now `tell_views_followers_and_end_stale_focus_wait`; the measured
rows and the notes on them keep the names they were measured under.

Each part at the top of a key, and the parts inside the host's `take_app_requests`, as the reports printed them, in
the order they run; the new parts are those of #555 and #556, whose names in the coordinator's notes on #558,
`advance_animations`, `tell_wrapped_of_views` and `copy_last_frame`, are the code's `advance_wrapped_and_scrollers`,
`tell_wrapped_of_views_and_end_stale_focus_wait` and `keep_frame_copy` here, and #543's parts are here to read them
beside. The parts inside `apply_key` and `stamp_values`, #543's and #544's, are as in "The parts of a typed key" above
and "The values a stamp builds only to compare" below, and are left out here.

| Part of a typed key, milliseconds | New | Run 1 median | 95 in 100 | Run 2 median | 95 in 100 | Run 3 median | 95 in 100 |
|---|---|---|---|---|---|---|---|
| apply_key | | 0.587 | 0.721 | 0.571 | 0.673 | 0.569 | 0.663 |
| take_app_requests | #556 | 0.080 | 0.109 | 0.080 | 0.104 | 0.077 | 0.110 |
| drain_requests inside take_app_requests | #555 | 0.074 | 0.102 | 0.074 | 0.099 | 0.072 | 0.103 |
| written_text_input inside drain_requests inside take_app_requests | #555 | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 |
| pass_thread_wakes | #556 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| after_events | #556 | 0.141 | 0.186 | 0.145 | 0.187 | 0.138 | 0.181 |
| advance_wrapped_and_scrollers | #555 | 0.718 | 0.938 | 0.723 | 0.951 | 0.732 | 1.044 |
| stamp_values | | 0.256 | 0.362 | 0.257 | 0.341 | 0.246 | 0.353 |
| layout | | 0.287 | 0.427 | 0.278 | 0.394 | 0.269 | 0.421 |
| start_focus | #555 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| follow_text_input | #555 | 0.010 | 0.014 | 0.010 | 0.014 | 0.009 | 0.014 |
| tell_wrapped_of_views_and_end_stale_focus_wait | #555 | 0.093 | 0.144 | 0.091 | 0.138 | 0.090 | 0.139 |
| show_focus | #555 | 0.051 | 0.094 | 0.046 | 0.084 | 0.047 | 0.089 |
| display_list | | 0.308 | 0.436 | 0.305 | 0.414 | 0.297 | 0.436 |
| gather_drawn_again | #555 | 0.016 | 0.028 | 0.017 | 0.028 | 0.016 | 0.028 |
| check_frame | #555 | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 |
| want_frame_unless_still | #555 | 0.009 | 0.014 | 0.009 | 0.014 | 0.009 | 0.014 |
| keep_frame_copy | #555 | 0.119 | 0.190 | 0.125 | 0.167 | 0.122 | 0.184 |

Each is the sum of a part's runs for one key. A key's `take_app_requests` sums three: after the key's event is
passed, after the text typed over the selection when the app ignores the key (`type_over_selection`), the one that
holds `written_text_input`, and after the frame. `start_focus` and `pass_thread_wakes` ran but took under half a
microsecond. Two of #555's parts did not run while typing, and no log holds them: `text_input_changes`, which
`drain_requests` times only while one of the kit's controls holds text input, and the notebook view holds its own text
input (the tree's `leaf_holding_own_text_input`), so the kit's `text_input_control` stays empty; and
`hand_out_kept_frame`, which runs only when the model keeps the last frame, and each typed key's frame is drawn anew.

- **How no part's time was counted.** Medians do not add, so unlike #543's this is counted key by key, from each
  run's log (the speed report prints no such row, and was not changed): for each of the 200 keys, its handling time
  less the parts from its `apply_key` to its event's `after_events`, and its frame's app part less the parts after
  that, the frame's `take_app_requests` and `pass_thread_wakes` among them, since `WindowHost::frame` takes them
  inside the app part's time. Each run's log was kept before the next run wrote over it. From the frame log's lines,
  in order: a key's handling time is the `handled_ms` of its `key pressed` line, its frame's app part the `app_ms` of
  the `frame N presented` line before its parts line, and the key's parts are the top-level ones of a parts line with
  one `apply_key`, from it on (a name with no `/`); a handling over 50 ms, Select All's, is left out. The figures in
  the next two bullets are medians of these key-by-key differences, not differences of the table's medians, which sum
  for the frame to about 1.89, 1.89 and 1.87 ms against its 2.01, 2.01 and 1.93.
- **What no part holds.** In handling the key, 1.49, 1.48 and 1.41 ms at the median, 95 in 100 within 1.95, 1.89 and
  1.78 ms; in the frame's app part, 0.03 ms at the median, 95 in 100 within 0.04, 0.05 and 0.04 ms; in the work for
  one keystroke, 1.53, 1.51 and 1.44 ms at the median, and the median of each key's own share of its work 35.6, 35.4
  and 34.5 in 100 (95 in 100 of keys within 40, 40 and 39 in 100). That is more than the tenth this ticket aimed at.
- **Which parts hold #543's 2.8 ms.** Of the 1.1 ms of the frame's app part that #543 found outside its stamp, layout
  and display list, the kit's new frame parts now hold all but 0.03 ms: `advance_wrapped_and_scrollers` about 0.72 ms,
  `keep_frame_copy` about 0.12 ms, `tell_wrapped_of_views_and_end_stale_focus_wait` about 0.09 ms, `show_focus` about
  0.05 ms, the frame's `take_app_requests` 0.027, 0.028 and 0.027 ms at the median, counted key by key, and the smaller
  ones the rest. Of the 1.7 ms of handling outside `apply_key`, the host's parts hold only about 0.2 ms: `after_events`
  about 0.14 ms and the two `take_app_requests` of the key's handling 0.051, 0.050 and 0.050 ms, with
  `written_text_input` inside them 0.001 ms.
- **What is left in no part, and its likely holder.** The 1.4 to 1.5 ms left is in handling the key, between the
  host's timed parts. On a typed letter the kit ignores the key press, its `apply_key` returning `Ignored`, and the
  host then types the key's text over the selection in `type_over_selection` (`crates/host-linux/src/window_host.rs`):
  it borrows the app's text input document and reads its selection, and `replace_range` on it reaches the shell's
  `replace_range` (`crates/notebook-app/src/shell/text_input.rs`), which reads the selection, waits for storage and
  applies `Action::Type`, the edit itself, all before the `take_app_requests` that follows is timed. That the edit is
  there and not in `written_text_input`, which only lets the leaf apply what it was sent and took 0.001 ms, makes
  `type_over_selection`'s `replace_range` the likely holder of nearly all of it. The rest of what the host leaves
  untimed in handling a key, turning winit's key into the contract's in `pass_key` and `press_key`'s noting of the
  pressed key, is a few lookups. #559 gave it a part of its own, in "The edit of a typed key" below.

### The edit of a typed key

Measured on 8 December 2026 by ticket #559, three runs of `livetree task speed-typing` at one sitting under the quiet
lease, on `phase-3.2-component-kit` at `a54f8800` with the Linux host's `type_over_selection` and the shell's steps of
`replace_range` timed, and the build switch `part-timing` on. A run before them built the program, so the load
averages are of work outside `livetree`: 5.61 before run 1 and 3.53 after, 3.53 before run 2 and 2.32 after, 2.32
before run 3 and 1.51 after. In each run 200 keys were typed and 200 had timed parts, each presented in one frame,
with 2 stamps per key. The work for one keystroke took 95 in 100 within 5.33, 5.01 and 5.30 ms, the median 4.63,
4.45 and 4.40 ms, and a key press to its frame 99 in 100 within 12.90, 12.40 and 11.83 ms against its 20.

| Milliseconds, runs 1, 2 and 3 | Median | 95 in 100 within | 99 in 100 within | Slowest |
|---|---|---|---|---|
| Handling the key: the edit | 2.40, 2.32, 2.34 | 2.71, 2.67, 2.84 | 3.40, 3.45, 3.46 | 3.52, 3.62, 3.53 |
| The frame's app part: layout and display list | 2.23, 2.12, 2.06 | 2.70, 2.46, 2.44 | 2.76, 2.94, 2.83 | 3.00, 2.99, 2.92 |
| The work for one keystroke | 4.63, 4.45, 4.40 | 5.33, 5.01, 5.30 | 5.86, 5.64, 5.76 | 6.24, 6.56, 6.15 |
| Drawing on the graphics card and presenting | 4.30, 4.19, 4.17 | 6.17, 5.81, 5.12 | 7.35, 7.18, 6.34 | 8.50, 9.03, 8.51 |
| A key press to its frame | 8.93, 8.71, 8.64 | 11.17, 10.93, 9.91 | 12.90, 12.40, 11.83 | 16.26, 13.61, 14.00 |

The parts of a key's handling, as the reports printed them, in the order they run; the new parts are #559's. Each of the
frame's parts has its median within 0.08 ms of #558's in "Where a typed key's work outside the parts goes" above,
`advance_wrapped_and_scrollers` and `layout` the most, but the frame's app part as a whole ran 0.11 to 0.22 ms slower at
the median than in #558's sitting, and the work for one keystroke 0.19 to 0.31 ms, which these runs do not tell apart
between the load and the new parts' own cost. The three reports and logs are kept in
`/var/tmp/notebook-rust/speed-typing-edit-of-a-typed-key` (`run1.txt` to `run3.txt` and `logs1` to `logs3`, with
`run0.txt` the build run).

| Part of a typed key, milliseconds | New | Run 1 median | 95 in 100 | Run 2 median | 95 in 100 | Run 3 median | 95 in 100 |
|---|---|---|---|---|---|---|---|
| apply_key | | 0.601 | 0.736 | 0.589 | 0.714 | 0.593 | 0.719 |
| take_app_requests | | 0.085 | 0.108 | 0.083 | 0.109 | 0.081 | 0.107 |
| drain_requests inside take_app_requests | | 0.080 | 0.103 | 0.077 | 0.104 | 0.075 | 0.102 |
| written_text_input inside drain_requests inside take_app_requests | | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 |
| pass_thread_wakes | | 0.000 | 0.001 | 0.000 | 0.000 | 0.000 | 0.000 |
| type_over_selection | #559 | 1.577 | 1.809 | 1.510 | 1.769 | 1.515 | 1.856 |
| read_selection_and_find_positions inside type_over_selection | #559 | 0.007 | 0.009 | 0.007 | 0.009 | 0.007 | 0.010 |
| wait_for_storage inside type_over_selection | #559 | 0.042 | 0.060 | 0.041 | 0.058 | 0.041 | 0.063 |
| apply_typed_text inside type_over_selection | #559 | 1.501 | 1.730 | 1.428 | 1.684 | 1.438 | 1.751 |
| after_events | | 0.149 | 0.190 | 0.143 | 0.182 | 0.144 | 0.196 |

`take_app_requests` sums the key's three, as in #558's record.

- **Which step holds #558's 1.4 to 1.5 ms.** Applying `Action::Type`, the edit itself, `apply_typed_text`: 1.50, 1.43
  and 1.44 ms at the median. Reading the selection and finding its positions takes under 0.01 ms and waiting for
  storage about 0.04 ms, and `type_over_selection` holds about 0.03 ms besides its three steps: closing an open menu,
  borrowing the text input document and reading its selection. No part runs inside `apply_typed_text`, in the real
  runs' logs or in `notebook-app`'s test; it holds, untimed apart, applying the action over the loaded notebook
  (`apply_over_loaded_notebook` in `shell/applying.rs`, with the editor's edit and the block's new layout) and
  carrying out what it gives back.
- **The steps inside the host's part.** No test runs the notebook app in the Linux host: `host-linux` is a kit crate,
  which may not depend on a `notebook-` crate, and `notebook-app`'s tests may not check the platform to reach the
  Linux host (rules 2 and 5). So `host-linux`'s test shows `type_over_selection` between `apply_key` and the
  `take_app_requests` after it, `notebook-app`'s shows the three steps in order on the test host, and the real runs'
  logs show them inside the host's part, each key's parts line holding, for one,
  `type_over_selection_ms=1.382 type_over_selection/read_selection_and_find_positions_ms=0.007
  type_over_selection/wait_for_storage_ms=0.039 type_over_selection/apply_typed_text_ms=1.310`.
- **What is left in no part.** Counted key by key from each run's log as #558's record says, with
  `type_over_selection` now among the parts of a key's handling: in handling the key 0.013 ms at the median in each
  run, 95 in 100 within 0.015, 0.016 and 0.016 ms; in the frame's app part 0.034, 0.032 and 0.031 ms; in the work for
  one keystroke 0.048, 0.045 and 0.044 ms, and the median of each key's own share of its work 1.03, 1.02 and 1.01 in
  100 (95 in 100 of keys within 1.21, 1.23 and 1.14 in 100), well under a tenth.
- **What `type_over_selection` holds besides its steps**, the 0.03 ms above, is inside the part, timed as its
  remainder: the part less its three steps. It is not untimed, and is not counted in the 0.013 ms left in no part
  above.
- **The input method's writing**, which reaches the same `replace_range`, has no host part of its own, since
  `speed-typing` does not go through it; the shell's three steps are timed there too, inside no host part, while the
  shell's `set_composing`, which the input method's composing text reaches, has no part.
- **The part's name** `read_selection_and_find_positions` says "positions" bare, where the glossary's term is text
  position. It is kept, since a new name would differ from the kept reports and logs this record quotes.

### Which parts hold a typed key's work

Closing ticket #555, from the records above: #543's "The parts of a typed key" found about 2.8 ms of a key's 4.2 to
4.3 ms in no part, and #558's "Where a typed key's work outside the parts goes" and #559's "The edit of a typed key"
timed it. No run was made for this summary; the medians are those of #558's and #559's runs, which do not add exactly.
Each figure left in no part is from #559's runs, counted key by key as its record says.

- **Of the 1.7 ms of handling outside `apply_key`**, the edit itself, `apply_typed_text` inside the Linux host's
  `type_over_selection`, holds 1.43 to 1.50 ms, nearly all of it; then the event loop's `after_events` 0.14 to 0.15 ms,
  the key's two `take_app_requests` of its handling about 0.05 ms, `wait_for_storage` about 0.04 ms,
  `type_over_selection`'s remainder about 0.03 ms and `read_selection_and_find_positions` under 0.01 ms. 0.013 ms is
  left in no part. These sum to about 1.76 ms, above #543's 1.7 ms, likely because #559's sitting ran slower: its own
  handling outside `apply_key` was 1.80, 1.73 and 1.75 ms at the median, against #543's 1.68, 1.64 and 1.72 ms.
- **Of the 1.1 ms of the frame's app part outside its stamp, layout and display list**, the kit's
  `advance_wrapped_and_scrollers` holds about 0.72 ms, `keep_frame_copy` about 0.12 ms,
  `tell_wrapped_of_views_and_end_stale_focus_wait` about 0.09 ms, `show_focus` about 0.05 ms, the frame's
  `take_app_requests` about 0.03 ms, and `gather_drawn_again`, `follow_text_input`, `want_frame_unless_still` and
  `check_frame` together under 0.04 ms. 0.03 ms is left in no part.
- **Left in no part** is 0.044 to 0.048 ms of a key's work at the median, about 1 in 100, under the tenth #555 aimed
  at. What no part holds is listed in "What part timing leaves untimed" below.
- **The instrument's own cost.** #558's runs were made before #546's timed views merged, so its `layout` and
  `display_list`, 0.269 to 0.287 and 0.297 to 0.308 ms at the median, compare with #543's, 0.270 to 0.281 and 0.299 to
  0.305 ms, with no check of the recorder in each view's visit; #546's 0.306 to 0.335 and 0.326 to 0.339 ms are likely
  higher by that check or the load, which its record does not tell apart. #559's runs hold #546's timed views too.

### What part timing leaves untimed

What each crate times as parts of a keystroke and its frame, what it leaves in no part, and what the speed report leaves
out, as `docs/not-yet.md`'s row "Timing the parts of a keystroke's frame" points here; the tables above give the times.

- The kit times its parts of a keystroke's frame, the requests the host drains from it (`drain_requests`, with
  `written_text_input` and `text_input_changes` inside, and taking the requests of the leaves and scrollers
  in no part of their own) and the larger steps of the rest of a frame's work, each a part of its own (#555).
- The kit leaves in no part the frame's smaller steps: moving on to the frame's time and its pending actions, asking
  the model whether it keeps the last frame (handing out the kept frame is a part, `hand_out_kept_frame`), setting the
  scale, finding the leaf that holds text input while building the frame's drawing, clearing the views drawn again,
  and wrapping the root group in a display list and a frame. Ending a leaving control's composition
  (`end_composition_of` in `kit_app/leaf_events.rs`) hands its written text to the leaf in no part of its own.
- Inside `apply_key` the kit times steps, only for a key press (#560): `route_event`; `tell_followers_of_views` and
  `show_focus` when the key was taken, changed a value or moved the focus; and `check_reads_changed` when it changed a
  value. Inside `advance_leaves_and_scrollers`
  it times `advance_leaves` and `advance_scrollers`, and the shell `advance_frame` with `load_around_viewport` and
  `place_note_list`, and `lay_out_run` inside the first while it lays out the run of blocks again (#669).
- The kit times `follow_text_input` only in a frame, not while handling an event, and `start_focus` on each layout of
  a frame, at the top level, and of an event's handling, inside `apply_key` when a key lays out, but not on the layout
  after written text input or the warm-up's.
  `written_text_input` and `text_input_changes` are recorded only when a document was written or a control holds text
  input, so their counts differ from the frames'.
- The Linux host and `host-driving`'s Linux driven window write the parts to the frame log after each frame they
  present.
- `notebook-app` times `draw_notebook_view_when_due` inside each stamp, recorded for every stamp whether it draws or
  not, since a stamp with no drawing due or with the drawn frame kept returns at once, so a near-zero time there
  cannot be told from a fast drawing (#548). The rest of a stamp, the facts it copies or compares in place, is no
  part of its own, so its time is the stamp's less the drawing's. What is built from the facts is a derived value,
  worked out outside the stamp (#539), in whichever part reads it. Inside `drain_requests` it times
  `make_menu_bar`, whenever it makes the menu bar's menus (#669).
- The Linux host times its own work around the app, each a part of its own (#556): `take_app_requests` of `WindowHost`
  after each event it passes the app and each frame, and wherever else the host takes the app's requests (after typing
  a key the app ignores, after the part `type_over_selection`, and in its input method's handling), its check for a
  wake from a thread, `pass_thread_wakes`, with the app's handling of the wake and the requests taken after it outside
  that part, and the event loop's `after_events` after a window event, before `FrameLog::key_pressed`.
- The `after_events` of a key's own event goes to the key; that of the redraw event that presents its frame runs after
  the frame's parts line is written, so it starts the next line ahead of its first `apply_key` and the report leaves
  it out.
- Left in no part on the host's side: turning winit's key into the contract's (`pass_key`) and `press_key`'s work
  before and after delivering it, besides `type_over_selection`, `new_events`' `wake_if_due` and `about_to_wait`'s
  ending of a turn and answering of services, besides the requests taken and the wake checked after each, which are
  parts and go to the key when they run between its `apply_key` and its frame, the `after_events` of `about_to_wait`,
  `proxy_wake_up` and `can_create_surfaces`, `about_to_wait`'s warm-up step, `pass_window_event`'s turning of other
  events than keys into the contract's, and `present_frame`'s drawing and logging besides `WindowHost::frame`.
- Typing a key's text over the selection is the part `type_over_selection` (#559), with the shell's steps of
  `replace_range` inside it, `read_selection_and_find_positions`, `wait_for_storage` and `apply_typed_text`, and the
  input method's writing through the same `replace_range` has no host part of its own, so the shell's steps are
  recorded there inside no part; inside `apply_typed_text`, the edit and the block's new layout are no part of their
  own.
- No test shows `after_events`' part, since the event loop runs only with a real window.
- The macOS and iOS hosts write none; their measuring builds (`tools/speed-mac.sh` and `tools/iphone-measuring.sh`)
  leave the switch off.
- No test shows that the Linux hosts call `FrameLog::frame_parts_timed`, since the workspace's tests run with the
  switch off; only a real run of `livetree task speed-typing`, whose report reads the parts line, shows it.
- That report (#549) takes a typed key's parts from each parts line written while typing, from each `apply_key` to the
  next, so it leaves out the parts before a line's first `apply_key`, every line with none (a text command's stamps
  and layout, a frame no key led to), and a typed key whose parts line is written after typing stopped, which its
  count of keys with timed parts shows against the count of keys; the parts of a frame after two keys go to the
  second.
- It takes a line by the wall clock it was written at, so a key pressed before typing started whose parts line is
  written after would count as typed.
- `apply_key` covers the whole handling of a key press (`untimed_handle_event` in `interface-kit`'s `kit_app.rs`:
  taking written text input, following window focus, routing the event, showing focus and laying
  out), and a press nothing takes is recorded as `apply_key` too.
- A store's own stamp of its values, inside applying an action, is not a part of its own.
- Text written through the text input document is timed as `written_text_input`: inside `drain_requests` when the host
  drains the app's requests first, inside `apply_key` when a key press comes first, inside no part when another event
  comes first (a key's release, a pointer event or a wake from a thread), and inside `follow_text_input` when a frame
  finds the text input control changed, and a key's stamps in the speed report count those of its written text input.
- A keystroke the platform delivers as a text command (`HostEventKind::TextCommand`, such as a line break or a delete)
  is not a key press, so it has no `apply_key` and its stamps and layout are recorded inside no part.
- A key's repeat is timed as a press.
- A parts line holds every key since the frame before, so two keys with no frame between them share one line with two
  `apply_key`s.
- The warm-up's stamps, layouts and display list are recorded outside any key as a frame's are.
- A list's rows updated inside `read_layout` count in `layout` but not in `view_tree_update`.
- The Select All key's `apply_key` of over a second is not measured on a quiet machine, only on a loaded machine
  (#543; "The parts of a typed key" above), and each run of `livetree task speed-typing` writes over the last one's
  log, so only the last run's parts lines can be read.

### The values a stamp builds only to compare

Measured on 8 December 2026 by ticket #544, three runs of `livetree task speed-typing` at one sitting, on
`phase-3.2-component-kit` with each value `stamp_values` builds only to compare with the kept one timed as a part of
its own, at a load average of 3.9 to 9.8 from work outside `livetree`: 9.75 before run 1 and 8.01 after, 8.65 before
run 2 and 6.66 after, 6.66 before run 3 and 3.93 after. In each run 200 keys were typed and 200 had timed parts, 2
stamps per key. The work for one keystroke took 95 in 100 within 4.82, 4.93 and 4.97 ms, the median 4.04, 4.06 and
4.33 ms, and a key press to its frame 99 in 100 within 12.17, 10.83 and 12.91 ms.

Each value's median and 95 in 100 for one key, in milliseconds, in the stamp inside `apply_key` and in the frame's
stamp, from the three reports; the reports and the log print to the thousandth of a millisecond, so 0.000 is under
half a microsecond:

| Value built in a stamp | Inside `apply_key`, median | 95 in 100 | The frame's stamp, median | 95 in 100 |
|---|---|---|---|---|
| `note_list_look` | 0.008, 0.008, 0.008 | 0.010, 0.012, 0.013 | 0.007, 0.006, 0.007 | 0.010, 0.010, 0.011 |
| `sidebars_described` | 0.005, 0.005, 0.005 | 0.006, 0.006, 0.006 | 0.004, 0.004, 0.004 | 0.006, 0.006, 0.006 |
| `notebook_view_described` | 0.001, 0.001, 0.001 | 0.002, 0.002, 0.002 | 0.001, 0.001, 0.001 | 0.002, 0.002, 0.002 |
| `composition` (a clone) | 0.000, 0.000, 0.000 | 0.001, 0.001, 0.001 | 0.000, 0.000, 0.000 | 0.000, 0.000, 0.000 |
| `search_text` (a clone), `info_sidebar_notes`, `toolbar_descriptions`, `new_note_control_described`, `info_sidebar_described` | 0.000 each | 0.000 each | 0.000 each | 0.000 each |
| The whole stamp | 0.082, 0.081, 0.083 | 0.117, 0.118, 0.112 | 0.238, 0.237, 0.263 | 0.351, 0.343, 0.363 |
| `draw_notebook_view_when_due` | 0.001, 0.001, 0.001 | 0.001, 0.001, 0.001 | 0.177, 0.175, 0.196 | 0.260, 0.264, 0.267 |

- **The built values** timed take about 0.015 ms of the stamp inside `apply_key` and 0.012 ms of the frame's at the
  median, 95 in 100 within 0.021 and 0.018 ms, summed for each stamp from the third run's log (the runs write over one
  another's logs, so the split is from one run). That is under 0.03 ms a key of the 4.0 to 4.3 ms, nine tenths of it
  the note list's look and the sidebars' descriptions.
- **The rest of a stamp** is the stamp less its timed parts, which no part holds: 0.068 ms inside `apply_key` and
  0.051 ms in the frame at the median, 95 in 100 within 0.090 and 0.076 ms, from the same log. Each is the median of
  each stamp's difference, so it need not equal the difference of the table's medians, 0.055 ms for run 3's frame. It
  holds the facts the stamp only copies and compares, its other steps (forgetting the overlays of openers gone, reading
  the notes found and sending a search asked for), and values still built on every stamp that this ticket did not
  time: the notes sidebar's look, the notebook switcher's look, the info sidebar's look and the toolbar's four placed
  rows. So it is an upper bound on the copied part.
- **No stamp was measured with nothing changed.** Of a key's two stamps, the frame's is the nearer: between the stamp
  inside `apply_key` and it, the kit shows focus, lays out, follows text input, tells the leaves that follow the
  views of them and advances the leaves and the scrollers, and the frame's stamp draws the notebook view the key
  made due. It was chosen because the stamp inside `apply_key` follows the key's edit. Its figure is a subtraction:
  the frame's stamp less its drawing is about 0.06 ms at the median, 0.012 ms built and 0.051 ms the rest. The stamp
  inside `apply_key` less its drawing is about 0.08 ms, 0.015 ms built and 0.068 ms the rest.
- **Skipping a stamp with nothing changed is not worth a ticket.** Once #539 stops building values to compare, what a
  skip would save is at most the rest of a stamp, about 0.05 to 0.07 ms at the median of a key's 4.0 to 4.3 ms, about
  1 in 60 to 1 in 80, and a quarter to a sixth of the 0.29 ms the median moved between these three runs, against a
  kit that would have to know nothing changed since the last stamp. This holds whichever stamp is taken. No ticket was
  filed, and #540 stays closed. What brings the question up again is in
  `docs/open-questions/0020-skipping-a-stamp-with-nothing-changed.md`.
- **`notebook_view_described` is no longer built in a stamp** since #568: the notebook view describes itself, read
  only when the kit describes the app, so its 0.001 ms at the median left the stamp.

### A typed key's stamps once they write only facts

Measured on 10 December 2026 by ticket #539, on Linux, three runs of `livetree task speed-typing` on each side at one
sitting under the quiet lease, before and after taken in turn, after a run on each that built the program. Before is
`ce49aa12`, `phase-3.2-component-kit` ahead of #539's slices; after is `9c769748`, where a stamp writes only facts. Between
them lie #595, #596 and #597, #539's own work, and everything else the phase branch took in, such as #602's and #603's
move of the toolbar and the new note control onto the kit's bar, so the runs do not tell apart what each saved. The
one-minute load average was 6.30 before the first run and 1.91 to 5.04 around the others. In each run 200 keys were
typed, all presented in one frame each and all with timed parts. The runs came before
#539 also made the toolbar's width a derived value, which takes two size calls out of each stamp and adds none.

| Median and 95 in 100 for one key, ms | Before, runs 1, 2, 3 | After, runs 1, 2, 3 |
|---|---|---|
| The work for one keystroke | 2.53 and 4.91, 4.51 and 5.06, 4.33 and 5.20 | 4.14 and 4.84, 4.16 and 5.26, 4.35 and 4.96 |
| `apply_key` | 0.422 and 0.664, 0.628 and 0.739, 0.610 and 0.689 | 0.538 and 0.616, 0.543 and 0.695, 0.550 and 0.663 |
| `stamp_values` inside `apply_key` | 0.061 and 0.104, 0.085 and 0.117, 0.084 and 0.113 | 0.034 and 0.042, 0.033 and 0.047, 0.034 and 0.053 |
| The frame's `stamp_values` | 0.148 and 0.331, 0.271 and 0.364, 0.247 and 0.338 | 0.203 and 0.301, 0.202 and 0.298, 0.208 and 0.293 |
| `draw_notebook_view_when_due` inside it | 0.117 and 0.247, 0.202 and 0.270, 0.183 and 0.255 | 0.181 and 0.271, 0.180 and 0.272, 0.186 and 0.262 |
| The rest of the stamp inside `apply_key` | 0.056 and 0.093, 0.077 and 0.108, 0.076 and 0.103 | 0.033 and 0.041, 0.032 and 0.045, 0.033 and 0.056 |
| The rest of the frame's stamp | 0.034 and 0.083, 0.059 and 0.088, 0.058 and 0.081 | 0.021 and 0.034, 0.021 and 0.031, 0.021 and 0.031 |
| Stamps per key | 2, 2, 2 | 2, 2, 2 |

- **The rest of a stamp** is the stamp less its timed parts, each key's difference taken from the run's log. Before, the
  timed parts are the drawing and the values built to compare; after, the drawing alone. So the fall in the rest leaves
  out what those values took, 0.015 and 0.012 ms by #544's record above.
- **A key's stamps less the drawing fell** from about 0.15 ms to 0.055 ms in runs 2 and 3, less than half, about 0.1 ms
  of a key's 4.1 to 4.5 ms. Run 1's keys before took little more than half the time of the others' in every part, from a
  cause that was not looked for, so its medians are not compared with the others'. The work for one keystroke itself
  moved less than it does between runs.
- **The check of "The values a stamp builds only to compare" did not fire**: the rest of a key's two stamps sums to
  about 0.055 ms, against 0.3 ms, and the report counts two stamps a key. So skipping a stamp with nothing changed
  stays put off.

### The hidden toolbar's views in a typed key's frame

Measured on 8 December 2026 by ticket #546, three runs of `livetree task speed-typing` at one sitting under the quiet
lease, on `phase-3.2-component-kit` with #543 in and the toolbar's views timed view by view (`View::timed`), the build
switch `part-timing` on, at a load average of 6.26, 2.45 and 3.57 after each run; the toolbar's medians are the same in
all three, so the first run's higher load did not move them. The measurement types before it selects anything, so the
toolbar was never shown in these runs, nor in the test below: they measure a toolbar that is hidden from the start, not
one a key hid. While it is hidden a typed key's handling and frame still visit all seven of its views, `toolbar`,
`toolbar animation`, `toolbar rows`, `toolbar bar`, `toolbar menu`, `paste control slot` and `shown when`, in each pass:
the view tree's update and the reading of the layout of each of the frame's layouts, and the display list, as
`a_typing_frame_with_the_toolbar_hidden_visits_its_seven_views_in_each_pass_of_layout_and_drawing` in `notebook-app`'s
tests holds. Its `toolbar input` is not mounted while hidden. The visits' time per key, summed over the key's runs of
each pass, the median and 95 in 100, in milliseconds:

| Run | In the view tree's update | In reading the layout | In the display list | All three, medians | The work for one keystroke, median |
|---|---|---|---|---|---|
| 1 | 0.006, 0.008 | 0.007, 0.010 | 0.010, 0.015 | 0.023 | 4.43 |
| 2 | 0.006, 0.009 | 0.007, 0.011 | 0.010, 0.015 | 0.023 | 4.57 |
| 3 | 0.006, 0.009 | 0.007, 0.011 | 0.010, 0.016 | 0.023 | 4.40 |

- **They cost about 0.02 ms a key**, half of one percent of the work for one keystroke, and less than that, since
  each view's visit reads the clock twice to be timed and those reads are inside the times. Two visits of its views
  are outside them: Taffy's `compute_layout` over their seven layout nodes, and the kit's walk of every view for its
  overlays inside `layout` and `display_list`, which no step times. Of `layout`'s median of
  0.306 to 0.335 ms and `display_list`'s 0.326 to 0.339 ms, the toolbar holds 0.013 and 0.010 ms. Skipping the
  hidden toolbar's views would not explain the growth of `TYPING_WORK` in Phase 3.2 or bring it near its budget, so
  no ticket is filed for it.
- The rest of each run's table is above #543's runs: `layout`'s median is 0.306 to 0.335 ms against #543's 0.270
  to 0.281 ms, `display_list`'s 0.326 to 0.339 ms against 0.299 to 0.305 ms, and the work for one keystroke 4.40 to
  4.57 ms against 4.21 to 4.28 ms, 95 in 100 within 5.05, 5.46 and 5.20 ms. The likely causes are the instrument's
  own cost, since in this build every view's visit checks the recorder and the seven timed views read the clock, and
  the load, which these runs do not tell apart, so they are not a new baseline. `apply_key` took 0.569, 0.597 and
  0.576 ms at the median, with 2 stamps per key and all 200 keys with timed parts, each presented in one frame.

### A typed key on the phase branch beside its base

Measured on 8 December 2026 by ticket #545, to find which part of a typed key grew in Phase 3.2: `TYPING_WORK`, 95 in
100 within 2.49 to 2.80 ms at the end of the Skia phase, is 95 in 100 within 4.77 to 5.31 ms on
`phase-3.2-component-kit` in this sitting, the median 4.31 to 4.38 ms. Three runs of `livetree task speed-typing` on
each side at one sitting, each under the quiet lease, base and phase branch taken in turn, after a run on each that
built the program. The phase branch is `40ccef17`, with the build switch `part-timing` on. The base is `a3f7a6ab`, `git
merge-base origin/main phase-3.2-component-kit` after a fetch, with the part timing of #543, #555, #556, #558 and #559
carried onto it as near as its structure allows, in a worktree of its own. The carried timing is not merged anywhere: it
is kept as `docs/measuring-patches/typed-key-part-timing-on-a3f7a6ab.patch`. As on the phase branch, `part-timing` is a
plain dependency of `host-linux`, `host-shared` and `notebook-app` and times nothing until its feature `on` is turned on
(`docs/architecture.md`, rule 29); unlike the phase branch, the patch gives those crates no feature of their own, so
only `notebook-desktop`'s feature `part-timing`, which the patched `xtask` turns on, switches the base's timing on, and
those crates' own tests cannot turn it on. To build the base again, from the repository root: `git worktree add <folder>
a3f7a6ab`, then in `<folder>` `git apply <root>/docs/measuring-patches/typed-key-part-timing-on-a3f7a6ab.patch` and `git
-C <root> archive 40ccef17 crates/part-timing | tar -x`. The base's report of parts was printed by the phase branch's
`cargo xtask speed typing --logs`, since the base's `xtask` has no report of parts. The load averages, of work outside
`livetree`: 6.78 before base run 1 and 8.19 after, 5.37 after phase run 1, 3.80 after base run 2, 2.48 after phase run
2, 1.93 after base run 3 and 1.83 after phase run 3. Each base run went before the phase branch's run after it while the
load fell from the end of base run 1 on, so base runs 2 and 3 each ran under a little more load than the phase branch's
run after it: that may explain why the edit ran faster on the phase branch, and may understate the growth a little. In
every run 200 keys were typed, each presented in one frame, and all 200 had timed parts. The reports and logs are kept
in `/var/tmp/notebook-rust/speed-typing-phase-branch-beside-its-base` (`base-run1.txt` to `phase-run3.txt` as
`speed-typing` printed them, `base-report1.txt` to `phase-report3.txt` with the parts, and `base-logs1` to
`phase-logs3`).

| Milliseconds, runs 1, 2 and 3, median | Base `a3f7a6ab` | Phase branch `40ccef17` | Grew by |
|---|---|---|---|
| Handling the key: the edit | 1.70, 1.82, 1.79 | 2.28, 2.24, 2.28 | 0.42 to 0.58 |
| The frame's app part: layout and display list | 0.50, 0.52, 0.51 | 2.06, 2.09, 2.14 | 1.56 to 1.63 |
| The work for one keystroke | 2.23, 2.34, 2.30 | 4.31, 4.34, 4.38 | 2.00 to 2.08 |
| The work for one keystroke, 95 in 100 within | 2.69, 2.65, 2.77 | 5.31, 4.77, 5.20 | |
| A key press to its frame, 99 in 100 within | 9.38, 9.67, 9.24 | 12.01, 11.93, 12.10 | |

The parts, each as it maps to the phase branch's, the median of runs 1, 2 and 3 in milliseconds. A part named the same
on both sides is timed at the same seam: the host's side of a key wraps the same code, while `apply_key` wraps the
notebook app's dispatch of the key on the base and the kit's handling of it on the phase branch. Two rows are not parts
but differences of parts, as they say: the frame's stamp less its drawing, and the base's `drawing` less
`draw_over_notes`, which holds the notebook view's viewport (`draw_viewport`, 0.127 to 0.131 ms), the caret, the
composing underlines and the new note control and pull, as the phase branch's `draw_notebook_view_when_due` does. The
base's names for its frame are its own: it has no kit app, and its notebook app draws a frame in `draw_frame_for`, which
advances (`advance_to`), draws (`drawing`, with the notebook view's viewport in `draw_viewport` and the sidebars,
toolbar and menus in `draw_over_notes`) and keeps the frame drawn (`keep_drawn_frame`). `remember_selection_head_note`,
0.001 ms on the base, is inside the phase branch's `advance_wrapped_and_scrollers`.

| Part | Base | Phase branch | Grew by |
|---|---|---|---|
| `apply_key` | 0.014, 0.014, 0.014 | 0.573, 0.585, 0.582 | 0.56 to 0.57 |
| `stamp_values` inside `apply_key` | no counterpart | 0.081, 0.082, 0.083 | 0.08 |
| `take_app_requests`, the key's and the frame's | 0.043, 0.043, 0.043 | 0.077, 0.080, 0.081 | 0.03 to 0.04 |
| `type_over_selection` | 1.507, 1.620, 1.592 | 1.472, 1.441, 1.478 | none: 0.04 to 0.18 less |
| `apply_typed_text` inside it | 1.421, 1.540, 1.511 | 1.400, 1.361, 1.398 | none: 0.02 to 0.18 less |
| `wait_for_storage` inside it | 0.049, 0.049, 0.047 | 0.040, 0.040, 0.042 | none |
| `after_events` | 0.127, 0.131, 0.129 | 0.141, 0.143, 0.144 | 0.01 |
| `advance_to` / `advance_wrapped_and_scrollers` | 0.170, 0.172, 0.170 | 0.727, 0.718, 0.743 | 0.55 to 0.57 |
| `drawing` less `draw_over_notes` / `draw_notebook_view_when_due` | 0.150, 0.154, 0.152 | 0.185, 0.191, 0.194 | 0.035 to 0.04 |
| The frame's `stamp_values` less its drawing | no counterpart | 0.064, 0.067, 0.067 | 0.06 to 0.07 |
| `layout` | no counterpart | 0.298, 0.331, 0.332 | 0.30 to 0.33 |
| `draw_over_notes` / `display_list` | 0.080, 0.084, 0.084 | 0.314, 0.350, 0.333 | 0.23 to 0.27 |
| `tell_wrapped_of_views_and_end_stale_focus_wait` | no counterpart | 0.091, 0.101, 0.101 | 0.09 to 0.10 |
| `show_focus` | inside `draw_over_notes`, which draws the focus ring when it shows | 0.049, 0.052, 0.053 | 0.05 |
| `follow_text_input`, `gather_drawn_again`, `want_frame_unless_still`, `check_frame` | no counterpart | 0.037, 0.038, 0.039 | 0.04 |
| `keep_drawn_frame` / `keep_frame_copy` | 0.056, 0.059, 0.058 | 0.120, 0.135, 0.128 | 0.06 to 0.08 |

- **What grew**, of about 2.05 ms a key: `advance_wrapped_and_scrollers` about 0.56 ms over the base's whole advancing;
  `apply_key` outside its stamp about 0.48 ms, untimed inside, where the base dispatches the key in 0.014 ms; the
  frame's walk of the view tree about 0.76 ms more, of which `layout` 0.30 to 0.33 ms and the focus, text input and
  frame-checking steps other than `show_focus`, 0.13 to 0.14 ms, have no counterpart, `show_focus`, 0.05 ms, has its
  counterpart inside `draw_over_notes` (see "What has no counterpart" below), and `display_list` is 0.23 to 0.27 ms
  over the base's `draw_over_notes`; stamping about 0.15 ms, the stamp inside `apply_key` and the frame's stamp less its
  drawing; `keep_frame_copy` 0.06 to 0.08 ms over the base's keeping; the notebook view's drawing 0.035 to 0.04 ms;
  `take_app_requests` 0.03 to 0.04 ms and `after_events` 0.01 ms. These come to about 2.1 ms; the edit, about 0.11 ms
  faster on the phase branch, brings them to about 2.0 ms, with the rest in medians that do not add and in what no part
  holds.
- **What no part holds.** It was not counted key by key here. The medians of the parts sum to about 1.76 ms against the
  base's 1.70 to 1.82 ms of handling and about 0.46 ms against its frame's 0.50 to 0.52 ms, and to about 2.27 and 1.95
  ms against the phase branch's 2.24 to 2.28 and 2.06 to 2.14 ms, the handling's sum holding the frame's
  `take_app_requests` too. Those gaps, up to about 0.18 ms run by run on the phase branch's frame, likely come mostly
  from adding medians and are not a measure of what no part holds; #559's record, counted key by key, found about 0.03
  ms of the phase branch's frame in no part.
- **What did not grow**: the edit. `type_over_selection` and its `apply_typed_text`, the largest part of a key on both
  sides, ran 0.02 to 0.18 ms faster on the phase branch at this sitting, so their inside was left untimed, as the ticket
  said for that case.
- **The cause is not stamping**, which holds about 0.15 ms of the growth. It is the component kit's own work around a
  key, in `apply_key` and in the frame. #560 is filed for the fix, a sub-issue of #308 blocking #343: it says what it
  would take, beginning with timing the steps inside `advance_wrapped_and_scrollers` and inside `apply_key`, which hold
  about 1 ms of the growth with no part inside them.
- **The instrument.** On the phase branch every view's visit checks the recorder, as #546's timed views need, and the
  base has no such check, so 0.03 to 0.05 ms of the phase branch's `layout` and `display_list` may be the instrument and
  not the phase's growth (#546's record). The parts #544 added inside the stamp hold under 0.03 ms of a key and were not
  carried: the base has no stamp, and the stamp as a whole and `draw_notebook_view_when_due` are enough.
- **What has no counterpart.** The base has no kit app, so its frame has no `stamp_values`, `layout`,
  `tell_wrapped_of_views_and_end_stale_focus_wait`, `follow_text_input`, `gather_drawn_again`, `want_frame_unless_still`
  or `check_frame`, and its key handling no stamp: each of those is growth by itself. `show_focus` has a counterpart
  only in the focus ring `draw_over_notes` draws when it shows. The base's `advance_to` advances what the phase branch's
  shell advances in its `advance_frame`, inside `advance_wrapped_and_scrollers`, and its `draw_over_notes` draws what
  the phase branch's sidebars, strip and toolbar draw as views in `display_list`.
- **The Mac** was not measured: it was not free, and no conclusion here waits on it.

### A typed key with the kit's work around it cut

Measured on 10 December 2026 by ticket #560, on Linux with the build switch `part-timing` on. "Before" is `e005519d`,
after #539, two runs of `livetree task speed-typing`; "after" is `95b9c8c1`, three runs at one sitting after a run that
built it, at load averages of 2.66 falling to 1.73. The load before was not noted. In every run 200 keys were typed and
each was presented in one frame. The after reports are kept in
`/var/tmp/notebook-rust/speed-typing-kit-work-560-guard-dropped`.

| Milliseconds | Before | After |
|---|---|---|
| Handling the key: the edit, median | 2.27, 2.34 | 1.90, 1.90, 1.83 |
| The frame's app part, median | 1.97, 2.03 | 1.35, 1.32, 1.31 |
| The work for one keystroke, median | 4.25, 4.38 | 3.28, 3.25, 3.19 |
| The work for one keystroke, 95 in 100 within | 4.79, 5.08 | 3.69, 3.74, 3.77 |

| Part, median in milliseconds | Before | After |
|---|---|---|
| `apply_key` | 0.546, 0.548 | 0.150, 0.149, 0.151 |
| `route_event` inside it | not timed | 0.078, 0.077, 0.077 |
| `stamp_values` inside it | 0.033, 0.033 | 0.035, 0.035, 0.037 |
| `advance_leaves_and_scrollers` | 0.645, 0.657 | 0.163, 0.165, 0.166 |
| `advance_leaves` inside it | not timed | 0.155, 0.157, 0.158 |
| `advance_frame`, the shell's, inside `advance_leaves` | not timed | 0.147, 0.148, 0.149 |
| `load_around_viewport` inside `advance_frame` | not timed | 0.055, 0.055, 0.056 |
| `place_note_list` inside `advance_frame` | not timed | 0.052, 0.053, 0.054 |
| `advance_scrollers` | not timed | 0.007, 0.007, 0.007 |
| `type_over_selection` | 1.494, 1.548 | 1.506, 1.514, 1.460 |
| The frame's `stamp_values` | 0.209, 0.211 | 0.213, 0.213, 0.213 |
| `layout` | 0.328, 0.339 | 0.396, 0.397, 0.398 |
| `tell_views_followers_and_end_stale_focus_wait` | 0.100, 0.106 | 0.037, 0.037, 0.037 |
| `show_focus` | 0.064, 0.066 | 0.073, 0.074, 0.072 |
| `display_list` | 0.322, 0.336 | 0.248, 0.235, 0.236 |
| `keep_frame_copy` | 0.133, 0.132 | 0.065, 0.060, 0.062 |

- **The steps, before.** The steps were first found by sampling the program with `perf` while it typed, on a build with
  frame pointers, whose times are a little longer. `advance_leaves_and_scrollers` was all but the shell's
  `place_note_list`, 0.63 ms of 0.77 ms: it worked out the words and date of every note's row on every frame. In the
  kit's handling of a key's press and release together, 1.19 ms, `focus_keys` took 0.30 ms and telling the followers of
  the views 0.20 ms, both describing every view with its words and place; checking whether any view's reads changed
  0.29 ms; and `show_focus` 0.20 ms.
- **What was cut.** A note list row is worked out again only when its note, the day, the note order or the width
  changes; every row is when the notes listed or their sequence change, or the list turns to or from deleted notes. A
  key that moves no focus asks the views only which controls they describe. A key or event that is not about the host,
  that nothing took and that changed no value and left the focus leaves the views' reads and focus alone and tells their
  followers nothing. A typed letter is such a key, the edit being the notebook view's own, so `tell_followers_of_views`,
  `show_focus` and `check_reads_changed` never run in its `apply_key`. A display list's clone shares its items, so
  keeping the frame copies none.
- **What `keep_frame_copy` still holds** is freeing the frame kept before, and `layout` takes longer than it did, likely
  because the walks that ran before it in a key brought the views into the processor's cache.
- **What is left.** The work for one keystroke is 0.69 to 0.77 ms over its budget of 3 ms for 95 in 100 keys. The edit
  itself, `apply_typed_text`, is 1.38 to 1.43 ms of it. The largest of the kit's work is the frame's walk of the view
  tree, `layout` and `display_list`, 0.63 ms, which still visits every view. `show_focus` would fall to 0.02 ms if a
  view that shows no focus, and showed none, wrote nothing, as three runs of `59fae906` showed; that was dropped, since
  nothing outside the kit shows it and so no test can. How it ended is in
  "A typed key within its budget" below.
- **The Mac** was not measured: no conclusion here waits on it.

### A typed key with the unchanged branches left out of the frame's walks

Measured on 10 December 2026 by ticket #668, on Linux with the build switch `part-timing` on, within an
hour, at load averages of 3 to 6 over five minutes. "Before" is `9e3dfbb5`, two runs of `livetree task speed-typing`;
"after" is `4a5d1aaa`, three runs at one sitting. In every run 200 keys were typed and each was presented in one
frame. The reports are kept in `/var/tmp/notebook-rust/speed-typing-branches-668`.

| Milliseconds | Before | After |
|---|---|---|
| Handling the key: the edit, median | 1.86, 1.88 | 1.90, 1.94, 1.85 |
| The frame's app part, median | 1.31, 1.29 | 0.76, 0.79, 0.76 |
| The work for one keystroke, median | 3.21, 3.25 | 2.68, 2.78, 2.63 |
| The work for one keystroke, 95 in 100 within | 3.68, 3.58 | 3.17, 3.22, 3.41 |

| Part, median in milliseconds | Before | After |
|---|---|---|
| `layout` | 0.395, 0.381 | 0.067, 0.070, 0.066 |
| `view_tree_update` inside it | 0.076, 0.074 | 0.044, 0.045, 0.043 |
| `display_list` | 0.238, 0.233 | 0.041, 0.042, 0.041 |
| `keep_frame_copy` | 0.062, 0.060 | 0.022, 0.023, 0.021 |
| `show_focus` | 0.073, 0.072 | 0.079, 0.080, 0.078 |
| `gather_drawn_again` | 0.018, 0.018 | 0.025, 0.025, 0.025 |

- **What was cut.** The walks of the layout and of drawing leave out each branch of the tree nothing changed
  (`docs/design/components.md`, "The frame"). Keeping the frame takes less too, since freeing the one before it frees
  only the groups drawn again. The two parts that still visit every view, `show_focus` and `gather_drawn_again`, take a
  little longer, likely because the walks that ran before them brought the views into the processor's cache.
- **What is left.** The work for one keystroke is 0.17 to 0.41 ms over its budget of 3 ms for 95 in 100 keys. #560
  measures the whole once #669 has merged.
- **The Mac** was not measured: no conclusion here waits on it.

### A typed key's smaller steps

Measured on 10 December 2026 by ticket #669, on Linux with the build switch `part-timing` on. "Before" is `9e3dfbb5`,
the merge of #560's built part, and "after" is `a59c8cb4`, three runs of `livetree task speed-typing` each at one
sitting, each after a run that built it, at load averages of 4.93 falling to 2.71 and 4.59 falling to 2.81. In every
run 200 keys were typed and each was presented in one frame. The output of the runs is kept in
`/var/tmp/notebook-rust/speed-typing-smaller-steps-before.log` and `speed-typing-smaller-steps-after.log`.

| Milliseconds | Before | After |
|---|---|---|
| Handling the key: the edit, median | 1.85, 1.97, 1.89 | 1.83, 1.84, 1.84 |
| The frame's app part, median | 1.32, 1.28, 1.34 | 1.19, 1.17, 1.17 |
| The work for one keystroke, median | 3.20, 3.24, 3.24 | 3.07, 3.03, 3.03 |
| The work for one keystroke, 95 in 100 within | 3.70, 3.92, 4.07 | 3.55, 3.48, 3.53 |

| Part, median in milliseconds | Before | After |
|---|---|---|
| `route_event` inside `apply_key` | 0.076, 0.077, 0.077 | 0.036, 0.036, 0.036 |
| `take_app_requests` | 0.093, 0.086, 0.093 | 0.067, 0.066, 0.065 |
| `advance_frame`, the shell's | 0.149, 0.146, 0.158 | 0.106, 0.106, 0.106 |
| `load_around_viewport` inside `advance_frame` | 0.057, 0.054, 0.058 | 0.012, 0.012, 0.013 |
| `place_note_list` inside `advance_frame` | 0.054, 0.053, 0.055 | 0.053, 0.054, 0.054 |
| `draw_notebook_view_when_due` inside the frame's `stamp_values` | 0.188, 0.191, 0.188 | 0.124, 0.125, 0.124 |
| `tell_views_followers_and_end_stale_focus_wait` | 0.038, 0.037, 0.037 | 0.041, 0.041, 0.041 |
| `keep_frame_copy` | 0.061, 0.061, 0.060 | 0.057, 0.055, 0.055 |

- **What was cut.** A key that moves no focus looks for the focused control alone, and stops at it. A frame lays out
  the run of blocks only when the loaded blocks changed since it was last laid out, which the open library's revision
  of them says. A block's layout keeps what the block last drew, so a frame draws again only the blocks whose layout,
  selection, found word or colours changed, wherever scrolling moved them; a glyph run's clone shares its glyphs, and
  the blocks drawn are put in notebook order only while a list drag moves some. The menu bar's menus are made only when
  an item of theirs would read otherwise.
- **What was left, with its time in a sampled run.** The search for an open overlay, 0.04 ms, the two walks that drain
  the views, 0.05 ms, and the copy of the side panels' state each drain makes, 0.02 ms, were left because the saving
  would not pay for its code: telling which views nothing changed is #668's to build, and a second way of telling it
  would be thrown away then. Telling the followers of the views would fall by 0.02 ms if it described a control only
  when a follower asks of it, for a `ViewsSeen` that borrows the views; it takes 0.004 ms longer than it did, likely
  because the key before it no longer brings every view into the processor's cache. In `place_note_list` a typed key
  changes a note, so no revision of the notes would save it comparing them, and what it compares is 0.02 ms of it.
  `keep_frame_copy` was left, since #668 had not merged when this was built; it is a little shorter by the shared
  glyphs.
- **The Mac** was not measured: no conclusion here waits on it.

### A typed key within its budget

Measured on 10 December 2026 by ticket #560, on Linux with the build switch `part-timing` on, within half an hour.
"Before" is `0a67b15e`, with #668 and #669 both merged, six runs of `livetree task speed-typing`, the first just after
it built the program; "after" is the same with a typed key's block planned alone (`94f82ce3`), four runs, the first
just after its build. The load averages over one minute were 0.9 to 7.3 before and 2.0 to 4.3 after. In every run 200
keys were typed and each was presented in one frame. The runs' output is kept in
`/var/tmp/notebook-rust/speed-typing-edit-planned-alone` (`run1.txt` to `run6.txt` and `cut0.txt` to `cut3.txt`).

| Milliseconds | Before | After |
|---|---|---|
| The work for one keystroke, median | 2.48, 2.50, 2.59, 2.76, 2.47, 2.50 | 2.25, 2.30, 2.25, 2.21 |
| The work for one keystroke, 95 in 100 within | 2.70, 3.01, 3.10, 3.07, 2.95, 2.98 | 2.62, 2.72, 2.84, 2.58 |

| Median in milliseconds | Before, runs 4 to 6 | After, runs 2 to 4 |
|---|---|---|
| Handling the key: the edit | 2.03, 1.81, 1.86 | 1.64, 1.58, 1.55 |
| The frame's app part | 0.69, 0.64, 0.64 | 0.66, 0.64, 0.64 |
| `apply_typed_text` | 1.575, 1.394, 1.454 | 1.204, 1.169, 1.147 |
| `apply_key` | 0.126, 0.116, 0.116 | 0.121, 0.117, 0.117 |
| `advance_leaves_and_scrollers` | 0.135, 0.125, 0.126 | 0.130, 0.126, 0.126 |
| The frame's `stamp_values` | 0.161, 0.146, 0.145 | 0.152, 0.151, 0.147 |
| `show_focus` | 0.085, 0.081, 0.081 | 0.084, 0.081, 0.081 |
| `layout` | 0.071, 0.066, 0.067 | 0.070, 0.068, 0.067 |
| `display_list` | 0.044, 0.040, 0.040 | 0.041, 0.040, 0.040 |

- **The budget holds.** The kit's two slices together brought a key to the edge of `TYPING_WORK`, over it in three
  runs of six, and the cut below brought it within, 0.16 to 0.42 ms under in the four runs. No ticket is filed for the
  rest.
- **What was cut.** Sampled with `perf` while typing, planning the edit took 0.23 ms of `apply_typed_text`: it copied
  every loaded block of the note and looked each one up among the others, twice over, to find the one the key changed,
  which takes the square of the loaded blocks. Replacing text in one block now plans that block alone. The
  interaction `typing-a-key-in-a-long-note` counts it: 2,468,038 instructions before and 2,313,893 after, and
  `typing-a-key` 3,492,364 before and 3,454,280 after, on the Linux machine. Its baseline until then, 3,591,080, was
  counted for #668, before #669 merged.
- **What is left.** Laying out the block typed in, all of it, is about two thirds of `apply_typed_text`. The walks of
  every view and the small steps the two slices left, listed in their records above, would each save under 0.1 ms.
- **The Mac** holds it with more room: three runs of `tools/speed-mac.sh` at `94f82ce3`, without part timing, the
  owner away, at a load average of 6.3 falling to 2.6, gave the work for one keystroke 95 in 100 within 2.11, 1.77 and
  1.68 ms, the median 1.51 to 1.54 ms, against 2.53 to 2.62 ms and 2.39 to 2.46 ms in #338's runs. Every other budget
  there held too: a key press to its frame 99 in 100 within 5.45 to 6.36 ms, saving 95 in 100 within 2.10 to 2.26 ms,
  a frame's drawing within 6.93 ms, at most 13.8 in 100 refreshes without a frame, and cold opens of 413 to 415 ms
  after an install and 187 to 188 ms later.

### With the component kit

Measured on 10 December 2026 by ticket #343, on the phase branch at `3cb5024f` with the measurement of a frame in
which nothing changed added: every budget of Linux, three runs, with the build switch `part-timing` on, each
measurement under the quiet lease. The first run began at a load average of 18 falling to 2 as another worktree built,
and the other two ran at 0.7 to 2.5. The column "With the component kit" of the table at the top holds them. The runs'
output is kept in `/var/tmp/notebook-rust/worktrees/t3-299a87f2-22e73968408b0d84/speed-runs`.

- **Over its budget until #675: a frame with one animation running**, `ANIMATION_FRAME`, in all three runs and in the
  eight taken before them, 0.058 to 0.127 ms for 99 frames in 100 against 0.05 ms. The code is slower, not the machine:
  #345's program, built again from `4d11fcb4` and run in turn with the phase branch's at one sitting at a load average
  of 7 to 9, drew a frame in 0.016 to 0.019 ms at the median against 0.039 to 0.042 ms. The load made both slower than
  either is on a quiet machine, so only the two side by side tell anything; on a quieter one the older program took
  0.021 to 0.039 ms for 99 in 100. The slowest frames are the run's first: the frames of 100 at a time averaged 0.092 ms
  at the start and 0.022 ms from the eighth hundred on, as the processor comes up to speed after the wait before the
  launch. Sampled with `perf`, no one part holds the time: it is the kit's reads of the arena, the layout's and the
  focus's walks and allocating. #675 cut them, and eleven of the thirteen runs it took since hold the budget: the next
  section has them.
- **Over its budget: saving 3 unsaved blocks**, `SAVING`, in all three runs, and in six of nine later runs:
  2.87 ms, then 3.08, 2.75, 3.35, 3.14, 2.93 and 3.29 ms at a load average of 2.1 to 2.7, and 3.02 and 3.67 ms in the
  closing run below. #673 holds it.
  It was over with Skia too, 3.31 to 3.40 ms (#301), where `main` before Skia was as slow, and draws nothing.
- **One run of nine over its budget: the app's part of a frame while scrolling fast**, 24.2 ms against 24. Taken
  again in each note order it held, as it did after #340's one miss.
- **A typed key** holds its budget in every run, by 0.04 ms in the first, whose load was highest, and by 0.28 and 0.35
  ms in the others.
- **A first use.** In the last run the warm-up took 32 steps: after an install 223 to 250 ms in all, the first step
  17.5 to 26.6 ms and each other 2.5 to 18.2 ms; on a later launch 192 to 207 ms in all, the first 17.9 to 22.8 ms and
  each other 2.5 to 14.2 ms. Those times hold the second draw of each list that #561 added, but no run without it was
  taken, so what it adds is still not measured. The slowest frame after the first is 4 to 5 ms longer than #497's after
  an install and 6 to 9 ms longer on a later launch, where the slowest run, 32.2 ms, is 1 ms within the budget.
- **The unchanged frame** was first measured with no frames left out: its first 200 to 300 took up to four times the
  rest, as the processor came up to speed, so 99 in 100 moved from 0.13 to 0.44 ms between runs. Leaving 1,000 out
  takes that away.
- **The closing run**, at `6be6e8cc`, with #675 merged: `livetree task speed` once, in parts under ten minutes, at a
  load average of 1.2 to 3.0, its output kept in `/var/tmp/notebook-rust/343-closing`. Every budget held but `SAVING`,
  over at 3.02 ms and at 3.67 ms taken again, and `SAVING_WHILE_PULLING`, 4.47 ms, whose entry names #271. The animation
  frame took 99 in 100 within 0.049 ms, the median 0.014 ms, a run that started slow; a typed key's work 95 in 100
  within 2.63 ms; and the slowest frame after the first in a first use 22.9 ms after an install and 24.0 ms on a later
  launch.

### A frame with one animation running within its budget again

Built and measured on 10 December 2026 by ticket #675, which #343's record above asked for. "Before" is the phase
branch at `02d04f12`, "after" this ticket's at `e2583e66`. Every run is `livetree task speed-animation` under the
quiet lease, unchanged; `ANIMATION_FRAME` stays 99 in 100 within 0.05 ms.

| 99 in 100 within, ms | Runs in turn |
|---|---|
| Before, at a load average of 1 | 0.058 |
| Before, at a load average of 3 to 9 | 0.060 to 0.136 |
| After, at a load average of 2.3 falling to 0.9 | 0.045, 0.021, 0.013, **0.051**, 0.016, 0.020, 0.017, 0.047, 0.048, 0.021 |

The median went from 0.020 ms to 0.005 or 0.006 ms, or to 0.010 to 0.019 ms in a run that starts slow.

- **What the budget falls on.** A run is 1,720 frames, so 17 may be past the budget, and 40 of them, one in each
  round, are frames with a press: the pointer's two events, then the first frame. So what decides is the time of a
  press and its frame, 0.057 ms before. Callgrind counts 67,000 instructions in one now and 30,000 in a frame between
  presses.
- **The slow start.** A run lasts 20 to 35 ms, and starts with the processor either at its full speed or at 800 MHz,
  by chance, since the wait before the launch lets it fall; in the second kind it speeds up only as the run ends.
  #345's program from `4d11fcb4` takes 0.017 ms in the first kind and 0.057 to 0.061 ms in the second. After this
  ticket the first kind takes 0.013 to 0.021 ms and the second 0.045 to 0.051 ms, so the six runs of ten that started
  fast hold with room and the four that started slow hold or miss by 0.001 ms. The budget has no room to spare there.
  Three more runs after the review's changes, all starting slow at a load average of 3, took 0.049, 0.052 and 0.050 ms.
- **What was slower: the test app.** Since #332 each stamp of the test app's model made the words of the list page's
  40 rows, though the animation page shows none, and its model had grown from 7 values to 25. That was 45% of the
  run's instructions. The rows' words are now a derived value, which runs only when a view reads it, and a stamp
  writes only the shown page's values.
- **What was slower: the kit.** The animation page sets up no component, so #668's branches left none of its views
  out, and each of the dozen walks of a frame and of the two events of a press visited all of them. The list below has
  the cuts.

| Instructions of the whole run, in millions | |
|---|---|
| #345's program, `4d11fcb4` | 121.7 |
| Before | 274.2 |
| With the rows' words left out of the stamp | 161.2 |
| With values written only when they change and fewer lists grown | 125.1 |
| With plain views' branches left out of the walks | 86.1 |
| With the page's own values alone stamped, and the walks that leave out by a branch's reads | 70.0 |
| After | 57.5 |

What a frame or an event leaves out since this ticket, for a figure taken on the Mac or anywhere else to be known by:

- The walks of #668, the two of the layout and the one that draws, leave out any view with views inside it, but the
  root, while nothing its branch reads changed, and not only a component's or a row's.
- An event's walk for changed reads and the frame's walk for the names of the views drawn again leave out a branch the
  same way.
- The walks for scrolling, overlays, leaves, followers of the views and the focus at the start leave out a view that
  holds only plain views: none that scrolls, lists, opens an overlay, shows views that come and go, or holds a leaf
  that does more than draw its words. The walk for the focus's ring leaves one out that also describes nothing, and
  the walk for the hover one the pointer had already left.
- A view's size, hover and focus are written only when they change, and a change of the host's state is told by a
  count and not by comparing all of it.
- A display list with no slot is not walked to split it, a layer's list grows once, and a branch's reads are gathered
  into a list with room for them.

Every interaction of the instruction counts fell with it but the launch, by 1.7 to 26.9%, such as `typing-a-key` by
3%, `scrolling-the-notebook-view` by 6% and the sidebars' by 16 to 27%, so #344's figures for the Mac, taken before
this ticket merged, are from before it. What else was found and left: about an eighth of a press's instructions are
its event's own layout of the page, which the frame lays out again at its own time.

### With the polish spec built

Measured on 20 December 2026 for #701 on the branch of the polish spec (#684), at `7c106b2a` with changes to tests,
docs and the form of the code alone, on the Linux machine, one run of each command. Every budget held.

| What | Measured | Budget |
|---|---|---|
| The work for one keystroke, 95 in 100 within | 2.75 ms | 3 ms |
| A key press to its frame, 99 in 100 within | 16.12 ms | 20 ms |
| Scrolling fast, frames over 16.7 ms in 100, in the written, created and edited order | 3.55, 3.62 and 3.22 | 5 |
| Scrolling fast, the app's part of a frame at the longest | 20.7 ms | 24 ms |
| Scrolling fast, drift and paper in place of blocks | none | none |
| A sidebar's slide and fade, the app's part of a frame, 99 in 100 within | 0.86 ms | 2 ms |

A second run of typing gave 2.58 and 16.17 ms. The Mac's own budgets were not measured, as its screen was locked.

### What helps without frame layers

Measured on 26 December 2026 for #929 on the Linux machine, under the quiet lease: **one full run** of `livetree task
speed`, at f0844d30, and not the usual three. A second was stopped after its cold opens and its first scroll. Every
budget held but the one known not to, saving while a pull is applied (#271).

| Row, in milliseconds unless it says otherwise | Measured | Budget |
|---|---|---|
| The work for one keystroke, 95 in 100 | 1.22 | 3 |
| A key press to its frame, 99 in 100, and with the toolbar shown | 13.46 and 9.48 | 20 |
| Scrolling fast, frames in 100 over 16.7 ms: written, created and edited order | 1.35, 0.57, 0.44 | 5 |
| Drift while scrolling, and paper in place of blocks | 0 pixels, 0 frames | 0 |
| The app's part of a frame while scrolling fast, in the three orders | 20.2, 20.1, 18.1 | 26 |
| The strip's pan, 95 in 100 | 4.19 | 8 |
| Cold open after an install, in the three orders, and in `first-use` | 99.0, 97.5, 124.0 and 112.8 | 240 |
| Cold open, the first launch on a library file | 81.5, 84.9, 93.1 | 150 |
| Cold open, a later launch | 83.1, 80.7, 88.6 | 150 |
| Cold open after a reboot | 165.5, 168.5, 174.8 | 240 |
| Reading one screen of blocks, 95 in 100 | 0.86 | 4 |
| Saving 3 unsaved blocks, 95 in 100 | 2.05 | 3 |
| Writing a remote change of one slice, 95 in 100 | 4.07 | 8 |
| The work for one keystroke while a pull is applied, 95 in 100 | 2.40 | 3 |
| Saving while a pull is applied, 95 in 100 | **4.56** | 3, not held |
| Taking in the sync engine's messages, 95 in 100 | 1.98 | 10 |
| Scrolling the note list, 99 in 100 | 0.94 | 2 |
| Going to a note from the note list, 95 in 100 | 9.49 | 12 |
| Switching notebooks, 95 in 100 | 32.66 | 55 |
| Changing a setting the notes are laid out at, 95 in 100, over the seven settings | 6.91 to 19.54 | 25 |
| Dragging a slider over the appearance preview, 95 in 100 | 2.77 | 4 |
| Searching, 95 in 100 | 29.48 | 50 |
| Opening and closing a sidebar, 99 in 100 | 1.02 | 2 |
| A frame with one animation running, 99 in 100 | 0.028 | 0.05 |
| A frame in which nothing changed, 99 in 100 | 0.102 | 0.18 |
| No stutter on a first use, and on a later launch, the slowest frame | 23.0 and 21.3 | 33.3 |

- **The app's part of a scrolling frame went over once.** Nine scrolls earlier that day, of a build with no change
  since to what a scroll runs, took 20.4 to 22.4 ms in eight and **36.4 ms** in one, in the created order, which is
  over 26 too. What made it slow is not known, and its log was written over. None of the four scrolls since, one of
  them the second run's, at 18.1 ms, was slow.
- **The drag's budget of 4 ms was set on the layers' branch**, from three runs there. The one run here holds it, by 1.2
  ms.

`livetree task drawing-scenarios` ran once, on the same day and card:

| Scenario | Drawing, 95 in 100 within, ms | Spread | Whole refreshes long frames took |
|---|---|---|---|
| The strip's pan | 5.62 (5.77, 5.62, 5.37) | 0.40 | 0, 0, 0 |
| The notebook view's scroll | 6.23 (6.32, 6.23, 6.08) | 0.24 | 10, 6, 12 |
| The note list's scroll | 5.17 (5.17, 5.14, 5.31) | 0.17 | 0, 0, 0 |
| A sidebar sliding | 5.71 (5.72, 5.70, 5.71) | 0.02 | 0, 1, 0 |
| The toolbar's fade | 6.93 (6.93, 7.24, 6.47) | 0.76 | 0, 0, 0 |
| Typing in a note | 4.65 (4.65, 4.59, 4.79) | 0.20 | 0, 0, 0 |

### A cold open in EB Garamond

Ticket #202 bundled EB Garamond, whose 486,692 bytes every launch hashes into the layout fingerprint. On 24 December
2026, under the quiet lease with the notes in the written order, the cold open on the large generated library held its
budgets with each font chosen, the font stored in each copy of the library before its launches, by a line added for the
runs to `copy_large_library` (`xtask/src/speed/measuring.rs`) that inserts the row `(NULL, 'font', '', 'eb_garamond',
1)`, or `inter`, into `synced_settings`. Medians in milliseconds, two runs of each:

| Font | After an install, within 240 | First launch, within 150 | Later launch, within 150 | After a reboot, within 240 |
|---|---|---|---|---|
| Inter | 103.1 and 108.7 | 97.3 and 87.7 | 89.0 and 87.3 | 176.3 and 171.5 |
| EB Garamond | 108.5 and 107.7 | 95.2 and 91.5 | 90.0 and 88.3 | 218.9 and 173.8 |

Opening the library file and making the app, which hashes the fonts, took 1.0 ms in every kind of launch but the one
after a reboot. The 218.9 ms is of one run, 123.0 ms of it the wait for the first frame, before the app lays anything
out, which took 79.0 to 79.9 ms in the other three.

### A cold open in the system's font

Measured on Linux on 24 December 2026 (#709), as "A cold open in EB Garamond" above was, with the notes in the edited
order. Linux names no font of its own, so System is Inter there; for the third row a build changed for the runs named
EB Garamond's two files as the system's, which a launch then opened, as a trace of its system calls showed. Every run
held its budgets. Medians in milliseconds, two runs of each:

| Font | After an install, within 240 | First launch, within 150 | Later launch, within 150 | After a reboot, within 240 |
|---|---|---|---|---|
| Inter | 105.8 and 106.8 | 95.3 and 91.8 | 90.0 and 90.3 | 175.4 and 175.0 |
| System, as Inter | 107.8 and 136.3 | 91.0 and 97.1 | 89.9 and 89.9 | 176.4 and 178.3 |
| System, from two stand-in files | 107.5 and 106.4 | 96.6 and 96.2 | 90.3 and 90.5 | 177.0 and 177.7 |

The 136.3 ms is of launches spread from 110.1 to 205.8 ms.

On the Mac, San Francisco's own files, 7.9 and 1.1 MB, were measured on 25 December 2026 (#709) on the owner's M1 Mac,
macOS 26.6.2, on the display marked for agents, leased alone, by `docs/research/macos-scrolling/cold-open.py` as
`tools/speed-mac.sh` runs it, on the large generated library and on a copy of it with the row `(NULL, 'font', '',
'system', 1)` added to `synced_settings`, with a release build of `notebook-desktop`. The two fonts took turns, two
rounds of each. Every run held its budgets. Medians in milliseconds:

| Font | After an install, 5 launches, within 1000 | Later launch, 10 launches, within 300 |
|---|---|---|
| Inter | 547.1 and 559.9 | 260.5 and 255.4 |
| System | 543.3 and 550.3 | 262.1 and 264.6 |

One launch after an install with Inter, in the first round, took 1805.3 ms; every other launch after an install took
499.7 to 593.3 ms with System and from 526.9 ms with Inter. With System, the program had mapped `SFNSItalic.ttf` once its first frame was presented, and with Inter
it had not (`vmmap`); `SFNS.ttf` is mapped by AppKit in both.

### Opening at a new note

Ticket #962 opens the app at a new note after a time away of five minutes. Measured on Linux on 27 December 2026 under
the quiet lease, with the notes in the written order, on the large generated library, 20 launches of each kind, taken in
turn, each on a fresh copy of the library whose `saved_last_in_use` was set first, by lines added to
`xtask/src/speed/cold_open.rs` for the run. To repeat it, copy the library before every launch and run on the copy
`INSERT OR REPLACE INTO saved_last_in_use VALUES (1, <milliseconds since the Unix epoch>)`, with the time now for a
launch where one was and the time ten minutes ago for one at a new note, and set `FIRST_LAUNCHES` and `LATER_LAUNCHES`
to 20. Before is `15f06317f`, whose launches were on fresh copies too. From process start to the first presented frame,
in milliseconds, the median with the fastest and the slowest:

| | First frame presented | The app's part of it, with the launch read |
|---|---|---|
| Before, where one was | 83.0 (76.8 to 99.5) | 14.5 |
| After, where one was | 81.4 (77.0 to 86.2) | 14.7 |
| After, at a new note | 78.9 (74.5 to 95.1) | 14.8 |

So opening at a new note takes no longer, and each is within the first launch's budget, 125 ms. Instruction counts on
the test host agree: `relaunching-at-a-new-note` takes 60,829,296 and `relaunching-where-one-was` 62,210,035, since a
viewport with a blank note in it holds fewer glyphs, and `launch-to-first-frame` is 0.8% under its baseline. A
script sees the keyboard asked for in the first frame (`phone-back-after-five-minutes-opens-at-a-new-note`).

**On the Mac and in the simulator too, opening at a new note takes no longer than opening where one was** (#1020, 27
December 2026). Before is `15f06317f` of `main` and after is `39cd512e2` of `spec-sidebars`, with all of the sidebars'
work (#939) up to there and not #962 alone. The fixes of #1035 and #1036 came later and were not measured. On the M1 Mac `tools/speed-mac.sh` ran on each, and for a new note a copy
of `docs/research/macos-scrolling/cold-open.py` that wrote the row above into each copy of the library, on the display
marked for agents, leased alone, at load averages of 1.4 to 3.2, with nothing else of ours building or testing. Medians
in milliseconds, two runs of each:

| | After an install, 6 launches, within 1000 | Later launch, 10 launches, within 300 |
|---|---|---|
| Before, where one was | 443.2 and 431.1 | 220.5 and 218.6 |
| After, where one was | 487.1 and 490.6 | 218.8 and 219.8 |
| After, at a new note | 468.2 and 472.3 | 218.1 and 215.9 |

**The first launch after an install takes about 50 ms longer than on `main`**, well within its budget. All of it lies
between the graphics card being ready and the first frame presented: about 255 ms before and 300 after. A later launch
takes no longer, so it is likely the Metal shaders of what the sidebars now draw, which are compiled once after an
install. That was not traced.

In the simulator `tools/measuring-simulator.sh 3 later` ran on each, and once with a copy of the tool that wrote the
row into the library in the app's container before each launch. Three launches each, in milliseconds. Every run held
both of the simulator's frame budgets:

| | Cold open |
|---|---|
| Before, where one was | 541.4, 557.6 and 542.4 |
| After, where one was | 542.5, 545.1 and 539.5 |
| After, at a new note | 546.3, 549.8 and 528.4 |

### What made a save slower

**The search index, the change queue and the note preview, all added since #120, make a save about half as long again,
and the search index was merged inside about half of all saves** (#919, 26 December 2026). The merging now runs between
requests. The budget held in six runs at one sitting, and is not shown to hold at a sitting as slow as the slowest
before. No save waits for the disk: with `synchronous = NORMAL` a commit syncs nothing, and a trace of the program's
system calls shows none.

59b4dba4 is a commit of the frame layers' branch, whose storage was `main`'s; a save draws nothing. Its program and
#120's (a864e1233) ran in turn under the quiet lease, each on the large generated library
its own `generate-library` makes, with the anchor where `speed-saving` puts it (note 121, block 4100). `perf stat -e
cycles,task-clock,instructions` around `measure-saving <library-file>` gave the clock speed. The rows below the first
two are 59b4dba4's program on copies of its library changed with `sqlite3`: FTS5's own merging off (`INSERT INTO
block_search (block_search, rank) VALUES ('automerge', 0)`, and `'crisismerge'` at 1000), then with that also the named
triggers on a changed block or note dropped. Five runs each, 100 saves a run, at a clock speed of 0.9 to 1.3 GHz:

| Program and library | Median, ms | 95 in 100 within, ms |
|---|---|---|
| #120's | 1.22 to 1.37 | 1.31 to 1.49 |
| 59b4dba4's | 1.80 to 1.96 | 2.45 to 2.58 |
| 59b4dba4's, the index never merged | 1.73 to 1.90 | 1.97 to 2.23 |
| and without the preview's trigger | 1.66 to 1.94 | 1.86 to 2.11 |
| or without the change queue's triggers | 1.61 to 1.83 | 1.74 to 2.08 |
| or without the search index's trigger | 1.37 to 1.53 | 1.45 to 1.65 |
| or without any of the three | 1.05 to 1.17 | 1.14 to 1.25 |

- **The machine did not change.** #120's program takes 1.31 to 1.49 ms for 95 in 100 here, and took 1.26 to 1.42 in
  November.
- **The clock speed is why runs of one build differ by three times.** A save takes about the same cycles at any speed.
  With other work keeping the processor near 3 GHz, #120's program took 0.42 and 0.43 ms for 95 in 100 and 59b4dba4's
  0.79 and 0.73. Left alone, the `powersave` governor lets it fall to about 1 GHz in the 20 ms between saves. Of
  #319's runs of `speed-saving` the same day, one at 1.08 ms was a fast one, and those over 3 ms, up to 3.25, were slow
  ones in which the merging fell badly.
- **The merging made the slow end.** Each statement that writes blocks ends by adding a segment to the search index, and
  a save wrote each of its blocks with a statement of its own, so it added three. FTS5 merges four segments of a size
  into one inside the write that adds the fourth. A save wrote 16 pages of 4 KiB to the log without a merge and 20 to
  35 with one, about half of the saves.

**What changed**, in `docs/design/storage.md`, "Merging the search index": the storage thread merges between requests, a
save writes its blocks with one statement, and the connection keeps up to 256 prepared statements, where it kept
16 and prepared some again. Six turns of 59b4dba4's program with the new one, under the quiet lease, took 2.51 to 2.61 ms
against 2.10 to 2.15 for 95 in 100. The median hardly moved, 1.85 to 1.94 against 1.85 to 1.92: what is left of the
rise is the triggers' own work, which the app needs.

Six runs of `livetree task speed-saving` one after the other took 2.23, 2.29, 2.30, 2.07, 2.03 and 2.01 ms, all within
the 3 ms. The budget and the measurement are unchanged. **These runs do not show that every sitting holds.** The old
program held too at this sitting, at 2.45 to 2.61 ms, where it took up to 3.67 at earlier ones. What is shown is about
0.4 ms, or 17 in 100, less in the same sitting. Taken off 3.67 ms, that gives 3.27 or 3.05 ms, both over the 3 ms, so
`livetree task speed` may still fail on `SAVING` at the slowest sittings.

In turn with 59b4dba4, five runs each, a remote change of 16 blocks took 3.73 to 4.74 ms for 95 in 100 against 4.02 to
4.49, and nine runs of searching took 21.51 to 36.59 ms against 21.80 to 31.21. Those turns merged 16 pages at a time,
and the six runs above 4.

**A request that meets a merge.** `measure-saving` waits 20 ms before each save, so its saves never do. One step of 4
pages, timed on the storage thread in two runs of each measuring program under the quiet lease:

| Program | Steps that merged | Median, ms | 95 in 100 within, ms | Slowest, ms |
|---|---|---|---|---|
| `measure-saving` | 59 | 0.83 | 2.09 and 2.83 | 4.06 and 4.49 |
| `measure-slice-writing` | 145 | 0.70 and 0.74 | 1.44 and 1.73 | 3.48 and 11.72 |
| `measure-saving-while-pulling` | 389 | 0.53 and 0.56 | 0.81 and 0.93 | 6.00 and 6.14 |

Steps of 16 pages, tried first, in three runs of each:

| Program | Steps that merged | Median, ms | 95 in 100 within, ms | Slowest, ms |
|---|---|---|---|---|
| `measure-saving` | 29 | 1.63 to 1.84 | 5.08 to 5.45 | 14.71 to 15.39 |
| `measure-slice-writing` | 85 | 0.87 to 0.96 | 3.71 to 4.01 | 13.98 to 14.14 |
| `measure-saving-while-pulling` | 236 | 0.33 | 1.57 to 1.62 | 2.14 to 2.42 |

Three runs each of the budgets a merge could reach, 95 in 100 within: the work for one keystroke while a pull is applied
2.09, 2.00 and 2.02 ms, inside its 3; taking in the engine's messages 1.64, 1.62 and 1.64 ms, inside its 10; reading a
screen 0.85, 0.86 and 0.85 ms, inside its 4; a remote change of one slice 3.78, 4.75 and 3.67 ms, inside its 8. Saving
while a pull is applied, which is not held (#271), took 18.74, 3.68 and 3.68 ms: about three saves in 40 meet a
checkpoint of the log, 30 to 40 ms long, as with 59b4dba4.

### The drag's slow moves

Dragging a slider over the appearance preview, which #973 took out and whose budget the drag in the settings pane's
sheet now keeps, had a budget of 8 ms for 95 in 100 of its 20 moves, and some runs went over it. Since then the
measurement keeps the processor busy between the moves in place of sleeping, which the owner chose (#319), and the
budget is 4 ms. **The processor's clock speed makes those moves slow, and not the work they do** (#918, 26 December
2026, under the quiet lease). 444f3174 is a commit of `main` and 59b4dba4 one of the branch `phase-3.3-frame-layers`,
which grew from it, and the comparison looked for what the branch had made slower. The processor's counters were read
around each move. Two sets of turns were taken: 13 of 444f3174 in turn with 59b4dba4, which the table holds, with the
counters alone, and later 13 of 59b4dba4 as it is, in turn with a busy wait and with 100 moves.

To run it again, from the root of this checkout, `git worktree add --detach <folder> 59b4dba4`, then in `<folder>`:

1. `git apply <root>/docs/measuring-patches/drag-clock-speed-on-59b4dba4.patch`
2. `livetree task --heavy -- cargo build --release -p notebook-test-support --bin measure-layout-settings --bin
   generate-library`
3. `target/release/generate-library large --if-missing`, which makes the large generated library when it is missing and
   prints its path. Copy that file to `<library-file>` under `/var/tmp` before each run.
4. `livetree task -- target/release/measure-layout-settings <library-file>`, with `SPIN=1` before it for the busy wait
   and `MOVES=100` for the 100 moves.

It writes a line of counters for every change it times to standard error. The drag's moves are the last 20 lines, or
the last 100 with `MOVES=100`: the desktop's line height slider writes `line height:` too. For 444f3174 the patch is
`docs/measuring-patches/drag-counters-on-444f3174.patch`, which reads the same counters and has no switches and no time
spent on text. The table's runs of 59b4dba4 had that same change.

| Thirteen turns of 20 moves each | 444f3174 | 59b4dba4 |
|---|---|---|
| User-mode instructions of the first move, median, millions | 31.34 | 31.31 |
| User-mode instructions of each later move, all of them, millions | 22.63 to 22.68 | 22.59 to 22.64 |
| Cycles of a later move, the kernel's with them, median, millions | 10.33 | 10.29 |
| The clock speed in a later move, GHz | 1.16 to 3.61 | 1.30 to 3.61 |
| 95 in 100 within, ms, over the turns | 2.87 to 8.71 | 2.89 to 7.58 |
| Turns over 8 ms | 1 | 0 |

- **A slow move does no more work.** A later move takes about 10 million cycles, slow or fast: 3 ms at 3.4 GHz and
  8 ms at 1.3. Every move over 6 ms, 16 at 444f3174 and 15 at 59b4dba4, ran at 2.2 GHz or less, and the later ones
  among them took 9.6 to 10.3 million. Five other moves took 15 to 17 million, near full clock speed, and stayed under
  6 ms. The first move does about 40 in 100 more work, and it often meets the slowest clock speed, as low as 0.95 GHz.
- **444f3174 against 59b4dba4**: they run the same number of instructions to within 0.5 in 100, and the same cycles to
  within 1. So the code does not explain why an earlier sitting of thirteen turns each had 59b4dba4's crates over in
  four and 444f3174 in none, and in these turns the older build is the one that went over.
- **The waits between moves let the clock speed fall.** The measurement slept at least 1 ms at a time while the app
  settles, and the governor is `powersave`. With that sleep turned into a busy wait of the same length (`SPIN=1`), 95
  in 100 took 2.747 to 3.139 ms in thirteen turns, no move after the first took longer than 3.139, and the clock speed
  stayed at 3.3 GHz or more. The same program with its sleeps, in turn with it, took 3.112 to 7.576.
- **The first moves are the worst, and not the only ones.** Thirteen turns of 100 moves (`MOVES=100`) compare 20 timed
  moves with 20, so that 95 in 100 is the second slowest each time. For moves 1 to 20 it was over 8 ms in three turns,
  up to 9.098. The same 20 moves were over in none of the turns with sleeps above, where the program does the same up
  to there: turns differ that much by the clock speed alone. For the 20 after the first move it was over in none, at
  most 7.348, and for the 20 after the first two or the first five in none, at most 6.903. The clock speed also falls
  later in a drag. In one turn of the table it was 1.3 GHz at the seventh move. In the turns of 100 moves, 95 in 100
  took up to 7.354 ms for moves 41 to 60 and up to 7.444 for moves 81 to 100, and 3.113 to 7.362 over all 100.
- **What the app spends** is 80 in 100 laying out text: 18 paragraphs a move, shaped from the start though only the line
  height changed. It is the same in a fast move and a slow one, so it is not the cause, but less of it would leave more
  room at a slow clock speed.

Six runs of `livetree task speed-layout-settings` one after the other took 3.96, 6.27, **8.59**, 6.77, 7.08 and 7.43
ms, so the budget, then 8 ms, was missed in one. With the processor kept busy between the moves, one run here took 2.77
ms. The owner decided against laying out less in a move (#926).

### At a steady clock

Until 26 December 2026 the processor chose its own clock while it was measured, and clocked down between frames, so a
run timed the clock as much as the code ("What made a save slower" and "The drag's slow moves", above). Since #933
`livetree task speed` holds the `performance` power profile (`docs/machines.md`), takes one quiet lease for the whole
run and keeps the logs of its last ten runs. Three runs of every measurement, on the same machine and drivers as above
that day, set the budgets below again. Each is a fifth to a half above the slowest of the three, slow moments counted,
and tighter than it was.

| Entry in `xtask/src/speed_budgets.rs` | The three runs | Budget before | Budget |
|---|---|---|---|
| `SCROLLING_APP_PART_MILLISECONDS`, the slowest note order of each | 8.4, 12.5 and 7.0 ms | 26 ms | 18 ms |
| `STRIP_PAN` | 95 in 100 within 4.21, 4.23 and 4.21 ms | 8 ms | 6 ms |
| `COLD_OPEN_AFTER_INSTALL_MILLISECONDS`, the slowest note order of each | 119.4, 98.7 and 99.5 ms | 240 ms | 175 ms |
| `COLD_OPEN_FIRST_LAUNCH_MILLISECONDS`, the slowest note order of each | 85.4, 85.0 and 84.9 ms | 150 ms | 125 ms |
| `COLD_OPEN_LATER_LAUNCH_MILLISECONDS`, the slowest note order of each | 83.1, 80.2 and 80.7 ms | 150 ms | 120 ms |
| `READING` | 95 in 100 within 0.82, 0.81 and 0.89 ms | 4 ms | 1.3 ms |
| `SLICE_WRITING` | 95 in 100 within 1.47, 1.42 and 2.06 ms | 8 ms | 3 ms |
| `TAKING_IN_WHILE_PULLING` | 95 in 100 within 1.73, 2.96 and 1.86 ms | 10 ms | 4 ms |
| `NOTE_LIST_SCROLLING` | 99 in 100 within 1.23, 0.82 and 0.82 ms | 2 ms | 1.8 ms |
| `SWITCHING_NOTEBOOKS` | 95 in 100 within 19.98, 22.75 and 19.91 ms | 55 ms | 34 ms |
| `CHANGING_A_LAYOUT_SETTING`, the slowest setting of each | 95 in 100 within 7.43, 13.02 and 7.66 ms | 25 ms | 19 ms |
| `SEARCHING` | 95 in 100 within 21.52, 24.82 and 22.00 ms | 50 ms | 37 ms |
| `SIDEBARS` | 99 in 100 within 1.01, 0.90 and 0.98 ms | 2 ms | 1.5 ms |
| `ANIMATION_FRAME` | 99 in 100 within 0.014, 0.014 and 0.013 ms | 0.05 ms | 0.02 ms |
| `UNCHANGED_FRAME` | 99 in 100 within 0.097, 0.115 and 0.103 ms | 0.18 ms | 0.17 ms |

- The budgets the Mac app is held to as well, `TYPING_WORK`, `KEY_TO_FRAME` and `SAVING`, wait for runs there. On
  Linux a keystroke's work took 0.76, 0.81 and 0.89 ms, a key to its frame 13.7, 13.9 and 13.5 ms, and a save 0.86,
  0.74 and 0.73 ms.
- Three budgets were missed once each and stay as they are. In the second run the drag over the appearance preview took
  6.66 ms, over its 4, beside 2.80 and 2.79 in the others, and a keystroke during a pull 3.04 ms, over its 3, beside
  2.07 and 2.14. In the third a cold open after the page cache was dropped took 409 ms, over its 240, in the first note
  order and 216 ms in the second, beside 166 to 171 ms in every order of the runs before; taken again it was 167 to
  170 ms.
- The quiet lease does not hold back work started outside `livetree`, and that work can double a time. Taken a fourth
  time, every layout setting took twice as long and the drag 6.98 ms, while another project's development server
  bundled its app on every processor. Four more runs beside little other work put the drag at 3.06 to 3.36 ms, and
  twelve busy loops started beside a run put it at 4.9 ms and the font at 11 ms, from 7. The processor was not
  throttled for heat. What slowed the second and third runs was not recorded, so a measurement now logs the processors
  other work takes in each second, and its report says when they were two or more.
- A first use is held to the same limit after an install and took 111.6, 109.9 and 108.9 ms.
- A steady clock hides what a person meets when the processor has clocked down, such as the first frame after a pause.

## Instruction counts on the test host

`cargo xtask instruction-counts` counts the instructions of each user interaction on the test host under Valgrind
3.26.0's Callgrind, and the job `instruction-counts` of `.github/workflows/checks.yml` holds each count to its baseline
in `crates/notebook-test-support/instruction-counts/baseline.txt` on every pull request that changes more than docs (`docs/tasks.md`). Nothing is
timed on GitHub's runners: the counts stand in for time there, and the millisecond budgets above stay on this machine.
A count is what every thread ran inside the script's counted steps, the storage thread's SQLite work among them, and
leaves out the library made before, the launch unless the script counts from it, its `expect` steps and the runner's
checks of each frame drawn and of the app's derived values.

The baselines are the middle of three runs of the job on 10 December 2026, after #640, on GitHub's runner of 4 cores
in the checks' image, four scripts at once. The spread is the most minus the least of the runs, over the least.

| Interaction | Count on the runner | Spread over 3 runs |
|---|---|---|
| `applying-a-remote-change` | 3,427,295 | 0.15% |
| `closing-the-info-sidebar` | 32,694,794 | 0.14% |
| `closing-the-notes-sidebar` | 25,884,252 | 0.10% |
| `formatting-a-selection` | 1,181,746 | 0.00% |
| `going-to-a-note` | 17,652,606 | 0.02% |
| `launch-to-first-frame` | 60,023,011 | 0.14% |
| `opening-the-info-sidebar` | 35,508,355 | 0.08% |
| `opening-the-notes-sidebar` | 45,521,659 | 0.16% |
| `placing-the-caret` | 1,357,667 | 0.00% |
| `saving` | 4,252,061 | 0.05% |
| `scrolling-the-note-list` | 51,088,171 | 0.02% |
| `scrolling-the-notebook-view` | 71,505,556 | 0.19% |
| `searching` | 40,966,375 | 0.01% |
| `splitting-a-block` | 3,596,753 | 0.01% |
| `switching-notebooks` | 13,878,035 | 0.04% |
| `typing-a-key` | 4,369,933 | 0.05% |

`typing-a-key-in-a-long-note` came later the same day (#560; "A typed key within its budget" above).
`typing-in-an-overlay-of-views` (#759) is the budget of a letter typed into a text field of an overlay: its count held
to its baseline, since `TYPING_WORK` and `KEY_TO_FRAME` time the notebook's own text alone.
`dragging-a-slider-in-the-iphones-sheet` (#973) is three moves of a finger on the line height, with the notebook laid
out anew behind the sheet. Until #973 it was `dragging-a-slider-over-the-appearance-preview` (#710).

Until #642 the counts also held the runner's check of derived values, which works each one out again on every frame
and the app that ships never runs. That check made #595, which made the note list's look and rows derived values, look
like a growth of 9% and 13% in the scrolling scripts (#640). Counted without it on the Linux machine, #595 took
`scrolling-the-notebook-view` from 71,183,054 to 71,300,671, 0.17% more, and `scrolling-the-note-list` from 50,723,214
to 50,706,077, 0.03% less.

The first measurement, earlier that day, still counted all of the runner's checks: five runs of every script, `--runs
5`, on the runner in the job's own Ubuntu 26.04 container, four at once, and on the Linux machine twelve at once at a
load average of 7 to 16. Its counts in the checks' image, once it was built, were within 0.16% of those on the bare
container.

| Interaction | First count on the runner | Spread on the runner | Spread on the Linux machine |
|---|---|---|---|
| `applying-a-remote-change` | 4,028,356 | 0.08% | 0.04% |
| `closing-the-info-sidebar` | 102,342,849 | 0.43% | 0.14% |
| `closing-the-notes-sidebar` | 77,873,594 | 0.21% | 0.47% |
| `formatting-a-selection` | 1,602,394 | 0.00% | 0.00% |
| `going-to-a-note` | 20,691,889 | 0.02% | 0.18% |
| `launch-to-first-frame` | 61,660,199 | 0.01% | 0.11% |
| `opening-the-info-sidebar` | 124,133,161 | 0.31% | 0.05% |
| `opening-the-notes-sidebar` | 106,996,880 | 0.29% | 0.18% |
| `placing-the-caret` | 3,121,244 | 0.02% | 0.03% |
| `saving` | 6,020,890 | 0.12% | 0.07% |
| `scrolling-the-note-list` | 74,515,089 | 0.24% | 0.13% |
| `scrolling-the-notebook-view` | 111,820,406 | 0.16% | 0.14% |
| `searching` | 48,310,463 | 0.08% | 0.08% |
| `splitting-a-block` | 4,037,485 | 0.00% | 0.09% |
| `switching-notebooks` | 14,899,593 | 0.08% | 0.05% |
| `typing-a-key` | 6,066,327 | 0.07% | 0.41% |

What moves a count between runs, as each trap was looked for:

- **Threads.** The storage thread's work in a counted step comes in whole: the script's storage link waits for every
  reply, and each counted step ends 100 ms after its work, since the thread merges the search index after it has
  answered a save (#981). Until 26 December 2026 that merge fell in the count of `saving` or after it by chance, 1.4%
  apart. How its frees interleave with the main thread's moves `malloc`'s free lists, and with them `memcpy` in a
  reallocation and the cost of `malloc` itself, by up to about 0.5% of a count in a busy run, measured while the counts
  still held the runner's checks: the two scripts of the most frames and sidebars spread most. One at a time on a quiet
  machine `typing-a-key` spread 0.004% over eight runs and `scrolling-the-notebook-view` 0.004% over five; twelve at
  once, 0.03% and 0.24%. Valgrind's `--fair-sched=yes` left the spread as it was.
- **Lists that grow.** A list of drawn items that takes no room ahead grows several times as it fills, and each time
  the allocator either makes it longer where it is or copies it, by what lies behind it, which the threads' frees move
  as above. On the branch `phase-3.3-frame-layers`, on 25 December 2026, this alone moved `closing-the-info-sidebar`
  between runs of the same code: 24 runs at once on the Linux machine fell on counts about 48,000 instructions apart,
  0.8% from the least to the most, nearly all of it `memcpy` inside `realloc`, and the job counted from 12,017,456 to
  12,459,491, 3.7% (#885). Until its list took its room at once, with `DisplayList::make_room_for`, its baseline was
  the highest count seen; seven runs of the job then spread by 0.09% (#884). Here the notebook view's list still grows
  item by item: three runs on the Linux machine on 26 December 2026 spread `closing-the-info-sidebar` by 0.94% and
  `closing-the-notes-sidebar` by 0.97%, and every other interaction by at most 0.51%. So the baselines of those two are
  the highest of the three (#929).
- **The wall clock.** The test host's time is the script's and the app reads no clock of its own. The storage thread
  looks whether to checkpoint its write-ahead log after 50 ms idle by the wall clock, which the 100 ms at the end of a
  counted step brings into each step that sent it a request. The look costs one reading of the log's size, and the log
  is checkpointed there only once it is over 4 MB.
- **HashMap's random seed.** The maps of `std`'s `RandomState` hash differently each run; the difference between two
  runs' maps came to under a hundred instructions.
- **The machine.** The runner's counts are within 0.4% of this machine's, by glibc's choice of `memcpy` for each
  processor and the fonts each has: so the baselines come from the runner alone.

The gate allows 1% of growth (`xtask/src/instruction_counts/rule.rs`). With each baseline the middle of its runs, no
run measured fell more than 0.19% from its baseline (`scrolling-the-notebook-view`), so unchanged code passes. A count
may shrink by any amount: on 10 December 2026 a shrink past 1% failed too, and the small savings of several merges,
together past it, failed pushes of the phase branch that had grown nothing. A pull request that shrinks a count by much
lowers its baseline, or a later growth can take the room back unseen. To set a baseline again, put the job's line of
each count that moved from its log into a file, from the interaction's name on, and run `cargo xtask instruction-counts
--measured <file> --write "<why>"`; a change that adds a script adds its baseline the same way. A baseline is the
middle of several runs where the counts are steady, and the highest count seen where the same code spreads by about the
gate's 1% or more, until what moves the count is found. When a job ran more than once, take each run's log with `gh api
--allow-escape-sequences repos/maoniva/notebook/actions/jobs/<job>/logs`: `gh run view --job <job> --log` prints the
latest run's log for every one of them.

## A first use on Linux

Measured on 5 December 2026 by ticket #301 with `livetree task speed -- first-use-arrangements`, under the quiet
lease, on the Intel UHD 630 with Mesa's `anv` Vulkan driver in a headless GNOME Shell on Wayland with a 1920 × 1080
virtual monitor at 60 Hz, on the large generated library. Each arrangement was launched five times after an install,
with the program's cache folder emptied and with it its kept pipelines and Mesa's shader cache, each followed by a
later launch. Every launch opened the notebook at block 4,100 of the 8,200-block note, turned the wheel 120 clicks,
typed `the quick brown fox` and opened and closed the notes sidebar and then the info sidebar, 151 to 162 frames.
Each cell is the median of five launches in milliseconds, with the fastest and the slowest; a slowest frame is the
longest frame after the first, the app's part and drawing and presenting, with writing kept pipelines inside it.

| Arrangement | Cold open after an install | Slowest frame after the first, after an install | Cold open, later launch | Slowest frame after the first, later launch |
|---|---|---|---|---|
| Nothing | 175.2 (155.9 to 283.2) | 36.6 (34.1 to 45.4) | 120.7 (101.0 to 125.8) | 22.2 (20.7 to 23.0) |
| The warm-up frame | 194.7 (177.0 to 200.3) | 32.7 (21.0 to 34.9) | 114.8 (108.9 to 138.3) | 21.0 (19.8 to 24.5) |
| The kept pipelines | 174.2 (149.3 to 180.3) | 35.7 (21.0 to 37.2) | 122.0 (99.2 to 125.9) | 22.5 (19.8 to 25.9) |
| Both | 200.1 (177.4 to 200.8) | 36.7 (34.3 to 47.2) | 111.7 (103.3 to 133.7) | 20.5 (19.8 to 21.2) |

The warm-up frame took 45 to 47 ms after an install and 23 to 26 ms later; on a later launch with both, it read the 8
kept pipelines of the first. The first frame took 105 to 127 ms after an install with nothing, 79 to 81 ms after the
warm-up frame, and 33 to 53 ms on a later launch.

**Kept: nothing.** Every arrangement holds the cold open after an install, its median within 240 ms, and none keeps every frame
after the first within two refreshes (33.3 ms) after an install: in each, the notes sidebar's first opening draws one
frame of 34 to 47 ms, its app part under 1 ms, which the warm-up frame does not prevent (#497). No more complex
arrangement beats nothing by more than the spread between runs: after an install the warm-up frame's median slowest
frame is 3.9 ms under nothing's, within nothing's spread of 11.3 ms, and on a later launch, which Mesa's shader cache
already makes quick, every arrangement's slowest frame is within 20 to 26 ms. So the program draws no warm-up frame and
keeps no pipelines (`NOTEBOOK_FIRST_USE` unset), and `FIRST_USE_SLOWEST_FRAME_MILLISECONDS` is recorded as not held
until #497.

### With the app's views warmed up

Measured on 5 December 2026 by #497, three runs of `livetree task speed -- first-use-arrangements` at one sitting,
on the same machine, monitor, library and launches as above. The warm-up is now the app's own views: once the first
frame is presented, the host draws, one a step while the app is idle, display lists the app draws with its own code
(`App::warm_up_display_list`): each sidebar at three points of its slide open, wholly open and at 60, 200 and 350 ms
into its slide shut, the notes sidebar first, with a few sample notes in the note list while the notebook's notes are not read
yet. Each is drawn off the screen into a texture of the swapchain's format, at the window's size and scale. These runs
took 14 of them; the slivers below made 20, and the note order menu, a note dialog and the new note control 23.

| Run | Arrangement | Cold open after an install | Slowest frame after the first, after an install | Cold open, later launch | Slowest frame after the first, later launch |
|---|---|---|---|---|---|
| 1 | Nothing | 171.4 (156.2 to 181.0) | 33.0 (18.7 to 37.0) | 127.8 (95.4 to 128.6) | 20.1 (19.3 to 21.4) |
| 1 | The warm-up | 176.1 (147.9 to 184.1) | 21.5 (19.2 to 22.8) | 126.2 (104.4 to 129.9) | 19.7 (19.5 to 23.0) |
| 1 | The kept pipelines | 156.8 (154.4 to 181.6) | 34.5 (30.7 to 35.9) | 119.5 (95.7 to 123.0) | 20.8 (19.2 to 25.7) |
| 1 | Both | 179.6 (151.4 to 186.4) | 20.8 (19.4 to 23.4) | 122.2 (102.0 to 124.1) | 22.3 (20.6 to 25.8) |
| 2 | Nothing | 158.9 (149.2 to 173.0) | 32.6 (32.4 to 36.1) | 127.1 (123.7 to 141.5) | 21.4 (20.4 to 24.1) |
| 2 | The warm-up | 177.8 (172.3 to 178.8) | 22.1 (19.6 to 25.7) | 125.6 (100.3 to 127.8) | 19.6 (19.0 to 20.7) |
| 2 | The kept pipelines | 158.6 (156.8 to 181.2) | 35.7 (20.0 to 36.4) | 117.7 (98.2 to 125.3) | 21.1 (19.4 to 23.2) |
| 2 | Both | 157.3 (155.0 to 182.9) | 21.5 (19.6 to 23.0) | 122.3 (108.6 to 123.2) | 20.8 (19.6 to 25.7) |
| 3 | Nothing | 177.9 (158.6 to 180.3) | 33.0 (25.0 to 34.6) | 125.4 (102.1 to 126.1) | 20.8 (20.2 to 22.5) |
| 3 | The warm-up | 168.7 (157.1 to 178.8) | 20.7 (19.7 to 24.2) | 99.3 (92.5 to 127.2) | 19.9 (18.6 to 23.7) |
| 3 | The kept pipelines | 180.4 (179.7 to 183.8) | 36.6 (23.8 to 45.7) | 121.7 (96.8 to 123.6) | 20.6 (20.3 to 21.8) |
| 3 | Both | 181.3 (176.8 to 183.1) | 21.9 (19.3 to 28.2) | 99.7 (87.8 to 127.3) | 21.9 (20.0 to 23.7) |

After an install the first view's step took 13.8 to 16.1 ms and each other 0.8 to 11.6 ms; on a later launch the first
took 4.6 to 6.0 ms. `speed` names each program Ganesh compiles after the warm-up has ended: none in the warm-up's 15
launches, and two in one launch of both in the third run, a plain quad and a layer's image, each under a rectangular
clip (`docs/not-yet.md`).

**Kept: the warm-up.** It holds the slowest frame after the first after an install in all three runs, as both does,
and nothing and the kept pipelines miss it in all three; the kept pipelines add nothing to the warm-up. So the
program keeps the warm-up alone (`FirstUse::KEPT_ARRANGEMENT`), `FIRST_USE_SLOWEST_FRAME_MILLISECONDS` is held, and
`FIRST_USE_LATER_LAUNCH_SLOWEST_FRAME_MILLISECONDS` holds in every arrangement.

After these runs the warm-up's slide shut gained slivers of 4.7, 1.5 and 0.4 px at 215, 235 and 245 ms, beside
8.3 px at 200 ms and the sidebar gone at 350 ms, 20 views in all, for the frame on the Mac in which the notes sidebar
vanishes (below); a build of 18 views without the point at 350 ms was measured first. One
`first-use` run with the kept arrangement set to both, for the names of the programs, and 30 more views of the notes
sidebar sliding shut every 2 ms from 200 to 258 ms: in each of its 5 launches after an install the 0.4 px sliver
compiled the two programs the third run had compiled after the warm-up, and nothing compiled after the 18 views, nor
after the warm-up ended. Its slowest frame after the first was 25.5 ms after an install and 22.4 ms later. `first-use` runs of the warm-up alone, as the program keeps it, held both budgets with 18 views, the slowest frame after the first 19.2 ms (18.8 to 24.6) after an install and 20.0 ms (18.6 to 22.5) later, and with the 20 views, 21.0 ms (19.4 to 22.9) after an install and 20.2 ms (19.5 to 21.1) later.

`livetree task warm-up-check` on 5 December 2026 drove the 246 scripts that run on Linux, on the software driver,
with the warm-up and the programs named. With the 20 views as they stood, 144 compiled a program after the warm-up,
and 145 with no warm-up. Most were programs the warm-up had compiled, built again: Ganesh builds a program apart for
each clip, batch and render pass it is drawn under, though it stores them under one key. Drawing each view again
cut by a clip on whole pixels and one item of each kind alone left 116; the note order menu, a note dialog and the
new note control as views left 79, the toolbar's and the selection's above all (`docs/not-yet.md`).
A `first-use` run of the warm-up alone with these 23 views held both budgets, the slowest frame after the first
21.9 ms (20.1 to 25.3) after an install and 20.5 ms (18.7 to 25.7) later. Its steps took 9.4 to 25.4 ms for the first
view and 1.7 to 15.2 ms for the others.

After merging main, 261 scripts ran on Linux, and the warm-up check found 82 that compiled a program after the
warm-up. Those 82 rebuilt 108 programs, and 11 of them compiled 15 programs the warm-up never readied. The renderer
now keeps in memory, for the session, each program it compiles while it warms up, so a rebuild reads the compiled
shaders and only makes the pipeline. With it, the check found 11 scripts compiling after the warm-up. None of them
rebuilt a program; the programs they compiled are the same 15 the warm-up never readied. 109 rebuilds read the
program from memory. One script kept at most 33 programs, 149,316 bytes. Three `first-use` runs at one sitting, the
warm-up alone, held every budget:

- Slowest frame after the first, after an install: 24.8, 21.9 and 24.7 ms (medians 20.5, 20.9 and 22.8).
- Slowest frame after the first, later: 24.9, 24.1 and 23.3 ms.
- Cold open after an install: 175.7, 167.5 and 164.8 ms.

Against the three runs before, the frames are within their spread. In the last run's 10 launches, memory held at
most 27 programs, 116,608 bytes.

A 24th view then drew the toolbar and the new note control with a control hovered, held and on, and the toolbar
in a narrower room too. With it the check found 3 scripts compiling after the warm-up, none rebuilding a program
(`docs/not-yet.md`). 12 rebuilds read the program from memory, and one script kept at most 35 programs, 156,688
bytes. A `first-use` run with the 24 views held every budget. The slowest frame after the first was
22.3 ms (20.5 to 25.5) after an install and 21.9 ms (20.2 to 26.9) later, and the cold open after an install
174.7 ms.

On 30 December 2026 (#1199) the check still named `Quad + Porter Duff` in both scripts of search it was run on. It is a
program compiled in a frame of use, the first with the search field open, and the warm-up never readied it. It draws the
circle of the magnifying glass in the field: at a scale of 1 on the desktop its pen is 0.8 of a device pixel wide, and
for a curve with a pen under one pixel Skia uses this program. Without the glass the check named nothing in
`search-shows-the-notes-found-and-clears`. The same circle drawn alone at a scale of 2, as on the Mac, or at the
iPhone's size and scale of 3 needs only programs that other pictures need too. So it concerns a screen at a scale of 1.
How long it takes on a graphics card was not measured: on the software driver that frame took 12.9 ms to draw, and 10.3
ms without the glass, one run of each (`docs/not-yet.md`, the row on every view in the warm-up).

## On the Mac

Measured on 19 November 2026 by `tools/speed-mac.sh` (ticket #53) on the owner's M1 Mac, in a 1200 × 900 window on
the built-in Retina display marked for agents (60 Hz, a scale of 2, leased alone), with the same large generated
library, the program built in release and drawing on the graphics card. No key can be posted to the program from an
agent's session, so typing goes through the host's driven window: each key enters where `keyDown:` hands it on and
is followed at once by a layout pass that draws and presents its frame, and the time to the frame is to the end of
presenting into the `CAMetalLayer`, not to the glass. The same budgets apply, the ones set on Linux's graphics card since ticket #79; the cold open has none on the Mac. When this
table was measured, the budget of a key press to its frame was 16.7 ms.

| What | Entry in `xtask/src/speed_budgets.rs` | On the Mac |
|---|---|---|
| The work for one keystroke | `TYPING_WORK` | 95 in 100 within 0.45 ms; the slowest 2.48 ms |
| A key press to its frame | `KEY_TO_FRAME` | 99 in 100 within 5.99 ms, every key in one frame; the slowest 27.06 ms, of which drawing on the graphics card 24.4 ms |
| Saving 3 unsaved blocks | `SAVING` | 95 in 100 within 1.09 ms; the slowest 2.62 ms, the first save |
| Cold open, a later launch: from spawning the process to its first frame presented, the median of 10 | none | 170.2 ms, from 149.9 to 176.8; about 85 ms of it is `AppKit` launching before the window exists. A first launch, which compiles the graphics card's shaders, took 1.27 s (ADR 0010) |
| Select All in the 8,200-block note | none | 569.5 ms from the key to its frame, 559.2 ms of it handling the key |

- The driven window reads each frame it presents back from the graphics card. Until 20 November 2026 turning those
  rows from BGRA into RGBA took about 44 ms a frame in release on the M1, so between keys 50 ms apart the processor
  never went idle and kept its clocks up. Merge `0eb4981` (#111) made it take about 1 ms, and the Mac now idles
  between keys, as it does while a person types into the app, which reads nothing back. Measured on 21 and 22
  November 2026 at one sitting: the work for one keystroke 95 in 100 within 1.43 to 1.50 ms and a key press to its
  frame 99 in 100 within 17.88 to 20.90 ms (median 13.7 to 14.8 ms) on `phase-1-fixes`, every key in one frame;
  0.43 to 0.47 ms and 6.20 to 7.58 ms (median 5.3 to 5.5 ms) on the commit the table was measured at and on
  `phase-1-fixes` with the old conversion; 0.45 ms and 11.30 ms (median 5.35 ms) with the new conversion followed
  by a 44 ms busy wait. The app's own code did not slow down: the table's figures are those of a Mac kept busy.
- The time to the frame presented is not the time to the glass (`docs/research/key-to-glass.md`, 22 November 2026,
  from the drawable's presented time through a patched graphics layer, with keys sent through `keyDown:` inside the real
  program). AppKit lays a key's frame out in the turn that handled it, 0.35 ms later, and building the old renderer's scene
  takes 12 to 14.5 ms of the drawing. The window server then takes at least 16 to 17.5 ms from the present to the
  glass, and 29 to 33 typically, so a key reaches the glass a median of 47 to 50 ms after it, at the third refresh
  after the key for about half the keys and the fourth for most of the rest; an empty frame reaches it at the second
  at the soonest. Laying out at once and presenting without the transaction changed nothing.

### With Skia on Metal

Measured on 4 December 2026 by `tools/speed-mac.sh` (ticket #302) on the same M1 Mac, display and library, with
the Mac drawing with Skia's Ganesh engine on Metal and glyphs by Core Text, at a load average of 4 to 6 from other
agents' builds. The budgets are today's, set on Linux; the Mac's own with Skia, set by
[#303](https://github.com/maoniva/notebook/issues/303), follow.

| What | Entry in `xtask/src/speed_budgets.rs` | On the Mac with Skia |
|---|---|---|
| The work for one keystroke | `TYPING_WORK` | 95 in 100 within 1.59 ms, the median 1.50 ms; within its 3 ms |
| A key press to its frame | `KEY_TO_FRAME` | 99 in 100 within 14.18 ms, the median 12.14 ms, every key in one frame; the slowest 26.47 ms. Drawing on the graphics card and presenting took a median of 10.56 ms; within its 36 ms |
| Saving 3 unsaved blocks | `SAVING` | 95 in 100 within 1.77 ms; within its 3 ms |
| Cold open, a later launch, the median of 10 | none | 195.8 ms, from 192.6 to 205.2; the Metal device 23 to 25 ms on its own thread and Skia's context 27 to 29 ms on the main thread |
| Select All in the 8,200-block note | none | 542.5 ms from the key to its frame, 534.6 ms of it handling the key and 5.8 ms drawing and presenting |

- The driven window reads every frame back, and Skia's `read_pixels` waited there for the graphics card to finish the
  frame, where the old renderer's copy was read only when asked for. That wait is in the drawing time above and is not in the
  app, which reads nothing back. Since #501 the copy is read only when asked for again, after the frame is presented
  ("A key press to its frame without the read-back", below).

### The Mac's frame budgets and cold opens with Skia

Measured on 5 December 2026 by `tools/speed-mac.sh` (ticket #303), twice at one sitting, on the same M1 Mac, display
and library, at a load average of 4 to 10, most of it the owner's own apps (an audio mixer and Bluetooth near a core
each). Each run takes three scroll traces of each of three runs the app drives itself: the notebook view scrolled by
300 wheel clicks, one at each refresh, from its end; the note list scrolled by 120 wheel clicks each way; and 200 keys
typed one every third refresh. A frame's drawing is from the start of drawing it on the main thread to the graphics
card finishing it (`GPUEndTime`); a frame the graphics card never reported counts as slower than any. A refresh that
wanted a frame is one after input that drew a frame, or one the trace's frame timing counts as missed.

| What | Entry in `xtask/src/speed_budgets.rs` | Six runs of each, two sittings | Budget |
|---|---|---|---|
| A frame's drawing, the main thread and the graphics card | `MAC_FRAME_DRAWING` | 95 in 100 within 6.75 to 7.10 ms scrolling the notebook view, 7.09 to 7.49 ms scrolling the note list, 3.00 to 3.29 ms typing; the slowest frame 21.6 to 32.9 ms | 95 in 100 within 9 ms, a fifth above 7.49 ms, from the starting 8.3 ms |
| Refreshes that wanted a frame and got none | `MAC_REFRESHES_WITHOUT_A_FRAME` | 15 to 55 in 314 to 354 scrolling the notebook view, at most 15.5 in 100; 1 or 2 of 240 or 241 scrolling the note list; 1 or 2 of 201 or 202 typing | At most 19 in 100, a fifth above 15.5, from the starting 1 in 100 |
| Cold open, the first launch after an install, with the Metal shader caches emptied: the median of 5 | `MAC_COLD_OPEN_AFTER_INSTALL_MILLISECONDS` | 649.8 and 649.7 ms, from 639.4 to 1195.8; 668.5 ms by `tools/first-use-mac.sh`, slowest 1192.3 | 1000 ms, just under a half above 668.5, the slowest of the three medians |
| Cold open, a later launch: the median of 10 | `MAC_COLD_OPEN_LATER_LAUNCH_MILLISECONDS` | 203.8 and 211.2 ms, from 199.8 to 247.5 | 300 ms, a fifth above 247.5 |

- The notebook view's refreshes without a frame are not the drawing's, which held 95 in 100 within 7.10 ms there. At
  each one looked at, the trace's wheel click reached the app 12 to 13 ms after its refresh, against about 3 ms for
  the rest, so its frame came a refresh later; #501 found why ("A key press to its frame without the read-back, and
  the trace's wheel clicks", below). A trial run earlier in the ticket lost 2 of 301.
- A key press to its frame through the driven window was 99 in 100 within 50.23 ms at the first sitting and within
  22.06 ms at the second, both over `KEY_TO_FRAME`'s 20 ms, which #301 tightened from 36 ms from Linux runs; the
  work for one keystroke 2.41 and 2.37 ms, within its 3 ms. Without the read-back's wait it is within 20 ms (#501,
  below).
- The after-install cold opens' slowest, 1072.4 and 1195.8 ms, was each run's first launch; the rest took 639 to
  659 ms. Why the first is slower is not measured.

### A key press to its frame without the read-back, and the trace's wheel clicks

Measured on 5 December 2026 by `tools/speed-mac.sh` (#501), three runs at one sitting, on the same M1 Mac, display and
library, at load averages of 4.2 to 8.4 (1, 5 and 15 minutes) over the sitting. The driven window now has the
graphics card copy each frame as it is drawn and reads the copy back only when it asks for the image, after the frame
log has noted the frame presented, so the time to the frame no longer holds Skia's wait for the graphics card. The
driven window still asks for the image after every frame it presents, so it waits for the graphics card to finish
each frame before the next key: `KEY_TO_FRAME` there leaves out a frame queueing behind an earlier one the graphics
card has not finished, which the app, reading nothing back, could meet. The driven window cannot yet skip the read:
the script driver's host saves every frame presented, and reads the image through a shared borrow of the window.

| What | Entry in `xtask/src/speed_budgets.rs` | Three runs | Budget |
|---|---|---|---|
| The work for one keystroke | `TYPING_WORK` | 95 in 100 within 1.34, 1.35 and 1.17 ms, the median 1.02 ms | 3 ms |
| A key press to its frame | `KEY_TO_FRAME` | 99 in 100 within 5.79, 8.51 and 8.31 ms, the median 2.72 to 2.78 ms, every key in one frame; drawing and presenting a median of 1.64 to 1.65 ms, against 10.56 ms with the read-back | 99 in 100 within 20 ms |
| A frame's drawing | `MAC_FRAME_DRAWING` | 95 in 100 within 5.94 to 6.97 ms scrolling the notebook view, 6.39 to 6.45 ms scrolling the note list, 2.19 to 2.70 ms typing | 95 in 100 within 9 ms |
| Refreshes that wanted a frame and got none | `MAC_REFRESHES_WITHOUT_A_FRAME` | 1, 11, 18, 6, 22, 25, 5, 6 and 7 of 300 to 324 scrolling the notebook view, at most 7.7 in 100; 1 to 4 of 240 to 243 scrolling the note list; 1 to 3 of 201 to 203 typing, and 13 of 213 in one run whose slowest frame took 163 ms | At most 19 in 100, unchanged |
| Cold open, the first launch after an install, the median of 5 | `MAC_COLD_OPEN_AFTER_INSTALL_MILLISECONDS` | 748.9, 766.7 and 746.4 ms | 1000 ms |
| Cold open, a later launch, the median of 10 | `MAC_COLD_OPEN_LATER_LAUNCH_MILLISECONDS` | 212.9, 219.8 and 215.8 ms | 300 ms |

- A trial run at the same sitting, at a load average of 6.4 to 17, gave a key press to its frame 99 in 100 within
  6.28 ms, the median 2.75 ms.
- Each run ends with "cannot measure: Select All has no key pressed", as the runs of #303 did: the line that starts
  Select All is stamped by the system's clock and the key's by the frame log's, which runs about 0.5 ms behind it, so
  the key appears to come before Select All started. #502 puts both on the wall clock ("Select All timed", below).
- **Why some wheel clicks reach the app 12 to 13 ms after their refresh.** The owner's main display runs at 75 Hz
  and the display marked for agents at 60 Hz. The trace's display link reports the 60 Hz display's refreshes, 16.67
  ms apart, but its callbacks come on the 75 Hz display's beat, 13.33 ms apart: in the traces of 5 December the
  click came 2.0, 12.0, 8.6 and 5.3 ms after its refresh, over and over, drifting slowly. A click at the late
  beat is drawn and committed about 4 ms later, after the next refresh, and that refresh counts as one without a
  frame. How many clicks fall on the late beat changes from trace to trace, so a run of three traces counted 1 to 25.
- **Input from a timer standing in for a person's input waits for the same beat.** Played from a timer 1 ms after
  each refresh, outside the display cycle as a person's input would arrive, a key's frame was drawn 3 to 16 ms after
  the key and a wheel click's scroll was applied as late: AppKit's display cycle, in which the macOS host draws and
  `NSScrollView` applies a wheel's scroll, runs on the 75 Hz beat too. 109 to 124 of 334 to 348 refreshes that wanted
  a frame got none scrolling the notebook view, 134 to 194 of 309 to 389 scrolling the note list and 51 to 55 of
  about 253 typing. No person's wheel, trackpad or keyboard was measured: whether they show the same is for the owner
  to check by hand (#501). The trace therefore plays its input at the display link's callback, inside the cycle, as
  before. Neither the app's code nor the trace's makes the beat; laying out before the cycle is open question 0014.
- `MAC_REFRESHES_WITHOUT_A_FRAME` stays at 19 in 100, departing from the rule in `docs/architecture.md` ("Speed
  budgets"): "A budget is set from three runs, a fifth to a half above the slowest". These runs' slowest, 7.7 in
  100, would give 10. The count follows where the 75 Hz beat falls in each trace, not the app, and the three runs of
  one sitting miss how far it varies, so the budget is set from the slowest of five runs over two sittings: #303's two
  runs, with the same trace and the same drawing, reached 15.5 in 100, and 19 is a fifth above that. On a Mac whose window is on
  the main display the beat is the refresh and the budget could go back towards 1 in 100.

### Select All timed

Measured on 5 December 2026 by `tools/speed-mac.sh` (#502), three runs at one sitting, on the same M1 Mac, display and
library, at a load average of about 3 to 4.5 (1, 5 and 15 minutes) at its start. The frame log now times each moment
on the wall clock read as its line is written, less how long ago the moment was, where it counted on from the
program's start with the monotonic clock, which fell behind the wall clock. The line that starts Select All and the
key's are on one clock, so Select All finds its key, and each run exits 0 with every budget holding.

| What | Entry in `xtask/src/speed_budgets.rs` | Three runs | Budget |
|---|---|---|---|
| The work for one keystroke | `TYPING_WORK` | 95 in 100 within 1.62, 1.59 and 1.58 ms, the median 1.37 to 1.44 ms | 3 ms |
| A key press to its frame | `KEY_TO_FRAME` | 99 in 100 within 12.43, 8.41 and 6.79 ms, the median 3.58 to 3.85 ms, every key in one frame; drawing and presenting a median of 2.13 to 2.34 ms | 99 in 100 within 20 ms |
| Select All in the 8,200-block note, from the key to its frame | none | 538.0, 541.0 and 543.8 ms, of which handling the key 534.5, 537.4 and 539.7 ms, and its frame's app part and drawing 2.2 and 0.9, 2.5 and 1.0, and 2.1 and 1.6 ms | none |
| Saving 3 unsaved blocks | `SAVING` | 95 in 100 within 1.84, 1.80 and 1.74 ms | 3 ms |
| A frame's drawing | `MAC_FRAME_DRAWING` | 95 in 100 within 6.63 to 7.08 ms scrolling the notebook view, 6.88 to 7.08 ms scrolling the note list, 3.03 to 3.20 ms typing | 95 in 100 within 9 ms |
| Refreshes that wanted a frame and got none | `MAC_REFRESHES_WITHOUT_A_FRAME` | 45, 48, 24, 28, 48, 39, 25, 47 and 40 of 323 to 347 scrolling the notebook view, at most 13.8 in 100; 1 or 2 of 240 or 241 scrolling the note list; 1 to 3 of 201 to 203 typing | At most 19 in 100 |
| Cold open, the first launch after an install, the median of 5 | `MAC_COLD_OPEN_AFTER_INSTALL_MILLISECONDS` | 636.3, 650.1 and 631.2 ms | 1000 ms |
| Cold open, a later launch, the median of 10 | `MAC_COLD_OPEN_LATER_LAUNCH_MILLISECONDS` | 194.2, 195.7 and 196.4 ms | 300 ms |

- More refreshes went without a frame scrolling the notebook view than at #501's sitting, 24 to 48 of 323 to 347
  against at most 25: the wheel clicks that fall on the 75 Hz display's late beat change from trace to trace (#501,
  above).
- The second run's after-install cold open counted 5 launches, not 6: its fourth launch's window opened off the
  leased display and was not counted.

### A first use with Skia on Metal

Measured on 5 December 2026 by `tools/first-use-mac.sh` (ticket #303) on the same M1 Mac and display, with the large
generated library opened at block 121. Each arrangement was launched five times as the first launch after an install,
with the Metal shader caches every unbundled program shares emptied, and five times as a later launch: once for
`notebook-desktop`'s cold open, from spawning the process to its first frame presented, and once more for the script
driver's `first-use` trace, which turns the wheel, types and opens and closes each sidebar, for its slowest frame
after the first, the app's part and the drawing on the main thread. Only two arrangements exist on the Mac: Skia keeps
no pipelines on Metal (`docs/not-yet.md`), so `kept-pipelines` and `both` are the same as `nothing` and the warm-up
frame there. The cold open is the median, from the fastest to the slowest.

| Arrangement | Launch | Cold open | Slowest frame after the first, each launch |
|---|---|---|---|
| Nothing | First after an install | 668.5 ms, from 631.2 to 1192.3 | 115.7, 105.5, 107.3, 113.2, 113.8 ms |
| Nothing | Later | 215.9 ms, from 199.2 to 224.6 | 13.2, 47.8, 11.0, 16.8, 38.1 ms |
| The warm-up frame | First after an install | 750.4 ms, from 745.3 to 1178.3 | 110.9, 107.4, 122.5, 106.8, 108.5 ms |
| The warm-up frame | Later | 266.6 ms, from 261.9 to 272.4 | 9.8, 10.0, 39.4, 88.4, 116.3 ms |

- Kept: nothing, the Mac app's arrangement (`FirstUseArrangement::KEPT`, which `apps/desktop` uses). Neither arrangement holds a first use without a stutter:
  after an install the slowest frame, 105 to 123 ms, is the first opening of the notes sidebar in both, while Metal
  compiles on the main thread what Skia asks of it. The warm-up frame draws for 328 to 337 ms before the window opens
  and does not take that frame away, and it adds about 50 ms to every later launch's cold open. The stutter is held
  by #497, as on Linux (`docs/not-yet.md`).
- The notes sidebar's first opening is the second ⌘1 of the trace, since the library opens with the sidebar shown.
  In some later launches the slowest frame was that one too, 47.8 ms with nothing and 116.3 ms with the warm-up
  frame, although Metal's own cache held the shaders; why is not measured.
  The Mac ran at a load average of 5 to 7, most of it the owner's own apps (an audio mixer and Bluetooth near a core
  each).
- An earlier run on 5 December 2026 lost the warm-up frame's launches after the first two to windows that opened off
  the agent display (`docs/machines.md`); the table is from the run after, which counted all ten.

### A first use on the Mac with the app's views warmed up

Measured on 5 December 2026 by #497 with `tools/first-use-mac.sh nothing warm-up`, three runs at one sitting, on the
same Mac, display, library and launches as above, at a load average of 4.6 to 6.1. The macOS host warms up as the
Linux host does, once its first frame is presented, one of the app's 20 views a step from a run loop source while the
app wants no layout and no frame, each drawn off the screen into a texture like the layer's (`BGRA8Unorm`) at the
window's size and scale. Each cell lists each launch's slowest frame after the first, the app's part and the drawing
on the main thread, in milliseconds; the cold opens' medians were 716 to 729 ms after an install and 216 to 224 ms
later, alike in both arrangements.

| Run | Arrangement | After an install | Later |
|---|---|---|---|
| 1 | Nothing | 126.1, 114.0, 136.1, 112.5, 114.8 | 115.3, 115.6, 7.3, 10.0, 9.7 |
| 1 | The warm-up | 6.8, 34.7, 6.4, 8.8, 6.9 | 6.3, 7.8, 8.2, 37.1, 36.4 |
| 2 | Nothing | 117.2, 116.1, 114.3, 114.0, 113.7 | 173.5, 9.9, 8.3, 6.9, 40.1 |
| 2 | The warm-up | 6.7, 8.4, 6.8, 6.5, 21.2 | 13.5, 10.1, 8.7, 10.7, 8.5 |
| 3 | Nothing | 130.1, 112.4, 135.7, 119.3, 118.5 | 6.6, 7.0, 11.8, 11.0, 12.9 |
| 3 | The warm-up | 13.9, 26.7, 6.5, 12.8, 7.5 | 6.2, 10.2, 8.8, 79.4, 6.8 |

- After an install the warm-up takes away the notes sidebar's first opening's stutter: no frame's drawing is over two
  refreshes in its 15 launches, against every launch with nothing. The one frame over, 34.7 ms, was 32.8 ms of the
  app's own part late in the trace. The warm-up's steps took 117 to 124 ms for the first view and up to 65 ms for
  others while Metal compiled, on the main thread, between frames of the idle app.
- Later, four launches with nothing and one with the warm-up drew one frame of 40 to 174 ms, each the frame in which the
  notes sidebar vanishes as it slides shut, the main thread drawing it while the graphics card took about 4 ms of it.
  In the launch with the warm-up every warm-up step took 0.6 to 4.5 ms, so Metal held all 20 views' pipelines, and yet
  that frame took 79.4 ms; why is in the next section. The other two later frames over were 35.9 ms of the
  app's own part, and 36.0 ms of drawing late in the trace.
- Before the point at 350 ms joined the slivers, a build of 18 views drew that vanishing frame in 41 to 58 ms in all 15
  launches after an install of three runs; the build of 14 views, without the slivers, in 1 of 5 (78.0 ms).

### The frame in which the notes sidebar vanishes, on the Mac

Measured on 6 December 2026 by #497 with `tools/first-use-mac.sh nothing warm-up`, on the same Mac, display, library
and launches as above, at a load average of 3.5 to 11 while the owner used the Mac. That frame's time was Metal
compiling a program on the main thread inside Skia's flush: timed inside the frame, the flush took 107 ms of a 107 ms
frame, and `sample` of later launches found `MTLCompilerScheduler::buildRequest` in 72 to 99 samples of each launch
that stuttered and in none of the others. Each frame of the sidebar sliding shut cut its content with an antialiased
clip at a new fractional edge, so Ganesh drew the edge with a coverage program for each kind of draw it crossed
(`... + Blend + Rect`), which a launch needed or not by where its frames fell, so Metal's shader cache, filled by the
launch before, often lacked one. A clip with square corners is now drawn without antialiasing, on whole device pixels,
which Ganesh cuts with the scissor (0196f068 and the commit before it). Each cell lists each launch's slowest frame after
the first, the app's part and the drawing on the main thread, in milliseconds.

| Build | Run | Arrangement | After an install | Later |
|---|---|---|---|---|
| Before, 047ca2c7 | 1 | Nothing | 109.9, 106.6, 119.0, 118.1, 105.7 | 12.2, 12.1, 14.7, 40.6, 10.6 |
| Before, 047ca2c7 | 1 | The warm-up | 9.4, 7.8, 7.4, 7.2, 8.7 | 6.3, 80.9, 7.2, 6.4, 8.2 |
| Square clips without antialiasing | 1 | Nothing | 61.0, 111.2, 61.1, 85.9, 64.6 | 9.0, 123.4, 8.6, 8.2, 8.2 |
| Square clips without antialiasing | 1 | The warm-up | 7.9, 10.7, 11.3, 11.8, 11.8 | 13.3, 6.8, 10.3, 13.7, 6.2 |
| Square clips without antialiasing | 2 | Nothing | 73.3, 62.5, 63.3, 67.7, 62.1 | 6.5, 9.6, 14.6, 8.1, 8.1 |
| Square clips without antialiasing | 2 | The warm-up | 10.2, 6.8, 8.1, 9.1, 10.5 | 10.3, 5.8, 13.0, 14.9, 12.2 |
| Square clips without antialiasing | 3 | Nothing | 60.1, 59.8, 70.8, 59.7, 59.9 | 11.3, 12.6, 46.3, 7.0, 6.9 |
| Square clips without antialiasing | 3 | The warm-up | 37.6, 13.6, 6.4, 6.6, 8.7 | 8.5, 10.2, 11.0, 7.5, 6.2 |
| With the warm-up's new views, 44826f8d | 1 | Nothing | 69.9, 60.3, 59.8, 69.7, 60.9 | 7.3, 8.9, 7.7, 9.9, 11.4 |
| With the warm-up's new views, 44826f8d | 1 | The warm-up | 8.0, 9.6, 6.5, 9.0, 10.1 | 10.3, 12.9, 82.2, 6.6, 10.3 |
| With the warm-up's new views, 44826f8d | 2 | Nothing | 72.8, 127.0, 74.2, 93.8, 66.2 | 6.8, 6.7, 49.1, 10.4, 13.3 |
| With the warm-up's new views, 44826f8d | 2 | The warm-up | 7.9, 9.6, 8.5, 6.6, 8.7 | 142.8, 8.1, 12.8, 6.1, 10.8 |
| With the warm-up's new views, 44826f8d | 3 | Nothing | 69.6, 60.5, 61.4, 71.7, 61.7 | 13.4, 7.4, 10.7, 7.6, 7.9 |
| With the warm-up's new views, 44826f8d | 3 | The warm-up | 6.1, 6.5, 10.6, 16.2, 14.8 | 6.8, 8.3, 9.6, 8.8, 9.4 |
| Clips on whole device pixels, 0196f068 | 1 | Nothing | 95.7, 74.0, 89.3, 86.0, 84.5 | 12.7, 10.6, 9.8, 11.7, 13.5 |
| Clips on whole device pixels, 0196f068 | 1 | The warm-up | 10.8, 8.9, 31.3, 8.2, 31.3 | 27.4, 10.3, 13.6, 20.7, 28.8 |
| Clips on whole device pixels, 0196f068 | 2 | Nothing | 98.8, 86.0, 98.9, 80.2, 65.6 | 17.3, 11.2, 9.6, 25.3, 6.7 |
| Clips on whole device pixels, 0196f068 | 2 | The warm-up | 9.8, 8.4, 8.4, 7.1, 14.9 | 9.6, 27.6, 38.4, 23.8, 16.5 |
| Clips on whole device pixels, 0196f068 | 3 | Nothing | 61.6, 72.1, 60.7, 63.6, 66.8 | 6.1, 11.7, 46.8, 16.6, 13.9 |
| Clips on whole device pixels, 0196f068 | 3 | The warm-up | 5.9, 13.6, 6.3, 6.6, 46.5 | 5.5, 79.5, 6.2, 13.4, 5.9 |

- With nothing, the slowest frame after an install fell from 106 to 136 ms to 60 to 127 ms, the sidebar's first
  opening asking for fewer programs.
- Later launches over two refreshes: before, 4 of 15 with nothing and 1 of 15 with the warm-up in the runs above it and
  1 and 1 of 5 here; in a loop of later launches with nothing, 1 of 8, 2 of 6, 1 of 6, 3 of 10 and 5 of 10, against
  1 of 10 with square clips snapped to whole pixels. Since: 4 of 45 with nothing and 4 of 45 with the warm-up.
- The frame still stalls on about one later launch in ten to fifteen. In a loop of 12 later launches of 0196f068 with
  the warm-up under `sample`, the one launch with that frame over, 67.6 ms, spent 42 samples in
  `MTLCompilerScheduler::buildRequest` under a `FillRectOp`'s pipeline and `newLibraryWithSource`; the other, 37.2 ms
  in the sidebar's opening, compiled nothing. Which program it is is not known: Ganesh names its programs only on
  Vulkan, where `livetree task warm-up-check` finds none compiled after the warm-up in the sidebar closing, at scale 1
  or 2 (`docs/not-yet.md`).
- On Linux, `livetree task speed-first-use` with 0196f068 held every budget: the cold open after an install 179.7 ms
  (158.3 to 201.7), the slowest frame after the first 21.9 ms (21.7 to 24.0) after an install and 19.9 ms (18.3 to 21.2)
  later, with no program compiled after the warm-up seen.

### With the sidebars, the strip and the toolbar on the component kit

Measured on 7 December 2026 by `tools/speed-mac.sh` (#338), three runs at one sitting, on the same M1 Mac, display and
library, at commit `f9d23e8a` of `phase-3.2-component-kit`: the notes sidebar, the info sidebar, the strip and the
toolbar drawn by the kit's views, the rest of the app still the controls from before them. The load average was 2.8 to
4.7 at the end of each run, falling from 10 over the sitting (1 and 15 minutes). Every run exited 0 with every budget
holding.

| What | Entry in `xtask/src/speed_budgets.rs` | Three runs | Budget |
|---|---|---|---|
| The work for one keystroke | `TYPING_WORK` | 95 in 100 within 2.62, 2.61 and 2.53 ms, the median 2.39 to 2.46 ms | 3 ms |
| A key press to its frame | `KEY_TO_FRAME` | 99 in 100 within 5.33, 5.57 and 5.50 ms, the median 4.76 to 4.87 ms, every key in one frame | 99 in 100 within 20 ms |
| Select All in the 8,200-block note, from the key to its frame | none | 550.8, 549.7 and 547.5 ms, of which handling the key 547.2, 546.4 and 544.3 ms, and its frame's app part 2.2 or 2.3 ms and drawing 0.9 ms | none |
| Saving 3 unsaved blocks | `SAVING` | 95 in 100 within 1.47, 1.53 and 1.57 ms | 3 ms |
| A frame's drawing | `MAC_FRAME_DRAWING` | 95 in 100 within 6.40 to 6.61 ms scrolling the notebook view, 6.56 to 6.80 ms scrolling the note list, 3.00 to 3.16 ms typing | 95 in 100 within 9 ms |
| Refreshes that wanted a frame and got none | `MAC_REFRESHES_WITHOUT_A_FRAME` | 38, 32, 32, 53, 33, 33, 57, 42 and 19 of 318 to 356 scrolling the notebook view, at most 16.0 in 100; 1 of 240 scrolling the note list; 1 or 2 of 201 or 202 typing | At most 19 in 100 |
| Cold open, the first launch after an install, the median of 6 | `MAC_COLD_OPEN_AFTER_INSTALL_MILLISECONDS` | 627.2, 622.6 and 624.5 ms | 1000 ms |
| Cold open, a later launch, the median of 10 | `MAC_COLD_OPEN_LATER_LAUNCH_MILLISECONDS` | 189.3, 189.5 and 189.5 ms | 300 ms |

- The work for one keystroke is slower than at #502's sitting, 2.53 to 2.62 ms for 95 in 100 against 1.58 to 1.62,
  and still within its 3 ms; the rest are about the same or faster. Which part of a key's work grew is not measured:
  the toolbar, which a key hides, is the kit's views since #337, and a frame of the kit's app stamps the interface
  model's values.
- The notebook view's refreshes without a frame, at most 16.0 in 100 against #502's 13.8, follow where the wheel
  clicks fall on the 75 Hz display's beat (#501, above).
- One more run after #338's fix, in which a layer holding controls from before the kit's views keeps its content
  number while they draw the same items, so that the host skips presenting again a frame equal to the last, held every
  budget: the work for one keystroke 95 in 100 within 2.63 ms, a key press to its frame 99 in 100 within 8.06 ms,
  saving within 1.54 ms, a frame's drawing within 6.29 to 6.73 ms, 48, 29 and 34 refreshes without a frame of 328 to
  347 scrolling the notebook view, and cold opens of 620.9 and 189.0 ms.

### With every screen on the component kit and the old controls deleted

Measured on 10 December 2026 by `tools/speed-mac.sh` (#344), three runs at one sitting, on the same M1 Mac, display
and library, at commit `ffa5e9ac` of `phase-3.2-component-kit`'s ticket #344: every screen the kit's views, the
platform's views slots in one display list. The load average was 3.5 before the runs and 2.9 after them. Every run
exited 0 with every budget holding. The three `MAC_SCROLLING_*` budgets, which #75 set against `NSTextView`, were not
measured again. `livetree task drive` at the same commit passed 191 scripts on the Mac app and failed none, with 382 not
run there.

| What | Entry in `xtask/src/speed_budgets.rs` | Three runs | Budget |
|---|---|---|---|
| The work for one keystroke | `TYPING_WORK` | 95 in 100 within 2.03, 1.73 and 1.92 ms, the median 1.50 to 1.54 ms | 3 ms |
| A key press to its frame | `KEY_TO_FRAME` | 99 in 100 within 6.08, 5.18 and 6.07 ms, the median 3.80 to 3.99 ms, every key in one frame | 99 in 100 within 20 ms |
| Select All in the 8,200-block note, from the key to its frame | none | 543.1, 550.3 and 542.7 ms, of which handling the key 540.8, 548.0 and 540.4 ms, and its frame's app part 0.6 ms and drawing 1.5 or 1.6 ms | none |
| Saving 3 unsaved blocks | `SAVING` | 95 in 100 within 2.27, 2.24 and 2.12 ms | 3 ms |
| A frame's drawing | `MAC_FRAME_DRAWING` | 95 in 100 within 6.52 to 6.82 ms scrolling the notebook view, 6.76 to 6.84 ms scrolling the note list, 3.01 to 3.20 ms typing | 95 in 100 within 9 ms |
| Refreshes that wanted a frame and got none | `MAC_REFRESHES_WITHOUT_A_FRAME` | 37, 49, 31, 38, 41, 47, 23, 11 and 31 of 310 to 348 scrolling the notebook view, at most 14.1 in 100; 1 of 240 scrolling the note list; 1 or 2 of 201 or 202 typing | At most 19 in 100 |
| Cold open, the first launch after an install, the median of 6 | `MAC_COLD_OPEN_AFTER_INSTALL_MILLISECONDS` | 411.9, 416.8 and 424.5 ms | 1000 ms |
| Cold open, a later launch, the median of 10 | `MAC_COLD_OPEN_LATER_LAUNCH_MILLISECONDS` | 188.1, 191.3 and 187.2 ms | 300 ms |

- About what #560 measured before it on the same Mac: the work for one keystroke 1.68 to 2.11 ms, a key press to its
  frame 5.45 to 6.36, saving 2.10 to 2.26, a frame's drawing at most 6.93, at most 13.8 refreshes in 100 without a
  frame, and cold opens of 413 to 415 and 187 to 188 ms.
- The work for one keystroke is back near #502's 1.58 to 1.62 ms, from the 2.53 to 2.62 of #338's runs, above, and the
  first launch after an install opens in about two thirds of the 623 to 627 ms those took. No part of either was
  measured apart here.

After #675's cut of the kit's walks, #678 ran the Mac's and the simulator's scripts again and measured no budget. The
Mac app and the iPhone app built on Linux first. On 10 December, at `6be6e8cc`, the merge of #675, `drive` passed 192
scripts on the Mac app and failed none, with 382 not run there, and all 26 of the simulator's text input scenarios
ran: 23 as expected, s25 and s26 among them, and s10 only after one run that ended with no state (#525); s1, s7 and
s21 differed as they did for #344 (`docs/research/ios-text-input.md`). On 11 December, at `32afc962`, which adds
#678's fix of a long notebook name on the strip, `drive` passed 192 and failed none, with 383 not run, and s24, s25
and s26 passed again.

### The Mac window's own buttons and edge fading

Measured on 20 December 2026 for #689 on macOS 26.6.2 with a throwaway program running the app in release on an empty
library, on the agent display, a key and a mouse move sent inside the program. Each fade changed the buttons, the rim in
the window's shadow and the line along the top once a frame. "Without" is the same program leaving all three alone.

| Fade | Frames | Longest gap between two frames | Median gap | One change, mean and worst |
|---|---|---|---|---|
| The pointer leaves the group, 1 to 0.3 | 32 | 13.7 ms | 13.3 ms | 0.90 and 1.84 ms |
| The same, without | 32 | 13.6 ms | 13.3 ms | |
| Typing, all the chrome to 0 | 29 | 14.1 ms | 13.3 ms | 0.82 and 1.78 ms |
| The same, without | 31 | 18.1 ms | 13.2 ms | |

A second run with it gave 15.2 and 17.8 ms for the longest gaps and 4.84 ms for the worst change. The edge's brightness
on the sides in dark was 46, 14 and 0 at opacities of 1, 0.3 and 0, and the line along the top 88, 28 and 0. Not seen:
whether the edge flickers to a person's eye.

The budget of a sidebar's fade is `SIDEBARS`, 99 in 100 frames within 2 ms (1.5 ms since #933), which counts the app's part alone on the
test host on Linux. No budget covers a fade on the Mac. In the first run the app's part held those 2 ms there too: a
median of 0.38 ms and 99 in 100 within 1.58 ms over the 184 frames the run drew. In 92 more the app's picture had not
changed, so nothing was drawn, but the window's chrome could still change, which is why the changes outnumber the frames
drawn. The host's change of the window comes on top
and is in no budget: 217 of 221 changes in that run took under 2 ms and 208 of 221 in the second, so 96 in 100 of the
two together, which would miss a budget of 99 in 100 within 2 ms. The edge fades all the same, because the gaps between
frames in the table were no longer with the changes than without, but for 0.1 ms in the first fade.

### The platform's menus beside the kit's

One run of `tools/menu-openings-mac.sh` on 28 December 2026 (#970), on macOS 26.6.2, with five launches of each way and
eleven openings in each, at 60 Hz and a load of 2.0 to 2.5. The times are to a menu's first sight after the click, with
the least and the most.

| | The platform's menu | The kit's |
|---|---|---|
| First sight, a launch's first opening | 81.8 ms (70.7 to 98.2) | 16.5 ms (14.0 to 18.2) |
| First sight, the 50 later openings | 53.4 ms (38.9 to 77.6) | 6.5 ms (3.6 to 8.7) |

It is one run, not repeated, with two cautions:

- It measured one menu, the note list filter's.
- The Mac was not quiet: another agent's simulator scenarios started at about its last launches.

The owner saw these figures and decided on 28 December 2026 that native menus are used and their speed is not measured
further (#1078).

## In the iOS simulator

Measured on 20 November 2026 by ticket #55 on the owner's M1 Mac, in the iOS 26.5 simulator's iPhone 17 Pro
(402 × 874 points, a scale of 3), with the large generated library, at the text size of 17 the app opens at on iOS,
the program built in release and drawing on the graphics card, from the frame log (`NOTEBOOK_FRAME_LOG`). The keys
were typed through the simulator's hardware keyboard (idb), so each reached the app through UIKit's `insertText:`,
and the time to its frame is from that call to the end of presenting into the `CAMetalLayer` in the next layout
pass, which UIKit runs at its next screen refresh, not to the glass. A simulator is not a phone, so these are not
budgets; the same budgets as on the Mac are set beside them, and the table names them.

| What | Entry in `xtask/src/speed_budgets.rs` | In the simulator |
|---|---|---|
| A key press to its frame | none, beside `KEY_TO_FRAME` | 99 in 100 within 21.0 ms over 175 keys, the median 16.3 ms and 95 in 100 within 18.7 ms, each in one frame; the slowest 40.6 ms. The frame itself takes a median of 0.06 ms of the app's and 3.4 ms of drawing on the graphics card (95 in 100 within 4.0 ms): the rest is waiting for UIKit's next layout pass |
| Cold open, a later launch: from the process starting to its first frame presented | none | 506.1 to 526.1 ms over nine launches, about 410 ms of it UIKit launching the app before the scene exists, 15 to 20 ms from the scene's window to the first frame |
| Cold open, a first launch after installing: the same, while the graphics card compiles its shaders | none | 1.75, 1.98 and 1.75 s over three installs, of which the shaders 1.66 to 1.87 s (ADR 0010); the simulator's Metal device runs the old renderer with no patch |

- Since 22 November 2026 a turn in which the person typed runs the layout pass before Core Animation commits
  (`host_ios::TypingTurn`), rather than at UIKit's next update, which came a median of 16.2 ms after the key. The key
  to its frame presented went from a median of 19.2 to 19.5 ms to 11.8 to 11.9 ms over three runs of 200 keys
  typed 40 to 70 ms apart, 99 in 100 within 30.9 to 35.5 ms. The commit that carries the frame targets the refresh
  after the key for 95 keys in 100, against 1 to 2 before (`docs/research/key-to-glass.md`). The table's figures are
  from before the change.

### The measuring build's frames

Measured on 5 December 2026 by ticket #304 on the owner's M1 Mac (macOS 26.6.2), in the iOS 26.5 simulator's
iPhone 17 Pro (`iPhone18,1`, 402 × 874 points, a scale of 3, 60 refreshes a second), by three runs of
`tools/measuring-simulator.sh` at commit 53d35aaf: the measuring build driving itself, built in release, Skia on
Metal, the large generated library, each run a first launch after installing. Each run passed every section, the
pans of the strip, the scrolls of the notebook view and the note list, typing and Skia's test draw, posted all six
parts and the whole to the listener, and recorded no problem. The arrangement for a first use was the kept one,
`nothing`, and each run's frame log shows 0 warm-up frames drawn. The two budgets hold the app's own sections, 41 of
them in each run, and not the test draw.

| What | Entry in `xtask/src/speed_budgets.rs` | Three runs |
|---|---|---|
| Each frame's drawing, the main thread and the graphics card together, 95 in 100 within | `SIMULATOR_FRAME_DRAWING`, 6 ms | 4.330, 4.326 and 4.364 ms over 2207, 2205 and 2212 frames, none lost or unreported; the slowest frame 286 to 290 ms |
| Refreshes that wanted a frame and got none, of those that wanted one | `SIMULATOR_REFRESHES_WITHOUT_A_FRAME`, 2 in 100 | 33 of 2222, 33 of 2220 and 33 of 2228, 1.49 in 100 at most |
| Cold open, a first launch after installing: from the program starting to its first frame presented | none | 1951.6, 1192.8 and 1209.9 ms |
| Footprint at rest, and at rest after the test draw | none | 40.0 to 40.3 MB, and 58.4 to 60.2 MB |

- Each budget is a fifth to a half above the slowest run: 6 ms is 1.37 times 4.364 ms, and 2 in 100 is 1.35 times
  1.49 in 100. Before these runs both held the Mac's starting values, 8.3 ms and 1 in 100, which the refreshes
  measured here are over.
- The same 33 refreshes went without a frame in every run, so they come from the pass's steps rather than from
  noise; which steps was not looked into.

### A first use in the simulator with the app's views warmed up

Measured on 6 December 2026 by #508 on the same M1 Mac, in the iOS 26.5 simulator's iPhone 17 Pro, by
`tools/measuring-simulator.sh 3` and `tools/measuring-simulator.sh 3 later`, each with `NOTEBOOK_FIRST_USE` set to
`nothing` and to `warm-up`: the measuring build driving itself through its whole pass, built in release, Skia on
Metal, the large generated library. A run after an install is installed for it and uninstalled after, so that Metal's
cache in the app's container starts empty; a later run launches a bundle installed once and launched once through a
pass that is not counted. The iOS host warms up as the macOS host does, once its first frame is presented, one of the
app's 24 views a step from a run loop source while the scroll view is settled, its scene seen, and the app wants no
layout and no frame, each drawn off the screen into a texture like the layer's at the view's size and scale. Each
cell lists each run's slowest frame on the main thread, the app's part and the drawing there; the first pan to the
notes sidebar, its first opening, was the slowest frame of every run after an install.

| Arrangement | Launch | The notes sidebar's first opening | Slowest frame after the first | Cold open | Slowest warm-up step |
|---|---|---|---|---|---|
| Nothing | After an install | 265.2, 254.1, 254.6 ms | the same | 1504.4, 1029.4, 1033.6 ms | none taken |
| Nothing | Later | 10.8, 11.8, 10.7 ms | 12.9, 12.4, 10.7 ms | 554.7, 556.6, 561.3 ms | none taken |
| The warm-up | After an install | 48.6, 47.0, 47.9 ms | the same | 1217.1, 1042.3, 1042.1 ms | 494.3, 454.1, 459.2 ms |
| The warm-up | Later | 6.8, 7.2, 6.9 ms | 9.0, 11.9, 9.8 ms | 588.8, 567.2, 552.9 ms | 11.7, 12.1, 11.8 ms |

- Every run held both of the simulator's frame budgets: 95 in 100 frames drew within 4.480 to 4.877 ms, and at most
  44 of 2237 refreshes that wanted a frame got none.
- After an install the warm-up takes the notes sidebar's first opening from about 255 ms to about 48 ms, which is
  still over two refreshes (33.3 ms), so it does not hold a first use without a stutter in the simulator, and no
  budget is set for one (`docs/not-yet.md`). The warm-up is kept, `FirstUseArrangement::KEPT` as on Linux and the
  Mac, since it takes away four fifths of that frame.
- A step blocks the main thread while it draws, so a touch that lands during it waits. After an install the steps
  took 615 to 670 ms in all, between 0.8 and 2.1 s after the program started, almost all of it in two views: the
  last, the controls over the open notes sidebar hovered, held and on, 454 to 494 ms, and the one before it, the new
  note control, 131 to 146 ms. The other 22 views took 1 to 4 ms each, about what a view already compiled takes; 20 of
  them are the sidebars' slides of Linux and the Mac, and whether those show on iOS what a pan of the strip shows is
  not checked. On a later launch the steps took 42 to 44 ms in all, the slowest 12.1 ms.
- A simulator is not a phone: no run on the iPhone measured a first use, which the owner tries on the phone.

### The warm-up's looks a step each in the simulator

Measured on 6 December 2026 by #517, as above, with `NOTEBOOK_FIRST_USE` set to `warm-up`: three runs after an
install and three later. The two costly views are now a step for each look a pointer of the host can show. Where the
pointer is a finger, as on iOS, the warm-up draws the new note row fading and pulled on, which is what a finger's pull
shows, and the toolbar with its controls on, in half its room and with a control held: 27 views. Elsewhere it draws
the new note control wholly shown, fading, hovered and held, and the toolbar's looks with a control hovered too: 30
views. Linux and the Mac were not measured again.

| Launch | The notes sidebar's first opening | Slowest frame after the first | Cold open | The warm-up's steps in all |
|---|---|---|---|---|
| After an install | 49.7, 49.9, 46.3 ms | the same | 1345.6, 1027.0, 1028.2 ms | 621.3, 618.8, 596.7 ms |
| Later | 6.1, 6.5, 7.7 ms | 10.8, 10.1, 8.5 ms | 552.0, 549.4, 561.0 ms | 48.4, 50.0, 48.9 ms |

| Step after an install, in the three runs | Took | Its slowest draws, each alone, in three runs of the probe |
|---|---|---|
| The 22 views before: the sidebars' slides, the note order menu and a note dialog | 0.8 to 3.7 ms each | |
| The new note row fading | 124.6, 131.8, 164.0 ms | its shadow 96.4, 99.2, 118.9 ms; its fill 32.0, 32.0, 30.2 ms |
| The new note row pulled on | 38.7, 37.0, 40.3 ms | its control's fill, on, 42.6, 32.1, 28.5 ms, of items adding up to 46.9, 36.8, 33.3 ms |
| The toolbar with its controls on | 420.5, 413.4, 356.0 ms | its shadow 336.7, 326.6, 283.8 ms; its edge 42.2, 41.9, 41.8 ms; one control's path 26.1, 26.7, 26.1 ms |
| The toolbar in half its room | 5.2, 5.4, 4.0 ms | none over 0.9 ms |
| The toolbar with a control held | 3.8, 3.5, 2.9 ms | none over 0.9 ms |

- Every run held both of the simulator's frame budgets: 95 in 100 frames drew within 4.396 to 4.560 ms, and at most
  19 of 2233 refreshes that wanted a frame got none.
- The notes sidebar's first opening took 46.3 to 49.9 ms, against #508's 47.0 to 48.6 ms: two of the three runs
  were above #508's range, the slowest by 1.3 ms. An earlier build of this ticket, with the held look and no pulled
  one, took 44.9, 47.9 and 48.5 ms. Three runs cannot tell 1 ms from the spread between runs, so the opening is
  judged about 48 ms as before, not shown to be no slower.
- The steps after an install took 597 to 621 ms in all, between 1.2 and 2.2 s after the program started, against 615
  to 670 ms before: splitting the views moved the time between steps but took none away. On a later launch no step
  took over 9.6 ms, so the time after an install is Metal compiling programs, which it keeps in the app's container
  for the next launch. A later launch's steps took 48 to 50 ms in all against 42 to 44 ms before, since each of the
  three more steps draws the whole frame under its look again, 2 to 5 ms each.
- The probe, commit `c51615a8` on the local branch `ios-warm-up-item-probe`, warmed each look up one item a step
  before the steps above, in the same order. For each look a finger shows, past the 22 views, it drew the look's
  display list into a list of its own and gave each item a step: an item alone, and an item inside a round clip or a
  fade alone in a copy of that clip or fade, its own items split the same way. A look's items add up to about its
  step, 136 to 157 ms for the row fading, 33 to 47 ms for the row pulled on, where the fill alone varied from 28.5 to
  42.6 ms between runs, and 366 to 418 ms for the toolbar; every item of the 122 not in the table took under 3.1 ms.
  Each step over one refresh, 16.7 ms, is so because of draws that each take over a refresh alone, so the cost is
  the programs themselves: no split of the views can bring a step under a refresh. A split could take the toolbar's
  edge and path into steps of their own, about 68 ms off its step, and the row fading's fill, about 30 ms off its;
  but the toolbar's shadow, one draw of 284 to 337 ms, is the floor, and the gains were left for that reason.
- Cheap views come first: the 22 views of 1 to 4 ms, then the new note row's looks, then the toolbar's. The
  toolbar in half its room and with a control held are cheap because they come after the toolbar with its controls
  on, which compiled the shadow and edge they share, and the row pulled on is cheaper than the row fading because the
  fading step compiled the shadow both draw: inferences, since no run put them first. On iOS the toolbar is as wide as
  its room, which nothing narrows on an iPhone, and the step in half its room compiled nothing new in the simulator,
  so the warm-up leaves it out where the pointer is a finger (`docs/not-yet.md`).
- An earlier probe on the build before the pulled look, which drew the toolbar's items before the new note
  control's, measured the toolbar's shadow alone at 383.3 and 370.4 ms; its items added up to more than the toolbar's
  step there, because they paid for programs that the new note control's steps had compiled before it in the real
  order.

#### The first opening against #508's warm-up, back to back

Measured on 6 December 2026 by #517 on the same simulator, with `NOTEBOOK_FIRST_USE` set to `warm-up`, five runs
after an install of `main` at `afc464b0`, #508's warm-up of 24 views, and straight after them five of this ticket's
build at `08373f3c`, its 26 views, with the toolbar in half its room left out where the pointer is a finger. Two of
the owner's programs held a core each throughout, at load averages of 5 to 10 when looked at.

| Build | The notes sidebar's first opening | The warm-up's steps in all | Its steps over a refresh |
|---|---|---|---|
| `main`, 24 views | 55.0, 47.7, 46.9, 49.4, 47.4 ms | 625.5, 750.2, 611.2, 600.7, 623.7 ms | the new note control 135 to 154 ms; the controls hovered, held and on 439 to 565 ms |
| #517, 26 views | 47.5, 49.4, 46.1, 47.6, 47.2 ms | 607.6, 695.7, 600.1, 601.3, 613.4 ms | the new note row fading 125 to 144 ms; pulled on 35 to 38 ms; the toolbar with its controls on 406 to 483 ms |

- The first opening's middle run was 47.7 ms on `main` and 47.5 ms on #517, and each build's runs spread over more
  than the 0.2 ms between them: 46.9 to 55.0 ms and 46.1 to 49.4 ms. The three runs above of 46.3 to 49.9 ms are
  within that spread, so the opening is no slower than #508's: what differs between the builds is the noise between
  runs. In five runs of this build just before these, while the Mac was busier, it took 48.8, 59.5, 56.8 and
  47.3 ms, and the fifth sent no post in time: the slow runs come with load, on either build.
- Every run held both of the simulator's frame budgets: 95 in 100 frames drew within 4.473 to 4.581 ms, and at most
  19 of 2236 refreshes that wanted a frame got none.
- Three steps of #517's warm-up still hold the main thread past a refresh, the same three looks as in the table
  above; its slowest step was 32 to 82 ms shorter than `main`'s, run for run in the order they ran.
  A later launch's steps took 43.8, 48.3 and 45.7 ms in all, none over 10.4 ms.

### The shadow drawn from an image in the simulator

Measured on 6 December 2026 by #521 on the same simulator, with `NOTEBOOK_FIRST_USE` set to `warm-up`, three runs
after an install of this ticket's build at `498184d1`, whose shadows are drawn from an image blurred on the processor
and kept (`drawing-skia`, `ShadowImages`). On Ganesh a rounded rectangle's blurred shadow compiled seven programs: a
mask of the rectangle (`CircleGeometryProcessor + Coverage Set Op`), two passes of a Gaussian
(`GaussianBlur1D`), two texture draws (`QuadPerEdgeAAGeometryProcessor + Blend + MatrixEffect + TextureEffect`,
and the same without `Blend`) and the clip that keeps it outside its rectangle (`CircularRRect`). They were named on
Linux's software driver, through Vulkan, and are taken to be the same on Metal, which draws the same Skia; no time was
taken for each program. Drawn from an image the shadow compiles one, `QuadPerEdgeAAGeometryProcessor + Porter Duff`.
The figures here and on the Mac below are of the first build of the image, before its later commits, which name its
parts and leave its pixels as they were; the next section was measured at `b2ef6627`, and its last part at the head
of the ticket.

| Step after an install | #517, three runs | #521, three runs |
|---|---|---|
| The 22 views before | 0.8 to 3.7 ms each | 0.8 to 4.4 ms each |
| The new note row fading | 124.6, 131.8, 164.0 ms | 361.3, 142.3, 138.8 ms |
| The new note row pulled on | 38.7, 37.0, 40.3 ms | 29.6, 38.4, 42.9 ms |
| The toolbar with its controls on | 420.5, 413.4, 356.0 ms | 118.4, 122.5, 145.7 ms |
| The toolbar with a control held | 3.8, 3.5, 2.9 ms | 5.1, 3.9, 4.0 ms |
| The steps in all | 621.3, 618.8, 596.7 ms | 554.9, 344.2, 363.5 ms |

- The notes sidebar's first opening took 49.4, 44.6 and 41.4 ms, against 46.3 to 49.9 ms with #517; the cold opens
  took 1764.1, 1633.1 and 1291.0 ms. Every run held both of the simulator's frame budgets: 95 in 100 frames drew
  within 4.632 to 4.892 ms, and at most 12 of 2219 refreshes that wanted a frame got none.
- Two runs of #517's probe on this build, one item a step, found the toolbar's shadow alone at 3.9 and 4.1 ms,
  against 284 to 337 ms. What is left of the toolbar's step is two strokes, each a program Metal compiles: its edge,
  59.5 and 90.1 ms alone, and a control's picture inside its round clip, 46.6 and 60.6 ms alone. So at `498184d1` the
  toolbar's step was still over a refresh, 16.7 ms; the next section brings it under one.
- The new note row fading draws the warm-up's first shadow, inside a fade: its shadow alone took 101.1 and 111.4 ms
  in the probe, about what it took blurred (96 to 119 ms), since the first image drawn inside a fade compiles programs
  of its own. The first run's 361.3 ms for the step was alone of its kind: that run's cold open, 1764.1 ms, was the
  slowest too.

#### On the Mac

Measured the same day by `FIRST_USE_LAUNCHES=3 tools/first-use-mac.sh warm-up` on the M1 Mac's agent display, once
for `main` at `d8018eb2` and once for this ticket's build at `8787a635`, straight after one another. The Mac draws the
same shadows through Metal. Four of its warm-up's 30 steps were faster in every launch, and none slower by more than
the spread between launches; which of the four draw a shadow first was not probed.

| Step after an install, in three launches | `main` | #521 |
|---|---|---|
| The notes sidebar opening, the first view | 226.6, 173.0, 169.5 ms | 146.5, 98.4, 99.4 ms |
| The notes sidebar sliding shut, at 200 ms | 53.2, 54.0, 51.6 ms | 3.1, 3.3, 5.2 ms |
| The note order menu | 163.5, 123.4, 121.7 ms | 53.3, 51.4, 67.2 ms |
| The new note control wholly shown | 56.1, 86.8, 54.6 ms | 2.9, 2.5, 3.4 ms |
| The steps in all | 803.9, 692.6, 662.7 ms | 464.1, 405.4, 447.1 ms |

- No launch drew a frame after the first over two refreshes, with either build: the slowest after an install were
  8.4, 7.8 and 19.9 ms on `main` and 12.6, 6.9 and 6.8 ms with #521, and later 13.8, 7.2 and 8.4 ms against 6.9, 14.5
  and 14.9 ms. The cold opens after an install had medians of 794.2 and 576.4 ms, each with one launch over 1.2 s.
- The toolbar's steps took the same with both builds, 24 to 31 ms: on the Mac the new note control's steps draw a
  shadow before the toolbar's, so the toolbar compiled nothing for its shadow on `main` either.

### Each view readied on a thread of its own

Measured on 7 December 2026 by #521 at `b2ef6627`, with the shadow drawn from its image and each warm-up view drawn
first on a renderer of its own thread (`host-apple`, `LayerDrawing::warm_up_step`): each step gives the app's next
view to that thread, and draws on the main thread only a view the thread has drawn, which Metal then finds compiled.
A probe on the Mac beforehand drew a toolbar-like view, its shadow, edge and a picture in a round clip, on a fresh
renderer in 654.2, 282.4 and 294.4 ms with Metal's caches emptied, and in 6.5, 7.2 and 6.4 ms when another thread's
renderer had drawn it first.

In the simulator, as above, three runs after an install:

| Step after an install | The image alone, three runs | Readied on another thread, three runs |
|---|---|---|
| The 22 views before | 0.8 to 4.4 ms each | 0.8 to 5.6 ms each |
| The new note row fading | 361.3, 142.3, 138.8 ms | 6.7, 8.1, 6.2 ms |
| The new note row pulled on | 29.6, 38.4, 42.9 ms | 4.4, 4.6, 4.5 ms |
| The toolbar with its controls on | 118.4, 122.5, 145.7 ms | 7.8, 7.8, 7.0 ms |
| The toolbar with a control held | 5.1, 3.9, 4.0 ms | 3.6, 3.4, 3.2 ms |
| The steps in all | 554.9, 344.2, 363.5 ms | 53.4, 55.2, 52.6 ms |

- Every step on the main thread took under a refresh, 16.7 ms, the slowest 7.8, 8.1 and 7.0 ms. The warm-up ended
  1.93, 1.77 and 1.62 s after the program started.
- The notes sidebar's first opening took 38.3, 38.7 and 37.3 ms, against 41.4 to 49.4 ms with the image alone, still
  over two refreshes. The cold opens took 1278.7, 1105.5 and 981.4 ms. Every run held both of the simulator's frame
  budgets: 95 in 100 frames drew within 4.620 to 4.793 ms, and at most 17 of 2234 refreshes that wanted a frame got
  none.

On the Mac, `FIRST_USE_LAUNCHES=3 tools/first-use-mac.sh warm-up` as above: the 30 steps after an install took 97.0,
124.6 and 125.5 ms in all, none over 9.7 ms, against 405 to 464 ms with the image alone and 663 to 804 ms on `main`.
No launch drew a frame after the first over two refreshes: after an install the slowest were 9.1, 17.8 and 10.8 ms,
and later 6.2, 8.0 and 12.7 ms. The cold opens after an install had a median of 425.7 ms, from 410.6 to 1478.0 ms.

After `b2ef6627`, `ea12d660` changed how the shadow's image is kept and placed: the length drawn left its key where
the rectangle stretches, a shadow dropped upward gained room above, and the image is blurred through the same code as
the fallback. No stored image changed with it. The three runs below, at `ee6f1d3e`, record the warm-up again: its
steps took 57.6, 79.6 and 100.5 ms in all, the toolbar with its controls on 9.7, 9.9 and 10.7 ms. One step went over
a refresh: 27.8 ms in the third run, for a view with no shadow that took 0.9 and 1.1 ms in the other two, and its cause
is not known. The new note row fading came close, at 16.0 ms in the second run against 7.7 and 11.2 ms. These runs are
of the scenarios app on a generated library, not of the measuring build of the Mac launches above.

#### The first keyboard opening after a launch

The owner asked whether the first keyboard opening after a launch still moves the text with a step bigger than the
keyboard's own, as #507 found in `tools/ios-scenarios`' keyboard-following scenario, where the text jumped 194 points
in one step while the first frame took 504 to 535 ms. Measured on 7 December 2026 at `ee6f1d3e` in the same simulator:
the scenarios app (`apps/ios-scenarios`), which now reads `NOTEBOOK_FIRST_USE` as the app does, installed afresh before
each run on a generated library, launched, and tapped in the text a second after its first frame, so that the
keyboard opens for the first time since the install. Each line is three runs; a step is between two frames presented.

| Arrangement | First frame after the tap | Largest step of the keyboard | Largest step of the text |
|---|---|---|---|
| `nothing`, no warm-up, as #507 ran it | 203.0, 215.9, 211.7 ms | 205, 298, 305 points | 190, 189, 186 points |
| `warm-up`, as the app launches | 33.6, 37.5, 30.5 ms | 135, 132, 92 points | 106, 116, 92 points |

- With the warm-up no step of the text is bigger than the keyboard's own: each frame moves the text by what the
  keyboard moved since the last, 2 to 76 points while the keyboard's positions come, and every frame after the first
  drew within 3.2 to 9.9 ms. The warm-up had ended 2.5 to 2.7 s before the tap was sent.
- The largest steps with the warm-up are not the app's: the simulator sent no keyboard position and asked for no
  frame for 276, 350 and 267 ms in the middle of the slide, and its next position was the keyboard's last, 106, 116 and
  92 points on, which the text then followed in one step. Whether a device pauses the same way was not checked.
- Without the warm-up the first frame after the tap still takes about 200 ms, so the text waits for the keyboard and
  then jumps, which the app never does now, since it always warms up. A keyboard opened before the warm-up has ended,
  about 1.6 to 2.4 s after the program starts, was not measured.

### With the sidebars, the strip and the toolbar on the component kit

Measured on 7 December 2026 by #338 on the same M1 Mac, in the iOS 26.5 simulator's iPhone 17 Pro, by three runs of
`tools/measuring-simulator.sh` at commit `f9d23e8a` of `phase-3.2-component-kit`: the measuring build driving itself
through its whole pass, built in release, Skia on Metal, the large generated library, each run a first launch after an
install, with the kept arrangement for a first use, the warm-up. Each run held both budgets, passed every section and
recorded no problem. The load average was 3.6 at the end, 6.9 over 15 minutes.

| What | Entry in `xtask/src/speed_budgets.rs` | Three runs |
|---|---|---|
| Each frame's drawing, the main thread and the graphics card together, 95 in 100 within | `SIMULATOR_FRAME_DRAWING`, 6 ms | 2.718, 2.776 and 2.912 ms over 2407, 2412 and 2409 frames |
| Refreshes that wanted a frame and got none, of those that wanted one | `SIMULATOR_REFRESHES_WITHOUT_A_FRAME`, 2 in 100 | 0 of 2386, 0 of 2391 and 0 of 2388 |
| The strip's pans: 18 in each run, to the notes sidebar, to the info sidebar and back to the notebook view | none | 618, 622 and 619 frames, none taking two refreshes or more and no refresh that wanted a frame getting none; each pan's drawing 95 in 100 within 1.63 to 6.49 ms, the slowest frame 6.8, 8.3 and 9.1 ms, each the first pan to the notes sidebar; the app's part 95 in 100 within 0.33 to 1.48 ms |
| The notes sidebar's first opening, and the slowest frame after the first | none | 7.6, 9.0 and 9.8 ms, and 8.0, 9.0 and 9.8 ms |
| Cold open, a first launch after installing | none | 1298.9, 1017.0 and 973.3 ms |
| The warm-up's slowest step, of 24 views drawn | none | 468.5, 426.3 and 396.6 ms |

- Faster than #508's runs on the warm-up, which drew 95 frames in 100 within 4.480 to 4.877 ms and lost up to 44 of
  2237 refreshes: the frames drawn here are the kit's, but no part of the pass was measured apart to say which change
  made the difference.

### With every screen on the component kit and the old controls deleted

Measured on 10 December 2026 by #344 on the same M1 Mac, in the iOS 26.5 simulator's iPhone 17 Pro, by three runs of
`tools/measuring-simulator.sh` at commit `ffa5e9ac`: the same pass as #338's, above, each run a first launch after an
install, with the warm-up. Each run held both budgets and recorded no problem. The load average was 2.7 at the end,
9.4 over 15 minutes.

| What | Entry in `xtask/src/speed_budgets.rs` | Three runs |
|---|---|---|
| Each frame's drawing, the main thread and the graphics card together, 95 in 100 within | `SIMULATOR_FRAME_DRAWING`, 6 ms | 2.799, 3.018 and 3.010 ms over 2347, 2345 and 2348 frames |
| Refreshes that wanted a frame and got none, of those that wanted one | `SIMULATOR_REFRESHES_WITHOUT_A_FRAME`, 2 in 100 | 32 of 2359, 31 of 2357 and 32 of 2361, at most 1.36 in 100 |
| The strip's pans: 18 in each run, to the notes sidebar, to the info sidebar and back to the notebook view | none | 598, 596 and 599 frames, of which 2, 4 and 3 took two refreshes or more, and no refresh that wanted a frame getting none |
| The notes sidebar's first opening, and the slowest frame after the first | none | 3.4, 8.6 and 7.5 ms, and 15.0, 9.2 and 15.2 ms |
| Cold open, a first launch after installing | none | 1936.2, 1216.0 and 1027.0 ms |
| The warm-up's slowest step, of 28 views drawn | none | 11.7, 12.3 and 13.3 ms |

- Of the refreshes without a frame, 29 or 30 in each run are in the typing, 114 frames of keys 4 refreshes apart.
  #338's runs had none anywhere; earlier ones had up to 44 in the whole pass, and nothing here says what makes the
  difference. The kit's typing on the Mac, above, left 1 or 2 refreshes of 200 without one.
- The warm-up's slowest step fell from 397 to 469 ms because each view is now drawn first on a thread of its own
  (#521), as "Each view readied on a thread of its own", above, records.
- Splitting a frame's display list at its slots into its two stretches took at most 0.020 ms, the median 0.004, over
  1411 frames of the text input scenarios, the 1150 of the log `docs/research/ios-text-input.md` counts and 261 of a
  run while s25 and s26 were being written, by the frame log's `stretches` line (#344). A renderer that draws only the
  items between two slots would save no more than that, so the split stays as it is.

### With the misspelled words underlined

On 25 December 2026 (#712), on the Mac with its own checker and the large generated library, against the commit the
ticket began from:

| What | Before | With the checker | Budget |
|---|---|---|---|
| Refreshes that wanted a frame and got none, scrolling the notebook view, 18 runs each in turns at one sitting | 51 to 78 of 350 to 377, 17.7 in 100 in all, 20.7 at most, 4 runs over the budget | 48 to 77 of 347 to 376, 17.6 in 100 in all, 20.5 at most, 7 runs over the budget | At most 19 in 100 |
| Drawing a frame, scrolling the notebook view, 7 runs each | 95 in 100 within 7.70 to 7.92 ms | 95 in 100 within 7.63 to 8.01 ms | 9 ms |
| Drawing a frame, typing | 95 in 100 within 8.44 ms | 95 in 100 within 8.75 and 8.67 ms, 2 runs | 9 ms |
| Handling a typed key | 95 in 100 within 2.09 ms | 95 in 100 within 1.99 and 2.04 ms, 2 runs | none |
| Cold open on a later launch | median 224.4 ms | median 224.9 ms | 300 ms |

- **The budget for refreshes was not held in every run, with the checker or without it**: 7 of 18 runs were over with
  it and 4 of 18 without, though the averages are equal. #870 records it. In the last two runs with the checker 23 in
  100 of the frames that no answer came during took more than 22 ms to follow the one before, against 25 in 100 before
  the ticket, so the answers are not what makes a refresh go without a frame.
- An earlier sitting of 7 runs each gave 16.4 in 100 before and 18.1 with the checker. The host then sent the app a wake
  before each answer and laid the window out after it. It does neither now, unless the answer asks for a frame.
- `trace typing` did not end by itself on either commit: its display link stopped after the last key, so its trace was
  not written. The typing rows are read from the frame log. Those with the checker are of the code as it ended;
  the drawing in a scroll and the cold open are from the earlier sitting.
- On Linux a typed key beside two underlined words counts 3,456,016 instructions, against 3,355,640 without a checker,
  and ten turns of the wheel with each block asked about, none with a misspelled word, 49,871,128 against 49,847,955.

### With the text just typed replaced

On 25 December 2026 (#714), on the Mac with its own checker, the large generated library and the owner's own switches,
which have quotes, dashes, text replacements and full stops on and corrected words and capitals off. The typed text is
"the quick brown fox jumps over the lazy dog", 200 keys, whose every space asks the checker:

| What | #712's build, 3 runs in turns | With the text just typed asked about, 3 runs | Budget |
|---|---|---|---|
| Drawing a frame, typing | 95 in 100 within 7.83 to 8.42 ms | 95 in 100 within 7.75 to 8.09 ms | 9 ms |
| The app's part of a frame and its drawing on the main thread, typing | 95 in 100 within 4.88 to 5.03 ms | 95 in 100 within 4.95 to 5.31 ms | none |
| Handling a typed key | 95 in 100 within 2.15 to 2.19 ms | 95 in 100 within 2.21 to 2.25 ms | none |
| The work for one keystroke, `notebook-script-driver type` | not measured | 95 in 100 within 2.54 to 2.56 ms | 3 ms |
| A key press to its frame, `notebook-script-driver type` | not measured | 99 in 100 within 6.93 to 7.21 ms | 20 ms |

- `trace typing` still does not end by itself, so its rows are read from the frame log, as #712's are.
- On Linux the space that ends a misspelled word, with the checker's answer and the corrected word put in its place,
  counts 3,403,436 instructions, and a key typed beside two misspelled words 3,462,032, against 3,461,337 before.

### At the end of the spelling spec

On 25 December 2026 (#717), on the Mac with its own checker and the large generated library, on the agent display.
Checking was on in every run of `phase-spelling`.

| What | Measured | Budget |
|---|---|---|
| The work for one keystroke, `notebook-script-driver type` | 95 in 100 within 2.59 ms | 3 ms |
| A key press to its frame | 99 in 100 within 9.03 ms | 20 ms |
| Saving 3 unsaved blocks | 95 in 100 within 2.69 ms | 3 ms |
| Drawing a frame, scrolling the notebook view, 3 runs | 95 in 100 within 7.95 to 8.05 ms | 9 ms |
| Refreshes that wanted a frame and got none, the same runs | 63 of 362, 65 of 364 and 78 of 377 | At most 19 in 100, **over in 1 run** |
| Drawing a frame, scrolling the note list, 3 runs | 95 in 100 within 7.43 to 7.53 ms | 9 ms |
| Cold open after an install, and later | median 465.9 and 222.4 ms | 1000 and 300 ms |
| Drawing a frame, typing, 8 runs | 95 in 100 within 8.41 to 9.34 ms | 9 ms, **over in 2 runs** |
| The same at `6a4b4905e`, where the spec began, 8 runs in turns with them | 95 in 100 within 8.67 to 9.25 ms | 9 ms, **over in 2 runs** |

- **Two budgets were not held in every run, with the checker or without it.** #870 holds the refreshes, and #889 was
  the drawing of typed frames. The two averages of 8 runs were 8.88 ms where the spec began and 8.87 ms at its end.
- **The drawing of typed frames rose before this spec.** At `14d0fb434`, before the polish spec and the Appearance
  settings, 8 runs gave 4.31 to 4.50 ms, an hour sooner. The frames over 7 ms are nearly all in the first 0.4 seconds
  of typing, about 20 in a run that were not there before. The sidebar buttons and the window's own fade then, and the
  way the sidebars and their buttons faded is the cause ("The frames drawn as typing starts", below).
- `trace typing` ends by itself now. It asked the window to close by `performClose`, which did nothing once typing had
  faded the window's buttons.
- On Linux every instruction count was within the 1% allowed over its baseline. The three with a checker were 0.07 to
  0.29% over theirs: a typed key beside two underlined words 3,464,820 against 3,456,016, a corrected word 3,405,843
  against 3,403,436 and ten turns of the wheel 50,013,988 against 49,871,128.
- The simulator was not timed with checking on.

### The frames drawn as typing starts

Measured on 26 December 2026 by #923 on the same M1 Mac, display and library, for the miss #889 recorded. The builds
are of the branch `phase-3.3-frame-layers`, which kept an animation's and an overlay's drawing as images, and the fade is
the same change here. A build with no kept images has not been timed on the Mac.

**What made them slow is the fade of the parts of the app's chrome that `drawing-skia` draws, by the textures they were
drawn through.** Those parts are the sidebars and their buttons; the runs switch every faded group at once, so they do
not tell one part from another. Skia draws a faded group onto a texture of its own and lays that over the frame.
`drawing-skia` gave it no bounds, so each part that faded took a texture as large as the window, however small the part.
On Linux a part of 40 by 30 points fading in a frame of 1024 by 1024 took 4,194,304 bytes, all of the frame. It now
gives the bounds of what the group draws. The window's own buttons and edge, which fade beside them, are not the cause.

One build of aebd11c34 with `docs/measuring-patches/ways-to-fade-on-aebd11c34.patch`, applied there with `git apply`,
ran `notebook-script-driver trace typing` in turns, five traces each way, at load averages of 2.9 to 4.9. The patch reads
`MEASURED_FADE` (`frame-sized-texture`, `no-texture`, or else a texture of the part's own size) and
`MEASURED_WINDOW_CHROME_STILL`. The first frames are those drawn within 450 ms of the first key, 28 to 30 a trace.

| How a part fades | 95 in 100 of all frames drawn within, ms | The first frames' median, ms | 95 in 100 of the later frames within, ms |
|---|---|---|---|
| By a texture of the frame's size, as before | 8.45, 8.52, 8.03, 7.84, 8.57 | 7.30 to 7.76 | 3.31 to 3.93 |
| The same, the window's own buttons and edge left still | 8.46, 8.82, 8.68, **9.21**, 8.43 | 7.98 to 9.07 | 3.06 to 3.79 |
| By no texture, so not faded, the same frames drawn | 4.25, 3.96, 3.62, 3.68, 4.26 | 2.85 to 3.11 | 3.52 to 4.01 |
| By a texture of the part's own size, as now | 5.03, 4.15, 4.27, 4.09, 3.69 | 3.53 to 3.83 | 3.17 to 3.79 |

Three runs of `tools/speed-mac.sh` of aebd11c34 at one sitting, at load averages of 3.9 to 5.6, all passed:

| What | Entry in `xtask/src/speed_budgets.rs` | Three runs | Budget |
|---|---|---|---|
| A frame's drawing, typing, three traces a run | `MAC_FRAME_DRAWING` | 95 in 100 within 3.92, 4.29 and 4.40 ms; 4.12, 4.40 and 3.78; 4.07, 3.90 and 4.35 | 95 in 100 within 9 ms, unchanged |
| The same, scrolling the notebook view | `MAC_FRAME_DRAWING` | 4.95, 5.31 and 5.18 ms; 5.16, 4.99 and 4.82; 4.97, 4.82 and 4.98 | the same |
| The same, scrolling the note list | `MAC_FRAME_DRAWING` | 4.49, 4.85 and 4.52 ms; 4.95, 4.99 and 4.24; 4.51, 3.92 and 4.71 | the same |
| Refreshes that wanted a frame and got none, scrolling the notebook view | `MAC_REFRESHES_WITHOUT_A_FRAME` | at most 18.1 in 100, 66 of 365 | At most 19 in 100, unchanged |
| The work for one keystroke | `TYPING_WORK` | 95 in 100 within 1.95, 1.78 and 1.69 ms | 3 ms |
| A key press to its frame | `KEY_TO_FRAME` | 99 in 100 within 7.35, 5.72 and 6.42 ms | 99 in 100 within 20 ms |
| Saving 3 unsaved blocks | `SAVING` | 95 in 100 within 1.95, 2.29 and 2.46 ms | 3 ms |
| Cold open, the first launch after an install, and a later launch | `MAC_COLD_OPEN_AFTER_INSTALL_MILLISECONDS`, `MAC_COLD_OPEN_LATER_LAUNCH_MILLISECONDS` | medians of 709.7, 674.8 and 724.7 ms, and of 286.8, 292.0 and 283.1 | 1000 and 300 ms |

- **`MAC_FRAME_DRAWING` holds in all nine typing traces**, by more than 4 ms. #889 is answered.
- **The two scrolls read lower too**, by about 2.5 ms than in the runs at the end of the spelling spec. That this change
  made them so is not shown: those runs were of another sitting, not in turns with these. The chrome rests part faded
  during a scroll, which would make it likely.
- **The refreshes without a frame are as near their budget as before.** #870 still holds them.
- **The cold opens were slower than at the end of the spelling spec, and not for this change.** In turns, four medians
  each way, at load averages of 5.3 to 7.9, a later launch took 281.8 to 301.9 ms with it and 305.1 to 322.2 without,
  and a first launch after an install 679.0 to 743.4 and 742.4 to 768.4. So on a busier Mac a later launch can go over
  its 300 ms.
- After these runs the bounds of a fill that is turned, or has edges between device pixels, grew by one pixel on each
  side, so that its smoothed edges are not cut off. The Mac was not timed again for it.
- **No limit is changed.** By the usual rule 5.31 ms, the slowest of the 27 traces, would set the drawing's limit at 6.4
  to 8.0 ms.

### At the end of the interface fixes

On 27 December 2026 (#954), at `dca6add41` of `spec-interface-fixes`, with the large generated library. Every row held
its budget in every run. Linux is three runs of `livetree task speed`, the Mac one of `tools/speed-mac.sh`, and the
simulator three of `tools/measuring-simulator.sh`. Where runs differ, the worst is given.

| What | Linux | Budget | Mac | Budget |
|---|---|---|---|---|
| The work for one keystroke, 95 in 100 | 0.79 ms | 3 ms | 2.52 ms | 3 ms |
| A key press to its frame, 99 in 100 | 13.30 ms | 20 ms | 8.57 ms | 20 ms |
| Saving 3 unsaved blocks, 95 in 100 | 0.70 ms | 3 ms | 1.89 ms | 3 ms |
| Scrolling the notebook view, the longest on Linux and 95 in 100 on the Mac | 7.7 ms, the app's part | 18 ms | 5.71 ms, drawing | 9 ms |
| Scrolling the note list, 99 in 100 on Linux and 95 on the Mac | 0.82 ms | 1.8 ms | 4.80 ms, drawing | 9 ms |
| Panning the strip, 95 in 100 | 4.11 ms | 6 ms | not timed | none |
| Drawing a frame, typing, 95 in 100 | not timed apart | none | 5.37 ms | 9 ms |
| Cold open after an install | 98.2 ms | 175 ms | median 467.8 ms | 1000 ms |
| Cold open later | 79.7 ms | 120 ms | median 226.4 ms | 300 ms |

- In the simulator, with the strip's pans, scrolls and typing together, 95 in 100 frames drew within 3.92 to 3.98 ms,
  against 6. Of about 2,135 refreshes that wanted a frame 28 or 29 got none, against 2 in 100.
- On Linux, saving while a pull is applied took 7.31 ms, over the 3 ms that are not held yet (#271).
- "Scrolling on the Mac", below, has the frames late and the refreshes without a frame.

### At the end of the sidebars' new layout

On 28 December 2026 (#963), at `a1b5fbbf6` of `spec-sidebars`, with the large generated library. Linux is one run of
`livetree task speed` and two more of the note list, the strip's pan, the sidebars' slide and saving while a pull is
applied. The Mac is two runs of `tools/speed-mac.sh`, and the simulator the three runs of one
`tools/measuring-simulator.sh 3 later`.
Where runs differ, the worst is given.

| What | Linux | Budget | Mac | Budget |
|---|---|---|---|---|
| Cold open after an install | 103.9 ms | 175 ms | median 582.5 ms | 1000 ms |
| Cold open later | 82.7 ms | 120 ms | median 235.9 ms | 300 ms |
| Scrolling the note list, 99 in 100 on Linux and 95 on the Mac | 1.21 ms | 1.8 ms | below | 9 ms |
| Panning the strip, 95 in 100 | 3.84 ms | 6 ms | not timed | none |
| A sidebar sliding, 99 in 100 | 0.47 ms | 1.5 ms | not timed | none |
| Scrolling the notebook view, the longest on Linux and 95 in 100 on the Mac | 7.5 ms, the app's part | 18 ms | below | 9 ms |
| The work for one keystroke, 95 in 100 | 0.81 ms | 3 ms | 2.40 ms | 3 ms |
| A key press to its frame, 99 in 100 | 13.46 ms | 20 ms | 9.35 ms | 20 ms |
| Saving 3 unsaved blocks, 95 in 100 | 0.76 ms | 3 ms | 2.33 ms | 3 ms |
| Drawing a frame, typing, 95 in 100 | not timed apart | none | 8.58 ms | 9 ms |

- Every other budget of `livetree task speed` held but the one known not to: saving while a pull is applied took 35.54,
  34.46 and 4.43 ms (#271). The last record, 7.31 ms, was the worst of three runs, but earlier runs gave 42.75 and
  36.36 ms too, so these show no change. A run is likely slow when two or more of its about 40 saves meet a checkpoint
  of storage's log, 28 to 53 ms long, a cause #271 has not confirmed.
- Opening at a new note was not timed again. Its figures at `39cd512e2` ("Opening at a new note") stand on
  Linux and the Mac: nothing merged since changed what a launch does there, and the instruction count of
  `relaunching-at-a-new-note` held on the same tree. On the iPhone #1036 added one step that was not timed at a new
  note: the host reads iOS's capitals switch at launch and at each return, one value of the keyboard's defaults, which
  is expected to cost little.
- In the simulator 95 in 100 frames drew within 3.55 to 4.00 ms, against 6, and at most 1 of 2,110 refreshes that wanted
  a frame got none. The cold open of a later launch was 599.0, 569.3 and 551.5 ms.
- **Whether the Mac's scrolls are within the budget for a frame's drawing is not shown by these runs**, and #1047 asks
  for them again. The Mac ran on battery, in use, with a browser busy on its only display. The first run of
  `tools/speed-mac.sh` gave 3.04 to 3.55 ms, but the tool could not see its scrolls' windows on the display, so they do
  not count. In the second, 95 in 100 frames of the notebook view's scroll drew within 9.93, 8.83 and 8.91 ms, and of
  the note list's within 7.72, 9.64 and 9.75.
- On this Mac, so loaded, some scrolls of `main` before the sidebars (`15f06317f`) missed the budget and some held it,
  and so with the branch. The two were measured in turn, 7 scrolls of each on each, 95 in 100 within, in milliseconds,
  with the median of the 7 and their range:

| | Notebook view | Note list |
|---|---|---|
| `main` | 9.07 (5.90 to 10.10) | 8.40 (5.19 to 9.25) |
| `spec-sidebars` | 9.48 (5.41 to 10.12) | 8.68 (5.30 to 9.46) |

- One note list scroll of `spec-sidebars` had 62 of 242 refreshes without a frame, over 19 in 100. The other 6 had 1 or
  2. It does not open #870 again, which held that budget, since the Mac was on battery and in use; #1047 measures it
  again and opens #870 if it is missed there. Every budget had held in three runs at `39cd512e2` the day before.
- `tools/compare-scrolling-mac.sh` held but in a drag of the scroll bar ("Scrolling on the Mac", below).

### A finger on the info sidebar's buttons, a checkbox, the toolbar and New Note in the simulator

On 29 December 2026 (#1089), on the M1 Mac in the iOS 26.5 simulator's iPhone 17 Pro, `s56-finger-answers` of
`tools/ios-scenarios/` on the large generated library, one finger held 0.3 s on each, on the same build with and
without the app's taking its fingers from the platform's gestures over the text. New Note, whose answer felt right, lies
over the note list, and the toolbar's buttons on its row, where those gestures are not. "Told" is from the platform's
window hearing of the lift to the app hearing of it, and "next" from there to the next frame, or to the host turning to
open the menu.

| | Told of the lift, before | Next | Told of the lift, after | Next |
|---|---|---|---|---|
| Spell Check | 300.8 ms | 6.0 ms | 0.3 ms | 6.0 ms |
| Auto-Caps | 301.8 ms | 3.6 ms | 0.5 ms | 6.1 ms |
| Note Actions, its menu | 301.4 ms | 9.6 ms | 0.5 ms | 6.4 ms |
| A checkbox in a note | 300.5 ms | no frame | 0.5 ms | 8.5 ms |
| A button of the toolbar | 0.4 ms | 6.6 ms | 0.6 ms | 7.2 ms |
| New Note | 1.0 ms | 11.6 ms | 0.8 ms | 8.1 ms |

- The finger going down was never late: the app was told within 2.1 ms, and a button drawn held within 8.4 ms more.
- The wait for a second tap was the whole delay. Whatever a switch sets going, such as saving it or checking the text,
  its frame came within 6.1 ms of the app hearing of the lift.
- The app asks for Note Actions' menu as it is told of the lift. (Since #1086 a finger that has rested on it for 300 ms
  opens it before the lift, so the scenario now holds it for 0.1 s.) The host opens it from a later turn of the main
  loop, since iOS may call the app as it opens one, and the frame with the button let go is drawn first, 5.9 ms after
  the app is told. In an earlier run of the build without the change it opened 1.2 ms after, before a frame. iOS showed
  it 98 ms after the app was told, and 107 ms before the change, by when `performPrimaryAction` had returned.
- A finger held 0.3 s on a checkbox did nothing before: with the wait it counted as held for more than the 400 ms that
  take hold of a list item.
- A tap on a checkbox within 0.15 s of a tap on the text leaves the caret where it was, before the change and after it.
- A simulator is not a phone. The wait is that of UIKit's own gestures, so a real iPhone is expected to have had it too.
  The time from the glass to the app and from the frame to the glass was not measured on one, nor how soon iOS shows
  the menu it is asked for.

### A slider dragged in the settings pane's sheet in the simulator

On 30 December 2026 (#1202), on the M1 Mac in the iOS 26.5 simulator's iPhone 17 Pro, 60 refreshes a second, with the
app as at `bcf4a65f0`, and for the fourth runs as at `ddd8def00`: in `s64-line-height-dragged-in-the-sheet` of
`tools/ios-scenarios/` a finger drags the line height back and forth for four seconds in the settings pane's sheet, with
the notebook laid out anew behind it. Each move is further than a step of the slider, so each wants a frame. Every drag
is a launch of its own. The known bad case is the same drag with the whole app stopped 15 or 16 times in the counted
part, for 50 ms at a time, and for 35 ms in the fourth runs.

A refresh without a frame had a touch in time when the simulator made the next touch as long before it as the touches
the same drag's frames showed, or 8 ms before where those took longer. The app missed it, or what hands the app its
touches did: the two look alike here. In the others the played finger itself was late, and there was nothing to draw.
Refreshes without a frame, and in brackets those with a touch in time, of about 228 in each drag:

| | Load average before and after | Three drags | The app stopped now and then |
|---|---|---|---|
| Large generated library, first run | 7.7, 19.0 | 7 (0), 1 (0), 0 (0) | 48 (48) |
| Large generated library, second run | 9.4, 9.7 | 13 (0), 22 (1), 0 (0) | 51 (51) |
| Large generated library, third run | 272.0, 73.3 | 0 (0), 2 (1), 0 (0) | 56 (56) |
| Large generated library, fourth run | 3.8, 2.5 | 0 (0), 0 (0), 0 (0) | 41 (41) |
| Small one, first run | 24.0, 20.1 | 0 (0), 0 (0), 6 (4) | 47 (47) |
| Small one, second run | 10.2, 4.1 | 0 (0), 0 (0), 0 (0) | 51 (51) |
| Small one, third run | 5.6, 6.6 | 65 (51), 0 (0), 2 (1) | 53 (53) |
| Small one, fourth run | 3.1, 3.2 | 0 (0), 0 (0), 0 (0) | 43 (39) |

- **Over the large library two of twelve drags missed one refresh each with a touch in time**, so laying out the
  notebook held up no frame for longer than that. Both were gaps of 25 to 30 ms, which may be one frame drawn late and
  no refresh missed. The next frame came 5.0 to 5.5 ms after the app was told of a move, at the median. One more drag
  over the small library, the third of its third run, missed a single refresh with a touch in time, in a gap of 34 ms.
- **Two of the twelve drags over the small library stalled** (#1214): one for 83 ms, and one three times, for 278, 293
  and 106 ms, with a frame that came up to 265 ms after the app was told of a move. The second was the first drag after
  an install. The load average was 5.6 at its start, but 32.7 and 51.9 over the 5 and 15 minutes before, and the played
  finger stalled in that drag too, so the Mac's load is not ruled out. It does not look like the whole cause, since no
  drag stalled in the run that began at a load average of 272 and ended at 73. That the large library had none does not
  show that it cannot. What the main thread did is not known.
- The long gaps of the second run over the large library, 228 and 306 ms, were the finger's: the simulator made no
  touch for 217 and 282 ms, then several at once. A touch told late does not show this by itself, since a stopped app
  is told late as well.
- A single missed refresh is the hardest to sort, as a touch made a millisecond or two later belongs to the next one.
  Taking one drawn frame at a time out of the recordings of the 24 drags left a refresh with a touch in time in all
  but about 33 of 5237 cases. Each of the 122 stops in the counted parts left one too.
- All the runs were counted again from their recordings with the script as it is now (#974). The fourth ran on a Mac with
  little else to do, and missed nothing. In the others, other agents worked on the Mac.
- An earlier path of the drag turned round at the line height's default, where the slider holds its value for a few
  points. Each of its three drags counted 3 refreshes, 2 of them there, where no frame was wanted.
- A simulator is not a phone. It draws with the Mac's processor and graphics card, its refreshes are the Mac's 60 a
  second and not an iPhone's 120, and a frame counts once the app has handed it over, whenever it reached the glass.

### The first Close Search as the keyboard sinks

On 29 December 2026 (#1121), on the M1 Mac in the iOS 26.5 simulator's iPhone 17 Pro, `scenarios.app` in release on 40
notes of `note.txt`: the app installed afresh, then launched twice, each time opening search and closing it twice at
full speed while the screen was recorded. The frame log now says how long each part of a frame's drawing took
(`frame N drawing:`): waiting for a drawable, Skia making its commands, and waiting until they were scheduled.

**The part that waits is Skia making its commands, where Metal compiles a program on the main thread.** The longest
stall seen, 397.7 ms, was in an earlier launch with no warm-up, as search opened a second time: that part took 396.3 ms,
the wait for a drawable 0.03 ms and the wait for the scheduling 1.3 ms. Every frame over 25 ms in a move of the keyboard
was so. The longest frame drawn in a move, in milliseconds, for each install:

| Build | First launch | Second launch |
|---|---|---|
| Before, with the app's warm-up | 34.9, 53.4, 34.8, 37.6 | 8.2, 7.0, 248.2, 7.1 |
| The warm-up's new view, and the plus turned as a group | 40.9, 53.6, 38.6, 36.1, 38.2, 36.8, 58.8, 37.2, 51.9, 37.7 | 8.4, 8.6, 9.8, 226.5, 7.9, 8.1, 9.2, 6.1, 6.7, 6.1 |
| And hairlines and clips as below | 5.2, 5.5, 7.4, 6.6, 5.2, 5.1, 4.8, 5.2 | 5.3, 4.9, 5.4, 5.4, 5.1, 6.7, 4.8, 5.1 |

A build that named the programs compiled after the warm-up found three causes, each a program that a first launch may
not have needed and a later one then compiles, for about 220 to 240 ms where a first launch took 33 to 40. That the later
one is longer because Metal's compiler has to start again is a guess.

- **The hairline of a capsule was a path.** The notebook switcher and the search field change their width in every
  frame, so each frame had a new path. Skia draws a path 163 to 324 device pixels wide from a distance field it keeps in
  an atlas, with a program nothing else needs, and the new paths filled the atlas until it took a second page, for which
  every program that reads it is compiled again. The hairline is now `StrokeRoundedRect`, which needs no path. The
  controls over a sidebar have since lost their hairline (#1102), but a search field that marks a problem, and the
  bars, keep it.
- **The switcher's name was cut by a clip whose corners were not all alike.** On some frames rounding left two corners'
  radii longer than their side, Skia shortened them, and Ganesh compiled another program for the clip. The corners are
  now a thousandth of a point shorter than half the side.
- **The turning plus was a new path in every frame.** It is now one path in a turned group.

With them the only program compiled after the warm-up, in six launches, was one of 4 to 9 ms before the first search.
After an install the first two frames of a launch still take about 400 and 60 to 80 ms, before the warm-up
(`docs/not-yet.md`, the shaders kept compiled across an install).

The new view alone took no stall away, as the table shows. It stays because no other view of a finger's warm-up draws
the notes sidebar's controls or a turned group. The build with all the changes was not measured without it. Its step
took 9.7 to 12.4 ms on the main thread, of 95 to 109 ms for all 29 steps.

Three runs of `s58-search-field-on-the-keyboard` at `18dffbee8`, each after an install, kept to every bound on the
drawing. The app was not run again for the script's last change to its checks, `c17e5d47e`, which read the recordings
and logs once more and printed these numbers: the longest frame from the first rise of the keyboard to the last took
36.4, 36.1 and 36.0 ms at full speed, and every other at most 7.8 ms.

Three more runs at `38272b2ef`, after the controls over the sidebars lost their hairline (#1102), each after an
install, were read with the script as #1121 leaves it. The longest frame took 38.2, 37.3 and 46.9 ms, drawn once in
each run as a hit was opened and begun before the keyboard's sinking was announced; every other took at most 7.7 ms.
What that frame waits for is not known (`docs/not-yet.md`, the row on every view in the warm-up). The field was at
most 18.0, 51.7 and 40.4 points off its place in the first Close Search, against 162.7 with the stall and 60 allowed,
and at most 53.0 as the keyboard sank in any move.

All three failed one check: at full speed the rising keyboard covered part of the field in some frames, by at most
2.0, 26.7 and 23.7 points (#1144). The script had taken the foot of the cross in Close Search for the field's when
that was covered, so the "never covered" of earlier runs at full speed does not show that it was not. At a tenth of
the speed it was never covered.

### Surfaces as large as their drawing

Measured on 30 December 2026 by #1164 on the same M1 Mac, in the iOS 26.5 simulator's iPhone 17 Pro, whose screen is
402 by 874 points at 3 pixels a point: three runs of the scenarios' app at `90f4044fa`, whose toolbar lies on a second
surface as large as the screen, and three with the surfaces the splitter asks for (`docs/design/native-views.md`). A
double tap on a word brings the toolbar with its paste control and the selection's handles, a tap elsewhere takes them
away, and each run does so eight times. The memory is what `vmmap --summary` counts as IOSurface, which holds the
surfaces' pixels, and the times are the frame log's.

| What | Before | After |
|---|---|---|
| Surfaces' memory at the start | 24.3 MB | 15.1 MB |
| With the toolbar shown | 73.0 MB | 52.3, 52.3 and 54.2 MB |
| With it hidden again, and after eight times | 73.0 MB | 45.9 MB |
| The app's whole footprint after eight times | 63.0 to 71.0 MB | 63.0 to 66.1 MB |
| Surfaces a frame is drawn onto | 2 | 4, or 3 in 16 frames of about 200 |
| Refreshes without a new frame while the toolbar comes and goes | 50 of 227, 47 of 224 and 43 of 223 | 43 of 222, 49 of 227 and 40 of 227 |
| Drawing a frame, median | 3.34 to 3.73 ms | 4.13 to 4.48 ms |
| Drawing a frame, 95 in 100 within | 4.96 to 5.18 ms | 6.63 to 7.12 ms |
| Drawing a frame, longest | 5.96 to 7.32 ms | 7.96 to 12.56 ms |

- **No more refreshes go without a frame than before**, though a frame takes about 0.9 ms longer. Most of that is the
  wait for the drawables of four surfaces, about 1.1 ms in place of 0.03, and 0.3 ms is finding the surfaces. The
  longest frame of all, 12.56 ms, still fits the simulator's refresh of 16.7 ms.
- **This does not settle an iPhone with 120 refreshes a second**, which has 8.3 ms for a frame. The longest frames after
  the change, 7.96 to 12.56 ms, nearly reach or pass that, where those before took 5.96 to 7.32 ms.
- The refreshes without a frame are counted between frames less than 100 ms apart. They hold the wait before each
  fade starts, so they are for comparing the two builds and say nothing of how many refreshes wanted a frame. With every
  fourth frame taken out of one of the later logs the count rose from 49 of 227 to 86 of 216.
- The footprint falls less than the surfaces do, as other memory of the app grows and shrinks between runs.
- A simulator is not a phone: it draws on the Mac's graphics card, and no run on the iPhone measured this.

### A segmented control of iOS's passing under the settings' tick

Measured on 30 December 2026 by #1166 on the same M1 Mac and simulator, with the settings pane's sheet over a notebook
of twenty notes: the app at `6e61fa6d0`, which draws its segmented controls itself, and the app with iOS's own. Three
times a finger drags the settings up by 160 points and back, twice each time in 3 seconds, so that Mode, Font and
Weight pass under the tick. The times are the frame log's `draw_ms`, which the app before was given too.

| What | Before | After |
|---|---|---|
| Surfaces a frame is drawn onto | 1 | 2, or 1 in 6 frames of 172 |
| Drawing a frame, median | 1.62 to 1.64 ms | 1.45 to 1.63 ms |
| Drawing a frame, 95 in 100 within | 2.14 to 2.38 ms | 1.77 to 2.19 ms |
| Drawing a frame, longest | 3.04 to 5.39 ms | 3.16 to 5.47 ms |
| Refreshes without a frame | 4, 4 and 5 of 176 | 4, 4 and 4 of 176 |

- **The second surface costs nothing that shows.** The app no longer draws the controls, and the surface over them is
  no larger than the tick.
- An earlier run of the app before gave 4, 15 and 4 refreshes without a frame, and a median of 1.51 to 1.62 ms.
- With every fourth frame taken out of the first drag's log after the change the count rose from 4 to 47 of 176.

## Frame layers

ADR 0023 keeps frame layers, parts of a frame kept as images and composed into later frames, out of the app. These are
the runs that decided it, all of 26 December 2026 and of the branch `phase-3.3-frame-layers`, whose own
`docs/speed-measurements.md` at f8cda7dbf holds every run but the simulator's. A cell is a frame's drawing, the main
thread and the graphics card together, that 95 in 100 frames are within, in ms, as the middle run of three. The spread
is the larger of the two ways' ranges, and a difference counts only past it. Each kind was turned on and off beside the kinds that
stayed on, animations and overlays. The runs on Linux and the Mac came before #923 gave a fading part a texture of its
own size.

**On Linux** (#318): the Linux machine's Intel UHD 630, a 1200 × 900 window at a scale of 1, the large generated
library; the strip's pan and the spinner off the screen at an iPhone's size.

| Scenario | The kind | With it | Without | Spread | Result |
|---|---|---|---|---|---|
| The strip's pan | The panes | 7.03 | 5.35 | 1.19 | slower by 1.68 |
| The notebook view's scroll | The notebook view's content | 9.45 | 7.31 | 0.45 | slower by 2.14 |
| The note list's scroll | The content of scroll views and lists | 7.14 | 6.68 | 0.19 | slower by 0.46 |
| A sidebar sliding | Animations | 6.60 | 6.63 | 0.11 | within the spread |
| The toolbar's fade | Animations | 7.64 | 8.41 | 0.28 | faster by 0.78 |
| A spinner over a still screen | The root | 4.25 | 2.15 | 0.03 | slower by 2.10 |
| Typing in a note | The notebook view's content | 12.92 | 4.96 | 2.37 | slower by 7.96 |

- **The kinds lean on each other.** While the panes and the content of scroll views were both on, each was faster in
  its own scenario in some rounds. The content of scroll views was then slower in the toolbar's fade, by 0.55 of 6.12,
  and with it off the panes were slower in the strip's pan and the note list's scroll.
- **A layer for each note view** in place of one for the notebook view's content (#320) was slower too: 12.5 against
  4.9 typing in a long note, and 9.5 against 7.2 scrolling.
- **Memory.** The kept images took up to 48 MB in the strip's pan with every kind on, and 17 in the notebook view's
  scroll with its kind on.

**On the owner's M1 Mac** (#322): the Mac app in a window at a scale of 2, 60 Hz, the same library, at load averages of
2.2 to 4.9, with no quiet lease. A frame's drawing is to the graphics card's finishing it. The strip and the spinner
are not in the Mac app.

| The kind | The notebook view's scroll | The note list's scroll | A sidebar sliding | The toolbar's fade | Typing in a note |
|---|---|---|---|---|---|
| Animations | 6.28, 6.30 | 7.08, 7.06 | 6.33, 6.31 | **7.51, 9.54** | 2.96, 3.01 |
| The panes | **5.78, 6.55** | **6.42, 6.95** | **5.67, 6.43** | **6.19, 7.52** | 3.07, 2.99 |
| The content of scroll views and lists | 6.21, 6.29 | 6.91, 7.04 | *6.65, 6.32* | *8.59, 7.65* | 2.99, 2.92 |
| The notebook view's content | **5.95, 6.66** | **6.11, 7.18** | **4.99, 6.44** | *11.40, 7.87* | *10.02, 2.97* |
| The root | *8.47, 6.70* | *8.47, 6.93* | *9.84, 6.39* | *8.71, 7.62* | *6.08, 3.09* |

Each cell is with the kind, then without; bold where it was faster by more than the spread, and in italics where it was
slower by more.

**In the iPhone simulator** (#323), an iPhone 17 Pro of iOS 26.5 on the same Mac, animations were faster in the
toolbar's fade and within the spread in the other five scenarios. #923 did not make the fade cheaper there:

| The toolbar's fade | With animations kept | Without | Spread | Result |
|---|---|---|---|---|
| Before #923 | 3.88 (3.86, 3.99, 3.88) | 6.06 (6.02, 6.09, 6.06) | 0.13 | faster by 2.18 |
| With #923 | 3.92 (3.57, 3.92, 4.24) | 6.36 (5.47, 6.36, 6.75) | 1.28 | faster by 2.44 |

The simulator's runs of the other kinds are on `t3/build-issue-323-test-first`, at 82a09a66e. No kind was timed on an
iPhone.

## Scrolling on the Mac

The Mac's budget for scrolling was set on 19 November 2026 by ticket #75 from the platform's own `NSTextView`, the
reference a person compares the app with. `tools/compare-scrolling-mac.sh` plays each scroll on the app and on
`NSTextView` showing the same library's text, on the large generated library at the default text size, in a 1200 × 900
point window on the display marked for agents (the M1's built-in display, 60 Hz, a scale of 2), and prints whether the
app is within it, reading the budgets through `cargo xtask speed-budget`. It is not part of `livetree task speed`, which
runs on Linux.

| What | Entry in `xtask/src/speed_budgets.rs` | Measured, the app and `NSTextView` |
|---|---|---|
| Frames late after input: frames that reached the screen at a later refresh than the first one after the earliest input they showed, a kept frame (ADR 0013) showing none | `MAC_SCROLLING_LATE_FRAMES` | a trackpad drag 1 and 1 of 60; a wheel 1 and 1 of 20; past the start 10 of 15 and 11 of 16; past the end 11 of 15 and 11 of 16; a drag of the scroll bar 36 of 42 and 21 of 44, over the budget |
| Frames that drew no blocks, in any scroll of the large library | `MAC_SCROLLING_FRAMES_DRAWING_NO_BLOCKS` | 0 in every scroll; 0 of 145 in a drag of the scroll bar |
| The notes drawn with the bounce: how far a frame drew them from where the scroll view's place past an end put them | `MAC_SCROLLING_BOUNCE_DRAWN_WITHIN_POINTS` | within 0.5 points |

- The budget is relative, so that it holds at another refresh rate, where both are measured on the same display: the
  scrolls play the same inputs at the same pace. One more frame leaves room for one frame the trace counts at the edge of a refresh.
- The drag of the scroll bar missed it in the runs above: `docs/research/macos-scrolling.md` says why, and issue #474
  holds it.
- On 21 and 22 November 2026 the trackpad drag measured 15 to 20 frames late against `NSTextView`'s 2 on the commit
  this table was measured at, and 12 to 18 against 1 to 2 on `phase-1-fixes`, at one sitting: over the budget on
  both, so what changed is the Mac or how it was loaded, not the app.
- Since #924 an input of a trace waits for a refresh that calls back within its first half. A window on the 60 Hz
  display is called back on the beat of the 75 Hz main display, so one input in four came 12 to 13 ms into its refresh.
  Of the four callbacks of a beat, the one near 8.6 ms is past the first half too, so a scroll there plays on about two
  refreshes in four and is slower than before. A callback that is late because the app held the main thread makes the
  next input wait as well, and the trace does not show it.
- On 27 December 2026, at the end of the interface fixes (#938, `dca6add41`), every budget held, on the M1 Mac, in one
  run of each tool. `tools/compare-scrolling-mac.sh` counted frames late, the app's against `NSTextView`'s: a trackpad
  drag 1 and 1, a wheel 1 and 1, past the start 10 and 11, past the end 11 and 11, and a drag of the scroll bar 28 and
  27, which held its budget for the first time (#474). In `tools/speed-mac.sh` the notebook view's scrolls had 1
  refresh without a frame of 300 in each note order, so 19 in 100 is loose now. #870 and #921, which held these two
  budgets, are closed on that one run of each: a later run over either budget opens its issue again, unless the
  Mac was on battery or in use, when the run is taken again first. A second round the same day does not count, since the
  display marked for agents had been unplugged.
- Later on 27 December 2026, on `spec-sidebars` at `39cd512e2` (#1014), both tools ran three times more on the same Mac
  and display, leased alone, at load averages of 1.1 to 4.2 with nothing else of ours building or testing, and every
  budget held in every run. The figures of the first run were lost. In the other two the frames late, the app's against
  `NSTextView`'s, were 1 and 1 in a trackpad drag, 1 and 1 in a wheel, 10 and 11 past the start, 11 and 11 past the end,
  and 22 and 25, then 27 and 31, in a drag of the scroll bar. The notebook view's scrolls had 1 refresh without a frame
  of 300 in all six. On `main` (`15f06317f`), the same evening, one scroll of six had 19 of 318, 6 in 100, and the
  others 1.
- On 28 December 2026, on `spec-sidebars` at `a1b5fbbf6` (#963), with the Mac on battery and in use, one run of
  `tools/compare-scrolling-mac.sh` counted 1 and 1 frames late in a trackpad drag, 1 and 1 in a wheel, 10 and 11 past
  the start, 11 and 11 past the end, and 28 and 8 in a drag of the scroll bar, over the budget, which #474 holds.
- The bounce is compared with `NSScrollView` over a plain document view, which it equals after every input;
  `NSTextView` goes 6 to 11 points further (`docs/research/macos-scrolling.md`, "The bounce").
