use std::path::Path;

use crate::checks::Check;

/// The one file that lists every exception to a check, one per line: `check | place | reason`.
pub const EXCEPTIONS_FILE: &str = "exceptions.txt";

/// One line of the exceptions file: a place a check does not fail on, and why.
pub struct Exception {
    /// The line in the exceptions file, counted from 1.
    pub line_number: usize,
    /// The name of the check.
    pub check: String,
    /// The place, written as the check reports it.
    pub place: String,
    /// Whether the check reported this place on this run.
    pub used: bool,
}

impl Exception {
    /// Whether this exception allows the failure that the check reports at the place.
    pub fn covers(&self, check: &str, place: &str) -> bool {
        self.check == check && self.place == place
    }
}

/// Reads the exceptions file, which may be absent, into its exceptions and a message for each line that is not
/// one. Lines that are empty or start with `#` are skipped.
pub fn read(root: &Path, checks: &[Check]) -> (Vec<Exception>, Vec<String>) {
    let text = match std::fs::read_to_string(root.join(EXCEPTIONS_FILE)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return (
                Vec::new(),
                vec![format!("cannot read {EXCEPTIONS_FILE}: {error}")],
            );
        }
    };
    let mut exceptions = Vec::new();
    let mut errors = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match parse_line(line, index + 1, checks) {
            Ok(exception) => exceptions.push(exception),
            Err(error) => errors.push(format!("{EXCEPTIONS_FILE}:{}: {error}", index + 1)),
        }
    }
    (exceptions, errors)
}

fn parse_line(line: &str, line_number: usize, checks: &[Check]) -> Result<Exception, String> {
    let fields: Vec<&str> = line.splitn(3, '|').map(str::trim).collect();
    let [check, place, reason] = fields[..] else {
        return Err("an exception is three fields: check | place | reason".to_owned());
    };
    if !checks.iter().any(|known| known.name == check) {
        return Err(format!("there is no check named {check}"));
    }
    if place.is_empty() {
        return Err("the exception names no place".to_owned());
    }
    if reason.is_empty() {
        return Err(format!("the exception for {place} gives no reason"));
    }
    Ok(Exception {
        line_number,
        check: check.to_owned(),
        place: place.to_owned(),
        used: false,
    })
}
