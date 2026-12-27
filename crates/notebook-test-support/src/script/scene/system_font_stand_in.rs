use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use host_contract::SystemFontFiles;

use crate::script::steps::{InputStep, ReadStep, Step};

const STAND_IN_UPRIGHT: &str = "EBGaramond.ttf";
const STAND_IN_ITALIC: &str = "EBGaramond-Italic.ttf";

/// What happens to the files that stand in for the system's font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemFontStep {
    /// They are removed, so that the app can no longer open them.
    TakenAway,
    /// They are replaced, or put back once taken away, by files that hold the same letters and are not the same, as by
    /// an update of the system.
    Updated,
}

/// The steps about the system's font.
pub const SYSTEM_FONT_STEPS: &[(&str, ReadStep)] = &[
    ("system font files are taken away", |_| {
        Ok(Step::Input(InputStep::SystemFont(
            SystemFontStep::TakenAway,
        )))
    }),
    ("system font is updated", |_| {
        Ok(Step::Input(InputStep::SystemFont(SystemFontStep::Updated)))
    }),
];

/// The files beside the library file at `library_path` that stand in for the system's font.
pub fn stand_in_files(library_path: &Path) -> SystemFontFiles {
    SystemFontFiles {
        upright: library_path.with_file_name(STAND_IN_UPRIGHT),
        italic: library_path.with_file_name(STAND_IN_ITALIC),
    }
}

/// Puts the files that stand in for the system's font beside the library file at `library_path`.
pub fn place_stand_in(library_path: &Path) -> Result<(), String> {
    each_stand_in_file(library_path, |bundled, stand_in| {
        std::fs::copy(bundled, stand_in).map(drop)
    })
}

impl SystemFontStep {
    /// Takes the step on the files beside the library file at `library_path`.
    pub fn take(self, library_path: &Path) -> Result<(), String> {
        each_stand_in_file(library_path, |bundled, stand_in| {
            match std::fs::remove_file(stand_in) {
                Err(error) if self == Self::Updated && error.kind() == ErrorKind::NotFound => {}
                removed => removed?,
            }
            if self == Self::Updated {
                let mut updated = std::fs::read(bundled)?;
                updated.extend([0; 4]);
                std::fs::write(stand_in, updated)?;
            }
            Ok(())
        })
    }
}

fn each_stand_in_file(
    library_path: &Path,
    act: impl Fn(&Path, &Path) -> std::io::Result<()>,
) -> Result<(), String> {
    let bundled_fonts = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts"));
    let files = stand_in_files(library_path);
    for (name, stand_in) in [
        (STAND_IN_UPRIGHT, files.upright),
        (STAND_IN_ITALIC, files.italic),
    ] {
        act(&bundled_fonts.join(name), &stand_in)
            .map_err(|error| format!("the system font's stand-in {name}: {error}"))?;
    }
    Ok(())
}
