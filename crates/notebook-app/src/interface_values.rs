//! One reactive value per field of the interface model, made in the root's scope and stamped by hand after each
//! action (`docs/design/interface-model.md`, "The model's reactive values").
//!
//! Both functions read the model through [`InterfaceModel::fields`] and name every field, so a field left out fails
//! the build. The file builds on its own, against `notebook-editor`, `notebook-model` and `reactive-values`, which
//! is how a test shows that.

use notebook_editor::{
    ChromeShowing, Composition, DatesRead, InterfaceFields, InterfaceModel, NoteListShows,
    OpenSidebars, PlatformSelectionDrag, SelectionWithCaretGoal, SidebarArrangement, TextSizeSteps,
    ToolbarShowing, TypingFormat,
};
use notebook_model::{BlockId, NoteOrder, NotebookId};
use reactive_values::Reactive;

/// The interface model's reactive values, one per field, each named after its field.
#[derive(Clone, Copy, Debug)]
pub struct InterfaceValues {
    /// The model's `selection`.
    pub selection: Reactive<Option<SelectionWithCaretGoal>>,
    /// The model's `typing_format`.
    pub typing_format: Reactive<Option<TypingFormat>>,
    /// The model's `composition`.
    pub composition: Reactive<Option<Composition>>,
    /// The model's `toolbar`.
    pub toolbar: Reactive<ToolbarShowing>,
    /// The model's `dragged_list_item`.
    pub dragged_list_item: Reactive<Option<BlockId>>,
    /// The model's `platform_selection_drag`.
    pub platform_selection_drag: Reactive<Option<PlatformSelectionDrag>>,
    /// The model's `keyboard_caret_float`.
    pub keyboard_caret_float: Reactive<bool>,
    /// The model's `text_size`.
    pub text_size: Reactive<u16>,
    /// The model's `text_size_steps`.
    pub text_size_steps: Reactive<TextSizeSteps>,
    /// The model's `window_focused`.
    pub window_focused: Reactive<bool>,
    /// The model's `open_sidebars`.
    pub open_sidebars: Reactive<OpenSidebars>,
    /// The model's `current_notebook`.
    pub current_notebook: Reactive<Option<NotebookId>>,
    /// The model's `notebook_view_focused`.
    pub notebook_view_focused: Reactive<bool>,
    /// The model's `sidebar_arrangement`.
    pub sidebar_arrangement: Reactive<SidebarArrangement>,
    /// The model's `dates_read`.
    pub dates_read: Reactive<DatesRead>,
    /// The model's `note_order`.
    pub note_order: Reactive<NoteOrder>,
    /// The model's `note_list_shows`.
    pub note_list_shows: Reactive<NoteListShows>,
    /// The model's `chrome`.
    pub chrome: Reactive<ChromeShowing>,
    /// The model's `search_text`.
    pub search_text: Reactive<String>,
}

/// The reactive values of `model`, made in the current scope.
#[must_use]
pub fn make_interface_values(model: &InterfaceModel) -> InterfaceValues {
    let InterfaceFields {
            selection,
            typing_format,
            composition,
            toolbar,
            dragged_list_item,
            platform_selection_drag,
            keyboard_caret_float,
            text_size,
            text_size_steps,
            window_focused,
            open_sidebars,
            current_notebook,
            notebook_view_focused,
            sidebar_arrangement,
            dates_read,
            note_order,
            note_list_shows,
            chrome,
            search_text,
    } = model.fields();
    InterfaceValues {
        selection: Reactive::new("selection", selection.clone()),
        typing_format: Reactive::new("typing format", typing_format.clone()),
        composition: Reactive::new("composition", composition.clone()),
        toolbar: Reactive::new("toolbar", toolbar.clone()),
        dragged_list_item: Reactive::new("dragged list item", dragged_list_item.clone()),
        platform_selection_drag: Reactive::new("platform selection drag", platform_selection_drag.clone()),
        keyboard_caret_float: Reactive::new("keyboard caret float", keyboard_caret_float.clone()),
        text_size: Reactive::new("text size", text_size.clone()),
        text_size_steps: Reactive::new("text size steps", text_size_steps.clone()),
        window_focused: Reactive::new("window focused", window_focused.clone()),
        open_sidebars: Reactive::new("open sidebars", open_sidebars.clone()),
        current_notebook: Reactive::new("current notebook", current_notebook.clone()),
        notebook_view_focused: Reactive::new("notebook view focused", notebook_view_focused.clone()),
        sidebar_arrangement: Reactive::new("sidebar arrangement", sidebar_arrangement.clone()),
        dates_read: Reactive::new("dates read", dates_read.clone()),
        note_order: Reactive::new("note order", note_order.clone()),
        note_list_shows: Reactive::new("note list shows", note_list_shows.clone()),
        chrome: Reactive::new("chrome", chrome.clone()),
        search_text: Reactive::new("search text", search_text.clone()),
    }
}

/// Writes `model` into `values`, each value stamped only if its field changed.
pub fn stamp_interface_values(model: &InterfaceModel, values: InterfaceValues) {
    let InterfaceFields {
            selection,
            typing_format,
            composition,
            toolbar,
            dragged_list_item,
            platform_selection_drag,
            keyboard_caret_float,
            text_size,
            text_size_steps,
            window_focused,
            open_sidebars,
            current_notebook,
            notebook_view_focused,
            sidebar_arrangement,
            dates_read,
            note_order,
            note_list_shows,
            chrome,
            search_text,
    } = model.fields();
    values.selection.set(selection.clone());
    values.typing_format.set(typing_format.clone());
    values.composition.set(composition.clone());
    values.toolbar.set(toolbar.clone());
    values.dragged_list_item.set(dragged_list_item.clone());
    values.platform_selection_drag.set(platform_selection_drag.clone());
    values.keyboard_caret_float.set(keyboard_caret_float.clone());
    values.text_size.set(text_size.clone());
    values.text_size_steps.set(text_size_steps.clone());
    values.window_focused.set(window_focused.clone());
    values.open_sidebars.set(open_sidebars.clone());
    values.current_notebook.set(current_notebook.clone());
    values.notebook_view_focused.set(notebook_view_focused.clone());
    values.sidebar_arrangement.set(sidebar_arrangement.clone());
    values.dates_read.set(dates_read.clone());
    values.note_order.set(note_order.clone());
    values.note_list_shows.set(note_list_shows.clone());
    values.chrome.set(chrome.clone());
    values.search_text.set(search_text.clone());
}
