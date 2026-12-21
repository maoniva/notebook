use crate::checks::{Check, Violation, dependency_place};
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
    let mut violations: Vec<Violation> = Vec::new();
    for dependency in workspace.dependency_graph()?.member_dependencies() {
        let from = &dependency.from;
        let place = dependency_place(from, &dependency.to);
        let breaks_rule = dependency.to == SETTINGS_CRATE && layers.no_settings.contains(from);
        if breaks_rule && !violations.iter().any(|violation| violation.place == place) {
            violations.push(Violation {
                message: format!(
                    "rule 30: {from} depends on {SETTINGS_CRATE}; layers.toml lists it under no-settings, so it \
                     takes values notebook-app makes from the settings in effect"
                ),
                place,
            });
        }
    }
    Ok(violations)
}
