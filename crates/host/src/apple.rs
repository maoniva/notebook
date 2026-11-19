use std::path::PathBuf;

use crate::data_folder::{DataFolderEnvironment, apple_data_folder};

/// The data folder of the app named `identifier`, such as `com.example.app`, as [`apple_data_folder`] finds it in
/// this process's environment.
#[must_use]
pub fn data_folder(identifier: &str) -> Option<PathBuf> {
    apple_data_folder(identifier, &DataFolderEnvironment::of_process())
}
