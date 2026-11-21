use notebook_editing::LoadedRun;
use notebook_view::NotebookView;

/// The blocks and the view a list drag follows the pointer over.
#[derive(Debug)]
pub struct ListDragScene<'a> {
    /// The loaded blocks, which the list item lifts from.
    pub run: LoadedRun<'a>,
    /// The notebook view, which places the blocks and scrolls near its edges.
    pub view: &'a mut NotebookView,
    /// How far right one indent puts a block, in pixels.
    pub indent_step: u16,
}
