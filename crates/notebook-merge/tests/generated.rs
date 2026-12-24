use std::collections::{BTreeMap, BTreeSet};

use notebook_merge::{
    BlockMerge, NamedNotebook, NoteFields, NotebookFields, merge_block, merge_note, merge_notebook,
    order_key_clash, unique_notebook_names,
};
use notebook_model::{
    Block, BlockId, BlockParts, Formats, Id, Indent, Kind, NoteBlock, NotebookId, OrderKey, Span,
    TextOffset, Time, notebook_name_key, same_notebook_name,
};
use proptest::prelude::*;
use proptest::test_runner::{Config, FileFailurePersistence, RngAlgorithm, TestRng, TestRunner};

use crate::support::{block_id, key, note_id};

const SEED: u64 = 154;

pub fn check<S: Strategy>(strategy: &S, test: impl Fn(S::Value) -> Result<(), TestCaseError>)
where
    S::Value: std::fmt::Debug,
{
    let seed = std::env::var("NOTEBOOK_MERGE_SEED")
        .ok()
        .and_then(|seed| seed.parse().ok())
        .unwrap_or(SEED);
    let config = Config {
        cases: 256,
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(
            "tests/generated-failures.txt",
        ))),
        ..Config::default()
    };
    let mut seed_bytes = [0; 32];
    seed_bytes[..8].copy_from_slice(&seed.to_le_bytes());
    let rng = TestRng::from_seed(RngAlgorithm::ChaCha, &seed_bytes);
    if let Err(failure) = TestRunner::new_with_rng(config, rng).run(strategy, test) {
        panic!("failed with NOTEBOOK_MERGE_SEED={seed}: {failure}");
    }
}

type Characters = Vec<(char, u8)>;

fn some_characters(length: std::ops::Range<usize>) -> impl Strategy<Value = Characters> {
    proptest::collection::vec(
        (
            proptest::sample::select(vec!['a', 'b', ' ', 'é', '😀']),
            0_u8..32,
        ),
        length,
    )
}

#[derive(Clone, Debug)]
struct SideEdit {
    at: usize,
    removing: usize,
    inserted: Characters,
    formats: std::ops::Range<usize>,
    to: u8,
}

fn some_side_edit() -> impl Strategy<Value = SideEdit> {
    (
        0_usize..8,
        0_usize..4,
        some_characters(0..4),
        0_usize..8,
        0_usize..4,
        0_u8..32,
    )
        .prop_map(|(at, removing, inserted, start, length, to)| SideEdit {
            at,
            removing,
            inserted,
            formats: start..start + length,
            to,
        })
}

fn edited(base: &Characters, edit: &SideEdit) -> Characters {
    let mut characters = base.clone();
    for place in edit.formats.clone() {
        if let Some(character) = characters.get_mut(place) {
            character.1 = edit.to;
        }
    }
    let at = edit.at.min(characters.len());
    let end = (at + edit.removing).min(characters.len());
    characters.splice(at..end, edit.inserted.iter().copied());
    characters
}

#[derive(Clone, Debug)]
struct Fields {
    note: u8,
    kind: u8,
    indent: u8,
    order_key: u8,
}

fn some_fields() -> impl Strategy<Value = Fields> {
    (0_u8..2, 0_u8..3, 0_u8..2, 0_u8..2).prop_map(|(note, kind, indent, order_key)| Fields {
        note,
        kind,
        indent,
        order_key,
    })
}

fn block_of(characters: &Characters, fields: &Fields) -> NoteBlock {
    let text: String = characters.iter().map(|&(character, _)| character).collect();
    let mut spans: Vec<Span> = Vec::new();
    let mut byte = 0;
    for &(character, bits) in characters {
        let next = byte + character.len_utf8();
        let formats = Formats::from_bits(bits).expect("formats");
        let offset = |byte| TextOffset::new(&text, byte).expect("an offset");
        match spans.last_mut() {
            Some(span) if span.end.get() == byte && span.formats == formats => {
                span.end = offset(next);
            }
            _ if bits == 0 => {}
            _ => spans.push(Span {
                start: offset(byte),
                end: offset(next),
                formats,
            }),
        }
        byte = next;
    }
    let kind =
        [Kind::Body, Kind::Bullet, Kind::Checkbox { checked: true }][usize::from(fields.kind)];
    let block = Block::new(BlockParts {
        id: block_id(1),
        order_key: key(&[0x80 + fields.order_key]),
        kind,
        indent: Indent::new(fields.indent).expect("an indent"),
        text,
        spans,
    })
    .expect("a block");
    NoteBlock {
        note: note_id(1 + fields.note),
        block,
    }
}

