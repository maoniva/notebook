use notebook_model::IgnoredWords;
use notebook_store::{
    ChangeNumber, Content, ContentId, PartTransaction, RemoteChange, RemoteChangeWritten,
    RemoteItem, Save, StorageAnswer, StorageRequest,
};
use notebook_test_support::NoReceipt;

use crate::support::{Asker, library_with_a_notebook, notebook_id, queued};

pub fn ignoring(words: &[&str]) -> IgnoredWords {
    words.iter().map(|word| (*word).to_owned()).collect()
}

pub fn read_ignored_words(asker: &mut Asker) -> IgnoredWords {
    match asker.ask(StorageRequest::ReadIgnoredWords) {
        Ok(StorageAnswer::IgnoredWords(ignored)) => ignored,
        other => panic!("reading the ignored words answers with them, not {other:?}"),
    }
}

pub fn save_ignored_words(asker: &mut Asker, words: &[&str]) {
    let save = Save {
        ignored_words: ignoring(words),
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

fn apply(asker: &mut Asker, item: RemoteItem) -> RemoteChangeWritten {
    let change = RemoteChange {
        items: vec![item],
        receipt: Box::new(NoReceipt),
    };
    match asker.ask(StorageRequest::ApplyRemoteChange(Box::new(change))) {
        Ok(StorageAnswer::RemoteChangeWritten(written)) => *written,
        other => panic!("expected a remote change written, but storage answered {other:?}"),
    }
}

fn words_from_another_device(words: &[&str], read_change_number: Option<i64>) -> RemoteItem {
    RemoteItem::alone(
        ContentId::IgnoredWords,
        Some(Content::IgnoredWords(ignoring(words))),
        read_change_number.map(ChangeNumber),
        false,
    )
}

#[test]
fn ignored_words_are_read_back_as_written_once_the_file_is_opened_again() {
    let (path, mut asker) = library_with_a_notebook();
    assert_eq!(read_ignored_words(&mut asker), IgnoredWords::default());
    save_ignored_words(&mut asker, &["teh", "recieve"]);
    save_ignored_words(&mut asker, &["Teh"]);
    asker.close();

    let mut asker = Asker::open(&path);

    assert_eq!(
        read_ignored_words(&mut asker),
        ignoring(&["Teh", "recieve", "teh"])
    );
}

#[test]
fn a_new_ignored_word_queues_the_words_and_one_already_held_queues_nothing() {
    let (_path, mut asker) = library_with_a_notebook();
    save_ignored_words(&mut asker, &["teh"]);
    save_ignored_words(&mut asker, &["teh"]);

    assert_eq!(
        queued(&asker),
        [
            (ContentId::Notebook(notebook_id()), 1),
            (ContentId::IgnoredWords, 2),
        ]
    );
    let stored = asker
        .in_part_work(|transaction| transaction.read_content(ContentId::IgnoredWords))
        .expect("the ignored words are read");
    assert_eq!(
        stored.content,
        Some(Content::IgnoredWords(ignoring(&["teh"])))
    );
    assert_eq!(stored.change_number, Some(ChangeNumber(2)));
}

#[test]
fn words_of_another_device_join_those_held_and_queue_nothing() {
    let (_path, mut asker) = library_with_a_notebook();
    let before = queued(&asker);

    let written = apply(&mut asker, words_from_another_device(&["teh"], None));

    assert_eq!(written.refused, []);
    assert_eq!(queued(&asker), before);
    apply(&mut asker, words_from_another_device(&["recieve"], None));
    assert_eq!(
        read_ignored_words(&mut asker),
        ignoring(&["recieve", "teh"])
    );
}

#[test]
fn words_of_another_device_are_refused_once_a_word_was_saved_after_they_were_read() {
    let (_path, mut asker) = library_with_a_notebook();
    save_ignored_words(&mut asker, &["teh"]);

    let written = apply(&mut asker, words_from_another_device(&["recieve"], None));

    assert_eq!(written.refused, [ContentId::IgnoredWords]);
    assert_eq!(read_ignored_words(&mut asker), ignoring(&["teh"]));
}

#[test]
fn a_removal_of_the_ignored_words_is_passed_over_and_they_stay() {
    let (_path, mut asker) = library_with_a_notebook();
    save_ignored_words(&mut asker, &["teh"]);

    let written = apply(
        &mut asker,
        RemoteItem::alone(ContentId::IgnoredWords, None, Some(ChangeNumber(2)), false),
    );

    assert_eq!(written.refused, []);
    assert_eq!(read_ignored_words(&mut asker), ignoring(&["teh"]));
}

#[test]
fn queuing_everything_queues_the_ignored_words_last_and_only_when_one_is_held() {
    let (_path, mut asker) = library_with_a_notebook();
    asker
        .in_part_work(|transaction: &mut PartTransaction<'_>| transaction.queue_everything())
        .expect("everything is queued");
    assert_eq!(queued(&asker), [(ContentId::Notebook(notebook_id()), 2)]);
    save_ignored_words(&mut asker, &["teh"]);

    asker
        .in_part_work(|transaction: &mut PartTransaction<'_>| transaction.queue_everything())
        .expect("everything is queued");

    assert_eq!(
        queued(&asker),
        [
            (ContentId::Notebook(notebook_id()), 4),
            (ContentId::IgnoredWords, 5),
        ]
    );
}
