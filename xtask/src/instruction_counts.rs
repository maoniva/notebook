mod baseline;
mod measuring;
mod rule;

use std::path::Path;
use std::process::ExitCode;

use baseline::{BASELINE_FILE, Baseline, Baselines};
use rule::{
    GROWTH_ALLOWED_HUNDREDTHS_OF_A_PERCENT, SHRINK_ALLOWED_HUNDREDTHS_OF_A_PERCENT, Standing,
    change_hundredths, change_words, percentage_words,
};

/// The usage of `cargo xtask instruction-counts`.
pub fn usage() -> String {
    format!(
        "usage: cargo xtask instruction-counts [--runs <n>] [--measured <file>] [--write <reason>]\n  \
         counts each script of {} under Callgrind and fails when a count moves past its baseline in {BASELINE_FILE};\n  \
         --runs counts each <n> times and prints the spread, holding the middle run to the baseline;\n  \
         --measured takes the counts from a file of \"<interaction> <instructions>\" lines, or of the lines this \
         prints for each count, in place of Callgrind;\n  \
         --write sets each baseline the count moved past to the count, with the reason\n",
        measuring::SCRIPTS_FOLDER
    )
}

#[derive(Debug, Default)]
struct Arguments {
    runs: Option<usize>,
    measured: Option<String>,
    write: Option<String>,
}

fn read_arguments(arguments: &[String]) -> Option<Arguments> {
    let mut read = Arguments::default();
    let mut words = arguments.iter();
    while let Some(word) = words.next() {
        let value = words.next()?;
        match word.as_str() {
            "--runs" => read.runs = Some(value.parse().ok().filter(|runs| *runs > 0)?),
            "--measured" => read.measured = Some(value.clone()),
            "--write" => read.write = Some(value.clone()),
            _ => return None,
        }
    }
    Some(read)
}

/// Runs `cargo xtask instruction-counts` with the arguments after its name: counts the instructions of each user
/// interaction on the test host under Callgrind, or reads them from a file, and holds each count to its baseline in
/// [`baseline::BASELINE_FILE`] by the rule of [`rule`].
pub fn run(root: &Path, arguments: &[String]) -> ExitCode {
    let Some(arguments) = read_arguments(arguments) else {
        eprint!("{}", usage());
        return ExitCode::from(2);
    };
    match counted_and_judged(root, &arguments) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn counted_and_judged(root: &Path, arguments: &Arguments) -> Result<bool, String> {
    let mut baselines = Baselines::read(root)?;
    let counts = match (&arguments.measured, arguments.runs) {
        (Some(_), Some(_)) => {
            return Err("--runs counts under Callgrind, so it takes no --measured file".to_owned());
        }
        (Some(file), None) => read_measured(&root.join(file))?,
        (None, runs) => measured(root, runs.unwrap_or(1))?,
    };
    if let Some(reason) = &arguments.write {
        write_moved(root, &mut baselines, &counts, reason)?;
    }
    let uncounted_allowed = arguments.write.is_some();
    Ok(judged(&baselines, &counts, uncounted_allowed))
}

fn measured(root: &Path, runs: usize) -> Result<Vec<(String, u64)>, String> {
    measuring::build_script_program(root)?;
    let interactions = measuring::interactions(root)?;
    let counted = measuring::count_runs(root, &interactions, runs)?;
    Ok(counted
        .into_iter()
        .map(|(interaction, mut counts)| {
            counts.sort_unstable();
            if runs > 1 {
                let (least, most) = (counts[0], counts[counts.len() - 1]);
                println!(
                    "{interaction}: {runs} runs from {least} to {most} instructions, a spread of {}",
                    percentage_words(change_hundredths(least, most))
                );
            }
            (interaction, counts[counts.len() / 2])
        })
        .collect())
}

fn read_measured(file: &Path) -> Result<Vec<(String, u64)>, String> {
    let text = std::fs::read_to_string(file)
        .map_err(|error| format!("{} cannot be read: {error}", file.display()))?;
    (1..)
        .zip(text.lines())
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(number, line)| {
            let mut words = line.split_whitespace();
            let interaction = words.next().map(|word| word.strip_suffix(':').unwrap_or(word));
            match (interaction, words.next().map(str::parse), words.next()) {
                (Some(interaction), Some(Ok(count)), None | Some("instructions" | "instructions,")) => {
                    Ok((interaction.to_owned(), count))
                }
                _ => Err(format!(
                    "{}:{number}: expected \"<interaction> <instructions>\", or a line the job prints, \
                     \"<interaction>: <instructions> instructions, ...\"",
                    file.display()
                )),
            }
        })
        .collect()
}

fn write_moved(
    root: &Path,
    baselines: &mut Baselines,
    counts: &[(String, u64)],
    reason: &str,
) -> Result<(), String> {
    baselines.baselines.retain(|baseline| {
        counts
            .iter()
            .any(|(interaction, _)| *interaction == baseline.interaction)
            || measuring::script(root, &baseline.interaction).exists()
    });
    for (interaction, count) in counts {
        let moved = baselines.of(interaction).is_none_or(|baseline| {
            rule::standing(baseline.instructions, *count) != Standing::Within
        });
        if moved {
            baselines.set(Baseline {
                interaction: interaction.clone(),
                instructions: *count,
                reason: reason.to_owned(),
            });
        }
    }
    baselines.write(root)
}

fn judged(baselines: &Baselines, counts: &[(String, u64)], uncounted_allowed: bool) -> bool {
    let mut failures = Vec::new();
    for (interaction, count) in counts {
        let Some(baseline) = baselines.of(interaction) else {
            println!("{interaction}: {count} instructions, with no baseline");
            failures.push(format!(
                "{interaction} has no baseline: add the line \"{interaction} | {count} | <why>\" to {BASELINE_FILE}"
            ));
            continue;
        };
        let was = baseline.instructions;
        println!(
            "{interaction}: {count} instructions, {} on its baseline of {was}",
            change_words(was, *count)
        );
        let change = percentage_words(change_hundredths(was, *count));
        match rule::standing(was, *count) {
            Standing::Within => {}
            Standing::Grown => failures.push(format!(
                "{interaction} grew to {count} instructions, {change} over its baseline of {was}, past the {} \
                 allowed: make it do less, or raise its baseline in {BASELINE_FILE} with the reason it grew",
                percentage_words(GROWTH_ALLOWED_HUNDREDTHS_OF_A_PERCENT.unsigned_abs())
            )),
            Standing::Shrunk => failures.push(format!(
                "{interaction} shrank to {count} instructions, {change} under its baseline of {was}, past the {} \
                 allowed: lower its baseline in {BASELINE_FILE} to {count}, with the reason it shrank",
                percentage_words(SHRINK_ALLOWED_HUNDREDTHS_OF_A_PERCENT.unsigned_abs())
            )),
        }
    }
    for baseline in &baselines.baselines {
        if !uncounted_allowed
            && !counts
                .iter()
                .any(|(interaction, _)| *interaction == baseline.interaction)
        {
            failures.push(format!(
                "{} has a baseline but no count: remove its line from {BASELINE_FILE}, or bring back its script",
                baseline.interaction
            ));
        }
    }
    if !failures.is_empty() {
        println!();
        for failure in &failures {
            println!("{failure}");
        }
    }
    failures.is_empty()
}
