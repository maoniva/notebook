use notebook_model::{Block, BlockId, Kind, OrderKey, Time};
use notebook_store::{
    BlocksRequest, Direction, FingerprintedTextLayoutEnvironment, LaunchAnchor, LaunchPlace,
    LaunchRequest, LaunchedNotebook, MeasuredEnvironment, NoteBlock, NoteHeight, Save,
    StorageAnswer, StorageRequest, StoreError, ViewportAnchorToSave,
};

use crate::support::{
    Asker, CREATED, ENVIRONMENT, block_id, formatted_block, new_library, note_blocks, note_id,
    note_to_put, notebook_id, notebook_save,
};

fn launch(asker: &mut Asker, blocks_before: u32, blocks_after: u32) -> LaunchedNotebook {
    let request = LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        note_order: None,
        notebook: None,
        environment: ENVIRONMENT,
        blocks_before,
        blocks_after,
        now: Time::from_unix_millis(CREATED + 5000),
    };
    match asker.ask(StorageRequest::ReadAtLaunch(request)) {
        Ok(StorageAnswer::ReadAtLaunch(Some(notebook))) => *notebook,
        other => panic!("the launch read finds a notebook, not {other:?}"),
    }
}

fn save(asker: &mut Asker, save: Save) {
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

fn block_numbers(blocks: &[NoteBlock]) -> Vec<BlockId> {
    blocks
        .iter()
        .map(|note_block| note_block.block.id())
        .collect()
}

fn texts(blocks: &[NoteBlock]) -> Vec<&str> {
    blocks
        .iter()
        .map(|note_block| note_block.block.text())
        .collect()
}

type SummaryValues = (notebook_model::NoteId, u64, u64, u64, u64, Option<u32>);

fn note_summaries(notebook: &LaunchedNotebook) -> Vec<SummaryValues> {
    notebook
        .notes
        .iter()
        .map(|note| {
            (
                note.id,
                note.block_count,
                note.text_bytes,
                note.large_heading_count,
                note.small_heading_count,
                note.height,
            )
        })
        .collect()
}

#[test]
fn a_notebook_written_to_a_new_library_file_reads_back_the_same() {
    let path = new_library();
    let mut written = notebook_save(3, 2);
    let after_note_1 = OrderKey::between(written.blocks[3].block.order_key().into(), None);
    written
        .blocks
        .insert(4, formatted_block(1, 100, after_note_1));
    for (index, kind) in [(0, Kind::LargeHeading), (5, Kind::SmallHeading)] {
        let mut parts = written.blocks[index].block.clone().into_parts();
        parts.kind = kind;
        written.blocks[index].block = Block::new(parts).expect("a block");
    }
    let mut asker = Asker::open(&path);
    save(&mut asker, written.clone());
    asker.close();

    let mut asker = Asker::open(&path);
    let notebook = launch(&mut asker, 100, 100);
    assert_eq!(notebook.id, notebook_id());
    assert_eq!(notebook.name, "Journal");
    assert_eq!(
        texts(&notebook.blocks),
        [
            "note 0 block 0",
            "note 0 block 1",
            "note 1 block 0",
            "note 1 block 1",
            "Hello wörld",
            "note 2 block 0",
            "note 2 block 1"
        ]
    );
    assert_eq!(notebook.blocks, written.blocks);
    let summaries = note_summaries(&notebook);
    assert_eq!(
        summaries,
        [
            (note_id(0), 2, 28, 1, 0, None),
            (note_id(1), 3, 40, 0, 0, None),
            (note_id(2), 2, 28, 0, 1, None)
        ]
    );
    assert_eq!(
        notebook.notes[1].created,
        Time::from_unix_millis(CREATED + 1)
    );
    assert_eq!(
        notebook.notes[1].modified,
        Time::from_unix_millis(CREATED + 1001)
    );
}

#[test]
fn a_library_with_no_notebook_says_so_at_launch() {
    let mut asker = Asker::open_new();
    let request = LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        note_order: None,
        notebook: None,
        environment: ENVIRONMENT,
        blocks_before: 5,
        blocks_after: 5,
        now: Time::from_unix_millis(CREATED),
    };
    assert_eq!(
        asker.ask(StorageRequest::ReadAtLaunch(request)),
        Ok(StorageAnswer::ReadAtLaunch(None))
    );
}

