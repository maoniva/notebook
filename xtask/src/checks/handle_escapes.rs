use proc_macro2::{TokenStream, TokenTree};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Ident, ItemImpl, Type, TypePath};

use crate::checks::{Check, Violation, line_violation};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "handle-escapes",
    rule: RULE,
    summary: "screen code keeps a handle only in its own scope's closures, its props and its children",
    limits: Some(
        "a handle whose type is inferred or behind a type alias or a renamed import, a handle inside a type of the \
         crate's own held in a holder, a holder in a return type, and code inside a macro's body other than \
         thread_local! (docs/not-yet.md)",
    ),
    reads_docs: false,
    run,
};

const RULE: u8 = 27;
const RULE_WORDS: &str = "screen code keeps a handle only in its own scope's closures, its props and its \
                          children, and screen code is functions";
const HANDLES: &[&str] = &["Reactive", "Derived", "Worker", "Mapped", "Store"];
const HOLDERS: &[&str] = &[
    "RefCell",
    "Cell",
    "OnceCell",
    "OnceLock",
    "LazyLock",
    "Rc",
    "Arc",
    "Weak",
    "Mutex",
    "RwLock",
    "Vec",
    "VecDeque",
    "LinkedList",
    "BinaryHeap",
    "HashMap",
    "BTreeMap",
    "HashSet",
    "BTreeSet",
    "Reactive",
    "Derived",
    "Worker",
];
const LEAF_TRAIT: &str = "Leaf";
const KIT_ONLY_CALLS: &[&str] = &[
    "new_for_kit",
    "derived_for_kit",
    "get_untracked_for_kit",
    "set_up_in_scope_for_kit",
    "on_key_for_kit",
];

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let mut violations = Vec::new();
    for file in &workspace.source_files()?.rust {
        let screen_code = file
            .crate_name
            .as_ref()
            .is_some_and(|name| layers.screen_crates.contains(name));
        if !screen_code || !file.path_in_crate.starts_with("src/") {
            continue;
        }
        let parsed =
            syn::parse_file(&file.text).map_err(|error| format!("{}: {error}", file.path))?;
        let mut finder = EscapeFinder::default();
        finder.visit_file(&parsed);
        for (line, problem) in finder.found {
            let problem = format!("{problem}; {RULE_WORDS}");
            violations.push(line_violation(RULE, &file.path, line, &problem));
        }
    }
    Ok(violations)
}

#[derive(Default)]
struct EscapeFinder {
    found: Vec<(usize, String)>,
}

fn last_name(path: &syn::Path) -> String {
    path.segments
        .last()
        .map(|segment| segment.ident.to_string())
        .unwrap_or_default()
}

fn tokens_name_a_handle(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Ident(ident) => HANDLES.contains(&ident.to_string().as_str()),
        TokenTree::Group(group) => tokens_name_a_handle(group.stream()),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    })
}

#[derive(Default)]
struct HandleFinder {
    found: bool,
}

impl<'ast> Visit<'ast> for HandleFinder {
    fn visit_type_path(&mut self, i: &'ast TypePath) {
        let type_path = i;
        self.found |= HANDLES.contains(&last_name(&type_path.path).as_str());
        visit::visit_type_path(self, type_path);
    }

    fn visit_parenthesized_generic_arguments(
        &mut self,
        _: &'ast syn::ParenthesizedGenericArguments,
    ) {
    }

    fn visit_type_fn_ptr(&mut self, _: &'ast syn::TypeFnPtr) {}
}

fn type_names_a_handle(written: &Type) -> bool {
    let mut finder = HandleFinder::default();
    finder.visit_type(written);
    finder.found
}

fn arguments_name_a_handle(segment: &syn::PathSegment) -> bool {
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return false;
    };
    arguments.args.iter().any(|argument| match argument {
        syn::GenericArgument::Type(argument_type) => type_names_a_handle(argument_type),
        _ => false,
    })
}

impl EscapeFinder {
    fn push(&mut self, line: usize, problem: String) {
        self.found.push((line, problem));
    }