struct ReducedEdit {
    start: usize,
    end: usize,
    inserted: Vec<char>,
    could_lie: std::ops::Range<usize>,
}

fn reduced_edit(base: &NoteBlock, side: &NoteBlock) -> ReducedEdit {
    let base: Vec<char> = base.block.text().chars().collect();
    let side: Vec<char> = side.block.text().chars().collect();
    let start = base
        .iter()
        .zip(&side)
        .take_while(|(base, side)| base == side)
        .count();
    let end_length = base[start..]
        .iter()
        .rev()
        .zip(side[start..].iter().rev())
        .take_while(|(base, side)| base == side)
        .count();
    let end = base.len() - end_length;
    let inserted = side[start..side.len() - end_length].to_vec();
    let edit_characters: BTreeSet<char> =
        base[start..end].iter().chain(&inserted).copied().collect();
    let slides_over = |place: usize| edit_characters.contains(&base[place]);
    let lowest_start = (0..start)
        .rev()
        .take_while(|&place| slides_over(place))
        .last()
        .unwrap_or(start);
    let highest_end = (end..base.len())
        .take_while(|&place| slides_over(place))
        .last()
        .map_or(end, |place| place + 1);
    ReducedEdit {
        start,
        end,
        inserted,
        could_lie: lowest_start..highest_end,
    }
}

impl ReducedEdit {
    const fn is_empty(&self) -> bool {
        self.start == self.end && self.inserted.is_empty()
    }

    const fn lies_apart_from(&self, other: &Self) -> bool {
        self.could_lie.end < other.could_lie.start || other.could_lie.end < self.could_lie.start
    }

    fn inserted_text(&self) -> String {
        self.inserted.iter().collect()
    }
}

fn with_both_edits(base: &NoteBlock, first: &ReducedEdit, second: &ReducedEdit) -> String {
    let (earlier, later) = if first.start < second.start {
        (first, second)
    } else {
        (second, first)
    };
    let base: Vec<char> = base.block.text().chars().collect();
    base[..earlier.start]
        .iter()
        .chain(&earlier.inserted)
        .chain(&base[earlier.end..later.start])
        .chain(&later.inserted)
        .chain(&base[later.end..])
        .collect()
}

fn some_three_blocks() -> impl Strategy<Value = (NoteBlock, NoteBlock, NoteBlock)> {
    (
        some_characters(0..8),
        some_side_edit(),
        some_side_edit(),
        (some_fields(), some_fields(), some_fields()),
    )
        .prop_map(|(base, local, remote, fields)| {
            (
                block_of(&base, &fields.0),
                block_of(&edited(&base, &local), &fields.1),
                block_of(&edited(&base, &remote), &fields.2),
            )
        })
}

#[test]
fn a_block_changed_alike_on_both_sides_or_on_one_side_only_takes_that_change() {
    check(&some_three_blocks(), |(base, local, remote)| {
        let merged = |base: &NoteBlock, local: &NoteBlock, remote: &NoteBlock| {
            merge_block(Some(base), local, remote)
        };
        prop_assert_eq!(
            merged(&base, &local, &local),
            BlockMerge::Merged(local.clone())
        );
        prop_assert_eq!(merged(&base, &base, &remote), BlockMerge::Merged(remote));
        prop_assert_eq!(
            merge_block(None, &local, &local),
            BlockMerge::Merged(local.clone())
        );
        prop_assert_eq!(merged(&base, &local, &base), BlockMerge::Merged(local));
        Ok(())
    });
}

