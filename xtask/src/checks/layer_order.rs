use crate::checks::{Check, Violation, dependency_place};
use crate::dependency_graph::{Dependency, DependencyKind};
use crate::layers_file::{Layers, Placement};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "layer-order",
    rule: 1,
    summary: "a crate depends only on crates in a lower layer, adapters only by the top layer and tests",
    limits: None,
    reads_docs: false,
    run,
};

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let mut violations: Vec<Violation> = Vec::new();
    for dependency in workspace.dependency_graph()?.member_dependencies() {
        if !dependency.to_member {
            continue;
        }
        let place = dependency_place(&dependency.from, &dependency.to);
        if violations.iter().any(|violation| violation.place == place) {
            continue;
        }
        if let Some(broken) = broken_rule(layers, &dependency) {
            violations.push(Violation {
                place,
                message: format!("rule 1: {broken}"),
            });
        }
    }
    Ok(violations)
}

fn broken_rule(layers: &Layers, dependency: &Dependency) -> Option<String> {
    let (from, to) = (dependency.from.as_str(), dependency.to.as_str());
    let from_placement = layers.placement(from)?;
    let to_placement = layers.placement(to)?;
    let top = layers.top_layer();
    let for_tests = dependency.kind == DependencyKind::Dev;
    match (from_placement, to_placement) {
        (Placement::Layer(from_layer), Placement::Layer(to_layer)) => (to_layer >= from_layer)
            .then(|| {
                format!(
                    "{from} (layer {from_layer}) depends on {to} (layer {to_layer}); \
                 a crate depends only on crates in a lower layer"
                )
            }),
        (Placement::Adapter | Placement::TestOnly, Placement::Layer(to_layer)) => (to_layer >= top)
            .then(|| {
                format!(
                    "{from} depends on {to} (layer {to_layer}); \
                     an adapter or a test-only crate depends only on crates below layer {top}"
                )
            }),
        (_, Placement::Adapter) => {
            let allowed = for_tests
                || from_placement == Placement::Layer(top)
                || matches!(from_placement, Placement::Adapter | Placement::TestOnly);
            (!allowed).then(|| {
                format!("{from} depends on the adapter {to}; an adapter is used only by layer {top} and by tests")
            })
        }
        (_, Placement::TestOnly) => {
            let allowed =
                for_tests || layers.is_tool(from) || from_placement == Placement::TestOnly;
            (!allowed)
                .then(|| format!("{from} depends on {to}, which is used only by tests and tools"))
        }
    }
}
