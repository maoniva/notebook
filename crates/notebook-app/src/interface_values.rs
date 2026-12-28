use notebook_editor::{
    ChromeShowing, Composition, DatesRead, InterfaceFields, InterfaceModel, NoteListShows,
    OpenSidebars, PlatformSelectionDrag, SearchMode, SelectionShowing, SelectionWithCaretGoal,
    SidebarArrangement, ToolbarShowing, TypingFormat,
};
use notebook_model::{BlockId, NoteOrder, NotebookId};
use reactive_values::Reactive;

/// The interface model's reactive values, one per field, each named after its field, made in the root's scope and
/// stamped by hand after each event (`docs/design/interface-model.md`, "The model's reactive values").
///
/// [`make_interface_values`] and [`stamp_interface_values`] read the model through [`InterfaceModel::fields`] and name
/// every field, so a field left out fails the build. The file builds on its own, against `notebook-editor`,
/// `notebook-model` and `reactive-values`, which is how a test shows that.
#[derive(Clone, Copy, Debug)]
pub struct InterfaceValues {
    /// The model's `selection`.
    pub selection: Reactive<Option<SelectionWithCaretGoal>>,
    /// The model's `selection_showing`.
    pub selection_showing: Reactive<SelectionShowing>,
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
    /// The model's `search_mode`.
    pub search_mode: Reactive<SearchMode>,
    /// The model's `search_text`.
    pub search_text: Reactive<String>,
    /// Whether the model's `settings_pane` is open.
    pub settings_pane_open: Reactive<bool>,
    /// The model's `custom_note_date_format`.
    pub custom_note_date_format: Reactive<Option<String>>,
}

/// The reactive values of `model`, made in the current scope.
#[must_use]
pub fn make_interface_values(model: &InterfaceModel) -> InterfaceValues {
    let InterfaceFields {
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
    } = model.fields();
    InterfaceValues {
        selection: Reactive::new("selection", *selection),
        selection_showing: Reactive::new("selection showing", *selection_showing),
        typing_format: Reactive::new("typing format", *typing_format),
        composition: Reactive::new("composition", composition.clone()),
        toolbar: Reactive::new("toolbar", *toolbar),
        dragged_list_item: Reactive::new("dragged list item", *dragged_list_item),
        platform_selection_drag: Reactive::new("platform selection drag", *platform_selection_drag),
        keyboard_caret_float: Reactive::new("keyboard caret float", *keyboard_caret_float),
        window_focused: Reactive::new("window focused", *window_focused),
        open_sidebars: Reactive::new("open sidebars", *open_sidebars),
        current_notebook: Reactive::new("current notebook", *current_notebook),
        notebook_view_focused: Reactive::new("notebook view focused", *notebook_view_focused),
        sidebar_arrangement: Reactive::new("sidebar arrangement", *sidebar_arrangement),
        dates_read: Reactive::new("dates read", *dates_read),
        note_order: Reactive::new("note order", *note_order),
        note_list_shows: Reactive::new("note list shows", *note_list_shows),
        chrome: Reactive::new("chrome", *chrome),
        search_mode: Reactive::new("search mode", *search_mode),
        search_text: Reactive::new("search text", search_text.clone()),
        settings_pane_open: Reactive::new("settings pane open", settings_pane.is_open()),
        custom_note_date_format: Reactive::new(
            "custom note date format",
            custom_note_date_format.clone(),
        ),
    }
}

/// Writes `model` into `values`, each value stamped only if its field changed, the three that are not `Copy` compared
/// in place and cloned only when they differ.
pub fn stamp_interface_values(model: &InterfaceModel, values: &InterfaceValues) {
    let InterfaceFields {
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
    } = model.fields();
    values.selection.set(*selection);
    values.selection_showing.set(*selection_showing);
    values.typing_format.set(*typing_format);
    values
        .composition
        .set_when_changed(|held| held == composition, || composition.clone());
    values.toolbar.set(*toolbar);
    values.dragged_list_item.set(*dragged_list_item);
    values.platform_selection_drag.set(*platform_selection_drag);
    values.keyboard_caret_float.set(*keyboard_caret_float);
    values.window_focused.set(*window_focused);
    values.open_sidebars.set(*open_sidebars);
    values.current_notebook.set(*current_notebook);
    values.notebook_view_focused.set(*notebook_view_focused);
    values.sidebar_arrangement.set(*sidebar_arrangement);
    values.dates_read.set(*dates_read);
    values.note_order.set(*note_order);
    values.note_list_shows.set(*note_list_shows);
    values.chrome.set(*chrome);
    values.search_mode.set(*search_mode);
    values.settings_pane_open.set(settings_pane.is_open());
    values.custom_note_date_format.set_when_changed(
        |held| held == custom_note_date_format,
        || custom_note_date_format.clone(),
    );
    values
        .search_text
        .set_when_changed(|held| held == search_text, || search_text.clone());
}
