use std::collections::BTreeSet;

use notebook_model::{NotebookId, Time};

use crate::plain_fields::merge_plain;

/// A notebook's synced fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotebookFields {
    /// Its name.
    pub name: String,
    /// When it was made.
    pub created: Time,
}

/// Merges `local`, this device's copy of a notebook, and `remote`, the server's, three ways against `base`: the name
/// and created are plain fields.
#[must_use]
pub fn merge_notebook(
    base: Option<&NotebookFields>,
    local: &NotebookFields,
    remote: &NotebookFields,
) -> NotebookFields {
    NotebookFields {
        name: merge_plain(base.map(|base| &base.name), &local.name, &remote.name),
        created: merge_plain(
            base.map(|base| &base.created),
            &local.created,
            &remote.created,
        ),
    }
}

/// A notebook as the names rule sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedNotebook {
    /// The notebook.
    pub id: NotebookId,
    /// Its name.
    pub name: String,
    /// When it was made.
    pub created: Time,
}

/// The notebooks of `notebooks` that must be renamed so that no two share a name without regard to case, each with
/// its new name, in the order of their making.
///
/// The oldest notebook of each name, by created and then by id, keeps it. Each other takes the name followed by a
/// space and the smallest whole number from 2 that no notebook holds, in the order of their making, so the answer
/// depends only on the notebooks and not on their order.
#[must_use]
pub fn unique_notebook_names(notebooks: &[NamedNotebook]) -> Vec<(NotebookId, String)> {
    let mut in_order: Vec<&NamedNotebook> = notebooks.iter().collect();
    in_order.sort_by_key(|notebook| (notebook.created, notebook.id));
    let mut taken = BTreeSet::new();
    let mut numbered = Vec::new();
    for notebook in in_order {
        if !taken.insert(compared(&notebook.name)) {
            numbered.push(notebook);
        }
    }
    let mut renamed = Vec::new();
    let numbers = 2..=notebooks.len() + 2;
    for notebook in numbered {
        let name = numbers
            .clone()
            .map(|number| format!("{} {number}", notebook.name))
            .find(|name| !taken.contains(&compared(name)))
            .unwrap_or_default();
        taken.insert(compared(&name));
        renamed.push((notebook.id, name));
    }
    renamed
}

fn compared(name: &str) -> String {
    name.to_ascii_lowercase()
}
