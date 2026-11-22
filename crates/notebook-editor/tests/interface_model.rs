use std::collections::HashMap;

use notebook_editing::{LoadedRun, Patch};
use notebook_editor::{
    Action, Applied, Ask, CaretBlock, CaretMovement, ContentChange, DatesRead, InterfaceModel,
    LoadedNotebook, NamedAction, NoteBlockCount, NoteEnd, NotebookEnd, OpenSidebars, ReadFirst,
    Sidebar, StepPatch, TextInputChange, TextSizeChange, TextSizeSteps, ToolbarShowing,
    WindowFocus,
};
use notebook_model::{
    Block, BlockId, BlockParts, Formats, Id, Indent, Kind, NoteBlock, NoteId, OrderKey, Selection,
    TextOffset, TextPosition, Time,
};
use text_layout::{Fonts, Paragraph, ParagraphLayout, ParagraphStyle};

mod text_input;
mod toolbar;

const STEPS: TextSizeSteps = TextSizeSteps {
    sizes: &[11, 13, 15],
    default: 13,
};

const STYLE: ParagraphStyle = ParagraphStyle {
    font_size: 13,
    line_height: 18,
    weight: 400,
    bold_weight: 700,
};

fn id(number: u8) -> Id {
    Id::new(Time::from_unix_millis(1_700_000_000_000), [number; 10])
}

pub fn block_id(number: u8) -> BlockId {
    BlockId::new(id(number))
}

fn note_id(number: u8) -> NoteId {
    NoteId::new(id(100 + number))
}

pub fn at(block: u8, text: &str, byte: usize) -> TextPosition {
    TextPosition::new(
        block_id(block),
        TextOffset::new(text, byte).expect("a character boundary"),
    )
}

pub fn caret(block: u8, text: &str, byte: usize) -> Selection {
    Selection::caret(at(block, text, byte))
}

enum UndoStep {
    NoStep,
    NotLoaded,
    Ready(Patch),
}

pub struct FixedNotebook {
    blocks: Vec<NoteBlock>,
    reaches_start: bool,
    reaches_end: bool,
    layouts: HashMap<BlockId, ParagraphLayout>,
    notes: Vec<NoteBlockCount>,
    undo: UndoStep,
    reads_made: Vec<ReadFirst>,
    new_ids: u8,
}

impl FixedNotebook {
    pub fn of(blocks: &[(u8, &str)]) -> Self {
        let mut fonts = Fonts::bundled();
        let mut order_key: Option<OrderKey> = None;
        let mut notes: Vec<NoteBlockCount> = Vec::new();
        let note_blocks: Vec<NoteBlock> = (1..)
            .zip(blocks)
            .map(|(number, &(note, text))| {
                let key = OrderKey::between(order_key.as_ref(), None);
                order_key = Some(key.clone());
                match notes.last_mut() {
                    Some(last) if last.note == note_id(note) => last.block_count += 1,
                    _ => notes.push(NoteBlockCount {
                        note: note_id(note),
                        block_count: 1,
                    }),
                }
                NoteBlock {
                    note: note_id(note),
                    block: body(number, key, text),
                }
            })
            .collect();
        let layouts = note_blocks
            .iter()
            .map(|note_block| {
                let paragraph = Paragraph::plain(note_block.block.text(), STYLE);
                (
                    note_block.block.id(),
                    fonts.lay_out_paragraph(paragraph, 2000),
                )
            })
            .collect();
        Self {
            blocks: note_blocks,
            reaches_start: true,
            reaches_end: true,
            layouts,
            notes,
            undo: UndoStep::NoStep,
            reads_made: Vec::new(),
            new_ids: 50,
        }
    }
}

impl FixedNotebook {
    pub fn with_kind(mut self, block: u8, kind: Kind) -> Self {
        for note_block in &mut self.blocks {
            if note_block.block.id() == block_id(block) {
                let parts = note_block.block.clone().into_parts();
                note_block.block = Block::new(BlockParts { kind, ..parts }).expect("a block");
            }
        }
        self
    }
}

fn body(number: u8, order_key: OrderKey, text: &str) -> Block {
    Block::new(BlockParts {
        id: block_id(number),
        order_key,
        kind: Kind::Body,
        indent: Indent::new(0).expect("an indent"),
        text: text.to_owned(),
        spans: Vec::new(),
    })
    .expect("a block")
}

