use std::fs::File;
use std::io::Write as _;
use std::path::Path;

/// The report a driven script writes beside its frames: a header saying how the script was run, then a line for each
/// step, its input and each frame presented.
pub struct DrivenReport {
    file: File,
}

impl DrivenReport {
    /// A report written to `file`, starting with its header for `script`.
    pub fn starting(file: File, script: &Path) -> Self {
        let mut report = Self { file };
        for line in [
            format!("Script: {}", script.display()),
            "Window: a real one, opened by the host's DrivenWindow through the platform's window system, with the \
             program's storage thread; the host's clock moves only with the script"
                .to_owned(),
            "Input: each step's input is given to the host's DrivenWindow, where the platform's events arrive; \
             nothing is posted to the system"
                .to_owned(),
            "Frames: each is the image the host drew and presented to the window, saved as the host presented it; \
             nothing is read back from the screen"
                .to_owned(),
            String::new(),
        ] {
            report.write(&line);
        }
        report
    }

    /// Writes `line` to the report.
    pub fn write(&mut self, line: &str) {
        if let Err(error) = writeln!(self.file, "{line}") {
            eprintln!("notebook-script-driver: the report cannot be written: {error}");
        }
    }
}
