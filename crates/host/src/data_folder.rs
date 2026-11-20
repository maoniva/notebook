use std::path::{Path, PathBuf};

/// What the process's environment holds that an app's data folder is found from.
///
/// Each platform's data folder is a pure function of these values, so the rule for every platform can be checked
/// on any platform against paths that are made up.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DataFolderEnvironment {
    /// `HOME`. On iOS it is the app's own container.
    pub home: Option<PathBuf>,
    /// `XDG_DATA_HOME`, which only Linux reads.
    pub xdg_data_home: Option<PathBuf>,
    /// `XDG_CACHE_HOME`, which only Linux reads.
    pub xdg_cache_home: Option<PathBuf>,
}

impl DataFolderEnvironment {
    /// The values this process's environment holds.
    #[must_use]
    pub fn of_process() -> Self {
        Self {
            home: std::env::var_os("HOME").map(PathBuf::from),
            xdg_data_home: std::env::var_os("XDG_DATA_HOME").map(PathBuf::from),
            xdg_cache_home: std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from),
        }
    }
}

/// The data folder on Linux of the app named `identifier`, such as `com.example.app`: the folder of that name
/// under `XDG_DATA_HOME`, or under `~/.local/share` when `XDG_DATA_HOME` is not an absolute path.
///
/// Gives `None` when neither `XDG_DATA_HOME` nor `HOME` is an absolute path. Nothing is read or made on disk.
#[must_use]
pub fn linux_data_folder(identifier: &str, environment: &DataFolderEnvironment) -> Option<PathBuf> {
    let data_home = absolute(environment.xdg_data_home.as_deref()).or_else(|| {
        absolute(environment.home.as_deref()).map(|home| home.join(".local").join("share"))
    })?;
    Some(data_home.join(identifier))
}

/// The cache folder on Linux of the app named `identifier`: the folder of that name under `XDG_CACHE_HOME`, or under
/// `~/.cache` when `XDG_CACHE_HOME` is not an absolute path.
///
/// It holds what can be made again, such as compiled pipelines of the graphics card.
/// Gives `None` when neither `XDG_CACHE_HOME` nor `HOME` is an absolute path. Nothing is read or made on disk.
#[must_use]
pub fn linux_cache_folder(
    identifier: &str,
    environment: &DataFolderEnvironment,
) -> Option<PathBuf> {
    let cache_home = absolute(environment.xdg_cache_home.as_deref())
        .or_else(|| absolute(environment.home.as_deref()).map(|home| home.join(".cache")))?;
    Some(cache_home.join(identifier))
}

/// The data folder on macOS and iOS of the app named `identifier`, such as `com.example.app`: the folder of that
/// name under `~/Library/Application Support`.
///
/// On iOS, `HOME` is the app's own container, so the folder is inside it.
///
/// Gives `None` when `HOME` is not an absolute path. Nothing is read or made on disk.
#[must_use]
pub fn apple_data_folder(identifier: &str, environment: &DataFolderEnvironment) -> Option<PathBuf> {
    let home = absolute(environment.home.as_deref())?;
    Some(
        home.join("Library")
            .join("Application Support")
            .join(identifier),
    )
}

/// The cache folder on macOS and iOS of the app named `identifier`: the folder of that name under `~/Library/Caches`.
///
/// Gives `None` when `HOME` is not an absolute path. Nothing is read or made on disk.
#[must_use]
pub fn apple_cache_folder(
    identifier: &str,
    environment: &DataFolderEnvironment,
) -> Option<PathBuf> {
    let home = absolute(environment.home.as_deref())?;
    Some(home.join("Library").join("Caches").join(identifier))
}

fn absolute(path: Option<&Path>) -> Option<PathBuf> {
    path.filter(|path| path.is_absolute())
        .map(Path::to_path_buf)
}
