use crate::checks::{Check, Violation};
use crate::exceptions::EXCEPTIONS_FILE;
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "not-yet-rows",
    rule: 26,
    summary: "an exceptions.txt reason that puts something off names its row of docs/not-yet.md",
    limits: Some(
        "a reason that puts something off in words other than until, for now, later, yet, waits on and put off \
         (docs/not-yet.md)",
    ),
    reads_docs: true,
    run,
};

const NOT_YET_FILE: &str = "docs/not-yet.md";
const ROW_REFERENCE_START: &str = "docs/not-yet.md, \"";
const FEWEST_WORDS_NAMING_A_ROW: usize = 3;
const PUTTING_OFF_WORDS: &[&[&str]] = &[
    &["until"],
    &["for", "now"],
    &["later"],
    &["yet"],
    &["waits", "on"],
    &["wait", "on"],
    &["put", "off"],
];

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let cells = not_yet_cells(&read_if_present(workspace, NOT_YET_FILE)?);
    let exceptions = read_if_present(workspace, EXCEPTIONS_FILE)?;
    let mut violations = Vec::new();
    for (index, line) in exceptions.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.splitn(3, '|').map(str::trim).collect();
        let [check, place, reason] = fields[..] else {
            continue;
        };
        if let Some(problem) = reason_problem(reason, &cells) {
            violations.push(Violation {
                place: format!("{check} {place}"),
                message: format!("rule 26: {EXCEPTIONS_FILE}:{} {problem}", index + 1),
            });
        }
    }
    Ok(violations)
}

fn read_if_present(workspace: &Workspace, path: &str) -> Result<String, String> {
    match std::fs::read_to_string(workspace.root().join(path)) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(format!("cannot read {path}: {error}")),
    }
}

fn not_yet_cells(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| Missing |"))
        .flat_map(|line| line.split('|'))
        .map(comparable)
        .filter(|cell| !cell.is_empty())
        .collect()
}

fn comparable(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn reason_problem(reason: &str, cells: &[String]) -> Option<String> {
    let named_rows = named_rows(reason);
    if let Some(few) = named_rows
        .iter()
        .find(|words| words.split_whitespace().count() < FEWEST_WORDS_NAMING_A_ROW)
    {
        return Some(format!(
            "the reason names ({ROW_REFERENCE_START}{few}\"), fewer than {FEWEST_WORDS_NAMING_A_ROW} words, which \
             may not pick out one row; quote more of it"
        ));
    }
    if let Some(missing) = named_rows
        .iter()
        .find(|words| !cells.iter().any(|cell| cell.contains(&comparable(words))))
    {
        return Some(format!(
            "the reason names ({ROW_REFERENCE_START}{missing}\"), words no row of {NOT_YET_FILE} holds"
        ));
    }
    let putting_off = putting_off_words(&reason.replace(NOT_YET_FILE, " "))?;
    if named_rows.is_empty() {
        return Some(format!(
            "the reason puts something off (\"{putting_off}\") and names no row of {NOT_YET_FILE}; add the row and \
             name it as ({ROW_REFERENCE_START}words of the row\")"
        ));
    }
    None
}

fn named_rows(reason: &str) -> Vec<&str> {
    reason
        .match_indices(ROW_REFERENCE_START)
        .filter_map(|(start, _)| {
            let words = &reason[start + ROW_REFERENCE_START.len()..];
            words.find('"').map(|end| &words[..end])
        })
        .collect()
}

fn putting_off_words(reason: &str) -> Option<String> {
    let lowercase = reason.to_lowercase();
    let words: Vec<&str> = lowercase
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    PUTTING_OFF_WORDS
        .iter()
        .find(|phrase| words.windows(phrase.len()).any(|window| window == **phrase))
        .map(|phrase| phrase.join(" "))
}
