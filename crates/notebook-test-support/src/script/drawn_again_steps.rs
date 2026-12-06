use crate::script::steps::{Expectation, ReadStep, Step};
use crate::script::words::Values;

/// The steps that say which views' drawing ran for the last frame, and which views declared a layer in it.
pub const DRAWN_AGAIN_STEPS: &[(&str, ReadStep)] = &[
    ("expect drawn again", |values| {
        read_view_names(values).map(|names| Step::Expect(Expectation::DrawnAgain(names)))
    }),
    ("expect nothing drawn again", |_| {
        Ok(Step::Expect(Expectation::DrawnAgain(Vec::new())))
    }),
    ("expect layers", |values| {
        read_view_names(values).map(|names| Step::Expect(Expectation::Layers(names)))
    }),
];

fn read_view_names(values: &mut Values<'_>) -> Result<Vec<String>, String> {
    let mut names = vec![String::new()];
    for word in values.rest() {
        if word.text == "," && !word.quoted {
            names.push(String::new());
            continue;
        }
        let name = names.last_mut().expect("there is always a name being read");
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(&word.text);
    }
    if names.iter().any(String::is_empty) {
        return Err("expected the names of views, separated by commas, such as \"first button, pressed words\"".to_owned());
    }
    Ok(names)
}
