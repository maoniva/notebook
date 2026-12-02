use crate::fixture::{ALLOW_HINT, small_workspace};

const NOT_CHECKED: &str = "  not checked: closures\n";
const WHY: &str = "a tuple passed as one parameter gets round the limit of 5 parameters; take a struct, or the \
                   values as separate parameters";

#[test]
fn a_tuple_pattern_or_tuple_type_parameter_fails_naming_the_file_line_and_function() {
    let outcome = small_workspace("tuple_parameters_found")
        .file(
            "crates/notebook-view/src/lib.rs",
            "pub fn place((x, y): (f32, f32)) -> f32 {\n    x + y\n}\n\n\
             pub struct Note;\n\n\
             impl Note {\n    \
             pub fn stretch(\n        &self,\n        width: f32,\n        span: &(f32, f32),\n    ) -> f32 {\n        \
             width + span.0\n    }\n}\n",
        )
        .check(&["tuple-parameters"]);

    assert_eq!(
        outcome.output,
        format!(
            "tuple-parameters | crates/notebook-view/src/lib.rs | rule 18: crates/notebook-view/src/lib.rs:1 \
             fn place takes a tuple as one parameter; {WHY}\n\
             tuple-parameters | crates/notebook-view/src/lib.rs | rule 18: crates/notebook-view/src/lib.rs:11 \
             fn stretch takes a tuple as one parameter; {WHY}\n\
             tuple-parameters: 2 failures\n{NOT_CHECKED}{ALLOW_HINT}"
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn tuples_inside_other_types_closures_and_returned_tuples_pass() {
    let outcome = small_workspace("tuple_parameters_kept")
        .file(
            "crates/notebook-app/src/lib.rs",
            "pub fn sum(pairs: &[(u32, u32)], first: Option<(u32, u32)>, nothing: ()) -> (u32, u32) {\n    \
             let add = |(a, b): (u32, u32)| a + b;\n    \
             let _ = (first, nothing);\n    \
             (pairs.iter().map(|&pair| add(pair)).sum(), 0)\n}\n\n\
             pub fn text() -> &'static str {\n    \"fn place((x, y): (f32, f32))\"\n}\n",
        )
        .check(&["tuple-parameters"]);

    assert_eq!(
        outcome.output,
        format!("tuple-parameters: ok\n{NOT_CHECKED}")
    );
    assert!(outcome.succeeded);
}
