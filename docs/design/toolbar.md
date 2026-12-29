# The toolbar

What the toolbar holds, how it looks and scrolls, and what it asks of a host. It follows the old Swift app's toolbar,
which the owner asked to match on 20 November 2026 ("as similar to the swift version as possible ... not two
toolbars"), as evidence of how it looked and behaved (ADR 0001). How it is built is ours: the interface kit's views,
drawn by our own code, the same on every platform (`docs/design/components.md`). The Swift sources are listed in issue
#82.

The iPhone's choices for a misspelled word lie in a bar of their own that shares the toolbar's look, motion, scrolling
and place, but is only as wide as its choices (`docs/design/spelling.md`, "The iPhone").

Whether the toolbar shows is a field of the interface model, which only applying an action changes
(`docs/design/interface-model.md`); the rules below are written there and in the input that sends the actions.

## The toolbar's views

The toolbar is drawn by views of the kit's view tree (#337), set up by `notebook_toolbar::toolbar_views`, a plain
function of `ToolbarProps`, as a component named `toolbar views` among the root's children, over the notebook view and the
sidebars:

- **The bar** is the kit's bar of controls (`interface_kit::scrolled_bar`, `docs/design/components.md`, "The bar"),
  named `toolbar`, each control a view of its own that sends its press as `AppNews::ToolbarControlPressed` with the
  control's name, so a press draws one control again and the mouse over one draws nothing. It is all of the toolbar to
  the host (`HitKind::Toolbar`), describes itself as a group labelled "Toolbar", and is out of the person's reach while
  the toolbar is hidden but still drawn. It is set up only while the toolbar is placed beside the selection or still
  drawn, so a gone toolbar has no views, and one shown afresh starts at its leading end with the chosen heading's fill
  in place. One hidden and shown again between two frames keeps its views and how far its row is scrolled, and is told
  to put the fill in place (`Toolbar::put_heading_fill_in_place`).
- **Its open menu** is the kit's bar of one button (`interface_kit::bar`), named `more menu`, set up while the menu is
  open and the toolbar is placed or still drawn. It is all of the toolbar to the host (`HitKind::Toolbar`), describes
  itself as a menu labelled "More", and is out of the person's reach while the toolbar is hidden but still drawn.
  Its button's press comes to the shell as `AppNews::EditMenuAsked`.
- **Its coming and going** is an animation view around both, `toolbar animation`, which fades and scales their group
  by the kit's animated value of how far the toolbar has come, `BarComing` (`docs/design/components.md`,
  "Animation"), and the point it grows from: so a fade or a grow draws nothing again, and the animation declares a
  layer of the kind `Animation`, covering the bar, only while it runs (`toolbar-fade-draws-nothing-again`). With a
  mouse the fade is the kit's paced motion, and with a finger the grow and the shrink are its spring from rest, both
  below, which keep the timings of "How it comes and goes" to the 255th.
