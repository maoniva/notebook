use crate::checks::Check;
use crate::checks::Violation;
use crate::workspace::Workspace;

const PART_TIMING_PACKAGE: &str = "part-timing";
const PART_TIMING_SWITCH: &str = "on";

pub const CHECK: Check = Check {
    name: "part-timing-switch",
    rule: 29,
    summary: "with no build switch on, nothing in the workspace's build, its tests included, turns part timing on",
    limits: None,
    reads_docs: false,
    run,
};

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let graph = workspace.dependency_graph()?;
    let switched_on = graph
        .features_on(PART_TIMING_PACKAGE)
        .iter()
        .any(|feature| feature == PART_TIMING_SWITCH);
    Ok(switched_on
        .then(|| Violation {
            place: format!("{PART_TIMING_PACKAGE}/{PART_TIMING_SWITCH}"),
            message: "rule 29: the workspace's build turns part timing on with no build switch on; only \
                      notebook-desktop's feature part-timing, which the speed measurement's build turns on, may \
                      turn it on"
                .to_owned(),
        })
        .into_iter()
        .collect())
}
