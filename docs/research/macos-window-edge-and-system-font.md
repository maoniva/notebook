# The Mac window's corners, its bright edge, and the system font

Tried on 19 December 2026 on macOS 26.6.2 (SDK 26.5) with throwaway Objective-C programs, for the specs that come
before Phase 3.3. The windows were plain `AppKit` windows with the app's style mask in dark mode, on the agent
display, photographed by the program itself. They were never the key window. Notebook itself was not run.

## Corners and the window's own buttons

`AppKit` has no public way to set a window's corner radius. An empty `NSToolbar` changes it, and moves the buttons:

| Window | Close button, from the left and the top | Title bar height |
|---|---|---|
| As Notebook's today | 9, 9 | 32 |
| Empty toolbar, `Unified` | 19, 19 | 66 |
| Empty toolbar, `UnifiedCompact` | 12, 13 | 40 |

`Unified` gives the largest corner. At one column, x = 300, a hit test 10, 30 and 50 points down still answered the
content view, so the empty toolbar did not take it. `contentLayoutRect` shrinks with the taller title bar, so the
covered top the host reports would grow from 32 to 66.

## Fading the buttons and the bright edge

- **The buttons** fade by `alphaValue` on the three `standardWindowButton`s.
- **The edge on all four sides** is the window shadow's rim. Overriding the private method `shadowParameters` and
  scaling every key whose name holds `RimDensity` fades it, and the soft shadow stays. `AppKit` reads the parameters
  again only when the shadow is made again: `invalidateShadow` did not do it, and setting `hasShadow` to `NO` and
  back to `YES` did. The edge's brightness at 1, 0.75, 0.5, 0.25 and 0 was 61, 50, 39, 29 and 18, on paper of 18.
  Sixty such changes took 0.74 ms each on average and 2.19 ms at worst on the main thread.
- **A fainter line along the top alone** is drawn by `_NSTitlebarDecorationView`, a private view in the title bar's
  container. Its `alphaValue` at 0 removes the line.

Not seen: whether setting `hasShadow` back and forth flickers on a screen, the key window's look, light mode, full
screen, and macOS before 26.

## The system font

- On the Mac, `kCTFontURLAttribute` of `+[NSFont systemFontOfSize:]` names `/System/Library/Fonts/SFNS.ttf`, 7.9 MB,
  and the italic's `SFNSItalic.ttf`, 1.1 MB. An ordinary program reads both.
- Both are variable fonts with `glyf` and `gvar` outlines, a weight axis from 1 to 1000 and an optical size axis. The
  upright's optical size runs from 17 to 96 with 28 as its default, so `text-layout` has to set it from the text size.
- The iOS 18.6 and 26.5 simulators hold `SFUI.ttf` and `SFUIItalic.ttf` with the same tables, under
  `/System/Library/Fonts/Core/`.

Not seen: the files read by an app on an iPhone.

## San Francisco beside a text view of Apple's

Tried on 25 December 2026 (#709) on the same Mac and in the iOS 26.5 simulator on an iPhone 17 Pro, with throwaway
programs, a probe of `text-layout` and Swift programs of `NSTextView` and `UITextView` on TextKit 1.

- **The text.** A large and a small heading; body text with bold, italic, bold italic, underline, strikethrough and
  highlight; figures, times, fractions and dates in plain, bold and italic; and a bullet, a dash, a numbered and two
  checkbox items. At text sizes 13 and 17 on the Mac, 544 pixels wide and lists one indent step less, and at 17 on the
  iPhone, 354 wide and lists 326. Each kind at the app's sizes and weights: headings at 650 and 600, bold at 850 and
  800, body at 400 and bold at 700.
- **The text views** set the system font at the same size, the weight by `kCTFontVariationAttribute` and italic by its
  trait, with no line fragment padding. Run again with `systemFont` and `boldSystemFont`, italic by the font manager on
  the Mac and by the trait on iOS, the Mac's glyphs stood where they did before.
- **Line breaks and glyphs.** In every paragraph, on the Mac and in the simulator, `text-layout` from the files the
  hosts name broke every line at the same character as the text view, and set every glyph within 0.05 pixels of it.
  Core Text sets the optical size from the point size and keeps it within the axis, 17 for text at 13, as
  `text-layout` does.
- **The `trak` tables.** Both files and the simulator's carry one, whose track 0 runs from +82 units of 2,048 at 6
  points to -52 at 17 and back to 0 from 80. Core Text set the glyphs where `text-layout`, which reads no `trak`,
  sets them, so a text view adds no spacing by size to San Francisco, and the app needs none.
- **Bold italic.** The font manager's bold italic on the Mac is the italic's named instance Bold Italic, which sets its
  `YAXS` axis to 430, as Medium Italic does 436 and Semibold Italic 419.2. An italic made at a weight, by
  `kCTFontVariationAttribute` or by `systemFont(ofSize:weight:)` with the italic trait, keeps 400, as `text-layout`
  does. The advances are the same, and at 17 the two draw alike to the eye.
- **Bold on iOS.** `UIFont.boldSystemFont` is Semibold, at 590, where the Mac's is 700. The app sets the weight the
  settings give on both.
- **Drawn.** The macOS host drew the note through the script driver on the agent display, with the script's
  stand-in changed for the run to copies of `SFNS.ttf` and `SFNSItalic.ttf`, and the iOS host in the simulator from
  its own files, with the note as its starter library: both break where the text views do. The app's glyphs look
  a little lighter than those of the text view drawn by `cacheDisplay` into a picture, in the same ink and paper.
- **The files.** With System chosen, `notebook-desktop` had mapped `SFNSItalic.ttf` once its first frame was presented,
  and with Inter it had not (`vmmap`); AppKit maps `SFNS.ttf` in both. In the simulator the app drew San Francisco from
  the files under `SIMULATOR_ROOT`, whose root was the iOS 26.5 runtime's.

The pictures are in `/var/tmp/notebook-rust/system-font-comparison/`, named in #709's pull request.

## The app's labels in San Francisco

Tried on 26 December 2026 for #951. 28 scripts were drawn off the screen by the test host on the Mac, with the notes and
the labels in `SFNS.ttf` for the macOS host's and in the simulator's `SFUI.ttf` for the iOS host's, and a selection of the
frames was looked at beside the same frames in Inter. They show the sidebars, the search field, menus, dialogs, the
calendar, the toolbar and the settings pane.

- **Nothing is cut short** that is not in Inter. Labels are as wide as in Inter or a few points narrower, so each control
  keeps its size, and the names Inter cuts with an ellipsis are cut at the same letter.
- **Lines stay where they were**, but for some small second lines, which stand a pixel higher as their baselines round
  to a whole pixel.
