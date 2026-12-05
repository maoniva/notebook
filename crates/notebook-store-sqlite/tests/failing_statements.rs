use std::path::Path;

use notebook_model::Time;
use notebook_store::{
    ChangeNumber, Content, ContentId, Database, DatabaseError, NotebookToPut, PartTransaction,
    RemoteChange, RemoteChangeReceipt, RemoteItem, Row, Save, StorageAnswer, StorageRequest,
    StoreError, Value, storage_link,
};

use crate::block_writing_statements::{BlockWrites, BlockWritingStatements};
use crate::support::{
    Asker, CREATED, ScratchLibrary, new_library, note_blocks, note_to_put, notebook_id,
    notebook_save,
};

#[derive(Clone, Copy)]
struct StatementFailure {
    starting: &'static str,
    message: &'static str,
    breaks_a_table_rule: bool,
    runs_before_failing: bool,
}

impl StatementFailure {
    fn error(self) -> DatabaseError {
        if self.breaks_a_table_rule {
            DatabaseError::table_rule_broken(self.message)
        } else {
            DatabaseError::new(self.message)
        }
    }
}

struct FailingStatements {
    connection: BlockWritingStatements,
    failures: Vec<StatementFailure>,
    armed: bool,
}

impl FailingStatements {
    fn failure_of(&self, sql: &str) -> Option<StatementFailure> {
        if !self.armed {
            return None;
        }
        self.failures
            .iter()
            .copied()
            .find(|failure| sql.starts_with(failure.starting))
    }

    fn failing<T>(
        &mut self,
        sql: &str,
        run: impl FnOnce(&mut BlockWritingStatements) -> Result<T, DatabaseError>,
    ) -> Result<T, DatabaseError> {
        match self.failure_of(sql) {
            None => run(&mut self.connection),
            Some(failure) => {
                if failure.runs_before_failing {
                    run(&mut self.connection)?;
                }
                Err(failure.error())
            }
        }
    }
}

impl Database for FailingStatements {
    fn run_batch(&mut self, sql: &str) -> Result<(), DatabaseError> {
        if sql == "ARM FAILURES" {
            self.armed = true;
            return Ok(());
        }
        self.failing(sql, |connection| connection.run_batch(sql))
    }

    fn run(&mut self, sql: &str, values: &[(&str, Value)]) -> Result<Vec<Row>, DatabaseError> {
        self.failing(sql, |connection| connection.run(sql, values))
    }

    fn read_pragma(&mut self, name: &str) -> Result<Value, DatabaseError> {
        self.connection.read_pragma(name)
    }

    fn set_pragma(&mut self, name: &str, value: Value) -> Result<(), DatabaseError> {
        self.connection.set_pragma(name, value)
    }

    fn copy_file(&mut self, copy: &Path) -> Result<(), DatabaseError> {
        self.connection.copy_file(copy)
    }

    fn write_ahead_log_bytes(&self) -> Result<u64, DatabaseError> {
        self.connection.write_ahead_log_bytes()
    }
}

const DISK_FULL: &str = "database or disk is full";
const NO_TRANSACTION: &str = "cannot rollback - no transaction is active";
const NO_SAVEPOINT: &str = "no such savepoint";

fn library_of_two_settled_notes_then_failing(
    failures: Vec<StatementFailure>,
) -> (Asker, ScratchLibrary) {
    let library = new_library();
    let (storage, server) = storage_link();
    let part_work = server.part_work_sender();
    std::thread::spawn(move || {
        server.serve(move |path, _file_access| {
            Ok(FailingStatements {
                connection: BlockWritingStatements::open(path, BlockWrites::default())?,
                failures: failures.clone(),
                armed: false,
            })
        });
    });
    let mut asker = Asker::over(storage, part_work);
    assert_eq!(
        asker.ask(StorageRequest::Open(library.to_path_buf())),
        Ok(StorageAnswer::Opened)
    );
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(notebook_save(2, 2)))),
        Ok(StorageAnswer::Saved)
    );
    asker
        .in_part_work(|transaction| {
            for change in transaction.read_change_queue(ChangeNumber(0), 100)? {
                transaction.settle_change(change.id, change.change_number)?;
            }
            transaction
                .database()
                .run_batch("ARM FAILURES")
                .map_err(StoreError::from)
        })
        .expect("the failures are armed");
    (asker, library)
}

struct NoReceipt;

impl RemoteChangeReceipt for NoReceipt {
    fn run(
        &mut self,
        _transaction: &mut PartTransaction<'_>,
        _written: &[ContentId],
    ) -> Result<(), StoreError> {
        Ok(())
    }
}