- **The platform's paste control** lies over the Paste button's view (`View::platform_paste_control_over`), with the
  toolbar's opacity and scaling, and colours derived from its theme and the paper, on a host whose paste control is the platform's (#341). A press on the button
  that the platform's control leaves scrolls the row back to its leading end.

`notebook_toolbar::Toolbar`, a plain type the shell keeps, says which controls the row holds and how each stands, which
action a press names, where the bar and its menu lie, and whether the menu is open. The shell stamps them, with the
toolbar's growth, into the root's values after each event and each frame's advance, and moves `BarComing` as the
toolbar shows and hides. The kit scrolls the row, and writes how far into a value the shell places the menu by.

The renderer's warm-up draws the toolbar's looks from the same views, mounted apart from the app's
(`notebook_toolbar::still_toolbar_bar`).

## When it shows with a finger

The owner's rule (spec #87, ticket #98): the toolbar shows at the moments iOS would show its own edit menu.

- It shows when the person selects text, or taps the caret where it already is.
- A tap counts as on the caret when it lands close to it and the finger barely moves, held for any time: a little
  more forgiving than iOS's own edit menu, as the owner asked on 22 November 2026 ("A first tap should not show the
  toolbar unless the tap is close to the caret"; "more-or-less the native behavior, maybe just a slight bit more
  forgiving"). Such a tap leaves the caret where it was. The numbers are under "A tap on the caret", below.
- A first tap that only places the caret shows nothing.
- Tapping the caret in place again while the toolbar shows hides it.
- A tap anywhere outside the toolbar hides it: on the text, where the platform moves the selection, and on the paper
  or a control, where the touch comes to the app. Starting to type or compose hides it, and so does a scroll by the
  person, as before.
- A tap on the paper above a note's first block or below its last puts the caret at the note's start or end, and
  counts as a tap on the text there, as the owner asked on 22 November 2026 ("tapping above or below should actually
  just count as a normal tap, so it shows the toolbar only if the caret was already at the beginning or end
  respectively"). While the keyboard is up, a tap that finds the caret already where it puts it is a tap on the caret
  in place: it shows the toolbar, or hides it when it showed as the finger touched down. A tap that moves the caret
  shows nothing, and hides a shown toolbar, as any tap elsewhere does. With the keyboard down the tap only places the
  caret and raises the keyboard, wherever the caret was, as a first tap on the text does: the note is not being
  edited, so there is no caret of the person's to tap in place. This replaces the rule of 21 November 2026, under
  which the tap always showed the toolbar while the keyboard was up.

A host whose `edit_menu` is `OnRequest` never shows the platform's edit menu by itself, and sends
`HostEventKind::EditMenuWanted` in its place, which the app applies as `Action::EditMenuWanted`. It says whether a
short tap that left the selection as it was came just before (`after_tap_in_place`). Applying it shows the toolbar,
except that it hides the toolbar when it came after a tap in place, the selection is a caret and the toolbar shows.
The platform moving the selection somewhere new hides the toolbar, and a finger touching down anywhere but the
toolbar and the text does too; the platform asks for its edit menu after it selects, so selecting a word hides the
toolbar and shows it again. A finger on the text leaves the toolbar to what the platform says the touch did: a
selection, an ask for the edit menu or a drag of the scroller; a touch the platform cancels leaves it as it was
(`docs/research/ios-text-input.md` has why).

Beside a field in the platform sheet, where there is no toolbar, the host shows the platform's own menu by itself
instead and sends nothing (`docs/design/platform-sheet.md`, "On iOS").

**While a finger drags the selection** by a gesture of the platform's, the toolbar hides and shows again when the
drag ends, as the owner asked on 22 November 2026 ("when the selection is being dragged, can we have the toolbar
hide, then reappear on drag end"), and as iOS hides its edit menu while a handle or the loupe moves. A host whose
platform runs the selection gestures sends `HostEventKind::PlatformSelectionDragStarted` and
`PlatformSelectionDragEnded`, which the app applies as `Action::StartPlatformSelectionDrag` and
`EndPlatformSelectionDrag`.

- The drags are a selection handle's, the loupe's of a long press on the caret or the text, and any other gesture of
  UIKit's over the text that moves the selection with the finger, edge scrolling included, since the host's own
  edge scrolling moves the selection only while such a gesture lasts.
- The drag starts when UIKit's gesture begins, which for a handle is its first movement: a touch on a handle that
  does not move hides nothing. How soon iOS's own menu hides was not measured (`docs/not-yet.md`).
- Starting it hides a shown toolbar, which shrinks away where it was. Until the drag ends nothing shows the toolbar:
  the platform moving the selection hides it anyway, and the platform wanting its edit menu is noted and not shown.
- The drag ends when its finger lifts, or when the platform takes the finger away, which ends it the same way. The
  toolbar then shows, placed afresh for the selection as it now is and growing in, when it showed as the drag started
  and the selection holds characters, or when the platform wanted its edit menu during the drag. A caret, as after
  a drag of the loupe, keeps today's rule and shows nothing unless the platform asks after the drag.
- A drag that starts with no toolbar shown, such as a handle's after Copy, shows nothing at its end by itself; the
  toolbar shows when the platform asks for its edit menu after the drag, as it does after it selects.
- A drag that ends while the toolbar still shrinks shows it again from where it was drawn, at the place for the new
  selection, as a toolbar shown while it shrinks does.
- The platform's paste control hides and shows with the toolbar, as on any hiding and showing.
- With a mouse nothing changes: the app runs the selection gestures there and the host sends neither event, which
  the app ignores on such a host.

**Once the platform's text input ended**, as when the person dismisses the on-screen keyboard, the toolbar hides, and
the platform wanting its edit menu shows nothing until the selection is set again (#948).

**While the keyboard floats the caret**, as the person holds its space bar and drags, the toolbar stays as it was:
shown where it was, or hidden. iOS leaves its edit menu so, shown at the place it had, through the drag and after the
finger lifts (`docs/research/ios-space-bar-caret.md`). It is not a drag of the selection by the rules above, though
a finger moves the selection, since iOS does not hide its menu for it. The host sends
`HostEventKind::KeyboardCaretFloatStarted` and `KeyboardCaretFloatEnded`, which the app applies as
`Action::StartKeyboardCaretFloat` and `EndKeyboardCaretFloat`.

- Until the float ends, the platform moving the selection does not hide the toolbar, and the toolbar keeps the place
  it had (`ToolbarPlacement::carry_to`).
- After it, the toolbar keeps that place over the caret the float left, until the selection moves again, which hides
  it as any move by the platform does.

On iOS, UIKit asks for the edit menu through `editMenuForTextRange:suggestedActions:`, and the host answers an empty
menu, so UIKit shows nothing and asks again at the next tap on the caret. It tells a tap in place as the Swift app
did: a gesture recognizer that recognizes nothing watches every touch on the text input view, and a tap is in place
when no touch is down, the last ended less than 0.5 s before the ask, it was held under 0.35 s, and the platform has
not changed the selection since it began. A touch on the paper, which UIKit's gestures do not take, and a touch on
the text are each passed to the app as a finger going down, and on to UIKit as before; the app hides the toolbar for
the first and leaves the second to what UIKit then reports.

### A tap on the caret

UIKit asks for its edit menu after a tap on the caret only when the finger neither held nor moved. A finger that
rests on the caret for about a tenth of a second, or moves a point, starts UIKit's drag of the caret
(`UIVariableDelayLoupeGesture`): the caret follows the finger, which looks like the start of a drag, UIKit puts it
back when the finger lifts, and asks for nothing, so the toolbar did not show. That was the tap that did nothing,
measured in the simulator on 22 November 2026 on builds before and after the toolbar hid during a drag. The iOS host
therefore tells a tap on the caret itself (`host_ios::CaretTap`):

- The finger touches down on the text while the selection is a caret, within the distances below of it, and lifts
  having moved no further than the movement below from where it touched down. It may be held for any time. A touch
  that starts less than 0.35 s after the last finger lifted is the second tap of UIKit's double tap, which selects a
  word, and is no tap on the caret.
- While it lasts the host refuses the selection UIKit sets, so the caret stays still under the finger, and tells the
  app of no drag of the selection. Once the finger moves further, the touch is UIKit's drag, which moves the caret
  and hides the toolbar as before.
- When it lifts the host asks the app for the toolbar as after a tap in place, which shows it or, when it shows, hides
  it, and for 0.5 s refuses the selection UIKit sets for the touch and drops UIKit's own ask.
- A tap further away is UIKit's as before: it moves the caret, or, when UIKit puts the caret where it already is,
  UIKit asks and the toolbar shows. UIKit remembers where it last put the caret, also when the host refused it, so it
  can take a tap that moves the caret for a tap on it and ask; the host drops an ask that comes within 0.5 s of a
  tap held under 0.35 s that moved the selection to a caret, since a tap that only places the caret shows nothing.

| | `UITextView`, measured | The app |
|---|---|---|
| Sideways from the caret | wherever UIKit puts the caret where it is: 5 to the right and 6 to the left of a caret at the start of a word, not 6 and 8 | 8 to either side, and further where UIKit puts the caret where it is |
| Above and below | the caret's line | the caret's line and 2 more |
| Movement before lifting | 1 shows the menu; 2 or 3 drags the caret and shows none | 4; 5 drags |
| How long it is held | any: still holds of 0.2, 0.4, 0.7 and 1.2 s showed the menu | any |

The measurements are of `UITextView` in the iOS 26.5 simulator at its 17-point text, with taps of `idb` that touch
down, move in steps of a sixtieth of a second and lift, in points; the app's text was at 13 points. A real finger
moves more than a simulated one, which is why the app allows a few points of movement. The owner can ask for more or
less of any of them: they are `CARET_TAP_SIDEWAYS`, `CARET_TAP_ABOVE_AND_BELOW` and `CARET_TAP_MOVEMENT` in
`host-ios`.

### A drag of the caret

A touch on the caret that moves further than a tap on the caret may is UIKit's drag of the caret: the caret
follows the finger and the toolbar hides while it goes, as above. After a slow drag the caret stays where the finger
left it, as in `UITextView`. After a quick one, of about 5 to 40 points in a tenth of a second, it goes back to where
the finger touched down: UIKit's tap recognizer of the text takes the lift for a tap and places the caret at the
touch's start (`docs/research/ios-caret-drag.md`). That is not fixed yet (issue #165), and
`tools/ios-scenarios/s21-caret-drag.sh` fails until it is.

## When it shows with a mouse

The owner's rule (spec #87, ticket #99):

- A click that only places the caret shows nothing, and hides a toolbar that showed.
- **A right-click never shows it.** It opens the context menu ("The context menu", below) and hides a toolbar that
  showed. When the menu closes with nothing chosen, the toolbar comes back over a selection the person had made before,
  and stays away from a word the right-click selected, whatever the mouse does then, until the selection changes. The
  shell holds the toolbar back from the right-click until the menu has closed or was dropped.
- A note date selected alone hides it, and none shows for it, since the toolbar with a mouse has no control for one
  (`docs/design/settings.md`, "The note date in a selection").
- It shows when a selection holds characters and the mouse moves: when the button of a drag is released, after a
  double or triple click, and on the next move of the mouse after selecting with keys. A press with Shift that grows
  the selection keeps a shown toolbar where it is.
- A move that drags the selection shows none. When a remote change ends a drag from a note date
  (`docs/design/settings.md`, "The note date in a selection"), the moves after it show none either, on every host,
  until the primary button is released or pressed again, the pointer is cancelled, or anything but a remote
  change changes the selection. The last covers a release an open menu or dialog took, which the shell
  never hears.
- It hides on typing, on keys that move the caret, on scrolling and on Escape, which keeps the selection. Once Escape
  hid it over a selection, or a right-click selected a word, moving the mouse does not show it again until the
  selection changes; hidden any other way, it shows again on the next move of the mouse while the selection holds
  characters. Escape puts a lifted list item back first, and hides the toolbar only when no list item is lifted.

## The context menu

The owner's rule of 28 December 2026 (#1094): with a mouse a right-click in the notebook view opens a menu for the text
under it, and the toolbar is for a selection alone. It replaces the rule of #99, under which a right-click showed the
toolbar. The iPhone has no such menu.

- **What it acts on.** A right-click on the selection keeps it. One on a word outside it selects the word, and one on a
  note date selects the note date. One on a space, an empty block or the paper puts the caret there. A misspelled word
  inside a longer selection keeps that selection and offers no spellings.
- **What it holds**, in the Mac's order and words:
  1. the choices for an underlined misspelled word (`docs/design/spelling.md`, "The menu on the Mac");
  2. Look Up and the selected text, shortened past 24 characters, when characters are selected and the host's
     `text_look_up` is `Panel`. It sends `HostRequest::LookUp`, and the Mac shows its own panel at the text;
  3. Cut, Copy, Copy as Markdown, Paste, and Paste and Match Style, from the table the menu bar's Edit menu is made
     from. Each runs the same named action, and is dimmed where it can do nothing. One check of the clipboard, asked
     before the menu opens, decides both pastes: it asks for what Paste takes, and Notebook, the one writer of its own
     format, always writes plain text beside it, which is what Paste and Match Style takes;
  4. what macOS adds itself, which is AutoFill and Services (`docs/design/host-contract.md`, "Menus the platform
     shows").
- **Who shows it.** On a host whose `menus` is `Platform` it is the platform's own, at the pointer. The kit draws it
  elsewhere, at the pointer or, for a misspelled word, at the word.
- **It waits** for the clipboard's answer and the suggested spellings, and what drops the menu of a misspelled word
  before its answer drops this one.
- **Views over the notebook view** keep their own right-click, but for one that passes it on, as the new note control
  does.
- **A press with the Control key held** is a right-click on the Mac, over every view.

It was looked at in the program's own window on the Mac on 29 December 2026: the menu of a misspelled word and of
another word, one opened by a Control-click, Look Up's panel over the word, and text given to a service and taken back
from it as one undo step.

## How it comes and goes

How the toolbar comes and goes depends on the pointer, through the theme the host's pointer picks
(`Theme::for_pointer`, `Theme::bar_motion`), not on the platform.

**With a mouse or a pen**, as the owner asked on 21 November 2026, it appears and fades as the context menus of macOS
do (`docs/research/macos-context-menu-fade.md`): it **shows whole at once**, and **fades out over 240 ms, easing out
as a cubic**, so t ms after it hides it is drawn at (1 - t / 240)³ of its opacity.

**With a finger**, as the owner asked on 22 November 2026 ("copy the default menu animation in for the toolbar. It
grows in, but make ours 30% faster"; "on iphone it also shrinks out"), it grows in and shrinks away as the edit menu
of iOS does (`docs/research/ios-edit-menu-animation.md`), with every time 0.7 as long:

- It **grows from a fifth of its size** about the point of its edge that faces the selection, the bottom edge of a
  toolbar above the selection and the top edge of one below it, across from the selection's middle and kept within
  the toolbar's ends (`toolbar_grows_from`). Its opacity rises with its size: with p the share of the way grown, it
  is drawn at p of its opacity and at 0.2 + 0.8 × p of its size.
- p follows a **spring** of mass 1 that starts still: one undamped swing in 192 ms, damped to 85% of what would stop
  it overshooting, so that it overshoots by half a percent, cut off whole 266 ms after it shows.
- It **shrinks back into the same point** on a softer spring, one swing in 228 ms, damped the same, and draws
  nothing about 175 ms after it hides; the spring would be cut off at 315 ms, but once the toolbar draws at no
  opacity it never shows again, and the app asks for no more frames.
- **Shown while it shrinks, or hidden while it grows,** it starts the other spring, still, from where it was drawn.
  Hidden and shown again between two frames, as when the platform moves the selection while it shows, it is placed
  afresh and grows from nothing, as iOS grows its menu afresh at a new selection.
- **While it grows it takes presses** where it will be whole, so that a quick tap is not lost. The platform's paste
  control is the exception: it takes none until the toolbar is whole (`PlatformPasteControl::takes_presses`), and a
  tap on it before then reaches the drawn Paste control under it. iOS's own menu was not measured taking a tap while
  it grows.

Either way:

- All of it comes and goes as one picture: its shadow, fill and edge, its controls, its open menu, and on a host whose
  paste control is the platform's, that control, at the opacity and the scaling each frame names
  (`PlatformPasteControl::opacity`, `PlatformPasteControl::scaling`). The picture is the animation view's group, with
  the toolbar's opacity and its scaling about a point, which scales what it holds, shadows and clips included, on the
  processor and on the graphics card alike: the renderer draws its items with the scaling added to its transform, so no
  other display item changes. The iOS host gives the platform's paste control the same scaling as its view's transform.
- A motion starts with the first frame after the toolbar shows or hides.
- While it goes it stays where it was, showing what it showed, and **takes no press**: the pointer and a finger reach
  what is under it, the platform's paste control takes no touch, and `HitKind::Toolbar` is not answered over it. Its row
  goes back to its start when it is shown again after it has gone wholly, and its menu is closed whenever it is shown
  again.
- The app asks for frames only while it comes or goes, and draws nothing more once it is still.

## What a press on Cut, Copy or Paste does to it

A press on the toolbar's Cut, Copy or Paste, the platform's own paste control among them, does its action and then
hides the toolbar, as the owner asked on 22 November 2026 ("after tapping cut copy or paste the toolbar should
hide"), and it goes as on any hiding. The selection is what the action leaves: Copy keeps it, Cut leaves a caret
where the cut text was, and Paste a caret after what it put in. The toolbar comes back as it shows anywhere: at the
next moment the platform would show its edit menu, such as a tap on the selection or on the caret in place. The keys
for cut, copy and paste are not presses on the toolbar, and leave a shown toolbar shown. So that the app can tell the
platform's paste control from the platform's paste command, the host sends a press on the control as
`HostEventKind::PlatformPasteControlPressed`, not as `TextCommand::Paste`. A text field of the kit's that has the focus
takes that press itself, as Paste.

## Copy as Markdown

Copy as Markdown (#699) has no control on the toolbar. Its keys are ⌥⌘C on the Mac and on an iPhone's hardware
keyboard, and Ctrl+Alt+C on Linux, and a shown toolbar stays shown, as for Copy's keys. With no selection, or when the
Markdown of the selection is empty, as of spaces or of blank body blocks alone, it does nothing. The clipboard then
holds the Markdown in plain text alone, so a paste into Notebook puts that text in; Copy writes what it always has.
`lift_markdown` in `notebook-editing` writes it:

- A large heading starts with `# ` and a small one with `## `; a bullet and a dash with `- `; a numbered item with the
  number drawn beside it, as Copy's plain text has it; a checkbox list item with `- [ ] ` or `- [x] `. A section break
  is `***`, whichever way it was typed, and `---` stands between two notes.
- A blank line stands around every block but between list items. Blank body blocks and the spaces at a block's ends,
  which Markdown does not read, are left out, and an empty list item right under its parent block has a blank line
  before it, since a lone `-` under a line of text makes that line a heading. A block right under an empty list item
  has none before it, since a blank line there would put it outside the list.
- A block under a list item starts where that item's text does: two columns in for `- `, three for `1. `, four for
  `10. `. Markdown has no deeper nesting than one step at a time, so an item two steps in from the one above nests
  one step. A block nests only in list items the selection holds: one whose parent block lies above the selection, or
  that is indented under no list item, starts at the first column.
- The numbers written are those drawn, but a Markdown reader numbers a list on from its first item. It shows other
  numbers where two lists stand next to each other, such as two that only a blank body block parts, or where nesting
  is lost as above.
- Part of one block is its text and formats alone; the whole of one block has what its kind starts with.
- Bold is `**`, italic `*`, strikethrough `~~`, highlight `==` and underline `<u>`. Marks leave out the spaces at a
  format's ends. Formats that overlap are closed and opened again, so that each lies inside another.
- A reader takes marks for text in places, such as in the middle of a word beside punctuation, or where one format
  ends and another starts with no space between. A format there is written `<b>`, `<i>`, `<s>` or `<mark>`, as in
  `f<b>(x)</b>y`.
- A character that Markdown would read as a mark where it stands has a `\` before it: `2 \* 3`, `1\. One` at a block's
  start. One it would not, as in `snake_case` or `1.5`, has none. A `_` or `~` escaped in a web address shows right,
  but a reader that makes links of bare addresses, such as GitHub's, may take the `\` into the link
  (`docs/not-yet.md`).

## One bar, one row

The toolbar is **one bar with fully rounded ends, holding one row of controls**. It never wraps onto a second row.
When the row is wider than the bar, the row **scrolls sideways inside the bar**, clipped to the bar's rounded inside,
and it starts at its leading end each time a toolbar that had gone shows again. Ticket #103 makes the row the interface
kit's first scroll view, with the platform's momentum and bounce and no scroll bar (`docs/design/scroll-view.md`).

The bar is see-through glass as near as our renderer draws it: the paper's colour at 92% over what is behind it, a
hairline of the ink at 12% drawn over its edge, and a soft shadow that floats it over the note, as the platforms'
own menus and toolbars float. The shadow is the bar's capsule moved 6 down and blurred by a Gaussian whose standard
deviation is 16, so it is a faint, wide dimming with no dark band at the bar's edge: it fades to nothing about 48 out,
reaches around the bar on every side and lies somewhat more below it. It is black at 13% where deepest in the light
appearance and at 36% in the dark one, whose darker paper shows less of it. These values are fitted to iOS's own edit
menu on white paper, read from a screenshot: its paper is dimmed by about 6% just below the menu, 3% just above and
4% at its ends, and still by 2% 20 below; a single Gaussian matches that to within about 1% everywhere. It is drawn only
outside the bar (`DisplayItem::RoundedRectShadow`), so the bar's see-through fill shows the paper with no shadow in
it, and the hairline, not the shadow, draws the bar's outline. `drawing-skia` blurs the shadow on the processor and draws
it from that image, its middle stretched, keeping the image for as long as the shadow's colour, corner radius, drop,
blur, scale and the fractions of a device pixel its edges lie at stay the same, and, along a side too short to
stretch, such as the bar's height, its length, so a bar that scales or moves by a fraction of a pixel blurs again
(`docs/not-yet.md`, "The cost of a shadow blurred again in each frame"); a blur on the graphics card compiled seven programs
(`docs/open-questions/0015-ios-warm-up-views.md`). A blur of what is behind it is not drawn
(`docs/not-yet.md`, "A blur behind the toolbar").

## What it holds

From the leading end, with dividers (`|`) between groups:

| Pointer | Controls |
|---|---|
| Finger | Cut \| Copy \| Paste \| bold, italic, underline, strikethrough \| list \| outdent, indent \| headings \| Select All \| undo, redo \| more |
| Mouse or pen | list \| outdent, indent \| bold, italic, underline, strikethrough \| headings \| more |

- **Cut, Copy, Paste and Select All** are words, and each is in the row only while it applies, as the Swift app's
  were: Cut and Copy while the selection holds characters, Paste while the clipboard holds something the app can
  paste (a host says so through the service `CheckClipboard`, below), and Select All while the selection holds
  characters and is not the whole note. Each runs the action of the same name, as its keys do. A word's divider comes
  and goes with it. A mouse's toolbar has none of them: the keys and the platform's menus do that work there.
- **Highlight** has no control, as on the Swift toolbar: the owner took it off on 21 November 2026, for now
  (`docs/not-yet.md`). Its keys still highlight.
- **The list control** is one control that shows the list kind a press gives next, in the order bullet, dash,
  numbered, checkbox, none: bullet when the blocks the selection touches are not all one list kind, dash when they are
  all bullets, numbered when they are all dashes, checkbox when they are all numbered, and none when they are all
  checkboxes. A press runs `bullet`, `dash`, `numbered`, `checkbox` or `body`. It is never shown on. Its picture for
  the dash is three short lines, each before a line.
- **The headings** are one segmented control of three segments, large heading, small heading and body, on a shared
  track. The segment of the kind every block the selection touches has is drawn raised; none is when they differ. A
  press on a segment runs its action.
- **The headings' raised fill slides** from the segment chosen before to the one chosen now, over 220 ms, easing out
  as a cubic, as the platforms' own segmented controls move theirs, whether the choice changed by a press on a
  segment, by a key or by the selection changing while the toolbar shows; changed again while it slides, it slides
  on from where it is drawn. It does not slide as the toolbar shows, but starts at the chosen segment, nor when no
  segment was chosen before or none is now. It is drawn under every segment's label, and the interface kit slides
  any segmented control's this way (`bar_segmented_control`, `Theme::segment_slide_millis`), by the time of the
  frame, so the app asks for frames only while it slides.
- **Undo and redo** are on a finger's toolbar only, since a phone has no keys for them, and are disabled while there is
  no step to undo or redo.
- **More** opens a small menu by the toolbar: its items as worded controls on the same glass, 8 below the bar with its
  right end at the more control's when it fits, and 8 above the bar otherwise. It holds the item that opens the
  platform's edit menu, named by the host (`HostAbilities::edit_menu`, below), such as "Open iOS Menu". On a host with
  no such menu the menu would be empty, so the more control and its divider are left out. A press on an item runs it
  and closes the menu; a press anywhere else closes it too, and a toolbar that hid with the menu open shows again with
  it closed.
- Left out of the Swift toolbar, as Phase 1 has no such feature: transcribing photos, and "Split Note Here" in the
  more menu.

## Sizes

In pixels, which are points on Apple platforms.

| | Mouse or pen | Finger |
|---|---|---|
| Bar height | 36 | 50 |
| Bar width | the row's width, at most the room | the room |
| Room: the app area less the covered parts and, on each side, | 12 | 16 |
| Control, square | 26 | 38 |
| Picture on a control | 12 | 15 |
| Plus on a control, each bar's length and thickness | 8 and 1.4 | 10 and 1.75 |
| Room between items | 2 | 2 |
| Padding inside the bar, at the ends and above and below | 5 | 6 |
| Divider: a line 1 wide with 3 on each side, this high | 16 | 20 |
| Letters (B, I, U, S), size and line | 14 / 18 | 17 / 22 |
| Words (Cut, the menu's items), size and line, with 10 on each side | 13 / 18 | 15 / 20 |
| Segment of the headings, wide; the track's height | 30; 24 | 44; 32 |
| Room before the headings' track | 3 | 3 |
| Gap between the bar and the selection | 8 | 15 |

A control's background is the ink mixed into the paper at 7% under a mouse, 13% while it is on and 16% while it is
held (in the dark appearance, fixed values close to that mix), in a fully rounded shape, and opaque, so that its
picture or letters lie over one fill and the graphics card draws them within the stored images' tolerance. A disabled control's picture and letters are drawn in the disabled ink.

## Pictures

The controls for the list kinds, outdent, indent, undo, redo and more are **drawn pictures**: lines, curves and dots on
a grid of 24 units scaled to the picture's size, stroked with round ends at 1.75 units. They are drawn by us, since
Apple's symbols may not be bundled. The display list draws them with `DisplayItem::StrokePath` and `FillRoundedRect`,
the bar's clip with `DisplayItem::Clip` and its shadow with `DisplayItem::RoundedRectShadow`; both renderer targets draw
these, and `graphics-card-pixels`, in `drawing-skia`, holds the graphics card to the processor's pixels for them. B, I, U and S are
letters drawn in their own formats, and the headings' segments read T1, T2 and Aa.

## The plus

The new note control shows a **plus**, which the interface kit draws as filled bars on whole device pixels
(`BarButtonContent::plus`), not as a picture or as the letter +. The letter was centred by its line, and a font puts +
on its mathematical axis, below the line's middle: it sat a pixel low and up to half a pixel left, and its strokes
fell between device pixels at scales 1 and 2. A picture is stroked where its grid falls, so it is not on the device
pixels either.

- Each bar is 8 long and 1.4 thick under a mouse, 10 and 1.75 with a finger, about 15% longer than the letter, which
  was 7 long and 1.3 thick. A thicker bar would look heavier than its share of the length, so the thickness grows by
  about half as much as the length.
- At the screen's scale, which a button's view draws at, the thickness is rounded to whole device
  pixels, at least one, and the length to whole device pixels, made one longer where needed so that length and
  thickness are both even or both odd. The bars then share their middle: the control's middle when the thickness is
  even, and half a device pixel right of and below it when it is odd, the nearest a plus with odd bars can come.
- The new note control is 26 wide under a mouse and with a finger, so its plus is 9 by 1 device pixels at a scale of
  1, 17 by 3 at 2, and 24 by 4 at 3, which is exactly in the middle. The scripts `new-note-plus-centred-*` hold its
  ink to those device pixels.

## Scrolling sideways

- The row is the interface kit's scroll view along the bar, with no scroll bar (`docs/design/scroll-view.md`). Where
  the host has scrollers, the platform's scroller takes a finger's drag, a trackpad and a wheel, with its momentum
  and bounce. Where it has none, the scroll view makes the scrolling: a wheel's lines at one control's size each, a
  trackpad's pixels, and a finger's drag, with momentum after the finger lifts and a stop at either end.
- A press on a control holds it, as before. Once a finger moves 10 pixels along the bar from where it pressed, the
  touch becomes a **drag of the row**: the held control lets go without acting. A press and release that move less
  than that act on the control and leave the row where it is. A mouse's or a pen's drag never scrolls the row.
- A finger's press takes the control whose column it is in, the room between items included, as before.
- The row keeps where it was scrolled while the toolbar shows, kept within its ends when its controls change, such as
  Paste appearing.
- Scrolling the row never moves the bar: the bar's size does not change while it shows, so its place stays still as
  before.

## Where it floats

With a mouse or a pen, as before: centred on the selection, kept 12 from the room's sides, 8 above the selection when
that fits and 8 below it otherwise.

With a finger, across the whole room 16 in from its sides, as the Swift app's did, and **15 from the selection**, as
the owner asked on 22 November 2026 ("I want the distance to match the distance of the built in copy paste
toolbar"): iOS keeps its edit menu 15 points from the selection's edge, above it or below it, over one line, several
or a caret (`docs/research/ios-edit-menu-placement.md`).

1. Above the selection, 15 above its top, when that fits below the covered top. Like iOS's menu, it floats over the
   line above the selection; the Swift app's toolbar, and ours before, kept 8 above that line instead.
2. Otherwise below the selection, 15 below its bottom.

The theme the pointer picks holds the gap (`ControlSizes::selection_gap`): 15 for a finger and 8 for a mouse or a
pen. Which side iOS takes was not matched: its menu goes to whichever side of the selection has more room between
the status bar and the keyboard, where ours goes above whenever it fits.

It never sits under the keyboard or in the covered parts: it is clamped between them, and not shown when they leave
less than its height, or when the selection is off screen. While the selection is kept, the bar keeps its side and
its distance from its block's top as before (ticket #44), and a format that reflows the block leaves it still. The
room the app keeps between the caret and the keyboard is the bar's reach below a caret: the gap and the bar, 65.

## What a host does about the platform's selection

The toolbar floats over the note, and with a finger it can lie over selected text, as over a selection taller than
the room, which pushes it between the covered parts. Wherever it lies, the selection shows **beneath** it, as the
owner asked on 22 November 2026 ("the selection highlight paints above the toolbar ... it should really paint
beneath the toolbar"): its highlight, its handles and the caret are covered by the bar's glass and dimmed by its
shadow as the paper is, while it grows, shrinks and scrolls its row, and the platform's paste control stays over the
bar and pressable.

- Where the app draws the selection, with a mouse on the Mac and on Linux, the frame draws it before the toolbar,
  so it is beneath it already (`selection-beneath-the-toolbar-with-a-mouse`).
- Where the host draws it (`HostAbilities::draws_selection`), it draws it in views of its own laid over the frame,
  so the frame's display list holds the slot of those views right after the notebook view's content
  (`docs/design/host-contract.md`, "Frames"), and what is drawn after it goes over the selection: the toolbar, and
  the paper's fade under the covered top, which is drawn after it. What the list draws before the slot lies beneath the
  host's selection views (`selection-beneath-the-toolbar-with-a-finger`, `platform-view-slots-on-the-iphone`). The fade
  goes over the selection too, so the highlight fades out under the status bar as the notes do.
- On iOS UIKit's `UITextInteraction` draws the highlight, the handles and the caret in views it adds to the text input
  view, inside the scroll view, which lies over the drawing view and its Metal layer. The host draws the stretches
  after the selection views' slot onto a second Metal layer, see-through, in a view that takes no touch
  (`LayerDrawing::add_layer_over_selection`). It lies in the scroll view's content, over the text input view and the
  child scroll views and under the notebook's scroll bar (`docs/design/scroll-view.md`, "iOS"), and the platform's
  paste control lies over the whole scroll view. Both layers are drawn by the one renderer and presented with the same
  commit, so the toolbar and the notes under it never show from different frames. While a frame draws nothing after
  that slot, the second layer is hidden and nothing is drawn onto it; otherwise a frame is two renders, the second of
  what lies over the selection alone.

## What a host does about the platform's edit menu

- `HostAbilities::edit_menu` is `EditMenu::None` on a host with no edit menu of the platform's to show, and
  `EditMenu::OnRequest(name)` on a host that shows it only when asked, under that name.
- **A host whose ability is `OnRequest` never shows the platform's edit menu by itself**, beside a selection or on a
  tap in the app area: the toolbar is what shows. On iOS that means the edit menu `UITextInteraction` would present is not presented.
- `HostRequest::ShowEditMenu` asks the host to show the platform's edit menu at the selection, **without cut, copy,
  paste and select all**, which the toolbar holds. The app hides its toolbar as it sends it; the toolbar shows again
  at the next moment the platform would show its edit menu.
- `ServiceRequest::CheckClipboard { formats }` asks whether the clipboard holds any of the formats, without reading
  it, so that the platform does not ask the person to allow a paste; it is answered with
  `ServiceResult::ClipboardChecked(bool)`. The app asks it when a finger's toolbar is offered and when the app comes
  back to the foreground with the toolbar offered, and counts its own cut and copy as filling the clipboard. A host
  that cannot tell answers `Failed(Unavailable)`, and Paste then stays out of the row.
- **Paste must be the platform's own paste where the platform asks before an app reads the clipboard.** On iOS an app
  that reads the pasteboard for a paste of its own makes iOS ask "Notebook would like to paste from ..."; a paste
  the person starts from the platform's own controls (the edit menu's Paste, ⌘V handed to UIKit, a `UIPasteControl`)
  asks nothing. So `HostAbilities::paste_control` is `PasteControl::Platform` on such a host and `Drawn` elsewhere. With
  `Platform`, the toolbar's Paste control keeps its place and its looks but draws no word, and each frame gives that
  place in the slot of the paste control, clipped to the bar as the toolbar clips its own controls, with the toolbar's ink on
  the colour the bar shows over the paper, which its shadow leaves clear, opaque (`UIPasteControl` draws a see-through
  fill as black), while any of it lies inside the bar (no slot otherwise). The host lays the platform's paste control
  over it, showing only its part inside the clip, and a press on that control reaches the app as
  `HostEventKind::PlatformPasteControlPressed`, which the app applies as the Paste control's own action, so the app's
  `ReadClipboard` follows the platform's own paste. A tap on the part that
  shows of a partly clipped control is the platform's paste too, and iOS asks nothing (checked in the simulator, iOS
  26.5, on 21 November 2026). A press on the drawn Paste control, which only a finger's tap beside the platform's
  control takes, scrolls the row back to its leading end, where the platform's control lies wholly in the bar.
- A finger's pan that starts on the toolbar scrolls the notebook nothing, whatever its direction, which the owner
  set on 21 November 2026: a sideways one on the row scrolls the row, and the toolbar stays shown, also when it starts
  on the platform's paste control, which then pastes nothing (#1000). The app answers
  `HitKind::Toolbar` over the bar and its menu. On iOS the host delivers touches to its content at once
  (`delaysContentTouches` off), the notebook's scroll view lets its pan begin nowhere over `Toolbar`, on the row's
  scroll view as elsewhere on the bar, and the host reports no drag of the notebook's scroller while a touch on the
  toolbar is down. A wheel or a trackpad over the bar scrolls the notebook when it moves mostly up and down, on the
  Mac as on Linux (`docs/design/scroll-view.md`).
- `CheckClipboard` must not read the clipboard either: on iOS the host answers it from the pasteboard's types
  (`containsPasteboardTypes:` and `hasStrings`), which iOS answers without asking or showing a banner.
