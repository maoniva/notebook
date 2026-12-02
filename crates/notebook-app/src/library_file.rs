use std::ffi::OsString;
use std::path::{Path, PathBuf};

use notebook_store::app_data_folders_holding;

use crate::program_words::{UnknownOption, program_words};

/// The app's identifier, which names its data folder on every platform.
pub const APP_IDENTIFIER: &str = "com.maoniva.notebook";

/// The name of the library file in the app's data folder.
pub const LIBRARY_FILE_NAME: &str = "library.sqlite";

/// The name of the starter library in an iOS app's bundle, which a build shared with the large generated library
/// carries (`tools/share-iphone.sh --library`).
pub const STARTER_LIBRARY_FILE_NAME: &str = "starter-library.sqlite";

/// Why the app will not open a library file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibraryFileRefused {
    /// No file was named and the platform has no data folder for the app.
    NoDataFolder,
    /// The file lies inside the data folder of another app, such as `com.avinoam.notebook`, whose notes this app
    /// never reads or writes. The path is the file as it was asked for.
    InAnotherAppsDataFolder(PathBuf),
    /// A program's arguments named more than one library file. The program is named as it was run, without its
    /// folder.
    MoreThanOneNamed {
        /// The program.
        program: String,
    },
    /// A program's arguments held a word starting `--`, which the app takes for no library file. The program is
    /// named as it was run, without its folder.
    UnknownOption {
        /// The program.
        program: String,
        /// The word.
        option: String,
    },
    /// The starter library could not be copied into place.
    StarterNotCopied {
        /// The starter library.
        starter_library: PathBuf,
        /// What the operating system said.
        reason: String,
    },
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
            Self::MoreThanOneNamed { program } => write!(f, "usage: {program} [library-file]"),
            Self::UnknownOption { program, option } => {
                write!(
                    f,
                    "unknown option {option}; usage: {program} [library-file]"
                )
            }
            Self::StarterNotCopied {
                starter_library,
                reason,
            } => write!(
                f,
                "the starter library {} could not be copied: {reason}",
                starter_library.display()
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

/// The library file named by a program's `arguments`, which start with the program itself as it was run, the way
/// `std::env::args_os` gives them: none, or the one argument after the program.
///
/// # Errors
///
/// Refuses arguments that name more than one library file, or that hold a word starting `--`.
pub fn named_library_file(
    arguments: impl IntoIterator<Item = OsString>,
) -> Result<Option<PathBuf>, LibraryFileRefused> {
    let mut arguments = arguments.into_iter();
    let program = arguments.next().map(PathBuf::from).unwrap_or_default();
    let program = program
        .file_name()
        .unwrap_or(program.as_os_str())
        .to_string_lossy()
        .into_owned();
    let named: Vec<OsString> = arguments.collect();
    if let Err(UnknownOption(option)) = program_words(
        named.iter().map(|word| word.to_string_lossy().into_owned()),
        &[],
    ) {
        return Err(LibraryFileRefused::UnknownOption { program, option });
    }
    let mut named = named.into_iter();
    let first = named.next().map(PathBuf::from);
    if named.next().is_some() {
        return Err(LibraryFileRefused::MoreThanOneNamed { program });
    }
    Ok(first)
}

/// Chooses the library file the app opens, and makes the folder that holds it.
///
/// It is `named` when a file is named, such as on the command line, and otherwise [`LIBRARY_FILE_NAME`] in
/// `data_folder`, the app's data folder. A file inside another app's data folder is refused before anything is
/// made, whether its path names that folder or reaches it through a link: any folder but [`APP_IDENTIFIER`] whose
/// name holds one of [`notebook_store::app_data_folder_prefixes`], in any case, belongs to another app.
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
    if in_another_apps_data_folder(&file) {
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
    if in_another_apps_data_folder(&file) {
        return Err(refused());
    }
    Ok(file)
}

/// Copies `starter_library` to `library_file` when the starter exists and no file is there yet. A file already there
/// is left untouched.
///
/// The copy is made beside `library_file` and then linked into place, which fails rather than replaces when a file
/// appeared there meanwhile, so the library file is never half a copy and never overwritten.
///
/// # Errors
///
/// Refuses when the starter library exists but cannot be copied into place.
pub fn place_starter_library(
    library_file: &Path,
    starter_library: &Path,
) -> Result<(), LibraryFileRefused> {
    let refused = |error: std::io::Error| LibraryFileRefused::StarterNotCopied {
        starter_library: starter_library.to_path_buf(),
        reason: error.to_string(),
    };
    if library_file.try_exists().map_err(refused)?
        || !starter_library.try_exists().map_err(refused)?
    {
        return Ok(());
    }
    let mut partial_name = library_file.as_os_str().to_owned();
    partial_name.push(".starter-partial");
    let partial = PathBuf::from(partial_name);
    let placed = std::fs::copy(starter_library, &partial)
        .and_then(|_bytes| std::fs::hard_link(&partial, library_file));
    let removed = std::fs::remove_file(&partial);
    match placed {
        Ok(()) => removed.map_err(refused),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(refused(error)),
    }
}

fn in_another_apps_data_folder(file: &Path) -> bool {
    app_data_folders_holding(file)
        .iter()
        .any(|name| name != APP_IDENTIFIER)
}