impl LoadedNotebook for FixedNotebook {
    fn run(&self) -> LoadedRun<'_> {
        LoadedRun {
            blocks: &self.blocks,
            reaches_start: self.reaches_start,
            reaches_end: self.reaches_end,
        }
    }

    fn caret_blocks(&self) -> Vec<CaretBlock<'_>> {
        self.blocks
            .iter()
            .map(|note_block| CaretBlock {
                block: note_block.block.id(),
                text: note_block.block.text(),
                layout: &self.layouts[&note_block.block.id()],
                paragraph_left: 0.0,
            })
            .collect()
    }

    fn notes(&self) -> &[NoteBlockCount] {
        &self.notes
    }

    fn step_to_undo(&self) -> StepPatch<'_> {
        match &self.undo {
            UndoStep::NoStep => StepPatch::NoStep,
            UndoStep::NotLoaded => StepPatch::NotLoaded,
            UndoStep::Ready(patch) => StepPatch::Ready(patch),
        }
    }

    fn step_to_redo(&self) -> StepPatch<'_> {
        StepPatch::NoStep
    }

    fn reads_made(&self) -> &[ReadFirst] {
        &self.reads_made
    }

    fn new_block_id(&mut self) -> BlockId {
        self.new_ids += 1;
        block_id(self.new_ids)
    }

    fn new_note_id(&mut self) -> NoteId {
        self.new_ids += 1;
        note_id(self.new_ids)
    }
}

/// The formats text typed over `selection` at the start of the notebook's first block takes, as typing reads them:
/// the typing format when it was set at `selection`, and otherwise the plain text's.
pub fn typed_formats(
    model: &InterfaceModel,
    selection: Selection,
    notebook: &FixedNotebook,
) -> Formats {
    model.typing_formats_at(selection, &notebook.blocks[0].block, TextOffset::START)
}

pub fn model_with(selection: Selection) -> InterfaceModel {
    let mut model = InterfaceModel::new(13, STEPS);
    let mut notebook = FixedNotebook::of(&[]);
    model
        .apply(Action::DragSelection(selection), &mut notebook)
        .expect("setting the selection reads nothing");
    model
}

pub fn apply(
    model: &mut InterfaceModel,
    action: NamedAction,
    notebook: &mut FixedNotebook,
) -> Result<Applied, ReadFirst> {
    model.apply(Action::Named(action), notebook)
}

pub fn described(changes: &[ContentChange]) -> Vec<String> {
    let texts = |patch: &Patch| {
        patch
            .put
            .iter()
            .map(|put| format!("{:?}", put.block.text()))
            .collect::<Vec<_>>()
            .join(" ")
    };
    changes
        .iter()
        .map(|change| match change {
            ContentChange::Edit { planned, joining } => {
                format!("{joining:?} edit putting {}", texts(&planned.patch))
            }
            ContentChange::EditWithoutUndo(planned) => {
                format!("edit without undo putting {}", texts(&planned.patch))
            }
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn moving_right_moves_the_caret_and_asks_to_reveal_it_and_tell_text_input() {
    let mut notebook = FixedNotebook::of(&[(1, "ab"), (1, "cd")]);
    let mut model = model_with(caret(1, "ab", 2));

    let applied = apply(
        &mut model,
        NamedAction::Move(CaretMovement::Right),
        &mut notebook,
    );

    assert_eq!(
        applied,
        Ok(Applied {
            taken: true,
            changes: Vec::new(),
            asks: vec![
                Ask::Reveal(at(2, "cd", 0)),
                Ask::TellTextInput(TextInputChange::Selection)
            ],
        })
    );
    assert_eq!(model.selection(), Some(caret(2, "cd", 0)));
}

#[test]
fn a_move_from_the_last_loaded_block_reads_the_blocks_beside_it_first_and_changes_nothing() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    notebook.reaches_end = false;
    let mut model = model_with(caret(1, "ab", 1));
    let before = model.clone();

    let refused = apply(
        &mut model,
        NamedAction::Extend(CaretMovement::Right),
        &mut notebook,
    );

    assert_eq!(refused, Err(ReadFirst::BlocksBeside(at(1, "ab", 1))));
    assert_eq!(model, before);

    notebook
        .reads_made
        .push(ReadFirst::BlocksBeside(at(1, "ab", 1)));
    let applied = apply(
        &mut model,
        NamedAction::Extend(CaretMovement::Right),
        &mut notebook,
    )
    .expect("the read was made");

    assert!(applied.taken);
    assert_eq!(
        model.selection(),
        Some(Selection {
            anchor: at(1, "ab", 1),
            head: at(1, "ab", 2),
        })
    );
}

#[test]
fn an_action_on_a_selection_that_was_let_go_of_reads_it_back_first() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(9, "", 0));

    let refused = apply(&mut model, NamedAction::SelectAll, &mut notebook);
    let undo = apply(&mut model, NamedAction::Undo, &mut notebook);

    assert_eq!(refused, Err(ReadFirst::Selection));
    assert_eq!(undo.map(|applied| applied.taken), Ok(false));
}

