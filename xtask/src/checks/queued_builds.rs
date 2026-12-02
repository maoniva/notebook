mod shell_words;

use std::path::Path;

use crate::checks::{Check, Violation, line_violation};
use crate::source_files::has_extension;
use crate::workspace::Workspace;
use shell_words::{ShellCommand, ShellWord, simple_commands};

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
const CARGO_OPTIONS_WITH_VALUES: &[&str] = &["--color", "--config", "--explain", "-C", "-Z"];
const TOOLS_FOLDER: &str = "tools";
const HOOKS_FOLDER: &str = ".githooks";
const TASKS_FILE: &str = ".ltconf";
const TASKS_KEY: &str = "tasks:";
const SHELLS: &[&str] = &["sh", "bash", "dash", "zsh"];
const LIVETREE_JOB_GUARD: [&str; 4] = ["[", "-n", "${LIVETREE_JOB_TOKEN:-}", "]"];
const GROUP_START: &str = "{";
const GROUP_END: &str = "}";
const EXIT: &str = "exit";

struct Script {
    path: String,
    name: String,
    commands: Vec<ShellCommand>,
}

struct ScriptCall {
    caller: usize,
    callee: usize,
    line: usize,
    given_to_livetree: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Queueing {
    NotQueued,
    TaskOfLivetree,
    RefusesOutsideLivetree,
    CalledOnlyInQueue,
}

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let scripts = read_scripts(workspace)?;
    let task_words = task_command_words(workspace.root())?;
    let calls = script_calls(&scripts);
    let queueing = queued_scripts(&scripts, &calls, &task_words);
    let mut violations = task_calls_outside_livetree(&scripts, &calls, &queueing);
    for (script, queued) in scripts.iter().zip(queueing) {
        if queued != Queueing::NotQueued {
            continue;
        }
        for command in &script.commands {
            for (line, cargo_command) in heavy_cargo_outside_livetree(&command.words) {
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
                    .flat_map(|command| command.words)
                    .map(|word| word.text),
            );
        }
    }
    Ok(words)
}

fn queued_scripts(
    scripts: &[Script],
    calls: &[ScriptCall],
    task_words: &[String],
) -> Vec<Queueing> {
    let mut queueing: Vec<Queueing> = scripts
        .iter()
        .map(|script| {
            if task_words.iter().any(|word| names(word, &script.path)) {
                Queueing::TaskOfLivetree
            } else if refuses_outside_livetree(&script.commands) {
                Queueing::RefusesOutsideLivetree
            } else {
                Queueing::NotQueued
            }
        })
        .collect();
    loop {
        let mut changed = false;
        for callee in 0..scripts.len() {
            let mut calls_to = calls.iter().filter(|call| call.callee == callee).peekable();
            let is_called = calls_to.peek().is_some();
            if queueing[callee] == Queueing::NotQueued
                && is_called
                && calls_to.all(|call| {
                    call.given_to_livetree || queueing[call.caller] != Queueing::NotQueued
                })
            {
                queueing[callee] = Queueing::CalledOnlyInQueue;
                changed = true;
            }
        }
        if !changed {
            return queueing;
        }
    }
}

fn refuses_outside_livetree(commands: &[ShellCommand]) -> bool {
    let first_heavy = commands
        .iter()
        .position(|command| !heavy_cargo_outside_livetree(&command.words).is_empty())
        .unwrap_or(commands.len());
    commands[..first_heavy]
        .iter()
        .enumerate()
        .any(|(index, command)| {
            command.ends_with_or
                && command_texts(command) == LIVETREE_JOB_GUARD
                && exits_first(&commands[index + 1..])
        })
}

