use std::fmt::Write as _;

use super::{
    MAC_COLD_OPEN_AFTER_INSTALL_MILLISECONDS, MAC_COLD_OPEN_LATER_LAUNCH_MILLISECONDS,
    MAC_FRAME_DRAWING, MAC_REFRESHES_WITHOUT_A_FRAME, MAC_SCROLLING_BOUNCE_DRAWN_WITHIN_POINTS,
    MAC_SCROLLING_FRAMES_DRAWING_NO_BLOCKS, MAC_SCROLLING_LATE_FRAMES, Machine,
    SIMULATOR_FRAME_DRAWING, SIMULATOR_REFRESHES_WITHOUT_A_FRAME, SpeedBudget,
};

struct PrintedBudget {
    name: &'static str,
    measures: &'static str,
    held_on: &'static [Machine],
    limit: String,
}

impl PrintedBudget {
    fn of<Limit: ToString>(budget: &SpeedBudget<Limit>) -> Self {
        Self {
            name: budget.name,
            measures: budget.measures,
            held_on: budget.held_on,
            limit: budget.limit.to_string(),
        }
    }
}

fn printed_budgets() -> [PrintedBudget; 9] {
    [
        PrintedBudget::of(&MAC_SCROLLING_LATE_FRAMES),
        PrintedBudget::of(&MAC_SCROLLING_FRAMES_DRAWING_NO_BLOCKS),
        PrintedBudget::of(&MAC_SCROLLING_BOUNCE_DRAWN_WITHIN_POINTS),
        PrintedBudget::of(&MAC_FRAME_DRAWING),
        PrintedBudget::of(&MAC_REFRESHES_WITHOUT_A_FRAME),
        PrintedBudget::of(&MAC_COLD_OPEN_AFTER_INSTALL_MILLISECONDS),
        PrintedBudget::of(&MAC_COLD_OPEN_LATER_LAUNCH_MILLISECONDS),
        PrintedBudget::of(&SIMULATOR_FRAME_DRAWING),
        PrintedBudget::of(&SIMULATOR_REFRESHES_WITHOUT_A_FRAME),
    ]
}

/// The budget named with its limit, `<name>=<limit>`, as `cargo xtask speed-budget <name>` prints it for a script
/// to hand to the program that measures.
pub fn printed_budget(name: &str) -> Option<String> {
    printed_budgets()
        .into_iter()
        .find(|budget| budget.name == name)
        .map(|budget| format!("{}={}", budget.name, budget.limit))
}

/// The usage of `cargo xtask speed-budget`, with each budget it prints.
pub fn usage() -> String {
    let mut usage = "usage: cargo xtask speed-budget <budget>\n\nbudgets:\n".to_owned();
    for budget in printed_budgets() {
        let machines: Vec<&str> = budget
            .held_on
            .iter()
            .map(|machine| machine.words())
            .collect();
        writeln!(
            usage,
            "  {}: {}, held on {}; {}",
            budget.name,
            budget.limit,
            machines.join(" and "),
            budget.measures
        )
        .unwrap_or_default();
    }
    usage
}