#[test]
fn deleting_backward_is_a_typing_edit_that_tells_text_input_of_the_text() {
    let mut notebook = FixedNotebook::of(&[(1, "abc")]);
    let mut model = model_with(caret(1, "abc", 3));

    let applied = apply(
        &mut model,
        NamedAction::Delete(CaretMovement::Left),
        &mut notebook,
    )
    .expect("every block is loaded");

    assert_eq!(described(&applied.changes), ["Typing edit putting \"ab\""]);
    assert_eq!(
        applied.asks,
        [
            Ask::Reveal(at(1, "ab", 2)),
            Ask::TellTextInput(TextInputChange::TextAndSelection)
        ]
    );
    assert_eq!(model.selection(), Some(caret(1, "ab", 2)));
}

#[test]
fn splitting_over_a_selection_deletes_it_and_plans_the_split_on_the_blocks_the_deletion_leaves() {
    let mut notebook = FixedNotebook::of(&[(1, "abcd")]);
    let mut model = model_with(Selection {
        anchor: at(1, "abcd", 1),
        head: at(1, "abcd", 3),
    });

    let applied =
        apply(&mut model, NamedAction::SplitBlock, &mut notebook).expect("every block is loaded");

    assert_eq!(
        described(&applied.changes),
        [
            "Typing edit putting \"ad\"",
            "Typing edit putting \"a\" \"d\""
        ]
    );
    assert_eq!(model.selection(), Some(caret(51, "d", 0)));
}

#[test]
fn undo_reads_its_step_when_it_is_not_loaded_and_puts_back_its_selection_when_it_is() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    notebook.undo = UndoStep::NotLoaded;
    let mut model = model_with(caret(1, "ab", 2));

    assert_eq!(
        apply(&mut model, NamedAction::Undo, &mut notebook),
        Err(ReadFirst::UndoStep)
    );
    notebook.reads_made.push(ReadFirst::UndoStep);
    assert_eq!(
        apply(&mut model, NamedAction::Undo, &mut notebook).map(|applied| applied.taken),
        Ok(false)
    );

    notebook.undo = UndoStep::Ready(Patch::unchanged(caret(1, "ab", 0)));
    let applied = apply(&mut model, NamedAction::Undo, &mut notebook).expect("the step is loaded");

    assert_eq!(applied.changes, [ContentChange::Undo]);
    assert_eq!(model.selection(), Some(caret(1, "ab", 0)));
}

#[test]
fn a_format_action_at_a_caret_sets_the_typing_format_and_another_action_lets_go_of_it() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 1));

    let applied = apply(
        &mut model,
        NamedAction::ToggleFormat(Formats::BOLD),
        &mut notebook,
    )
    .expect("every block is loaded");

    assert_eq!(applied.changes, []);
    assert_eq!(
        model.typing_formats_at(
            caret(1, "ab", 1),
            &notebook.blocks[0].block,
            TextOffset::START
        ),
        Formats::BOLD
    );

    apply(&mut model, NamedAction::Copy, &mut notebook).expect("every block is loaded");

    assert_eq!(
        typed_formats(&model, caret(1, "ab", 1), &notebook),
        Formats::NONE
    );
}

#[test]
fn select_all_reads_the_whole_note_and_selects_it() {
    let mut notebook = FixedNotebook::of(&[(1, "ab"), (1, "cd"), (2, "ef")]);
    let mut model = model_with(caret(2, "cd", 1));

    assert_eq!(
        apply(&mut model, NamedAction::SelectAll, &mut notebook),
        Err(ReadFirst::WholeNote(note_id(1)))
    );
    notebook.reads_made.push(ReadFirst::WholeNote(note_id(1)));
    apply(&mut model, NamedAction::SelectAll, &mut notebook).expect("the note was read");

    assert_eq!(
        model.selection(),
        Some(Selection {
            anchor: at(1, "ab", 0),
            head: at(2, "cd", 2),
        })
    );
}

