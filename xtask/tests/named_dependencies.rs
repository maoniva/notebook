use crate::fixture::{ALLOW_HINT, small_workspace};

#[test]
fn a_dependency_no_source_of_the_crate_names_fails_and_a_named_or_excepted_one_passes() {
    let outcome = small_workspace("named_dependencies")
        .dev_dependency("notebook-view", "drawing")
        .file(
            "crates/notebook-view/src/lib.rs",
            "pub fn blocks() -> Vec<notebook_model::Block> {\n    Vec::new()\n}\n",
        )
        .file("crates/notebook-view/tests/main.rs", "use drawing::Canvas;\n")
        .file("crates/notebook-app/src/lib.rs", "use notebook_view as _;\n")
        .exceptions(
            "named-dependencies | notebook-app -> drawing | the app's sources reach the drawing crate only through a \
             macro\n",
        )
        .check(&["named-dependencies"]);

    assert_eq!(
        outcome.output,
        "named-dependencies | notebook-view -> geometry | rule 25: notebook-view depends on geometry, which no .rs \
         file of notebook-view names as geometry; a dependency between crates is a decision, so remove it or give \
         the exception's reason\n\
         named-dependencies: 1 failure\n  not checked: a crate named by any identifier of its name, such as a local variable, a name under tests/ for an entry of [dependencies], and a crate renamed in Cargo.toml or given another library name (docs/not-yet.md)\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
