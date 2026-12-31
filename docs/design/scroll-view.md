# The scroll view and named scrollers

How any part of the interface scrolls: one scroll view in the interface kit, which uses the platform's scroller where
the host has one and our own momentum where it does not, and named scrollers in the host contract, so that a host
can keep more than one. The owner set the direction on 20 November 2026 (spec #87, "Scrolling", and ADR 0015). A
prototype answered the questions about the platforms first (`docs/research/scroll-view-prototype.md`).

The scroll view is a view of the kit's view tree, `scroll_view`, built by ticket #332 (spec #308); its first user is
the kit's list of rows by key on ControlsApp's list page. Under it lies the kit scroller, `KitScroller`, which
tickets #103 and #104 built for the toolbar's row and the notebook view; the toolbar's row is on the tree (#602), and
the notebook view keeps one of its own, held by the shell for its leaf (#604). The contract's side is written into
`docs/design/host-contract.md`, "Scrolling", which matches this note.

## Named scrollers in the contract

A scroller is a region of the app area that scrolls along one axis. The app names each one and describes it whole
in one request; the host keeps one platform scroller for each name.

```rust
pub struct ScrollerName(pub &'static str);      // chosen by the app, such as "notebook" or "toolbar row"
pub enum ScrollAxis { Vertical, Horizontal }
pub enum ScrollBar { Shown, Hidden }            // Shown: the platform's own bar, following the person's setting
pub enum ScrollerMove { KeepMotion, Animate, Jump }

pub struct Scroller {
    pub name: ScrollerName,
    pub axis: ScrollAxis,
    pub region: Rect,                           // where it lies in the app area and takes gestures
    pub extent: f64,                            // the full length that scrolls, along the axis
    pub scroller_offset: f64,                   // how far it is moved from its start
    pub scroll_bar: ScrollBar,
    pub moved: ScrollerMove,                    // how to apply a change of the offset
}

HostRequest::SetScroller(Scroller)
HostRequest::RemoveScroller(ScrollerName)
HostEventKind::ScrollerMoved { scroller: ScrollerName, scroller_offset: f64, motion: ScrollerMotion }
TextInputRequest::Start { content_type: InputContentType, scroller: Option<ScrollerName> }
```

- **A scroller lives** from the first `SetScroller` that names it to the `RemoveScroller` that names it. While it
  lives it takes the gestures that start in its region, as the platform's scroller does. The host never invents a
  name and reports a move only of a scroller that lives.
- **Every `SetScroller` describes the scroller whole**, so a host never shows a region from one layout with an extent
  or an offset from another. The app sends one whenever anything in it changed, which for a toolbar beside a moving
  selection is every frame. The host changes only what differs.
- **`ScrollerMove` says how the host applies a change of the offset**, not why the app made it. Why is the
  notebook view's business (below). `KeepMotion` is today's `KeepAnchor`: at once, and a drag or a momentum in
  progress carries on from the new offset. `Animate` is today's `Reveal`, which both Apple hosts still apply as a
  `Jump` (`docs/not-yet.md`). `Jump` is at once, stopping any motion. A change of the region, the extent or the
  bar alone moves nothing.
- **One writer, per scroller.** The rule of the one scroller holds for each: the host does not report a `SetScroller`
  back as a `ScrollerMoved`, with one exception, and the offset it reports may lie past either end while the platform
  bounces. The exception is a platform that rounds the offset it is given, as UIKit does to a device pixel: it reports
  the rounded offset once, as a settled move (`KitScrollerResponse`'s `only_rounded`, below).
- **Scrollers nest by region.** A scroller whose region lies wholly inside the region of one that was set before
  it, and still lives, is that scroller's child: the host lays it over its parent and lets a gesture across the
  child's axis go to the parent. Any other two scrollers do not overlap; the app never sends two that overlap
  otherwise. The notebook's scroller covers the app area, so the toolbar row's lies inside it.
- **Text input names the scroller its text scrolls with.** A host whose platform draws the caret keeps its text
  input view inside that scroller, so the caret and the selection move with the text in the platform's own commit,
  as they do today (`docs/design/host-contract.md`, "Settled by the iOS text input"). A field of the kit that does
  not scroll names none. Today's `Start(InputContentType)` becomes this struct.
- **`HostAbilities::scrolling` stays one ability for the whole host**, `AppMomentum` or `HostScroller`: a platform
  either has scrollers or does not. With `AppMomentum` the app sends no scroller request, as now.
- **`HitKind::Toolbar`** keeps the platform's text gestures off the toolbar, as now, and a finger's pan that starts on
  it goes to no parent: over the row's region the row takes a pan along its axis and nothing takes one across it, and
  over the parts of the toolbar no scroller covers, such as its menu, the scroller under it takes no pan. The owner
  set this on 21 November 2026, after ticket #103 had let an up-and-down pan from the row scroll the notebook: a
  finger's pan that starts on the toolbar scrolls the notebook nothing, whatever its direction, as ticket #92 asked. A
  wheel's or a trackpad's scroll over the toolbar keeps the nesting rule.

## How each host keeps several

What the prototype ran is in `docs/research/scroll-view-prototype.md`. Each point below cites it.

### iOS

- **The layout pass moves to a view that does not scroll.** Today the frames are drawn in the notebook's
  `UIScrollView`'s `layoutSubviews`. With several scrollers, the host's root view runs the layout pass, and every
  scroller's `scrollViewDidScroll:` marks the root view as needing layout. A move of any scroller, by a drag or by
  its deceleration, is then drawn in the same commit: the prototype drew a sideways scroller's moves in another
  view's layout pass this way with no turn of the run loop ending on a frame drawn for an older place, over 65 to
  485 layout passes a run, and with no such mark 81 turns ended late in one fling.
- **A scroller is a transparent `UIScrollView`**, with the platform's bounce on its axis only, `contentSize` from
  the extent, its scroll indicator from `ScrollBar`, and no content inset for the safe area
  (`contentInsetAdjustmentBehavior` `.never`), so that it rests where the app's ends are: a child whose region
  reaches under the status bar or the home indicator, as the note list's does on the iPhone, otherwise rests the
  inset past each end, and the app moves it back to its end in one jump at the next frame it lays out (#512;
  `s23-note-list-bounce` in `tools/ios-scenarios/` shows it). The app's covered insets are then the only inset a
  scroller keeps, sideways ones too, such as the toolbar's row in landscape. A child is a subview of its parent, put
  at its region plus the parent's offset in each layout pass. Then UIKit itself passes an up-and-down pan that starts
  on a sideways child to the parent: in the prototype, pans straight up and slanted up that started on the row scrolled
  the notebook, with no code of ours, and sideways pans scrolled the row. A scroller laid beside the notebook's,
  not inside it, swallowed every up-and-down pan that started on it.
- **The notebook's bar lies at the right edge of its region, over the app's frame** (#1088). The notebook's scroll view
  fills the window whatever its region is, so the host moves its indicator by `verticalScrollIndicatorInsets`, to beside
  the screen while the note list fills it. `UIKit` keeps a scroll view's indicators over its subviews, so the view with
  the part of the frame drawn over the selection lies in the notebook's scroll view, over the text input view and the
  child scroll views, and is put back over the screen in the scroll view's own `layoutSubviews` as it moves. Laid over
  the whole scroll view, as it was until then, it hid the bar behind the info sidebar, which the frame draws after the
  notebook view. The bar now lies over everything else the frame draws there too, such as a dialog of the kit's that
  opens before the bar has faded. An alert of iOS's lies over the notebook's bar and dims it, and the bar then fades as
  it does without one (seen in the simulator, #1200). The toolbar ends short of the bar. `s57-notebook-scroll-bar` in
  `tools/ios-scenarios/` shows the bar on the strip and over the info sidebar.
- **A new `contentSize` leaves the scroll view where it is.** `setContentSize:` puts a `UIScrollView` that is past an
  end back at that end at once, even while it decelerates, which cut the bounce at the top of a notebook short by its
  last 10 points as the margins of a short note were given up (#949). The host sets the offset again after the size, for
  the notebook's scroll view and its children, and the bounce then goes on to its end;
  `s30-keyboard-swiped-away-at-the-top` in `tools/ios-scenarios/` shows it.
- **The notebook's pan never begins on the toolbar.** The notebook's scroll view's `gestureRecognizerShouldBegin:`
  refuses its own pan where `hit_kind` answers `Toolbar` at the place the finger went down, on the row's scroll view
  as on the rest of the bar and its menu, as the prototype's `nested-refuse` did: the up pan on the row then moved
  nothing, and the sideways one still scrolled the row.
- **The region may move every frame.** Putting the child at a new place in every layout pass, while it was dragged
  and decelerating, kept its pan going: the row's content followed the finger on the screen exactly, the pan ended
  as usual and decelerated, and no turn ended late.
- **Touches on a scroller reach the app** as pointer events of the app area, as touches on the notebook's scroller
  do now, and its pan, once it begins, cancels them (`Cancel`), so a tap on a control of the row presses it and a
  sideways drag that starts on one scrolls instead.
- **The text input view** stays a subview of the notebook's scroller. A child's scroll view lies over it, and leaves it
  a finger that goes down where the app answers a kind that lets the text gestures begin, such as on the search field
  over the note list: `UITextInteraction` sees only the touches of its own view (#1010).
  So no pan of the child begins on a field's text. The notebook's pan does not begin anywhere over a child that
  scrolls up and down, so such a finger does not scroll the notebook under the child either.
- **The platform's paste control** keeps following the slot for it in the frame's display list, which the frame drawn in
  the same layout pass places, so it moves with the row in the same commit. It lies over every scroll view, on the root
  view, so a finger on it reaches no scroll view, and it pastes when the finger lifts, however far it moved (#1000).
  iOS's segmented controls lie there too. So the pan of every child scroller is attached to the root view of its area
  (`AreaViews::hold_scroll_view`, #1171), and takes a finger within the scroller's region:
  - one on its own scroll view;
  - one on a segmented control, for the frontmost scroller there of those that scroll the same way, so that a drag up or
    down from a control scrolls the settings (`docs/design/native-views.md`, "What the prototype showed");
  - for a scroller that scrolls sideways, one on any view over every scroll view, as the paste control is over the
    toolbar's row.

  The scroll view answers yes to `touchesShouldCancelInContentView:`, since `UIScrollView` lets no pan begin on a
  `UIControl`, which both are. An up-and-down pan from the paste control does nothing: a pan of the control's own takes
  it. `s12-toolbar-row-pan` in `tools/ios-scenarios/` shows both ways from the paste control, and
  `s66-settings-in-our-panel` a drag from a segmented control.

### macOS

- **A scroller is a transparent `NSScrollView`** over the drawing layer, as the notebook's is now, each with its own
  document view, its elasticity allowed on its axis only, and the platform's scroll bar only when `ScrollBar` is
  `Shown`. The layout pass stays the content view's, which a move of any clip view marks.
- **A sideways `NSScrollView` swallows up-and-down scrolls.** In the prototype a trackpad gesture straight up or
  slanted up and a wheel's clicks over a sideways scroll view moved neither it nor the notebook's scroll view under
  it, whether it lay inside the notebook's document view or beside it, and whatever its vertical elasticity. So a
  child's scroll view hands the parent's scroll view every scroll event of a gesture whose first event that moves
  is mostly across its axis, and each wheel click that is; it decides once per gesture, as the platform does, and
  keeps the decision through the gesture's momentum. With that, the notebook moved under both and the row stayed
  put; a sideways gesture still scrolled the row.
- **Mouse presses** on a child's document view go up the responder chain to the content view, as the notebook's do.

### Linux and every host with `AppMomentum`

No scroller exists on the host's side. The kit's scroll views take the `ScrollEvent`s at their place (below).

### The test host

The test host plays the platform's scrollers, one per name: it keeps each `SetScroller`, nests them by region,
moves one when a test says, and panics on a move of a name that does not live, as on any other broken promise.

## The kit's scroll view

`scroll_view(options, content)` is a view that scrolls its one child along one axis within its own rectangle. It is
the one view that names a host's scroller, so no screen code asks who makes the momentum.

```rust
pub struct ScrollViewOptions {
    pub scroller: ScrollerName,   // the host's scroller it keeps, on a host with scrollers
    pub axis: ScrollAxis,
    pub scroll_bar: ScrollBar,    // whether a host with scrollers shows the platform's bar
    pub line_length: f32,         // how far one line of a wheel that clicks moves it
}

pub fn scroll_view<A>(options: ScrollViewOptions, content: View<A>) -> View<A>;
```

- **Layout.** The scroll view takes the room its style and its parent give it. Its content is laid out at its own
  length along the axis, never shrunk to the scroll view's, and the scroll view tells its scroller where it lies,
  how long the content is and the line length each time it is laid out.
- **The content layer.** The content declares a layer of the kind `LayerKind::ScrolledContent`, whose group is moved
  by the scroll offset through a group number worked out apart from drawing, as `group_numbers_from` does. A scroll
  moves the group and draws nothing again but the views that come into view, so `expect drawn again` after a scroll
  names only those. The scroll view clips its children's groups to its rectangle, and the content is drawn at whole
  device pixels, as every layer is.
- **Events.** The kit offers each host event to its scroll views before the views take it, the topmost first, and
  offers the host's state and its wakes to every one. With `AppMomentum` a scroll view takes the wheel's, the
  trackpad's and a finger's scrolling that start over it, under the gesture rule below; with `HostScroller` it sends
  `SetScroller` whenever its place changes and follows `ScrollerMoved` for its own name. A scroll a scroll view took
  goes to no view. A scroll view mounted after the host started learns who makes the momentum when it is first
  placed, and one that leaves the tree, with its `shown_when` or its list's row, sends `RemoveScroller`. A
  scroller's name belongs to one scroll view at a time. The kit sends every `RemoveScroller` first and then the other
  requests of the scroll views in tree order, so where one leaves and another of the same name arrives in the same
  event, the host removes the old scroller before it sets the new one. An Apple host then ignores what the old one's
  platform scroll view still reports, until it has taken that view away.
- **Frames and wakes.** Before each frame the kit moves every scroll view's momentum on to the frame's time. Their
  requests go out with the app's, and the kit asks the host for the earliest of their wakes, since a `WakeAt`
  replaces the one before.
- **Descriptions.** The views inside a scroll view are described where they are drawn, their rectangles clipped to
  its rectangle; a view moved wholly out of it keeps a rectangle of no height at the edge it left by.
  A control there is still a stop of Tab, and every scroll view moves its offset itself to show the control the focus
  moves to (`docs/design/components.md`, "The focus scrolls to its control").
- **A list** (`docs/design/components.md`, "The kit's views") is a scroll view whose content sets up only the rows
  in view, and which moves its offset itself to reveal a row and to follow its keys.

Rule 11 of `docs/architecture.md` holds: `cargo xtask check scroller-requests` keeps every crate but the kit crates,
the adapters, the test-only crate and the tools from naming a host's scroller.

## The kit scroller under it

`interface_kit::KitScroller` turns scrolling into the motion of one region. It is no control: it draws and describes
nothing, and a scroll view of the tree holds it, or the shell for the notebook view's leaf. It hides which of the two
ways the host scrolls, so the code above it reads one offset.

```rust
pub struct KitScroller { /* private */ }

impl KitScroller {
    pub fn new(name: ScrollerName, axis: ScrollAxis, scroll_bar: ScrollBar) -> Self;
    /// Follows a host whose scrolling ability is `scrolling`, as `handle_event` does with the host's state; for a
    /// user made after `Started`, such as the toolbar, which is built when it first shows.
    pub fn set_scrolling(&mut self, scrolling: Scrolling);

    /// Where it lies, how long its content is, and how far one line of a wheel that clicks moves it. Sent again
    /// whenever any of them changes; the next drain tells the host.
    pub fn place(&mut self, place: KitScrollerPlace);
    /// It stops taking input and the host's scroller is removed, until the next `place`.
    pub fn hide(&mut self);
    /// The app moves it, saying how the move is applied. `KeepMotion` carries a drag or a momentum under way along
    /// by the same distance and keeps how far past an end it lies. With `AppMomentum`, `Animate` carries its own
    /// momentum on from the new offset; any other move stops it.
    pub fn move_to(&mut self, offset: f64, moved: ScrollerMove);

    /// Takes the events that are its own: the host's state, which says whether the host has scrollers; moves of its
    /// own scroller; scrolling input and a finger's drag that start in its region, with `AppMomentum`. Says whether
    /// it took the event, whether its offset moved, and whether the move was only the host's rounding.
    pub fn handle_event(&mut self, event: &HostEvent) -> KitScrollerResponse;
    /// Moves its own momentum, and an end held under a motion that is over, on to the time of the frame about to be
    /// drawn.
    pub fn advance(&mut self, time: HostTime);

    /// How far the content is moved from its start: past an end while the host's scroller bounces.
    pub fn offset(&self) -> f64;
    /// Whether it is dragged, decelerating, animating or settled, whoever moves it.
    pub fn motion(&self) -> ScrollerMotion;
    /// The requests it has for the host: its scroller, set or removed, and a frame for its momentum or for an end
    /// held that eases to the content's own.
    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>);
    /// When its momentum next moves it a whole pixel, while that is more than a refresh away. The user asks the
    /// host for the earliest of its wakes, since a `WakeAt` replaces the one before, and hands the `Wake` back.
    pub fn wake_at(&self) -> Option<HostTime>;
}

pub struct KitScrollerPlace { pub region: Rect, pub content_length: f64, pub line_length: f32 }
pub struct KitScrollerResponse { pub taken: bool, pub moved: bool, pub only_rounded: bool }
```

- **With `HostScroller`** it sends `SetScroller` from what `place` and `move_to` gave it, only when something
  changed, and follows `ScrollerMoved` for its own name. The offset it gives is the host's, bounce included.
  A platform may round the offset the app put its scroller at, as UIKit does to a device pixel. The first report after
  such a move is `only_rounded` when it is settled and less than a point from that offset, so a user such as a list
  does not take it for a scroll by the person.
- **A scroll view of the tree stays under the finger as its content gets shorter.** When a drag or a momentum has it
  further than its content now reaches, as when a scroll lowers the keyboard at the end of the search hits, it leaves
  its farthest offset where it was. Once the motion has ended, whichever way the host scrolls, the farthest offset eases
  to the content's own over 250 ms. With `HostScroller` it stops on its way while the host reports a motion. The Mac's
  host reports a drag for fingers that only rest on the trackpad. The iPhone's reports none for a finger that only
  rests, by its code, which asks a tree scroll view's `UIScrollView` whether it `isDragging`; this was not tried in the
  simulator. With `AppMomentum` only a drag stops it, and it eases on under a finger that rests: the lift of a finger
  that never dragged may go to another view, and an end that waited for it could stay held. The notebook's kit scroller
  holds no end: the notebook eases its own heights (below).
- **With `AppMomentum`** it is the notebook view's old `ViewportScrolling`, made general and moved into the kit: it
  turns lines into pixels, moves in whole pixels and carries the fraction of a pixel to the next scroll, tracks the fingers' speed and makes the momentum after they lift,
  at frames while its next whole pixel is within a refresh and at a wake for that pixel otherwise, so that no frame
  is drawn in which it did not move, stopping at either end and after its last whole pixel. It reads the delta along its own axis, so the row scrolls sideways
  as the notebook does up and down. A finger's drag (a `PointerEvent` of `PointerKind::Finger`) that starts in its
  region scrolls it too, with momentum after it lifts, as a touch screen needs; a mouse's drag never moves a
  kit scroller, as on the Mac. There is no bounce on this side, as now (`docs/not-yet.md`).
- **One gesture, one scroller.** With `AppMomentum` the app offers a scroll event to its kit scrollers from the
  top down. A kit scroller takes a gesture that starts in its region only if the gesture's first move is mostly
  along its axis, decides once, and keeps or declines the whole gesture and its momentum; a wheel click with no
  gesture is decided alone. A declined event goes on to the one under it. This is the rule the macOS host
  keeps for its child scrollers and that UIKit keeps for nested scroll views, so a sideways swipe of a wheel or a
  trackpad over the toolbar scrolls the row and an up-and-down one scrolls the notebook on every platform. A finger's
  pan that starts on the toolbar is the exception above: it scrolls the row or nothing.
- **Drawing.** The user draws its content moved back by `offset()` from the region's corner, clipped to the region,
  so the content is drawn moved past an end while the host's scroller bounces. The kit scroller draws nothing, and
  no scroll bar: a host with scrollers draws the platform's, and a host without one shows none, as now.
- **Whole pixels** are the user's business: `notebook-view` floors the offset as it does today, and `notebook-app`
  draws the notes further up by the rest of the host's offset, floored to a device pixel (below).

It is deep in the codebase design sense: the tree's scroll view and the notebook's shell each call `place`,
`handle_event`, `advance` and `offset`, and the two ways of scrolling, the gesture rule, momentum, line units and the
request bookkeeping stay behind them. Tests reach it through scripts on the test host under either ability, and its
own tests in `interface-kit`'s test program feed it events and read its requests.

## What stays the notebook view's own

The shell (`NotebookShell`) holds one `KitScroller` for the notebook view's leaf, which shares the shell
(`LeafSharedState`), and places, advances and drains it. The leaf does not hold it itself because the leaf is set up
again whenever the sidebars move between the desktop's places and the strip, and the scroller's motion and place
outlive it. It is named `notebook`, vertical, with its scroll bar shown. Its region is the app area, and on a phone's
strip one of that size from the notebook view's left edge, never left of the screen's (the table in
`docs/design/sidebars.md`). Its content length is the notebook height with its margins. On top of it, the
notebook's own:

- **The viewport anchor.** `notebook-view` still keeps the viewport offset and the anchor, and `notebook-app` turns
  the kit scroller's offset into the viewport offset and back (`notebook_view_scrolling.rs`): a change of the viewport
  offset since it last followed the kit scroller, such as keeping the anchor, moves the kit scroller by as much, and a
  move of the kit scroller puts the viewport there, floored to a whole pixel. The notes are drawn where the kit
  scroller's offset itself puts them, floored to a whole device pixel: the viewport offset's whole pixel less the
  fraction past it, as the bounce past an end is drawn beside it. So a phone's momentum that moves a third of a point
  a refresh moves the text a device pixel a refresh, as `UITextView`'s does, and at rest the text lies on device
  pixels, where the platform's scroller settles (`docs/research/iphone-scroll-smoothness.md`). A move within a
  device pixel draws no frame.
- **The text eases into place as the on-screen keyboard goes.** The margins short notes held while it was up are given
  up, and the room kept below the last note is taken away as far as that would move the viewport, over 250 ms
  (`EasingText` in `notebook-editor`), each frame moving the kit scroller with `KeepMotion`. While any
  finger is down, wherever it is and whatever takes its touch, or one drags the notebook, nothing eases, so that the
  text follows the finger alone; what is left goes on from there once the last has lifted.
- **Room for a platform sheet.** While one shows, the notebook view keeps as much room below the last note as the sheet
  is tall, so the last lines can be scrolled above it. Its coming moves no text, and as it goes the room goes as it does
  for the keyboard. The info sidebar open on a phone's strip keeps room for its last note info header the same way
  (`docs/design/sidebars.md`, "The info sidebar controls").
- **Why it moves the scroller.** Keeping the anchor, revealing the caret and jumping to a place stay the notebook's
  reasons, which `notebook-app` maps onto `KeepMotion`, `Animate` and `Jump` when it calls `move_to`.
- **Reading ahead by scroll speed** (`notebook-view`'s `ScrollSpeed`) and **a far place** (`far_viewport.rs`, ADR 0013)
  read the kit scroller's offset and motion.
- **The pull past the end** that makes a new note reads the kit scroller's motion and how far it bounces.
- **Hiding the toolbar on a scroll**, for a mouse, follows a move of the notebook's kit scroller only: scrolling the
  row does not hide the toolbar it is in.

## The toolbar's row on it

This section describes the toolbar's row as ticket #103 built it, on the kit scroller. The row is on the view
tree's scroll view now: its bar is the kit's `scrolled_bar` (#602), so the kit places the scroller, a hidden
toolbar's bar is out of the person's reach, which removes it, and a bar set up afresh starts at its leading end.

The scroller is named `toolbar row`, sideways, with no scroll bar. A drag that becomes a scroll lets go of the control
it pressed, whether the host's scroller takes the touch or, with `AppMomentum`, the kit scroller does. A mouse's
press never scrolls the row.

## Scripts, the test host and the driven windows

- **Steps name the scroller**: `move scroller <name> to <offset> dragging`, `move scroller <name> by <distance>
  dragging`, `expect scroller <name> at <offset> of <extent>`, and `expect scroller moves <name> <offset> of
  <extent> for <how>, ...`, where `<how>` is `keep motion`, `animate` or `jump`. A name with a space is written in
  quotes. The words follow `ScrollerMove`, and every script that uses the old steps is rewritten with `notebook`
  in the same change.
- **Scrolling input at a place**: `scroll <n> pixels left` and `right`, `fingers move <n> pixels left` and `right`,
  and `at <x> <y>` after `scroll` or `fingers down`, so a script on a host with `AppMomentum` can scroll the row.
  Without `at`, the steps stay at the middle of the app area.
- **`expect scroller region <name> <x> <y> <width> <height>`** and **`expect no scroller <name>`** read what the
  host was last told.
- **The test host** is as above. The script host trait's move of the host's scroller takes the name.
- **The macOS driven window** puts the named scroll view where a step says, as it puts the notebook's now. **The
  desktop driven window** has no scrollers, and answers a move of one as the Linux host would, as now.

## The order

1. **Ticket #103: named scrollers, the kit's scroll view and the row.** The contract, the hosts, the test host and
   the script steps change to named scrollers. The notebook's scroller is sent with its name, its region and its bar
   by the code that sends it now, unchanged otherwise, and the scripts are rewritten with `notebook`. The kit's
   scroll view is built and the row moves onto it, on every host. The row's drag goes.
2. **Ticket #104: the notebook view moves onto the scroll view.** `scroller.rs` and `ViewportScrolling` give way to
   the kit's scroll view, checked against the scroll traces on the Mac (`docs/research/macos-scrolling.md`) and the
   speed budgets, with every scroll script passing.
3. **Then the old path is deleted**: `KnownScroller`, `ViewportScrolling` in `notebook-editor`, and anything of the
   one scroller left in the hosts, in the change that makes it unused.

Ticket #104 did the second and third steps together. `cargo xtask check scroller-requests` keeps it so: no crate but
the kit crates, the adapters, the test-only crate and the tools names a host's scroller (rule 11 of
`docs/architecture.md`).

## Options weighed

- **Our own momentum everywhere**, as the row has now. One way to scroll, and no host work, but the platform's feel
  is what the owner asked for, and `NSScrollView`'s momentum is a stream of events only the platform makes.
- **A second scroller as a sibling of the notebook's.** Simpler for a host, but on iOS it swallows up-and-down pans
  that start on it, and the app could only refuse them. Nesting gives the pass to the parent for free on iOS and
  with one rule on macOS.
- **The notebook takes an up-and-down pan that starts on the row**, as the platforms pass such a pan to the scroll
  view behind. Ticket #103 built it so, on the reading that the owner's iPhone rule is that the toolbar floats with
  the selection, not that it holds the notebook still. The owner chose otherwise on 21 November 2026: the notebook
  refuses a finger's pan that starts on the toolbar, which the prototype showed works (the notebook's pan refused over
  the row, and the row has nothing to scroll up and down).
- **A separate request to move a scroller's region.** The region changes every frame while the toolbar floats; one
  request that describes the scroller whole keeps a host from mixing two layouts, at the cost of a few numbers a
  frame.
- **A name as a string the app makes at run time.** Nothing needs scrollers made from data yet, and a name that is
  `&'static str` is `Copy`; a script finds a scroller by comparing text with the names the app gave.
