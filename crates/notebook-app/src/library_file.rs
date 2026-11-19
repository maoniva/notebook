use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

/// The app's identifier, which names its data folder on every platform.
pub const APP_IDENTIFIER: &str = "com.avinoam.notebook-rust";

/// The name of the library file in the app's data folder.
pub const LIBRARY_FILE_NAME: &str = "library.sqlite";

const APP_IDENTIFIER_PREFIX: &str = "com.avinoam.";

/// Why the app will not open a library file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibraryFileRefused {
    /// No file was named and the platform has no data folder for the app.
    NoDataFolder,
    /// The file lies inside the data folder of another app, such as `com.avinoam.notebook`, whose notes this app
    /// never reads or writes. The path is the file as it was asked for.
    InAnotherAppsDataFolder(PathBuf),
    /// The folder that holds the file could not be made.
    FolderNotMade {
        /// The folder.
        folder: PathBuf,
        /// What the operating system said.
        reason: String,
    },
}

impl std::fmt::Display for LibraryFileRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoDataFolder => write!(f, "there is no data folder for {APP_IDENTIFIER}"),
            Self::InAnotherAppsDataFolder(file) => write!(
                f,
                "{} is inside another app's data folder, which {APP_IDENTIFIER} never opens",
                file.display()
            ),
            Self::FolderNotMade { folder, reason } => {
                write!(
                    f,
                    "the folder {} could not be made: {reason}",
                    folder.display()
                )
            }
        }
    }
}

impl std::error::Error for LibraryFileRefused {}

/// Chooses the library file the app opens, and makes the folder that holds it.
///
/// It is `named` when a file is named, such as on the command line, and otherwise [`LIBRARY_FILE_NAME`] in
/// `data_folder`, the app's data folder. A file inside another app's data folder is refused before anything is
/// made, whether its path names that folder or reaches it through a link: any folder whose name starts with
/// `com.avinoam.` other than [`APP_IDENTIFIER`] belongs to another app.
///
/// # Errors
///
/// Refuses when there is neither a named file nor a data folder, when the file lies inside another app's data
/// folder, and when its folder cannot be made.
pub fn prepare_library_file(
    data_folder: Option<&Path>,
    named: Option<&Path>,
) -> Result<PathBuf, LibraryFileRefused> {
    let file = match (named, data_folder) {
        (Some(named), _) => named.to_path_buf(),
        (None, Some(data_folder)) => data_folder.join(LIBRARY_FILE_NAME),
        (None, None) => return Err(LibraryFileRefused::NoDataFolder),
    };
    let refused = || LibraryFileRefused::InAnotherAppsDataFolder(file.clone());
    if in_another_apps_data_folder(&file) || in_another_apps_data_folder(&resolved(&file)) {
        return Err(refused());
    }
    if let Some(folder) = file
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        std::fs::create_dir_all(folder).map_err(|error| LibraryFileRefused::FolderNotMade {
            folder: folder.to_path_buf(),
            reason: error.to_string(),
        })?;
    }
    if in_another_apps_data_folder(&resolved(&file)) {
        return Err(refused());
    }
    Ok(file)
}

fn in_another_apps_data_folder(path: &Path) -> bool {
    path.components().any(|component| match component {
        Component::Normal(name) => belongs_to_another_app(name),
        _ => false,
    })
}

fn belongs_to_another_app(name: &OsStr) -> bool {
    name.to_str()
        .is_some_and(|name| name.starts_with(APP_IDENTIFIER_PREFIX) && name != APP_IDENTIFIER)
}

fn resolved(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut existing = absolute.as_path();
    let mut rest = Vec::new();
    loop {
        if let Ok(canonical) = existing.canonicalize() {
            return rest
                .iter()
                .rev()
                .fold(canonical, |path, name| path.join(name));
        }
        let (Some(parent), Some(name)) = (existing.parent(), existing.file_name()) else {
            return absolute;
        };
        rest.push(name.to_os_string());
        existing = parent;
    }
}
