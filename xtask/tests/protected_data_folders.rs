use crate::fixture::{ALLOW_HINT, small_workspace};

const NOT_CHECKED: &str = "  not checked: a folder's name built from pieces at run time, a name of the app \
                           identifier's start written with no / beside it (an argument to Path::join), a # inside \
                           a string of a shell or Python file, which is taken for a comment, whether a script \
                           passes each path it handles to the guard, and scripts outside tools/ or not ending in \
                           .sh or .py\n";
const SHELL_GUARD: &str =
    "tools_folder=$(dirname \"$0\")\n. \"$tools_folder/protected-data-folders.sh\"\n";

fn failure_lines(output: &str) -> Vec<&str> {
    output
        .lines()
        .filter(|line| line.starts_with("protected-data-folders | "))
        .collect()
}

#[test]
fn a_protected_data_folder_named_in_code_fails_but_not_in_comments_docs_or_the_list() {
    let outcome = small_workspace("protected_named")
        .file(
            "crates/notebook-app/src/lib.rs",
            "/// Never net.old.notes.\npub const FOLDERS: [&str; 1] = [\"net.old.notes\"];\n",
        )
        .file(
            "tools/copy.py",
            "# net.old.notes is refused\nFOLDERS = (\"net.old.notes2\",)\n",
        )
        .file(
            ".github/workflows/checks.yml",
            "# net.old. is refused\nenv:\n  FOLDER: net.old.\n",
        )
        .file("docs/notes.md", "net.old.notes\n")
        .file("tools/notes.md", "net.old.notes\n")
        .check(&["protected-data-folders"]);

    assert_eq!(
        failure_lines(&outcome.output),
        [
            "protected-data-folders | crates/notebook-app/src/lib.rs | rule 19: crates/notebook-app/src/lib.rs:2 \
             names net.old.notes, a protected data folder; only tools/protected-data-folders.txt names one, and \
             code reads the list",
            "protected-data-folders | tools/copy.py | rule 19: tools/copy.py:2 names net.old.notes2, a protected \
             data folder; only tools/protected-data-folders.txt names one, and code reads the list",
            "protected-data-folders | .github/workflows/checks.yml | rule 19: .github/workflows/checks.yml:3 names \
             net.old., a protected data folder; only tools/protected-data-folders.txt names one, and code reads the \
             list",
        ]
    );
    assert!(!outcome.succeeded);
}

#[test]
fn the_app_identifiers_start_passes_as_an_identifier_and_fails_as_a_folder_in_a_path() {
    let outcome = small_workspace("protected_identifier")
        .file(
            "crates/notebook-app/src/lib.rs",
            "pub const APP: &str = \"org.example.notes\";\npub const FORMAT: &str = \"org.example.notes.fragment\";\n\
             pub const FILE: &str = \"share/org.example.notes\";\n",
        )
        .file(
            "tools/bundle.sh",
            "identifier=org.example.notes\nfile=\"Library/$identifier/x\"\ncp a org.example.notes/library\n",
        )
        .check(&["protected-data-folders"]);

    assert_eq!(
        outcome.output,
        "protected-data-folders | crates/notebook-app/src/lib.rs | rule 19: crates/notebook-app/src/lib.rs:3 \
         names org.example.notes, a protected data folder, as a folder in a path; a tool takes the folder its \
         program makes from a scratch data home, and never writes its name\n\
         protected-data-folders | tools/bundle.sh | rule 19: tools/bundle.sh:3 names org.example.notes, a \
         protected data folder, as a folder in a path; a tool takes the folder its program makes from a scratch \
         data home, and never writes its name\n\
         protected-data-folders: 2 failures\n"
            .to_owned()
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_script_under_tools_that_names_a_library_file_or_a_data_home_fails_unless_it_uses_the_guard() {
    let outcome = small_workspace("protected_guard")
        .file(
            "tools/run-linux.sh",
            "# Runs the program on library.sqlite.\nprogram \"$1/library.sqlite\"\n",
        )
        .file(
            "tools/guarded-linux.sh",
            &format!(
                "{SHELL_GUARD}use_scratch_data_home \"$1/data\"\nprogram \"$1/library.sqlite\"\n"
            ),
        )
        .file(
            "tools/sourced-only.sh",
            &format!("{SHELL_GUARD}env XDG_DATA_HOME=\"$1\" program\n"),
        )
        .file("tools/keys.py", "STORE = \"library-keys\"\n")
        .file(
            "tools/guarded.py",
            "from protected_data_folders import refuse_protected_data_folder\n\
             refuse_protected_data_folder(\"library-keys\")\n",
        )
        .file("tools/notes.txt", "library.sqlite\n")
        .file("xtask/run.sh", "program library.sqlite\n")
        .check(&["protected-data-folders"]);

    assert_eq!(
        failure_lines(&outcome.output),
        [
            "protected-data-folders | tools/keys.py | rule 19: tools/keys.py:1 names a key store (library-keys) \
             but does not use the guard of the protected data folders: source tools/protected-data-folders.sh and \
             call refuse_protected_data_folder or use_scratch_data_home, or import refuse_protected_data_folder \
             from tools/protected_data_folders.py",
            "protected-data-folders | tools/run-linux.sh | rule 19: tools/run-linux.sh:2 names a library file \
             (library.sqlite) but does not use the guard of the protected data folders: source \
             tools/protected-data-folders.sh and call refuse_protected_data_folder or use_scratch_data_home, or \
             import refuse_protected_data_folder from tools/protected_data_folders.py",
            "protected-data-folders | tools/sourced-only.sh | rule 19: tools/sourced-only.sh:3 names a data home \
             (XDG_DATA_HOME) but does not use the guard of the protected data folders: source \
             tools/protected-data-folders.sh and call refuse_protected_data_folder or use_scratch_data_home, or \
             import refuse_protected_data_folder from tools/protected_data_folders.py",
        ]
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_script_that_takes_its_folder_from_outside_with_a_scratch_default_needs_the_guard() {
    let outcome = small_workspace("protected_given_folder")
        .file(
            "tools/drive-there.sh",
            "output_root=${DRIVEN_FOLDER:-/var/tmp/driven}\nrm -rf \"$output_root/one\"\n",
        )
        .check(&["protected-data-folders"]);

    assert_eq!(
        failure_lines(&outcome.output),
        [
            "protected-data-folders | tools/drive-there.sh | rule 19: tools/drive-there.sh:1 names a folder it \
             was given (:-/var/tmp) but does not use the guard of the protected data folders: source \
             tools/protected-data-folders.sh and call refuse_protected_data_folder or use_scratch_data_home, or \
             import refuse_protected_data_folder from tools/protected_data_folders.py",
        ]
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_workspace_without_the_list_cannot_be_checked() {
    let outcome = small_workspace("protected_no_list")
        .file("tools/protected-data-folders.txt", "# no folder\n")
        .check(&["protected-data-folders"]);

    assert_eq!(
        outcome.output,
        "protected-data-folders: could not run: tools/protected-data-folders.txt names no protected data folder\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
