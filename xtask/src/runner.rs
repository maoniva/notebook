use std::path::Path;
use std::process::ExitCode;

use crate::checks::{self, Check};
use crate::exceptions::{self, EXCEPTIONS_FILE, Exception};
use crate::workspace::Workspace;

const DOCS_FLAG: &str = "--docs";
const QUICK_FLAG: &str = "--quick";
type ChoosesCheck = fn(&Check) -> bool;

const CHECKS_THAT_COMPILE_FOR_OTHER_TARGETS: &[&str] = &["platforms"];

pub fn run(root: &Path, check_names: &[String]) -> ExitCode {
    let Some(selected) = select_checks(check_names) else {
        return ExitCode::FAILURE;
    };
    let workspace = Workspace::new(root);
    let (mut exceptions, errors) = exceptions::read(root, checks::ALL);
    for error in &errors {
        println!("{error}");
    }
    let mut failed = !errors.is_empty();
    for check in &selected {
        failed |= run_check(check, &workspace, &mut exceptions);
    }
    failed |= report_unused_exceptions(&exceptions, &selected);
    if failed {
        println!(
            "\nTo allow a failure, add its first two fields and a reason to {EXCEPTIONS_FILE}: check | place | reason"
        );
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn select_checks(check_names: &[String]) -> Option<Vec<&'static Check>> {
    if check_names.is_empty() {
        return Some(checks::ALL.iter().collect());
    }
    let flags: [(&str, ChoosesCheck); 2] = [
        (DOCS_FLAG, |check| check.reads_docs),
        (QUICK_FLAG, |check| {
            !CHECKS_THAT_COMPILE_FOR_OTHER_TARGETS.contains(&check.name)
        }),
    ];
    for (flag, chosen) in flags {
        if check_names.iter().any(|name| name == flag) {
            if check_names.len() > 1 {
                println!("cargo xtask check takes either {flag} or the names of checks, not both");
                return None;
            }
            return Some(checks::ALL.iter().filter(|check| chosen(check)).collect());
        }
    }
    let mut selected = Vec::new();
    for name in check_names {
        if let Some(check) = checks::ALL.iter().find(|check| check.name == name) {
            selected.push(check);
        } else {
            let names: Vec<&str> = checks::ALL.iter().map(|check| check.name).collect();
            println!(
                "there is no check named {name}; the checks are {}",
                names.join(", ")
            );
            return None;
        }
    }
    Some(selected)
}

fn run_check(check: &Check, workspace: &Workspace, exceptions: &mut [Exception]) -> bool {
    let violations = match (check.run)(workspace) {
        Ok(violations) => violations,
        Err(error) => {
            println!("{}: could not run: {error}", check.name);
            return true;
        }
    };
    let mut failures = 0;
    for violation in violations {
        let exception = exceptions
            .iter_mut()
            .find(|exception| exception.covers(check.name, &violation.place));
        if let Some(exception) = exception {
            exception.used = true;
        } else {
            println!(
                "{} | {} | {}",
                check.name, violation.place, violation.message
            );
            failures += 1;
        }
    }
    match failures {
        0 => println!("{}: ok", check.name),
        1 => println!("{}: 1 failure", check.name),
        _ => println!("{}: {failures} failures", check.name),
    }
    if let Some(limits) = check.limits {
        println!("  not checked: {limits}");
    }
    failures > 0
}

fn report_unused_exceptions(exceptions: &[Exception], selected: &[&Check]) -> bool {
    let mut failed = false;
    for exception in exceptions {
        let check_ran = selected.iter().any(|check| check.name == exception.check);
        if check_ran && !exception.used {
            println!(
                "{EXCEPTIONS_FILE}:{}: {} reports nothing at {}; delete the exception",
                exception.line_number, exception.check, exception.place
            );
            failed = true;
        }
    }
    failed
}
