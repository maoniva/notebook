use crate::checks::{Check, Violation, dependency_place};
use crate::layers_file::HeavyLibraries;
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "heavy-libraries",
    rule: 3,
    summary: "heavy libraries appear only in the crates layers.toml lets see them",
    limits: None,
    reads_docs: false,
    run,
};

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let graph = workspace.dependency_graph()?;
    let mut violations = Vec::new();
    for member in graph.members() {
        for (library, chain) in graph.libraries_reached(member) {
            let forbidden = layers.heavy.iter().find(|heavy| {
                heavy.contains(&library) && !heavy.crates.iter().any(|allowed| allowed == member)
            });
            if let Some(heavy) = forbidden {
                violations.push(Violation {
                    place: dependency_place(member, &library),
                    message: message(heavy, &chain),
                });
            }
        }
    }
    Ok(violations)
}

fn message(heavy: &HeavyLibraries, chain: &[String]) -> String {
    let (member, library) = (&chain[0], &chain[chain.len() - 1]);
    let how = if chain.len() == 2 {
        format!("{member} depends on {library}")
    } else {
        format!("{member} reaches {library} through {}", chain.join(" -> "))
    };
    format!(
        "rule 3: {how}; the {} libraries appear only in {}",
        heavy.kind,
        heavy.crates.join(", ")
    )
}