#[test]
fn with_no_saved_anchor_a_notebook_opens_at_the_last_block_of_its_newest_note() {
    let mut asker = Asker::open_new();
    save(&mut asker, notebook_save(40, 5));
    let notebook = launch(&mut asker, 3, 4);
    assert_eq!(
        notebook.viewport_anchor,
        Some(LaunchAnchor {
            note: note_id(39),
            block: block_id(199),
            distance_below_viewport_top: None,
            height_above_in_note: None,
        })
    );
    assert_eq!(
        block_numbers(&notebook.blocks),
        [196, 197, 198, 199].map(block_id)
    );
    assert_eq!(notebook.notes.len(), 40);
}

#[test]
fn launch_reads_one_screen_of_blocks_around_the_saved_anchor_across_notes() {
    let mut asker = Asker::open_new();
    let mut written = notebook_save(40, 5);
    written.viewport_anchor = Some(ViewportAnchorToSave {
        notebook: notebook_id(),
        block: block_id(101),
        distance_below_viewport_top: -12,
        height_above_in_note: None,
    });
    save(&mut asker, written);
    let notebook = launch(&mut asker, 3, 6);
    assert_eq!(
        notebook.viewport_anchor,
        Some(LaunchAnchor {
            note: note_id(20),
            block: block_id(101),
            distance_below_viewport_top: Some(-12),
            height_above_in_note: None,
        })
    );
    assert_eq!(
        block_numbers(&notebook.blocks),
        [98, 99, 100, 101, 102, 103, 104, 105, 106].map(block_id)
    );
    assert_eq!(notebook.blocks[2].note, note_id(20));
    assert_eq!(notebook.blocks[1].note, note_id(19));
    assert_eq!(notebook.blocks[8].note, note_id(21));
}

#[test]
fn blocks_are_read_forward_and_backward_from_a_block_without_it() {
    let mut asker = Asker::open_new();
    save(&mut asker, notebook_save(4, 3));
    let read = |asker: &mut Asker, direction, count| match asker.ask(StorageRequest::ReadBlocks(
        BlocksRequest {
            note_order: notebook_model::NoteOrder::Created,
            from: block_id(4),
            direction,
            count,
        },
    )) {
        Ok(StorageAnswer::Blocks(read)) => block_numbers(&read.blocks),
        other => panic!("blocks are read, not {other:?}"),
    };
    assert_eq!(
        read(&mut asker, Direction::Forward, 5),
        [5, 6, 7, 8, 9].map(block_id)
    );
    assert_eq!(
        read(&mut asker, Direction::Backward, 3),
        [1, 2, 3].map(block_id)
    );
    assert_eq!(
        read(&mut asker, Direction::Backward, 100),
        [0, 1, 2, 3].map(block_id)
    );
    assert_eq!(read(&mut asker, Direction::Forward, 100).len(), 7);
}

#[test]
fn reading_beside_a_block_that_is_not_there_is_refused() {
    let mut asker = Asker::open_new();
    let request = BlocksRequest {
        note_order: notebook_model::NoteOrder::Created,
        from: block_id(4),
        direction: Direction::Forward,
        count: 1,
    };
    assert_eq!(
        asker.ask(StorageRequest::ReadBlocks(request)),
        Err(StoreError::UnknownBlock)
    );
}

#[test]
fn a_save_changes_moves_and_removes_blocks_and_notes() {
    let mut asker = Asker::open_new();
    save(&mut asker, notebook_save(3, 2));
    let mut moved = note_blocks(2, &["moved to note 2"], 0).remove(0);
    moved.block = notebook_model::Block::new(notebook_model::BlockParts {
        order_key: OrderKey::between(None, notebook_save(3, 2).blocks[4].block.order_key().into()),
        ..moved.block.into_parts()
    })
    .expect("a block");
    save(
        &mut asker,
        Save {
            blocks: vec![moved],
            blocks_to_remove: vec![block_id(5)],
            notes_to_remove: vec![note_id(1)],
            ..Save::default()
        },
    );
    let notebook = launch(&mut asker, 100, 100);
    let notes: Vec<_> = notebook
        .notes
        .iter()
        .map(|note| (note.id, note.block_count))
        .collect();
    assert_eq!(notes, [(note_id(0), 1), (note_id(2), 2)]);
    assert_eq!(
        texts(&notebook.blocks),
        ["note 0 block 1", "moved to note 2", "note 2 block 0"]
    );
}

