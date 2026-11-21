# A sideways scroller over the notebook's, on iOS and macOS

A throwaway prototype, run on 20 November 2026 for ticket #102, to answer what the design of named scrollers
(`docs/design/scroll-view.md`) needed to know about the platforms before any host code. It is not the app: a small
UIKit program and a small AppKit program, each with a tall scroller standing for the notebook's and a sideways one
standing for the toolbar's row. The code is on the local branch `prototype-scroll-view-nesting`, not merged, and in
`/var/tmp/notebook-rust/scroll-view-prototype/` on the Linux machine and the Mac.

## Verdict

| Question | Answer |
|---|---|
| Can a sideways scroll view over the notebook's take a sideways pan while an up-and-down pan that starts on it still scrolls the notebook, or is refused? | **Yes, both, when it is a subview of the notebook's scroll view.** UIKit passes an up-and-down pan that starts on it to the notebook with no code of ours; refusing it takes one check in the notebook's `gestureRecognizerShouldBegin:`. Laid beside the notebook's scroll view instead, it swallows every up-and-down pan that starts on it. |
| Frames are drawn in the notebook scroll view's layout pass. Can a move of the second scroller be drawn in the same commit? | **Yes, when its `scrollViewDidScroll:` marks the view that draws as needing layout.** No turn of the run loop ended with a frame drawn for an older place, during a drag or a deceleration. Without the mark, 81 turns of one fling did. |
| Can the region be moved every frame, as the toolbar floats beside the selection? | **Yes.** Moving the sideways scroll view at every refresh, during its own drag and deceleration and during the notebook's, kept its pan going, its content following the finger exactly, and no turn late. |
| On the Mac, does a sideways `NSScrollView` over the notebook swallow up-and-down wheel events? | **Yes, always**: trackpad gestures straight up or slanted up and a wheel's clicks moved nothing, inside the notebook's document view or beside it, at every vertical elasticity. A subclass that hands a gesture that is mostly up and down to the notebook's scroll view fixes it. |

## iOS

### What ran

