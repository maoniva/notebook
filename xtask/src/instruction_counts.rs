mod baseline;
mod measuring;
mod rule;

use std::path::Path;
use std::process::ExitCode;

use baseline::{BASELINE_FILE, Baseline, Baselines};
use rule::{
    GROWTH_ALLOWED_AFTER_A_MERGE_HUNDREDTHS_OF_A_PERCENT, GROWTH_ALLOWED_HUNDREDTHS_OF_A_PERCENT,
    GROWTH_ALLOWED_IN_A_CHANGE_HUNDREDTHS_OF_A_PERCENT, change_hundredths, change_words,
    percentage_words,
};

/// The usage of `cargo xtask instruction-counts`.
pub fn usage() -> String {
    format!(
        "usage: cargo xtask instruction-counts [--runs <n>] [--measured <file>] [--against <file>] \
         [--base-baseline <file>] [--after-merge] [--save <file>] [--write <reason>]\n  \
         counts each script of {} under Callgrind and fails when a count grows past its baseline in {BASELINE_FILE};\n  \
         a count that moved past the allowance, up or down, is counted twice more, and the middle one stands;\n  \
         --runs counts each <n> times and prints the spread, holding the middle run to the baseline, and counts none again;\n  \
         --measured takes the counts from a file of \"<interaction> <instructions>\" lines, or of the lines this \
         prints for each count, in place of Callgrind;\n  \
         --against holds each count to the count in a file of the base's counts, in the same lines, in place of its \
         baseline, unless this change set its baseline to another count or reason than the --base-baseline file, \
         the baseline file as the base holds it, gives it, and the count is within the allowance of the new baseline;\n  \
         --after-merge, with --against, allows each count the growth a merge may bring, which is more than a change's;\n  \
         --save writes the counts to a file of \"<interaction> <instructions>\" lines, whether or not they pass;\n  \
         --write sets each baseline its count moved past, up or down, to the count, with the reason\n",
        measuring::SCRIPTS_FOLDER
    )
}

#[derive(Debug, Default)]
struct Arguments {
    runs: Option<usize>,
    measured: Option<String>,
    against: Option<String>,
    base_baseline: Option<String>,
    after_merge: bool,
    save: Option<String>,
    write: Option<String>,
}

fn read_arguments(arguments: &[String]) -> Option<Arguments> {
    let mut read = Arguments::default();
    let mut words = arguments.iter();
    while let Some(word) = words.next() {
        if word == "--after-merge" {
            read.after_merge = true;
            continue;
        }
        let value = words.next()?;
        match word.as_str() {
            "--runs" => read.runs = Some(value.parse().ok().filter(|runs| *runs > 0)?),
            "--measured" => read.measured = Some(value.clone()),
            "--against" => read.against = Some(value.clone()),
            "--base-baseline" => read.base_baseline = Some(value.clone()),
            "--save" => read.save = Some(value.clone()),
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
    if arguments.after_merge && arguments.against.is_none() {
        return Err(
            "--after-merge says how far a count may grow past its base's, so it needs --against"
                .to_owned(),
        );
    }
    let mut baselines = Baselines::read(root)?;
    let base_counts = match &arguments.against {
        Some(file) => read_measured(&root.join(file))?,
        None => Vec::new(),
    };
    let counts = match (&arguments.measured, arguments.runs) {
        (Some(_), Some(_)) => {
            return Err("--runs counts under Callgrind, so it takes no --measured file".to_owned());
        }
        (Some(file), None) => read_measured(&root.join(file))?,
        (None, Some(runs)) => measured(root, runs)?,
        (None, None) => {
            let counted_once = measured(root, 1)?;
            moved_counted_again(root, counted_once, &baselines, &base_counts)?
        }
    };
    if let Some(file) = &arguments.save {
        save(&root.join(file), &counts)?;
    }
    if let Some(reason) = &arguments.write {
        write_moved(root, &mut baselines, &counts, &base_counts, reason)?;
    }
    let base_baselines = match &arguments.base_baseline {
        Some(file) => Some(Baselines::read_file(&root.join(file), file)?),
        None => None,
    };
    let base = BaseCommit {
        counts: &base_counts,
        baselines: base_baselines.as_ref(),
        merged: arguments.after_merge,
    };
    let uncounted_allowed = arguments.write.is_some();
    Ok(judged(&baselines, &counts, &base, uncounted_allowed))
}

struct BaseCommit<'a> {
    counts: &'a [(String, u64)],
    baselines: Option<&'a Baselines>,
    merged: bool,
}

impl BaseCommit<'_> {
    fn gives_another_baseline(&self, baseline: &Baseline) -> bool {
        self.baselines.is_some_and(|baselines| {
            baselines.of(&baseline.interaction).is_none_or(|line| {
                line.instructions != baseline.instructions || line.reason != baseline.reason
            })
        })
    }
}

fn save(file: &Path, counts: &[(String, u64)]) -> Result<(), String> {
    let lines: Vec<String> = (counts.iter())
        .map(|(interaction, count)| format!("{interaction} {count}"))
        .collect();
    let text = lines.join("\n") + "\n";
    std::fs::write(file, text)
        .map_err(|error| format!("{} cannot be written: {error}", file.display()))
}

