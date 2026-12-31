//! The view tree, which lays views out, routes events to them and draws them; the kit's app, which runs a tree; and the
//! kit's views, with the keyboard's focus, the animation and the theme they share.
//!
//! The view tree is built from [`View`]s, made by builders such as [`column`], [`row`], [`text`], [`button`] and
//! [`component`], laid out by a [`Style`], and drawn from reactive values. A [`Leaf`] measures and draws itself. A
//! [`KitApp`] mounts the tree, lays it out, routes events and draws each frame, timing its parts behind the feature
//! `part-timing` (`docs/architecture.md`, rule 29).
//!
//! A [`bar`] lays [`bar_button`]s, [`bar_divider`]s and [`bar_segmented_control`]s out side by side on a rounded bar of
//! glass, faded part way when its opacity says so, and a [`scrolled_bar`] scrolls them sideways inside the bar when it
//! is narrower than they are. A button shows letters, a word, a [`Picture`] or a plus, and can be shown on and can be
//! disabled, and a segmented control slides its raised fill to a newly chosen segment. A [`Fade`] says how opaque a
//! control fading in and out is. A [`KitScroller`] is no control: it turns scrolling into the motion of one region
//! along one axis, through the host's scroller where the host has scrollers and with momentum of its own where it has
//! none, for the [`scroll_view`] or the leaf that holds it. [`side_panels`] lays a middle part out between a sidebar on
//! each side, moved by their groups' offsets: their [`SidePanelsPlace`] opens and closes them on a [`SpringValue`] and
//! asks the host for a wider window when there is no room, and the view drags them wider and narrower by their inner
//! edges. [`panes`] lays panes side by side, moved only by their group offset: a finger pans between them, they settle
//! on one, and their [`PanesPlace`] shows the one asked for. A [`list`] shows rows of one height in a column that
//! scrolls, sets up only the rows in view, marks one and reveals a row over an [`Eased`] scroll. A
//! [`HeaderButtonDrawing`] is a button with a picture and no bar, as a sidebar's header holds, as a view draws it. A
//! [`day_picker`] lets a person choose a day, in the platform's own where it is wanted and the host shows one, and
//! elsewhere in a calendar of one month, with Cancel and Set, beside the control it opened from. A [`panel`] floats at
//! the top right of the app area, over the views it leaves in sight, or with a finger rises as a sheet over all of it
//! below what the platform covers at the top, and scrolls what its user lays on it. An [`adaptive`] component picks
//! between the platform's version of itself and the kit's own, as a [`segmented_control`] does. Every size, colour and
//! timing comes from its [`Theme`], whose [`ControlSizes`] depend on the pointer. Each control says what it is and what
//! it is called, as a [`ControlDescription`] with a [`Role`] and a label, which a script finds it by and a screen
//! reader could read.

mod adaptive;
mod animation;
mod bar_button_content;
mod bar_coming;
mod bar_drawing;
mod bar_items;
mod bar_motion;
mod bar_segments;
mod bar_views;
mod bottom_fade;
mod calendar;
mod calendar_panel;
mod centring;
mod continuous_corner;
mod day_picker;
mod describing;
mod dialog;
mod eased;
mod easing;
mod fade;
mod floating_control;
mod form;
mod gesture_values;
mod gestures;
mod header_band;
mod header_button;
mod host_follower;
mod keyboard_focus;
mod keys_among_choices;
mod kit_scroller;
mod menu;
mod menu_row;
mod nearest_control;
mod one_line;
mod outline;
mod over_everything;
mod panel;
mod panes;
mod paste_control;
mod picked_version;
mod picture;
mod platform_segmented_control;
mod plus;
mod room;
mod second_press;
mod segmented_control;
mod selection_handles;
mod sheet;
mod side_panels;
mod slider;
mod spring_value;
mod text_field;
mod theme;
mod themed_words;
mod view_tree;

