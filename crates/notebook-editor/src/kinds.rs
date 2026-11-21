use notebook_editing::{Edit, IndentStep};
use notebook_model::{Kind, NoteBlock};

use crate::actions::NamedAction;

/// The edit a kind action makes on `touched`, the blocks the selection touches in notebook order.
///
/// It is `None` for another action, for no blocks, and for checking or unchecking when no checkbox list item is
/// touched.
/// A heading or body action sets the kind of every block touched. A list action sets the list kind, or body when
/// every block touched already has it, every checkbox list item counting as the kind checkbox. Checking or
/// unchecking checks the checkbox list items touched, or unchecks them when every one is checked.
#[must_use]
pub fn kind_edit(action: NamedAction, touched: &[NoteBlock]) -> Option<Edit> {
    let first = touched.first()?.block.id();
    let last = touched.last()?.block.id();
    let kinds = || touched.iter().map(|note_block| note_block.block.kind());
    match action {
        NamedAction::SetKind(kind) => Some(Edit::SetKind { first, last, kind }),
        NamedAction::ToggleListKind(kind) => {
            let every_one_has_it = kinds().all(|touched_kind| same_kind(touched_kind, kind));
            Some(Edit::SetKind {
                first,
                last,
                kind: if every_one_has_it { Kind::Body } else { kind },
            })
        }
        NamedAction::ToggleChecked => {
            let mut checkboxes = kinds().filter_map(|kind| match kind {
                Kind::Checkbox { checked } => Some(checked),
                _ => None,
            });
            let first_checked = checkboxes.next()?;
            let every_one_checked = first_checked && checkboxes.all(|checked| checked);
            Some(Edit::SetChecked {
                first,
                last,
                checked: !every_one_checked,
            })
        }
        _ => None,
    }
}

/// The edit indent or outdent makes on `touched`, the blocks the selection touches in notebook order: one step deeper
/// or shallower for every one of them. It is `None` for another action and for no blocks.
#[must_use]
pub fn indent_edit(action: NamedAction, touched: &[NoteBlock]) -> Option<Edit> {
    let step = match action {
        NamedAction::Indent => IndentStep::Deeper,
        NamedAction::Outdent => IndentStep::Shallower,
        _ => return None,
    };
    Some(Edit::ChangeIndent {
        first: touched.first()?.block.id(),
        last: touched.last()?.block.id(),
        step,
    })
}

/// The edit moving blocks up or down makes on `touched`, the blocks the selection touches in notebook order. It is
/// `None` for another action and for no blocks.
#[must_use]
pub fn move_edit(action: NamedAction, touched: &[NoteBlock]) -> Option<Edit> {
    let NamedAction::MoveBlocks(direction) = action else {
        return None;
    };
    Some(Edit::MoveBlocks {
        first: touched.first()?.block.id(),
        last: touched.last()?.block.id(),
        direction,
    })
}

fn same_kind(one: Kind, other: Kind) -> bool {
    std::mem::discriminant(&one) == std::mem::discriminant(&other)
}
