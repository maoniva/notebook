//! The controls: layout, hit testing, focus, animation, and the display lists that draw them; and the view tree that
//! replaces them.
//!
//! The view tree is built from [`View`]s, made by builders such as [`column`], [`row`], [`text`], [`button`] and
//! [`component`], laid out by a [`Style`], and drawn from reactive values. A [`Leaf`] measures and draws itself. A
//! [`KitApp`] mounts the tree, lays it out, routes events and draws each frame, timing its parts behind the feature
//! `part-timing` (`docs/architecture.md`, rule 29).
//!
//! A [`Button`] is a control, square with letters or a [`Picture`], wide with a word, or one segment of a segmented
//! control, which can be shown on and can be disabled. A [`Row`] lays controls and dividers out side by side on a
//! rounded bar of glass, says which control a point hits, follows the pointer to hover, hold and activate them,
//! scrolls sideways inside the bar when it is narrower than its controls, slides the raised fill of a segmented control
//! to a newly chosen segment, and draws them into a display list, faded part way when a [`Fade`] says so. A [`ScrollView`] is one region that scrolls along one axis, through the host's
//! scroller where the host has scrollers and with momentum of its own where it has none. [`side_panels`] lays a middle
//! part out between a sidebar on each side, moved by their groups' offsets: their [`SidePanelsPlace`] opens and closes
//! them on a [`SpringValue`] and asks the host for a wider window when there is no room, and the view drags them wider
//! and narrower by their inner edges. [`panes`] lays panes side by side, moved only by their
//! group offset: a finger pans between them, they settle on one, and their [`PanesPlace`] shows the one asked for. A [`list`] shows rows of one
//! height in a column that scrolls, sets up only the rows in view, marks one and reveals a row over an [`Eased`] scroll. A [`HeaderButtonDrawing`] is
//! a button with a picture and no bar, as a sidebar's header holds, as a view draws it. A [`Calendar`] shows a month to choose a day from, and a
//! [`CalendarPanel`] holds one with Cancel and Set beside the control it opened from. Every size, colour and timing comes from its [`Theme`], whose
//! [`ControlSizes`] depend on the pointer. Each control says what it is and what it is called, as a
//! [`ControlDescription`] with a [`Role`] and a label, which a script finds it by and a screen reader could read.

mod animation;
mod bar_button_content;
mod bar_coming;
mod bar_items;
mod bar_motion;
mod bar_segments;
mod bar_views;
mod button;
mod calendar;
mod calendar_panel;
mod centring;
mod describing;
mod dialog;
mod eased;
mod easing;
mod fade;
mod header_button;
mod keyboard_focus;
mod menu;
mod nearest_control;
mod one_line;
mod outline;
mod panes;
mod picture;
mod plus;
mod row;
mod scroll_view;
mod side_panels;
mod spring_value;
mod text_field;
mod theme;
mod view_tree;

pub use animation::{
    Animated, CoastTimes, DragAxis, DragRelease, Goal, Motion, SettleTimes, animated,
    current_event_time,
};
pub use bar_button_content::{BarButtonContent, ButtonShape, Letters};
pub use bar_coming::{BarComing, bar_coming, bar_group_numbers, bar_look};
pub use bar_items::{BarItemSized, BarItems, bar_items_by_key, bar_size};
pub use bar_motion::{BarAppearance, BarLook, BarMotion, GrowTimes, Spring};
pub use bar_segments::{BarSegment, bar_segmented_control};
pub use bar_views::{BarScroll, bar, bar_button, bar_divider, scrolled_bar};
pub use button::Button;
pub use calendar::{
    Calendar, CalendarContent, CalendarDay, CalendarResponse, CalendarWords, Weekday,
};
pub use calendar_panel::{
    CalendarEvents, CalendarPanel, CalendarPanelOpening, CalendarPanelResponse, CalendarShown,
    calendar,
};
pub use describing::{
    CONTROL_STATES, ControlDescription, ControlDescriptions, ControlId, ControlState,
    ControlStates, DescribesControls, PlaceInSet, Role,
};
pub use dialog::{
    Dialog, DialogAnswer, DialogBody, DialogButton, DialogButtonKind, DialogContent, DialogEvents,
    DialogResponse, dialog, dialog_checking,
};
pub use eased::{Ease, Eased};
pub use easing::Easing;
pub use fade::{Fade, FadeTimes};
pub use header_button::{HeaderButtonDrawing, HeaderButtonLook, ShownHeaderButton};
pub use keyboard_focus::{FocusCause, KeyboardFocus, opens_menu, presses_button};
pub use menu::{
    Menu, MenuContent, MenuEvents, MenuFrom, MenuItem, MenuItemKey, MenuOpened, MenuOpening,
    MenuResponse, MenuShown, menu,
};
pub use one_line::cut_to_width;
pub use outline::rounded_path;
pub use panes::{Pane, PanePlace, PanesPlace, PanesRoom, panes, panes_place};
pub use picture::{PICTURE_GRID, Picture, PictureStep};
pub use row::{ControlLook, PlacedRow, PointerLook, Row, RowItem, RowResponse, bar_row};
pub use scroll_view::{
    FINGER_DRAG_DISTANCE, ScrollPlace, ScrollResponse, ScrollView, is_host_scroller_move,
};
pub use side_panels::{
    OpenSidebars, SidePanelsEdgePointer, SidePanelsMoment, SidePanelsPlace, SidePanelsRoom,
    SidePanelsSizes, SidePanelsStart, SidePanelsSwipe, SidebarButtonDrawing, SidebarPanelDrawing,
    SidebarPlace, SidebarPlaces, SidebarSide, SidebarWidthRange, SidebarWidths, side_panels,
    side_panels_place,
};
pub use spring_value::{SpringTimes, SpringValue};
pub use text_field::{
    FieldClipboard, FieldEnd, FieldHost, TextField, TextFieldEvents, TextFieldLook,
    TextFieldResponse, TextFieldShape, text_field, text_field_following,
};
pub use theme::{ControlSizes, Theme};
pub use view_tree::{
    Alignment, Children, Direction, DrawContext, FocusRequest, FocusRequestWithRaise, FocusSeen,
    GroupNumbers, KitApp, KitParts, LayerKind, Leaf, LeafContext, LeafSharedState, Length,
    ListLook, ListRooms, ListRow, ListRowLines, ListRowLook, ListRows, PasteControlLook, Placing,
    Property, RowAction, RowActionShows, RowGlide, RowReveal, RowSwipe, ScrollViewOptions,
    StillViews, Store, StoreParts, Style, TextLook, View, ViewsSeen, animation, animation_with,
    button, column, component, cut_text, draw_list_row_action, leaf, list, list_row_action_places,
    paste_control_slot, row, scroll_view, shown_when, store, text, views_by_key, with_kit_fonts,
};
