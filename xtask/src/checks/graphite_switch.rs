use crate::checks::Check;
use crate::checks::Violation;
use crate::workspace::Workspace;

/// The Skia packages whose feature `graphite` builds Skia with Graphite in place of Ganesh.
const SKIA_PACKAGES: [&str; 2] = ["skia-safe", "skia-bindings"];
const GRAPHITE_FEATURE: &str = "graphite";

pub const CHECK: Check = Check {
    name: "graphite-switch",
    rule: 3,
    summary: "with no build switch on, nothing in the workspace's build turns on Skia's Graphite",
    limits: None,
    reads_docs: false,
    run,
};

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let graph = workspace.dependency_graph()?;
    Ok(SKIA_PACKAGES
        .into_iter()
        .filter(|package| {
            graph
                .features_on(package)
                .iter()
                .any(|feature| feature == GRAPHITE_FEATURE)
        })
        .map(|package| Violation {
            place: format!("{package}/{GRAPHITE_FEATURE}"),
            message: "rule 3: the workspace's build turns on Skia's Graphite with no build switch on; only the \
                      Graphite comparison's features graphite-vulkan and graphite-metal may turn it on \
                      (docs/open-questions/0013-graphite.md)"
                .to_owned(),
        })
        .collect())
}
