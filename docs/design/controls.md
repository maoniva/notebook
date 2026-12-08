# The kit's controls

**Being replaced** by `docs/design/components.md` (ADR 0021). It describes today's controls, which stay until the
last ticket of Phase 3.2 deletes them (#342); each part still true of the kit moves into `components.md` as its view
is built.

What the interface kit gains for Phase 2 (spec #121, ticket #123): a list, a menu, a text field, a dialog and a
calendar; the keyboard's focus; a role and a label on every control; a spring and easing beyond today's fade; and the
theme's new values. It is written before the code. The tickets that build it are #127 (the list), #129 (the menu and
the focus), #142 (roles and labels on what Phase 1 built) and the tickets for the text field, the dialog and the
calendar.

The kit holds a button, a row, a scroll view, a fade and drawn pictures today (`crates/interface-kit`). Every control
below is built once, there, and holds no Notebook type (ADR 0009). How the Swift app's and the Solid rewrite's
controls looked and behaved is in `docs/research/old-app-library.md`, sections 6 and 10; it is evidence of
behaviour, and each choice below stands on its own (ADR 0001). What the sidebars do with these controls, and which
actions they send, is `docs/design/sidebars.md`'s.

Sizes are in pixels, which are points on Apple platforms. Where a value differs by pointer it is written
"mouse / finger", as `ControlSizes::MOUSE` and `ControlSizes::FINGER` hold it; a pen takes the mouse's.

## How a control is shaped

Each control is a struct of its own, as `Row` and `ScrollView` are. The kit grows no trait that every control
implements and no tree that owns them: a control's user holds it, and calls the same few things on each.

| Call | What it does |
|---|---|
| `place(...)` | Where it lies in the app area, and what it shows. Called again whenever either changes. |
| `handle_pointer(&PointerEvent)` | Follows the pointer and answers a response: whether the event was its own, what it activated, and whether it looks different. |
| `handle_key(&KeyEvent)` | Takes a key while it has the keyboard's focus, or while it is open over everything else, and answers a response in the same way. |
| `advance(time)` | Moves what moves with time on to the frame about to be drawn (ADR 0014, rule 5). |
| `is_still(time)` | Whether it has stopped moving, so that its user asks for frames only while it has not. |
| `draw(&mut DisplayList)` | Adds it to a display list. Reads only. |
| `describe(parent, &mut ControlDescriptions)` | Adds its role, label, place and state, and those of its parts (below). |

A control never talks to the host. What it needs of the host comes back in its response, for its user to carry out:
a haptic, a clipboard read or write, a scroller's requests through `ScrollView::drain_requests`, as now. A control
that activates gives back a value its user named, such as the key of a menu item, and the user turns it into an
action; the kit knows no action.

The tests of each control are scripts on a small test app (below, "Scripts"), and the tests in `interface-kit`'s own
test program that feed a control events and read its display list and its descriptions.

## Roles and labels

Every control says what it is and what it is called, as data. Scripts find a control by them now, and a host can
publish the same data to a screen reader later.

```rust
/// One control, or one part of one, as a person would name it.
pub struct ControlDescription {
    pub id: ControlId,
    pub parent: Option<ControlId>,
    pub role: Role,
    pub label: String,                    // never empty
    pub value: Option<String>,            // a text field's text, a list row's second line, a menu item's second line
    pub rect: Rect,                       // where it was last placed, in the app area, clipped to what shows
    pub states: ControlStates,
    pub place_in_set: Option<PlaceInSet>, // a list row: its number from 1 and how many rows the list has
    pub problem: Option<String>,          // a text field: what is wrong with what is typed
}

/// Stays the same while the control lives. `control` is chosen by the control's user, as a scroller's name is; `part`
/// is 0 for the control itself and a key its user gives for a part, such as a list row's.
pub struct ControlId { pub control: &'static str, pub part: u64 }

pub struct PlaceInSet { pub number: usize, pub count: usize }

/// The controls of one frame: every parent before its parts, and controls beside each other in reading order.
pub struct ControlDescriptions(Vec<ControlDescription>);
```

`ControlStates` is a set, as `Modifiers` is, of the `ControlState`s `Disabled`, `On`, `Marked`, `Focused`,
`Expanded`, `Destructive` and `Modal`.

| Role | Word in a script | What carries it | States it uses |
|---|---|---|---|
| `Button` | `button` | A button that does one thing | `Disabled`, `On` for one shown on, `Focused`, `Destructive` |
| `MenuButton` | `menu button` | A button that opens a menu | `Disabled`, `Expanded` while its menu is open, `Focused` |
| `Segment` | `segment` | One segment of a segmented control | `Disabled`, `On` for the chosen one |
| `Group` | `group` | Controls that belong together: a row, a segmented control, a sidebar | |
| `List` | `list` | A list | `Focused` |
| `ListRow` | `list row` | One row of a list | `Marked`, `Focused` for the row the keys are on |
| `Menu` | `menu` | An open menu or submenu | |
| `MenuItem` | `menu item` | One item of a menu | `Disabled`, `On` for a check mark, `Expanded` while its submenu is open, `Focused` for the highlighted one, `Destructive` |
| `TextField` | `text field` | A text field | `Disabled`, `Focused` |
| `Dialog` | `dialog` | A dialog | `Modal` |
| `Calendar` | `calendar` | A calendar's month | `Focused` |
| `Day` | `day` | One day of a calendar, labelled in full, as "22 November 2026" | `Marked` for the chosen day, `On` for today, `Focused` |
| `Text` | `text` | Words a person reads and cannot press: a count line, a dialog's message, a field's problem line | |
| `TextArea` | `text area` | Text of many lines that a person edits: the notebook view | `Focused` |

- **A label is what a person would call the control**, in the words on screen where it shows words: "Cancel",
  "Rename Notebook…", a list row's first line. A control that shows a picture is labelled by what it does: "New
  Note", "Delete Note", "Clear". Two controls beside each other in one parent never share a role and a label,
  except list rows and menu items, whose text is the person's.
- **A label is required.** The constructor of every control takes one, and a `ControlDescriptions` refuses a
  description with an empty label, keeping only its id among `unlabelled()`: the script runner reads the
  descriptions after every step and fails the step when one was refused, so a control without a label fails the
  first script that shows it (#142's check). A worded button's word is its label; a lettered, pictured or segment
  button takes its label beside what it shows.
- **A row describes its controls, not itself.** A `Row` is glass that its user lays buttons on, so it has no label:
  `Row::control_description(index, id, parent)` gives one control's description, clipped to the row, with no width
  where the control is scrolled wholly out of it, and its user adds the group or menu the row stands for and any
  state the row cannot know, such as `Expanded` on the more control. A button's role is `Button`, or `Segment` for a
  segment, and `opening_menu()` and `as_menu_item()` make it a `MenuButton` or a `MenuItem`.
- **What is only drawn is not described**: a divider, a hairline, a scrim, a shadow, a check mark, a caret.
- **A part that is not built is still counted.** A list builds only the rows on screen, and each row's
  `place_in_set` says which it is of how many, so a reader of the descriptions knows the list's length.
- **The descriptions are worked out on demand**, from what the controls were last placed with, and cost nothing in a
  frame that nobody asks about. The app gathers them from its controls in drawing order:
  `interface_kit::DescribesControls::control_descriptions(&self) -> ControlDescriptions`, a trait of the kit's that
  `NotebookApp` and the kit's test app implement. It is not part of the host contract.
- **The roles Phase 1's controls take** (#142): each toolbar control is a `Button`, or a `Segment` for a heading,
  inside a `Group` labelled "Toolbar"; the more control is a `MenuButton` labelled "More", and its open menu a `Menu`
  labelled "More" holding a `MenuItem` labelled with the host's name for its edit menu; the new note control is a
  `Button` labelled "New Note"; the notebook view is a `TextArea` labelled "Notebook" at its own place, the app area at
  the root and the middle pane's place on the strip (#568), `Focused` while the window has the focus and the keyboard's
  focus is on it (#129). A toolbar control is labelled by what it does, as "Bold" or "Large Heading", and the list
  control is "List" whichever kind a press gives next.

### What publishing them would need

Nothing here is published to a screen reader in this phase, and nothing is added to the host contract. Publishing
needs four things of the contract, which the data above is shaped for:

1. **The descriptions cross the contract.** `App` gains a call that gives the descriptions, and a request that tells
   the host they changed, so a host reads them only then. The ids are stable, each description names its parent,
   and the rectangles are in the app area, which is what every platform's tree of elements asks for.
2. **A screen reader's commands come back as events**: press this control, give it the keyboard's focus, show its
   menu, bring it into view, each naming a `ControlId`. The app carries each out as it carries out a press or a key
   on that control, so no control gains a second way to be used.
3. **Text is read through the text input document.** A screen reader reads and moves through a text field and the
   notebook view by ranges, lines and rectangles, which `TextInputDocument` already answers (ADR 0007).
4. **Something to say aloud** that no control shows as it changes, such as a count of results: one request carrying
   the words.

| Host | What it would build |
|---|---|
| macOS | An `NSAccessibilityElement` for each description, under the content view, with `accessibilityHitTest:` answered from the rectangles, the roles mapped to AppKit's, and a notification posted when the descriptions or the focus change. The content view already implements `NSTextInputClient`; AppKit's text protocols for accessibility read the same document. |
| iOS | A `UIAccessibilityElement` for each description in the drawing view's `accessibilityElements`, with `accessibilityFrame`, traits from the role and the state, `accessibilityActivate` sent back as a press, and `UIAccessibility.post` when the layout changes. The text input view already implements `UITextInput`. |
| Linux | A tree on the accessibility bus (AT-SPI). This needs a library the workspace does not have, to be chosen and written into `docs/architecture.md` then. |
| The test host | Nothing: it hands the descriptions to a test as they are. |

Which library carries the tree on Linux, and whether one schema such as AccessKit's should stand between the
descriptions and every platform, is not weighed here; it belongs to the phase that publishes them
(`docs/not-yet.md`, "Screen reader support").

## The keyboard's focus

One control has the keyboard's focus at a time. It is where typed text and the keys that are not shortcuts go.

```rust
pub struct KeyboardFocus { /* private */ }

impl KeyboardFocus {
    /// The focus starts on `main`, the control that takes typing when nothing else does.
    pub fn new(main: ControlId) -> Self;
    pub fn focused(&self) -> ControlId;
    /// Whether the ring around the focused control is drawn: a key moved the focus or used it since the pointer last
    /// pressed, and it is not on the main control.
    pub fn ring_shows(&self) -> bool;
    /// Moves the focus if `key` is one that moves it between controls, and says whether it took the key.
    pub fn handle_key(&mut self, key: &KeyEvent, controls: &ControlDescriptions) -> bool;
    /// A pointer press gave `control` the focus, or the app did.
    pub fn move_to(&mut self, control: ControlId, by: FocusCause);
    // #534 replaced `return_to_main()` with `go_back_to_start(controls, by)`: the focus goes back to the control
    // set by `start_on(control)` while it may have it, and to the main control otherwise. #536: `start_on` moves the
    // focus only while it is on the main control, since the kit calls it once a marked view is first described.
    /// Makes `control` the control focused at start, moving the focus to it only from the main control.
    pub fn start_on(&mut self, control: ControlId);
    // #129 added: `main()`; `key_used()`, after a key pressed the focused control, so that the focus is drawn;
    // `pointer_pressed()`, so that it is not. The ring is drawn by the view that holds the focused control (#526).
    /// A dialog opened: the focus goes to `first` and stays among the dialog's controls until it closes.
    pub fn enter(&mut self, dialog: ControlId, first: ControlId);
    /// The dialog closed: the focus goes back to where it was when the dialog opened.
    pub fn leave(&mut self, dialog: ControlId);
    /// Puts the focus right after the controls changed: a focused control that is gone or disabled gives the focus
    /// back to the control it started on, or to the main control when that may not have it (#534).
    pub fn keep_among(&mut self, controls: &ControlDescriptions);
}
```

The kit's `KitApp` holds the one `KeyboardFocus`, whose main control is the root view and which starts on the notebook
view, marked focused at start; `notebook-app` keeps no focus of its own and follows the kit's through `ViewsSeen::focus`
(#526). It is not a field of the interface model, whose crate cannot see the kit's types. The interface model holds the
one fact about it that a rule of the interface reads, whether the notebook view has the keyboard's focus, beside whether
the window has it, and the app applies an action when that changes (`docs/design/sidebars.md` lists it with the model's
other new fields). While it does not, the notebook view draws no caret, as in an unfocused window, and
`App::text_input()` gives the focused text field's document, or `None`.

**Focus stops.** The controls a key can move the focus to, in the order of the descriptions:

- a `Button`, a `MenuButton` and a `TextField` that are not disabled;
- a `List`, a `Calendar`, and a `Group` whose parts are buttons or segments, each as one stop: the arrow keys move
  inside it;
- the `TextArea`.

A list row, a menu item, a day, a button inside a row and a text field's clear button are not stops of their own: the
pointer alone reaches the clear button, as on the platforms.

A control described with no width or no height is no stop, nor a part the arrow keys move to inside its group (#565). A
view marked `described_where_shown` that a clipping view cuts away wholly is not described at all, so it is no stop
either.

**Which keys move it.**

| Key | Where | What it does |
|---|---|---|
| Tab, Shift+Tab | The focus is on any control but the `TextArea` | The next or the previous stop, going round from the last to the first. A focused control that nothing describes, such as the view tree's root as its main control, is not the `TextArea`, so Tab moves from it; with no stop at all Tab is not taken, and goes on to the app (#328). |
| Ctrl+Tab, Ctrl+Shift+Tab | Anywhere | The same, also out of the `TextArea`, where Tab indents. `NSTextView` and GTK's text view both leave a text view with these keys. |
| Escape | The focus is on a control that does not take Escape itself | The focus returns to the control it started on while that may have it, and to the main control otherwise (#534), also from the main control |
| Left, Right | A `Group` | The control before or after, stopping at the ends; from the group itself, its first or its last (#132) |
| Return, Space | A `Button`, a `MenuButton`, a `Segment` | Presses it. Space is not pressed again by a key's repeat. |
| Down, Up | A `MenuButton` | Opens its menu with the first or the last item highlighted |

A key the focused control and the focus do not take goes on to the app's actions that apply wherever the focus is,
such as new note, which `docs/design/sidebars.md` names. It never moves the notebook view's caret while another
control has the focus.

**The order a key is offered in**, in `notebook-app`: an open dialog; else the topmost open menu or the calendar's
panel; else the focus's own keys; else the focused control; else the app's actions.

**The pointer and the focus.**

- A press on a text field gives it the focus, and a press on the notebook view's text gives it back to the notebook
  view. A press on any other control leaves the focus where it is, as on the Mac, so a person who presses a toolbar
  control or a list row keeps typing where they were.
- The focus is drawn, as a ring of `focus_ring_width` in `focus_ring` around the control or the part the keys are
  on, only while `ring_shows()`: after a key moved or used it, until the next press of the pointer. A text field shows
  its caret instead, whenever it has the focus.

**A menu does not take the focus.** While a menu is open it is offered every key first, and the focus stays where it
was, so closing the menu needs nothing to give the focus back. On a phone the on-screen keyboard therefore stays up
under a menu, as it does under iOS's own. Text that reaches the app through the text input document while a menu is
open closes the menu and is typed, as typing hides the toolbar.

**A dialog takes the focus** (`enter`) and gives it back when it closes (`leave`), also when it opened from a menu
item: the focus then returns to where it was before the menu.

**Text input follows the focus.** When the focus moves to a text field the app sends `TextInputRequest::Start` with
the field's content type and no scroller; when it moves back to the notebook view, `Start` with the notebook's; when
it moves to a control that takes no text, `Stop`. #129 built this, with Tab, Ctrl+Tab and Escape, Return and Space
on the notes sidebar's button and the new note control, and Return, Space, Down and Up on the notebook switcher; the
keys inside the toolbar as a stop are a row of `docs/not-yet.md`. A key the focus and the focused control do not
take goes on to the actions that `NamedAction::applies_wherever_the_focus_is` names: new note, the sidebars and the
text size. The app marks the focused control's description `Focused`.

## The list

`List` shows rows of one height in a column that scrolls, and builds only the rows on screen.

```rust
impl List {
    pub fn new(id: ControlId, label: &str, scroller: ScrollerName, theme: Theme) -> Self;
    /// Where it lies at its whole width (`region`), the part that shows (`shown`), how many rows it has, and the
    /// room kept clear above its first row and below its last.
    pub fn place(&mut self, place: ListPlace);
    pub fn hide(&mut self);
    /// The rows that show now, which its user must give with `set_rows` before drawing.
    pub fn rows_wanted(&self) -> Range<usize>;
    /// Lays out the lines of each row that is new or changed, cut to their room.
    pub fn set_rows(&mut self, first: usize, rows: Vec<ListRow>, fonts: &mut Fonts);
    pub fn mark(&mut self, row: Option<usize>) -> bool;
    /// Whether it has the keyboard's focus, which its user decides until `KeyboardFocus` is built (#129).
    pub fn set_focused(&mut self, focused: bool) -> bool;
    /// Scrolls so that the row shows whole, as little as it must, over `Theme::list_reveal_millis`.
    pub fn reveal(&mut self, row: usize, time: HostTime);
    /// The same at once, as the keys and a first marking do.
    pub fn reveal_at_once(&mut self, row: usize);
    pub fn handle_event(&mut self, event: &HostEvent) -> ListResponse;
    // advance, is_still, drain_requests, wake_at, draw(paper, display_list), describe(parent, descriptions)
}

pub struct ListRow {
    pub key: u64,                 // the part of its `ControlId`, the same for as long as the row means the same thing
    pub first_line: String,       // its label
    pub second_line: Option<String>,
    pub actions: Vec<RowAction>,  // buttons at its trailing end, each with a picture, a label and when it shows
    pub swipe: Option<RowSwipeAction>, // what a finger's swipe to the right uncovers, when the row can be swiped
}
// #127 built `key`, `first_line` and `second_line`, and `ListActivation::Row`. #133 built `actions`, as
// `RowAction { control, label, picture, shows: RowActionShows::{Always, OnHover}, destructive }`, with
// `ListActivation::Action` and `MenuWanted` from a secondary press. #141 built the swipe, as
// `RowSwipeAction { label, picture }` with `ListActivation::Swiped` and `ListResponse::haptic`, and a held finger's
// menu. A row's key is never 0, which is the list's own part. An action is described with the id
// `ControlId::new(action.control, row key)`, and the swipe's picture, while it shows, as a `Text` with the swipe's
// label and the id `ControlId::new("list swipe", row key)`, `Destructive` while letting go would act.

/// What a list's response says the event did, beside whether it was taken and whether the list looks different.
pub enum ListActivation {
    Row(usize),
    Action { row: usize, action: usize },
    Swiped(usize),
    MenuWanted { row: usize, at: Point },
}
```

- **Rows.** A row is 52 / 64 tall, with 6 between rows and 8 / 12 between the list's sides and its rows. A row's
  lines start 10 / 12 in from its sides and 9 / 13 below its top: the first line, at 13 on 18 / 15 on 20, then 2,
  then the second line, at 11 on 14 / 13 on 16 in the secondary ink. Each line is one line, cut with an ellipsis at
  the room it has. A row with no second line keeps its height.
- **Only the rows on screen are built.** `rows_wanted` is the rows any part of which lies in the list's region,
  worked out from the scroll view's offset: row `n` starts `n × 58` (or `× 70`) below the first row's top. The list
  keeps the rows it was given until they leave the region, and draws paper where a wanted row has not been given.
  Its length is the count, not what was built.
- **Scrolling** is the kit's `ScrollView`, up and down, with the platform's scroll bar (`ScrollBar::Shown`), named
  by the list's user. A wheel's line is one row and its gap.
- **The marked row** is drawn with its first line at weight 500 / 600 and a border one pixel wide in the hairline's
  colour, with corners of radius 7 / 9, open on its trailing side, where it runs out to the list's trailing edge
  and flares into it with the same radius above and below. The list's user draws a hairline down that edge, and the
  list leaves that hairline out beside the marked row, so the row reads as a tab joined to what lies beside the list.
  Marking is the user's: a press marks nothing by itself.
- **A press** on a row holds it, and its release over the same row activates it (`Row`). A finger that moves 10
  along the list first is the scroll view's drag, which cancels the press.
- **Actions.** A row's actions are square buttons at its trailing end, 20 / 36, with a picture of 11 / 15 and 6
  between them, pressed as any button: a primary press holds the action and not the row, and its release over the
  same action answers `Action`. Each is filled round while the mouse is over it or holds it.
  The last action's trailing edge lies as far in from the row's as its lines start. An action that shows on hover is 18 square with a picture of 9, drawn only
  under a mouse while it is over the row, fading in and out over 100 ms, easing out as a cubic; with a finger it is
  not drawn and cannot be pressed. As built, both lines give up the room of every action, shown or not, so that a
  row's lines do not move or lay out again as the mouse comes and goes; the hover action shows at once, with no
  fade (`docs/not-yet.md`).
- **A finger's swipe.** On a row that can be swiped, a finger that moves more than 12 to the right, and further
  sideways than up or down, starts a swipe: the scroll view lets the touch go and the row follows the finger, moved
  by the distance past those 12. Its picture, 16 across, shows in the middle of the uncovered room once the row has
  moved more than 36, in the secondary ink. Once the finger is more than 92 past those 12 the row moves only 0.35 of
  the finger's further distance, the picture turns to the destructive colour, and the response asks for the haptic
  `Armed`; coming back to 92 or under asks for `Disarmed`. Lifting past 92 answers `Swiped`; lifting before, or a
  cancelled touch, answers nothing. Either way the row springs back to its place on `Theme::row_return_spring`, a
  spring of 300 ms damped to 0.8, as the Swift app's did. One row swipes at a time, and the list does not scroll
  while one does. The row's lines, fill and actions move with it; the marked row's border stays, joined to the
  hairline, as the Swift row's selection did. `List::finger_leans_into_swipe` says, from the finger's first move,
  that a finger holding a row that can be swiped has moved to the right more than up or down, so that its user keeps
  a pan under the list, such as the strip's, from starting (`docs/design/sidebars.md`).
- **A menu on a row.** A secondary press on a row, or a finger held still on it for 500 ms, answers `MenuWanted`
  with the row and the point, and the held row lets go without activating. The list opens no menu itself. The
  secondary press answers it as the button goes down (#133); the held finger answers it at the wake 500 ms after it
  went down, unless it moved more than 10 from there first (#141), where it went down.
- **Revealing a row** moves the scroll view over 180 ms, easing out as a cubic, until the row lies whole between the
  room kept clear at the top and the bottom, by the shorter way; a row that already does moves nothing. A drag or a
  scroll by the person ends a reveal where it is.
- **Keys**, while the list has the focus. The row the keys are on is the list's own, apart from the marked row; it
  starts at the marked row, or at the first row on screen when none is marked.

| Key | What it does |
|---|---|
| Down, Up | The next or the previous row, stopping at the ends |
| Home, End | The first or the last row |
| Page Down, Page Up | Further by the rows that fit whole in the region, less one |
| Return, Space | Activates the row |

  Each move reveals the row at once, with no animation, and the list asks for it through `rows_wanted` like any
  other.
- **Described** as a `List` with its rows as `ListRow`s, each with its first line as its label, its second line as
  its value and its place in the set; a row's actions are `Button`s inside it.

The note list's own matters, what a row's lines say, which row is marked and what a press does, are
`docs/design/sidebars.md`'s and ticket #127's.

## A header button

A header button (#135) shows a picture with no bar under it, as a sidebar's header holds: the notes sidebar's New
Note button. It is 28 by 26 with a picture of 18 across in its middle, in the ink, filled while the mouse is over it
and darker while it is held, with corners of radius 6, the same as the buttons that open the sidebars, which draw
through the same code (`DrawnHeaderButton`). The control that once held it is gone (#342): the sidebars' views place
it as a `ShownHeaderButton`, clipped to the part of the app area that shows, and take its presses.

## The menu

`Menu` is a column of items in a panel that floats over everything but a dialog.

```rust
pub enum MenuItem<K> {
    Item { key: K, label: String, second_line: Option<String>, checked: bool, enabled: bool, destructive: bool },
    Submenu { label: String, items: Vec<MenuItem<K>> },    // one level: a submenu's items hold no submenu
    Section,                                            // a line between two sections
}

impl<K: MenuItemKey> Menu<K> {
    pub fn open(id: ControlId, label: &str, items: Vec<MenuItem<K>>, from: MenuFrom, within: Rect, theme: Theme) -> Self;
    pub fn handle_event(&mut self, event: &HostEvent) -> MenuResponse<K>;   // chosen: Option<K>, closed: bool
    pub fn close(&mut self, time: HostTime);
    // contains, advance, is_still, drain_requests, draw, describe
}

pub enum MenuFrom { Control(Rect), Point(Point) }
```

As #129 built it, `open` takes four values, as `clippy.toml` allows: `Menu::open(MenuContent { id, label, items },
MenuOpening { from, within, by_key, time }, theme, fonts)`. Items are made with `MenuItem::item(key, label)` and
`checked`, `enabled`, `destructive` and `with_second_line`. A menu's user tells its items apart by a key of its own
type, any `Copy + Eq + Debug` type (`MenuItemKey`), such as an enum of its choices, so that no two items can share
a key by arithmetic. `MenuResponse` says `taken`, `redraw`, `chosen` and
`closed`; `is_open`, `is_gone`, `wake_at` and `contains` are its other calls. A menu taller than its room is cut to
the room and does not scroll yet (`docs/not-yet.md`), so the host contract's change for a scrolling menu below is
not made either. The first user is the notebook switcher, which holds its menu and draws it after everything else
the app draws.

- **Items.** An item is 26 / 44 tall, and 40 / 58 with a second line. Its label is at 13 on 18 / 17 on 22, its
  second line at 11 on 14 / 13 on 16 in the secondary ink. From its leading side: 8 / 12, a column 16 / 20 wide for
  the check mark, 4 / 6, the label, and at the trailing side 8 / 12. The check mark's column is kept in every item
  of a menu in which any item can be checked, and left out of a menu in which none can. An item with a submenu
  ends in a chevron, 12 / 14 wide. A section's line is one pixel in the hairline's colour, with 5 above and below
  it, drawn 8 / 12 in from the panel's sides.
- **The panel** is the paper's colour, opaque, with the toolbar's hairline and shadow, corners of radius 10 / 14 and
  5 / 6 between its edge and its items. It is as wide as its widest item, at least 180 / 220 and at most 320, or
  the room less 16 where that is narrower; a label too long for it is cut with an ellipsis. A menu is opaque where
  the toolbar is see-through, because words lie behind it and nothing blurs them.
- **A highlighted item** has a fill with corners of radius 5 / 8: `hovered_fill` under the mouse or the keys,
  `held_fill` while pressed. A disabled item's words are in the disabled ink, it is never highlighted by the mouse
  and never chosen, and the keys still stop on it, so that its second line can be read. A destructive item's label
  is in the destructive colour.
- **Where it opens.** `within` is the room: the app area less its covered parts and an on-screen keyboard, less 8 on
  every side.
  - From a control: 4 below it, its leading edge at the control's; 4 above it when it does not fit below and fits
    above; otherwise on the side with more room, as tall as that room.
  - At a point, as a context menu: its top leading corner at the point; when it does not fit below the point, its
    bottom corner there.
  - A submenu: beside its item on the trailing side, lapping 4 over the parent, its first item level with the
    item; on the leading side when it does not fit; and where it fits on neither, over the parent.
  - After that it is moved sideways and up or down by as little as keeps it inside the room. It never leaves the
    window: it is drawn by the app, in the app area.
- **A menu taller than the room** is as tall as the room and scrolls: its items lie on a `ScrollView`, up and down,
  with no scroll bar, named `menu`, and `submenu` for a submenu. The keys keep the highlighted item in view.
- **Opening a submenu.** The mouse resting on its item for 200 ms, a press on it, or Right, Return or Space while
  it is highlighted. It closes when the mouse rests 200 ms on another item of the parent, on Left or Escape, and on
  a press on the parent outside it, which a finger needs where the submenu covers the parent.
- **Choosing.** A release over the item a press held, or Return or Space on the highlighted item, answers `chosen`
  with its key and closes every open menu. A press that opened the menu may be held, dragged onto an item and
  released there to choose it. A press outside every open menu closes them and is taken, so it does nothing else.
- **Keys**, offered to the topmost open menu:

| Key | What it does |
|---|---|
| Down, Up | Highlights the next or the previous item, going round, skipping section lines |
| Home, End | The first or the last item |
| Return, Space | Chooses the highlighted item, or opens its submenu |
| Right | Opens the highlighted item's submenu, with its first item highlighted |
| Left | Closes a submenu |
| Escape | Closes the topmost menu |
| Tab | Closes every menu, and is then offered to the focus |
| A letter or a digit | Highlights the next item after the highlighted one whose label starts with what was typed, without regard to case. Letters typed within 700 ms of the one before add to what was typed; the same letter typed again goes to the next item that starts with it. |

  A menu opened by a key starts with an item highlighted; one opened by the pointer starts with none.
- **How it comes and goes** is the toolbar's (`Theme::bar_motion`): with a mouse it shows whole at once and fades
  out over 240 ms, easing out as a cubic, as the context menus of macOS do; with a finger it grows from a fifth of
  its size about the point of its edge nearest what it opened from, and shrinks back into it, on the toolbar's
  springs. It takes no press while it goes.
- **Described** as a `Menu` under the control it opened from, with its items as `MenuItem`s.

**What the menu asks of the host contract**, for ticket #129 to write into `docs/design/host-contract.md` and
`docs/design/scroll-view.md` with the code:

- A scrolling menu's scroller lies inside the notebook's region and may lie partly over another child of it, such
  as the note list's. Today two scrollers may overlap only when one holds the other. The rule becomes: two children
  of one scroller may overlap, and the one set later lies over the other and takes the gestures that start where
  both lie. On iOS and macOS that is the order the hosts add their scroll views in.
- The app answers `HitKind::Toolbar` over an open menu, as it does over the toolbar's menu now: no gesture of the
  platform's begins there, and a finger's pan that starts there scrolls nothing under it. (Built by #129.)
- On a host that draws the selection, an open menu, a dialog and its scrim are drawn after the slot of the platform's
  selection views, as the toolbar is, so that the platform's selection lies beneath them. (Built by #129 for the menu;
  a slot since #341.)

The toolbar's more menu becomes this menu: #129 left that for later, and rewrote the row of `docs/not-yet.md` as
"The more menu on the kit's menu".

## The text field

`TextField` is one line of text a person edits. It is on the same text input path as the notebook view (ADR 0007):
while it has the focus, `App::text_input()` gives its `TextInputDocument`, and typing, an input method's composing
and the platform's selection reach it only through that document.

```rust
impl TextField {
    pub fn new(id: ControlId, label: &str, look: TextFieldLook, theme: Theme) -> Self;
    pub fn place(&mut self, rect: Rect);
    pub fn text(&self) -> &str;
    /// Puts `text` in place of what it holds, with the caret at its end, or with all of it selected.
    pub fn set_text(&mut self, text: &str, select_all: bool);
    pub fn set_focused(&mut self, focused: bool, time: HostTime);
    pub fn handle_pointer(&mut self, event: &PointerEvent, fonts: &mut Fonts) -> TextFieldResponse;
    pub fn handle_key(&mut self, key: &KeyEvent, conventions: KeyConventions) -> TextFieldResponse;
    pub fn handle_text_command(&mut self, command: &TextCommand) -> TextFieldResponse;
    /// What the clipboard held, for a paste the field asked for.
    pub fn paste(&mut self, text: &str) -> TextFieldResponse;
    pub fn text_input(&mut self) -> impl TextInputDocument + '_;
    pub fn content_type(&self) -> InputContentType;   // one line, no autocorrect, Return reads "Done"
    // advance, is_still, wake_at, draw, describe
}

pub struct TextFieldLook { pub shape: TextFieldShape, pub leading: Option<Picture>, pub placeholder: String }
pub enum TextFieldShape { Capsule, Rounded }
```

Its response says whether the event was taken, whether the text or the selection changed, and what its user must
do: `Submitted` (Return), `Cancelled` (Escape), `WriteClipboard(String)`, `ReadClipboard`, and
`TellTextInput(InputChanges)` for a change the platform did not make.

As #130 built it, the field takes every event through one call, `handle_event(&HostEvent, FieldHost)`, where
`FieldHost` carries the host's `KeyConventions`, the double click interval and whether the host draws the caret and
the selection; the response holds `finished` (`FieldEnd::Submitted` or `Cancelled`), `clipboard`
(`FieldClipboard::Write` or `Read`) and `tell_text_input`. `TextField` itself implements `TextInputDocument`, so a
user hands `&mut field` to the host. The document is written without the fonts, so the field lays its text out
again when its user calls `lay_out(fonts)`, before each event and frame, and the rectangles it answers between a
write and that call are a step behind (`docs/not-yet.md`). The caret does not blink yet (`docs/not-yet.md`).

- **Sizes.** 28 / 36 tall, with its text at 13 on 18 / 17 on 22, centred in its height. From its leading side: 10,
  the leading picture if it has one, 11 / 15 across, then 5, the text, and at the trailing side the clear button
  and 6, or 10 when no clear button shows. `Capsule` has fully rounded ends, for a field that stands alone, such as
  search; `Rounded` has corners of radius 6, for a field in a dialog.
- **Its look.** `Capsule` takes the toolbar's look: the paper's colour at 92%, its hairline and its shadow.
  `Rounded` is `field_fill` with the hairline and no shadow. A field with a problem (below, in a dialog) draws its
  hairline in the destructive colour.
- **The text** is one line and holds no line break: a line break in typed, composed or pasted text becomes a space.
  Text wider than its room scrolls sideways inside the field, by as little as keeps the selection head in view with
  the caret's width beside it, and is clipped to the room. The field has no scroller: no gesture scrolls it.
- **The placeholder** is drawn in the secondary ink while the field holds no text, composing text included.
- **The caret and the selection.** On a host that draws neither, the field draws a caret 2 wide in the ink, the
  height of its line, blinking by `Preferences::caret_blink_interval` from when it last moved, and the selection as
  a fill of `text_selection` behind the text. Composing text is underlined as the notebook view underlines it. On a
  host that draws them (`draws_caret`, `draws_selection`), the field draws neither and answers the document's
  rectangles, and where the host runs the selection gestures the app answers `HitKind::Text` over the field's text.
- **The pointer**, on a host that runs no selection gestures of its own: a press puts the caret at the nearest
  place between two characters, a drag moves the selection head, a press with Shift moves the head, a double click
  selects the word and a triple click everything. The pointer's shape over the text is `Text`.
- **The clear button** shows while the field holds text: 16 / 22 square, a cross in a filled circle of 11 / 15 in
  the secondary ink, labelled "Clear". A press empties the field and keeps the focus in it.
- **Keys.** The field turns a key into a `TextCommand` by the host's `KeyConventions` and applies it as it applies
  one the host sends:

| Key or command | What it does |
|---|---|
| Left, Right; with the word key; Home, End and the line keys | Moves the caret by a character, a word, or to an end. Up and Down go to the start and the end. |
| The same with Shift | Moves the selection head |
| Backspace, Delete; with the word key; to the line's start | Deletes the selection, or a character, a word, or back to the start |
| Select all, cut, copy, paste | As named. Cut and copy answer `WriteClipboard` with plain text; paste answers `ReadClipboard`, and the text comes back through `paste`. |
| Return | `Submitted`. The text is left as it is. |
| Escape | `Cancelled`. What that does is its user's: search empties the field first and gives up the focus on the next. |
| Tab | Not taken: the focus moves on. |
| Any other key with text | Not taken, so the host types its text through the document |

- **No undo.** A field keeps no undo steps: undo and redo while it has the focus do nothing
  (`docs/not-yet.md`).
- **Described** as a `TextField` with its text as its value; its clear button is a `Button` inside it.

## The dialog

`Dialog` asks one thing and waits for the answer. While it shows it takes every key and every press, and the rest of
the app area is dimmed.

```rust
impl Dialog {
    pub fn show(id: ControlId, content: DialogContent, theme: Theme, time: HostTime) -> Self;
    pub fn place(&mut self, room: Rect);
    pub fn set_problem(&mut self, problem: Option<String>);
    pub fn text(&self) -> Option<&str>;
    pub fn handle_event(&mut self, event: &HostEvent, ...) -> DialogResponse;  // pressed: Option<u32>, text_changed
    pub fn close(&mut self, time: HostTime);
    // text_input, advance, is_still, draw, describe
}

pub struct DialogContent {
    pub title: String,                    // its label
    pub message: Option<String>,
    pub body: DialogBody,                 // Nothing, TextField { text, placeholder, label } or Calendar(CalendarMonth)
    pub buttons: Vec<DialogButton>,       // from the leading side; the last is the one Return presses
}
pub struct DialogButton { pub key: u32, pub label: String, pub kind: DialogButtonKind }   // Cancel, Default, Destructive
```

- **The panel** is 300 wide under a mouse, and with a finger 340 or the room less 40 where that is narrower. It is
  the paper's colour, opaque, with the hairline, corners of radius 14 / 24, a shadow with no drop, blurred by a
  deviation of 10, black at 20%, and 20 / 24 between its edge and what it holds. It is centred in the room: the app
  area less its covered parts and an on-screen keyboard.
- **The scrim** covers the whole app area under the panel, black at 20% in both appearances.
- **What it holds**, top to bottom: the title, at 15 on 20 / 17 on 22, weight 600; 6; the message, at 13 on 18 / 15
  on 20 in the secondary ink, on as many lines as it needs; 14; the body; 18; the buttons.
- **The buttons** are worded, 28 / 44 tall, with 14 on each side of the word, corners of radius 7 / 12 and 8 between
  them, at the trailing side, in the order given. `Cancel` has the fill of a control that is on and its word in the
  ink; `Default` is filled with the ink, its word in the paper's colour; `Destructive` is filled with the
  destructive colour, its word in white. A disabled button is drawn at 40% of its opacity.
- **With a text field**: a `Rounded` field across the panel, then 6, then one line at 11 on 14 / 13 on 16 in the
  destructive colour that says what is wrong with what is typed. The line's room is kept whether or not it holds
  words, so the dialog does not change height. The dialog's user sets the problem (`set_problem`) as the text
  changes, and while there is one, or while the user says the text cannot be accepted, the `Default` button is
  disabled; the dialog knows no rule about names. The field opens with its text selected.
- **Keys.**

| Key | What it does |
|---|---|
| Tab, Shift+Tab | The next or the previous of its field and its buttons, going round, never leaving the dialog |
| Return | Presses the `Default` or `Destructive` button if it is not disabled, wherever the focus is; on a focused `Cancel`, presses that |
| Space | Presses the focused button |
| Escape | Presses `Cancel` |

  The focus starts on the field when there is one, on `Cancel` in a dialog with a `Destructive` button, and on the
  `Default` button otherwise. In a dialog the focus is drawn from the start, since no press put it there.
- **As built** (#130): `Dialog::show(content, theme, time)` takes no fonts; `place((area, room), fonts)` lays it out,
called before each event and frame, with the scrim over `area`. Its user says `set_accepts` beside `set_problem`, and
`is_touched` says whether the text differs from what it opened with or Return met a disabled `Default` button, so
that a user holds a problem back until then: New Notebook… does not open saying a name is needed. The dialog keeps
the keyboard's focus among its own field and buttons itself, and the kit's `KeyboardFocus` stays where it was
underneath, so nothing needs giving back when it closes; `KeyboardFocus::enter` and `leave` are not used. A key
with text that the field does not take answers `taken: false`, so that the host types it through the field's
document, and its user offers it to nothing else. Its field is described with the problem as the field's `problem`.

- **The pointer.** A press on a button holds it and its release presses it. A press anywhere else in the app area,
  on the panel or on the scrim, is taken and does nothing. The app answers `HitKind::Toolbar` everywhere while a
  dialog shows, and `Text` over its field's text, so that no gesture of the platform's begins under it and a
  finger's pan scrolls nothing. Where the app makes the scrolling, it gives no scroll event to a scroll view while a
  dialog shows.
- **A press on a button** answers `pressed` with the button's key. The dialog closes when its user closes it, so a
  rename that storage refuses can keep it open and set a problem.
- **How it comes and goes.** The scrim and the panel fade in together over 150 ms and out over 200 ms
  (`Theme::control_fade`). It takes keys and presses from the frame it is shown in, and none while it goes.
- **Described** as a `Dialog` that is `Modal`, labelled by its title, holding its message as `Text`, its field, its
  problem line as the field's `problem`, and its buttons. While one shows, the script runner and a later screen
  reader take only its parts as reachable.

A wheel or a trackpad over the scrim still scrolls the notebook on a host that owns its scrollers
(`docs/open-questions/0004-scrolling-behind-a-dialog.md`).

## The calendar

`Calendar` shows one month of days and lets a person choose one. It is shown with Cancel and Set: in a dialog with a
finger, and in a panel beside the control that opened it with a mouse.

```rust
pub struct CalendarDay { pub year: i32, pub month: u8, pub day: u8 }

impl Calendar {
    pub fn new(id: ControlId, label: &str, chosen: CalendarDay, today: CalendarDay, words: CalendarWords, theme: Theme) -> Self;
    pub fn chosen(&self) -> CalendarDay;
    // place, handle_pointer, handle_key, draw, describe
}

/// The words a calendar shows, which its user gives: the months' names, the weekdays' short names from the first
/// day of the week, and which weekday that is.
pub struct CalendarWords { pub months: [&'static str; 12], pub weekdays: [&'static str; 7], pub week_starts_on: Weekday }
```

- **The month.** Seven columns of days, each 28 square under a mouse. With a finger each is 40 square, or a seventh
  of the dialog's inner width where that is less. There are always six rows of weeks, so every month is the same
  height: 168 / 240. Days of the months before and after are not drawn and cannot be chosen.
- **Above the days**: a header 28 / 44 tall with the month and the year, as "November 2026", at 13 on 18 / 17 on 22,
  weight 600, at its leading side, and at its trailing side two square buttons with chevrons, labelled "Previous
  Month" and "Next Month"; then the weekdays' short names, each centred over its column, at 11 on 14 in the
  secondary ink, in a row 18 / 20 tall.
- **A day** is its number, at 12 on 16 / 17 on 22, centred in its square. The chosen day has a filled circle in the
  ink, 24 / 36 across, with its number in the paper's colour at weight 600. Today's number is at weight 700 with a
  ring one pixel wide in the ink where the circle would be. The day under the mouse has the circle in
  `hovered_fill`.
- **Choosing.** A press and release on a day chooses it. The calendar opens at the month of the chosen day. Any
  day can be chosen, before or after today.
- **Keys**, while it has the focus. The keys move the chosen day itself, and the month shown follows it.

| Key | What it does |
|---|---|
| Left, Right | The day before or after |
| Up, Down | The same weekday a week before or after |
| Home, End | The first or the last day of the week |
| Page Up, Page Down | The same day a month before or after, or that month's last day when it has no such day |

- **With a finger** it is a dialog's body (`DialogBody::Calendar`): the dialog's title names what the day is for,
  its buttons are Cancel and Set, Return presses Set and Escape Cancel, and the focus starts on the calendar.
- **With a mouse** it is `CalendarPanel`: the calendar, then 12, then Cancel and Set as a dialog's buttons, in a
  panel with the menu's fill, hairline, shadow and corners of radius 14, with 12 between its edge and what it
  holds, 220 wide. It opens from a control and is placed as a menu is. It dims nothing. Like a menu it is offered
  every key while it shows without taking the focus, with a dialog's keys and the calendar's; a press outside it is
  taken and cancels it. It comes and goes as a menu does.
- **Described** as a `Calendar` labelled by what the day is for, with its days as `Day`s, each labelled in full, the
  chosen one `Marked` and today `On`, and its two buttons.

As #132 built it: `Calendar::new(CalendarContent { id, label, chosen, today, words }, theme)`, then
`lay_out_words(fonts)` before it is drawn and after an event that changed it; `handle_pointer` and `handle_key`
answer a `CalendarResponse`, and `chosen()` gives the day. `CalendarDay` converts to and from days since the Unix
epoch. The month and year are the calendar's value, as "November 2026", which a script reads. `CalendarPanel::open(
content, CalendarPanelOpening { from, within, by_key, time }, theme, fonts)` is the mouse's panel; its response says
`set: Option<CalendarDay>` or `cancelled`, and it closes itself on either. With a finger the calendar is the body of
#130's `Dialog`, `DialogBody::Calendar(CalendarContent)`, whose `chosen_day()` its user reads when Set is pressed. The
panel's buttons are drawn as a dialog's, with its sizes, `dialog_button_*`, and the calendar's own sizes are
`calendar_day_size`, `calendar_header_height`, `calendar_weekday_height`, `calendar_circle_size`,
`calendar_panel_padding` and `calendar_panel_corner_radius`.

The kit works out the days of a month and their weekdays itself, by the Gregorian calendar, and holds no clock and
no time zone: its user says which day is today.

## Animation

The kit has `Fade`, `Easing` with `Linear` and `CubicOut`, and a `Spring` that starts still, which the toolbar grows
and shrinks on. It gains:

- **`Easing::CubicInOut`**: slow, fast, slow, as 4t³ in the first half and 1 − (−2t + 2)³ ⁄ 2 in the second. For a
  change that neither begins nor ends with the person's hand, such as chrome fading.
- **`Eased`**: a number that goes from where it is to a goal over a time, by an easing: `Eased::start(from, to,
  time, Ease { millis, easing })`, `head_for(to, time)`, `value(time)`, `is_still(time)`, and `Eased::still(value)`.
  Sent on to a new goal while it moves, it goes on from where it is (#127 built it). The list's reveal, a hover action's fade and the segment's slide, which has one of its own today, are each
  one.
- **`SpringValue`**: a number that follows a goal on a spring and keeps its speed when the goal changes.

```rust
pub struct SpringTimes { pub response_millis: u16, pub damping_percent: u8 }

impl SpringValue {
    pub fn at_rest(value: f64) -> Self;
    /// Heads for `goal` from where it is now, at the speed it has now.
    pub fn head_for(&mut self, goal: f64, time: HostTime);
    /// Puts it at `value`, moving at `speed` a second, as a finger that drags it does, with no goal until it is let go.
    pub fn hold_at(&mut self, value: f64, speed: f64, time: HostTime);
    pub fn value(&self, time: HostTime, times: SpringTimes) -> f64;
    pub fn speed(&self, time: HostTime, times: SpringTimes) -> f64;
    /// At its goal, within `distance`, and slower than `distance` a second.
    pub fn is_still(&self, time: HostTime, times: SpringTimes, distance: f64) -> bool;
}
```

  It is the damped spring of mass 1 that `Spring` is, in closed form from the time of its last change, so the same
  times give the same value and no step size matters. A sidebar's edge is one, and so is a swiped row's return.
  When it `is_still` it is drawn at its goal exactly.

| What moves | How |
|---|---|
| A sidebar opening and closing (`Theme::panel_spring`) | `SpringValue`, response 320 ms, damped to 85%, still within half a pixel |
| A swiped row going back (`Theme::row_return_spring`) | `SpringValue`, response 300 ms, damped to 80%, still within half a pixel |
| A menu and the calendar's panel coming and going | `Theme::bar_motion`, as the toolbar |
| A dialog and its scrim | `Theme::control_fade`: 150 ms in, 200 ms out, at one speed |
| A list revealing a row (`Theme::list_reveal_millis`) | `Eased`, 180 ms, `CubicOut` |
| A list's row gliding into its place from one pitch below, fading in (`List::glide_in`, #135) | `Eased`, 180 ms, `CubicOut` |
| A row's hover action (`Theme::hover_action_fade_millis`) | `Eased`, 100 ms, `CubicOut` |

Everything is worked out from the time of the frame about to be drawn, and a control asks for frames only while it
moves. `BarAppearance` keeps its `Spring`, which starts still each time (`docs/not-yet.md`, "Carrying a spring's
speed when the toolbar's grow or shrink is turned back").

## The theme

Every value above is a field of `Theme` or of its `ControlSizes`, with the rest of the kit's
(`crates/interface-kit/src/theme.rs`); no control holds a literal. The new sizes are named for what they measure,
such as `list_row_height`, `menu_item_height`, `text_field_height`, `dialog_width` and `calendar_day_size`, each
with the two values written above. The new types are `ParagraphStyle`s: `list_first_line`, `list_second_line`,
`menu_item`, `menu_second_line`, `text_field`, `dialog_title`, `dialog_message`, `problem_line`, `calendar_header`,
`calendar_weekday` and `calendar_day`.

The new colours, with the ink and the paper those of the toolbar's theme:

| Colour | Light | Dark | Used for |
|---|---|---|---|
| `panel_fill` | 255, 254, 252 | 28, 27, 24 | A menu, a dialog and the calendar's panel: the paper, opaque |
| `secondary_ink` | the ink at 50% | the ink at 50% | A second line, a placeholder, a message, weekdays, a picture that is not pressed |
| `destructive` | 201, 52, 37 | 255, 105, 97 | A destructive item's label, a destructive button's fill, a problem line, a swipe past its threshold |
| `on_destructive` | 255, 255, 255 | 28, 27, 24 | The word on a destructive button |
| `field_fill` | 241, 240, 237 | 43, 41, 38 | A `Rounded` text field: the ink mixed into the paper at 7%, opaque, in the dark a fixed value close to that mix |
| `text_selection` | 199, 220, 250 | 42, 70, 110 | Selected text in a field, the notebook view's own selection colour |
| `scrim` | black at 20% | black at 20% | Behind a dialog |
| `panel_shadow` | black at 20% | black at 36% | A dialog's shadow |

The hairline of a panel, a field and a marked row is `row_edge`, the shadow of a menu and a `Capsule` field is the
row's, and `hovered_fill`, `on_fill`, `held_fill`, `focus_ring`, `ink` and `disabled_ink` are used as they are. No
control blurs what is behind it (`docs/not-yet.md`, "A blur behind the toolbar").

The list's and the menu's type is the theme's and does not follow the text size a person chooses for the notebook
view (`docs/not-yet.md`).

## Scripts

`docs/design/scripts.md` gains the steps and expectations that name a control by its role and label, under "A
control by its role and label". A control is written `<role> "<label>"`, such as `button "New Note"` or `menu item
"Rename Notebook…"`, with `<n>` after the role for the nth of several, and `in <role> "<label>"` after it for the
one inside another. The runner reads `DescribesControls::control_descriptions` after each step and finds the
control there; it never asks the app where a control is by any other way, and a script never names an id.

Each control has scripts of its own on a small test app, `ControlsApp` in `host-test-apps`, which shows one page of
controls and holds no Notebook type: a scene line `controls <page>` runs a script against it in place of a library.
The steps about notes fail there.

## Options weighed

- **A trait every control implements, and a tree of boxed controls the kit owns.** It would give layout, routing and
  focus one home. But the app would reach its own controls through the tree by downcasting or by messages, and the
  kit would be the general framework ADR 0009 rules out. The descriptions give the one thing a tree was needed
  for, an order and a parent for every control, as data.
- **The focus as a field of the interface model.** It would make every focus move an action. The interface model's
  crate sits beside the kit and cannot name a `ControlId`, and no rule about content reads which button has the
  focus; the one fact a rule reads, whether the notebook view has it, is in the model.
- **A menu takes the focus**, as the Solid rewrite's did. Then opening a menu from a phone's toolbar would stop text
  input and drop the keyboard, and every way a menu closes would have to give the focus back.
- **Tab leaves the notebook view.** Tab indents there, and a person who writes lists presses it often.
- **A hidden platform text field for the kit's field.** ADR 0007 rejected it for the notebook view, and the field is
  on the same path so that an input method works in it as in a note.
- **The calendar always in a dialog.** One way to show it, but under a mouse a dimmed window for a day's choice is
  heavier than the choice is.
- **Roles and labels only on what a script presses.** Cheaper now, but a screen reader needs every control, and
  the first one left out would be found only then.
- **The Solid rewrite's sizes for the menu and the dialog under a mouse** (items 36 tall, a dialog 340 wide with a
  title at 18). They were sized for a browser on any device; under a mouse the kit's controls are 26, and a menu
  item follows them.
