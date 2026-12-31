# Native views and ours behind one component

How a component shows the platform's version of itself where there is one and ours elsewhere (ADR 0026), and how the
platform's views lie among our drawing. Settled with the owner on #1074, and built by the spec #1158, whose closing
checks are on #1172. **What each ticket built**:

- Picking a version, and `segmented_control` over its drawn version (#1161).
- The platform version of `segmented_control` (#1165), which is iOS's own in the iPhone's settings (#1166).
- The menu, the first with a platform version, on the helper for what the platform shows over everything (#1168), and
  dialogs (#1169) and the day picker (#1170) on the same helper.
- A view in place follows what is around it (#1162), the paste control in the display list and on the iPhone, and the
  selection views in the display list alone, since the iPhone's host takes only their depth.
- The surfaces of a frame are worked out and the test host reports them (#1163), and the iPhone draws onto them, in the
  app area and in the sheet (#1164).
- The sheet, which picks the platform's or the kit's panel, and what an area has, written once for the app area and the
  inside of a sheet (#1171).

A prototype has tried its riskiest parts (`docs/research/ios-native-views-and-gestures.md`). `docs/architecture.md`
defines the words.

## The three parts

| Part | Name | Who uses it |
|---|---|---|
| Adaptive component | `segmented_control` | Screens |
| Drawn version | `drawn_segmented_control` | The adaptive component |
| Platform version | `platform_segmented_control` | The adaptive component alone |

All three take the same props and send the same actions, so a screen cannot tell which it has. The toolbar's headings
keep `bar_segmented_control`, whose props are a bar's. It is always ours, and shares its drawing with the drawn version.

### Which version shows

The platform's shows when both hold, and the drawn one otherwise:

1. **The host can show it**, which a host ability says, as `menus` and `alerts` do now.
2. **The app wants it on this platform.** The adaptive component has a default for each platform. A use may override it
   for one platform and leave the others.

Wanting a version the host cannot show is no fault: the drawn one shows. One function of the kit does the picking for
every component. It alone reads the name of the platform, and a check fails any other reader. `settings_platform` stays
what it is, a name to store settings under, and is not read for this.

As built (#1161), the host names its platform in `HostAbilities::host_platform`, and `picked_version` in
`picked_version.rs` of the kit is the function, which the kit calls through `VersionChoice::picked_on`. A component is
written with `adaptive(wanted, drawn, platform)`, which mounts the version picked and picks again when the host's
abilities change. `wanted` is a `VersionOnEachPlatform`. The segmented control's default is
`SEGMENTED_CONTROL_VERSIONS`, the platform's on iOS and ours elsewhere, and `segmented_control_wanting` takes another:
the default with one platform's version changed. Every segmented control of the settings takes the default, so Space
below is iOS's own beside Mode, Font, Weight and Show.

An overlay of one leaf, as a menu is, is written with `adaptive_overlay` instead (#1168). The kit offers such a leaf the
events first, which it does not do for the views `adaptive` puts around the versions. Its version is picked as the
overlay opens and stays until it closes. The menu's default is `MENU_VERSIONS`, the platform's wherever a host shows
menus, and `menu_wanting` takes another. The dialog's is `DIALOG_VERSIONS`, the same, and `dialog_wanting` and
`dialog_checking_wanting` take another (#1169). What makes the platform's leaf may refuse the content it is to show, and
ours shows then: a dialog with no `Cancel` is ours on every host. The day picker's is `DAY_PICKER_VERSIONS`, the
platform's on iOS and our calendar elsewhere, and `day_picker_wanting` takes another (#1170).

The paste control is one button of the toolbar's, and the app's own is that button with its word. So the toolbar asks
the kit which version shows, `paste_control_version_on` with the default `PASTE_CONTROL_VERSIONS`, and lays the
platform's over a button without a word where that shows (#1172). It is the one exception to the rule that a screen
never asks which version shows (story 12 of #1158): the button's word and what a press on it does are the toolbar's own.
`s68-toolbar-comes-and-goes.sh` films that it fades and grows as one with Copy beside it.

### Where the platform has no lookalike

Two adaptive components pick between things of different shapes, and the screens stop choosing:

- **The sheet**: the platform's sheet, or the kit's panel. `View::sheet` picks by `SHEET_VERSIONS` and the host's
  `sheets` ability, and `sheet_wanting` takes other versions (#1171). A screen gives one `Sheet`: its content, its
  height in the platform's sheet, what the page behind can do there, and the action that closes it. The kit puts the
  title and Done where each version has them. What an app does because its sheet is the platform's goes by the version
  picked, which `sheet_version_on` gives. The room the platform's sheet takes is `HostState::sheet`'s to say.
- **The day picker**: the platform's, or the kit's calendar beside the note. Opting out on iOS shows
  the calendar beside the note, since the kit has no calendar in a dialog (#1152). Both take the same `DayPickerShown`
  and `DayPickerEvents` (#1170).

## Three kinds of platform view

A platform version is of one of three kinds, and a screen never says which. The first two each have one helper that
every component of the kind is written with. The third has only the sheet so far.

- **Over everything**, as a menu, an alert or a day picker is. The app hands the host a description, the platform places
  it, and one answer comes back. It never enters the display list. The steps from asked, through shown, to closed are
  written once, in place of a copy for each: as built (#1168), `over_everything` in `over_everything.rs` of the kit,
  which the menu, the dialog and the day picker use (#1168, #1169, #1170). A component says whether only the pointer is
  kept from what lies under it, as a menu does, or all input, as a dialog and a day picker do, and the host's text input
  then stops there. It may check the text of a field, and may be shown again after an answer, as an alert is after a
  name that cannot be accepted. A leaf that holds its own text input, as the notebook view does, learns from
  `ViewsSeen::text_input_under_overlay` whether the overlay's field took it or it stopped, so the app never asks which
  version shows.
- **In place**, as the paste control and a segmented control are. It has a slot in the display list, where it lies in
  the view tree.
- **A container**, as the sheet is: a view of the platform's that holds drawing of ours ("Containers").

An in-place view takes its position, clip, opacity and scaling from the views around it. The paste control's own opacity
and scaling, and its place at the end of the list, are gone. A view that turns still may not hold one: the display list
refuses it in debug builds.

**Keys.** Each slot has a key that stays the same from frame to frame, so a host can follow each of several controls of
one kind in an area, also when one before it scrolls out of sight and has no slot.

**Touch.** A slot says whether its view takes presses, as the paste control's does now, so that one that is coming,
going or out of reach takes none. Where a view of ours that takes a finger lies over a native view, the finger is
ours: the host asks the app as the finger goes down (`App::leaves_finger_to_platform_view`). What only draws, such as
the fade over the selection views, leaves it to the native view.

## Containers

A container is the other way round from the rest: the platform draws and moves it, and our views are drawn, touched and
scrolled inside. The platform sheet is the only one (`docs/design/platform-sheet.md`), and no other is planned for
Notebook. The kit and the hosts are to be taken out for another app later, which may use the platform's navigation, so
**nothing built here may assume that there is only ever one container**.

What that asks of the sheet's move to this structure:

- **An area is told by which container it belongs to**, in what is new or rewritten, and not by being "the sheet's".
  `HostState::sheet` and `Frame::sheet` hold one each today. They may stay so until a second container is built, but no
  new code adds another place that can hold only one.
- **What an area has is written once for any area**: its size, what covers it, its surfaces, its scrollers, its text
  input and its part in the gesture contest.
- **The sheet's own rules stay with the sheet**, such as its height and its dismissal by a drag.

As built (#1171), the iPhone's host names an area with `SlotArea`. Each area has an `AreaViews`: its text input view,
the view over the selection views, its paste and segmented controls, the holders of its upper surfaces, and where a
scroller's scroll view and its pan go. `ScrollerArea` holds what a child scroll view asks of the area it lies in, and
`ScrollerHost` keeps the slots by area. A second container adds a value to these two and its own rules.

What a second kind would need, to be designed when one is wanted:

| Container | What it needs beyond the sheet |
|---|---|
| Popover | Little: a place to point at |
| Tab bar | Its tabs as data |
| Navigation stack, split view | Several areas shown at once, as two screens are during a swipe back; a bar with its title and buttons as data; and a move the platform starts and may take back, which the app follows |

## Size

The host measures the platform's control and says its natural size. The kit lays out with it and says the size and
place the control gets. The host measures again when the words, the text size or the appearance change, and the kit
keeps the last size meanwhile, so that layout never waits on the platform. Until the host has said one, the kit lays out
with the drawn version's size.

As built (#1165), the platform version asks with `ServiceRequest::MeasureSegmentedControl` once it is set up, which for
the settings is as they open, and again when the appearance or the text size changes. In the iPhone's sheet no size is
seen to jump (#1166): the settings are set up once the host has said how large the sheet's area is, and the frame that
would show them is held for the next refresh, since one was already presented in the same commit
(`waits_for_next_refresh`). The layout pass that holds it still answers what the app asked (`end_layout_pass`), so the
first frame has iOS's sizes, which `s65` checks. This depends on the hold: a pass that holds nothing draws before it
answers, and its frame would have the drawn version's sizes. In our panel on the iPhone no size jumps either: the frame
log's "app area drawn" has iOS's sizes from the first frame that lays the controls, which `s66` checks (#1171). The
appearance is the one the app shows in: the app puts the mode the person chose in the state its views follow.

On the narrowest iPhone, 375 wide, iOS's controls fit beside their labels. In the simulator of an iPhone SE (3rd
generation) on iOS 26.5, Font starts at 151 where its label ends at 61, and Weight, the widest, starts at 127 where its
label ends at 79 (#1172).

## Surfaces

A **surface** is something of the platform's that the renderer draws onto. There is one **main surface**, as large as
the area. Drawing that lies over a platform view needs an **upper surface**, in front of that view.

- **Worked out for each frame.** What is drawn after a slot stays on the main surface unless its ink meets a platform
  view behind it, or meets drawing that is already on an upper surface. Then it goes on the lowest upper surface that
  keeps the order. No screen says how many there are, and a frame where nothing overlaps has the main surface alone.
  `SurfaceSplitter` in `drawing-skia` works them out from the display list, and the test host reports them.
- **Drawing far apart gets a surface each.** Two parts at the same depth whose ink does not meet, such as the toolbar
  near the foot and the fade under the status bar, are not joined into one surface that spans the screen. A frame has at
  most four upper surfaces, by the prototype's times in the simulator at 60 refreshes a second. An iPhone with 120 may
  allow fewer. Past that, the two at the same depth that grow least by it are joined. Parts at different depths are
  never joined, since that would change what lies over what: a frame past the limit with none to join keeps them all,
  and debug builds report it. Two at the same depth that take no more room as one surface than as two are always
  joined, such as the strips a fade is drawn in, each of which alone would be rounded up to 64 points.
- **No larger than needed.** An upper surface covers the ink on it, which `ink_bounds.rs` in `drawing-skia` works out,
  as it does for a part that fades. Its size is rounded up to steps of 64 points, and surfaces are used again, so that an
  animation seldom asks for memory.
- **All presented together**, the main surface and every upper one, with the commit that moves the platform's views.
- **The selection views** follow the same rule, so what lies over them no longer takes a surface as large as the screen.
  iOS places these views itself: it neither clips nor fades them by their slot, and a handle reaches past the text,
  about 14 points with its knob and 26 with its shadow while a finger holds it, measured in the simulator's pictures of
  `s49-selecting-in-the-sheet.sh`. So drawing within 32 points of the
  slot's whole rectangle counts as meeting them.
- **On the iPhone** each upper surface is a `CAMetalLayer` (`AreaSurfaces` in `host-apple`). One that lies over the
  selection views alone goes in the view over them, and one over paste controls or segmented controls in a view right
  over the frontmost of those (`UpperSurfaceHolders`). A
  surface a frame does not need is hidden and kept. A later one takes a kept one of its own size first, and then any
  other, so there are never more than the most a frame needed.
- **A group that fades across surfaces** is faded in parts, one on each. Where the parts overlap, the one behind shows
  through. Debug builds report such a group. One that holds no slot is never faded in parts: it goes on one surface
  whole. The test host fails a frame with either report.

`docs/speed-measurements.md`, "Surfaces as large as their drawing", has what they take in memory and time.

## Focus and VoiceOver

A native control is one stop in the kit's Tab order, at its place in the tree, and hands the focus back at its ends. It
keeps the VoiceOver behaviour the platform gives it. As built (#1165), Left and Right choose in it as in ours, and the
kit describes it, for scripts and the focus, as it does ours. The focus shows as the kit's ring around it, drawn under
the control on the main surface, since the ring lies outside it. `UIKit` drew no focus of its own in the iPhone's
simulator (#1167). VoiceOver hears the row's words as the control's label. Our own controls have none yet (#1104), which
is separate work.

## Testing

The test host has a stand-in for each platform view, with a fixed size. A script can expect which version was picked,
where it lies, with what clip, opacity and scaling, and which surfaces the frame has and how large, and can press it.
The look and feel are checked in the simulator, and pictures go to the owner before the first merge.

## What the prototype showed

In the iPhone's simulator, with `docs/research/ios-native-views-and-gestures.md` for the measurements:

- **Surfaces change size in an animation** with no flicker, and in step with the native view under them. So surfaces are
  sized to their ink as above, and need not be as large as the area.
- **A native control fades and scales in step** with the drawing around it, so it may lie in a group that does.
- **iOS's segmented control keeps a drag up or down** that starts on it, unless the host's subclass of it lets a scroll
  view's pan begin. The host's control does that (`HostSegmentedControl`), and lets no other pan begin, so that a slanted
  drag across moves the choice and not the sheet. A control does not lie in the scroll view under it, so each
  area's root view has the pans of the area's scrollers, in the sheet and in the app area (#1171).
  `s66-settings-in-our-panel.sh` checks it with the settings in our panel.

## The order it was built in

After #940:

1. Picking a version, and surfaces from overlap.
2. The segmented control: iOS's own for Mode, Font, Weight and the note date's Show and Space below, following only
   light and dark, and ours in the toolbar's headings and on the Mac and Linux. Until the gestures move, today's touch
   rules serve it, with the host's subclass above.
3. The components that have platform versions now, one at a time: the paste control, menus, dialogs, the day picker and
   the sheet.

More than one container at a time, and any container but the sheet, are not part of this work.

macOS's own segmented control is not planned.
