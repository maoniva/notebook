use notebook_editing::Edit;
use notebook_editor::{NamedAction, kind_edit};
use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, OrderKey, Time,
};

const UNCHECKED: Kind = Kind::Checkbox { checked: false };
const CHECKED: Kind = Kind::Checkbox { checked: true };

fn id(number: u8) -> BlockId {
    BlockId::new(Id::new(
        Time::from_unix_millis(1_700_000_000_000),
        [number; 10],
    ))
}

fn touched(kinds: &[Kind]) -> Vec<NoteBlock> {
    kinds
        .iter()
        .zip(1..)
        .map(|(kind, number)| NoteBlock {
            note: NoteId::new(Id::new(Time::from_unix_millis(1_700_000_000_000), [0; 10])),
            block: Block::new(BlockParts {
                id: id(number),
                order_key: OrderKey::between(None, None),
                kind: *kind,
                indent: Indent::new(0).expect("an indent"),
                text: String::new(),
                spans: Vec::new(),
                sources: Vec::new(),
                annotations: Vec::new(),
            })
            .expect("a block"),
        })
        .collect()
}

fn set_kind(last: u8, kind: Kind) -> Edit {
    Edit::SetKind {
        first: id(1),
        last: id(last),
        kind,
    }
}

#[test]
fn a_heading_or_body_action_sets_the_kind_of_every_block_the_selection_touches() {
    assert_eq!(
        [
            kind_edit(
                NamedAction::SetKind(Kind::LargeHeading),
                &touched(&[Kind::Body, Kind::Bullet])
            ),
            kind_edit(
                NamedAction::SetKind(Kind::Body),
                &touched(&[Kind::SmallHeading])
            ),
        ],
        [
            Some(set_kind(2, Kind::LargeHeading)),
            Some(set_kind(1, Kind::Body))
        ]
    );
}

#[test]
fn a_list_action_makes_list_items_and_again_turns_them_back_to_body() {
    let bullet = NamedAction::ToggleListKind(Kind::Bullet);
    let checkbox = NamedAction::ToggleListKind(UNCHECKED);
    assert_eq!(
        [
            kind_edit(bullet, &touched(&[Kind::Body, Kind::Bullet])),
            kind_edit(bullet, &touched(&[Kind::Bullet, Kind::Bullet])),
            kind_edit(
                NamedAction::ToggleListKind(Kind::Numbered),
                &touched(&[Kind::Bullet])
            ),
            kind_edit(checkbox, &touched(&[CHECKED, Kind::Body])),
            kind_edit(checkbox, &touched(&[CHECKED, UNCHECKED])),
        ],
        [
            Some(set_kind(2, Kind::Bullet)),
            Some(set_kind(2, Kind::Body)),
            Some(set_kind(1, Kind::Numbered)),
            Some(set_kind(2, UNCHECKED)),
            Some(set_kind(2, Kind::Body)),
        ]
    );
}

#[test]
fn check_or_uncheck_checks_the_checkbox_list_items_touched_unless_every_one_is_checked() {
    let checked = |first: u8, last: u8, checked: bool| {
        Some(Edit::SetChecked {
            first: id(first),
            last: id(last),
            checked,
        })
    };
    assert_eq!(
        [
            kind_edit(
                NamedAction::ToggleChecked,
                &touched(&[Kind::Body, CHECKED, UNCHECKED])
            ),
            kind_edit(
                NamedAction::ToggleChecked,
                &touched(&[CHECKED, Kind::Body, CHECKED])
            ),
            kind_edit(NamedAction::ToggleChecked, &touched(&[Kind::Body])),
            kind_edit(NamedAction::Undo, &touched(&[CHECKED])),
            kind_edit(NamedAction::SetKind(Kind::Body), &[]),
        ],
        [checked(1, 3, true), checked(1, 3, false), None, None, None]
    );
}
