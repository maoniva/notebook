use host_contract::{HostEvent, HostTime, PointerEvent};
use interface_kit::{CalendarDay, DialogAnswer, FieldEnd, SidePanelsEdgePointer};
use notebook_editor::{NamedAction, Sidebar};
use notebook_info_sidebar::{InfoSidebarControl, NoteActionsItem};
use notebook_model::NoteId;
use notebook_notes_sidebar::{NoteRowPress, NotesSidebarButton, NotesSidebarMenuItem};
use notebook_settings_pane::SettingsPaneAction;
use notebook_toolbar::SpellingMenuItem;

use crate::shell::{ContextMenuItem, ControlUsedByKey};

#[derive(Clone, Debug)]
pub(super) enum AppNews {
    Event(Box<HostEvent>),
    ActionOffTheNotebookView(NamedAction),
    NotesSidebarButtonPressed(NotesSidebarButton),
    SidebarButtonPressed(Sidebar),
    SidebarEdgePointer(SidePanelsEdgePointer),
    DesktopSidebarTookPointer,
    ControlUsedByKey(ControlUsedByKey),
    NewNoteControlPressed,
    NoteRowPressed(NoteRowPress),
    NoteListDragBegun,
    NotesSidebarMenuChose(NotesSidebarMenuItem),
    NotesSidebarMenuClosed,
    NotesSidebarDialogAnswered(DialogAnswer),
    ContextMenuChose(ContextMenuItem),
    ContextMenuClosed,
    SpellingMenuChose(SpellingMenuItem),
    SpellingMenuClosed,
    SearchEdited(String),
    SearchFinished(FieldEnd),
    DatesPressed,
    InfoSidebarControlPressed(InfoSidebarControl),
    NoteActionsPressed(NoteId),
    NoteActionChose(NoteActionsItem),
    NoteActionsClosed,
    WrittenDateCancelled,
    WrittenDaySet(CalendarDay),
    NoteActionsDialogAnswered(DialogAnswer),
    ToolbarControlPressed(&'static str),
    EditMenuAsked,
    AnyPointer(PointerEvent, HostTime),
    StripPanStarted(HostTime),
    StripSettled(usize, HostTime),
    SettingsPane(SettingsPaneAction),
}

impl From<SettingsPaneAction> for AppNews {
    fn from(action: SettingsPaneAction) -> Self {
        Self::SettingsPane(action)
    }
}
