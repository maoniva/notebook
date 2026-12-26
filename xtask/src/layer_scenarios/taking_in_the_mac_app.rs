use std::path::Path;
use std::process::{Command, Stdio};

use super::taking::{Run, RunBy};
use crate::speed::measuring;

const ON_AGENT_DISPLAY: &str = "tools/run-on-mac-agent-display.sh";
const SCRIPT_DRIVER: &str = "target/release/notebook-script-driver";
const TRACE_FILE: &str = "trace.txt";

/// Builds the script driver with the switches of frame layers, and the programs that make a run's library.
pub fn build_programs(root: &Path) -> Result<(), String> {
    measuring::build_release_programs(
        root,
        "notebook-script-driver",
        Some("layer-switches"),
        &["notebook-script-driver"],
    )?;
    measuring::build_release_programs(
        root,
        "notebook-test-support",
        None,
        &["generate-library", "save-viewport-anchor"],
    )
}

impl Run<'_> {
    pub(super) fn by_the_mac_app(&self) -> Result<(), String> {
        let trace = self.scenario.trace_in_the_mac_app()?;
        let opens_in_the_long_note = match self.scenario.run_by {
            RunBy::Program(steps) => steps.opens_in_the_long_note,
            RunBy::MeasuringProgram => false,
        };
        let library = self.fresh_library(opens_in_the_long_note)?;
        let log = self.new_log()?;
        measuring::wait_before_launch();
        measuring::run_to_end(
            Command::new(self.root.join(ON_AGENT_DISPLAY))
                .arg(self.root.join(SCRIPT_DRIVER))
                .args(["trace", trace, "app"])
                .arg(&library)
                .arg(self.logs_folder.join(TRACE_FILE))
                .args(&self.switches)
                .env("NOTEBOOK_FRAME_LOG", "1")
                .stdout(Stdio::null())
                .stderr(log),
        )
        .map_err(|why| format!("{why}: see {}", self.log.display()))
    }
}
