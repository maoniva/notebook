use notebook_store::{FilePart, StorageAnswer, StorageRequest, StoreError, Value};

use crate::support::{Asker, new_library};

const FIRST_STEP: &str = "CREATE TABLE trying_rows (number INTEGER NOT NULL) STRICT;";
const SECOND_STEP: &str = "INSERT INTO trying_rows (number) VALUES (2);";

const TRYING_VERSION_1: FilePart = FilePart {
    name: "trying",
    steps: &[FIRST_STEP],
};

const TRYING_VERSION_2: FilePart = FilePart {
    name: "trying",
    steps: &[FIRST_STEP, SECOND_STEP],
};

fn open_with(
    path: &std::path::Path,
    parts: Vec<FilePart>,
) -> (Asker, Result<StorageAnswer, StoreError>) {
    let mut asker = Asker::start_with_file_parts(parts);
    let answer = asker.ask(StorageRequest::Open(path.to_path_buf()));
    (asker, answer)
}

fn rows_of(asker: &Asker, sql: &'static str) -> Result<Vec<Vec<Value>>, StoreError> {
    asker.in_part_work(move |transaction| Ok(transaction.database().run(sql, &[])?))
}

fn part_versions(asker: &Asker) -> Vec<Vec<Value>> {
    rows_of(asker, "SELECT name, version FROM file_parts ORDER BY name").expect("read")
}

#[test]
fn a_part_named_at_open_gets_its_tables_and_its_number() {
    let path = new_library();
    let (asker, answer) = open_with(&path, vec![TRYING_VERSION_1]);
    assert_eq!(answer, Ok(StorageAnswer::Opened));
    assert_eq!(
        part_versions(&asker),
        [vec![Value::Text("trying".to_owned()), Value::Integer(1)]]
    );
    assert_eq!(
        rows_of(&asker, "SELECT number FROM trying_rows"),
        Ok(vec![])
    );
    asker.close();
    let (asker, answer) = open_with(&path, vec![TRYING_VERSION_1]);
    assert_eq!(answer, Ok(StorageAnswer::Opened));
    asker.close();
}

#[test]
fn a_part_not_named_is_left_alone() {
    let path = new_library();
    let (asker, _) = open_with(&path, vec![]);
    assert_eq!(part_versions(&asker), Vec::<Vec<Value>>::new());
    asker.close();
    let (asker, _) = open_with(&path, vec![TRYING_VERSION_1]);
    asker.close();
    let (asker, answer) = open_with(&path, vec![]);
    assert_eq!(answer, Ok(StorageAnswer::Opened));
    assert_eq!(
        part_versions(&asker),
        [vec![Value::Text("trying".to_owned()), Value::Integer(1)]]
    );
    asker.close();
}

#[test]
fn a_part_of_an_older_number_runs_only_its_missing_steps() {
    let path = new_library();
    let (asker, _) = open_with(&path, vec![TRYING_VERSION_1]);
    asker.close();
    let (asker, answer) = open_with(&path, vec![TRYING_VERSION_2]);
    assert_eq!(answer, Ok(StorageAnswer::Opened));
    assert_eq!(
        rows_of(&asker, "SELECT number FROM trying_rows"),
        Ok(vec![vec![Value::Integer(2)]])
    );
    assert_eq!(
        part_versions(&asker),
        [vec![Value::Text("trying".to_owned()), Value::Integer(2)]]
    );
    asker.close();
}

#[test]
fn a_part_of_a_newer_number_than_the_programs_refuses_the_file() {
    let path = new_library();
    let (asker, _) = open_with(&path, vec![TRYING_VERSION_2]);
    asker.close();
    let (mut asker, answer) = open_with(&path, vec![TRYING_VERSION_1]);
    let refusal = StoreError::NewerFilePart {
        name: "trying".to_owned(),
        part_version: 2,
        known_version: 1,
    };
    assert_eq!(answer, Err(refusal.clone()));
    assert_eq!(
        refusal.to_string(),
        "the library file holds the part trying at version 2, newer than version 1, the newest this app reads"
    );
    assert_eq!(
        asker.ask(StorageRequest::ReadTextSize),
        Err(StoreError::NotOpen)
    );
    asker.close();
}

#[test]
fn a_step_that_fails_leaves_the_part_at_its_number_and_refuses_the_file() {
    const BROKEN: FilePart = FilePart {
        name: "trying",
        steps: &[
            FIRST_STEP,
            "INSERT INTO trying_rows (number) VALUES (NULL);",
        ],
    };
    let path = new_library();
    let (asker, _) = open_with(&path, vec![TRYING_VERSION_1]);
    asker.close();
    let (asker, answer) = open_with(&path, vec![BROKEN]);
    assert!(
        matches!(answer, Err(StoreError::Database(_))),
        "the step fails, not {answer:?}"
    );
    asker.close();
    let (asker, _) = open_with(&path, vec![TRYING_VERSION_1]);
    assert_eq!(
        part_versions(&asker),
        [vec![Value::Text("trying".to_owned()), Value::Integer(1)]]
    );
    asker.close();
}
