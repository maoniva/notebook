use super::logs::{Log, PartsLine, TimedPart};
use super::statistics::{Sorted, whole_count};

const APPLY_KEY: &str = "apply_key";
const STAMP_VALUES: &str = "stamp_values";

struct PartUnderItsParents {
    names_from_the_top: Vec<String>,
    took: f64,
}

struct TimedPartsOfAKey(Vec<PartUnderItsParents>);

impl TimedPartsOfAKey {
    fn time_spent_in(&self, names_from_the_top: &[String]) -> f64 {
        self.0
            .iter()
            .filter(|part| part.names_from_the_top == names_from_the_top)
            .fold(0.0, |sum, part| sum + part.took)
    }

    fn stamp_count(&self) -> usize {
        self.0
            .iter()
            .filter(|part| {
                part.names_from_the_top
                    .last()
                    .is_some_and(|name| name == STAMP_VALUES)
            })
            .count()
    }

    fn add_under_the_latest_run_of_its_parent(&mut self, part: &TimedPart) {
        let mut names_from_the_top = part.parent.as_ref().map_or_else(Vec::new, |parent| {
            self.0
                .iter()
                .rev()
                .find(|earlier| earlier.names_from_the_top.last() == Some(parent))
                .map_or_else(
                    || vec![parent.clone()],
                    |earlier| earlier.names_from_the_top.clone(),
                )
        });
        names_from_the_top.push(part.name.clone());
        self.0.push(PartUnderItsParents {
            names_from_the_top,
            took: part.took,
        });
    }
}

fn keys_from_each_apply_key_to_the_next(line: &PartsLine) -> Vec<TimedPartsOfAKey> {
    let mut keys: Vec<TimedPartsOfAKey> = Vec::new();
    for part in &line.parts {
        if part.name == APPLY_KEY && part.parent.is_none() {
            keys.push(TimedPartsOfAKey(Vec::new()));
        }
        if let Some(key) = keys.last_mut() {
            key.add_under_the_latest_run_of_its_parent(part);
        }
    }
    keys
}

fn rows_with_each_after_its_parent(keys: &[TimedPartsOfAKey]) -> Vec<&[String]> {
    let mut rows: Vec<&[String]> = Vec::new();
    for part in keys.iter().flat_map(|key| &key.0) {
        let names = part.names_from_the_top.as_slice();
        if rows.contains(&names) {
            continue;
        }
        let parent = &names[..names.len() - 1];
        let place = if parent.is_empty() {
            None
        } else {
            rows.iter().rposition(|row| row.starts_with(parent))
        }
        .map_or(rows.len(), |last_under_the_parent| {
            last_under_the_parent + 1
        });
        rows.insert(place, names);
    }
    rows
}

fn row_label(names_from_the_top: &[String]) -> String {
    names_from_the_top
        .iter()
        .rev()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" inside ")
}

/// Prints the median and the 95 in 100 of each part of the keys whose parts lines were written between `started`
/// and `stopped` on the wall clock, each under the run of its parent it ran inside, and the stamps per key, or
/// that the parts were not timed when no such line holds a key.
pub fn print_key_parts(log: &Log, started: f64, stopped: f64) -> Result<(), String> {
    let lines = log.parts_lines()?;
    if lines.is_empty() {
        println!(
            "The parts of a typed key were not timed: the log has no parts line, as from a build without part timing"
        );
        return Ok(());
    }
    let keys: Vec<TimedPartsOfAKey> = lines
        .iter()
        .filter(|line| line.written_at >= started && line.written_at <= stopped)
        .flat_map(keys_from_each_apply_key_to_the_next)
        .collect();
    if keys.is_empty() {
        println!(
            "The parts of a typed key were not timed: the log has parts lines, but none written while typing holds \
             an {APPLY_KEY}"
        );
        return Ok(());
    }
    println!("| Parts of a typed key, milliseconds | Median | 95 in 100 within |");
    println!("|---|---|---|");
    for row in rows_with_each_after_its_parent(&keys) {
        let times = Sorted::new(keys.iter().map(|key| key.time_spent_in(row)).collect());
        println!(
            "| {} | {:.3} | {:.3} |",
            row_label(row),
            times.median(),
            times.at_rank(0.95)
        );
    }
    let stamps = Sorted::new(
        keys.iter()
            .map(|key| whole_count(key.stamp_count()))
            .collect(),
    );
    println!(
        "\nEach is the sum of a part's runs for one key, or 0 when it did not run, and holds the parts inside it; the \
         parts of a frame after its last {APPLY_KEY} go to that key. Keys with timed parts: {}. Stamps per key: \
         median {:.1}, 95 in 100 within {:.0}",
        keys.len(),
        stamps.median(),
        stamps.at_rank(0.95)
    );
    Ok(())
}
