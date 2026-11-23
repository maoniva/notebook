use crate::checks::{Check, Violation};
use crate::layers_file::{LAYERS_FILE, Layers};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "layer-picture",
    rule: 1,
    summary: "the layer picture in docs/architecture.md matches layers.toml",
    limits: None,
    reads_docs: true,
    run,
};

const ARCHITECTURE_FILE: &str = "docs/architecture.md";
const PICTURE_HEADING: &str = "### Layers";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let text = std::fs::read_to_string(workspace.root().join(ARCHITECTURE_FILE))
        .map_err(|error| format!("cannot read {ARCHITECTURE_FILE}: {error}"))?;
    let picture = find_picture(&text).ok_or_else(|| {
        format!("{ARCHITECTURE_FILE} has no picture in a code block under {PICTURE_HEADING:?}")
    })?;
    let expected = expected_picture(layers);
    if normalized(&picture) == normalized(&expected) {
        return Ok(Vec::new());
    }
    Ok(vec![Violation {
        place: ARCHITECTURE_FILE.to_owned(),
        message: format!(
            "rule 1: the layer picture does not match {LAYERS_FILE}; with spaces aligned as you like, it should read:\n{expected}"
        ),
    }])
}

fn find_picture(text: &str) -> Option<String> {
    let mut lines = text
        .lines()
        .skip_while(|line| line.trim() != PICTURE_HEADING)
        .skip_while(|line| !line.starts_with("```"))
        .skip(1);
    let picture: Vec<&str> = lines
        .by_ref()
        .take_while(|line| !line.starts_with("```"))
        .collect();
    (!picture.is_empty()).then(|| picture.join("\n"))
}

fn expected_picture(layers: &Layers) -> String {
    let mut lines: Vec<String> = layers
        .numbered_layers()
        .iter()
        .rev()
        .map(|(number, crates)| format!("{number}  {}", crates.join("  ")))
        .collect();
    lines.push(String::new());
    lines.push(format!(
        "adapters, used only by layer {} and by tests:",
        layers.top_layer()
    ));
    lines.push(format!("   {}", layers.adapters.join("  ")));
    lines.push(String::new());
    lines.push("used only by tests and tools:".to_owned());
    lines.push(format!("   {}", layers.test_only.join("  ")));
    lines.join("\n")
}

fn normalized(picture: &str) -> Vec<String> {
    picture
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect()
}
