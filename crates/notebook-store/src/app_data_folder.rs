use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

/// The list of the protected data folders, `tools/protected-data-folders.txt`, which the tools read too.
///
/// It holds the starts of the names of the data folders of this app and of each old app, one to a line, with `#`
/// starting a comment.
pub const PROTECTED_DATA_FOLDERS_LIST: &str =
    include_str!("../../../tools/protected-data-folders.txt");

/// The starts of the names of the data folders of this app and of each old app, such as `com.avinoam.`.
///
/// They come in the order [`PROTECTED_DATA_FOLDERS_LIST`] gives them: the first word of each line that is not a
/// comment.
pub fn app_data_folder_prefixes() -> impl Iterator<Item = &'static str> {
    PROTECTED_DATA_FOLDERS_LIST.lines().filter_map(|line| {
        line.split('#')
            .next()
            .and_then(|text| text.split_whitespace().next())
    })
}

/// The names of the app data folders a library file lies in, by its path or through links.
///
/// They come in the order they are met. An app data folder is any folder whose name holds one of
/// [`app_data_folder_prefixes`] anywhere, in upper or lower case, since the Mac's disk does not tell the cases apart.
///
/// Links are followed as far as the folders exist, and a `..` takes back the folder before it once that folder's
/// links are followed, as making the folders would, so the answer is safe to act on before the file or its folder is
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
    let lowered_name = name.to_lowercase();
    app_data_folder_prefixes()
        .any(|prefix| lowered_name.contains(&prefix.to_lowercase()))
        .then(|| name.into_owned())
}

const MOST_LINKS_FOLLOWED: usize = 40;

fn with_links_resolved(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut pending: Vec<PathBuf> = components_reversed(&absolute);
    let mut resolved = PathBuf::new();
    let mut links_followed = 0;
    while let Some(component) = pending.pop() {
        match component.as_os_str().to_str() {
            Some(".") => continue,
            Some("..") => {
                resolved.pop();
                continue;
            }
            _ => {}
        }
        let next = resolved.join(&component);
        match std::fs::read_link(&next) {
            Ok(target) if links_followed < MOST_LINKS_FOLLOWED => {
                links_followed += 1;
                pending.extend(components_reversed(&target));
            }
            _ => resolved = next,
        }
    }
    resolved
}

fn components_reversed(path: &Path) -> Vec<PathBuf> {
    path.components()
        .rev()
        .map(|component| PathBuf::from(component.as_os_str()))
        .collect()
}
