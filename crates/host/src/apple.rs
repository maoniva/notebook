use std::path::PathBuf;

/// The data folder of the app named `identifier`, such as `com.example.app`: the folder of that name under
/// `~/Library/Application Support`. On iOS, `HOME` is the app's own container, so the folder is inside it.
///
/// Gives `None` when `HOME` is not an absolute path. Nothing is read or made on disk.
#[must_use]
pub fn data_folder(identifier: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())?;
    Some(
        home.join("Library")
            .join("Application Support")
            .join(identifier),
    )
}
