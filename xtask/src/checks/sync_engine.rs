use crate::checks::{Check, Violation, dependency_place};
use crate::layers_file::{Layers, Placement};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "sync-engine",
    rule: 12,
    summary: "only the sync engine's crates, the programs and the test-only crates depend on a crate of the sync engine",
    limits: None,
    reads_docs: false,
    run,
};

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let top = layers.top_layer();
    let mut violations: Vec<Violation> = Vec::new();
    for dependency in workspace.dependency_graph()?.member_dependencies() {
        let (from, to) = (dependency.from.as_str(), dependency.to.as_str());
        let breaks_rule =
            dependency.to_member && layers.is_sync_engine(to) && !may_see_the_engine(layers, from);
        let place = dependency_place(from, to);
        if breaks_rule && !violations.iter().any(|violation| violation.place == place) {
            violations.push(Violation {
                place,
                message: format!(
                    "rule 12: {from} depends on {to}, a crate of the sync engine; only the sync \
                     engine's crates, the programs and tools of layer {top} and the test-only crates \
                     depend on one, and every other crate sees the sync contract"
                ),
            });
        }
    }
    Ok(violations)
}

fn may_see_the_engine(layers: &Layers, crate_name: &str) -> bool {
    layers.is_sync_engine(crate_name)
        || matches!(layers.placement(crate_name), Some(Placement::TestOnly))
        || layers.placement(crate_name) == Some(Placement::Layer(layers.top_layer()))
}