#[test]
fn moving_to_the_notebook_end_reads_it_and_asks_to_jump_there() {
    let mut notebook = FixedNotebook::of(&[(1, "ab"), (2, "cd")]);
    notebook.reads_made.push(ReadFirst::NotebookEnd);
    let mut model = model_with(caret(1, "ab", 0));

    let applied = apply(
        &mut model,
        NamedAction::MoveToNotebookEnd(NotebookEnd::End),
        &mut notebook,
    );

    assert_eq!(
        applied.map(|applied| applied.asks),
        Ok(vec![
            Ask::JumpToNotebookEnd(NotebookEnd::End),
            Ask::TellTextInput(TextInputChange::Selection)
        ])
    );
    assert_eq!(model.selection(), Some(caret(2, "cd", 2)));
}

fn three_notes() -> FixedNotebook {
    FixedNotebook::of(&[(1, "ab"), (2, "cd"), (2, "ef"), (3, "gh")])
}

#[test]
fn moving_to_the_note_start_goes_to_its_first_block_and_on_to_the_note_before_once_there() {
    let mut notebook = three_notes();
    let mut model = model_with(caret(3, "ef", 1));
    let to_start = NamedAction::MoveToNoteEnd(NoteEnd::Start);

    let applied = apply(&mut model, to_start, &mut notebook);

    assert_eq!(
        applied,
        Ok(Applied {
            taken: true,
            changes: Vec::new(),
            asks: vec![
                Ask::Reveal(at(2, "cd", 0)),
                Ask::TellTextInput(TextInputChange::Selection)
            ],
        })
    );
    assert_eq!(model.selection(), Some(caret(2, "cd", 0)));

    apply(&mut model, to_start, &mut notebook).expect("the notes are loaded");
    assert_eq!(model.selection(), Some(caret(1, "ab", 0)));

    let at_first_note = apply(&mut model, to_start, &mut notebook);
    assert_eq!(at_first_note.map(|applied| applied.taken), Ok(true));
    assert_eq!(model.selection(), Some(caret(1, "ab", 0)));
}

#[test]
fn moving_to_the_note_end_makes_a_selection_a_caret_at_the_end_and_stays_at_the_last_note_end() {
    let mut notebook = three_notes();
    let mut model = model_with(Selection {
        anchor: at(1, "ab", 1),
        head: at(2, "cd", 1),
    });
    let to_end = NamedAction::MoveToNoteEnd(NoteEnd::End);

    apply(&mut model, to_end, &mut notebook).expect("the notes are loaded");
    assert_eq!(model.selection(), Some(caret(3, "ef", 2)));

    apply(&mut model, to_end, &mut notebook).expect("the notes are loaded");
    assert_eq!(model.selection(), Some(caret(4, "gh", 2)));

    apply(&mut model, to_end, &mut notebook).expect("the notes are loaded");
    assert_eq!(model.selection(), Some(caret(4, "gh", 2)));
}

#[test]
fn extending_to_the_note_end_keeps_the_anchor_and_goes_on_to_the_note_after_once_there() {
    let mut notebook = three_notes();
    let mut model = model_with(caret(2, "cd", 1));
    let to_end = NamedAction::ExtendToNoteEnd(NoteEnd::End);

    apply(&mut model, to_end, &mut notebook).expect("the notes are loaded");
    assert_eq!(
        model.selection(),
        Some(Selection {
            anchor: at(2, "cd", 1),
            head: at(3, "ef", 2),
        })
    );

    apply(&mut model, to_end, &mut notebook).expect("the notes are loaded");
    assert_eq!(
        model.selection(),
        Some(Selection {
            anchor: at(2, "cd", 1),
            head: at(4, "gh", 2),
        })
    );

    let to_start = NamedAction::ExtendToNoteEnd(NoteEnd::Start);
    apply(&mut model, to_start, &mut notebook).expect("the notes are loaded");
    assert_eq!(
        model.selection(),
        Some(Selection {
            anchor: at(2, "cd", 1),
            head: at(4, "gh", 0),
        })
    );
}

#[test]
fn a_note_start_that_is_not_loaded_is_read_with_the_rest_of_the_note_first() {
    let mut notebook = FixedNotebook::of(&[(2, "cd"), (2, "ef"), (3, "gh")]);
    notebook.reaches_start = false;
    let mut model = model_with(caret(2, "ef", 1));
    let before = model.clone();
    let to_start = NamedAction::ExtendToNoteEnd(NoteEnd::Start);

    let refused = apply(&mut model, to_start, &mut notebook);

    assert_eq!(refused, Err(ReadFirst::RestOfNotes(caret(2, "ef", 1))));
    assert_eq!(model, before);
}

