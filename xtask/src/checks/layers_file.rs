use crate::checks::{Check, Violation};
use crate::layers_file::{LAYERS_FILE, Layers, Placement};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "layers-file",
    rule: 1,
    summary: "layers.toml places every crate of the workspace once and lists no other crate",
    limits: None,
    reads_docs: false,
    run,
};

const NOTEBOOK_PREFIX: &str = "notebook-";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let members = workspace.dependency_graph()?.members();
    let problems = [
        placement_problems(layers, members),
        unknown_crate_problems(layers, members),
        tool_and_kit_problems(layers),
    ];
    let mut violations: Vec<Violation> = Vec::new();
    for (place, problem) in problems.into_iter().flatten() {
        let violation = Violation {
            place,
            message: format!("rule 1: {problem}"),
        };
        if !violations.contains(&violation) {
            violations.push(violation);
        }
    }
    Ok(violations)
}

fn placed_crates(layers: &Layers) -> impl Iterator<Item = &String> {
    layers
        .numbered_layers()
        .iter()
        .flat_map(|(_, crates)| crates)
        .chain(&layers.adapters)
        .chain(&layers.test_only)
}

fn placement_problems(layers: &Layers, members: &[String]) -> Vec<(String, String)> {
    let mut problems = Vec::new();
    for member in members {
        match placed_crates(layers)
            .filter(|placed| *placed == member)
            .count()
        {
            0 => problems.push((
                member.clone(),
                format!("{member} is a crate of the workspace and {LAYERS_FILE} does not place it"),
            )),
            1 => {}
            count => problems.push((
                member.clone(),
                format!("{LAYERS_FILE} places {member} {count} times"),
            )),
        }
    }
    problems
}

fn unknown_crate_problems(layers: &Layers, members: &[String]) -> Vec<(String, String)> {
    let heavy_crates = layers.heavy.iter().flat_map(|heavy| &heavy.crates);
    placed_crates(layers)
        .chain(&layers.tools)
        .chain(&layers.kit)
        .chain(heavy_crates)
        .chain(&layers.sync_engine)
        .chain(&layers.screen_crates)
        .chain(&layers.no_blocking_work)
        .chain(&layers.blocking_work)
        .chain(&layers.no_settings)
        .filter(|listed| !members.contains(listed))
        .map(|listed| {
            let problem =
                format!("{LAYERS_FILE} lists {listed}, which is not a crate of the workspace");
            (listed.clone(), problem)
        })
        .collect()
}

fn tool_and_kit_problems(layers: &Layers) -> Vec<(String, String)> {
    let top = layers.top_layer();
    let tools_below_top = layers.tools.iter().filter(|tool| {
        layers
            .placement(tool)
            .is_some_and(|placement| placement != Placement::Layer(top))
    });
    let mut problems: Vec<(String, String)> = tools_below_top
        .map(|tool| {
            (
                tool.clone(),
                format!("{tool} is a tool and is not in the top layer, {top}"),
            )
        })
        .collect();
    for kit in layers
        .kit
        .iter()
        .filter(|kit| kit.starts_with(NOTEBOOK_PREFIX))
    {
        problems.push((
            kit.clone(),
            format!("{kit} is listed as a kit crate and its name starts with {NOTEBOOK_PREFIX}"),
        ));
    }
    problems
}
