use crate::checks::Check;
use crate::checks::Violation;
use crate::workspace::Workspace;

const PACKAGES_WITH_LAYER_SWITCHES: [&str; 8] = [
    "host-linux",
    "host-macos",
    "host-ios",
    "host",
    "host-driving",
    "notebook-desktop",
    "notebook-script-driver",
    "notebook-ios-measuring",
];
const LAYER_SWITCHES_FEATURE: &str = "layer-switches";

pub const CHECK: Check = Check {
    name: "layer-switches",
    rule: 31,
    summary: "with no build switch on, nothing in the workspace's build, its tests included, gives the program the \
              switches of frame layers",
    limits: Some(
        "a feature that is off by default, other than the crates' own layer-switches, that turns one of them on",
    ),
    reads_docs: false,
    run,
};

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let graph = workspace.dependency_graph()?;
    Ok(PACKAGES_WITH_LAYER_SWITCHES
        .into_iter()
        .filter(|package| graph.feature_on(package, LAYER_SWITCHES_FEATURE))
        .map(|package| Violation {
            place: format!("{package}/{LAYER_SWITCHES_FEATURE}"),
            message: "rule 31: the workspace's build with each crate's default features gives the program the \
                      switches of frame layers; only the builds of livetree task layer-scenarios, \
                      tools/layer-scenarios-mac.sh, tools/layer-scenarios-simulator.sh and tools/share-iphone.sh \
                      --measuring may turn them on"
                .to_owned(),
        })
        .collect())
}