    fn check_model_or_action<'a>(
        &mut self,
        name: &Ident,
        field_types: impl Iterator<Item = &'a Type>,
    ) {
        let name = name.to_string();
        if !(name.ends_with("Model") || name.ends_with("Action")) {
            return;
        }
        for field_type in field_types {
            if type_names_a_handle(field_type) {
                let problem =
                    format!("`{name}` holds a handle; a model or an action holds plain data");
                self.push(field_type.span().start().line, problem);
            }
        }
    }

    fn check_kit_only_call(&mut self, called: &Ident) {
        let name = called.to_string();
        if KIT_ONLY_CALLS.contains(&name.as_str()) {
            let problem = format!("calls `{name}`, which only the kit calls");
            self.push(called.span().start().line, problem);
        }
    }
}

impl<'ast> Visit<'ast> for EscapeFinder {
    fn visit_path(&mut self, i: &'ast syn::Path) {
        let path = i;
        for segment in &path.segments {
            let holder = segment.ident.to_string();
            if HOLDERS.contains(&holder.as_str()) && arguments_name_a_handle(segment) {
                let problem = format!(
                    "keeps a handle inside `{holder}`, which can outlive the handle's scope"
                );
                self.push(path.span().start().line, problem);
                return;
            }
        }
        if let Some(segment) = path.segments.last() {
            self.check_kit_only_call(&segment.ident);
        }
        visit::visit_path(self, path);
    }

    fn visit_type_array(&mut self, i: &'ast syn::TypeArray) {
        let array = i;
        if type_names_a_handle(&array.elem) {
            let problem = "keeps a handle inside an array, which can outlive the handle's scope";
            self.push(array.span().start().line, problem.to_owned());
            return;
        }
        visit::visit_type_array(self, array);
    }

    fn visit_type_slice(&mut self, i: &'ast syn::TypeSlice) {
        let slice = i;
        if type_names_a_handle(&slice.elem) {
            let problem = "keeps a handle inside a slice, which can outlive the handle's scope";
            self.push(slice.span().start().line, problem.to_owned());
            return;
        }
        visit::visit_type_slice(self, slice);
    }

    fn visit_return_type(&mut self, _: &'ast syn::ReturnType) {}

    fn visit_parenthesized_generic_arguments(
        &mut self,
        _: &'ast syn::ParenthesizedGenericArguments,
    ) {
    }

    fn visit_type_fn_ptr(&mut self, _: &'ast syn::TypeFnPtr) {}

    fn visit_item_struct(&mut self, i: &'ast syn::ItemStruct) {
        let item = i;
        self.check_model_or_action(&item.ident, item.fields.iter().map(|field| &field.ty));
        visit::visit_item_struct(self, item);
    }

    fn visit_item_enum(&mut self, i: &'ast syn::ItemEnum) {
        let item = i;
        let field_types = item
            .variants
            .iter()
            .flat_map(|variant| variant.fields.iter().map(|field| &field.ty));
        self.check_model_or_action(&item.ident, field_types);
        visit::visit_item_enum(self, item);
    }

    fn visit_item_static(&mut self, i: &'ast syn::ItemStatic) {
        let item = i;
        if type_names_a_handle(&item.ty) {
            let problem = format!("the static `{}` holds a handle", item.ident);
            self.push(item.span().start().line, problem);
            return;
        }
        visit::visit_item_static(self, item);
    }

    fn visit_macro(&mut self, i: &'ast syn::Macro) {
        let called = i;
        if last_name(&called.path) == "thread_local" && tokens_name_a_handle(called.tokens.clone())
        {
            self.push(
                called.span().start().line,
                "a thread_local! holds a handle".to_owned(),
            );
        }
        visit::visit_macro(self, called);
    }

    fn visit_item_impl(&mut self, i: &'ast ItemImpl) {
        let item = i;
        let implements_leaf = item
            .trait_
            .as_ref()
            .is_some_and(|(trait_path, _)| last_name(trait_path) == LEAF_TRAIT);
        if implements_leaf {
            let implementer = match &*item.self_ty {
                Type::Path(type_path) => last_name(&type_path.path),
                _ => "a type".to_owned(),
            };
            let problem =
                format!("`{implementer}` implements the kit's leaf trait, `{LEAF_TRAIT}`");
            self.push(item.span().start().line, problem);
        }
        visit::visit_item_impl(self, item);
    }

    fn visit_expr_method_call(&mut self, i: &'ast syn::ExprMethodCall) {
        let call = i;
        self.check_kit_only_call(&call.method);
        visit::visit_expr_method_call(self, call);
    }
}
