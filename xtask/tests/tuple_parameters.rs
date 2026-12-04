use crate::fixture::{ALLOW_HINT, small_workspace};

const NOT_CHECKED: &str = "  not checked: closures, a tuple behind a type alias, such as type Pair = (f32, f32), \
                           and functions inside a macro's body\n";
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
            "tuple-parameters | crates/notebook-view/src/lib.rs: fn place | rule 18: \
             crates/notebook-view/src/lib.rs:1 fn place takes a tuple as one parameter; {WHY}\n\
             tuple-parameters | crates/notebook-view/src/lib.rs: fn Note::stretch | rule 18: \
             crates/notebook-view/src/lib.rs:11 fn stretch takes a tuple as one parameter; {WHY}\n\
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

#[test]
fn an_exception_names_one_function_so_another_in_the_file_still_fails() {
    let outcome = small_workspace("tuple_parameters_excepted")
        .file(
            "crates/notebook-view/src/lib.rs",
            "pub fn place((x, y): (f32, f32)) -> f32 {\n    x + y\n}\n\n\
             pub trait Spread {\n    fn spread(&self, span: (f32, f32)) -> f32;\n}\n",
        )
        .exceptions(
            "tuple-parameters | crates/notebook-view/src/lib.rs: fn place | the caller passes a point\n",
        )
        .check(&["tuple-parameters"]);

    assert_eq!(
        outcome.output,
        format!(
            "tuple-parameters | crates/notebook-view/src/lib.rs: fn Spread::spread | rule 18: \
             crates/notebook-view/src/lib.rs:6 fn spread takes a tuple as one parameter; {WHY}\n\
             tuple-parameters: 1 failure\n{NOT_CHECKED}{ALLOW_HINT}"
        )
    );
    assert!(!outcome.succeeded);
}
