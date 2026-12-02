use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{FnArg, ItemImpl, ItemTrait, Pat, Signature, Type};

use crate::checks::{Check, Violation, line_violation};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "tuple-parameters",
    rule: 18,
    summary: "no fn takes a tuple as one parameter, as a tuple pattern or a tuple type",
    limits: Some(
        "closures, a tuple behind a type alias, such as type Pair = (f32, f32), and functions inside a macro's body",
    ),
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
                for found in finder.found {
                    let problem =
                        format!("fn {} takes a tuple as one parameter; {WHY}", found.name);
                    let mut violation = line_violation(RULE, &file.path, found.line, &problem);
                    violation.place = format!("{}: fn {}", file.path, found.qualified_name);
                    violations.push(violation);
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

struct TupleParameter {
    line: usize,
    name: String,
    qualified_name: String,
}

#[derive(Default)]
struct TupleParameterFinder {
    found: Vec<TupleParameter>,
    owners: Vec<String>,
}

impl<'ast> Visit<'ast> for TupleParameterFinder {
    fn visit_item_impl(&mut self, i: &'ast ItemImpl) {
        let owner = match &*i.self_ty {
            Type::Path(path) => path
                .path
                .segments
                .last()
                .map(|segment| segment.ident.to_string()),
            _ => None,
        };
        self.owners.push(owner.unwrap_or_else(|| "impl".to_owned()));
        visit::visit_item_impl(self, i);
        self.owners.pop();
    }

    fn visit_item_trait(&mut self, i: &'ast ItemTrait) {
        self.owners.push(i.ident.to_string());
        visit::visit_item_trait(self, i);
        self.owners.pop();
    }

    fn visit_signature(&mut self, i: &'ast Signature) {
        let signature = i;
        for input in &signature.inputs {
            let FnArg::Typed(parameter) = input else {
                continue;
            };
            if matches!(*parameter.pat, Pat::Tuple(_)) || is_tuple(&parameter.ty) {
                let name = signature.ident.to_string();
                let qualified_name = match self.owners.last() {
                    Some(owner) => format!("{owner}::{name}"),
                    None => name.clone(),
                };
                self.found.push(TupleParameter {
                    line: parameter.span().start().line,
                    name,
                    qualified_name,
                });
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
