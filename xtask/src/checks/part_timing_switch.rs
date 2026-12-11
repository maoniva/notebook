use crate::checks::Check;
use crate::checks::Violation;
use crate::workspace::Workspace;

const PART_TIMING_PACKAGE: &str = "part-timing";
const PART_TIMING_SWITCH: &str = "on";

pub const CHECK: Check = Check {
    name: "part-timing-switch",
    rule: 29,
    summary: "with no build switch on, nothing in the workspace's build, its tests included, turns part timing on",
    limits: Some(
        "a feature of a crate other than notebook-desktop, interface-kit, host-shared, host-linux and notebook-app that is off \
         by default and turns part timing on",
    ),
    reads_docs: false,
    run,
};

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    Ok(workspace
        .dependency_graph()?
        .feature_on(PART_TIMING_PACKAGE, PART_TIMING_SWITCH)
        .then(|| Violation {
            place: format!("{PART_TIMING_PACKAGE}/{PART_TIMING_SWITCH}"),
            message: "rule 29: the workspace's build with each crate's default features turns part timing on; \
                      only a feature that is off by default, such as notebook-desktop's part-timing, which the speed \
                      measurement's build turns on, or interface-kit's, host-shared's, host-linux's and notebook-app's part-timing, \
                      which only verify's runs of their tests turn on, may turn it on"
                .to_owned(),
        })
        .into_iter()
        .collect())
}
