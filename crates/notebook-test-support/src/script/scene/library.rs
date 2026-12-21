use std::path::{Path, PathBuf};

use host_test_apps::ControlsPage;

use crate::generated_library::library_made_once_for_the_run;
use crate::recipe::Recipe;
use crate::script::words::Values;
use crate::script::written_library::WrittenNotebooks;

const SAVED_LIBRARY_FILES_FOLDER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../notebook-store-sqlite/tests/library-files"
);

/// Where a script's library comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneLibrary {
    Generated(Recipe),
    Written(WrittenNotebooks),
    Empty,
    /// The saved library file of an earlier version at this path, copied as it is, so that the app upgrades it.
    SavedFile(PathBuf),
    Controls(ControlsPage),
}

impl SceneLibrary {
    /// The library file the script opens a copy of: the saved file the scene names, or the generated library of its
    /// recipe when the run made each once for every script.
    pub fn file_to_copy(&self) -> Option<PathBuf> {
        match self {
            Self::Generated(recipe) => library_made_once_for_the_run(recipe),
            Self::SavedFile(file) => Some(file.clone()),
            _ => None,
        }
    }
}

/// The library of a scene whose `library` or `controls` line gives `named` and whose `notebook` and `note` lines
/// give `written`.
pub fn named_or_written_library(
    named: Option<SceneLibrary>,
    written: WrittenNotebooks,
) -> Result<SceneLibrary, String> {
    match (named, written.names.is_empty()) {
        (Some(library), true) => Ok(library),
        (None, false) => Ok(SceneLibrary::Written(written)),
        (None, true) => Err("the scene names no library".to_owned()),
        (Some(_), false) => {
            Err("the scene names a library and writes notes, and a script does one".to_owned())
        }
    }
}

pub fn read_library(values: &mut Values<'_>) -> Result<SceneLibrary, String> {
    let name = values.word("the name of a recipe, empty, or file and a saved file's name")?;
    if name.text == "empty" {
        return Ok(SceneLibrary::Empty);
    }
    if name.text == "file" {
        return read_saved_library_file(values);
    }
    Recipe::named(&name.text)
        .map(SceneLibrary::Generated)
        .ok_or_else(|| format!("there is no recipe named \"{}\"", name.text))
}

fn read_saved_library_file(values: &mut Values<'_>) -> Result<SceneLibrary, String> {
    let name = &values
        .word("the name of a saved library file, such as version-15")?
        .text;
    let file = Path::new(SAVED_LIBRARY_FILES_FOLDER).join(format!("{name}.sqlite"));
    if !name.contains('/') && file.is_file() {
        Ok(SceneLibrary::SavedFile(file))
    } else {
        Err(format!("there is no saved library file named \"{name}\""))
    }
}

pub fn read_page(values: &mut Values<'_>) -> Result<ControlsPage, String> {
    let name = values.word("the name of a page of controls, such as list")?;
    ControlsPage::named(&name.text)
        .ok_or_else(|| format!("there is no page of controls named \"{}\"", name.text))
}
