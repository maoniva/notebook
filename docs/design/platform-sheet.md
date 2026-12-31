# The app's own views in a platform sheet

How the app shows views of its own in a sheet of the platform's (ADR 0024): what the host contract gains, what a host
does, and what the kit offers the app. It rests on the prototype of `docs/research/ios-native-sheet.md`. Only iOS
sheets are built; another container, such as a popover on the Mac, can follow on the same design.

A **platform sheet** is a container the platform draws and moves over the app area, such as iOS's
`UISheetPresentationController`. The panel of the kit that rises as a sheet (`docs/design/components.md`, "The panel")
is no platform sheet: the kit draws and moves that one.

## The sheet area

The host contract has two areas: the **app area**, as before, and the **sheet area**, the inside of the platform sheet
while one shows.

- **Both lie in one plane.** The sheet area's top left corner is `SheetArea::CORNER`, 0 8192: below every app area,
  and further below than a finger dragged out of either can reach. A point, a rectangle or a region in the sheet area
  is given there. So everything of the contract that names a place works in the sheet with no field that says which
  area is meant: pointers, scrolling input, scrollers, `hit_kind`, the text input document's rectangles and the
  descriptions of controls. A host takes `CORNER` off what the app gives it for the sheet and adds it to what it
  sends. The numbers are small enough that an `f32` holds a place there to a thousandth of a pixel.
- **The size** is the host's to say, in `HostState::sheet`: `None` while no sheet shows, else `SheetArea { size,
  covered }`. The app asks for a height, and the platform may give more: iOS adds the home indicator's 34 points, and
  grows the sheet while the keyboard is up. The scale is the app area's.
- **The safe area** is `SheetArea::covered`, how far in from each edge the platform covers the sheet area or makes it
  unsafe. An on-screen keyboard raised for text in the sheet counts at the foot, and one raised for text in the app
  area does not, though it may lie over the sheet.
- **The platform draws the background**, and the app draws only its words and controls over it (#973). So on iOS 26 the
  notebook shows through the sheet's own glass, and an app's paper would hide it.

Weighed and set aside:

- **An area named on every event, scroller and rectangle.** Each use of a point would have to say which area it means,
  in the contract, the kit and the scripts, and one that forgot would press the notebook instead.
- **A second `App` for the sheet**, as the prototype had. The sheet's views read the same values as the notebook, and
  the focus, the text input and the frame would each have two owners.

## Asking, closing and dismissing

```
HostAbilities::sheets: Sheets                 // NotShown, Shown
HostRequest::ShowSheet { height: f32 }        // the height the app wants inside, without what the platform adds
HostRequest::CloseSheet
HostEventKind::SheetDismissed
HostState::sheet: Option<SheetArea>
SheetArea { size: Size, covered: Insets }     // CORNER, place(), in_app_area_coordinates(),
                                              // from_app_area_coordinates(), is_place_of()
