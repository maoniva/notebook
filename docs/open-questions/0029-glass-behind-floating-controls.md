# Glass behind floating controls

**Comes up again when:** the owner minds the floating controls beside the native menus of #940, the iPhone can be used
again to try things, or Apple gives a way for its glass to see a Metal layer beneath it.

**The idea:** the notes sidebar controls, the toolbar and the other floating controls show the content behind them
blurred, as iOS 26's glass does, in place of a nearly opaque fill with a shadow, and on
the toolbar a hairline.

**For it:** it is how the platform's own floating controls look, and native menus open from glass.

**Against it:**

- A UIKit material tried behind the status bar did not see the app's Metal layer in the simulator and gave a flat band
  (`docs/design/host-contract.md`, "The status bar"). Neither iOS 26's glass nor a real iPhone was tried.
- Blur drawn by the renderer reads back what lies beneath it in every frame of a scroll, and gives frosted glass, not
  Apple's.

**Decided for now** by the owner on 26 December 2026: the controls keep their fill.