#[test]
fn a_block_merge_loses_no_text_and_gives_the_same_text_in_either_order() {
    check(&some_three_blocks(), |(base, local, remote)| {
        let merge = merge_block(Some(&base), &local, &remote);
        prop_assert_eq!(&merge, &merge_block(Some(&base), &local, &remote));
        let local_edit = reduced_edit(&base, &local);
        let remote_edit = reduced_edit(&base, &remote);
        if local_edit.is_empty() || remote_edit.is_empty() {
            let BlockMerge::Merged(merged) = &merge else {
                return Err(TestCaseError::fail("an unchanged side kept both blocks"));
            };
            let changed = if local_edit.is_empty() {
                &remote
            } else {
                &local
            };
            prop_assert_eq!(merged.block.text(), changed.block.text());
        }
        if local_edit.lies_apart_from(&remote_edit) {
            let BlockMerge::Merged(merged) = &merge else {
                return Err(TestCaseError::fail("edits that lie apart kept both blocks"));
            };
            prop_assert_eq!(
                merged.block.text(),
                with_both_edits(&base, &local_edit, &remote_edit)
            );
        }
        match merge {
            BlockMerge::Merged(merged) => {
                prop_assert!(merged.block.text().contains(&local_edit.inserted_text()));
                prop_assert!(merged.block.text().contains(&remote_edit.inserted_text()));
                if let BlockMerge::Merged(swapped) = merge_block(Some(&base), &remote, &local) {
                    prop_assert_eq!(swapped.block.text(), merged.block.text());
                } else {
                    prop_assert!(false, "the merge in the other order kept both blocks");
                }
            }
            BlockMerge::KeptBoth {
                server,
                local: kept,
            } => {
                prop_assert_eq!(server.block.text(), remote.block.text());
                prop_assert_eq!(server.block.spans(), remote.block.spans());
                prop_assert_eq!(kept.block.text(), local.block.text());
                prop_assert_eq!(kept.block.spans(), local.block.spans());
                prop_assert_eq!(kept.block.kind(), local.block.kind());
                prop_assert_eq!(kept.block.indent(), local.block.indent());
                prop_assert_eq!(kept.note, server.note);
            }
        }
        Ok(())
    });
}

#[test]
fn a_format_changed_on_one_side_over_text_the_other_did_not_touch_is_in_the_result() {
    let cases = (
        some_characters(4..8),
        0_usize..2,
        1_usize..3,
        0_u8..32,
        some_side_edit(),
    );
    check(&cases, |(base, start, length, to, mut remote_edit)| {
        let local_edit = SideEdit {
            at: base.len(),
            removing: 0,
            inserted: Vec::new(),
            formats: start..start + length,
            to,
        };
        remote_edit.at = remote_edit.at.max(start + length);
        remote_edit.formats = 0..0;
        let fields = Fields {
            note: 0,
            kind: 0,
            indent: 0,
            order_key: 0,
        };
        let block = |characters: &Characters| block_of(characters, &fields);
        let local = edited(&base, &local_edit);
        let merge = merge_block(
            Some(&block(&base)),
            &block(&local),
            &block(&edited(&base, &remote_edit)),
        );
        let BlockMerge::Merged(merged) = merge else {
            return Err(TestCaseError::fail("a format change kept both blocks"));
        };
        let expected = block(&local[..start + length].to_vec());
        let merged_start: Characters = merged
            .block
            .text()
            .chars()
            .take(start + length)
            .map(|character| (character, 0))
            .collect();
        let merged_start = block_of(&merged_start, &fields);
        let prefix_bytes = merged_start.block.text().len();
        let merged_spans: Vec<Span> = merged
            .block
            .spans()
            .iter()
            .filter(|span| span.start.get() < prefix_bytes)
            .map(|span| Span {
                end: TextOffset::new(merged_start.block.text(), span.end.get().min(prefix_bytes))
                    .expect("an end"),
                ..*span
            })
            .collect();
        prop_assert_eq!(merged_start.block.text(), expected.block.text());
        prop_assert_eq!(merged_spans, expected.block.spans().to_vec());
        Ok(())
    });
}

const fn at(millis: i64) -> Time {
    Time::from_unix_millis(millis)
}

fn note_fields(deleted: u8, modified: i64) -> NoteFields {
    NoteFields {
        notebook: NotebookId::new(Id::from_bytes([0; 16])),
        created: at(0),
        modified: at(modified),
        written: None,
        deleted: [None, Some(at(1)), Some(at(2))][usize::from(deleted)],
    }
}

