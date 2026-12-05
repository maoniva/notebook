use std::path::Path;

pub const UPDATE_VARIABLE: &str = "UPDATE_STORED_IMAGES";

/// Which scripts' stored images, or which of a renderer's own test images, are written in place of compared.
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
        let Some((variable, names)) = self.named(
            "the scripts whose stored images to write",
            "toolbar-shadow,toolbar-bold",
        )?
        else {
            return Ok(false);
        };
        if let Some(stranger) = names
            .iter()
            .find(|name| !scripts_folder.join(format!("{name}.script")).is_file())
        {
            return Err(refusal(
                variable,
                "the scripts whose stored images to write",
                "toolbar-shadow,toolbar-bold",
                &format!(
                    "and {stranger} is no script in {}",
                    scripts_folder.display()
                ),
            ));
        }
        Ok(names.contains(&script))
    }

    /// Whether the stored image `image` of a renderer's own tests is named.
    ///
    /// # Errors
    ///
    /// When the variable names nothing.
    pub fn names_image(&self, image: &str) -> Result<bool, String> {
        Ok(self
            .named("the stored images to write", "paragraph,emoji")?
            .is_some_and(|(_, names)| names.contains(&image)))
    }

    fn named(&self, what: &str, example: &str) -> Result<Option<(&str, Vec<&str>)>, String> {
        let Some(variable) = &self.variable else {
            return Ok(None);
        };
        let names: Vec<&str> = variable
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .collect();
        if names.is_empty() {
            return Err(refusal(variable, what, example, "and it names none"));
        }
        Ok(Some((variable, names)))
    }
}

fn refusal(variable: &str, what: &str, example: &str, why: &str) -> String {
    format!(
        "{UPDATE_VARIABLE}={variable} is refused: it names {what}, such as \
         {UPDATE_VARIABLE}={example}, {why}"
    )
}
