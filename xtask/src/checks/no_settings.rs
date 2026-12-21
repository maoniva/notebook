use crate::checks::{Check, Violation, dependency_place, how_chain_reaches};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "no-settings",
    rule: 30,
    summary: "the crates that draw and lay out from values given them never depend on notebook-settings",
    limits: None,
    reads_docs: false,
    run,
};

const SETTINGS_CRATE: &str = "notebook-settings";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let graph = workspace.dependency_graph()?;
    let mut violations = Vec::new();
    for member in graph.members() {
        if !layers.no_settings.contains(member) {
            continue;
        }
        for (reached, chain) in graph.members_reached(member) {
            if reached == SETTINGS_CRATE {
                violations.push(Violation {
                    place: dependency_place(member, SETTINGS_CRATE),
                    message: format!(
                        "rule 30: {}; layers.toml lists {member} under no-settings, so it takes values \
                         notebook-app makes from the settings in effect",
                        how_chain_reaches(&chain)
                    ),
                });
            }
        }
    }
    Ok(violations)
}
