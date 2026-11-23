use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

/// The starts of the names of the data folders of this app and of each old app, such as `com.avinoam.notebook`.
pub const APP_DATA_FOLDER_PREFIXES: [&str; 2] = ["com.maoniva.", "com.avinoam."];

/// The names of the app data folders a library file lies in, by its path or through links.
///
/// They come in the order they are met. An app data folder is any folder whose name starts with
/// one of [`APP_DATA_FOLDER_PREFIXES`].
///
/// Links are followed as far as the folders exist, so the answer is safe to act on before the file or its folder is
/// made: call it again after making the folder to see the folder as it now is.
#[must_use]
pub fn app_data_folders_holding(library_file: &Path) -> Vec<String> {
    let mut names = app_data_folder_names(library_file);
    for name in app_data_folder_names(&with_links_resolved(library_file)) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

fn app_data_folder_names(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|component| match component {
            Component::Normal(name) => app_data_folder_name(name),
            _ => None,
        })
        .collect()
}

fn app_data_folder_name(name: &OsStr) -> Option<String> {
    let name = name.to_string_lossy();
    APP_DATA_FOLDER_PREFIXES
        .iter()
        .any(|prefix| name.starts_with(prefix))
        .then(|| name.into_owned())
}

const MOST_LINKS_FOLLOWED: usize = 40;

fn with_links_resolved(path: &Path) -> PathBuf {
    let mut path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    for _ in 0..MOST_LINKS_FOLLOWED {
        match resolve_existing_part(&path) {
            Resolved::Whole(resolved) => return resolved,
            Resolved::DanglingLink(target) => path = target,
        }
    }
    path
}

enum Resolved {
    Whole(PathBuf),
    DanglingLink(PathBuf),
}

fn resolve_existing_part(absolute: &Path) -> Resolved {
    let mut existing = absolute;
    let mut rest = Vec::new();
    loop {
        if let Ok(canonical) = existing.canonicalize() {
            return Resolved::Whole(join_rest(canonical, &rest));
        }
        if let (Ok(target), Some(parent)) = (std::fs::read_link(existing), existing.parent()) {
            return Resolved::DanglingLink(join_rest(parent.join(target), &rest));
        }
        let (Some(parent), Some(name)) = (existing.parent(), existing.file_name()) else {
            return Resolved::Whole(absolute.to_path_buf());
        };
        rest.push(name.to_os_string());
        existing = parent;
    }
}

fn join_rest(start: PathBuf, rest_reversed: &[std::ffi::OsString]) -> PathBuf {
    rest_reversed
        .iter()
        .rev()
        .fold(start, |path, name| path.join(name))
}
