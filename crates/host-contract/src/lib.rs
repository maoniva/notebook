//! The types and traits that pass between the app and a host.
//!
//! The host calls the app with events, asks it the few questions that need an answer at once, and takes the
//! requests the app queued after every call. `docs/design/host-contract.md` gives the rules both sides keep.

mod app;
mod clipboard_content;
mod emoji_font;
mod event;
mod gesture_values;
mod held_row;
mod input;
mod menu_bar;
mod platform_alert;
mod platform_day_picker;
mod platform_menu;
mod request;
mod scroller;
mod sheet;
mod state;
mod system_font;
mod text_input;
mod text_to_look_up;
mod thread_waker;
mod time_zone_offsets;
mod utf16;
mod window_place;

pub use app::{App, ContestOfFinger, EventOutcome, Frame, FrameRequest, HitKind};
pub use clipboard_content::{ClipboardContent, ClipboardRepresentation, PLAIN_TEXT_FORMAT};
pub use drawing::{
    ClippedPlace, LaidPlatformView, PasteControlColours, PlatformView, PlatformViewSlot,
    RoundedClip, SegmentedControlContent, SlotKey,
};
pub use emoji_font::{EmojiFont, EmojiFontSizing};
pub use event::{HostEvent, HostEventKind, HostTime, Lifecycle, ScrollerMotion};
pub use gesture_values::{GestureValues, PointerGestureValues};
pub use held_row::{HeldRow, HeldRowId};
pub use input::{
    Key, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey, PointerButton, PointerEvent,
    PointerId, PointerPhase, ScrollDelta, ScrollEvent, ScrollPhase, TextCommand, can_be_typed,
};
pub use menu_bar::{
    MenuBar, MenuBarEntry, MenuBarItem, MenuBarItemEnabled, MenuBarKey, MenuBarMenu,
};
pub use platform_alert::{
    AlertAnswer, AlertButton, AlertButtonKind, AlertField, AlertFieldCheck, PlatformAlert,
};
pub use platform_day_picker::{DaysSinceEpoch, PlatformDayPicker};
pub use platform_menu::{
    MenuAnchor, MenuPicture, PlatformMenu, PlatformMenuButton, PlatformMenuEntry, PlatformMenuItem,
};
pub use request::{
    AppearanceAsked, Capitalize, CorrectedWords, Haptic, HostRequest, InputChanges,
    InputContentType, PlatformReplacement, PointerShape, RequestId, ReturnKey, Secret, SecretBytes,
    SecretStore, ServiceFailure, ServiceRequest, ServiceResult, TextInputRequest,
    WindowGrowthMotion,
};
pub use scroller::{ScrollAxis, ScrollBar, Scroller, ScrollerMove, ScrollerName};
pub use sheet::{SheetArea, SheetFrame, Sheets};
pub use state::{
    Alerts, AppArea, Appearance, CoveredTop, DayPickers, EditMenu, Haptics, HeldRows,
    HostAbilities, HostPlatform, HostState, KeyConventions, Menus, PasteControl, PointerKind,
    Preferences, Scrolling, Secrets, SegmentedControls, SpellChecker, TextLookUp, WindowGrowth,
};
pub use system_font::SystemFontFiles;
pub use text_input::{
    ComposingClause, Composition, InputOffset, InputRange, InputSelection, RangeRect,
    TextDirection, TextInputDocument, TextUnit, WritingDirection,
};
pub use text_to_look_up::TextToLookUp;
pub use thread_waker::ThreadWaker;
pub use time_zone_offsets::{TimeZoneOffsetChange, TimeZoneOffsets};
pub use utf16::{input_offset_from_utf16, utf16_from_input_offset};
pub use window_place::{ScreenPosition, WindowPlace};