#[test]
fn going_on_to_a_note_before_that_is_not_loaded_in_full_reads_the_rest_of_it_first() {
    let mut notebook = FixedNotebook::of(&[(1, "ab"), (2, "cd"), (2, "ef")]);
    notebook.reaches_start = false;
    let mut model = model_with(caret(2, "cd", 0));

    let refused = apply(
        &mut model,
        NamedAction::MoveToNoteEnd(NoteEnd::Start),
        &mut notebook,
    );

    assert_eq!(refused, Err(ReadFirst::RestOfNotes(caret(1, "ab", 0))));
    notebook
        .reads_made
        .push(ReadFirst::RestOfNotes(caret(1, "ab", 0)));
    apply(
        &mut model,
        NamedAction::MoveToNoteEnd(NoteEnd::Start),
        &mut notebook,
    )
    .expect("the read was made");
    assert_eq!(model.selection(), Some(caret(1, "ab", 0)));
}

#[test]
fn new_note_adds_a_note_after_ending_the_undo_step_and_goes_to_it() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 2));

    let applied =
        apply(&mut model, NamedAction::NewNote, &mut notebook).expect("the end is loaded");

    assert_eq!(
        described(&applied.changes),
        ["EndUndoStep", "edit without undo putting \"\""]
    );
    assert_eq!(
        applied.asks,
        [
            Ask::JumpToNoteView(note_id(51)),
            Ask::Reveal(at(52, "", 0)),
            Ask::TellTextInput(TextInputChange::TextAndSelection),
            Ask::RaiseKeyboard
        ]
    );
    assert_eq!(model.selection(), Some(caret(52, "", 0)));
}

#[test]
fn new_note_goes_to_the_newest_note_when_it_is_blank() {
    let mut notebook = FixedNotebook::of(&[(1, "ab"), (2, " ")]);
    let mut model = model_with(caret(1, "ab", 2));

    let applied =
        apply(&mut model, NamedAction::NewNote, &mut notebook).expect("the end is loaded");

    assert_eq!(applied.changes, []);
    assert_eq!(model.selection(), Some(caret(2, " ", 0)));
}

#[test]
fn indenting_is_taken_even_when_it_changes_nothing() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = model_with(caret(1, "ab", 0));

    let applied = apply(&mut model, NamedAction::Outdent, &mut notebook);

    assert_eq!(
        applied,
        Ok(Applied {
            taken: true,
            ..Applied::default()
        })
    );
}

#[test]
fn a_cut_asks_to_write_the_clipboard_and_names_the_selection_it_deletes() {
    let mut notebook = FixedNotebook::of(&[(1, "abc")]);
    let selection = Selection {
        anchor: at(1, "abc", 0),
        head: at(1, "abc", 2),
    };
    let mut model = model_with(selection);

    let applied = apply(&mut model, NamedAction::Cut, &mut notebook).expect("loaded");

    let [Ask::WriteClipboard { content, cut }] = applied.asks.as_slice() else {
        panic!(
            "a cut asks only to write the clipboard, not {:?}",
            applied.asks
        );
    };
    assert_eq!(content.plain_text(), Some("ab"));
    assert_eq!(*cut, Some(selection));
    assert_eq!(applied.changes, []);
}

#[test]
fn the_text_size_steps_through_the_sizes_and_stays_at_the_largest() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = InterfaceModel::new(13, STEPS);
    let mut sizes = Vec::new();
    for change in [
        TextSizeChange::Larger,
        TextSizeChange::Larger,
        TextSizeChange::Smaller,
        TextSizeChange::Default,
    ] {
        apply(
            &mut model,
            NamedAction::ChangeTextSize(change),
            &mut notebook,
        )
        .expect("the text size reads nothing");
        sizes.push(model.text_size());
    }

    assert_eq!(sizes, [15, 15, 13, 13]);
}

#[test]
fn the_caret_is_placed_at_launch_only_while_there_is_no_selection() {
    let mut notebook = FixedNotebook::of(&[(1, "ab")]);
    let mut model = InterfaceModel::new(13, STEPS);

    let placed = model.apply(Action::PlaceCaretAtLaunch(at(1, "ab", 2)), &mut notebook);
    let again = model.apply(Action::PlaceCaretAtLaunch(at(1, "ab", 0)), &mut notebook);

    assert_eq!(placed.map(|applied| applied.taken), Ok(true));
    assert_eq!(again.map(|applied| applied.taken), Ok(false));
    assert_eq!(model.selection(), Some(caret(1, "ab", 2)));
}

