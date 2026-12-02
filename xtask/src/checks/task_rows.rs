use crate::checks::{Check, Violation, line_violation};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "task-rows",
    rule: 15,
    summary: "each task in .ltconf has its row in docs/tasks.md, and each task the tables name is in .ltconf",
    limits: Some(
        "tasks named outside tables, and the Task column of the table of what each task leaves on disk",
    ),
    reads_docs: true,
    run,
};

const TASKS_CONFIG_FILE: &str = ".ltconf";
const TASKS_KEY: &str = "tasks:";
const TASK_INDENT: &str = "  ";
const TASK_TABLE_FILE: &str = "docs/tasks.md";
const FILES_NAMING_TASKS: &[&str] = &[TASK_TABLE_FILE, "AGENTS.md"];
const TASK_COMMAND: &str = "livetree task ";

struct TableRow {
    line: usize,
    first_cell: String,
    text: String,
}

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let tasks = configured_tasks(&read_if_present(workspace, TASKS_CONFIG_FILE)?);
    let task_rows = table_rows(&read_if_present(workspace, TASK_TABLE_FILE)?);
    let mut violations: Vec<Violation> = tasks
        .iter()
        .filter(|task| !task_rows.iter().any(|row| row_documents(row, task)))
        .map(|task| Violation {
            place: task.clone(),
            message: format!(
                "rule 15: {TASKS_CONFIG_FILE} has the task {task}, which has no row in {TASK_TABLE_FILE}"
            ),
        })
        .collect();
    for path in FILES_NAMING_TASKS {
        for row in table_rows(&read_if_present(workspace, path)?) {
            for name in named_tasks(&row) {
                if !tasks.contains(&name) {
                    let problem = format!(
                        "names livetree task {name}, which {TASKS_CONFIG_FILE} does not have"
                    );
                    violations.push(line_violation(15, path, row.line, &problem));
                }
            }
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

fn configured_tasks(config: &str) -> Vec<String> {
    config
        .lines()
        .skip_while(|line| line.trim_end() != TASKS_KEY)
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with(' ') || line.starts_with('#'))
        .filter_map(|line| line.strip_prefix(TASK_INDENT))
        .filter(|line| !line.starts_with(' ') && !line.starts_with('#'))
        .filter_map(|line| line.split_once(':'))
        .map(|(name, _)| name.trim().to_owned())
        .collect()
}

fn table_rows(text: &str) -> Vec<TableRow> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let inner = line.trim().strip_prefix('|')?;
            let first_cell = first_cell(inner);
            Some(TableRow {
                line: index + 1,
                first_cell: first_cell.to_owned(),
                text: inner.to_owned(),
            })
        })
        .collect()
}

fn first_cell(inner: &str) -> &str {
    let mut escaped = false;
    for (index, sign) in inner.char_indices() {
        match sign {
            '|' if !escaped => return &inner[..index],
            '\\' => escaped = !escaped,
            _ => escaped = false,
        }
    }
    inner
}

fn code_spans(text: &str) -> Vec<&str> {
    text.split('`').skip(1).step_by(2).collect()
}

fn task_name_after_command(text: &str) -> Option<String> {
    let name: String = text
        .chars()
        .take_while(|&sign| sign.is_ascii_alphanumeric() || sign == '-' || sign == '_')
        .collect();
    (!name.is_empty() && !name.starts_with('-')).then_some(name)
}

fn is_bare_task_name(span: &str) -> bool {
    task_name_after_command(span).is_some_and(|name| name == span)
}

fn first_cell_tasks(row: &TableRow) -> Vec<String> {
    let spans = code_spans(&row.first_cell);
    let Some((first, rest)) = spans.split_first() else {
        return Vec::new();
    };
    let Some(name) = first
        .strip_prefix(TASK_COMMAND)
        .and_then(task_name_after_command)
    else {
        return Vec::new();
    };
    let mut names = vec![name];
    names.extend(
        rest.iter()
            .filter(|span| is_bare_task_name(span))
            .map(|&span| span.to_owned()),
    );
    names
}

fn row_documents(row: &TableRow, task: &str) -> bool {
    first_cell_tasks(row).iter().any(|name| {
        name == task
            || (task.starts_with(&format!("{name}-")) && code_spans(&row.text).contains(&task))
    })
}

fn named_tasks(row: &TableRow) -> Vec<String> {
    let mut names = first_cell_tasks(row);
    for (index, _) in row.text.match_indices(TASK_COMMAND) {
        if let Some(name) = task_name_after_command(&row.text[index + TASK_COMMAND.len()..]) {
            names.push(name);
        }
    }
    let mut unique = Vec::new();
    for name in names {
        if !unique.contains(&name) {
            unique.push(name);
        }
    }
    unique
}
