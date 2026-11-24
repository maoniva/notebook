//! PROTOTYPE (issue 309), never merged: a sketch of a check that keeps an arena handle from outliving its scope by
//! being kept somewhere its owner does not own. It reads only the prototype's screen files.

use quote::ToTokens;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

use crate::checks::{Check, Violation, line_violation};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "handle-escapes",
    rule: 99,
    summary: "screen code keeps an arena handle only in its own scope's closures, in props and in its children",
    limits: Some("reads written types only: a handle whose type is inferred, or hidden behind a type alias, is not seen"),
    reads_docs: false,
    run,
};

const SCREEN_FOLDER: &str = "apps/prototype-function-components-sidebar/src/";
const KIT_FILES: &[&str] = &["graph.rs", "kit.rs", "sidebar_rc.rs"];
const HANDLES: &[&str] = &["Reactive", "Derived", "Worker"];
const HOLDERS: &[&str] =
    &["RefCell", "Cell", "OnceCell", "Vec", "VecDeque", "HashMap", "BTreeMap", "HashSet", "Rc", "Arc", "Mutex", "Reactive", "Derived", "Worker"];

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let mut violations = Vec::new();
    for file in &workspace.source_files()?.rust {
        let Some(name) = file.path.strip_prefix(SCREEN_FOLDER) else { continue };
        if KIT_FILES.contains(&name) {
            continue;
        }
        let parsed = syn::parse_file(&file.text).map_err(|error| format!("{}: {error}", file.path))?;
        let mut finder = Finder { found: Vec::new() };
        finder.visit_file(&parsed);
        for (line, problem) in finder.found {
            violations.push(line_violation(99, &file.path, line, &problem));
        }
    }
    Ok(violations)
}

struct Finder {
    found: Vec<(usize, String)>,
}

fn last_name(path: &syn::Path) -> String {
    path.segments.last().map(|segment| segment.ident.to_string()).unwrap_or_default()
}

fn names_a_handle(tokens: proc_macro2::TokenStream) -> bool {
    tokens.into_iter().any(|token| match token {
        proc_macro2::TokenTree::Ident(ident) => HANDLES.contains(&ident.to_string().as_str()),
        proc_macro2::TokenTree::Group(group) => names_a_handle(group.stream()),
        _ => false,
    })
}

fn type_names_a_handle(ty: &impl ToTokens) -> bool {
    names_a_handle(ty.to_token_stream())
}

impl<'ast> Visit<'ast> for Finder {
    fn visit_signature(&mut self, signature: &'ast syn::Signature) {
        if let syn::ReturnType::Type(_, ty) = &signature.output
            && type_names_a_handle(&**ty)
        {
            self.found.push((ty.span().start().line, format!("`{}` returns a handle, which outlives the call's scope", signature.ident)));
        }
        visit::visit_signature(self, signature);
    }

    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        self.check_model_or_action(&item.ident, item.fields.iter().map(|field| &field.ty));
        visit::visit_item_struct(self, item);
    }

    fn visit_item_enum(&mut self, item: &'ast syn::ItemEnum) {
        let types = item.variants.iter().flat_map(|variant| variant.fields.iter().map(|field| &field.ty));
        self.check_model_or_action(&item.ident, types);
        visit::visit_item_enum(self, item);
    }

    fn visit_item_static(&mut self, item: &'ast syn::ItemStatic) {
        if type_names_a_handle(&*item.ty) {
            self.found.push((item.span().start().line, format!("the static `{}` holds a handle", item.ident)));
        }
        visit::visit_item_static(self, item);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if last_name(&mac.path) == "thread_local" && names_a_handle(mac.tokens.clone()) {
            self.found.push((mac.span().start().line, "a thread-local holds a handle".to_owned()));
        }
        visit::visit_macro(self, mac);
    }

    fn visit_type_path(&mut self, ty: &'ast syn::TypePath) {
        let holder = last_name(&ty.path);
        if HOLDERS.contains(&holder.as_str())
            && let Some(segment) = ty.path.segments.last()
            && let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments
            && names_a_handle(arguments.args.to_token_stream())
        {
            self.found.push((ty.span().start().line, format!("a handle is kept inside `{holder}`, which can outlive the handle's scope")));
        }
        visit::visit_type_path(self, ty);
    }
}

impl Finder {
    fn check_model_or_action<'a>(&mut self, name: &syn::Ident, types: impl Iterator<Item = &'a syn::Type>) {
        let name = name.to_string();
        if !(name.ends_with("Model") || name.starts_with("Action")) {
            return;
        }
        for ty in types {
            if type_names_a_handle(ty) {
                self.found.push((ty.span().start().line, format!("`{name}` holds a handle; a model or an action holds plain data")));
            }
        }
    }
}