#[test]
fn a_merged_note_keeps_the_later_modified_and_merging_it_again_changes_nothing() {
    let some_note = || (0_u8..3, 0_i64..3, proptest::option::of(0_i32..3));
    check(
        &(some_note(), some_note(), some_note()),
        |(base, local, remote)| {
            let note = |(deleted, modified, written): (u8, i64, Option<i32>)| NoteFields {
                written,
                ..note_fields(deleted, modified)
            };
            let (base, local, remote) = (note(base), note(local), note(remote));
            let merged = merge_note(Some(&base), &local, &remote);
            prop_assert_eq!(merged.modified, local.modified.max(remote.modified));
            prop_assert_eq!(merge_note(Some(&remote), &merged, &remote), merged);
            Ok(())
        },
    );
}

fn some_note() -> impl Strategy<Value = NoteFields> {
    (
        0_u8..3,
        0_i64..3,
        0_i64..2,
        proptest::option::of(0_i32..2),
        0_u8..3,
    )
        .prop_map(
            |(notebook, created, modified, written, deleted)| NoteFields {
                notebook: NotebookId::new(Id::from_bytes([notebook; 16])),
                created: at(created),
                written,
                ..note_fields(deleted, modified)
            },
        )
}

#[test]
fn a_note_changed_alike_on_both_sides_or_on_one_side_only_takes_that_change_and_a_clash_the_servers()
 {
    check(
        &(some_note(), some_note(), some_note()),
        |(base, local, remote)| {
            let merged_but_modified =
                |base: &NoteFields, local: &NoteFields, remote: &NoteFields| NoteFields {
                    modified: at(0),
                    ..merge_note(Some(base), local, remote)
                };
            let but_modified = |note: NoteFields| NoteFields {
                modified: at(0),
                ..note
            };
            prop_assert_eq!(
                merged_but_modified(&base, &local, &local),
                but_modified(local)
            );
            prop_assert_eq!(
                merged_but_modified(&base, &base, &remote),
                but_modified(remote)
            );
            prop_assert_eq!(
                merged_but_modified(&base, &local, &base),
                but_modified(local)
            );
            let merged = merge_note(Some(&base), &local, &remote);
            if local.notebook != base.notebook && remote.notebook != base.notebook {
                prop_assert_eq!(merged.notebook, remote.notebook);
            }
            if local.created != base.created && remote.created != base.created {
                prop_assert_eq!(merged.created, remote.created);
            }
            if local.written != base.written && remote.written != base.written {
                prop_assert_eq!(merged.written, remote.written);
            }
            prop_assert_eq!(merge_note(None, &local, &local), local);
            prop_assert_eq!(
                NoteFields {
                    modified: remote.modified,
                    ..merge_note(None, &local, &remote)
                },
                remote
            );
            Ok(())
        },
    );
}

fn some_notebook_fields() -> impl Strategy<Value = NotebookFields> {
    (
        proptest::sample::select(vec!["Journal", "Work", "Home"]),
        0_i64..3,
    )
        .prop_map(|(name, created)| NotebookFields {
            name: name.to_owned(),
            created: at(created),
        })
}

#[test]
fn a_notebook_changed_alike_on_both_sides_or_on_one_side_only_takes_that_change_and_a_clash_the_servers()
 {
    let notebooks = (
        some_notebook_fields(),
        some_notebook_fields(),
        some_notebook_fields(),
    );
    check(&notebooks, |(base, local, remote)| {
        prop_assert_eq!(&merge_notebook(Some(&base), &local, &local), &local);
        prop_assert_eq!(&merge_notebook(None, &local, &local), &local);
        prop_assert_eq!(&merge_notebook(None, &local, &remote), &remote);
        prop_assert_eq!(&merge_notebook(Some(&base), &base, &remote), &remote);
        prop_assert_eq!(&merge_notebook(Some(&base), &local, &base), &local);
        let merged = merge_notebook(Some(&base), &local, &remote);
        if local.name != base.name && remote.name != base.name {
            prop_assert_eq!(&merged.name, &remote.name);
        }
        if local.created != base.created && remote.created != base.created {
            prop_assert_eq!(merged.created, remote.created);
        }
        Ok(())
    });
}

