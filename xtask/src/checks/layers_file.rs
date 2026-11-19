use crate::checks::{Check, Violation};
use crate::layers_file::LAYERS_FILE;
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "layers-file",
    rule: 1,
    summary: "layers.toml places every crate of the workspace once and lists no other crate",
    run,
};

const NOTEBOOK_PREFIX: &str = "notebook-";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let members = workspace.dependency_graph()?.members();
    let mut violations = Vec::new();
    let mut report = |place: &str, problem: String| {
        violations.push(Violation {
            place: place.to_owned(),
            message: format!("rule 1: {problem}"),
        });
    };
    let placed: Vec<&String> = layers
        .numbered_layers()
        .iter()
        .flat_map(|(_, crates)| crates)
        .chain(&layers.adapters)
        .chain(&layers.test_only)
        .collect();
    for member in members {
        match placed.iter().filter(|crate_name| **crate_name == member).count() {
            0 => report(member, format!("{member} is a crate of the workspace and {LAYERS_FILE} does not place it")),
            1 => {}
            count => report(member, format!("{LAYERS_FILE} places {member} {count} times")),
        }
    }
    let heavy_crates = layers.heavy.iter().flat_map(|heavy| &heavy.crates);
    let listed = placed.iter().copied().chain(&layers.tools).chain(&layers.kit).chain(heavy_crates);
    for crate_name in listed {
        if !members.contains(crate_name) {
            report(crate_name, format!("{LAYERS_FILE} lists {crate_name}, which is not a crate of the workspace"));
        }
    }
    for tool in &layers.tools {
        if layers.placement(tool).is_some_and(|placement| placement != crate::layers_file::Placement::Layer(layers.top_layer())) {
            report(tool, format!("{tool} is a tool and is not in the top layer, {}", layers.top_layer()));
        }
    }
    for kit in &layers.kit {
        if kit.starts_with(NOTEBOOK_PREFIX) {
            report(kit, format!("{kit} is listed as a kit crate and its name starts with {NOTEBOOK_PREFIX}"));
        }
    }
    violations.dedup();
    Ok(violations)
}
