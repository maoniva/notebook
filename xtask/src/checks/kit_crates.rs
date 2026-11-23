use crate::checks::{Check, Violation, dependency_place};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "kit-crates",
    rule: 2,
    summary: "a kit crate never depends on a notebook- crate",
    limits: None,
    reads_docs: false,
    run,
};

const NOTEBOOK_PREFIX: &str = "notebook-";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let mut violations: Vec<Violation> = Vec::new();
    for dependency in workspace.dependency_graph()?.member_dependencies() {
        let place = dependency_place(&dependency.from, &dependency.to);
        let breaks_rule = dependency.to_member
            && layers.is_kit(&dependency.from)
            && dependency.to.starts_with(NOTEBOOK_PREFIX);
        if breaks_rule && !violations.iter().any(|violation| violation.place == place) {
            violations.push(Violation {
                message: format!(
                    "rule 2: {} is a kit crate and depends on {}; a kit crate never depends on a \
                     {NOTEBOOK_PREFIX} crate",
                    dependency.from, dependency.to
                ),
                place,
            });
        }
    }
    Ok(violations)
}
