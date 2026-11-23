use std::ops::Range;

use notebook_model::{BlockId, NoteId, TextOffset};

use crate::database::{Database, Value};
use crate::error::StoreError;
use crate::library_file::in_read_transaction;
use crate::requests::{SearchHit, SearchRequest};
use crate::rows::{id, id_value, integer, text};
use crate::walk::order_columns;

const MOST_TERMS: usize = 8;
const MATCH_START: char = '\u{FDD0}';
const MATCH_END: char = '\u{FDD1}';

/// The notes of the request's notebook that hold every word typed, in the note order, in one transaction.
pub fn search(
    database: &mut impl Database,
    request: &SearchRequest,
) -> Result<Vec<SearchHit>, StoreError> {
    let terms = search_terms(&request.text);
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    in_read_transaction(database, |database| {
        let mut hits = find_hits(database, request, &terms)?;
        if !hits.is_empty() {
            mark_matches(database, &terms, &mut hits)?;
        }
        Ok(hits.into_iter().map(|(_, hit)| hit).collect())
    })
}

fn find_hits(
    database: &mut impl Database,
    request: &SearchRequest,
    terms: &[String],
) -> Result<Vec<(i64, SearchHit)>, StoreError> {
    let found = database.run(
            &format!(
                "WITH terms (term) AS (SELECT value FROM json_each(:terms)), \
                 first_block_holding_term (term, note_row, order_key) AS ( \
                     SELECT terms.term, b.note_row, min(b.order_key) \
                     FROM terms JOIN block_search ON block_search MATCH terms.term \
                     JOIN blocks AS b ON b.block_row = block_search.rowid \
                     GROUP BY terms.term, b.note_row), \
                 hits (note_row, order_key) AS ( \
                     SELECT note_row, min(order_key) FROM first_block_holding_term \
                     GROUP BY note_row HAVING count(*) = (SELECT count(*) FROM terms)) \
                 SELECT n.id, b.id, b.block_row, b.text \
                 FROM hits CROSS JOIN notes AS n ON n.note_row = hits.note_row \
                 CROSS JOIN blocks AS b ON b.note_row = hits.note_row AND b.order_key = hits.order_key \
                 WHERE n.notebook_row = (SELECT notebook_row FROM notebooks WHERE id = :notebook) \
                     AND n.deleted IS NULL \
                 ORDER BY {}",
                order_columns(request.note_order)
            ),
            &[
                (":terms", Value::Text(json_array(terms))),
                (":notebook", id_value(request.notebook.id())),
            ],
        )?;
    found
        .iter()
        .map(|row| {
            Ok((
                integer(row, 2)?,
                SearchHit {
                    note: NoteId::new(id(row, 0)?),
                    block: BlockId::new(id(row, 1)?),
                    text: text(row, 3)?.to_owned(),
                    matches: Vec::new(),
                },
            ))
        })
        .collect()
}

fn mark_matches(
    database: &mut impl Database,
    terms: &[String],
    hits: &mut [(i64, SearchHit)],
) -> Result<(), StoreError> {
    let block_rows: Vec<String> = hits.iter().map(|(row, _)| row.to_string()).collect();
    let marked = database.run(
        "SELECT block_search.rowid, highlight(block_search, 0, char(64976), char(64977)) \
             FROM block_search \
             WHERE block_search MATCH :any_term \
                 AND +block_search.rowid IN (SELECT value FROM json_each(:block_rows))",
        &[
            (":any_term", Value::Text(terms.join(" OR "))),
            (
                ":block_rows",
                Value::Text(format!("[{}]", block_rows.join(","))),
            ),
        ],
    )?;
    for row in &marked {
        let block_row = integer(row, 0)?;
        let marked_text = text(row, 1)?;
        for (_, hit) in hits.iter_mut().filter(|(row, _)| *row == block_row) {
            hit.matches = match_ranges(&hit.text, marked_text);
        }
    }
    Ok(())
}

/// Each word of `typed` as an FTS5 term that matches the start of a word: split at every character that is not a
/// letter or a digit, with no term twice, and at most [`MOST_TERMS`].
fn search_terms(typed: &str) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    for word in typed
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
    {
        let term = format!("\"{word}\"*");
        if !terms.contains(&term) {
            terms.push(term);
        }
        if terms.len() == MOST_TERMS {
            break;
        }
    }
    terms
}

/// The terms as a JSON array of strings. A term holds letters, digits, its quotation marks and its star, so only
/// the quotation marks need escaping.
fn json_array(terms: &[String]) -> String {
    let quoted: Vec<String> = terms
        .iter()
        .map(|term| format!("\"{}\"", term.replace('"', "\\\"")))
        .collect();
    format!("[{}]", quoted.join(","))
}

/// The ranges in `own_text` that FTS5 marked in `marked_text`, or none when the marks cannot be read against it.
fn match_ranges(own_text: &str, marked_text: &str) -> Vec<Range<TextOffset>> {
    if own_text.contains([MATCH_START, MATCH_END]) {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut unmarked = String::with_capacity(own_text.len());
    let mut start = None;
    for character in marked_text.chars() {
        match character {
            MATCH_START => start = Some(unmarked.len()),
            MATCH_END => {
                let Some(begin) = start.take() else {
                    return Vec::new();
                };
                ranges.push((begin, unmarked.len()));
            }
            other => unmarked.push(other),
        }
    }
    if unmarked != own_text {
        return Vec::new();
    }
    ranges
        .into_iter()
        .filter_map(|(begin, end)| {
            Some(TextOffset::new(own_text, begin).ok()?..TextOffset::new(own_text, end).ok()?)
        })
        .collect()
}
