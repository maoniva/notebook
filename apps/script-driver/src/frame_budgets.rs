use std::path::Path;
use std::process::ExitCode;

use host_driving::scroll_trace::{MacFrameBudgets, ScrollTrace, hold_to_frame_budgets};

const DRAWING_BUDGET: &str = "mac-frame-drawing";
const REFRESHES_BUDGET: &str = "mac-refreshes-without-a-frame";

/// Reads a trace and prints how its frames stand against the Mac's two budgets for a frame, each given as
/// `<budget>=<limit>`, and fails when it is over either.
pub fn print_frame_budgets(trace_file: &Path, budgets: &[&str]) -> ExitCode {
    let held = read_budgets(budgets).and_then(|budgets| {
        let text = std::fs::read_to_string(trace_file)
            .map_err(|error| format!("{} cannot be read: {error}", trace_file.display()))?;
        let trace = ScrollTrace::from_text(&text)
            .map_err(|error| format!("{}: {error}", trace_file.display()))?;
        Ok((hold_to_frame_budgets(&trace, budgets), budgets))
    });
    let (report, budgets) = match held {
        Ok(held) => held,
        Err(why) => {
            eprintln!("notebook-script-driver: {why}");
            return ExitCode::FAILURE;
        }
    };
    let verdict = |within: bool| if within { "within" } else { "over" };
    println!(
        "{}: {} frames finished, {:.0} in 100 drawn within {:.2} ms, {} {} ms; the slowest {:.2} ms; {} of {} \
         refreshes that wanted a frame got none, {} {} in 100",
        trace_file.display(),
        report.frames_finished,
        budgets.drawing_share * 100.0,
        report.drawing_ms_at_share,
        verdict(report.drawing_within_budget),
        budgets.drawing_within_ms,
        report.slowest_drawing_ms,
        report.refreshes_without_a_frame,
        report.refreshes_wanting_a_frame,
        verdict(report.refreshes_within_budget),
        budgets.refreshes_without_a_frame_share * 100.0,
    );
    if report.drawing_within_budget && report.refreshes_within_budget {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn read_budgets(budgets: &[&str]) -> Result<MacFrameBudgets, String> {
    let limit_of = |wanted: &str| -> Result<Vec<f64>, String> {
        let (_, limit) = budgets
            .iter()
            .filter_map(|budget| budget.split_once('='))
            .find(|(name, _)| *name == wanted)
            .ok_or_else(|| format!("no limit was given for the budget {wanted}"))?;
        limit
            .split('/')
            .map(|number| {
                number.parse::<f64>().map_err(|error| {
                    format!("the limit {limit} of the budget {wanted} cannot be read: {error}")
                })
            })
            .collect()
    };
    if let Some(unknown) = budgets.iter().find(|budget| {
        !budget
            .split_once('=')
            .is_some_and(|(name, _)| [DRAWING_BUDGET, REFRESHES_BUDGET].contains(&name))
    }) {
        return Err(format!(
            "{unknown} is not a budget for a frame, <budget>=<limit>"
        ));
    }
    match (
        limit_of(DRAWING_BUDGET)?.as_slice(),
        limit_of(REFRESHES_BUDGET)?.as_slice(),
    ) {
        (&[count, out_of, milliseconds], &[without, wanting]) => Ok(MacFrameBudgets {
            drawing_share: count / out_of,
            drawing_within_ms: milliseconds,
            refreshes_without_a_frame_share: without / wanting,
        }),
        _ => Err(format!(
            "{DRAWING_BUDGET} is <count>/<out of>/<milliseconds> and {REFRESHES_BUDGET} <count>/<out of>"
        )),
    }
}
