use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{ExprForLoop, ExprLoop, ExprMatch, ExprWhile, Item};

use crate::checks::{Check, Violation, line_violation};
use crate::source_files::SourceFile;
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "program-main",
    rule: 16,
    summary: "a program's main.rs holds only use lines, consts and functions, with no loop and no match of more \
              than two arms, and a program has no lib.rs and no src/bin",
    limits: None,
    reads_docs: false,
    run,
};

const RULE: u8 = 16;
const PROGRAMS_FOLDER: &str = "apps/";
const PROGRAM_MAIN_FILE: &str = "/src/main.rs";
const PROGRAM_LIBRARY_FILE: &str = "src/lib.rs";
const PROGRAM_BIN_FOLDER: &str = "src/bin/";
const LARGEST_MATCH: usize = 2;
const WHY: &str = "a program holds a main and no logic, which goes into a crate below it";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let mut violations = Vec::new();
    for file in &workspace.source_files()?.rust {
        if is_program_main(&file.path) {
            violations.extend(file_violations(file));
        } else if let Some(what) = program_file_beside_main(&file.path) {
            violations.push(Violation {
                place: file.path.clone(),
                message: format!("rule {RULE}: {} {what}; {WHY}", file.path),
            });
        }
    }
    Ok(violations)
}

fn program_file_beside_main(path: &str) -> Option<&'static str> {
    let (_, in_program) = path.strip_prefix(PROGRAMS_FOLDER)?.split_once('/')?;
    if in_program == PROGRAM_LIBRARY_FILE {
        Some("is a program's library, which holds logic beside its main")
    } else if in_program.starts_with(PROGRAM_BIN_FOLDER) {
        Some("is a program's src/bin file, which holds a second program")
    } else {
        None
    }
}

fn is_program_main(path: &str) -> bool {
    path.strip_prefix(PROGRAMS_FOLDER)
        .and_then(|rest| rest.strip_suffix(PROGRAM_MAIN_FILE))
        .is_some_and(|program| !program.is_empty() && !program.contains('/'))
}

fn file_violations(file: &SourceFile) -> Vec<Violation> {
    let parsed = match syn::parse_file(&file.text) {
        Ok(parsed) => parsed,
        Err(error) => {
            let problem = format!("cannot be read as Rust, so it is unchecked: {error}");
            return vec![line_violation(
                RULE,
                &file.path,
                error.span().start().line,
                &problem,
            )];
        }
    };
    let mut finder = LogicFinder::default();
    finder.visit_file(&parsed);
    finder
        .found
        .into_iter()
        .map(|(line, what)| line_violation(RULE, &file.path, line, &format!("{what}; {WHY}")))
        .collect()
}

#[derive(Default)]
struct LogicFinder {
    found: Vec<(usize, String)>,
}

impl LogicFinder {
    fn note(&mut self, line: usize, what: &str) {
        self.found.push((line, what.to_owned()));
    }
}

impl<'ast> Visit<'ast> for LogicFinder {
    fn visit_item(&mut self, i: &'ast Item) {
        let item = i;
        let what = match item {
            Item::Use(_) | Item::Const(_) | Item::Fn(_) => None,
            Item::Mod(_) => Some("holds a mod"),
            Item::Struct(_) | Item::Enum(_) | Item::Union(_) | Item::Type(_) => {
                Some("holds a type of its own")
            }
            Item::Trait(_) | Item::TraitAlias(_) => Some("holds a trait"),
            Item::Impl(_) => Some("holds an impl"),
            Item::Static(_) => Some("holds a static"),
            Item::Macro(_) => Some("holds a macro item"),
            _ => Some("holds an item other than use lines, consts and functions"),
        };
        if let Some(what) = what {
            self.note(item.span().start().line, what);
        }
        visit::visit_item(self, item);
    }

    fn visit_expr_for_loop(&mut self, i: &'ast ExprForLoop) {
        self.note(i.for_token.span.start().line, "holds a loop");
        visit::visit_expr_for_loop(self, i);
    }

    fn visit_expr_while(&mut self, i: &'ast ExprWhile) {
        self.note(i.while_token.span.start().line, "holds a loop");
        visit::visit_expr_while(self, i);
    }

    fn visit_expr_loop(&mut self, i: &'ast ExprLoop) {
        self.note(i.loop_token.span.start().line, "holds a loop");
        visit::visit_expr_loop(self, i);
    }

    fn visit_expr_match(&mut self, i: &'ast ExprMatch) {
        if i.arms.len() > LARGEST_MATCH {
            self.note(
                i.match_token.span.start().line,
                &format!(
                    "holds a match of {} arms, more than {LARGEST_MATCH}",
                    i.arms.len()
                ),
            );
        }
        visit::visit_expr_match(self, i);
    }
}
