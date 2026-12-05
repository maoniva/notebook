use notebook_model::{NotebookNameProblem, notebook_name, notebook_name_key, same_notebook_name};

#[test]
fn a_notebook_name_is_what_was_typed_without_the_whitespace_around_it() {
    assert_eq!(
        notebook_name("  Travel\u{a0}plans \t", ["Journal", "Work"]),
        Ok("Travel\u{a0}plans".to_owned())
    );
}

#[test]
fn a_notebook_name_that_is_empty_or_only_whitespace_is_refused() {
    assert_eq!(
        notebook_name("", ["Journal"]),
        Err(NotebookNameProblem::Empty)
    );
    assert_eq!(
        notebook_name(" \u{3000}\t", ["Journal"]),
        Err(NotebookNameProblem::Empty)
    );
}

#[test]
fn a_notebook_name_another_notebook_has_in_any_case_is_refused_naming_that_notebook() {
    assert_eq!(
        notebook_name(" jOURNAL", ["Journal", "Work"]),
        Err(NotebookNameProblem::Taken("Journal".to_owned()))
    );
}

#[test]
fn only_the_letters_a_to_z_are_the_same_name_in_either_case() {
    assert!(same_notebook_name("Journal", "jOURNAL"));
    assert!(!same_notebook_name("Élan", "élan"));
    assert_eq!(notebook_name("élan", ["Élan"]), Ok("élan".to_owned()));
}

#[test]
fn names_the_old_app_refused_for_its_folders_are_allowed() {
    assert_eq!(
        notebook_name(".hidden", ["Journal"]),
        Ok(".hidden".to_owned())
    );
    assert_eq!(
        notebook_name("Work/Home: 2026", ["Journal"]),
        Ok("Work/Home: 2026".to_owned())
    );
    assert_eq!(
        notebook_name("Recently Deleted", ["Journal"]),
        Ok("Recently Deleted".to_owned())
    );
}

#[test]
fn a_notebook_name_key_folds_only_the_letters_a_to_z() {
    assert_eq!(notebook_name_key("Journal"), "journal");
    assert_eq!(notebook_name_key("jOURNAL"), "journal");
    assert_eq!(notebook_name_key("Élan"), "Élan");
    assert_eq!(notebook_name_key("élan"), "élan");
}
