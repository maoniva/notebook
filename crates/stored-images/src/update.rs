use std::path::Path;

pub const UPDATE_VARIABLE: &str = "UPDATE_STORED_IMAGES";

/// Which scripts' stored images are written in place of compared.
///
/// They are those `UPDATE_STORED_IMAGES` names, separated by commas, such as
/// `UPDATE_STORED_IMAGES=toolbar-shadow,toolbar-bold`, and none when it is not set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoredImageUpdate {
    variable: Option<String>,
}

impl StoredImageUpdate {
    /// The scripts `UPDATE_STORED_IMAGES` names in this program's environment.
    #[must_use]
    pub fn from_environment() -> Self {
        Self::from_variable(std::env::var(UPDATE_VARIABLE).ok().as_deref())
    }

    /// The scripts the value `variable` of `UPDATE_STORED_IMAGES` names, `None` when it is not set.
    #[must_use]
    pub fn from_variable(variable: Option<&str>) -> Self {
        Self {
            variable: variable.map(str::to_owned),
        }
    }

    /// Whether the script `script` of the folder `scripts_folder` is named.
    ///
    /// # Errors
    ///
    /// When the variable names nothing, or something that is not a script in the folder, such as
    /// `UPDATE_STORED_IMAGES=1`.
    pub fn names(&self, scripts_folder: &Path, script: &str) -> Result<bool, String> {
        let Some(variable) = &self.variable else {
            return Ok(false);
        };
        let names: Vec<&str> = variable
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .collect();
        let refused = |why: String| {
            format!(
                "{UPDATE_VARIABLE}={variable} is refused: it names the scripts whose stored images to write, such as \
                 {UPDATE_VARIABLE}=toolbar-shadow,toolbar-bold, {why}"
            )
        };
        if names.is_empty() {
            return Err(refused("and it names none".to_owned()));
        }
        if let Some(stranger) = names
            .iter()
            .find(|name| !scripts_folder.join(format!("{name}.script")).is_file())
        {
            return Err(refused(format!(
                "and {stranger} is no script in {}",
                scripts_folder.display()
            )));
        }
        Ok(names.contains(&script))
    }
}
