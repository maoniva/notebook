use crate::fixture::{ALLOW_HINT, small_workspace};

const WHY: &str = "a program holds a main and no logic, which goes into a crate below it";

#[test]
fn a_program_main_with_modules_types_loops_or_a_large_match_fails_naming_the_file_and_line() {
    let outcome = small_workspace("program_main_with_logic")
        .file(
            "apps/desktop/src/main.rs",
            "//! The program.\n\nmod parsing;\n\nuse std::process::ExitCode;\n\n\
             struct Options;\n\n\
             fn main() -> ExitCode {\n    \
             for word in std::env::args() {\n        \
             match word.as_str() {\n            \
             \"a\" => {}\n            \"b\" => {}\n            _ => {}\n        }\n    }\n    \
             ExitCode::SUCCESS\n}\n",
        )
        .check(&["program-main"]);

    let place = "program-main | apps/desktop/src/main.rs | rule 16: apps/desktop/src/main.rs";
    assert_eq!(
        outcome.output,
        format!(
            "{place}:3 holds a mod; {WHY}\n\
             {place}:7 holds a type of its own; {WHY}\n\
             {place}:10 holds a loop; {WHY}\n\
             {place}:11 holds a match of 3 arms, more than 2; {WHY}\n\
             program-main: 4 failures\n{ALLOW_HINT}"
        )
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_program_main_that_puts_crates_together_passes_and_other_files_are_not_programs() {
    let outcome = small_workspace("program_main_kept")
        .file(
            "apps/desktop/src/main.rs",
            "//! The program.\n\nuse std::process::ExitCode;\n\n\
             const TITLE: &str = \"Notebook\";\n\n\
             fn main() -> ExitCode {\n    \
             if std::env::var_os(\"CHECK\").is_some() {\n        return ExitCode::FAILURE;\n    }\n    \
             match open(TITLE) {\n        Ok(()) => ExitCode::SUCCESS,\n        Err(()) => ExitCode::FAILURE,\n    }\n}\n\n\
             fn open(title: &str) -> Result<(), ()> {\n    \
             let _ = title;\n    Ok(())\n}\n",
        )
        .file(
            "crates/notebook-app/src/main.rs",
            "struct Options;\n\nfn main() {\n    loop {}\n}\n",
        )
        .file(
            "apps/desktop/src/parsing.rs",
            "pub struct Options;\n",
        )
        .check(&["program-main"]);

    assert_eq!(outcome.output, "program-main: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_program_library_or_second_program_fails_and_its_other_modules_do_not() {
    let outcome = small_workspace("program_main_library")
        .file(
            "apps/desktop/src/main.rs",
            "fn main() {\n    desktop::run();\n}\n",
        )
        .file("apps/desktop/src/lib.rs", "pub fn run() {}\n")
        .file("apps/desktop/src/bin/measure.rs", "fn main() {}\n")
        .file("apps/desktop/src/bin/tracing/main.rs", "fn main() {}\n")
        .file("apps/desktop/src/opening.rs", "pub fn open() {}\n")
        .check(&["program-main"]);

    let failure = |path: &str, what: &str| {
        format!("program-main | {path} | rule 16: {path} {what}; {WHY}\n")
    };
    assert_eq!(
        outcome.output,
        failure(
            "apps/desktop/src/bin/measure.rs",
            "is a program's src/bin file, which holds a second program"
        ) + &failure(
            "apps/desktop/src/bin/tracing/main.rs",
            "is a program's src/bin file, which holds a second program"
        ) + &failure(
            "apps/desktop/src/lib.rs",
            "is a program's library, which holds logic beside its main"
        ) + "program-main: 3 failures\n"
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