fn some_notebooks() -> impl Strategy<Value = Vec<NamedNotebook>> {
    proptest::collection::vec(
        (
            proptest::sample::select(vec!["Journal", "journal", "Journal 2", "Work"]),
            0_i64..3,
        ),
        0..6,
    )
    .prop_map(|notebooks| {
        notebooks
            .into_iter()
            .enumerate()
            .map(|(place, (name, created))| NamedNotebook {
                id: NotebookId::new(Id::from_bytes([u8::try_from(place).expect("a place"); 16])),
                name: name.to_owned(),
                created: at(created),
            })
            .collect()
    })
    .prop_shuffle()
}

#[test]
fn notebooks_numbered_have_unique_names_the_oldest_of_each_keeps_its_name_and_order_does_not_matter()
 {
    check(&some_notebooks(), |notebooks| {
        let renamed = unique_notebook_names(&notebooks);
        let mut in_another_order = notebooks.clone();
        in_another_order.reverse();
        prop_assert_eq!(&unique_notebook_names(&in_another_order), &renamed);
        let names: Vec<String> = notebooks
            .iter()
            .map(|notebook| {
                renamed
                    .iter()
                    .find(|(id, _)| *id == notebook.id)
                    .map_or_else(|| notebook.name.clone(), |(_, name)| name.clone())
            })
            .collect();
        let unique: BTreeSet<String> = names.iter().map(|name| notebook_name_key(name)).collect();
        prop_assert_eq!(unique.len(), names.len());
        for notebook in &notebooks {
            let oldest = notebooks
                .iter()
                .filter(|other| same_notebook_name(&other.name, &notebook.name))
                .min_by_key(|other| (other.created, other.id))
                .expect("the notebook itself");
            prop_assert!(renamed.iter().all(|(id, _)| *id != oldest.id));
        }
        Ok(())
    });
}

type BlocksAtKeys = Vec<(u8, u8)>;

fn some_arrivals() -> impl Strategy<Value = (BlocksAtKeys, BlocksAtKeys)> {
    let blocks = proptest::collection::vec((1_u8..40, 0x80_u8..0x84), 0..8);
    (blocks, 0_usize..5).prop_map(|(blocks, held_count)| {
        let mut ids = BTreeSet::new();
        let mut held_keys = BTreeSet::new();
        let (mut held, mut arriving) = (Vec::new(), Vec::new());
        for (id, order_key) in blocks {
            if !ids.insert(id) {
                continue;
            }
            if held.len() < held_count && held_keys.insert(order_key) {
                held.push((id, order_key));
            } else {
                arriving.push((id, order_key));
            }
        }
        (held, arriving)
    })
}

#[test]
fn after_any_arrivals_order_keys_are_unique_and_each_key_is_held_by_the_smallest_id_that_claimed_it()
 {
    check(&some_arrivals(), |(held, arriving)| {
        let mut note: BTreeMap<OrderKey, BlockId> = BTreeMap::new();
        let mut claims: BTreeMap<OrderKey, BTreeSet<BlockId>> = BTreeMap::new();
        let mut claim = |order_key: &OrderKey, id| {
            claims.entry(order_key.clone()).or_default().insert(id);
        };
        for &(id, order_key) in &held {
            claim(&key(&[order_key]), block_id(id));
            note.insert(key(&[order_key]), block_id(id));
        }
        for &(id, order_key) in &arriving {
            let (id, order_key) = (block_id(id), key(&[order_key]));
            claim(&order_key, id);
            let Some(&holder) = note.get(&order_key) else {
                note.insert(order_key, id);
                continue;
            };
            let next = note
                .range(order_key.clone()..)
                .nth(1)
                .map(|(key, _)| key.clone());
            let moved = order_key_clash(id, holder, &order_key, next.as_ref());
            prop_assert!(moved.id == id || moved.id == holder);
            prop_assert!(moved.order_key > order_key);
            prop_assert!(next.as_ref().is_none_or(|next| moved.order_key < *next));
            let stays = if moved.id == id { holder } else { id };
            note.insert(order_key, stays);
            claim(&moved.order_key, moved.id);
            prop_assert!(note.insert(moved.order_key, moved.id).is_none());
        }
        prop_assert_eq!(note.len(), held.len() + arriving.len());
        for (order_key, holder) in &note {
            prop_assert_eq!(Some(holder), claims[order_key].first());
        }
        Ok(())
    });
}
