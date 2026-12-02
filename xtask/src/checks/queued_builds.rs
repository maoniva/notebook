mod shell_words;

use std::path::Path;

use crate::checks::{Check, Violation, line_violation};
use crate::source_files::has_extension;
use crate::workspace::Workspace;
use shell_words::{ShellWord, simple_commands};

pub const CHECK: Check = Check {
    name: "queued-builds",
    rule: 13,
    summary: "a script under tools/ or .githooks/ runs a heavy cargo command only inside livetree's queue",
    limits: Some(
        "a cargo command inside a quoted string, such as one given to sh -c or ssh, and tools that are not shell \
         scripts",
    ),
    reads_docs: false,
    run,
};

const HEAVY_CARGO_COMMANDS: &[&str] = &[
    "b", "bench", "build", "c", "check", "clippy", "d", "doc", "fix", "install", "miri", "nextest",
    "r", "run", "rustc", "rustdoc", "t", "test", "xtask",
];
const VERSION_OPTIONS: &[&str] = &["--version", "-V"];
const TOOLS_FOLDER: &str = "tools";
const HOOKS_FOLDER: &str = ".githooks";
const TASKS_FILE: &str = ".ltconf";
const TASKS_KEY: &str = "tasks:";
const SHELLS: &[&str] = &["sh", "bash", "dash", "zsh"];
const LIVETREE_JOB_GUARD: [&str; 4] = ["[", "-n", "${LIVETREE_JOB_TOKEN:-}", "]"];

struct Script {
    path: String,
    name: String,
    commands: Vec<Vec<ShellWord>>,
}

struct ScriptCall {
    caller: usize,
    callee: usize,
    given_to_livetree: bool,
}

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let scripts = read_scripts(workspace)?;
    let task_words = task_command_words(workspace.root())?;
    let queued = queued_scripts(&scripts, &task_words);
    let mut violations = Vec::new();
    for (script, is_queued) in scripts.iter().zip(queued) {
        if is_queued {
            continue;
        }
        for command in &script.commands {
            for (line, cargo_command) in heavy_cargo_outside_livetree(command) {
                let problem = format!(
                    "runs cargo {cargo_command} outside livetree's queue; give it to `livetree task ... --`, run the \
                     script only from a task of .ltconf, or have the script refuse to run outside a livetree job \
                     with `[ -n \"${{LIVETREE_JOB_TOKEN:-}}\" ] || ...`"
                );
                violations.push(line_violation(13, &script.path, line, &problem));
            }
        }
    }
    Ok(violations)
}

fn read_scripts(workspace: &Workspace) -> Result<Vec<Script>, String> {
    let mut files: Vec<(String, String)> = workspace
        .source_files()?
        .other
        .iter()
        .filter(|file| file.path.starts_with(&format!("{TOOLS_FOLDER}/")))
        .map(|file| (file.path.clone(), file.text.clone()))
        .collect();
    files.extend(read_hooks(workspace.root())?);
    files.sort();
    Ok(files
        .into_iter()
        .filter(|(path, text)| is_shell_script(path, text))
        .map(|(path, text)| Script {
            name: path.rsplit('/').next().unwrap_or(&path).to_owned(),
            commands: simple_commands(&text),
            path,
        })
        .collect())
}

fn read_hooks(root: &Path) -> Result<Vec<(String, String)>, String> {
    let Ok(entries) = std::fs::read_dir(root.join(HOOKS_FOLDER)) else {
        return Ok(Vec::new());
    };
    let mut hooks = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read {HOOKS_FOLDER}: {error}"))?;
        let path = format!("{HOOKS_FOLDER}/{}", entry.file_name().to_string_lossy());
        if let Ok(text) = std::fs::read_to_string(entry.path()) {
            hooks.push((path, text));
        }
    }
    Ok(hooks)
}

fn is_shell_script(path: &str, text: &str) -> bool {
    let first_line = text.lines().next().unwrap_or_default();
    has_extension(path, "sh")
        || first_line.starts_with("#!")
            && first_line
                .split(['/', ' '])
                .any(|part| SHELLS.contains(&part))
}

fn task_command_words(root: &Path) -> Result<Vec<String>, String> {
    let text = match std::fs::read_to_string(root.join(TASKS_FILE)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("cannot read {TASKS_FILE}: {error}")),
    };
    let mut in_tasks = false;
    let mut words = Vec::new();
    for line in text.lines() {
        if !line.starts_with([' ', '\t']) && !line.trim().is_empty() {
            in_tasks = line.trim_end() == TASKS_KEY;
            continue;
        }
        if let Some((_, value)) = line.split_once(':').filter(|_| in_tasks) {
            words.extend(
                simple_commands(value)
                    .into_iter()
                    .flatten()
                    .map(|word| word.text),
            );
        }
    }
    Ok(words)
}

fn queued_scripts(scripts: &[Script], task_words: &[String]) -> Vec<bool> {
    let calls = script_calls(scripts);
    let mut queued: Vec<bool> = scripts
        .iter()
        .map(|script| {
            task_words.iter().any(|word| names(word, &script.path))
                || script.commands.iter().any(|command| {
                    command
                        .iter()
                        .map(|word| word.text.as_str())
                        .take(LIVETREE_JOB_GUARD.len())
                        .eq(LIVETREE_JOB_GUARD)
                })
        })
        .collect();
    loop {
        let mut changed = false;
        for callee in 0..scripts.len() {
            let mut calls_to = calls.iter().filter(|call| call.callee == callee).peekable();
            let is_called = calls_to.peek().is_some();
            if !queued[callee]
                && is_called
                && calls_to.all(|call| call.given_to_livetree || queued[call.caller])
            {
                queued[callee] = true;
                changed = true;
            }
        }
        if !changed {
            return queued;
        }
    }
}

fn script_calls(scripts: &[Script]) -> Vec<ScriptCall> {
    let mut calls = Vec::new();
    for (caller, script) in scripts.iter().enumerate() {
        for command in &script.commands {
            for (index, word) in command.iter().enumerate() {
                for (callee, other) in scripts.iter().enumerate() {
                    if callee != caller && names(&word.text, &other.name) {
                        calls.push(ScriptCall {
                            caller,
                            callee,
                            given_to_livetree: given_to_livetree(&command[..index]),
                        });
                    }
                }
            }
        }
    }
    calls
}

fn heavy_cargo_outside_livetree(command: &[ShellWord]) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    for (index, word) in command.iter().enumerate() {
        if !names(&word.text, "cargo") || given_to_livetree(&command[..index]) {
            continue;
        }
        let arguments = &command[index + 1..];
        let cargo_command = arguments
            .iter()
            .map(|argument| argument.text.as_str())
            .find(|argument| !argument.starts_with(['-', '+']));
        let asks_version = arguments
            .iter()
            .any(|argument| VERSION_OPTIONS.contains(&argument.text.as_str()));
        if let Some(cargo_command) = cargo_command
            && HEAVY_CARGO_COMMANDS.contains(&cargo_command)
            && !asks_version
        {
            found.push((word.line, cargo_command));
        }
    }
    found
}

fn given_to_livetree(words_before: &[ShellWord]) -> bool {
    words_before
        .windows(2)
        .any(|pair| names(&pair[0].text, "livetree") && pair[1].text == "task")
}

fn names(word: &str, path: &str) -> bool {
    word == path || word.ends_with(&format!("/{path}"))
}
