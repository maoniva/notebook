use super::logs::{Log, PartsLine, TimedPart, WallClockStretch};
use super::statistics::{Sorted, whole_count};

const APPLY_KEY: &str = "apply_key";
const STAMP_VALUES: &str = "stamp_values";

#[derive(Clone, Debug, PartialEq)]
struct PlaceUnderParents(Vec<String>);

impl PlaceUnderParents {
    fn at_the_top(name: &str) -> Self {
        Self(vec![name.to_owned()])
    }

    fn under(&self, name: &str) -> Self {
        let mut names_from_the_top = self.0.clone();
        names_from_the_top.push(name.to_owned());
        Self(names_from_the_top)
    }

    fn name(&self) -> &str {
        &self.0[self.0.len() - 1]
    }

    fn parent(&self) -> Option<Self> {
        (self.0.len() > 1).then(|| Self(self.0[..self.0.len() - 1].to_vec()))
    }

    fn is_at_or_under(&self, place: &Self) -> bool {
        self.0.starts_with(&place.0)
    }

    fn label(&self) -> String {
        self.0
            .iter()
            .rev()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" inside ")
    }
}

struct TimedRunAtAPlace {
    place: PlaceUnderParents,
    took: f64,
}

struct TimedPartsOfAKey(Vec<TimedRunAtAPlace>);

impl TimedPartsOfAKey {
    fn time_spent_in(&self, place: &PlaceUnderParents) -> f64 {
        self.0
            .iter()
            .filter(|run| &run.place == place)
            .fold(0.0, |sum, run| sum + run.took)
    }

    fn stamp_count(&self) -> usize {
        self.0
            .iter()
            .filter(|run| run.place.name() == STAMP_VALUES)
            .count()
    }

    fn add_under_the_latest_run_of_its_parent(&mut self, part: &TimedPart) {
        let place = part.parent.as_ref().map_or_else(
            || PlaceUnderParents::at_the_top(&part.name),
            |parent| {
                self.0
                    .iter()
                    .rev()
                    .find(|earlier| earlier.place.name() == parent)
                    .map_or_else(
                        || PlaceUnderParents::at_the_top(parent),
                        |earlier| earlier.place.clone(),
                    )
                    .under(&part.name)
            },
        );
        self.0.push(TimedRunAtAPlace {
            place,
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

fn rows_with_each_after_its_parent(keys: &[TimedPartsOfAKey]) -> Vec<&PlaceUnderParents> {
    let mut rows: Vec<&PlaceUnderParents> = Vec::new();
    for run in keys.iter().flat_map(|key| &key.0) {
        if rows.contains(&&run.place) {
            continue;
        }
        let row_index = run
            .place
            .parent()
            .and_then(|parent| rows.iter().rposition(|row| row.is_at_or_under(&parent)))
            .map_or(rows.len(), |last_at_or_under_the_parent| {
                last_at_or_under_the_parent + 1
            });
        rows.insert(row_index, &run.place);
    }
    rows
}

/// Prints the median and the 95 in 100 of each part of the keys whose parts lines were written in `typing`, each
/// under the run of its parent it ran inside, and the stamps per key, or that the parts were not timed when no such
/// line holds a key.
pub fn print_key_parts(log: &Log, typing: WallClockStretch) -> Result<(), String> {
    let lines = log.parts_lines()?;
    if lines.is_empty() {
        println!(
            "The parts of a typed key were not timed: the log has no parts line, as from a build without part timing"
        );
        return Ok(());
    }
    let keys: Vec<TimedPartsOfAKey> = lines
        .iter()
        .filter(|line| typing.holds_with_its_stop(line.written_at))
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
            row.label(),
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
