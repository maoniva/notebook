use std::path::Path;

use serde_json::Value;

use super::table::RunResult;
use super::{Scenario, Way};

const APP_SECTION: &str = "app";
const FEWEST_FRAMES: usize = 100;

/// One post of the whole of the measuring build's pass over the scenarios of frame layers.
pub struct ScenariosPost {
    path: String,
    post: Value,
}

impl ScenariosPost {
    /// Reads the post of the run `number` of one way from `posts_folder`, refusing one whose pass went wrong.
    pub fn read(posts_folder: &Path, way: Way, number: u8) -> Result<Self, String> {
        let path = posts_folder.join(format!("{}-{number}.json", way.name()));
        let shown = path.display().to_string();
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("cannot read {shown}: {error}"))?;
        let post: Value =
            serde_json::from_str(&text).map_err(|error| format!("{shown} is no post: {error}"))?;
        let problems: Vec<&str> = list(&post, "problems")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        if !problems.is_empty() {
            return Err(format!(
                "{shown} says that something went wrong in its pass: {}",
                problems.join("; ")
            ));
        }
        Ok(Self { path: shown, post })
    }

    /// The switches of frame layers the build was launched with.
    pub fn switches(&self) -> String {
        self.post["layer_switches"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }

    /// What the post says of `scenario`: the frames of its measured passes, and the most kept in those and in the
    /// pass before them.
    pub fn result_of(&self, scenario: &Scenario) -> Result<RunResult, String> {
        let name = scenario.name;
        let sections: Vec<&Value> = list(&self.post, "sections")
            .iter()
            .filter(|section| section["label"] == name)
            .collect();
        let measured = sections
            .iter()
            .find(|section| section["kind"] == APP_SECTION)
            .ok_or_else(|| format!("{} has no section of the scenario {name}", self.path))?;
        let frames = list(measured, "frames").len();
        if frames < FEWEST_FRAMES {
            return Err(format!(
                "{} has {frames} frames in the scenario {name}, fewer than {FEWEST_FRAMES}",
                self.path
            ));
        }
        let app_parts = whole_column(measured, "app_part_ms");
        let drawings = whole_column(measured, "drawing_ms").ok_or_else(|| {
            format!(
                "{} has frames the graphics card never reported finishing in the scenario {name}",
                self.path
            )
        })?;
        let app_parts = app_parts.ok_or_else(|| {
            format!(
                "{} has frames without the app's part in the scenario {name}",
                self.path
            )
        })?;
        let most_bytes_kept = sections
            .iter()
            .flat_map(|section| column(section, "kept_image_columns", "kept_images", "bytes_kept"))
            .flatten()
            .max_by(f64::total_cmp);
        Ok(RunResult::of_frames(
            app_parts.into_iter().zip(drawings),
            most_bytes_kept,
        ))
    }
}

fn list<'post>(value: &'post Value, field: &str) -> &'post [Value] {
    value[field].as_array().map_or(&[], Vec::as_slice)
}

fn whole_column(section: &Value, name: &str) -> Option<Vec<f64>> {
    column(section, "frame_columns", "frames", name)
        .into_iter()
        .collect()
}

fn column(section: &Value, columns: &str, rows: &str, name: &str) -> Vec<Option<f64>> {
    let index = list(section, columns)
        .iter()
        .position(|column| column == name);
    list(section, rows)
        .iter()
        .map(|row| index.and_then(|index| row.get(index)?.as_f64()))
        .collect()
}