An iPhone 17 Pro simulator on iOS 26.5 (Xcode 26.6), leased with `livetree simulator run`, on the Mac (M1, macOS
26.6.2). The program has a transparent `UIScrollView` over the whole screen, 402 × 874 points, with a content 20,000
points tall, over a layer the program draws into, as the hosts do. In that scroll view's `layoutSubviews` it draws
lines of text at its offset and a bar of 15 buttons, 300 × 50 points, at the offset of a second, sideways
`UIScrollView` (900 points of content, bounce on its axis only, no indicator), and moves the second scroll view to
where the bar is drawn: 70 points above a place 700 points down the content, kept between 80 points from the top and
150 from the bottom. Each pan is a real one: touches sent through `idb`'s HID interface at 60 a second
(`tools/ios-scenarios/hid.sh`'s `drag`), the same way the iOS scenarios send them. Each run starts the program afresh.

The configurations:

- **Nested**: the sideways scroll view is a subview of the tall one, put at its place in the tall one's content.
  `nested-default` adds nothing; `nested-pass` makes the sideways pan refuse to begin when its velocity is mostly
  up and down; `nested-refuse` makes the tall one's pan refuse to begin over the sideways one.
- **Sibling**: the sideways scroll view is a subview of the root view, over the tall one.

How a move of the sideways scroll view asks for a frame (`PROTO_HOOK`): `didscroll` marks the tall scroll view as
needing layout from the sideways one's `scrollViewDidScroll:`, `layout` from its `layoutSubviews`, and `none` not
at all. A frame is late when, at the end of a turn of the main run loop (an observer after Core Animation's commit),
the offsets of either scroll view or the sideways one's place differ from those the frame was drawn with by more
than a hundredth of a point. The wobble runs move the sideways scroll view 25 points to and fro, sideways, at
every refresh, from a `CADisplayLink`.

### What it showed

Distances in points, from the first frame to the last. A pan's start and end are given on the screen.

| Run | Pan | Pan that began | Tall moved | Sideways moved | Late turns |
|---|---|---|---|---|---|
| `nested-default` | sideways on the bar, (300, 655) to (80, 655) | sideways | 0 | 553 | 0 |
| `nested-default` | up on the bar, (180, 655) to (180, 405) | tall | 606 | 0 | 0 |
| `nested-default` | slanted up on the bar, to (235, 405) | tall | 611 | 0 | 0 |
| `nested-default` | up on the paper, (180, 400) to (180, 150) | tall | 610 | 0 | 0 |
| `nested-pass` | sideways on the bar | sideways | 0 | 555 | 0 |
| `nested-pass` | up on the bar | tall | 629 | 0 | 0 |
| `nested-pass` | slanted up on the bar | tall | 631 | 0 | 0 |
| `nested-refuse` | sideways on the bar | sideways | 0 | 506 | 0 |
| `nested-refuse` | up on the bar | none | 0 | 0 | 0 |
| `nested-refuse` | slanted up on the bar | sideways, which moved it a few points and bounced back | 0 | 0 | 0 |
| `sibling` | sideways on the bar | sideways | 0 | 485 | 0 |
| `sibling` | up on the bar | none | 0 | 0 | 0 |
| `sibling` | slanted up on the bar | sideways | 0 | 0 | 0 |
| `sibling` | up on the paper | tall | 573 | 0 | 0 |

- `nested-pass`'s check never ran for a straight or slanted pan: UIKit had already given it to the tall scroll view,
  as for `nested-default`. A sideways scroll view that cannot scroll up and down lets such a pan go to the scroll view
  it is inside, so nothing needs adding.
- In `nested-refuse` the tall scroll view's pan was refused over the bar, once a pan, and the up pan then moved
  nothing.

Frames, in a fling of the sideways scroll view from (320, 655) to (100, 655) in 0.12 s, nested, with nothing else
moving:

| Hook | Layout passes | Sideways moved | Late turns |
|---|---|---|---|
| `didscroll` | 65 | 616 | 0 |
| `layout` | 69 | 616 | 0 |
| `none` | 3 | 0 drawn, 616 by the scroll view | 81 |

And the region moved every frame, nested, with `didscroll`:

| Run | Pan | Layout passes | Places of the bar | Moved | Late turns |
|---|---|---|---|---|---|
| wobble, sideways on the bar | (320, 655) to (60, 655) in 0.8 s | 485 | 485 | sideways 384 | 0 |
| wobble, up on the paper | (180, 400) to (180, 150) | 450 | 450 | tall 608 | 0 |
| the bar following its place up the screen | (180, 700) to (180, 200) in 0.6 s | 159 | 44 | tall 822 | 0 |
| the same with the bar beside the tall scroll view | the same | 161 | 43 | tall 845 | 0 |

- During the wobbling sideways pan, the sideways offset equalled the pan's translation on the screen at every
  change (32.7 and −32.7, 65.0 and −65.0, up to 249.3), the pan ended as usual, and the scroll view decelerated
  from 254 to 384. The finger's place on the screen drives the content, not its place on the moving bar.
- Comparing at the end of each turn first counted 991 late turns in the wobble runs. All were the bar's place
  differing in the fifteenth digit, from `UIView`'s frame; with the hundredth of a point allowed, none were late.

## macOS

### What ran

On the Mac, a window of 400 × 600 points on the display marked for agents (`tools/mac-agent-display.sh`), shown
without becoming the key window. A vertical `NSScrollView` over the window with a document view 5,000 points
tall, scrolled to 1,000; a sideways `NSScrollView` of 300 × 50 points with a document view 900 wide, no scrollers,
horizontal elasticity allowed and vertical elasticity as each run says, either inside the vertical one's document
view or beside it over the window. Each scroll is made as the system makes one (`CGEvent`'s scroll wheel event with
its point deltas and scroll phase, as `crates/host/src/macos/scroll_playing.rs` makes them) and given to
`scrollWheel:` of the view under the middle of the sideways scroll view, which is how AppKit sends one: a trackpad
gesture is a began event, 10 changed events of 12 points and an ended event, one at each refresh; a wheel is 3
clicks of one line.

| Where the sideways scroll view lies | Its vertical elasticity | Gesture | Vertical moved | Sideways moved |
|---|---|---|---|---|
| inside the vertical one's document view | automatic, none or allowed | trackpad up | 0 | 0 |
| | | trackpad slanted up, 4 across for 12 up | 0 | 0 |
| | | trackpad sideways | 0 | 12 |
| | | wheel, 3 clicks up | 0 | 0 |
| beside it, over the window | automatic, none or allowed | trackpad up | 0 | 0 |
| | | trackpad slanted up | 0 | 0 |
| | | trackpad sideways | 0 | 12 |
| | | wheel, 3 clicks up | 0 | 0 |
| beside it, handing a gesture that is mostly up and down to the vertical one | automatic, none or allowed | trackpad up | 12 | 0 |
| | | trackpad slanted up | 12 | 0 |
| | | trackpad sideways | 0 | 120 |
| | | wheel, 3 clicks up | 30 | 0 |

- The three elasticities gave the same numbers, so each row stands for all three.
- The handing on is a subclass of `NSScrollView` that decides at a gesture's first event that moves whether it is
  mostly up and down, keeps that for the gesture, and then passes its events to the vertical scroll view's
  `scrollWheel:`.
- **What this run cannot say.** A gesture played this way moved a scroll view by one of its ten changed events in
  most runs (12 points), and all ten (120) in the last: `NSScrollView` takes a live gesture's later events in a
  tracking loop of its own, which events handed to `scrollWheel:` from a timer reach only in part. Which scroll view
  moves is clear; how far a real gesture carries is not, and nor is the platform's momentum, which it makes only
  from a real trackpad. The owner's hand on the Mac checks both (ticket #103).
- A first run with the window not shown routed the events to the wrong view and was thrown away.

## What it did not test

- The iOS host's layout pass on a view that does not scroll, drawing the notebook's own moves through
  `scrollViewDidScroll:`. The prototype drew in the tall scroll view's own `layoutSubviews`, and only the sideways
  scroll view's moves went through the mark. The mark is the same for both, so the design takes it for the
  notebook's scroller too; ticket #103 checks it in the simulator.
- `UITextInteraction`, the text input view and the platform's paste control, which the prototype had none of.
- A real phone, and the Mac's own trackpad.
