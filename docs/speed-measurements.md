# Speed measurements

The runs the speed budgets were set from, with their dates, machines and the tickets that set them. The budgets
themselves are in `xtask/src/speed_budgets.rs`, and `docs/architecture.md`, "Speed budgets", says how one is set. Each
table names the entry of a budget in that file, where its limit is; a run recorded here keeps the numbers it was
measured with. A record that measures a commit other than its branch's, such as a base its branch grew from, keeps the
timing it carried onto that commit as a patch in `docs/measuring-patches/`, named after what it times and the commit it
applies to, and says in the record how to apply it. A patch there may also hold a change that was measured and not
merged, so that it can be measured again.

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
only when asked, when a change could affect speed, because they take about a quarter of an hour and hold a quiet lease that
stops every other job on the machine. A budget known not to hold names the issue that holds it in its entry: the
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

The column "With frame layers" holds three runs by ticket #319 on 26 December 2026, with the kinds of layer the kit
keeps on. "Linux's budgets with frame layers" says what they set and which rows got slower.

| What | Entry in `xtask/src/speed_budgets.rs` | Measured on the processor, under Xvfb | At 13 px, on the processor | On the graphics card, at 13 px (ticket #79) | With the glyph atlas, at 13 px (ticket #120) | With Skia, at 13 px (ticket #301) | With the component kit (ticket #343) | With frame layers (ticket #319) |
|---|---|---|---|---|---|---|---|---|
| The work for one keystroke: edit, layout and display list, from the key arriving to the end of the app's part of its frame | `TYPING_WORK` | 95 in 100 within 1.57 to 1.67 ms over five runs of 200 keys; the slowest 2.4 ms | 95 in 100 within 1.72 ms; the slowest 2.11 ms | 95 in 100 within 2.14 to 2.35 ms over three runs | 95 in 100 within 2.52 to 2.74 ms over three runs | 95 in 100 within 2.49 to 2.80 ms over three runs | 95 in 100 within 2.96, 2.72 and 2.65 ms over three runs, the median 2.23 to 2.25 ms | 95 in 100 within 0.77, 2.54 and 2.55 ms over three runs, the median 0.68, 2.35 and 2.34 ms |
| A key press to its frame: from the key arriving to its frame presented, and how many frames it took | `KEY_TO_FRAME` | 99 in 100 within 12.1 to 14.3 ms over five runs, every key in one frame; the slowest 15.0 ms | 99 in 100 within 14.51 ms, every key in one frame | 99 in 100 within 25.5 to 29.6 ms over three runs, every key in one frame; the median 21.3 to 22.5 ms, of which drawing on the graphics card and presenting 19.3 to 20.4 ms | 99 in 100 within 8.97 to 12.04 ms over three runs, every key in one frame; the median 7.78 to 8.18 ms, of which drawing on the graphics card and presenting 5.48 to 5.78 ms | 99 in 100 within 10.00 to 10.78 ms over three runs, every key in one frame, and with the toolbar shown 13.69 to 16.22 ms; the budget tightened from 36 to 20 ms | 99 in 100 within 14.00, 9.62 and 11.09 ms over three runs, every key in one frame, and with the toolbar shown 14.38, 14.78 and 13.60 ms | 99 in 100 within 13.61, 14.89 and 15.33 ms over three runs, every key in one frame, and with the toolbar shown 10.55, 13.25 and 12.94 ms |
| Scrolling fast through 200 notes: the wheel turned about 240 clicks a second, three body lines each, 78 px at 17 px and 60 px at 13 px, from the end of the large generated library to its start, through all 240 of its notes, counting frames whose app part, drawing and presenting take over 16.7 ms | `SCROLLING_SLOW_FRAMES` | 0.28 to 0.43 in 100 over five runs of about 22,500 frames each, with kinds and formats drawn; 0.04 to 0.23 in 100 from the skeleton | 0.00 in 100, in 15,691 frames, reading ahead without waiting (ticket #77); 1.37 in 100 in 15,126 frames before it | 3.94 to 7.96 in 100 over three runs of 5,360 to 5,536 frames, which the compositor paces at 60 Hz; the median frame 8.0 to 8.3 ms | 1.05 to 1.22 in 100 over three runs of 6,292 to 6,463 frames; the median frame 4.6 to 5.6 ms | 2.62 to 3.65 in 100 over three runs in each note order, of 6,286 to 6,555 frames; the budget tightened from 12 to 5 in 100 | 2.73 to 3.33 in 100 over three runs in each note order, of 7,247 to 7,351 frames | In 100, over three runs: 2.85, 2.39 and 2.54 in the written order, 2.32, 2.13 and 2.52 in the created and 1.83, 2.56 and 2.40 in the edited, of 7,513 to 7,586 frames each; the budget tightened from 5 to 4 in 100 |
| Drift while scrolling: every block drawn in two frames one after the other, while scrolling fast through 200 notes | `SCROLLING_DRIFT_PIXELS` | 0 pixels in every one of 112,271 frames over five runs | 0 pixels in every one of 15,691 frames | 0 pixels in every frame of three runs | 0 pixels in every frame of three runs | 0 pixels in every frame of three runs in each note order | 0 pixels in every frame of three runs in each note order | 0 pixels in every frame of three runs in each note order |
| Paper in place of blocks while scrolling fast: frames of the scrolling run that drew paper where blocks belong that storage had not sent yet or that were not laid out yet | `SCROLLING_PAPER_FRAMES` | not measured at 17 px | 0 frames in each of three runs of about 15,700 | 0 frames in each of three runs | 0 frames in each of three runs | 0 frames in each of three runs in each note order | 0 frames in each of three runs in each note order | 0 frames in each of three runs in each note order |
| The app's part of a frame while scrolling fast: the longest of the scrolling run, taking in replies, laying out at most a frame's amount of blocks and drawing the display list | `SCROLLING_APP_PART_MILLISECONDS` | not measured at 17 px | 7.2 to 7.4 ms over three runs | 14.0 to 17.7 ms over three runs | 18.1 to 21.4 ms over three runs | 18.7 to 22.9 ms over three runs in each note order; the budget stays at 24 ms, which a fifth above 22.9 would raise | 20.2 to 23.5 ms in eight of the nine, three runs in each note order, and **over the budget** in one, 24.2 ms in the created order; taken again, 21.0 to 22.4 ms | Over three runs, 19.5, 21.3 and 21.5 ms in the written order, 21.1, 18.5 and 21.0 ms in the created and 20.2, 20.1 and 20.7 ms in the edited; the budget raised from 24 to 26 ms on the owner's word, since the slowest was 21.5 ms, a fifth above it is 25.8, and 24 was missed in #314's run, at 25.0, and in #343's, at 24.2. In three later runs 18.0 to 23.5 ms ("Linux's budgets with frame layers", below) |
| The strip's pan: each frame's drawing, the main thread and the graphics card together, while the strip pans to each sidebar and back over the large generated library, drawn off the screen at an iPhone's size by `measure-layer-scenarios`, 1,000 frames | `STRIP_PAN` | none | none | none | none | none | none | 95 in 100 within 6.18, 4.91 and 5.83 ms over three runs, the median 2.49 to 2.58 ms and the slowest frame 6.72 ms; the budget, 8 ms, is about a third above the slowest run |
| Cold open on Linux, the first launch after an install: the median of 5, with the program's kept pipelines and the driver's shader cache emptied, from process start to the first presented frame | `COLD_OPEN_AFTER_INSTALL_MILLISECONDS` | not measured on the processor, which compiles nothing | not measured | 282.3 to 291.6 ms over three runs; compiling the shaders 156 ms of it | 300.8 to 309.5 ms over three runs; compiling the shaders 178 to 180 ms of it | 141.3 to 175.3 ms over three runs in each note order, and 164.8 to 181.3 ms in `first-use`; the budget tightened from 350 to 240 ms | 107.2 to 140.8 ms over three runs in each note order, and 120.7 to 143.4 ms in `first-use` | 102.4, 104.2 and 102.7 ms in the written order, 106.2, 106.3 and 102.6 ms in the created and 105.4, 107.6 and 104.1 ms in the edited, and 116.3, 117.0 and 114.2 ms in `first-use` |
| Cold open on Linux, the first launch on a library file: the median of 10, from process start to the first presented frame | `COLD_OPEN_FIRST_LAUNCH_MILLISECONDS` | 53.8 ms with kinds and formats drawn; 49.2 to 50.0 ms over four runs from the skeleton | 57.2 to 57.6 ms over three runs; one earlier run measured 74.5 ms, its launches from 53.4 to 117.3 ms | 115.5 to 118.6 ms over three runs | 119.0 to 120.4 ms over three runs | 106.6 to 123.1 ms over three runs in each note order; the budget stays at 150 ms, a fifth above the slowest | 91.0 to 122.9 ms over three runs in each note order | 88.8, 91.7 and 91.0 ms in the written order, 92.0, 91.9 and 91.9 ms in the created and 92.0, 95.5 and 93.8 ms in the edited |
| Cold open on Linux, a later launch: the median of 10, from process start to the first presented frame | `COLD_OPEN_LATER_LAUNCH_MILLISECONDS` | 41.4 ms with kinds and formats drawn; 35.8 to 37.6 ms over four runs from the skeleton | 46.8 ms | 116.7 to 118.9 ms over three runs; the shaders 10 ms from the kept pipelines | 118.0 to 122.9 ms over three runs | 93.2 to 121.3 ms over three runs in each note order; the budget stays at 150 ms | 93.3 to 118.9 ms over three runs in each note order | 88.3, 87.5 and 87.7 ms in the written order, 87.4, 87.5 and 86.6 ms in the created and 88.4, 89.4 and 90.2 ms in the edited |
| Cold open on Linux after a reboot, with the page cache dropped: the median of 5 | `COLD_OPEN_AFTER_REBOOT_MILLISECONDS` | 65.0 ms with kinds and formats drawn; 56.1 to 56.5 ms over four runs from the skeleton | 68.8 ms | 192.3 to 194.7 ms over three runs | 192.5 to 197.8 ms over three runs | 183.4 to 190.8 ms over three runs in each note order; the budget stays at 240 ms | 171.2 to 176.3 ms over three runs in each note order | 173.7, 174.1 and 176.4 ms in the written order, 174.6, 176.4 and 175.4 ms in the created and 176.4, 177.6 and 177.0 ms in the edited |
| Reading one screen of blocks from storage: 36 blocks at 17 px and 46 at 13 px on the storage thread, from sending the request to taking in its reply, over every screen of the large generated library on a first and a later launch | `READING` | 95 in 100 within 1.33 ms with kinds and formats drawn; 1.0 to 2.8 ms over eight runs from the skeleton, the slowest read 4.9 ms | 95 in 100 within 1.44 ms, reading 46 blocks a screen; the slowest read 4.85 ms; 2.32 ms in an earlier run | 95 in 100 within 1.65 to 3.33 ms over three runs; it draws nothing | 95 in 100 within 1.57 to 3.74 ms over three runs; it draws nothing | 95 in 100 within 0.85 to 0.92 ms over three runs; it draws nothing | 95 in 100 within 0.86, 0.96 and 1.01 ms over three runs | 95 in 100 within 0.86, 0.88 and 0.92 ms over three runs |
| Saving 3 unsaved blocks: the anchor's block of the 8,200-block note and the two after it, with the viewport anchor, from asking `notebook-library` for the save to taking in its answer, as the app waits for it on the interface thread, 100 saves | `SAVING` | 95 in 100 within 1.25 to 1.36 ms over five runs; the slowest 4.8 ms, the first save of a run | 95 in 100 within 1.32 ms; the slowest 4.54 ms, the first save | 95 in 100 within 1.27 to 1.31 ms over three runs; it draws nothing | 95 in 100 within 1.26 to 1.42 ms over three runs; it draws nothing | **Over the budget**: 95 in 100 within 3.31 to 3.40 ms over three runs, the first save 6.78 to 9.14 ms; it draws nothing, and is reported to the owner on #295 | **Over the budget**: 95 in 100 within 3.58, 3.33 and 3.65 ms over three runs, the median 2.03 to 2.23 ms, the first save 9.07 to 9.34 ms; over in six of nine later runs, 2.75 to 3.67 ms (#673) | **Over the budget in one**: 95 in 100 within 1.08, 3.04 and 2.66 ms over three runs, the median 0.55, 1.98 and 1.95 ms (#673); within it in six runs by #919, 2.23, 2.29, 2.30, 2.07, 2.03 and 2.01 ms ("What made a save slower", below), and in three of `livetree task speed`, 2.27, 2.12 and 2.10 ms |
| Writing a remote change of one slice: one `ApplyRemoteChange` of as many changed blocks of the 8,200-block note as a slice holds, with the sync engine's receipt and every trigger of the library file, from sending the request to the storage thread to taking in its reply, 100 changes (`measure-slice-writing`; `docs/design/sync.md`, "Applying a slice") | `SLICE_WRITING` | At the slice size of 16, with the storage changes of #215: 95 in 100 within 2.07 to 4.75 ms over six runs under the quiet lease, and 2.65 to 3.97 ms in four of six runs on a loaded machine; the other two missed it, at 21.95 ms (before the storage thread waited 50 ms to count itself idle) and 98.72 ms (with a load average of 20 on 12 threads) (`docs/design/storage.md`, "What sync will need"; `docs/not-yet.md`); it draws nothing | not measured | not measured | not measured | 95 in 100 within 5.44 to 5.60 ms over three runs; it draws nothing | 95 in 100 within 5.22, 5.50 and 5.39 ms over three runs | 95 in 100 within 1.70, 4.33 and 4.25 ms over three runs |
| The work for one keystroke while a pull is applied: a letter typed every 50 ms into block 4,100 of the 8,200-block note, with the frame after it, the app's part on the test host, while its sync engine, on a thread of its own, joins another device's library of 20,152 records and pulls and applies it, until the engine's round ends (`measure-saving-while-pulling`; `docs/design/sync.md`, "Applying a slice") | `TYPING_WHILE_PULLING` | 95 in 100 within 2.02, 2.28 and 2.53 ms over three runs of 153 to 158 letters under the quiet lease, the median 1.26 to 1.58 ms; it presents nothing | not measured | not measured | not measured | 95 in 100 within 2.07 to 2.10 ms over three runs; it presents nothing | 95 in 100 within 2.31, 2.78 and 2.42 ms over three runs | 95 in 100 within 2.02, 1.99 and 2.06 ms over three runs |
| Saving while a pull is applied: the save that comes due after every 4 letters of that typing, from the host's tick that makes it to its answer, while the engine's part work and the remote changes share the storage thread with it | `SAVING_WHILE_PULLING` | **Not held**: 95 in 100 within 42.75, 8.27 and 36.36 ms over three runs of 38 or 39 saves, the median 3.55 to 3.77 ms. A save waits for the piece of the engine's part work under way, about 2 ms at the median for a read for a merge or of the change queue, and the slowest pieces take 40 to 53 ms (`docs/not-yet.md`); it presents nothing | not measured | not measured | not measured | **Not held**: 95 in 100 within 4.46, 16.21 and 26.77 ms over three runs; it presents nothing | **Not held**: 95 in 100 within 12.11, 4.93 and 6.41 ms over three runs | **Not held**: 95 in 100 within 13.21, 24.15 and 18.63 ms over three runs |
| Taking in the sync engine's messages while a pull is applied: each wake of that run that finds messages from the engine, taking them in, which writes each remote change on the storage thread and waits for it, lays it out, and the frame after it: one slice's write, 8 ms, and 2 ms for the interface thread | `TAKING_IN_WHILE_PULLING` | 95 in 100 within 1.90, 2.07 and 2.28 ms over three runs of about 1,175 wakes, the slowest 22.4 to 24.1 ms; it presents nothing | not measured | not measured | not measured | 95 in 100 within 1.83 to 1.94 ms over three runs; it presents nothing | 95 in 100 within 2.23, 2.19 and 2.33 ms over three runs | 95 in 100 within 1.86, 1.86 and 1.85 ms over three runs |
| Scrolling the note list: the wheel turned over the note list of the large generated library one row at a time from its end to its start, 226 rows, in a 1200 by 900 window with the notes sidebar open, each turn and the frame after it, the app's part on the test host (`measure-note-list`, ticket #127) | `NOTE_LIST_SCROLLING` | 99 in 100 within 0.68 to 0.96 ms over three runs, the median 0.53 to 0.55 ms; it presents nothing | not measured | not measured | not measured | 99 in 100 within 0.60 to 0.85 ms over three runs; it presents nothing | 99 in 100 within 0.92, 0.91 and 0.91 ms over three runs | 99 in 100 within 0.81, 0.81 and 1.18 ms over three runs |
| Going to a note from the note list: a press and release on a row of the large generated library's note list every four rows down it, 60 presses, each with the read of the note's first screen it waits for and the frame after it, the app's part on the test host (`measure-note-list`, ticket #127) | `GOING_TO_A_NOTE` | 95 in 100 within 7.85 to 9.03 ms over three runs, the median 4.24 to 4.33 ms, the slowest 16.9 ms; it presents nothing | not measured | not measured | not measured | 95 in 100 within 8.12 to 9.97 ms over three runs; it presents nothing | 95 in 100 within 9.39, 8.79 and 10.76 ms over three runs | 95 in 100 within 9.10, 8.40 and 8.72 ms over three runs |
| Switching notebooks: a press on the other notebook in the notebook switcher's menu, between the large generated library's notebook and the small one written beside it, 40 times, each with the save and the read of the other notebook's first screen it waits for and the frame after it, the app's part on the test host (`measure-notebook-switching`, ticket #129) | `SWITCHING_NOTEBOOKS` | 95 in 100 within 20.20 to 36.35 ms over three runs, the median 13.58 to 16.72 ms, the slowest 39.6 ms: about 7 ms into the small notebook and 16 to 34 ms into the large one; it presents nothing | not measured | not measured | not measured | 95 in 100 within 22.36 to 44.41 ms over seven runs, the median 19.4 to 21.4 ms: about 7 ms into the small notebook and 20 ms into the large one, with some switches 14 to 27 ms slower at random, the same in `main` before Skia at one sitting (20.24 to 42.40 ms); it presents nothing. #301's 1.17 to 1.34 ms timed no switch: since the note order menu came (#131) the first menu button was its button, so the program changed the note order 40 times; it now presses the notebook switcher and fails when a switch does not land. The budget is 55 ms, about a quarter above the slowest, 44.41 ms | 95 in 100 within 21.73, 20.74 and 43.76 ms over three runs | 95 in 100 within 20.92, 40.98 and 20.23 ms over three runs |
| Changing a setting the notes are laid out at: in the settings pane, over the large generated library in a 1200 by 900 window, the font and the weight each chosen 20 times and the sliders of the line height, the text width, the paragraph spacing, the first line indent and the list item spacing each dragged 20 times between a quarter and three quarters of their way, each change with the frame that lays the notes out at it, the app's part on the test host (`measure-layout-settings`, tickets #201 and #202) | `CHANGING_A_LAYOUT_SETTING` | not measured | not measured | not measured | not measured | not measured | On 24 December 2026, over three runs, 95 in 100 within: the weight 7.50, 12.70 and 20.54 ms; the line height 6.50, 11.34 and 12.90 ms; the text width 7.64, 8.77 and 8.27 ms; the paragraph spacing 7.29, 6.95 and 9.91 ms; the first line indent 7.29, 7.29 and 7.19 ms; the list item spacing 7.06, 11.63 and 7.30 ms. The medians are 5.78 to 7.59 ms and the slowest change took 21.12 ms. The budget holds each setting on its own, and is about a fifth above the slowest, 20.54 ms. The font, added by #202 the same day, 8.27 ms in one run, its median 7.07 ms | 95 in 100 within, over three runs: the font 18.87, 7.02 and 7.07 ms; the weight 19.65, 10.68 and 7.37 ms; the line height 9.76, 6.53 and 6.44 ms; the text width 7.23, 7.58 and 7.67 ms; the paragraph spacing 7.24, 7.39 and 7.37 ms; the first line indent 7.62, 7.07 and 7.33 ms; the list item spacing 6.99, 7.01 and 7.26 ms |
| Dragging a slider over the appearance preview: a finger drags the line height 20 times between a quarter and three quarters of its way in the settings pane of an iPhone, 390 by 844, over the large generated library, each move with the frame that lays out the notes and the appearance preview at it, the app's part on the test host (`measure-layout-settings`, #710) | `DRAGGING_OVER_THE_APPEARANCE_PREVIEW` | not measured | not measured | not measured | not measured | not measured | On 25 December 2026, over three runs with other work on the machine, 95 in 100 within 5.97, 4.91 and 4.07 ms; the medians 3.15, 3.15 and 3.18 ms, and the slowest move 7.97 ms. The budget is about a third above the slowest, 5.97 ms, and half of a phone's frame of 16.7 ms | 95 in 100 within 7.96, 7.76 and 6.34 ms over three runs; **over the budget**, then 8 ms, in two of six later runs, 8.66 and 8.49 ms. With the processor kept busy between the moves, 2.88, 2.91 and 2.76 ms over three runs; the budget tightened from 8 to 4 ms. In three later runs 3.32, 2.85 and 2.85 ms ("Linux's budgets with frame layers", below) |
| Searching: each letter typed into the notes sidebar's search field, to the frame that shows the answer to its search, typing `rendezvous`, `a`, `the`, `garden kept` and `resume` a letter at a time four times over in the large generated library, 124 letters, with the search on the storage thread, which the app does not wait for, and the frames drawn while it is out, on the test host (`measure-search`, ticket #136) | `SEARCHING` | 95 in 100 within 25.40 to 34.64 ms over three runs, the median 14.25 to 14.69 ms, the slowest 53.1 ms; it presents nothing | not measured | not measured | not measured | 95 in 100 within 21.83 to 23.58 ms over three runs; it presents nothing | 95 in 100 within 22.89, 23.19 and 27.49 ms over three runs | 95 in 100 within 22.09, 22.16 and 22.05 ms over three runs |
| Opening and closing a sidebar: Ctrl+2 and Ctrl+1 opening and closing the info sidebar and the notes sidebar over the large generated library in a 1200 by 900 window, 20 times each, each frame while a sidebar slides, 2,800 frames, the app's part on the test host (`measure-sidebars`, the Phase 2 review) | `SIDEBARS` | 99 in 100 within 0.37 to 0.39 ms over three runs, the median 0.14 ms, the slowest 5.5 to 8.4 ms; it presents nothing | not measured | not measured | not measured | 99 in 100 within 0.34 to 0.36 ms over three runs; it presents nothing | 99 in 100 within 0.92, 1.04 and 1.03 ms over three runs, the median 0.14 ms | 99 in 100 within 1.01, 1.04 and 0.99 ms over three runs, the median 0.09 ms |
| A frame with one animation running: the kit's animation page of the test app in a 400 by 360 app area, "Spring" pressed 40 times, each moving its box 200 pixels on the theme's spring until it rests, each frame of it, 1,760 frames at #345, the app's part on the test host (`measure-animation`, ticket #345) | `ANIMATION_FRAME` | not measured | not measured | not measured | not measured | 99 in 100 within 0.018, 0.032 and 0.033 ms over three runs on 5 December 2026 under the quiet lease, the median 0.010 ms, the slowest 0.049 to 0.133 ms; it presents nothing, and the budget, 0.05 ms, is half above the slowest run | Before ticket #675, **over the budget**: 99 in 100 within 0.094, 0.100 and 0.114 ms over three runs, of 1,720 frames, the median 0.021 to 0.024 ms. After it, 99 in 100 within 0.013 to 0.052 ms over thirteen runs, two of them over the budget, 0.051 and 0.052 ms, the median 0.005 to 0.006 ms, or 0.010 to 0.019 ms in a run that starts slow; 99 in 100 within 0.049 ms in #343's closing run ("A frame with one animation running within its budget again", below) | 99 in 100 within 0.014, 0.015 and 0.015 ms over three runs, the median 0.005 to 0.006 ms |
| No stutter on a first use on Linux: the slowest frame after the first of 5 first launches after an install, each opening, scrolling with the wheel, typing and opening each sidebar (`first-use`, ticket #301) | `FIRST_USE_SLOWEST_FRAME_MILLISECONDS` | not measured | not measured | not measured | not measured | Not held by #301: 33.5, 45.1 and 36.5 ms over three runs, the notes sidebar's first opening; held since #497, with the app's views warmed up: 22.8, 25.7 and 24.2 ms over three runs; the budget is two refreshes, 33.3 ms | 27.8, 30.0 and 28.9 ms over three runs | 25.7, 24.4 and 25.3 ms over three runs |
| No stutter on a later launch on Linux: the slowest frame after the first of 5 later launches, each opening, scrolling with the wheel, typing and opening each sidebar, with the caches the launch after an install filled (`first-use`, #497) | `FIRST_USE_LATER_LAUNCH_SLOWEST_FRAME_MILLISECONDS` | not measured | not measured | not measured | not measured | 23.0, 20.7 and 23.7 ms over three runs with the warm-up; 20 to 26 ms in every arrangement by #301; the budget is two refreshes, 33.3 ms | 28.2, 32.2 and 26.7 ms over three runs | 22.8, 22.3 and 22.1 ms over three runs |
| A frame in which nothing changed: the large generated library in a 1200 by 900 window with both sidebars open, at rest, each frame drawn that the app did not ask for, with no time passing so that the caret does not blink, 1,000 frames after 1,000 not timed, the app's part on the test host (`measure-unchanged-frames`, ticket #343) | `UNCHANGED_FRAME` | not measured | not measured | not measured | not measured | not measured | 99 in 100 within 0.103, 0.137 and 0.099 ms over three runs, the median 0.082 to 0.083 ms, the slowest 0.127 to 0.172 ms; it presents nothing, and the budget, 0.18 ms, is about a third above the slowest run | 99 in 100 within 0.056, 0.051 and 0.090 ms over three runs, the median 0.045 to 0.048 ms |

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
  budget for the work of a keystroke is not raised: it goes to the owner with the phase, since Linux's budgets are
  set again with frame layers (#319) and a keystroke's cost is #413's.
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
  closing run below. "What made a save slower", below, has why.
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

## Instruction counts on the test host

`cargo xtask instruction-counts` counts the instructions of each user interaction on the test host under Valgrind
3.26.0's Callgrind, and the job `instruction-counts` of `.github/workflows/checks.yml` holds each count to its baseline
in `crates/notebook-test-support/instruction-counts/baseline.txt` on every pull request (`docs/tasks.md`). Nothing is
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
`dragging-a-slider-over-the-appearance-preview` (#710) is three moves of a finger on the line height.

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

- **Threads.** The storage thread's work in a counted step comes in whole, since the script's storage link waits for
  every reply, but how its frees interleave with the main thread's moves `malloc`'s free lists, and with them `memcpy`
  in a reallocation and the cost of `malloc` itself, by up to about 0.5% of a count in a busy run, measured while the
  counts still held the runner's checks: the two scripts of the most frames and sidebars spread most. One at a time on
  a quiet machine `typing-a-key` spread 0.004% over eight runs and `scrolling-the-notebook-view` 0.004% over five;
  twelve at once, 0.03% and 0.24%. Valgrind's `--fair-sched=yes` left the spread as it was.
- **Lists that grow.** A list of drawn items that takes no room ahead grows several times as it fills, and each time the
  allocator either makes it longer where it is or copies it, by what lies behind it, which the threads' frees move as
  above. The notebook view's list was one until #877. On 25 December 2026, 24 runs of `closing-the-info-sidebar` at
  once on the Linux machine fell on counts about 48,000 instructions apart, 0.8% from the least to the most, nearly all
  of it `memcpy` inside `realloc`, and the job counted the same code from 12,017,456 to 12,459,491, 3.7%. The baselines
  of it and of `opening-the-info-sidebar` were therefore the highest counts seen until the list took its room at once
  (#877) and each block kept its drawing (#878). Counted again that day at bc251559 (#884), seven runs each:

  | Interaction | The job | Spread of the job | The Linux machine | Spread there |
  |---|---|---|---|---|
  | `closing-the-info-sidebar` | 10,128,138 to 10,136,872 | 0.09% | 10,128,295 to 10,138,001 | 0.10% |
  | `opening-the-info-sidebar` | 12,169,274 to 12,194,202 | 0.20% | 12,164,065 to 12,192,391 | 0.23% |

  #884 also had `DisplayList::push` print each growth of a list past its room in the counted steps of every script, the
  interface kit's lists among them. In these two interactions there was none. The lists of a note date, a note separator
  and the caret never outgrow their first room, and that of the composing underlines is made only while text is
  composed, which neither script does. In other interactions lists still grow where a paragraph is drawn for the first
  time (`crates/text-layout/src/paragraph.rs`), where the Appearance preview draws a whole viewport (`draw_viewport`),
  and in the kit's overlays and text fields: most often, 64 times, in `dragging-a-slider-over-the-appearance-preview`.
  They are left as they are, since no interaction spread by more than 0.23% in the seven runs on the Linux machine.
- **The wall clock.** The test host's time is the script's and the app reads no clock of its own. The storage thread
  checkpoints its write-ahead log after 50 ms idle by the wall clock, which can fall in a counted step under
  Valgrind's slowdown; in sixteen runs of `scrolling-the-notebook-view` at once, `checkpoint_past` ran in no counted
  step.
- **HashMap's random seed.** The maps of `std`'s `RandomState` hash differently each run; the difference between two
  runs' maps came to under a hundred instructions.
- **The machine.** The runner's counts are within 0.4% of this machine's, by glibc's choice of `memcpy` for each
  processor and the fonts each has: so the baselines come from the runner alone.

The gate allows 1% of growth (`xtask/src/instruction_counts/rule.rs`). Where a baseline is the middle of several runs
of the job, no run measured was more than 0.20% from it (`opening-the-info-sidebar`), so unchanged code passes. A count
may shrink by any amount: on 10 December 2026 a shrink past 1% failed too, and the small savings of several merges,
together past it, failed pushes of the phase branch that had grown nothing. A pull request that shrinks a count by much
lowers its baseline, or a later growth can take the room back unseen. To set a baseline again, put the job's line of
each count that moved from its log into a file, from the interaction's name on, and run `cargo xtask instruction-counts
--measured <file> --write "<why>"`; a change that adds a script adds its baseline the same way. When a job ran more
than once, take each run's log with `gh api --allow-escape-sequences repos/maoniva/notebook/actions/jobs/<job>/logs`:
`gh run view --job <job> --log` prints the latest run's log for every one of them.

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

The budget of a sidebar's fade is `SIDEBARS`, 99 in 100 frames within 2 ms, which counts the app's part alone on the
test host on Linux. No budget covers a fade on the Mac. In the first run the app's part held those 2 ms there too: a
median of 0.38 ms and 99 in 100 within 1.58 ms over the 184 frames the run drew. In 92 more the app's picture had not
changed, so nothing was drawn, but the window's chrome could still change, which is why the changes outnumber the frames
drawn. The host's change of the window comes on top
and is in no budget: 217 of 221 changes in that run took under 2 ms and 208 of 221 in the second, so 96 in 100 of the
two together, which would miss a budget of 99 in 100 within 2 ms. The edge fades all the same, because the gaps between
frames in the table were no longer with the changes than without, but for 0.1 ms in the first fade.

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

- **Two budgets are not held in every run, with the checker or without it.** #870 holds the refreshes and #889 the
  drawing of typed frames. The two averages of 8 runs were 8.88 ms where the spec began and 8.87 ms at its end.
- **The drawing of typed frames rose before this spec.** At `14d0fb434`, before the polish spec and the Appearance
  settings, 8 runs gave 4.31 to 4.50 ms, an hour sooner. The frames over 7 ms are nearly all in the first 0.4 seconds of
  typing, about 20 in a run that were not there before. The sidebar buttons and the window's own fade then, which is the
  likely cause and was not tried.
- `trace typing` ends by itself now. It asked the window to close by `performClose`, which did nothing once typing had
  faded the window's buttons.
- On Linux every instruction count was within the 1% allowed over its baseline. The three with a checker were 0.07 to
  0.29% over theirs: a typed key beside two underlined words 3,464,820 against 3,456,016, a corrected word 3,405,843
  against 3,403,436 and ten turns of the wheel 50,013,988 against 49,871,128.
- The simulator was not timed with checking on.

### With frame layers

Measured on 26 December 2026 by #322 on the same M1 Mac, display and library, with the kit's list as it stays,
animations and overlays: three runs of `tools/speed-mac.sh` at one sitting, of 12699ced built without the switches of
frame layers, at load averages of 2.2 to 4.2, the owner away.

| What | Entry in `xtask/src/speed_budgets.rs` | Three runs | Budget |
|---|---|---|---|
| The work for one keystroke | `TYPING_WORK` | 95 in 100 within 1.88, 1.96 and 2.43 ms | 3 ms |
| A key press to its frame | `KEY_TO_FRAME` | 99 in 100 within 7.88, 8.38 and 8.18 ms, every key in one frame | 99 in 100 within 20 ms |
| Select All in the 8,200-block note, from the key to its frame | none | 572.8, 574.7 and 573.5 ms | none |
| Saving 3 unsaved blocks | `SAVING` | 95 in 100 within 2.90, 2.45 and 2.80 ms | 3 ms |
| A frame's drawing, scrolling the notebook view, three traces a run | `MAC_FRAME_DRAWING` | 95 in 100 within 7.45, 7.57 and 7.45 ms; 8.19, 7.61 and 7.77; 8.05, 7.43 and 7.93 | 95 in 100 within 9 ms, unchanged |
| The same, scrolling the note list | `MAC_FRAME_DRAWING` | 7.19, 7.24 and 7.52 ms; 7.21, 7.18 and 7.57; 7.42, 7.15 and 7.20 | the same |
| The same, typing | `MAC_FRAME_DRAWING` | 8.81, 8.38 and 8.04 ms; 7.80, **9.17** and 8.80; 8.71, 8.78 and **9.12** | the same, **over in 2 of 9 traces** |
| Refreshes that wanted a frame and got none, scrolling the notebook view | `MAC_REFRESHES_WITHOUT_A_FRAME` | 48 of 347, 27 of 326 and 22 of 321; 52 of 351, 19 of 318 and 63 of 362; 55 of 354, 47 of 346 and **74 of 373** | At most 19 in 100, unchanged, **over in 1 of 9 traces**, at 19.8 |
| The same, scrolling the note list, and typing | `MAC_REFRESHES_WITHOUT_A_FRAME` | 1 to 3 of 240 to 242; 1 to 6 of 201 to 206 | the same |
| Cold open, the first launch after an install, the median of 5 | `MAC_COLD_OPEN_AFTER_INSTALL_MILLISECONDS` | 514.8, 535.3 and 491.3 ms | 1000 ms |
| Cold open, a later launch, the median of 10 | `MAC_COLD_OPEN_LATER_LAUNCH_MILLISECONDS` | 254.9, 255.0 and 257.3 ms | 300 ms |

- **`tools/speed-mac.sh` passed in the first run and failed in the other two**, each on one trace or two of the two
  frame budgets. Every other budget it reads held in all three.
- **Of the three budgets of a scroll against `NSTextView`, one is over too**: `MAC_SCROLLING_LATE_FRAMES`, in a trackpad
  drag (#921) and a drag of the scroll bar (#474) ("Scrolling against NSTextView with frame layers").
- **Neither frame budget is set anew.** A fifth to a half above the slowest would be 11.0 to 13.8 ms and 23.8 to 29.8
  in 100, and a budget only tightens. The scroll of the notebook view alone, at most 8.19 ms, would give 9.8 to 12.3.
- **The cold open after an install could be tightened**, since a half above its slowest median is 803 ms against 1000. It
  stays: #501's medians were 746 to 767 ms, and these, 491 to 535, are those of one sitting.
- **The misses are not of frame layers.** 444f3174, where this spec began, was timed in turns with this build, three
  traces of each, and with it drawn straight through and with the panes' kind on:

| What, three traces each | 444f3174 | The kit's list | Straight through | The panes' kind on too |
|---|---|---|---|---|
| 95 in 100 drawn within, ms, scrolling the notebook view | 7.56, 7.99, 7.88 | 7.93, 7.97, 7.30 | 7.52, 7.77, 7.93 | 6.92, 6.93, 6.24 |
| 95 in 100 drawn within, ms, scrolling the note list | 7.80, 7.12, 7.29 | 7.49, 7.52, 7.55 | 7.58, 7.73, 7.42 | 6.44, 6.78, 6.90 |
| 95 in 100 drawn within, ms, typing | 8.70, **9.12**, 8.37 | 8.00, **9.35**, 8.62 | 8.91, 8.86, 8.47 | 5.37, 5.89, 5.92 |
| Refreshes without a frame, in 100, scrolling the notebook view | 4.8, 17.6, 15.8 | 19.0, 5.7, 8.0 | 7.1, 17.4, 17.4 | **19.2**, 9.1, 1.3 |

- **The two are known.** #889 holds the drawing of typed frames and #870 the refreshes. Typing draws about 30 frames in
  the first 450 ms after its first key, at a median of 7.4 to 8.4 ms, and from then on 95 in 100 within 3.7 to 5.2 ms.
  Those first frames are over 5 in 100 of the 222, so the budget reads them and not the typed keys.
- With the panes' kind on too, every trace was drawn faster, typing by 2 to 4 ms, and none went over the drawing budget.
  The kind is off because it is slower on Linux ("The Mac app's scenarios").

#### The frames drawn as typing starts

Measured on 26 December 2026 by #923 on the same M1 Mac, display and library, for the miss #889 recorded.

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
- **The two scrolls read lower too**, by about 2.5 ms than in the runs above. That this change made them so is not
  shown: those runs were of another sitting, not in turns with these. The chrome rests part faded during a scroll, which
  would make it likely.
- **The refreshes without a frame are as near their budget as before.** #870 still holds them.
- **The cold opens were slower than in the runs above, and not for this change.** In turns, four medians each way,
  at load averages of 5.3 to 7.9, a later launch took 281.8 to 301.9 ms with it and 305.1 to 322.2 without, and a first
  launch after an install 679.0 to 743.4 and 742.4 to 768.4. So on a busier Mac a later launch can go over its 300 ms.
- After these runs the bounds of a fill that is turned, or has edges between device pixels, grew by one pixel on each
  side, so that its smoothed edges are not cut off. The Mac was not timed again for it.
- **No limit is changed.** By the usual rule 5.31 ms, the slowest of the 27 traces, would set the drawing's limit at 6.4
  to 8.0 ms.

### The simulator with frame layers

Measured on 26 December 2026 by #323 on the same M1 Mac, in the iOS 26.5 simulator's iPhone 17 Pro, by three runs of
`tools/measuring-simulator.sh` at build 2627b2eaf: the same pass as #344's, above, each run a first launch after an install,
with the kit's list of layers, animations and overlays. Each run recorded no problem. The load average was 4.2 at the end.

| What | Entry in `xtask/src/speed_budgets.rs` | Three runs | Budget |
|---|---|---|---|
| Each frame's drawing, the main thread and the graphics card together, 95 in 100 within | `SIMULATOR_FRAME_DRAWING` | 3.683, 3.790 and 3.677 ms over 2352, 2351 and 2355 frames | 5.5 ms, was 6 |
| Refreshes that wanted a frame and got none, of those that wanted one | `SIMULATOR_REFRESHES_WITHOUT_A_FRAME` | 29 of 2362, 30 of 2362 and 31 of 2366, at most 1.31 in 100 | 1.9 in 100, was 2 |
| The strip's pans and settlings, 18 of each in each run | none | 1041, 1040 and 1044 frames, of which 1, 1 and none took two refreshes or more | none |
| The notes sidebar's first opening, which held the slowest frame after the first | none | 12.7, 11.0 and 11.6 ms | none |
| Cold open, a first launch after installing | none | 1280.5, 1085.9 and 1092.1 ms | none |
| The warm-up's slowest step, of 28 views drawn | none | 10.9, 12.0 and 27.4 ms | none |

- **Both budgets are set anew** by the usual rule, a fifth to a half above the slowest run: 5.5 of 4.5 to 5.7 ms, and 1.9 of
  1.6 to 1.97 in 100. The simulator has no other budget.
- As before, 28 to 30 of the refreshes without a frame in each run are in the typing.
- The three runs are from before #923 merged and were not repeated after it.
- **`tools/measuring-simulator.sh` passes with the new budgets**, half an hour later with the memory limit of two screens
  (1d3082de5): 95 in 100 within 2.893, 2.902 and 2.959 ms, about #344's times, and 30 of 2364, 29 of 2360 and 30 of 2363
  refreshes. So the two sittings differ by more than the runs of one.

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
  scrolls play one input a refresh. One more frame leaves room for one frame the trace counts at the edge of a refresh.
- The drag of the scroll bar misses it: `docs/research/macos-scrolling.md` says why, and issue #474 holds it.
- On 21 and 22 November 2026 the trackpad drag measured 15 to 20 frames late against `NSTextView`'s 2 on the commit
  this table was measured at, and 12 to 18 against 1 to 2 on `phase-1-fixes`, at one sitting: over the budget on
  both, so what changed is the Mac or how it was loaded, not the app.
- The bounce is compared with `NSScrollView` over a plain document view, which it equals after every input;
  `NSTextView` goes 6 to 11 points further (`docs/research/macos-scrolling.md`, "The bounce").

### Scrolling against NSTextView with frame layers

Measured on 26 December 2026 by #322 with `tools/compare-scrolling-mac.sh`, three runs at one sitting on the same Mac,
display and library, with the kit's list as it stays, build 37767a89, at load averages of 1.1 to 2.7. The change
to the tracer after that build touches only the lines it writes to the frame log.

| What | Entry in `xtask/src/speed_budgets.rs` | Three runs, the app and `NSTextView` | Budget |
|---|---|---|---|
| Frames late after input, a trackpad drag | `MAC_SCROLLING_LATE_FRAMES` | 9 and 1, 16 and 1, 16 and 1 of 60 | 1 more, **over in all three** |
| The same, a wheel | the same | 1 and 1 of 20 in each | 1 more |
| The same, past the start | the same | 10 and 12, 11 and 12, 11 and 11 of 15 | 1 more |
| The same, past the end | the same | 12 of 15 and 11 of 16 in each | 1 more |
| The same, a drag of the scroll bar | the same | 29 of 56 and 21 of 45, 32 of 55 and 26 of 44, 28 of 55 and 27 of 47 | 1 more, **over in two** |
| Frames that drew no blocks | `MAC_SCROLLING_FRAMES_DRAWING_NO_BLOCKS` | 0 in every scroll | 0 |
| The notes drawn with the bounce | `MAC_SCROLLING_BOUNCE_DRAWN_WITHIN_POINTS` | within 0.5 points | 1 point |

- **The trackpad drag missed before frame layers too.** In six turns each, 444f3174, where this spec began, had 5, 6,
  16, 15, 2 and 9 frames late, over in five, and this ticket's build 15, 16, 5, 5, 10 and 14, over in six, against
  `NSTextView`'s 1 to 3. The two spread alike, so six turns show no difference and do not rule out a small one. #921
  holds it.
- **#474 holds the scroll bar's drag.** No limit is changed: a budget only tightens, and this
  one is already over in both drags.

## Frame layers

The scenarios that judge the kinds of layer the kit declares (`docs/architecture.md`, "Frame layers"), and the runs that
set a band's length.

### The seven scenarios on Linux

Measured on 26 December 2026 by #318 on the Linux machine (Intel UHD 630, Mesa's `anv` driver, a 1200 × 900 window at a
scale of 1, the large generated library; the strip's pan and the spinner off the screen at an iPhone's size) with
`livetree task layer-scenarios`. A cell holds a frame's drawing, the main thread and the graphics card together, that 95
in 100 frames are within, in ms: the middle run of three, then all three in the order they ran. The spread is the
larger of the two ways' ranges. "Refreshes" are the whole refreshes that long frames took in each run, an estimate of
those missed (`docs/tasks.md`). "Kept" is the most bytes of kept images in any frame, in MB, launch included.

**The list that stays** is animations and overlays, build dffc5db3, with the measuring patch of "Skia's own caches"
below applied; the second row of a sidebar sliding is of build 7b2e6d22, which draws the same. A row of a kind that was
taken off turns that kind on again beside those two.

| Scenario | Kinds judged | On | Off | Spread | With the layer | Refreshes, on / off | Kept, on / off | The kind |
|---|---|---|---|---|---|---|---|---|
| The strip's pan | `panes` | 7.03 (7.07, 5.93, 7.03) | 5.35 (5.35, 5.08, 6.27) | 1.19 | slower by 1.68 | 0, 0, 0 / 0, 0, 0 | 33.8 / 0.0 | taken off |
| The notebook view's scroll | `notebook-view` | 9.45 (9.62, 9.45, 9.18) | 7.31 (7.08, 7.49, 7.31) | 0.45 | slower by 2.14 | 10, 17, 5 / 12, 10, 14 | 17.3 / 0.0 | taken off |
| The note list's scroll | `scrolled-content` | 7.14 (7.15, 7.12, 7.14) | 6.68 (6.65, 6.68, 6.85) | 0.19 | slower by 0.46 | 0, 0, 0 / 0, 0, 0 | 11.1 / 0.0 | taken off |
| A sidebar sliding | `panes`, `animations` | 6.29 (6.33, 6.29, 6.27) | 6.57 (6.57, 6.65, 6.54) | 0.11 | faster by 0.28 | 2, 1, 0 / 0, 0, 1 | 1.7 / 0.0 | judged apart |
| A sidebar sliding | `animations` | 6.60 (6.60, 6.69, 6.58) | 6.63 (6.63, 6.61, 6.67) | 0.11 | within the spread | 3, 0, 0 / 2, 2, 0 | 0.0 / 0.0 | stays |
| The toolbar's fade | `animations` | 7.64 (7.64, 7.55, 7.83) | 8.41 (8.41, 8.45, 8.37) | 0.28 | faster by 0.78 | 0, 0, 0 / 0, 0, 0 | 0.2 / 0.0 | stays |
| A spinner over a still screen | `root` | 4.25 (4.23, 4.26, 4.25) | 2.15 (2.17, 2.15, 2.15) | 0.03 | slower by 2.10 | 0, 0, 0 / 0, 0, 0 | 24.1 / 0.0 | taken off |
| Typing in a note | `notebook-view` | 12.92 (12.92, 15.16, 12.79) | 4.96 (4.79, 4.97, 4.96) | 2.37 | slower by 7.96 | 2, 1, 0 / 0, 0, 0 | 2.3 / 0.0 | taken off |

**Animations in every scenario they could slow**, the same list without the patch. The spinner's shape turns in the
kit's animation view, so it is one: its image, of 14,400 bytes, is composed in each frame with the kind on and none is
with it off.

| Scenario | On | Off | Spread | With the layer |
|---|---|---|---|---|
| The toolbar's fade | 7.61 (7.59, 8.28, 7.61) | 8.72 (8.60, 8.72, 8.90) | 0.69 | faster by 1.11 |
| A sidebar sliding | 6.68 (6.75, 6.66, 6.68) | 6.67 (6.67, 6.70, 6.64) | 0.09 | within the spread |
| The strip's pan | 4.71 (4.25, 4.71, 6.21) | 5.94 (4.49, 5.94, 6.18) | 1.96 | within the spread |
| The notebook view's scroll | 7.31 (7.15, 7.31, 7.31) | 7.14 (7.14, 7.07, 7.30) | 0.23 | within the spread |
| The note list's scroll | 6.66 (6.66, 6.65, 6.82) | 6.81 (6.59, 6.81, 6.86) | 0.27 | within the spread |
| Typing in a note | 4.92 (4.94, 4.87, 4.92) | 4.91 (4.91, 4.75, 4.93) | 0.18 | within the spread |
| A spinner over a still screen | 2.05 (1.83, 2.05, 2.13) | 2.05 (1.97, 2.05, 2.06) | 0.29 | within the spread |

- **A sidebar sliding says nothing of animations alone.** The sidebar declares no animation layer, so its frames
  compose no kept image and are drawn the same both ways.
- **Overlays** are a kind that no scenario judges. It stays unjudged.
- **The kinds lean on each other.** While scrolled content and the panes were both on, scrolled content was faster in
  its own scenario, and so were the panes in the second of two rounds; in the first they were within the spread. That
  was with the root and the notebook view off; with those on too, the note list's scroll was within the spread. With one
  off, the other is slower in its own. So the order kinds are judged in matters, and some scenarios are slower with the
  short list than they were with both on: the note list's scroll 6.68 against 6.30, a sidebar sliding 6.68 against 5.80
  and the toolbar's fade 7.61 against 6.64. The strip's pan, at 4.7 to 5.4 against 5.66, differs by less than its
  spread. #322 and #323 turned both on together ("The Mac app's scenarios", "The simulator's scenarios").

### The Mac app's scenarios

Measured on 26 December 2026 by #322 on the owner's M1 Mac, in the Mac app, with the large generated library, in a
window on the display marked for agents (60 Hz, a scale of 2, leased alone), with `tools/layer-scenarios-mac.sh`. The app
drives itself in the script driver's scroll traces, so a run holds the same input each time. The cells are those of the
table for Linux above, and a frame's drawing is to the graphics card's finishing it (`GPUEndTime`), as in
`MAC_FRAME_DRAWING`. All runs are of one build, 12699ced with
`docs/measuring-patches/skia-caches-and-joined-bands-in-the-mac-app-on-12699ced.patch`, at one sitting from 8:38 to
9:41, at load averages of 2.2 to 4.9, the owner away. No quiet lease was held (`docs/machines.md`). The strip's pan
does not run on the Mac, whose app has no strip, nor does the spinner, which no page of the app shows yet. "Refreshes"
is the same estimate from long frames as on Linux. It is not the count of refreshes that wanted a frame and got none,
which the budget's traces give ("With frame layers") and these runs did not keep.

A row turns its kinds on beside those the kit has on, animations and overlays, and off for the other three runs.

**Animations stay.** They are faster in the toolbar's fade and within the spread in the other four.

| Kinds judged | Scenario | On | Off | Spread | With the layer | Refreshes, on / off | Kept, on / off |
|---|---|---|---|---|---|---|---|
| `animations` | The toolbar's fade | 7.51 (7.60, 7.44, 7.51) | 9.54 (9.35, 9.54, 9.78) | 0.43 | faster by 2.03 | 0, 0, 0 / 0, 0, 0 | 0.9 / 0.0 |
| `animations` | The notebook view's scroll | 6.28 (6.14, 6.28, 6.40) | 6.30 (6.30, 6.16, 6.43) | 0.27 | within the spread | 0, 0, 0 / 0, 0, 0 | 0.0 / 0.0 |
| `animations` | The note list's scroll | 7.08 (7.08, 7.06, 7.09) | 7.06 (7.06, 7.32, 7.03) | 0.29 | within the spread | 0, 0, 0 / 0, 0, 0 | 0.0 / 0.0 |
| `animations` | A sidebar sliding | 6.33 (6.33, 6.28, 6.35) | 6.31 (6.47, 6.15, 6.31) | 0.32 | within the spread | 0, 1, 0 / 0, 0, 0 | 0.0 / 0.0 |
| `animations` | Typing in a note | 2.96 (2.96, 2.91, 3.32) | 3.01 (3.16, 3.01, 2.97) | 0.41 | within the spread | 1, 0, 1 / 0, 0, 0 | 0.0 / 0.0 |

As on Linux, the sidebar declares no animation layer, so its row says only that the kind costs nothing there.

**The panes and scrolled content**, together and apart. The kit has both off.

| Kinds judged | Scenario | On | Off | Spread | With the layer | Refreshes, on / off | Kept, on / off |
|---|---|---|---|---|---|---|---|
| `scrolled-content`, `panes` | The notebook view's scroll | 5.83 (5.94, 5.83, 5.67) | 6.62 (6.62, 6.43, 6.67) | 0.28 | faster by 0.79 | 0, 0, 1 / 0, 4, 0 | 18.1 / 0.0 |
| `scrolled-content`, `panes` | The note list's scroll | 5.77 (5.79, 5.76, 5.77) | 7.05 (7.05, 6.96, 7.25) | 0.29 | faster by 1.28 | 0, 0, 1 / 0, 0, 1 | 20.1 / 0.0 |
| `scrolled-content`, `panes` | A sidebar sliding | 5.82 (5.96, 5.68, 5.82) | 6.39 (6.37, 6.55, 6.39) | 0.28 | faster by 0.57 | 5, 0, 4 / 1, 0, 3 | 17.3 / 0.0 |
| `scrolled-content`, `panes` | The toolbar's fade | 7.59 (7.89, 7.59, 7.57) | 7.70 (7.84, 7.69, 7.70) | 0.32 | within the spread | 0, 0, 0 / 0, 7, 0 | 15.2 / 0.9 |
| `scrolled-content`, `panes` | Typing in a note | 3.01 (3.01, 3.04, 2.79) | 2.98 (3.04, 2.98, 2.82) | 0.24 | within the spread | 0, 0, 0 / 0, 0, 0 | 14.1 / 0.0 |
| `panes` | The notebook view's scroll | 5.78 (5.78, 5.67, 5.85) | 6.55 (6.42, 6.64, 6.55) | 0.22 | faster by 0.77 | 0, 0, 0 / 0, 0, 0 | 6.7 / 0.0 |
| `panes` | The note list's scroll | 6.42 (6.35, 6.60, 6.42) | 6.95 (6.95, 7.00, 6.95) | 0.25 | faster by 0.53 | 0, 2, 0 / 0, 2, 0 | 3.5 / 0.0 |
| `panes` | A sidebar sliding | 5.67 (6.04, 5.65, 5.67) | 6.43 (6.43, 6.74, 6.30) | 0.44 | faster by 0.76 | 1, 2, 0 / 0, 6, 0 | 6.7 / 0.0 |
| `panes` | The toolbar's fade | 6.19 (6.58, 6.19, 6.10) | 7.52 (7.35, 7.52, 7.62) | 0.48 | faster by 1.33 | 0, 0, 0 / 0, 0, 0 | 4.4 / 0.9 |
| `panes` | Typing in a note | 3.07 (3.17, 2.99, 3.07) | 2.99 (3.21, 2.87, 2.99) | 0.34 | within the spread | 1, 0, 0 / 1, 0, 0 | 3.5 / 0.0 |
| `scrolled-content` | The notebook view's scroll | 6.21 (6.41, 6.21, 6.12) | 6.29 (6.11, 6.30, 6.29) | 0.29 | within the spread | 0, 2, 0 / 0, 2, 0 | 7.9 / 0.0 |
| `scrolled-content` | A sidebar sliding | 6.65 (6.72, 6.62, 6.65) | 6.32 (6.36, 6.32, 6.23) | 0.12 | slower by 0.33 | 0, 0, 6 / 0, 5, 0 | 7.2 / 0.0 |
| `scrolled-content` | The toolbar's fade | 8.59 (8.59, 8.67, 8.58) | 7.65 (7.65, 7.79, 7.62) | 0.17 | slower by 0.94 | 1, 0, 0 / 1, 0, 0 | 8.2 / 0.9 |
| `scrolled-content` | Typing in a note | 2.99 (2.99, 2.98, 3.10) | 2.92 (3.33, 2.92, 2.88) | 0.45 | within the spread | 0, 0, 0 / 0, 2, 0 | 7.2 / 0.0 |
| `scrolled-content` | The note list's scroll | 6.91 (6.93, 6.91, 6.83) | 7.04 (6.91, 7.22, 7.04) | 0.30 | within the spread | 3, 0, 0 / 0, 0, 1 | 13.1 / 0.0 |
| `panes`, `animations` | A sidebar sliding | 5.73 (5.78, 5.58, 5.73) | 6.32 (6.26, 6.38, 6.32) | 0.20 | faster by 0.58 | 0, 0, 0 / 0, 0, 0 | 6.7 / 0.0 |

- **Together** they are slower in none of the five and faster in three.
- **The panes alone** are faster in four and within the spread while typing. The Mac gives no reason to have them off:
  the strip's pan and the note list's scroll on Linux do ("How the list was reached").
- **Scrolled content alone** is slower in a sidebar's slide and in the toolbar's fade, so the Mac would take it off too.

**The notebook view and the root.** The kit has both off.

| Kinds judged | Scenario | On | Off | Spread | With the layer | Refreshes, on / off | Kept, on / off |
|---|---|---|---|---|---|---|---|
| `notebook-view` | The notebook view's scroll | 5.95 (6.01, 5.94, 5.95) | 6.66 (6.66, 6.65, 6.93) | 0.27 | faster by 0.71 | 0, 0, 0 / 0, 0, 0 | 64.5 / 0.0 |
| `notebook-view` | Typing in a note | 10.02 (10.63, 9.48, 10.02) | 2.97 (2.84, 2.97, 3.01) | 1.15 | slower by 7.05 | 1, 0, 0 / 0, 0, 0 | 13.5 / 0.0 |
| `notebook-view` | The note list's scroll | 6.11 (6.24, 6.11, 6.09) | 7.18 (7.18, 7.28, 6.98) | 0.30 | faster by 1.08 | 0, 0, 0 / 0, 0, 0 | 5.8 / 0.0 |
| `notebook-view` | A sidebar sliding | 4.99 (5.01, 4.99, 4.87) | 6.44 (7.05, 6.44, 6.36) | 0.70 | faster by 1.45 | 0, 0, 0 / 5, 0, 0 | 5.8 / 0.0 |
| `notebook-view` | The toolbar's fade | 11.40 (11.40, 11.17, 11.51) | 7.87 (7.44, 7.87, 7.89) | 0.46 | slower by 3.53 | 0, 0, 0 / 0, 2, 1 | 9.9 / 0.9 |
| `root` | The notebook view's scroll | 8.47 (8.34, 8.47, 8.62) | 6.70 (6.74, 6.70, 6.45) | 0.30 | slower by 1.78 | 0, 0, 0 / 6, 2, 3 | 19.8 / 0.0 |
| `root` | The note list's scroll | 8.47 (8.47, 8.54, 8.23) | 6.93 (6.93, 6.87, 7.11) | 0.31 | slower by 1.54 | 0, 0, 0 / 0, 4, 0 | 16.7 / 0.0 |
| `root` | A sidebar sliding | 9.84 (9.53, 9.84, 9.95) | 6.39 (6.39, 6.34, 6.46) | 0.42 | slower by 3.46 | 4, 1, 0 / 2, 0, 3 | 20.2 / 0.0 |
| `root` | The toolbar's fade | 8.71 (8.71, 9.09, 8.59) | 7.62 (7.62, 7.58, 8.02) | 0.50 | slower by 1.09 | 0, 0, 0 / 0, 0, 0 | 17.6 / 0.9 |
| `root` | Typing in a note | 6.08 (6.11, 5.51, 6.08) | 3.09 (2.84, 3.09, 3.29) | 0.59 | slower by 2.98 | 1, 0, 0 / 0, 0, 0 | 17.0 / 0.0 |

- **The notebook view's content** is faster in its own scroll, the note list's and a sidebar's slide, and slower while
  typing, by 7.05 ms, and in the toolbar's fade. The Mac would take it off too.
- **The root** is slower in all five.

**So the kit's list does not change.** A kind that gains on the Mac alone does not come back without the owner's word
(#307), and the panes are the only one the Mac has nothing against.

**Bands joined between device pixels.** No frame joined any, in all 186 runs of the tables, nor in three runs each way of
the traces `trackpad-drag`, `past-the-end` and `scroll-bar-drag` with the notebook view's kind on. AppKit rounded every
offset the app asked for to a whole or a half point, which at a scale of 2 is a whole device pixel. A display with a scale of 1 or a
scaled resolution was not looked at.

**What Skia and the program held on the graphics card**, in the first run of each way over the measured part, from the
patch's lines `skia caches:`. "The program" is Metal's `currentAllocatedSize`, kept images and drawables among it.

| Scenario | Kinds on beside overlays | Skia's textures and buffers, MB | Of them free to let go of at the end, MB | The program on the graphics card, MB |
|---|---|---|---|---|
| The notebook view's scroll | animations | 83 to 84 | 78 | 136, steady |
| The note list's scroll | animations | 85, steady | 78 | 138, steady |
| A sidebar sliding | animations | 83, steady | 78 | 136, steady |
| The toolbar's fade | animations | 99, steady | 80 | 152, steady |
| Typing in a note | animations | 109, steady | 103 | 162, steady |
| The notebook view's scroll | animations and the notebook view | 103 to 119 | 102 | 171 to 232 |
| Typing in a note | animations and the notebook view | 122 to 167 | 150 | 176 to 224 |
| The note list's scroll | animations, scrolled content and the panes | 61, steady | 53 | 133 to 134 |
| The notebook view's scroll | animations and the panes | 62 to 67 | 53 | 118 to 121 |

With the list that stays, both are steady in every scenario. With the notebook view's kind on they grow while the
scroll or the typing goes on, as on Linux: most of it is free for Skia to let go of, which it does only past its
budget of 268 MB. #905, closed while the kind is off, says so.

### The simulator's scenarios

Measured on 26 December 2026 by #323 in the iOS 26.5 simulator's iPhone 17 Pro, 402 × 874 points at a scale of 3, on the
same M1 Mac as the Mac app's, with the large generated library, by `tools/layer-scenarios-simulator.sh`. The measuring
build drives itself through six of the seven scenarios in one launch: a sidebar on the iPhone slides with the strip, which
is the strip's pan. The app shows no spinner, so the measuring build turns a shape over the still frame. A launch takes 2
minutes and the runs of each way alternate. Load averages were 2.4 to 5.1 before and after most runs, up to 6.9 after a
few, with the Mac's owner using it. Columns are those of the tables above; a frame's drawing is to the graphics card's
finishing it, and a screen of kept images is 12.65 MB.

**Which build each table is of.** #923, which draws a fading group with no layer through a texture of its own size, merged
while these ran. Animations and the panes were run again with it, on build ab19adc3a with the memory limit of two screens.
Scrolled content, the notebook view, the root and the kinds together were **not run again**, on the owner's word that the
runs at hand are enough: their tables are of build 2627b2eaf, before #923 and with a limit of four screens.

**Animations stay.** With #923 in, they are faster in the toolbar's fade and slower in none.

| Kinds judged | Scenario | On | Off | Spread | With the layer | Refreshes, on / off | Kept, on / off |
|---|---|---|---|---|---|---|---|
| `animations` | The strip's pan | 3.06 (3.05, 3.06, 3.65) | 3.04 (3.04, 2.96, 3.67) | 0.71 | within the spread | 0, 0, 0 / 0, 0, 0 | 0.0 / 0.0 |
| `animations` | The notebook view's scroll | 2.58 (2.58, 2.42, 3.21) | 2.57 (2.57, 2.54, 3.11) | 0.79 | within the spread | 0, 0, 0 / 0, 0, 0 | 0.0 / 0.0 |
| `animations` | The note list's scroll | 2.62 (2.51, 2.62, 3.49) | 2.69 (2.55, 2.69, 3.54) | 0.99 | within the spread | 0, 0, 0 / 0, 0, 0 | 0.0 / 0.0 |
| `animations` | The toolbar's fade | 3.92 (3.57, 3.92, 4.24) | 6.36 (5.47, 6.36, 6.75) | 1.28 | faster by 2.44 | 0, 0, 0 / 1, 1, 0 | 2.5 / 0.0 |
| `animations` | A spinner over a still screen | 3.17 (3.15, 3.17, 3.28) | 3.02 (3.02, 2.75, 3.29) | 0.54 | within the spread | 0, 0, 0 / 0, 0, 0 | 0.0 / 0.0 |
| `animations` | Typing in a note | 3.03 (3.03, 2.94, 3.36) | 3.61 (2.91, 3.78, 3.61) | 0.87 | within the spread | 0, 0, 0 / 0, 0, 0 | 2.5 / 0.0 |

Two sittings before #923 said the same. The toolbar's fade was then faster by 2.18, against a spread of 0.13, on
build 1d3082de5 with two screens, and by 1.82, against 0.38, on build 2627b2eaf with four; every other scenario was within
the spread in both. The second sitting's first run started at a load average of 47.8 as the simulator came up, and the tool
has waited for the Mac to settle since. So #923 did not take the gain away here, as it halved it on Linux (#307).

**The panes with #923 in**, under two screens.

| Kinds judged | Scenario | On | Off | Spread | With the layer | Refreshes, on / off | Kept, on / off |
|---|---|---|---|---|---|---|---|
| `panes` | The strip's pan | 3.12 (4.46, 2.73, 3.12) | 3.91 (3.97, 3.91, 3.90) | 1.73 | within the spread | 1, 0, 0 / 0, 0, 0 | 24.9 / 0.0 |
| `panes` | The notebook view's scroll | 7.09 (7.09, 6.64, 7.30) | 3.03 (2.95, 3.03, 3.07) | 0.66 | slower by 4.06 | 0, 0, 0 / 0, 0, 0 | 25.2 / 0.0 |
| `panes` | The note list's scroll | 5.63 (5.44, 5.71, 5.63) | 3.38 (3.34, 3.49, 3.38) | 0.28 | slower by 2.25 | 0, 0, 0 / 0, 0, 0 | 13.8 / 0.0 |
| `panes` | The toolbar's fade | 4.04 (4.26, 3.92, 4.04) | 4.48 (4.09, 4.48, 4.53) | 0.43 | faster by 0.44 | 0, 0, 0 / 0, 0, 0 | 11.8 / 2.5 |
| `panes` | A spinner over a still screen | 2.64 (2.64, 2.54, 2.84) | 3.18 (3.18, 2.96, 3.26) | 0.30 | faster by 0.54 | 0, 0, 0 / 0, 0, 0 | 9.3 / 0.0 |
| `panes` | Typing in a note | 7.14 (6.91, 7.14, 7.30) | 3.65 (3.65, 3.65, 3.70) | 0.39 | slower by 3.49 | 0, 0, 0 / 0, 0, 0 | 12.2 / 2.5 |

They are slower in the same three scenarios as below. The strip's pan is within the spread here, by one run of three that drew
95 in 100 within 4.46 ms. The limit of two screens leaves out part of what the panes keep in a pan, 35.7 MB below, so this
table does not say what they gain with room for it.

**The panes and scrolled content**, together and apart, before #923. The kit has both off. Scrolled content was run at two
sittings.

| Kinds judged | Scenario | On | Off | Spread | With the layer | Refreshes, on / off | Kept, on / off |
|---|---|---|---|---|---|---|---|
| `panes` | The strip's pan | 2.59 (2.59, 2.65, 2.54) | 3.92 (3.75, 3.92, 3.94) | 0.19 | faster by 1.33 | 0, 0, 0 / 0, 0, 0 | 35.7 / 0.0 |
| `panes` | The notebook view's scroll | 7.68 (7.74, 7.68, 7.65) | 3.11 (3.19, 3.11, 2.97) | 0.22 | slower by 4.57 | 0, 0, 0 / 0, 0, 0 | 26.5 / 0.0 |
| `panes` | The note list's scroll | 4.68 (4.55, 4.68, 5.41) | 3.36 (3.03, 3.36, 3.40) | 0.86 | slower by 1.32 | 0, 0, 0 / 0, 0, 0 | 26.5 / 0.0 |
| `panes` | The toolbar's fade | 4.48 (4.39, 4.48, 4.84) | 4.51 (4.51, 4.58, 4.26) | 0.44 | within the spread | 0, 0, 0 / 0, 0, 0 | 24.4 / 2.5 |
| `panes` | A spinner over a still screen | 2.56 (2.56, 2.68, 2.12) | 3.20 (3.48, 3.12, 3.20) | 0.56 | faster by 0.64 | 0, 0, 0 / 0, 0, 0 | 21.9 / 0.0 |
| `panes` | Typing in a note | 7.52 (7.36, 7.58, 7.52) | 3.67 (3.79, 3.64, 3.67) | 0.22 | slower by 3.85 | 0, 0, 0 / 0, 0, 0 | 24.8 / 2.5 |
| `scrolled-content` | The strip's pan | 4.17 (5.95, 4.17, 4.11) | 3.01 (2.92, 3.32, 3.01) | 1.84 | within the spread | 0, 0, 0 / 0, 0, 0 | 13.4 / 0.0 |
| `scrolled-content` | The notebook view's scroll | 2.60 (3.37, 2.60, 2.39) | 2.41 (2.53, 2.41, 2.31) | 0.98 | within the spread | 0, 0, 0 / 0, 0, 0 | 13.4 / 0.0 |
| `scrolled-content` | The note list's scroll | 2.77 (3.03, 2.77, 2.74) | 2.66 (2.66, 2.64, 2.67) | 0.29 | within the spread | 0, 0, 0 / 0, 0, 0 | 50.4 / 0.0 |
| `scrolled-content` | The toolbar's fade | 3.57 (3.57, 3.50, 3.87) | 3.87 (3.94, 3.66, 3.87) | 0.36 | within the spread | 0, 0, 0 / 0, 0, 0 | 50.2 / 2.5 |
| `scrolled-content` | A spinner over a still screen | 3.03 (3.25, 3.03, 2.54) | 2.54 (3.17, 2.48, 2.54) | 0.71 | within the spread | 0, 0, 0 / 0, 0, 0 | 50.1 / 0.0 |
| `scrolled-content` | Typing in a note | 2.88 (3.60, 2.80, 2.88) | 2.86 (2.75, 2.88, 2.86) | 0.80 | within the spread | 0, 0, 0 / 0, 0, 0 | 50.2 / 2.5 |
| `scrolled-content` | The strip's pan | 5.54 (6.05, 5.54, 4.30) | 3.83 (3.88, 3.83, 3.82) | 1.75 | within the spread | 0, 0, 0 / 0, 0, 0 | 15.3 / 0.0 |
| `scrolled-content` | The notebook view's scroll | 2.98 (2.98, 2.84, 3.13) | 2.97 (2.79, 3.08, 2.97) | 0.29 | within the spread | 0, 0, 0 / 0, 0, 0 | 13.4 / 0.0 |
| `scrolled-content` | The note list's scroll | 3.84 (3.84, 3.96, 3.18) | 3.24 (3.39, 3.19, 3.24) | 0.79 | within the spread | 0, 0, 0 / 0, 0, 0 | 50.4 / 0.0 |
| `scrolled-content` | The toolbar's fade | 4.07 (4.07, 4.33, 3.89) | 4.38 (4.60, 4.38, 4.12) | 0.48 | within the spread | 0, 3, 0 / 0, 0, 0 | 50.2 / 2.5 |
| `scrolled-content` | A spinner over a still screen | 3.14 (3.14, 2.91, 3.35) | 3.22 (3.07, 3.22, 3.31) | 0.44 | within the spread | 0, 0, 0 / 0, 0, 0 | 50.1 / 0.0 |
| `scrolled-content` | Typing in a note | 3.62 (3.64, 3.62, 3.40) | 3.48 (3.65, 3.48, 3.40) | 0.25 | within the spread | 0, 0, 0 / 0, 0, 0 | 50.2 / 2.5 |
| `scrolled-content`, `panes` | The strip's pan | 2.25 (2.19, 2.47, 2.25) | 2.93 (2.93, 2.89, 3.03) | 0.28 | faster by 0.69 | 0, 0, 0 / 1, 0, 0 | 50.6 / 0.0 |
| `scrolled-content`, `panes` | The notebook view's scroll | 5.81 (5.87, 5.76, 5.81) | 2.56 (2.61, 2.54, 2.56) | 0.12 | slower by 3.25 | 0, 0, 0 / 0, 0, 0 | 39.9 / 0.0 |
| `scrolled-content`, `panes` | The note list's scroll | 2.23 (2.15, 2.32, 2.23) | 2.59 (2.57, 2.59, 2.64) | 0.17 | faster by 0.36 | 0, 0, 0 / 0, 0, 0 | 50.5 / 0.0 |
| `scrolled-content`, `panes` | The toolbar's fade | 3.61 (2.96, 3.61, 3.62) | 3.58 (3.88, 3.58, 3.56) | 0.67 | within the spread | 0, 2, 0 / 0, 0, 0 | 26.4 / 2.5 |
| `scrolled-content`, `panes` | A spinner over a still screen | 2.00 (2.13, 2.00, 1.79) | 3.13 (3.04, 3.13, 3.17) | 0.34 | faster by 1.13 | 0, 0, 0 / 0, 0, 0 | 23.3 / 0.0 |
| `scrolled-content`, `panes` | Typing in a note | 5.90 (5.90, 6.07, 5.61) | 2.85 (2.85, 2.77, 3.02) | 0.46 | slower by 3.05 | 0, 0, 0 / 0, 0, 0 | 26.8 / 2.5 |

- **The panes alone** are faster in the strip's pan, by 1.33 ms of 3.92, and slower in the notebook view's scroll, the
  note list's scroll and typing. A pane's layer holds what scrolls or is typed in it, so each such frame draws again its
  bands that show, 4 in a scroll and 3 for a key: 2,387 images in 601 frames of the notebook view's scroll.
- **Together** the note list's scroll is faster too, since the list's content is a layer of its own inside the pane. The
  notebook view's scroll and typing are still slower, as the notes are not.
- **Scrolled content alone** is within the spread everywhere. In the strip's pan each of its six runs was slower than
  each run beside it with the kind off, but its runs differ by as much.

**The notebook view and the root**, before #923. The kit has both off.

| Kinds judged | Scenario | On | Off | Spread | With the layer | Refreshes, on / off | Kept, on / off |
|---|---|---|---|---|---|---|---|
| `notebook-view` | The strip's pan | 2.80 (2.87, 2.80, 2.71) | 3.02 (3.03, 2.96, 3.02) | 0.16 | faster by 0.22 | 0, 0, 0 / 0, 0, 0 | 8.6 / 0.0 |
| `notebook-view` | The notebook view's scroll | 2.67 (2.65, 2.68, 2.67) | 2.40 (2.41, 2.40, 2.34) | 0.07 | slower by 0.26 | 0, 0, 0 / 0, 0, 0 | 50.3 / 0.0 |
| `notebook-view` | The note list's scroll | 2.61 (2.61, 2.66, 2.61) | 2.71 (2.71, 2.71, 2.68) | 0.05 | faster by 0.09 | 0, 0, 0 / 0, 0, 0 | 0.0 / 0.0 |
| `notebook-view` | The toolbar's fade | 3.46 (3.58, 3.46, 3.09) | 3.72 (3.59, 3.80, 3.72) | 0.49 | within the spread | 0, 0, 0 / 0, 0, 0 | 11.1 / 2.5 |
| `notebook-view` | A spinner over a still screen | 1.99 (2.17, 1.99, 1.86) | 2.64 (2.57, 2.69, 2.64) | 0.30 | faster by 0.66 | 0, 0, 0 / 0, 0, 0 | 8.6 / 0.0 |
| `notebook-view` | Typing in a note | 5.01 (5.01, 5.15, 4.95) | 2.79 (2.77, 2.79, 2.88) | 0.20 | slower by 2.21 | 0, 0, 0 / 0, 0, 0 | 11.5 / 2.5 |
| `root` | The strip's pan | 7.09 (7.24, 7.09, 6.87) | 3.13 (3.04, 3.13, 3.82) | 0.78 | slower by 3.96 | 0, 0, 0 / 0, 0, 0 | 50.2 / 0.0 |
| `root` | The notebook view's scroll | 5.56 (5.24, 5.56, 6.80) | 2.45 (2.27, 2.45, 3.10) | 1.56 | slower by 3.11 | 1, 0, 0 / 0, 0, 0 | 27.5 / 0.0 |
| `root` | The note list's scroll | 5.47 (5.47, 5.40, 6.44) | 2.68 (2.68, 2.66, 3.24) | 1.04 | slower by 2.79 | 0, 0, 0 / 0, 0, 0 | 15.2 / 0.0 |
| `root` | The toolbar's fade | 5.55 (5.55, 5.25, 6.02) | 3.49 (3.46, 3.49, 3.99) | 0.77 | slower by 2.06 | 0, 0, 0 / 0, 0, 0 | 29.9 / 2.5 |
| `root` | A spinner over a still screen | 2.09 (2.05, 2.09, 2.74) | 2.63 (2.49, 2.63, 3.33) | 0.84 | within the spread | 0, 0, 0 / 0, 0, 0 | 25.3 / 0.0 |
| `root` | Typing in a note | 5.78 (5.78, 5.14, 6.41) | 2.98 (2.73, 2.98, 3.72) | 1.26 | slower by 2.80 | 0, 0, 0 / 0, 0, 0 | 27.8 / 2.5 |

- **The notebook view's content** is slower while typing, by 2.21 ms, and by 0.26 in its own scroll, though half of that
  scroll's frames draw within 1.2 ms against 1.8: the frames that draw a new band are the slow ones.
- **The root** is slower in five of six. Whatever moves in it, its bands that show are drawn again.

**Every kind but the root**, before #923, with the measuring patch of "Bands joined between device pixels" applied.

| Kinds judged | Scenario | On | Off | Spread | With the layer | Refreshes, on / off | Kept, on / off |
|---|---|---|---|---|---|---|---|
| `notebook-view`, `scrolled-content`, `panes` | The strip's pan | 2.43 (2.43, 2.62, 2.40) | 3.88 (3.88, 3.93, 3.58) | 0.35 | faster by 1.45 | 0, 0, 0 / 0, 0, 0 | 50.4 / 0.0 |
| `notebook-view`, `scrolled-content`, `panes` | The notebook view's scroll | 3.27 (3.27, 3.05, 3.67) | 2.85 (2.76, 2.85, 3.00) | 0.62 | within the spread | 0, 0, 0 / 0, 0, 0 | 50.5 / 0.0 |
| `notebook-view`, `scrolled-content`, `panes` | The note list's scroll | 2.93 (3.12, 2.93, 2.13) | 3.48 (3.48, 3.57, 2.90) | 0.99 | within the spread | 0, 0, 0 / 0, 0, 0 | 50.5 / 0.0 |
| `notebook-view`, `scrolled-content`, `panes` | The toolbar's fade | 4.13 (4.25, 4.13, 3.65) | 4.16 (4.16, 4.25, 3.81) | 0.60 | within the spread | 0, 3, 0 / 0, 0, 0 | 26.4 / 2.5 |
| `notebook-view`, `scrolled-content`, `panes` | A spinner over a still screen | 2.50 (2.65, 2.50, 2.29) | 3.28 (3.29, 3.10, 3.28) | 0.36 | faster by 0.77 | 0, 0, 0 / 0, 0, 0 | 23.3 / 0.0 |
| `notebook-view`, `scrolled-content`, `panes` | Typing in a note | 7.44 (7.49, 7.44, 7.30) | 3.58 (3.50, 3.96, 3.58) | 0.46 | slower by 3.86 | 0, 0, 0 / 0, 0, 0 | 26.8 / 2.5 |

Only typing is slower. The pan is as fast as with the panes and scrolled content together.

**So the kit's list does not change.** Of the kinds it has off, the panes gain most here, in the strip's pan, which draws
95 in 100 frames within 4 ms of a refresh's 16.7 without them. Next to no frame of any scenario took a whole refresh, with
any kind on or off.

**The memory limit**, set from the most kept with the kit's list on each machine: 0.2 MB on Linux, 0.9 MB in the Mac app
and 2.5 MB here, all in the toolbar's fade and each under one screen. Rounded up to one screen, and one more, that is two.
The list stays far below either limit, so no image is let go of and drawn again. With #923 in it is 2.5 MB still. With the
kinds that are off, the simulator kept up to 50.6 MB, all of the four screens it had.

**A screen is 12.65 MB** on this iPhone 17 Pro and 10.96 MB on an iPhone 13 mini of 375 × 812 points, so the 11 MB #307
reckons with holds for the smaller phone and is 15 in 100 low for this one. Two screens are 22 to 25 MB.

**What Skia held on the graphics card** beside them, before #923, from the patch's lines: with the kit's list 44 to 59 MB as the pass
went on and 66 once the toolbar had faded, steady from there. With every kind but the root on it grew from 54 MB to its
budget of 268 MB by the end of the note list's scroll, some 220 to 250 MB of it free to let go of (#905).

### How the list was reached

**With every kind on**, build c0bb237e. The two scrolls are the first round of bands of 256 points below.

| Scenario | Kinds off | On | Off | Spread | With the layer | Refreshes, on / off | Kept, on / off |
|---|---|---|---|---|---|---|---|
| The strip's pan | `panes` | 7.57 (7.38, 7.57, 7.64) | 16.76 (16.76, 14.32, 16.93) | 2.61 | faster by 9.19 | 0, 3, 4 / 169, 35, 136 | 48.1 / 48.1 |
| The notebook view's scroll | `notebook-view` | 8.54 (8.68, 8.54, 8.44) | 9.54 (9.54, 9.22, 9.74) | 0.52 | faster by 1.00 | 14, 10, 15 / 7, 6, 14 | 17.3 / 14.8 |
| The note list's scroll | `scrolled-content` | 7.04 (7.04, 6.21, 7.61) | 6.91 (8.53, 6.91, 6.75) | 1.79 | within the spread | 0, 0, 0 / 0, 0, 0 | 17.3 / 6.8 |
| A sidebar sliding | `panes`, `animations` | 6.28 (6.28, 5.83, 6.52) | 10.08 (10.08, 10.13, 9.79) | 0.70 | faster by 3.81 | 0, 0, 0 / 6, 11, 7 | 16.3 / 17.3 |
| The toolbar's fade | `animations` | 9.36 (8.88, 9.36, 14.19) | 13.44 (14.15, 9.88, 13.44) | 5.31 | within the spread | 0, 0, 0 / 3, 0, 3 | 16.6 / 16.6 |
| A spinner over a still screen | `root` | 4.05 (4.07, 4.04, 4.05) | 2.13 (2.12, 2.13, 2.17) | 0.05 | slower by 1.92 | 0, 0, 0 / 0, 0, 0 | 21.9 / 8.6 |
| Typing in a note | `notebook-view` | 13.65 (13.65, 13.76, 13.42) | 8.02 (8.00, 8.02, 8.11) | 0.34 | slower by 5.63 | 2, 2, 0 / 0, 0, 0 | 14.6 / 12.7 |
| Typing in a note | `root` | 13.79 (13.25, 13.79, 15.43) | 13.22 (13.15, 15.14, 13.22) | 2.18 | within the spread | 1, 1, 3 / 0, 5, 3 | 14.6 / 10.3 |
| Typing in a note | both | 13.61 (13.61, 13.57, 13.80) | 4.78 (4.78, 5.05, 4.76) | 0.29 | slower by 8.83 | 0, 1, 1 / 0, 0, 0 | 14.6 / 8.0 |

**The root**, turned off alone in the other scenarios, same build. It was slower in the strip's pan too, and faster
in three others; the rule takes a kind off for one scenario it is slower in.

| Scenario | On | Off | Spread | With the root's layer |
|---|---|---|---|---|
| The strip's pan | 7.54 (7.36, 7.58, 7.54) | 5.68 (5.69, 5.65, 5.68) | 0.21 | slower by 1.86 |
| The notebook view's scroll | 8.18 (8.17, 8.18, 8.52) | 9.45 (9.21, 9.76, 9.45) | 0.55 | faster by 1.27 |
| The note list's scroll | 7.09 (7.17, 7.05, 7.09) | 8.02 (8.02, 7.68, 8.10) | 0.42 | faster by 0.94 |
| A sidebar sliding | 6.27 (6.01, 6.72, 6.27) | 7.00 (6.94, 7.00, 7.33) | 0.71 | faster by 0.73 |
| The toolbar's fade | 13.54 (13.54, 9.01, 13.93) | 10.63 (10.53, 10.63, 14.68) | 4.92 | within the spread |

The spinner's run composes 7 kept images with the root on and 5 with it off, and draws none again either way. The 13.3
MB between them are about one screen of the root's paper. That composing a screen of paper from an image costs more
than filling it is a reading, not a profile.

**With the root off alone**, build e5a3c734, the notebook view's layer was no longer faster in its own scroll but
slower.

| Scenario | Kinds off as well | On | Off | Spread | With the layer | Refreshes, on / off | Kept, on / off |
|---|---|---|---|---|---|---|---|
| The strip's pan | `panes` | 5.63 (5.63, 5.63, 5.64) | 6.82 (6.74, 6.86, 6.82) | 0.12 | faster by 1.19 | 0, 0, 0 / 0, 0, 0 | 48.1 / 41.3 |
| The notebook view's scroll | `notebook-view` | 9.54 (9.65, 9.30, 9.54) | 6.86 (6.75, 6.88, 6.86) | 0.35 | slower by 2.67 | 27, 9, 18 / 5, 18, 6 | 17.3 / 9.7 |
| The note list's scroll | `scrolled-content` | 9.74 (9.90, 7.59, 9.74) | 7.68 (7.68, 7.58, 8.77) | 2.31 | within the spread | 0, 0, 0 / 0, 0, 1 | 14.5 / 2.4 |
| A sidebar sliding | `panes`, `animations` | 7.30 (7.12, 7.30, 7.37) | 7.92 (8.02, 7.92, 7.72) | 0.31 | faster by 0.61 | 4, 2, 0 / 1, 0, 1 | 11.9 / 9.6 |
| The toolbar's fade | `animations` | 15.29 (15.29, 14.47, 15.44) | 11.83 (11.83, 13.63, 9.03) | 4.60 | within the spread | 6, 1, 8 / 0, 0, 2 | 10.5 / 10.2 |
| Typing in a note | `notebook-view` | 13.23 (13.62, 13.23, 13.06) | 4.83 (4.83, 4.78, 4.88) | 0.56 | slower by 8.40 | 3, 0, 0 / 0, 0, 0 | 10.2 / 8.0 |

Of three more pairs of the scroll, two were slower with the layer by 2.98 and 2.66, and one within its spread (9.30
against 7.22, spread 2.96). So the notebook view's kind failed in both of its scenarios and was taken off too. With it
off the toolbar's fade fell from 15.29 to 6.64 and the note list's scroll from 9.74 to 6.30, and both ran steadily.

**With the root and the notebook view's content off**, build 830149cc:

| Scenario | Kinds judged | On | Off | Spread | With the layer | Refreshes, on / off | Kept, on / off | Then |
|---|---|---|---|---|---|---|---|---|
| The strip's pan | `panes` | 5.66 (5.63, 5.66, 5.66) | 6.72 (5.95, 6.72, 7.18) | 1.23 | within the spread | 0, 0, 0 / 0, 0, 0 | 48.2 / 33.3 | stayed |
| The notebook view's scroll | `notebook-view` | 9.45 (9.89, 9.45, 8.79) | 6.98 (6.98, 6.97, 7.28) | 1.09 | slower by 2.47 | 22, 8, 9 / 8, 15, 17 | 17.3 / 9.5 | taken off |
| The note list's scroll | `scrolled-content` | 6.30 (6.36, 6.30, 6.24) | 7.41 (7.41, 7.33, 7.43) | 0.12 | faster by 1.11 | 0, 0, 0 / 0, 0, 0 | 13.0 / 0.9 | stayed |
| A sidebar sliding | `panes`, `animations` | 5.80 (5.80, 5.94, 5.76) | 6.59 (6.46, 6.59, 6.61) | 0.18 | faster by 0.79 | 1, 0, 0 / 1, 0, 0 | 10.4 / 8.2 | both stayed |
| The toolbar's fade | `animations` | 6.64 (6.93, 6.64, 6.61) | 6.79 (6.79, 6.78, 6.91) | 0.33 | within the spread | 0, 0, 0 / 0, 0, 0 | 8.2 / 8.0 | stayed |
| A spinner over a still screen | `root` | 4.04 (4.03, 4.05, 4.04) | 2.16 (2.11, 2.16, 2.18) | 0.06 | slower by 1.87 | 0, 0, 0 / 0, 0, 0 | 21.9 / 8.5 | taken off |
| Typing in a note | `notebook-view` | 13.32 (13.21, 13.32, 14.83) | 4.79 (4.79, 4.79, 4.83) | 1.63 | slower by 8.53 | 1, 0, 2 / 0, 0, 0 | 10.2 / 8.0 | taken off |

A second round, with the measuring patch applied, gave the same results but for two rows that then passed the spread:
the strip's pan was faster by 1.04 (5.68 against 6.72, spread 0.26) and the toolbar's fade by 0.14 (6.68 against 6.82,
spread 0.07). A sidebar sliding was judged with `panes` and `animations` off together, since the side panels declare
their layers as panes. With `animations` alone off and every other kind on, it was within the spread (6.20 against
6.11, spread 2.29, build c0bb237e).

**Each kind in the other scenarios.** The rule also asks that no scenario is slower with a kind. So each of the three
kinds left that a scenario judges was turned off alone in the scenarios it is not judged by (build 4408db0b, which draws
as 830149cc does under these switches); overlays are judged by none. The spinner is an animation, and was run with that
kind off only with the list that stays, above. The still screen under it holds layers of panes, 5 images of 8.5 MB with
the root and the notebook view off, and the panes were not judged alone there; they are off for other scenarios.

| Kind | Scenario | On | Off | Spread | With the layer |
|---|---|---|---|---|---|
| `scrolled-content` | The strip's pan | 5.66 (5.62, 5.68, 5.66) | 6.29 (6.00, 6.42, 6.29) | 0.42 | faster by 0.63 |
| `scrolled-content` | The notebook view's scroll | 7.16 (7.47, 6.69, 7.16) | 7.51 (7.13, 7.51, 7.52) | 0.78 | within the spread |
| `scrolled-content` | A sidebar sliding | 5.82 (5.75, 5.91, 5.82) | 6.42 (6.44, 6.42, 6.41) | 0.15 | faster by 0.60 |
| `scrolled-content` | The toolbar's fade | 6.68 (6.68, 6.98, 6.67) | 6.12 (6.21, 6.08, 6.12) | 0.30 | slower by 0.55 |
| `scrolled-content` | Typing in a note | 4.89 (4.78, 4.89, 4.97) | 4.91 (4.81, 5.00, 4.91) | 0.20 | within the spread |
| `panes` | The notebook view's scroll | 7.41 (7.41, 7.08, 7.47) | 7.25 (7.25, 7.02, 7.33) | 0.39 | within the spread |
| `panes` | The note list's scroll | 6.24 (6.24, 6.32, 6.24) | 7.20 (7.33, 7.20, 7.12) | 0.21 | faster by 0.96 |
| `panes` | The toolbar's fade | 6.66 (6.79, 6.64, 6.66) | 7.72 (7.72, 7.81, 7.72) | 0.15 | faster by 1.07 |
| `panes` | Typing in a note | 4.85 (4.79, 4.87, 4.85) | 4.76 (4.51, 4.76, 4.81) | 0.30 | within the spread |
| `animations` | The strip's pan | 5.66 (5.66, 5.67, 5.66) | 5.66 (5.67, 5.65, 5.66) | 0.02 | within the spread |
| `animations` | The notebook view's scroll | 7.31 (7.31, 7.34, 7.06) | 7.54 (7.54, 8.00, 7.10) | 0.90 | within the spread |
| `animations` | The note list's scroll | 6.28 (6.20, 6.30, 6.28) | 6.29 (6.32, 6.26, 6.29) | 0.10 | within the spread |
| `animations` | Typing in a note | 4.95 (4.95, 4.92, 4.97) | 4.97 (4.97, 5.13, 4.79) | 0.34 | within the spread |

**Scrolled content failed in the toolbar's fade.** Three more pairs gave slower by 0.62 (6.72 against 6.10, spread
0.22), 0.69 (6.80 against 6.11, 0.47) and 0.53 (6.70 against 6.17, 0.41). So it was taken off, and the panes and
animations were judged again without it:

| Kinds judged | Scenario | On | Off | Spread | With the layer |
|---|---|---|---|---|---|
| `panes` | The strip's pan | 6.33 (6.33, 6.34, 6.12) | 5.20 (4.89, 5.87, 5.20) | 0.98 | slower by 1.13 |
| `panes` | The note list's scroll | 7.44 (7.49, 7.44, 7.38) | 6.68 (6.68, 6.66, 6.74) | 0.11 | slower by 0.76 |
| `panes` | The notebook view's scroll | 7.44 (7.49, 6.95, 7.44) | 7.18 (7.36, 7.03, 7.18) | 0.54 | within the spread |
| `panes` | The toolbar's fade | 6.17 (6.14, 6.17, 6.48) | 7.71 (7.71, 7.59, 8.01) | 0.42 | faster by 1.55 |
| `panes` | Typing in a note | 4.84 (5.02, 4.84, 4.67) | 4.90 (4.90, 4.96, 4.80) | 0.35 | within the spread |
| `panes`, `animations` | A sidebar sliding | 6.18 (6.17, 6.18, 6.38) | 6.61 (6.62, 6.61, 6.58) | 0.22 | faster by 0.42 |
| `animations` | The toolbar's fade | 6.28 (6.28, 6.12, 6.56) | 6.94 (6.96, 6.94, 6.77) | 0.44 | faster by 0.66 |

The panes failed in the strip's pan and in the note list's scroll, and were taken off too.

**Typing against its budget.** With layers on, #316 measured a key to its frame at 23.7 and 26.4 ms, 99 in 100, against
16.4 straight through, and Bold with the toolbar shown at 21.9 and 22.5 against 12.0, both with a budget of 20. Those
are its numbers, of the list with every kind on. With the list that stays #320 found both inside the budget, typing at
14.87 and 16.43 ms and Bold at 10.62 and 11.66 ("Note views as layers"). Left to #319 are the two rows #314 found close
to their budgets: the app's part of a frame while scrolling fast, 25.0 ms at the longest and 20.6 in a second run
against 24, and the note list's scroll, 1.84 and 1.96 ms, 99 in 100, against 2. "Linux's budgets with frame layers",
below, has both since, inside their budgets, the app's part against 26.

**Frames that start or end an animation.** In both rounds of the list that stays, no frame of the toolbar's fade or of a
sidebar sliding took more than 11.2 ms to draw, so the threshold of #313's note (`docs/design/frame-layers.md`, "A layer
inside a layer") is not met.

### Note views as layers

Measured on 26 December 2026 by #320 on the same machine in the same way, with `livetree task layer-scenarios -- typing
notebook-scroll`. The first look is `docs/measuring-patches/note-view-layers-on-63938336.patch`: a layer for each note
view, of the kind `notebook-view`, and none for the content as a whole. To run it again, `git apply` the patch at
63938336. The second is build 63938336 itself, whose notebook view declares one layer. "Off" is no layer in either. The
differences are of the times before they were rounded.

| Look | Scenario | On | Off | Spread | With the layers | Refreshes, on / off | Kept, on / off |
|---|---|---|---|---|---|---|---|
| Note views, round 1 | Typing in a note | 12.47 (12.65, 12.46, 12.47) | 4.89 (4.89, 4.89, 5.00) | 0.19 | slower by 7.58 | 2, 0, 0 / 0, 0, 0 | 2.3 / 0.0 |
| Note views, round 2 | Typing in a note | 12.63 (12.63, 12.65, 12.53) | 4.95 (4.95, 4.83, 4.95) | 0.12 | slower by 7.68 | 0, 1, 1 / 0, 0, 0 | 2.3 / 0.0 |
| One layer | Typing in a note | 12.62 (12.76, 12.62, 12.62) | 4.91 (4.91, 5.13, 4.91) | 0.22 | slower by 7.72 | 1, 2, 1 / 0, 0, 0 | 2.3 / 0.0 |
| Note views, round 1 | The notebook view's scroll | 9.48 (8.97, 9.51, 9.48) | 7.20 (7.29, 7.20, 6.94) | 0.54 | slower by 2.28 | 12, 22, 17 / 13, 9, 7 | 13.7 / 0.0 |
| Note views, round 2 | The notebook view's scroll | 9.52 (8.62, 9.52, 9.90) | 7.22 (7.38, 7.22, 6.98) | 1.28 | slower by 2.30 | 9, 16, 16 / 14, 12, 9 | 14.1 / 0.0 |
| One layer | The notebook view's scroll | 8.94 (9.07, 8.93, 8.94) | 7.26 (7.03, 7.26, 7.27) | 0.24 | slower by 1.69 | 15, 10, 10 / 9, 10, 12 | 17.3 / 0.0 |

A layer for each note view fails the rule in both scenarios, so the kind stays off and the look is kept only as the
patch. It is no faster than one layer while typing: the scenario types into a long note, which fills the window, so
every band in sight is its own. Short notes were not measured. `docs/open-questions/0025-note-views-as-layers.md` says
what would bring it up again.

**Typing against its budget, with the list that stays**, build 63938336, `livetree task speed -- typing toolbar`, two
runs. A key press to its frame, 99 in 100, with a budget of 20 ms:

| Row | Run 1 | Run 2 |
|---|---|---|
| Typing | 14.87 | 16.43 |
| Bold with the toolbar shown | 10.62 | 11.66 |

### Linux's budgets with frame layers

On 26 December 2026 (#319), three runs of `livetree task speed` one after the other on the Linux machine, at a load
average of about 1, with the programs of 82a51218: animations and overlays declare layers, every other kind is off. The
runs are in the column "With frame layers" of the table under "On Linux".

**What they set.** The app's part of a frame is raised on the owner's word (#307): 24 ms was less than a fifth above the
slowest run, and was missed once in #343. The rest only tighten.

| Entry | Slowest of the runs | A fifth to a half above it | Before | Now |
|---|---|---|---|---|
| `SCROLLING_SLOW_FRAMES` | 2.85 in 100 | 3.42 to 4.28 | 5 in 100 | 4 in 100 |
| `SCROLLING_APP_PART_MILLISECONDS` | 21.5 ms | 25.8 to 32.3 | 24 ms | 26 ms |
| `STRIP_PAN` | 95 in 100 within 6.18 ms | 7.42 to 9.27 | none | 95 in 100 within 8 ms |
| `DRAGGING_OVER_THE_APPEARANCE_PREVIEW` | 95 in 100 within 2.91 ms, in the runs below | 3.49 to 4.37 | 95 in 100 within 8 ms | 95 in 100 within 4 ms |

**Rows slower than their last runs**, in the columns before, and inside their budget in these three runs: a key press
to its frame, 13.61 to 15.33 ms against 9.62 to 14.00; dragging a slider over the appearance preview, 6.34 to 7.96 ms
against 4.07 to 5.97; scrolling the note list in one run, 1.18 ms against 0.92; changing the font in one run, 18.87 ms
against 8.27 in its one run before, and the first line indent in two, 7.62 and 7.33 ms against 7.29; and a cold open
after a reboot, at most 177.6 ms against 176.3. The median of the work for one keystroke, which no budget holds, was
2.35 and 2.34 ms in two runs against 2.23 to 2.25, though 95 in 100 were faster. Saving while a pull is applied, which
is not held (#271), took 13.21 to 24.15 ms against 4.93 to 12.11.

**Two rows went over their budget in some runs**, and `livetree task speed` failed in those. Both were timed again with
the programs in turn with those of 444f3174, the spelling spec's end. That compares two builds, which differ by more
than frame layers, and not layers on with layers off. What was done about each is under "Every budget held", below.

- **Saving 3 unsaved blocks**, 3.04 ms in the second run against 3, and 2.91, 2.84, 3.25, 2.72 and 2.53 ms in five
  runs after. In six turns each, 95 in 100 took 2.54 to 3.39 ms with 82a51218 and 2.53 to 3.18 ms with 444f3174, both
  over the budget in some. It draws nothing. The cause, and the runs since it was cut, are in "What made a save
  slower", below.
- **Dragging a slider over the appearance preview**, inside its 8 ms in the three runs, and 8.66, 6.83, 8.49, 5.95,
  7.26 and 6.35 ms in six after them. In thirteen turns each, 82a51218 took 3.99 to 8.41 ms and was over in four, and
  444f3174 took 3.22 to 7.61 and was over in none, the median about 3 ms in both. The slow
  moves are mostly the first of the 20, which fall from up to about 15 ms to 3 over about eight moves, and in all four
  turns over the budget the time that went over is the second move's. With half a second of work put before the first
  move, five turns each, the first move took 3.83 to 4.00 ms with 82a51218 and 3.86 to 3.98 with 444f3174, and the next
  2.94 to 3.13 against 2.90 to 2.98. But two turns of each still had a move over 6 ms later in the drag, and in one of
  82a51218's 95 in 100 took 7.33 ms. With 20 moves the budget rests on the second slowest. The cause is in "The drag's
  slow moves", below.

**Every budget held in three runs** of `livetree task speed` one after the other on 26 December 2026, with the programs of
06ae34a7 (#319), under the quiet lease, but for saving while a pull is applied, which is not held (#271). Two
things had changed since the runs above:

- **The drag over the appearance preview waits busily between its moves** in place of sleeping, the owner's choice on
  #307, so that it times the code and not the processor's clock. Three runs of `livetree task speed-layout-settings` took
  2.88, 2.91 and 2.76 ms, which set its budget.
- **The search index is merged between requests** and not inside a save (#919, "What made a save slower"). Saving held at
  2.10 to 2.27 ms. That does not show that it holds at a sitting as slow as the slowest before.

| Row, in milliseconds unless it says otherwise | First run | Second run | Third run | Budget |
|---|---|---|---|---|
| The work for one keystroke, 95 in 100 | 2.58 | 2.59 | 2.56 | 3 |
| A key press to its frame, 99 in 100 | 15.58 | 14.89 | 15.21 | 20 |
| The same with the toolbar shown | 11.67 | 12.85 | 10.75 | 20 |
| Scrolling fast, frames in 100 over 16.7 ms: written, created and edited order | 2.40, 2.59, 2.44 | 2.55, 2.62, 2.27 | 2.36, 2.53, 2.32 | 4 |
| Drift while scrolling, and paper in place of blocks | 0 pixels, 0 frames | 0 pixels, 0 frames | 0 pixels, 0 frames | 0 |
| The app's part of a frame while scrolling fast, in the three orders | 20.3, 21.1, 21.0 | 21.8, 23.5, 22.3 | 22.2, 18.0, 19.9 | 26 |
| The strip's pan, 95 in 100 | 5.12 | 6.07 | 5.88 | 8 |
| Cold open after an install, in the three orders | 106.5, 102.8, 105.8 | 104.9, 102.8, 105.6 | 103.3, 102.7, 105.1 | 240 |
| The same in `first-use` | 113.2 | 117.4 | 114.1 | 240 |
| Cold open, the first launch on a library file | 92.9, 90.3, 91.5 | 92.1, 91.4, 92.6 | 92.9, 92.0, 90.6 | 150 |
| Cold open, a later launch | 91.4, 88.6, 93.3 | 86.5, 86.6, 90.8 | 88.3, 87.3, 89.6 | 150 |
| Cold open after a reboot | 176.7, 174.3, 223.4 | 183.4, 175.6, 177.6 | 176.0, 175.5, 177.5 | 240 |
| Reading one screen of blocks, 95 in 100 | 0.82 | 0.84 | 0.84 | 4 |
| Saving 3 unsaved blocks, 95 in 100 | 2.27 | 2.12 | 2.10 | 3 |
| Writing a remote change of one slice, 95 in 100 | 3.79 | 3.92 | 3.96 | 8 |
| The work for one keystroke while a pull is applied, 95 in 100 | 2.04 | 2.01 | 2.06 | 3 |
| Saving while a pull is applied, 95 in 100 | **3.73** | **3.84** | **3.64** | 3, not held |
| Taking in the sync engine's messages, 95 in 100 | 1.68 | 1.62 | 1.62 | 10 |
| Scrolling the note list, 99 in 100 | 0.77 | 0.81 | 0.82 | 2 |
| Going to a note from the note list, 95 in 100 | 10.29 | 8.04 | 11.49 | 12 |
| Switching notebooks, 95 in 100 | 19.77 | 37.48 | 40.59 | 55 |
| Changing the font, 95 in 100 | 18.11 | 17.33 | 19.77 | 25 |
| Changing the weight | 19.88 | 18.11 | 19.12 | 25 |
| Changing the line height | 12.92 | 8.82 | 13.02 | 25 |
| Changing the text width | 7.50 | 7.41 | 7.29 | 25 |
| Changing the paragraph spacing | 7.46 | 9.05 | 8.85 | 25 |
| Changing the first line indent | 7.18 | 7.14 | 8.85 | 25 |
| Changing the list item spacing | 7.03 | 6.88 | 6.92 | 25 |
| Dragging a slider over the appearance preview, 95 in 100 | 3.32 | 2.85 | 2.85 | 4 |
| Searching, 95 in 100 | 22.33 | 21.85 | 24.84 | 50 |
| Opening and closing a sidebar, 99 in 100 | 1.01 | 1.02 | 1.00 | 2 |
| A frame with one animation running, 99 in 100 | 0.016 | 0.019 | 0.014 | 0.05 |
| A frame in which nothing changed, 99 in 100 | 0.077 | 0.064 | 0.059 | 0.18 |
| No stutter on a first use, the slowest frame | 25.1 | 25.8 | 22.7 | 33.3 |
| No stutter on a later launch, the slowest frame | 19.7 | 26.7 | 23.4 | 33.3 |

- **The app's part of a frame while scrolling fast reached 23.5 ms**, above the 21.5 its budget was set from. 26 ms is
  about a tenth above that, so a slower sitting may still miss it.
- **The drag over the appearance preview took 3.32 ms in the first run**, above the 2.91 its budget was set from. 4 ms is
  a fifth above 3.32, the least the rule allows.
- **A cold open after a reboot took 223.4 ms in one order of the first run**, 219.0 to 226.0 over its five launches,
  against 174.3 to 183.4 in the other eight. The step before the first frame starts took 127.9 ms there and about 82 in
  the two other orders of that run. What slowed it was not looked into.
- **Going to a note took 11.49 ms in the third run**, against at most 10.76 with the component kit.
- **After #923 was merged in**, which changes how a fading part is drawn, one full run of `livetree task speed` at
  f4c93c9d passed too. The rows that draw: a key press to its frame 16.12 ms, against at most 15.58 in the three runs
  above, with the toolbar shown 9.18; scrolling fast at most 1.60 in 100, the app's part 20.3 ms; the strip's pan
  5.50 ms; and a first use's slowest frame 25.1 ms after an install and 21.5 on a later launch. Saving took 1.95 ms,
  the drag 2.86, and searching 32.44, against at most 24.84 in the three runs above. A run of some rows before it, at
  75e5480b, gave a key press 12.30 ms, with the toolbar shown 8.84, and a first use's slowest frame 22.6 ms after an
  install and 26.6 on a later launch.

#### The drag's slow moves

**The processor's clock speed makes them slow, and the code is no slower than before frame layers** (#918, 26 December
2026, under the quiet lease, the programs at 59b4dba4, whose crates are those of 82a51218). The processor's counters
were read around each move. Two sets of turns were taken: 13 of 444f3174 in turn with 59b4dba4, which the table holds,
with the counters alone, and later 13 of 59b4dba4 as it is, in turn with a busy wait and with 100 moves.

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
  within 1. So the code does not explain #319's four turns over against none, and in these turns the older build is the
  one that went over.
- **The waits between moves let the clock speed fall.** The measurement sleeps at least 1 ms at a time while the app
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

Six runs of `livetree task speed-layout-settings` one after the other took 3.96, 6.27, **8.59**, 6.77, 7.08 and 7.43 ms,
so the budget, then 8 ms, was still missed in some. The owner chose the busy wait on #307, and the measurement has it
since #319: "Every budget held", above. The owner decided against laying out less in a move (#926, closed).

#### What made a save slower

**The search index, the change queue and the note preview, all added since #120, make a save about half as long again,
and the search index was merged inside about half of all saves** (#919, 26 December 2026). The merging now runs between
requests. The budget held in six runs at one sitting, and is not shown to hold at a sitting as slow as the slowest
before. No save waits for the disk: with `synchronous = NORMAL` a commit syncs nothing, and a trace of the program's
system calls shows none.

The programs of #120 (a864e1233) and of 59b4dba4 ran in turn under the quiet lease, each on the large generated library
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
  0.79 and 0.73. Left alone, the `powersave` governor lets it fall to about 1 GHz in the 20 ms between saves. #319's run
  at 1.08 ms was a fast one, and its runs over 3 ms were slow ones in which the merging fell badly.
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

### A band's length

The two scrolls that show bands, with every kind on, build c0bb237e, 26 December 2026, two rounds of each length. A band
stays 256 points long: the smallest within the spread of the fastest.

| Length | Notebook view, round 1 | Round 2 | Note list, round 1 | Round 2 |
|---|---|---|---|---|
| 128 | 9.97 (9.94, 10.92, 9.97) | 9.63 (9.69, 9.63, 8.69) | 12.17 (13.51, 8.49, 12.17) | 7.99 (7.94, 7.99, 12.67) |
| 256 | 8.54 (8.68, 8.54, 8.44) | 8.61 (8.90, 8.22, 8.61) | 7.04 (7.04, 6.21, 7.61) | 7.01 (4.34, 7.01, 7.40) |
| 512 | 8.87 (8.82, 8.87, 9.20) | 8.94 (9.52, 8.94, 8.74) | 6.22 (4.86, 6.22, 7.15) | 6.51 (6.51, 6.51, 8.20) |

- 128 is slower than 256 in the notebook view's scroll by 1.43 against a spread of 0.98, then by 1.02 against 1.00:
  just outside it, in both rounds. With the six runs of each length taken together it would lie inside. In the note
  list it was outside the spread in round 1, slower than 512 by 5.95 against 5.02, and inside it in round 2. 256 is
  within the spread of 512 in every column.
- The length moves the slow end of a scroll and hardly the middle. The median lies between 4.5 and 5.3 ms in the
  notebook view and between 2.6 and 2.8 in the list at every length, while 99 in 100 fall from about 14 ms at 128 to
  9.8 at 256 and 8.6 at 512 in the list, and from 12.8 to 16.4 down to 10.9 to 12.3 in the notebook view.
- They were taken before both kinds were taken off, so with the list that stays neither scroll shows bands. The length
  matters again where one is turned on, as for #322 and #323.

### Bands joined between device pixels

A layer kept as bands and composed between device pixels joins them into an image in each such frame
(`docs/design/frame-layers.md`, "Bands"). No frame of any scenario on Linux did so, in the first and last run of each
way. The five that run in the window run at a scale of 1, where bands were composed on whole pixels. The strip's pan
and the spinner run at a scale of 3: the spinner's image is too small for bands, and why the pan joined none was not
looked into. So the cost is not measured. The Mac app joined none either, since AppKit scrolls by whole device pixels ("The Mac
app's scenarios").

**In the simulator it shows, in the toolbar's fade alone** (#323), before #923, over three runs each way with every kind but the root on
and with them off, with `docs/measuring-patches/skia-caches-and-joined-bands-in-the-mac-app-on-12699ced.patch`, which
applies to build 2627b2eaf too. The toolbar's row is wider than the iPhone's screen, so its layer is kept as three bands,
which are joined in each frame it moves or grows in as it fades. With the kit's list, 300 to 302 of the 348 to 350 frames each joined one image, of up
to 2.5 MB, which no count of kept images holds; with the other kinds on, 299 to 301 frames joined one of up to 0.6 MB. Half of the
frames that joined one were drawn within 2.2 to 2.7 ms, and the fade is faster with the layer all the same. No scroll or pan
joined any: `UIScrollView` moves by whole device pixels too, thirds of a point here.

### Skia's own caches

What Skia holds on the graphics card beside the kept images, in the first and last run of each way over the measured
passes, build dffc5db3, but for the sidebar's row with animations alone, which is of build 7b2e6d22, with
`docs/measuring-patches/skia-caches-and-joined-bands-on-830149cc.patch`, which logs it after each frame. To run it
again, `git apply` the patch and run `livetree task layer-scenarios`; the lines `skia caches:` are in each run's log.

| Scenario | Kinds on beside overlays | Glyph cache, KB | All of Skia's textures and buffers, MB, start to end | Most kept, MB |
|---|---|---|---|---|
| The strip's pan | animations | 394 | 36.8, steady | 0.0 |
| The note list's scroll | animations | 114 | 45.6, steady | 0.0 |
| A sidebar sliding | animations | 113 | 45.6, steady | 0.0 |
| The toolbar's fade | animations | 101 | 46.2, steady | 0.2 |
| A spinner over a still screen | animations | 214 | 16.7, steady | 0.0 |
| The notebook view's scroll | animations | 197 to 368, as new glyphs come | 46.0, steady | 0.0 |
| Typing in a note | animations | 105 | 45.8, steady | 0.0 |
| A sidebar sliding | animations and panes | 123 | 47.5 to 48.8 | 1.7 |
| The note list's scroll | animations and scrolled content | 120 | 59.8 to 60.4 | 11.1 |
| The notebook view's scroll | animations and the notebook view | 215 to 400 | 50 to 125 | 17.3 |
| Typing in a note | animations and the notebook view | 120 | 47.9 to 52.5 | 2.3 |

With the list that stays, what Skia holds on the graphics card is steady over every scenario, and only the glyph cache
grows, by 171 KB in the notebook view's scroll. With the notebook view's kind on, Skia's textures grow in that scroll
for as long as it goes on: the table's runs are of 15 passes, and a longer one of 45 passes went from 61 MB to 207 MB
(build ab8d7cb8, with scrolled content and the panes on too), while the kept images stayed within 17.3 MB. Most of it
is free for Skia to let go of, which it does only past its budget of 268 MB. #905 holds it.