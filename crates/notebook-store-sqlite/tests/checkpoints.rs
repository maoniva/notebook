use notebook_store::{Save, StorageAnswer, StorageRequest};

use crate::support::{
    Asker, MIB, log_bytes, new_library, note_blocks, notebook_save,
    probed_after_saves_with_the_next_one_waiting, wait_until,
};

fn large_save(round: u32, blocks: usize) -> Save {
    let text = format!("round{round} words ").repeat(1300);
    let texts: Vec<&str> = (0..blocks).map(|_| text.as_str()).collect();
    Save {
        blocks: note_blocks(0, &texts, 0),
        ..Save::default()
    }
}

#[test]
fn the_storage_thread_checkpoints_the_log_once_it_has_nothing_to_do() {
    let library = new_library();
    let mut asker = Asker::open(&library);
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(notebook_save(1, 1)))),
        Ok(StorageAnswer::Saved)
    );
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(large_save(1, 400)))),
        Ok(StorageAnswer::Saved)
    );
    wait_until(
        || log_bytes(&library) == 0,
        || format!("the log still holds {} bytes", log_bytes(&library)),
    );
    asker.close();
}

#[test]
fn the_log_stays_within_its_limit_while_the_storage_thread_has_work_waiting() {
    let library = new_library();
    let mut asker = Asker::open(&library);
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(notebook_save(1, 40)))),
        Ok(StorageAnswer::Saved)
    );
    let saves = (1..=40).map(|round| large_save(round, 40));
    let sizes =
        probed_after_saves_with_the_next_one_waiting(&mut asker, &library, saves, log_bytes);
    let largest = sizes.iter().copied().max().expect("probed forty times");
    assert!(
        largest > 8 * MIB && largest <= 18 * MIB,
        "the log reached {largest} bytes; it is checkpointed when it passes 16 MiB, and a save adds about one"
    );
    asker.close();
}