#[test]
fn window_focus_is_held_as_the_host_last_said() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = InterfaceModel::new(13, STEPS);
    let unfocused_at_first = model.window_focused();

    model
        .apply(Action::FocusWindow(WindowFocus::Gained), &mut notebook)
        .expect("focus reads nothing");

    assert!(!unfocused_at_first);
    assert!(model.window_focused());
}

fn toolbar_after_edit_menu_asks(
    model: &mut InterfaceModel,
    taps_in_place: &[bool],
) -> Vec<ToolbarShowing> {
    let mut notebook = FixedNotebook::of(&[(1, "ab cd")]);
    taps_in_place
        .iter()
        .map(|&after_tap_in_place| {
            model
                .apply(Action::EditMenuWanted { after_tap_in_place }, &mut notebook)
                .expect("the platform's edit menu reads nothing");
            model.toolbar()
        })
        .collect()
}

#[test]
fn a_tap_on_the_caret_in_place_shows_the_toolbar_and_the_next_hides_it() {
    let mut model = model_with(caret(1, "ab cd", 2));

    let showing = toolbar_after_edit_menu_asks(&mut model, &[true, true, true, false, false]);

    assert_eq!(
        showing,
        [
            ToolbarShowing::Shown,
            ToolbarShowing::Hidden,
            ToolbarShowing::Shown,
            ToolbarShowing::Shown,
            ToolbarShowing::Shown,
        ]
    );
}

#[test]
fn a_tap_in_place_over_a_selected_word_keeps_the_toolbar_shown() {
    let word = Selection {
        anchor: at(1, "ab cd", 3),
        head: at(1, "ab cd", 5),
    };
    let mut model = model_with(word);

    let showing = toolbar_after_edit_menu_asks(&mut model, &[false, true, true]);

    assert_eq!(
        showing,
        [
            ToolbarShowing::Shown,
            ToolbarShowing::Shown,
            ToolbarShowing::Shown,
        ]
    );
}

#[test]
fn the_notes_sidebar_is_open_at_a_first_launch_and_its_action_closes_and_opens_it() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = InterfaceModel::new(13, STEPS);
    let mut open = vec![model.open_sidebars()];
    for _ in 0..2 {
        let applied = apply(
            &mut model,
            NamedAction::ToggleSidebar(Sidebar::Notes),
            &mut notebook,
        )
        .expect("a sidebar reads nothing");
        assert!(applied.taken);
        open.push(model.open_sidebars());
    }
    let notes_only = OpenSidebars {
        notes: true,
        info: false,
    };
    assert_eq!(open, [notes_only, OpenSidebars::default(), notes_only]);
}

#[test]
fn the_sidebars_a_device_kept_replace_those_of_a_first_launch() {
    let kept = OpenSidebars {
        notes: false,
        info: true,
    };
    let model = InterfaceModel::new(13, STEPS).with_open_sidebars(kept);
    assert_eq!(model.open_sidebars(), kept);
}

#[test]
fn the_info_sidebar_s_action_opens_it_beside_the_notes_sidebar_and_closes_it() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = InterfaceModel::new(13, STEPS);
    let mut open = Vec::new();
    for _ in 0..2 {
        apply(
            &mut model,
            NamedAction::ToggleSidebar(Sidebar::Info),
            &mut notebook,
        )
        .expect("a sidebar reads nothing");
        open.push(model.open_sidebars());
    }
    let both = OpenSidebars {
        notes: true,
        info: true,
    };
    assert_eq!(open, [both, OpenSidebars::AT_FIRST_LAUNCH]);
}

#[test]
fn dates_read_in_full_until_their_action_switches_them_to_relative_and_back() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = InterfaceModel::new(13, STEPS);
    let mut read = vec![model.dates_read()];
    for _ in 0..2 {
        let applied = apply(&mut model, NamedAction::ToggleRelativeDates, &mut notebook)
            .expect("dates read nothing");
        assert!(applied.taken);
        read.push(model.dates_read());
    }
    assert_eq!(
        read,
        [DatesRead::Full, DatesRead::Relative, DatesRead::Full]
    );
}

#[test]
fn how_dates_read_on_a_device_replaces_the_full_dates_of_a_first_launch() {
    let model = InterfaceModel::new(13, STEPS).with_dates_read(DatesRead::Relative);
    assert_eq!(model.dates_read(), DatesRead::Relative);
}
