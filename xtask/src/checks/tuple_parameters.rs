use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{FnArg, Pat, Signature, Type};

use crate::checks::{Check, Violation, line_violation};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "tuple-parameters",
    rule: 18,
    summary: "no fn takes a tuple as one parameter, as a tuple pattern or a tuple type",
    limits: Some("closures"),
    reads_docs: false,
    run,
};

const RULE: u8 = 18;
const WHY: &str = "a tuple passed as one parameter gets round the limit of 5 parameters; take a struct, or the \
                   values as separate parameters";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let mut violations = Vec::new();
    for file in &workspace.source_files()?.rust {
        match syn::parse_file(&file.text) {
            Ok(parsed) => {
                let mut finder = TupleParameterFinder::default();
                finder.visit_file(&parsed);
                for (line, function) in finder.found {
                    let problem = format!("fn {function} takes a tuple as one parameter; {WHY}");
                    violations.push(line_violation(RULE, &file.path, line, &problem));
                }
            }
            Err(error) => {
                let problem =
                    format!("cannot be read as Rust, so its parameters are unchecked: {error}");
                violations.push(line_violation(
                    RULE,
                    &file.path,
                    error.span().start().line,
                    &problem,
                ));
            }
        }
    }
    Ok(violations)
}

#[derive(Default)]
struct TupleParameterFinder {
    found: Vec<(usize, String)>,
}

impl<'ast> Visit<'ast> for TupleParameterFinder {
    fn visit_signature(&mut self, i: &'ast Signature) {
        let signature = i;
        for input in &signature.inputs {
            let FnArg::Typed(parameter) = input else {
                continue;
            };
            if matches!(*parameter.pat, Pat::Tuple(_)) || is_tuple(&parameter.ty) {
                self.found
                    .push((parameter.span().start().line, signature.ident.to_string()));
            }
        }
        visit::visit_signature(self, signature);
    }
}

fn is_tuple(parameter_type: &Type) -> bool {
    match parameter_type {
        Type::Tuple(tuple) => tuple.elems.len() > 1,
        Type::Reference(reference) => is_tuple(&reference.elem),
        Type::Paren(inner) => is_tuple(&inner.elem),
        Type::Group(inner) => is_tuple(&inner.elem),
        _ => false,
    }
}