fn base_count_of(base_counts: &[(String, u64)], interaction: &str) -> Option<u64> {
    (base_counts.iter())
        .find(|(counted, _)| counted == interaction)
        .map(|(_, count)| *count)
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

fn moved_counted_again(
    root: &Path,
    counted_once: Vec<(String, u64)>,
    baselines: &Baselines,
    base_counts: &[(String, u64)],
) -> Result<Vec<(String, u64)>, String> {
    let moved_from = |interaction: &str, count: u64| {
        base_count_of(base_counts, interaction).map_or_else(
            || {
                (baselines.of(interaction))
                    .map(|baseline| baseline.instructions)
                    .filter(|was| rule::moved_past_the_allowance(*was, count))
            },
            |base| rule::moved_past_a_changes_allowance(base, count).then_some(base),
        )
    };
    let moved: Vec<String> = (counted_once.iter())
        .filter(|(interaction, count)| moved_from(interaction, *count).is_some())
        .map(|(interaction, _)| interaction.clone())
        .collect();
    let mut counted_again = measuring::count_runs(root, &moved, 2)?.into_iter();
    let mut counts = Vec::new();
    for (interaction, first) in counted_once {
        let Some(from) = moved_from(&interaction, first) else {
            counts.push((interaction, first));
            continue;
        };
        let (_, mut runs) = counted_again
            .next()
            .ok_or_else(|| format!("{interaction} was not counted again"))?;
        runs.sort_unstable();
        println!(
            "{interaction} moved to {first} instructions, {} from {from}, so it was counted twice more: {} and {}; the \
             middle one stands",
            change_words(from, first),
            runs[0],
            runs[1]
        );
        runs.push(first);
        runs.sort_unstable();
        counts.push((interaction, runs[1]));
    }
    Ok(counts)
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
    base_counts: &[(String, u64)],
    reason: &str,
) -> Result<(), String> {
    baselines.baselines.retain(|baseline| {
        counts
            .iter()
            .any(|(interaction, _)| *interaction == baseline.interaction)
            || measuring::script(root, &baseline.interaction).exists()
    });
    for (interaction, count) in counts {
        let moved = baselines
            .of(interaction)
            .is_none_or(|baseline| rule::moved_past_the_allowance(baseline.instructions, *count))
            || base_count_of(base_counts, interaction)
                .is_some_and(|base| rule::grew_past_a_changes_allowance(base, *count));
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

fn judged(
    baselines: &Baselines,
    counts: &[(String, u64)],
    base: &BaseCommit,
    uncounted_allowed: bool,
) -> bool {
    let mut failures = Vec::new();
    for (interaction, count) in counts {
        let Some(baseline) = baselines.of(interaction) else {
            println!("{interaction}: {count} instructions, with no baseline");
            failures.push(format!(
                "{interaction} has no baseline: add the line \"{interaction} | {count} | <why>\" to {BASELINE_FILE}"
            ));
            continue;
        };
        let failure = base_count_of(base.counts, interaction).map_or_else(
            || judged_against_baseline(interaction, *count, baseline.instructions),
            |base_count| judged_against_base(*count, base_count, baseline, base),
        );
        failures.extend(failure);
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

fn judged_against_baseline(interaction: &str, count: u64, was: u64) -> Option<String> {
    println!(
        "{interaction}: {count} instructions, {} on its baseline of {was}",
        change_words(was, count)
    );
    rule::grew_past_the_allowance(was, count).then(|| {
        format!(
            "{interaction} grew to {count} instructions, {} over its baseline of {was}, past the {} allowed: make it \
             do less, or raise its baseline in {BASELINE_FILE} with the reason it grew",
            percentage_words(change_hundredths(was, count)),
            percentage_words(GROWTH_ALLOWED_HUNDREDTHS_OF_A_PERCENT)
        )
    })
}

fn judged_against_base(
    count: u64,
    base_count: u64,
    baseline: &Baseline,
    base: &BaseCommit,
) -> Option<String> {
    let (interaction, was) = (&baseline.interaction, baseline.instructions);
    println!(
        "{interaction}: {count} instructions, {} on its base's {base_count}, {} on its baseline of {was}",
        change_words(base_count, count),
        change_words(was, count)
    );
    let (grew_past_it, allowed, whose) = if base.merged {
        (
            rule::grew_past_a_merges_allowance(base_count, count),
            GROWTH_ALLOWED_AFTER_A_MERGE_HUNDREDTHS_OF_A_PERCENT,
            "a merge",
        )
    } else {
        (
            rule::grew_past_a_changes_allowance(base_count, count),
            GROWTH_ALLOWED_IN_A_CHANGE_HUNDREDTHS_OF_A_PERCENT,
            "a change",
        )
    };
    let baseline_set_to_cover_it =
        base.gives_another_baseline(baseline) && !rule::grew_past_the_allowance(was, count);
    (grew_past_it && !baseline_set_to_cover_it).then(|| {
        format!(
            "{interaction} grew to {count} instructions, {} over its base's {base_count}, past the {} {whose} may add: \
             make it do less, or set its baseline in {BASELINE_FILE} to the count, with the reason it grew",
            percentage_words(change_hundredths(base_count, count)),
            percentage_words(allowed)
        )
    })
}
