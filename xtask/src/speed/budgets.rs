use std::path::Path;

/// The document that holds the speed budgets, under the root.
pub const ARCHITECTURE_FILE: &str = "docs/architecture.md";
const BUDGETS_HEADING: &str = "## Speed budgets";
const NOT_HELD: &str = "not held";

/// A budget of a share: at most `count` in `out_of` beyond `milliseconds`, or at least `count` in `out_of`
/// within it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShareBudget {
    /// How many.
    pub count: f64,
    /// Out of how many.
    pub out_of: f64,
    /// The time that splits the measurements.
    pub milliseconds: f64,
}

impl ShareBudget {
    /// The share as a fraction.
    pub fn fraction(&self) -> f64 {
        self.count / self.out_of
    }
}

/// The budget in the row whose first cell starts with `row`, written `<number> ms`.
pub fn milliseconds(root: &Path, row: &str) -> Result<f64, String> {
    let cell = budget_cell(root, row)?;
    let words: Vec<&str> = cell.split_whitespace().collect();
    match words.as_slice() {
        [number, "ms", ..] => number.parse().ok(),
        _ => None,
    }
    .ok_or_else(|| unreadable(row, &cell, "<number> ms"))
}

/// The budget in the row whose first cell starts with `row`, written `<number> pixels`.
pub fn pixels(root: &Path, row: &str) -> Result<u64, String> {
    let cell = budget_cell(root, row)?;
    let words: Vec<&str> = cell.split_whitespace().collect();
    match words.as_slice() {
        [number, "pixels" | "pixels:" | "pixels,", ..] => number.parse().ok(),
        _ => None,
    }
    .ok_or_else(|| unreadable(row, &cell, "<number> pixels"))
}

/// The budget in the row whose first cell starts with `row`, written `<number> frames`.
pub fn frames(root: &Path, row: &str) -> Result<u64, String> {
    let cell = budget_cell(root, row)?;
    let words: Vec<&str> = cell.split_whitespace().collect();
    match words.as_slice() {
        [number, "frames" | "frame" | "frames:" | "frames,", ..] => number.parse().ok(),
        _ => None,
    }
    .ok_or_else(|| unreadable(row, &cell, "<number> frames"))
}

/// The budget in the row whose first cell starts with `row`, written `at most <count> frame in <out of> over
/// <number> ms`.
pub fn slow_frame_share(root: &Path, row: &str) -> Result<ShareBudget, String> {
    let cell = budget_cell(root, row)?;
    let words: Vec<&str> = cell.split_whitespace().collect();
    match words.as_slice() {
        [
            "at",
            "most",
            count,
            "frame" | "frames",
            "in",
            out_of,
            "over",
            number,
            "ms",
            ..,
        ] => share(count, out_of, number),
        _ => None,
    }
    .ok_or_else(|| {
        unreadable(
            row,
            &cell,
            "at most <count> frame in <out of> over <number> ms",
        )
    })
}

/// The budget in the row whose first cell starts with `row`, written `<count> in <out of> within <number> ms`.
pub fn share_within(root: &Path, row: &str) -> Result<ShareBudget, String> {
    let cell = budget_cell(root, row)?;
    let words: Vec<&str> = cell
        .split_whitespace()
        .map(|word| word.trim_end_matches([',', ':']))
        .collect();
    match words.as_slice() {
        [count, "in", out_of, "within", number, "ms", ..] => share(count, out_of, number),
        _ => None,
    }
    .ok_or_else(|| unreadable(row, &cell, "<count> in <out of> within <number> ms"))
}

fn share(count: &str, out_of: &str, number: &str) -> Option<ShareBudget> {
    let budget = ShareBudget {
        count: count.parse().ok()?,
        out_of: out_of.parse().ok()?,
        milliseconds: number.parse().ok()?,
    };
    (budget.out_of > 0.0).then_some(budget)
}

fn unreadable(row: &str, cell: &str, form: &str) -> String {
    format!("the budget of \"{row}\" in {ARCHITECTURE_FILE} reads \"{cell}\", not \"{form}\"")
}

/// The issue that the row whose first cell starts with `row` names as a budget known not to hold, written
/// `(not held, #<issue>)` at the end of its budget, or none.
pub fn not_held_issue(root: &Path, row: &str) -> Result<Option<u32>, String> {
    Ok(split_not_held(row, &marked_budget_cell(root, row)?)?.1)
}

fn split_not_held<'cell>(row: &str, cell: &'cell str) -> Result<(&'cell str, Option<u32>), String> {
    if !cell.contains(NOT_HELD) {
        return Ok((cell, None));
    }
    cell.strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(&format!(" ({NOT_HELD}, #")))
        .and_then(|(budget, issue)| Some((budget, Some(issue.parse().ok()?))))
        .ok_or_else(|| {
            format!(
                "the budget of \"{row}\" in {ARCHITECTURE_FILE} says \"{NOT_HELD}\" but not as \"({NOT_HELD}, \
                 #<issue>)\" at its end"
            )
        })
}

fn budget_cell(root: &Path, row: &str) -> Result<String, String> {
    let cell = marked_budget_cell(root, row)?;
    Ok(split_not_held(row, &cell)?.0.to_owned())
}

fn marked_budget_cell(root: &Path, row: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(root.join(ARCHITECTURE_FILE))
        .map_err(|error| format!("cannot read {ARCHITECTURE_FILE}: {error}"))?;
    text.lines()
        .skip_while(|line| line.trim() != BUDGETS_HEADING)
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter_map(|line| {
            let cells: Vec<&str> = line
                .trim()
                .strip_prefix('|')?
                .split('|')
                .map(str::trim)
                .collect();
            Some((cells.first().copied()?, cells.get(1).copied()?))
        })
        .find(|(what, _)| what.starts_with(row))
        .map(|(_, budget)| budget.to_owned())
        .ok_or_else(|| {
            format!("{ARCHITECTURE_FILE} has no row starting \"{row}\" under \"{BUDGETS_HEADING}\"")
        })
}