fn exits_first(commands: &[ShellCommand]) -> bool {
    let Some((first, rest)) = commands.split_first() else {
        return false;
    };
    let first_words = command_texts(first);
    match first_words.split_first() {
        Some((&EXIT, _)) => true,
        Some((&GROUP_START, inside)) => std::iter::once(inside.to_vec())
            .chain(rest.iter().map(command_texts))
            .find(|words| words.first() == Some(&EXIT) || words.contains(&GROUP_END))
            .is_some_and(|words| words.first() == Some(&EXIT)),
        _ => false,
    }
}

fn command_texts(command: &ShellCommand) -> Vec<&str> {
    command
        .words
        .iter()
        .map(|word| word.text.as_str())
        .collect()
}

fn script_calls(scripts: &[Script]) -> Vec<ScriptCall> {
    let mut calls = Vec::new();
    for (caller, script) in scripts.iter().enumerate() {
        for command in &script.commands {
            for (index, word) in command.words.iter().enumerate() {
                for (callee, other) in scripts.iter().enumerate() {
                    if callee != caller && calls_script(&word.text, script, other) {
                        calls.push(ScriptCall {
                            caller,
                            callee,
                            line: word.line,
                            given_to_livetree: given_to_livetree(&command.words[..index]),
                        });
                    }
                }
            }
        }
    }
    calls
}

fn task_calls_outside_livetree(
    scripts: &[Script],
    calls: &[ScriptCall],
    queueing: &[Queueing],
) -> Vec<Violation> {
    let runs_heavy = scripts_running_heavy_cargo(scripts, calls);
    calls
        .iter()
        .filter(|call| {
            queueing[call.callee] == Queueing::TaskOfLivetree
                && runs_heavy[call.callee]
                && queueing[call.caller] == Queueing::NotQueued
                && !call.given_to_livetree
        })
        .map(|call| {
            let problem = format!(
                "runs {}, a task of {TASKS_FILE} that runs heavy cargo commands, outside livetree's queue; give it \
                 to `livetree task ... --` or run it from a queued script",
                scripts[call.callee].path
            );
            line_violation(13, &scripts[call.caller].path, call.line, &problem)
        })
        .collect()
}

fn scripts_running_heavy_cargo(scripts: &[Script], calls: &[ScriptCall]) -> Vec<bool> {
    let mut runs_heavy: Vec<bool> = scripts
        .iter()
        .map(|script| {
            script
                .commands
                .iter()
                .any(|command| !heavy_cargo_outside_livetree(&command.words).is_empty())
        })
        .collect();
    loop {
        let mut changed = false;
        for call in calls {
            if runs_heavy[call.callee] && !runs_heavy[call.caller] && !call.given_to_livetree {
                runs_heavy[call.caller] = true;
                changed = true;
            }
        }
        if !changed {
            return runs_heavy;
        }
    }
}

fn heavy_cargo_outside_livetree(command: &[ShellWord]) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    for (index, word) in command.iter().enumerate() {
        if !names(&word.text, "cargo") || given_to_livetree(&command[..index]) {
            continue;
        }
        let arguments = &command[index + 1..];
        let cargo_command = cargo_subcommand(arguments);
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

fn cargo_subcommand(arguments: &[ShellWord]) -> Option<&str> {
    let mut words = arguments.iter().map(|argument| argument.text.as_str());
    while let Some(word) = words.next() {
        if CARGO_OPTIONS_WITH_VALUES.contains(&word) {
            words.next();
        } else if !word.starts_with(['-', '+']) {
            return Some(word);
        }
    }
    None
}

fn given_to_livetree(words_before: &[ShellWord]) -> bool {
    words_before
        .windows(2)
        .any(|pair| names(&pair[0].text, "livetree") && pair[1].text == "task")
}

fn calls_script(word: &str, calling_script: &Script, called_script: &Script) -> bool {
    names(word, &called_script.path)
        || names(word, &called_script.name)
            && folder_of(&calling_script.path) == folder_of(&called_script.path)
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn names(word: &str, path: &str) -> bool {
    word == path || word.ends_with(&format!("/{path}"))
}