pub use adaptive::{PlatformVersion, adaptive};
pub use animation::{
    Animated, CoastTimes, DragAxis, DragRelease, Goal, Motion, SettleSpring, animated,
    current_event_time,
};
pub use bar_button_content::{BarButtonContent, Letters};
pub use bar_coming::{BarComing, bar_coming, bar_group_numbers, bar_look};
pub use bar_drawing::{draw_floating_glass, draw_glass};
pub use bar_items::{BarItemSized, BarItems, bar_items_by_key, bar_size};
pub use bar_motion::{BarAppearance, BarLook, BarMotion, GrowTimes, Spring};
pub use bar_segments::{BarSegment, bar_segmented_control};
pub use bar_views::{BarScroll, bar, bar_button, bar_divider, scrolled_bar};
pub use bottom_fade::{BottomFade, bottom_fade};
pub use calendar::{CalendarContent, CalendarDay, CalendarWords, Weekday};
pub use continuous_corner::continuous_corner_path;
pub use day_picker::{
    DAY_PICKER_VERSIONS, DayPickerEvents, DayPickerShown, day_picker, day_picker_wanting,
};
pub use describing::{
    CONTROL_STATES, ControlDescription, ControlDescriptions, ControlId, ControlState,
    ControlStates, DescribedControls, DescribesControls, PlaceInSet, Role, ValueSteps,
};
pub use dialog::{
    DIALOG_VERSIONS, DialogAnswer, DialogBody, DialogButton, DialogButtonKind, DialogContent,
    DialogEvents, dialog, dialog_checking, dialog_checking_wanting, dialog_wanting,
};
pub use eased::{Ease, Eased};
pub use easing::Easing;
pub use fade::{Fade, FadeTimes};
pub use floating_control::{FloatingControlDrawing, FloatingControlSizes};
pub use form::{
    FormWordsKind, form, form_button, form_group, form_lines, form_row, form_row_across, form_words,
};
pub use gesture_values::GestureValuesInEffect;
pub use gestures::{
    DragDirection, Gesture, GestureDrag, GesturePhase, GesturePinch, Recognizer, RecognizerAnswer,
    SecondFinger, Touch, TouchOutcome, TouchPhase,
};
pub use header_band::header_band;
pub use header_button::{HeaderButtonDrawing, HeaderButtonLook, ShownHeaderButton};
pub use keyboard_focus::{FocusCause, opens_menu, presses_button};
pub use keys_among_choices::{KeyAmongChoices, MoveAmongChoices};
pub use kit_scroller::{
    FINGER_DRAG_DISTANCE, KitScroller, KitScrollerPlace, KitScrollerResponse, is_host_scroller_move,
};
pub use menu::{
    MENU_VERSIONS, MenuButton, MenuContent, MenuEvents, MenuFrom, MenuItem, MenuItemKey,
    MenuOpenedBy, MenuShown, menu, menu_wanting,
};
pub use menu_row::{MenuRowValue, menu_row};
pub use one_line::{cut_to_width, width_of};
pub use outline::rounded_path;
pub use panel::{PanelContent, panel};
pub use panes::{Pane, PanePlace, PanesPlace, PanesRoom, panes, panes_place};
pub use paste_control::{PASTE_CONTROL_VERSIONS, paste_control_version_on};
pub use picked_version::{Version, VersionOnEachPlatform};
pub use picture::{PICTURE_GRID, Picture, PictureStep};
pub use room::uncovered_room;
pub use second_press::PointerAt;
pub use segmented_control::{
    FormSegment, SEGMENTED_CONTROL_VERSIONS, segmented_control, segmented_control_wanting,
};
pub use selection_handles::selection_handle_lies_at;
pub use sheet::{SHEET_VERSIONS, Sheet, sheet_version_on};
pub use side_panels::{
    OpenSidebars, SidePanelsEdgePointer, SidePanelsMoment, SidePanelsPlace, SidePanelsRoom,
    SidePanelsSizes, SidePanelsStart, SidePanelsSwipe, SidebarButtonDrawing, SidebarPlace,
    SidebarPlaces, SidebarSide, SidebarWidthRange, SidebarWidths, side_panels, side_panels_place,
};
pub use slider::{SliderAmounts, SliderChange, SliderEvents, slider};
pub use spring_value::{SpringTimes, SpringValue};
pub use text_field::{
    FieldEnd, FollowedTextWithProblem, TextFieldEvents, TextFieldLook, TextFieldShape, text_field,
    text_field_following, text_field_following_marked, text_field_marked,
};
pub use theme::{ControlSizes, Theme};
pub use view_tree::{
    Alignment, Children, Direction, DrawContext, FingerRestForMenu, FocusRequest,
    FocusRequestWithRaise, FocusSeen, GroupNumbers, KitApp, KitParts, LayerKind, Leaf, LeafContext,
    LeafSharedState, Length, ListLook, ListRooms, ListRow, ListRowLines, ListRowLook, ListRows,
    OverlayOfViews, PageBehindSheet, PasteControlLook, Placing, PlatformSheet, Property,
    RevealPace, RowAction, RowGlide, RowReveal, RowSwipe, ScrollViewOptions, StillViews, Store,
    StoreParts, Style, TextInputUnderOverlay, TextLook, View, ViewsSeen, animation, animation_with,
    button, column, component, cut_text, draw_labels_in_system_font, draw_list_row_action, leaf,
    list, list_row_action_places, row, scroll_view, shown_when, store, text, views_by_key,
    with_kit_fonts,
};