Frame::sheet: Option<SheetFrame>
SheetFrame { size: Size, display_list: DisplayList }
```

- `ShowSheet` is sent only to a host whose `sheets` is `Shown`. The host makes the sheet and reports its area with a
  `StateChanged`, before the sheet is seen, so that its first frame is drawn when it rises. There is one sheet at a
  time. `ShowSheet` again while it shows asks for another height.
- `CloseSheet` closes it. The host reports a state without the sheet at once, and lets the platform move the sheet
  away with the picture it has. No `SheetDismissed` follows.
- **The person dismisses it** by dragging it down. Once it is gone, and not while the drag may still let it go back,
  the host reports a state without the sheet and then sends `SheetDismissed`. On iOS that is
  `presentationControllerDidDismiss`; `WillDismiss` may be taken back. A sheet the platform closes for a reason of its
  own counts as dismissed, and so does one it could not show, for which no state comes first.
- A host without sheets reports `NotShown` and `None`, and nothing else of it changes. What the app shows there
  instead is the app's choice. The kit's `sheet` shows its panel (`docs/design/native-views.md`).

## Drawing

- **The frame holds both areas.** `draw_frame` gives one `Frame`, whose `sheet` is a display list of the whole sheet
  area, in coordinates of its own with 0 0 at the sheet's top left corner, so that nothing is drawn far from its
  origin. It is there only while `HostState::sheet` is, for the size reported there. A frame with none while a sheet
  shows leaves the sheet the picture it has: before its views are set up, and for a frame drawn last that the app
  hands out again (`KitParts::keeps_last_frame`) whose sheet had another size.
- **A platform view slot** lies in the display list of the area its view lies in, so each area can have a paste control,
  and the selection views' slot is in the sheet's list while a field of the sheet has the text input. In the sheet it
  is in that list's own coordinates. A frame with no sheet leaves the sheet its slots with its picture.
- The host draws it onto a see-through main surface inside the sheet, with upper ones as in the app area, and presents
  them in the commit that presents the app area's. So there is at most one presented frame in each commit, as without a
  sheet. A sheet whose display list did not change is not drawn again, so scrolling the notebook behind the sheet draws
  no sheet.
- **The app draws nothing while the platform moves the sheet.** The host sends no event for such a move, and a layout
  pass that finds the sheet area as it was asks for no frame. When the size changes, as when the keyboard comes, the
  state changes and a frame is drawn.

## Fingers

- **Pointer events** in the sheet are the app's, as in the app area, at places moved by `CORNER`. A finger that went
  down in the sheet keeps sending places from there wherever it goes.
- **`hit_kind`** answers for both areas. The host asks it before a gesture of the platform's begins.
- **Scrollers** whose region lies in the sheet area lie over the sheet's own view, each a child scroll view of the
  platform's. The sheet has no scroller of its own. Scrollers of one area never nest in one of the other, since their
  regions cannot.
- **The platform's drag of the sheet** takes a finger that goes down in it, but not one that has gone across first:
  from the moment a finger goes mostly sideways until it lifts, it is the app's. Otherwise a slider dragged across and
  then down closes the sheet.
- What a tap on the app area does while the sheet shows is the app's to say. The host passes it on.

## Text input and descriptions

- The app has one text input document at a time, wherever its field lies. Its rectangles lie in the sheet area when
  the field does, and the host answers the platform from the view the field lies in. The platform's keyboard then
  belongs to the sheet: the host reports it in `SheetArea::covered` and not in `AppArea::keyboard`, and the app area
  does not follow it.
- The descriptions of the sheet's controls come with the app's others, inside the control that opened the sheet, at
  places in the sheet area. A host that publishes them gives those whose place lies there to the sheet's view.

## The kit's side

A screen uses `view.sheet(shown, props, Sheet { … })`, which picks this sheet or the kit's panel
(`docs/design/native-views.md`, "Where the platform has no lookalike"). In this one its title and body scroll under a
tick that closes it (`sheet/in_platform_sheet.rs`). It opens as `platform_sheet` does:

`view.platform_sheet(shown, name, props, PlatformSheet { set_up, height, page_behind, close })` sets up a component in
the sheet while `shown` is true, as `overlay_of_views` does over the app area. It is an overlay of views in every way
but these:

- It is laid out in the sheet area, is set up once the host has reported one, and is drawn into `Frame::sheet`.
- The kit asks for the sheet when the value turns true and closes it when the value turns false. An overlay the
  sheet's own views open lies in the sheet area too.
- `SheetDismissed` sends the closing action. So does Escape. A press on the app area does not: the notebook behind can
  be scrolled while the sheet shows.
- `page_behind` says what the person can do there. With `PageBehindSheet::InReach` a press reaches what lies there as
  without the sheet. With `OnlyScrolls`, as the settings pane has it, a press on the app area reaches no view and moves
  no focus, the root is not told of it, and `hit_kind` answers `ControlLettingPans` everywhere there, so the host starts
  no text gesture and its scrollers pan. A pointer that went down before the sheet opened still finishes what it began.
- It goes at once when its value turns false, since the platform moves the sheet away with its last picture.
- When the sheet's size or what covers it changes while a field in it has the focus, the kit scrolls the sheet until the
  whole field shows above the covered foot. It moves nothing of the page behind, also when the page's field has the
  focus.
- A scroller that reaches under the covered foot scrolls on by as much as is covered, so that the end of its content can
  come above the home indicator or the keyboard. Its extent, as told to the host, holds that much more. One inside
  another is given only what lies under the covered foot where the outer one has it, so its extent changes as the outer
  one scrolls.
- Once the sheet is gone, closed or dismissed, the text input goes back to the field that had it, as after any overlay.
- On a host whose `sheets` is `NotShown` it shows nothing.
- One is shown at a time: the first in tree order whose value is true.

## On iOS

- `host-ios` presents a `UIViewController` in `UIKit`'s sheet, with one detent of the height asked, at which nothing
  behind it dims (`platform_sheet.rs`). Its view passes every finger to the app and, at each of its layouts, tells the
  size and the safe area (`platform_sheet/sheet_view.rs`).
- The layer in it is drawn by the app area's renderer, in the same layout pass and commit (`frame_drawing.rs`). Of the
  two, only the one whose display list changed is drawn.
- `UIKit` presents no sheet while the last one leaves, so one asked for then waits for it (`SheetPresence`).
- An app that closes a sheet and asks for one again before the host's layout pass keeps the sheet it had, and is told
  its area again (`ScrollerHost`). The change handed over says that a close came first (`SheetChange::Show`).
- A dismissal the host is too busy to tell is told before the next layout pass, and another height the app asked for
  before that is dropped with the sheet. The end of a sheet the app closed itself is not told, though the person was
  dragging it away (`SheetPresence`).
- A sheet asked for after a close is presented when the one closed is gone or leaving. One that still shows is kept, and
  if the person's dismissal of it comes only after the change was handed over, the app is told `SheetDismissed` and no
  other follows. A close drops the untold dismissal of the sheet it closes, also when it and the next request are handed
  over as one change; the app is then told the old sheet is gone as the next is presented. A dismissal told before the
  close is handed over tells the app only that the sheet is gone, with no `SheetDismissed`, and keeps the request
  (`ScrollerHost::dismiss_sheet`).
- A sheet the host is too busy to present waits for the next layout pass, unless the app closes it first
  (`SheetPresence`). So does one asked for while a menu, an alert or the day picker is still opening or closing. A sheet
  `UIKit` refuses all the same is told to the app as dismissed.
- A scroller in the sheet area gets a child scroll view inside the sheet's view (`ChildScrollViews`), never the window's
  first scroll view. It hands its touches to the sheet's view, so the sheet's fingers are followed in one place. `UIKit`
  finds it there and hands a finger that goes down from its top over to the sheet's drag. The app has no part in that.
- `SheetView` holds a text input view of its own, a `TextInputView` as in the notebook's scroll view, over the sheet's
  drawing and under its scroll views. One of the two answers `UIKit` at a time: the sheet's while the text input
  document's field lies in the sheet area, as `ScrollerHost` finds when the app starts text input
  (`text_input_lies_in_sheet`), and the notebook's otherwise (`TextInputAnswering`). The other knows no text.
- The notebook's view scrolls with the notebook, so the places in it are moved by the notebook's scroller. The sheet's
  lies still, so they are moved by `CORNER` alone (`TextInputPlace::view_offset`): as a scroller of the sheet scrolls
  the field, the kit tells of its new place and the caret is drawn there.
- The keyboard goes with the text input from one view to the other, so typing goes on in the notebook after the sheet
  closes. `UIKit` may take the keyboard from the sheet's view as the person drags the sheet away. The app is not told
  that text input ended then, and the notebook's view takes the keyboard once the app has the text input back there. If
  the person lets the sheet go back and the keyboard stays away, the app is told that text input ended after all.
  When `UIKit` gives no way to follow the drag to its end, the sheet counts as going away.
- The sheet's text input view takes only the fingers that go down on text, as the app's `hit_kind` says, and its scroll
  views leave it those. It passes them to the app and to the platform's text gestures, and tells `SheetFingers` of them,
  so that `SheetView`, which `UIKit` hands them on to, does not pass them to the app again. No scroller's pan begins on
  text there, as in the app area.
- The keyboard belongs to the area where text input last started. `ScrollerHost` is given both what it covers of the
  app area (`set_keyboard`) and what it covers of the sheet (`set_sheet_under_keyboard`), and tells the app of the one
  it belongs to. It asks again once the text input may have gone from one area to the other
  (`tell_of_keyboard_where_text_input_started`), so a keyboard still up after the sheet closed is told over the app area
  when the notebook has the text input, and not before.
- `SheetView` reads what the keyboard covers of it from the keyboard's layout guide in its own view
  (`KeyboardGuideView`), as the root view does for the app area, at each of its layouts and at each screen refresh while
  the keyboard moves. So the scroll by which the kit keeps the field in view goes along with the keyboard. As the sheet
  grows, shrinks or springs back from a drag, the guide shows its place against a sheet that is not yet, or no longer,
  as tall as its view. What is covered is then measured from the taller of the two (`height_covered_of_moving_view`),
  so a sheet that grows with no keyboard up counts nothing of what it grew by as covered, and one let go counts no more
  than the keyboard covers.
- `UIKit` makes the sheet taller by the keyboard's full height. A drag down with the keyboard up puts the keyboard away
  and leaves the sheet, and a second one closes it. While the finger drags, the kit scrolls nothing to its focus, since
  a scroller off its top would take the finger from the sheet's drag; it does so once the finger lets go. So the host
  tells how the scrollers move before it tells what covers the sheet (`ChildScrollViews::report_with_sheet`). The app is
  told that text input ended, the field keeps the focus, and the next tap on it asks for the keyboard again, also a tap
  beside its text, which the platform's text gestures leave to the app.
- From back to front, `SheetView` holds the main surface, then what every area has (`AreaViews`): the text input view
  that shows the platform's selection views, the sheet's scroll views, a view with the upper surfaces over the selection
  views, and each paste control and segmented control of the platform's with a view for the surfaces over it. So the
  sheet is drawn onto surfaces as the app area is (`LayerDrawing::draw_sheet`, `docs/design/native-views.md`,
  "Surfaces").
- A paste control lies where each slot of `SlotArea::Sheet` says (`ScrollerHost::views_in_place`). A press on it is
  `PlatformPasteControlPressed`, which a focused field of the kit's takes as Paste. A pan from it, either way, pastes
  nothing and scrolls nothing. Both text input views take from the platform's paste the formats the app last asked the
  clipboard for, and the sheet's starts with those of the notebook's.
- A finger on a selection handle, or on the loupe, keeps the sheet and its scrollers from panning (`SheetFingers`,
  `SheetView`).
- A handle or the keyboard's floating caret held at an edge scrolls the sheet's scroller that the field lies in, by the
  notebook's rules (`ScrollerHost::scroller_of_text_input_in_sheet`). That is the innermost one that scrolls up and down
  where the caret stood as text input started, and it stays that one while the field scrolls out of sight, such as under
  a header that stays in place. If none held the caret then, or that one has gone, it is the one that holds the caret
  when the host next asks. Its edges are its own, or those of what `SheetArea::covered` leaves of the sheet
  (`SeenSpan::of_sheet_scroller`).
- While the keyboard floats the caret, the caret in the text stays between those same edges, or in a field that no
  scroller scrolls, in what `SheetArea::covered` leaves of the sheet (`TextShown::in_sheet`). The floating caret is
  itself drawn where the keyboard's point is, also over the keyboard, as in the notebook.
- Beside a field in the sheet the host shows `UIKit`'s own edit menu by itself, whole but for bold, italic and
  underline, after a selection and after a tap on the caret. The app has no toolbar there, so the host sends no
  `EditMenuWanted`, which would otherwise go on to the notebook behind the sheet.
- The sheet's own pan begins only while no finger has gone across, or went down where the app keeps pans
  (`SheetFingers`), and never over a scroller that scrolls up and down, but on text. `UIKit` drags the sheet by that
  scroller's pan once its content is at its top, and asks the two pans in either order: the sheet's, asked first, took a
  short drag from settings that could still scroll (#973). A scroller that scrolls up and down leaves a control the
  finger that has gone across it, so a slider dragged across and then down scrolls nothing. On plain content the
  platform judges the finger's travel as the pan begins. A control keeps its finger from both pans only where no
  scroller lies under it: over one, a pan takes the finger and the app is told it was cancelled, as in a list of
  buttons.
- A menu of the platform's opened from the sheet opens from a button on the sheet's view, since the sheet lies over the
  app area's, and otherwise from one on the root view (`menu_button_place`, `MenuButton::place_on`).
- A finger that goes down on the app area and is dragged into the sheet scrolls the notebook on. `UIKit` has a pan on
  the window that would drag the sheet away with it, and the app area's views let none of the window's pans begin
  (`is_pan_of_the_window`).
- With the keyboard up over the sheet, `UIKit` dims what is behind it, whichever detent is named as the largest undimmed
  one, and a tap there would dismiss the sheet. While the sheet's field has the keyboard its delegate lets nothing
  dismiss it, so such a tap does nothing. A drag down puts the keyboard away first in any case, and the next closes the
  sheet. The notebook can't be scrolled meanwhile either, since `UIKit` keeps the fingers on what it dims.
- **The background** is `UIKit`'s: from iOS 26 on the glass it gives every sheet that is not at full height, which
  shows only while the sheet's view has no background colour and its layers are not opaque, and before that
  `systemBackgroundColor`, which `SheetView` sets and iOS 18.6 showed solid in the simulator, light and dark (#1202).
  The glass follows the appearance the app asked for and the person's Reduce Transparency by itself: with that on, the
  simulator (iOS 26.5) showed the settings pane's sheet solid in both appearances. `SheetView` goes by iOS's version
  alone, so a sheet at full height, or an app built with `UIDesignRequiresCompatibility`, would have no background.
  Neither happens today.
- On an iPhone held sideways the sheet keeps to the foot of the screen at its height, with the notebook above it
  (`prefersEdgeAttachedInCompactHeight`), in place of the whole screen.
- While a sheet shows, `UIKit` adds a gesture of its own to a finger on the app area. Only a gesture on the text input
  view, or on a view inside it, is one over the text (`TapWatch`), so that this one leaves the notebook its pan.
- `tools/ios-scenarios/s45-platform-sheet.sh` checks in the simulator that a button and a slider work in the
  sheet, that the notebook behind it scrolls, and that the sheet is dismissed, closed and opened again.
  `s46-scrolling-in-the-sheet.sh` checks its scrolling, bounce included, and what closes it.
  `s47-typing-in-the-sheet.sh` checks typing and composing in the sheet's field, the way back to the notebook, and the
  field after a drag put the keyboard away. `s48-keyboard-over-the-sheet.sh` checks that the app hears of the keyboard
  in the sheet area alone, that the field stays above it, that the notebook stays where it is and where the floating
  caret goes. `s49-selecting-in-the-sheet.sh` checks the double tap, the handles, scrolling at the edges, the edit menu
  and the paste control. `s52-settings-pane-in-the-sheet.sh` checks the settings pane in it.
  `s64-line-height-dragged-in-the-sheet.sh` counts the refreshes without a frame while a finger drags the line height
  there (`docs/speed-measurements.md`, "A slider dragged in the settings pane's sheet in the simulator").
  `s65-segmented-controls-in-the-settings.sh` checks iOS's own segmented controls in it. The settings in the kit's panel
  instead are checked by `s66-settings-in-our-panel.sh`.
  `s67-tab-in-the-settings.sh` checks a hardware keyboard's Tab, Shift+Tab and arrows in the sheet.

## On the test host

The test host reports the sheet at the width of the app area and the height asked, with nothing covered, as soon as it
is asked. A test dismisses it with `TestHost::dismiss_sheet`, or with a finger's pan down that no scroller under it
takes (`TestHost::pan_platform_finger`). `TestHost::set_keyboard_over_sheet` raises a keyboard over the sheet: it covers
the sheet's foot, may make the sheet taller, and is never told in `AppArea::keyboard`. It goes with the sheet. The test
host fails a test whose app asks for a sheet on a host without the ability, or draws a frame for a sheet that is not
there or has another size, or gives a slot in it for a view of the platform's the host does not have. The steps of
scripts are in `docs/design/scripts.md`, "The platform sheet".
