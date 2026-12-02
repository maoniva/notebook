use std::collections::BTreeMap;
use std::path::Path;

const IMAGE_EXPECTATIONS: [&str; 2] = ["expect frame like ", "expect over the selection like "];

fn scripts_of_each_stored_image() -> BTreeMap<String, Vec<String>> {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts");
    let mut scripts_of_image: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for entry in std::fs::read_dir(scripts).expect("the scripts folder is read") {
        let path = entry.expect("a script's entry is read").path();
        if path
            .extension()
            .is_none_or(|extension| extension != "script")
        {
            continue;
        }
        let script = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("a script's name is text")
            .to_owned();
        let text = std::fs::read_to_string(&path).expect("the script is read");
        for line in text.lines().map(str::trim) {
            let Some(image) = IMAGE_EXPECTATIONS
                .iter()
                .find_map(|expectation| line.strip_prefix(expectation))
            else {
                continue;
            };
            let scripts = scripts_of_image.entry(image.trim().to_owned()).or_default();
            if !scripts.contains(&script) {
                scripts.push(script.clone());
            }
        }
    }
    scripts_of_image
}

#[test]
fn no_two_scripts_share_a_stored_image() {
    let shared: Vec<String> = scripts_of_each_stored_image()
        .into_iter()
        .filter(|(_, scripts)| scripts.len() > 1)
        .map(|(image, mut scripts)| {
            scripts.sort();
            format!("{image} is the stored image of {}", scripts.join(", "))
        })
        .collect();

    assert_eq!(shared, Vec::<String>::new());
}
