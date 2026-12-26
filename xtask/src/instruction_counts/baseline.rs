use std::path::Path;

/// The file of baselines, from the repository root.
pub const BASELINE_FILE: &str = "crates/notebook-test-support/instruction-counts/baseline.txt";

/// One interaction's baseline: its count and the reason it is that count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Baseline {
    pub interaction: String,
    pub instructions: u64,
    pub reason: String,
}

/// The baseline file: its lines of comment, then a baseline for each interaction, in the order of their names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Baselines {
    pub comments: Vec<String>,
    pub baselines: Vec<Baseline>,
}

impl Baselines {
    /// Reads the baseline file under `root`.
    pub fn read(root: &Path) -> Result<Self, String> {
        Self::read_file(&root.join(BASELINE_FILE), BASELINE_FILE)
    }

    /// Reads a file of baselines, such as the baseline file as another commit holds it, naming it `named` in errors.
    pub fn read_file(file: &Path, named: &str) -> Result<Self, String> {
        let text = std::fs::read_to_string(file)
            .map_err(|error| format!("{named} cannot be read: {error}"))?;
        let mut file = Self::default();
        for (line, text) in (1..).zip(text.lines()) {
            if text.starts_with('#') || text.trim().is_empty() {
                file.comments.push(text.to_owned());
                continue;
            }
            let baseline = read_baseline(text).ok_or_else(|| {
                format!(
                    "{named}:{line}: expected \"<interaction> | <instructions> | <why>\", with a reason"
                )
            })?;
            file.baselines.push(baseline);
        }
        Ok(file)
    }

    /// The baseline of `interaction`, if it has one.
    pub fn of(&self, interaction: &str) -> Option<&Baseline> {
        (self.baselines.iter()).find(|baseline| baseline.interaction == interaction)
    }

    /// Sets the baseline of `interaction`, keeping the baselines in the order of their names.
    pub fn set(&mut self, baseline: Baseline) {
        self.baselines
            .retain(|kept| kept.interaction != baseline.interaction);
        self.baselines.push(baseline);
        self.baselines
            .sort_by(|first, second| first.interaction.cmp(&second.interaction));
    }

    /// Writes the baseline file under `root`.
    pub fn write(&self, root: &Path) -> Result<(), String> {
        let mut text = String::new();
        for comment in &self.comments {
            text.push_str(comment);
            text.push('\n');
        }
        for baseline in &self.baselines {
            let line = format!(
                "{} | {} | {}\n",
                baseline.interaction, baseline.instructions, baseline.reason
            );
            text.push_str(&line);
        }
        std::fs::write(root.join(BASELINE_FILE), text)
            .map_err(|error| format!("{BASELINE_FILE} cannot be written: {error}"))
    }
}

fn read_baseline(text: &str) -> Option<Baseline> {
    let mut fields = text.splitn(3, '|').map(str::trim);
    let interaction = fields.next().filter(|name| !name.is_empty())?;
    let instructions = fields.next()?.parse().ok()?;
    let reason = fields.next().filter(|reason| !reason.is_empty())?;
    Some(Baseline {
        interaction: interaction.to_owned(),
        instructions,
        reason: reason.to_owned(),
    })
}