fn remote_change(items: Vec<RemoteItem>) -> StorageRequest {
    StorageRequest::ApplyRemoteChange(Box::new(RemoteChange {
        items,
        receipt: Box::new(NoReceipt),
    }))
}

fn failed_with(message: &str) -> Result<StorageAnswer, StoreError> {
    Err(StoreError::Database(DatabaseError::new(message)))
}

#[test]
fn a_save_that_fails_is_answered_with_its_failure_when_the_rollback_fails_too() {
    let (mut asker, _library) = library_of_two_settled_notes_then_failing(vec![
        StatementFailure {
            starting: "INSERT INTO notebooks",
            message: DISK_FULL,
            breaks_a_table_rule: false,
            runs_before_failing: false,
        },
        StatementFailure {
            starting: "ROLLBACK",
            message: NO_TRANSACTION,
            breaks_a_table_rule: false,
            runs_before_failing: true,
        },
    ]);
    let renamed = NotebookToPut {
        id: notebook_id(),
        name: "Renamed".to_owned(),
        created: Time::from_unix_millis(CREATED),
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(Save {
            notebooks: vec![renamed],
            ..Save::default()
        }))),
        failed_with(DISK_FULL)
    );
}

fn two_block_puts_of_note_0() -> Vec<RemoteItem> {
    note_blocks(0, &["typed on the other device", "and this"], 0)
        .into_iter()
        .map(|note_block| {
            RemoteItem::alone(
                ContentId::Block(note_block.block.id()),
                Some(Content::Block(note_block)),
                None,
                false,
            )
        })
        .collect()
}

const HELD_PLACE: &str = "UNIQUE constraint failed: blocks.note_row, blocks.order_key";

fn block_writes_breaking_a_rule_and_failing_rollback_to(
    savepoint: &'static str,
) -> Vec<StatementFailure> {
    vec![
        StatementFailure {
            starting: "INSERT INTO blocks",
            message: HELD_PLACE,
            breaks_a_table_rule: true,
            runs_before_failing: false,
        },
        StatementFailure {
            starting: savepoint,
            message: NO_SAVEPOINT,
            breaks_a_table_rule: false,
            runs_before_failing: false,
        },
    ]
}

#[test]
fn a_run_of_block_puts_that_breaks_a_rule_is_answered_with_that_rule_when_the_savepoint_rollback_fails()
 {
    let (mut asker, _library) = library_of_two_settled_notes_then_failing(
        block_writes_breaking_a_rule_and_failing_rollback_to("ROLLBACK TO remote_blocks"),
    );
    assert_eq!(
        asker.ask(remote_change(two_block_puts_of_note_0())),
        Err(StoreError::Database(DatabaseError::table_rule_broken(
            HELD_PLACE
        )))
    );
}

#[test]
fn a_pair_whose_block_breaks_a_rule_is_answered_with_that_rule_when_the_pairs_rollback_fails() {
    let (mut asker, _library) = library_of_two_settled_notes_then_failing(
        block_writes_breaking_a_rule_and_failing_rollback_to("ROLLBACK TO remote_together"),
    );
    let mut items = two_block_puts_of_note_0();
    items[0].written_with_next = true;
    assert_eq!(
        asker.ask(remote_change(items)),
        Err(StoreError::Database(DatabaseError::table_rule_broken(
            HELD_PLACE
        )))
    );
}

#[test]
fn a_run_of_block_puts_whose_write_fails_without_breaking_a_rule_fails_the_change() {
    let (mut asker, _library) = library_of_two_settled_notes_then_failing(vec![StatementFailure {
        starting: "INSERT INTO blocks",
        message: DISK_FULL,
        breaks_a_table_rule: false,
        runs_before_failing: false,
    }]);
    assert_eq!(
        asker.ask(remote_change(two_block_puts_of_note_0())),
        failed_with(DISK_FULL)
    );
}

#[test]
fn a_remote_item_whose_write_fails_without_breaking_a_rule_fails_the_change() {
    let (mut asker, _library) = library_of_two_settled_notes_then_failing(vec![StatementFailure {
        starting: "INSERT INTO notes",
        message: DISK_FULL,
        breaks_a_table_rule: false,
        runs_before_failing: false,
    }]);
    let mut note = note_to_put(0);
    note.modified = Time::from_unix_millis(CREATED + 5000);
    let item = RemoteItem::alone(
        ContentId::Note(note.id),
        Some(Content::Note(note)),
        None,
        false,
    );
    assert_eq!(asker.ask(remote_change(vec![item])), failed_with(DISK_FULL));
}