#[test]
fn a_save_can_put_a_block_where_another_block_it_puts_was() {
    let mut asker = Asker::open_new();
    let written = notebook_save(1, 3);
    save(&mut asker, written.clone());
    let with_order_key = |index: usize, key_of: usize| {
        let mut moved = written.blocks[index].clone();
        moved.block = Block::new(notebook_model::BlockParts {
            order_key: written.blocks[key_of].block.order_key().clone(),
            ..moved.block.into_parts()
        })
        .expect("a block");
        moved
    };
    save(
        &mut asker,
        Save {
            blocks: vec![with_order_key(0, 2), with_order_key(2, 0)],
            ..Save::default()
        },
    );
    let notebook = launch(&mut asker, 100, 100);
    assert_eq!(
        texts(&notebook.blocks),
        ["note 0 block 2", "note 0 block 1", "note 0 block 0"]
    );
    assert_eq!(notebook.notes[0].block_count, 3);
}

#[test]
fn a_save_that_fails_writes_nothing() {
    let mut asker = Asker::open_new();
    save(&mut asker, notebook_save(1, 1));
    let mut failing = notebook_save(2, 1);
    failing.notes.remove(1);
    let answer = asker.ask(StorageRequest::Save(Box::new(Save {
        notebooks: vec![],
        notes: vec![note_to_put(5)],
        ..failing
    })));
    let Err(StoreError::Database(error)) = answer else {
        panic!("a block whose note is missing cannot be saved: {answer:?}");
    };
    assert_eq!(
        error.to_string(),
        "NOT NULL constraint failed: blocks.note_row"
    );
    let notebook = launch(&mut asker, 0, 100);
    assert_eq!(
        notebook
            .notes
            .iter()
            .map(|note| note.id)
            .collect::<Vec<_>>(),
        [note_id(0)]
    );
    assert_eq!(texts(&notebook.blocks), ["note 0 block 0"]);
}

fn note_heights(notebook: &LaunchedNotebook) -> Vec<Option<u32>> {
    notebook.notes.iter().map(|note| note.height).collect()
}

fn measured_save() -> Save {
    let mut written = notebook_save(2, 2);
    written.environment = Some(MeasuredEnvironment {
        environment: ENVIRONMENT,
        used_at: Time::from_unix_millis(CREATED + 6000),
    });
    written.note_heights = vec![
        NoteHeight {
            note: note_id(0),
            height: 44,
        },
        NoteHeight {
            note: note_id(1),
            height: 66,
        },
    ];
    written.viewport_anchor = Some(ViewportAnchorToSave {
        notebook: notebook_id(),
        block: block_id(3),
        distance_below_viewport_top: 30,
        height_above_in_note: Some(22),
    });
    written
}

fn launch_in(
    asker: &mut Asker,
    environment: FingerprintedTextLayoutEnvironment,
    now: i64,
) -> LaunchedNotebook {
    let request = LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        note_order: None,
        notebook: None,
        environment,
        blocks_before: 0,
        blocks_after: 1,
        now: Time::from_unix_millis(now),
    };
    match asker.ask(StorageRequest::ReadAtLaunch(request)) {
        Ok(StorageAnswer::ReadAtLaunch(Some(notebook))) => *notebook,
        other => panic!("the launch read finds a notebook, not {other:?}"),
    }
}

#[test]
fn a_launch_at_the_notebook_end_reads_the_last_blocks_whatever_viewport_anchor_is_saved() {
    let mut asker = Asker::open_new();
    let mut anchored = notebook_save(2, 3);
    anchored.viewport_anchor = Some(ViewportAnchorToSave {
        notebook: notebook_id(),
        block: block_id(1),
        distance_below_viewport_top: 30,
        height_above_in_note: None,
    });
    save(&mut asker, anchored);
    let request = LaunchRequest {
        notebook: None,
        opens_at: LaunchPlace::NotebookEnd,
        note_order: None,
        environment: ENVIRONMENT,
        blocks_before: 1,
        blocks_after: 1,
        now: Time::from_unix_millis(CREATED),
    };
    let Ok(StorageAnswer::ReadAtLaunch(Some(notebook))) =
        asker.ask(StorageRequest::ReadAtLaunch(request))
    else {
        panic!("the launch read finds a notebook");
    };
    let texts: Vec<&str> = (notebook.blocks.iter())
        .map(|note_block| note_block.block.text())
        .collect();
    assert_eq!(texts, ["note 1 block 1", "note 1 block 2"]);
    let anchor = notebook.viewport_anchor.expect("the last block");
    assert_eq!(anchor.distance_below_viewport_top, None);
}

