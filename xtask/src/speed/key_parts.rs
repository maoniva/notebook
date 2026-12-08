use super::logs::{Log, PartsLine};
use super::statistics::{Sorted, whole_count};

const APPLY_KEY: &str = "apply_key";
const STAMP_VALUES: &str = "stamp_values";

/// The parts timed for one key: its `apply_key` and every part after it on its parts line up to the next
/// `apply_key`, each as its place and time in milliseconds.
struct KeyParts(Vec<(String, f64)>);

impl KeyParts {
    fn time_of(&self, place: &str) -> f64 {
        self.0
            .iter()
            .filter(|(each, _)| each == place)
            .map(|(_, time)| time)
            .sum()
    }

    fn stamps(&self) -> usize {
        self.0
            .iter()
            .filter(|(place, _)| place.rsplit('/').next() == Some(STAMP_VALUES))
            .count()
    }
}

/// The keys on a parts line: a key for each `apply_key` placed inside no part, with the parts after it. The parts
/// before the first belong to no key, such as those of a frame no key press led to.
fn keys_on(line: &PartsLine) -> Vec<KeyParts> {
    let mut keys: Vec<KeyParts> = Vec::new();
    for (place, time) in &line.places_and_times {
        if place == APPLY_KEY {
            keys.push(KeyParts(Vec::new()));
        }
        if let Some(key) = keys.last_mut() {
            key.0.push((place.clone(), *time));
        }
    }
    keys
}

fn place_named(place: &str) -> String {
    place.split_once('/').map_or_else(
        || place.to_owned(),
        |(parent, name)| format!("{name} inside {parent}"),
    )
}

/// Prints the median and the 95 in 100 of each part of the keys whose parts lines were written between `started`
/// and `stopped` on the wall clock, by the place the log gives it, in the order the parts first appear, and the
/// stamps per key, or that the parts were not timed when no such line holds a key.
pub fn print_key_parts(log: &Log, started: f64, stopped: f64) -> Result<(), String> {
    let keys: Vec<KeyParts> = log
        .parts_lines()?
        .iter()
        .filter(|line| line.written_at >= started && line.written_at <= stopped)
        .flat_map(keys_on)
        .collect();
    if keys.is_empty() {
        println!(
            "The parts of a typed key were not timed: the log has no parts line for one, as from a build without \
             part timing"
        );
        return Ok(());
    }
    let mut places: Vec<&str> = Vec::new();
    for (place, _) in keys.iter().flat_map(|key| &key.0) {
        if !places.contains(&place.as_str()) {
            places.push(place);
        }
    }
    println!("| Parts of a typed key, milliseconds | Median | 95 in 100 within |");
    println!("|---|---|---|");
    for place in places {
        let times = Sorted::new(keys.iter().map(|key| key.time_of(place)).collect());
        println!(
            "| {} | {:.2} | {:.2} |",
            place_named(place),
            times.median(),
            times.at_rank(0.95)
        );
    }
    let stamps = Sorted::new(keys.iter().map(|key| whole_count(key.stamps())).collect());
    println!(
        "\nEach is the sum of a part's runs for one key, or 0 when it did not run, and holds the parts inside it. \
         Stamps per key: median {:.1}, 95 in 100 within {:.0}",
        stamps.median(),
        stamps.at_rank(0.95)
    );
    Ok(())
}
