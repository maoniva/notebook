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

Not seen: the files read by an app on an iPhone, and either font laid out or drawn by our own code.