#[test]
fn saved_heights_come_back_in_their_environment_until_a_block_changes() {
    let mut asker = Asker::open_new();
    save(&mut asker, notebook_save(0, 0));
    launch(&mut asker, 0, 0);
    save(&mut asker, measured_save());
    let notebook = launch(&mut asker, 0, 1);
    assert_eq!(note_heights(&notebook), [Some(44), Some(66)]);
    assert_eq!(
        notebook
            .viewport_anchor
            .map(|anchor| anchor.height_above_in_note),
        Some(Some(22))
    );

    let other_environment = FingerprintedTextLayoutEnvironment {
        text_width: 320,
        ..ENVIRONMENT
    };
    let elsewhere = launch_in(&mut asker, other_environment, CREATED);
    assert_eq!(note_heights(&elsewhere), [None, None]);
    assert_eq!(
        elsewhere
            .viewport_anchor
            .map(|anchor| anchor.height_above_in_note),
        Some(None)
    );

    let changed = Save {
        blocks: note_blocks(1, &["changed"], 2),
        ..Save::default()
    };
    save(&mut asker, changed);
    let notebook = launch(&mut asker, 0, 1);
    assert_eq!(note_heights(&notebook), [Some(44), None]);
    let anchor = notebook.viewport_anchor.expect("an anchor");
    assert_eq!(
        (
            anchor.distance_below_viewport_top,
            anchor.height_above_in_note
        ),
        (Some(30), None)
    );
}

#[test]
fn a_save_adds_its_environment_when_the_library_file_lacks_it() {
    let mut asker = Asker::open_new();
    save(&mut asker, measured_save());
    let notebook = launch(&mut asker, 0, 1);
    assert_eq!(note_heights(&notebook), [Some(44), Some(66)]);
    assert_eq!(
        notebook
            .viewport_anchor
            .map(|anchor| anchor.height_above_in_note),
        Some(Some(22))
    );
}

#[test]
fn a_save_that_adds_a_fifth_environment_drops_the_one_used_longest_ago() {
    let mut asker = Asker::open_new();
    save(&mut asker, notebook_save(0, 0));
    launch_in(&mut asker, ENVIRONMENT, CREATED);
    save(&mut asker, measured_save());
    let width = |text_width| FingerprintedTextLayoutEnvironment {
        text_width,
        ..ENVIRONMENT
    };
    for text_width in 1..=3 {
        launch_in(
            &mut asker,
            width(text_width),
            CREATED + 7000 + i64::from(text_width),
        );
    }
    let mut elsewhere = measured_save();
    elsewhere.environment = Some(MeasuredEnvironment {
        environment: width(4),
        used_at: Time::from_unix_millis(CREATED + 8000),
    });
    save(&mut asker, elsewhere);
    let dropped = launch_in(&mut asker, ENVIRONMENT, CREATED + 9000);
    assert_eq!(note_heights(&dropped), [None, None]);
    let kept = launch_in(&mut asker, width(4), CREATED + 9001);
    assert_eq!(note_heights(&kept), [Some(44), Some(66)]);
}

#[test]
fn only_the_four_environments_used_last_are_kept_with_their_heights() {
    let mut asker = Asker::open_new();
    save(&mut asker, notebook_save(0, 0));
    launch_in(&mut asker, ENVIRONMENT, CREATED);
    save(&mut asker, measured_save());
    let width = |text_width| FingerprintedTextLayoutEnvironment {
        text_width,
        ..ENVIRONMENT
    };
    for text_width in 1..=3 {
        launch_in(
            &mut asker,
            width(text_width),
            CREATED + i64::from(text_width),
        );
    }
    let kept = launch_in(&mut asker, ENVIRONMENT, CREATED + 4);
    assert_eq!(note_heights(&kept), [Some(44), Some(66)]);
    assert_eq!(
        kept.viewport_anchor
            .map(|anchor| anchor.height_above_in_note),
        Some(Some(22))
    );

    for text_width in 4..=7 {
        launch_in(
            &mut asker,
            width(text_width),
            CREATED + 10 + i64::from(text_width),
        );
    }
    let dropped = launch_in(&mut asker, ENVIRONMENT, CREATED + 20);
    assert_eq!(note_heights(&dropped), [None, None]);
    assert_eq!(
        dropped
            .viewport_anchor
            .map(|anchor| anchor.height_above_in_note),
        Some(None)
    );
}
