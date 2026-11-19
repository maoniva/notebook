use crate::fixture::{ALLOW_HINT, small_workspace};

#[test]
fn a_failure_listed_with_a_reason_passes() {
    let outcome = small_workspace("exception_with_reason")
        .dependency("notebook-model", "drawing")
        .exceptions(
            "# check | place | reason\n\
             \n\
             layer-order | notebook-model -> drawing | the fixture needs one exception\n",
        )
        .check(&["layer-order"]);

    assert_eq!(outcome.output, "layer-order: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn an_exception_without_a_reason_fails() {
    let outcome = small_workspace("exception_without_reason")
        .dependency("notebook-model", "drawing")
        .exceptions("layer-order | notebook-model -> drawing |\n")
        .check(&["layer-order"]);

    assert_eq!(
        outcome.output,
        "exceptions.txt:1: the exception for notebook-model -> drawing gives no reason\n\
         layer-order | notebook-model -> drawing | rule 1: notebook-model (layer 0) depends on \
         drawing (layer 1); a crate depends only on crates in a lower layer\n\
         layer-order: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn an_exception_that_matches_nothing_fails() {
    let outcome = small_workspace("exception_unused")
        .exceptions("layer-order | geometry -> drawing | no longer true\n")
        .check(&["layer-order"]);

    assert_eq!(
        outcome.output,
        "layer-order: ok\n\
         exceptions.txt:1: layer-order reports nothing at geometry -> drawing; delete the exception\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn an_exception_for_a_check_that_did_not_run_is_not_judged() {
    let outcome = small_workspace("exception_other_check")
        .exceptions("layer-order | geometry -> drawing | no longer true\n")
        .check(&["kit-crates"]);

    assert_eq!(outcome.output, "kit-crates: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn an_exception_naming_no_known_check_fails() {
    let outcome = small_workspace("exception_unknown_check")
        .exceptions("layering | geometry -> drawing | a reason\n")
        .check(&["kit-crates"]);

    assert_eq!(
        outcome.output,
        "exceptions.txt:1: there is no check named layering\nkit-crates: ok\n".to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_line_that_is_not_three_fields_fails() {
    let outcome = small_workspace("exception_two_fields")
        .exceptions("layer-order geometry -> drawing\n")
        .check(&["kit-crates"]);

    assert_eq!(
        outcome.output,
        "exceptions.txt:1: an exception is three fields: check | place | reason\nkit-crates: ok\n"
            .to_owned()
            + ALLOW_HINT
    );
}
