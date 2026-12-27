use notebook_model::{BlockId, NoteOrder, NotebookId};

use super::{
    ChromeShowing, Composition, DatesRead, InterfaceModel, NoteListShows, OpenSidebars,
    PlatformSelectionDrag, SearchMode, SelectionShowing, SettingsPaneShowing, SidebarArrangement,
    ToolbarShowing, TypingFormat,
};
use crate::caret_movement::SelectionWithCaretGoal;

impl InterfaceModel {
    /// Every field of the model, read at once.
    #[must_use]
    pub const fn fields(&self) -> InterfaceFields<'_> {
        let Self {
            selection,
            selection_showing,
            typing_format,
            composition,
            toolbar,
            dragged_list_item,
            platform_selection_drag,
            keyboard_caret_float,
            window_focused,
            open_sidebars,
            current_notebook,
            notebook_view_focused,
            sidebar_arrangement,
            dates_read,
            note_order,
            note_list_shows,
            chrome,
            search_mode,
            search_text,
            settings_pane,
            custom_note_date_format,
        } = self;
        InterfaceFields {
            selection,
            selection_showing,
            typing_format,
            composition,
            toolbar,
            dragged_list_item,
            platform_selection_drag,
            keyboard_caret_float,
            window_focused,
            open_sidebars,
            current_notebook,
            notebook_view_focused,
            sidebar_arrangement,
            dates_read,
            note_order,
            note_list_shows,
            chrome,
            search_mode,
            search_text,
            settings_pane,
            custom_note_date_format,
        }
    }
}

/// Every field of the interface model, read at once.
///
/// Code that copies each field elsewhere, such as the stamping of the model's reactive values, names every one, and
/// fails to build when the model gains a field.
#[derive(Clone, Copy, Debug)]
pub struct InterfaceFields<'a> {
    /// The selection, with its caret goal.
    pub selection: &'a Option<SelectionWithCaretGoal>,
    /// Whether the selection has ended with the platform's text input, which leaves a caret that is not drawn.
    pub selection_showing: &'a SelectionShowing,
    /// The formats a format action at a caret set for the next typed character.
    pub typing_format: &'a Option<TypingFormat>,
    /// An input method's composing text.
    pub composition: &'a Option<Composition>,
    /// Whether the toolbar shows while the settings pane is closed.
    pub toolbar: &'a ToolbarShowing,
    /// The list item a list drag lifted.
    pub dragged_list_item: &'a Option<BlockId>,
    /// The platform's drag of the selection, while it lasts.
    pub platform_selection_drag: &'a Option<PlatformSelectionDrag>,
    /// Whether the keyboard floats the caret.
    pub keyboard_caret_float: &'a bool,
    /// Whether the window has the keyboard's focus.
    pub window_focused: &'a bool,
    /// Which sidebars are open.
    pub open_sidebars: &'a OpenSidebars,
    /// The notebook shown.
    pub current_notebook: &'a Option<NotebookId>,
    /// Whether the notebook view has the keyboard's focus.
    pub notebook_view_focused: &'a bool,
    /// How the sidebars are arranged.
    pub sidebar_arrangement: &'a SidebarArrangement,
    /// How the info sidebar's dates read.
    pub dates_read: &'a DatesRead,
    /// The order of the note list.
    pub note_order: &'a NoteOrder,
    /// What the note list shows.
    pub note_list_shows: &'a NoteListShows,
    /// How the chrome shows.
    pub chrome: &'a ChromeShowing,
    /// Whether search mode is on.
    pub search_mode: &'a SearchMode,
    /// What the note list is searched for.
    pub search_text: &'a String,
    /// Whether the settings pane is open.
    pub settings_pane: &'a SettingsPaneShowing,
    /// The text in the settings pane's field for a custom format of the note date, as
    /// [`InterfaceModel::custom_note_date_format`] gives it.
    pub custom_note_date_format: &'a Option<String>,
}
