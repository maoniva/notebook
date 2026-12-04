use std::path::Path;

use notebook_store::{Save, ViewportAnchorToSave};

use crate::generated_library::{refuse_protected_data_folder, write_library_file};
use crate::recipe::Recipe;
use crate::script::library_names::LibraryNames;
use crate::script::steps::BlockName;

/// Saves a viewport anchor at the top of block `block` of note `note` into the library of `recipe` at `path`.
///
/// The note and the block are counted from 1, as a script's `launch again with the viewport anchor saved at` counts
/// them. The next launch on the file opens there, with the caret at the start of that block.
///
/// # Errors
///
/// Returns why when the file lies in a protected data folder, the recipe has no such block or the file cannot be
/// written.
pub fn save_viewport_anchor(
    recipe: &Recipe,
    path: &Path,
    note: usize,
    block: usize,
) -> Result<(), String> {
    let names = LibraryNames::of(&recipe.content());
    let save = Save {
        viewport_anchor: Some(ViewportAnchorToSave {
            notebook: names
                .notebook()
                .ok_or("the library has no notebook to save a viewport anchor for")?,
            block: names.block(BlockName { note, block })?,
            distance_below_viewport_top: 0,
            height_above_in_note: None,
        }),
        ..Save::default()
    };
    refuse_protected_data_folder(path)?;
    write_library_file(save, path)
        .map_err(|error| format!("the viewport anchor cannot be saved: {error}"))
}

/// Saves `note_order` as the chosen note order into the library file at `path`, so that the next launch reads its
/// notes in that order.
///
/// # Errors
///
/// When the library file lies in a protected data folder or cannot be opened or written.
pub fn save_note_order(path: &Path, note_order: notebook_model::NoteOrder) -> Result<(), String> {
    refuse_protected_data_folder(path)?;
    let save = Save {
        choices: Some(notebook_store::SavedChoices {
            note_order,
            ..notebook_store::SavedChoices::default()
        }),
        ..Save::default()
    };
    write_library_file(save, path)
        .map_err(|error| format!("the note order cannot be saved: {error}"))
}
