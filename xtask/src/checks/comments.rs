use std::collections::BTreeSet;

use ra_ap_rustc_lexer::{DocStyle, TokenKind};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Attribute, Visibility};

use crate::checks::{Check, Violation, line_violation};
use crate::source_files::{SourceFile, SourceToken};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "comments",
    rule: 10,
    summary: "comments are only /// docs on public items, //! docs at the top of a crate's root file and // SAFETY: notes",
    limits: None,
    reads_docs: false,
    run,
};

const SAFETY_NOTE: &str = "// SAFETY:";
const ALLOWED: &str = "the only comments are /// docs on public items, //! docs at the top of a crate's root file and \
                       // SAFETY: notes";
const CRATE_ROOT_FILES: [&str; 4] = ["src/lib.rs", "src/main.rs", "tests/main.rs", "build.rs"];
const PROGRAM_FOLDER: &str = "src/bin/";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let mut violations = Vec::new();
    for file in &workspace.source_files()?.rust {
        violations.extend(file_violations(file));
    }
    Ok(violations)
}

fn file_violations(file: &SourceFile) -> Vec<Violation> {
    let public_doc_lines = match public_doc_lines(&file.text) {
        Ok(lines) => lines,
        Err(error) => {
            let problem = format!("cannot be read as Rust, so its comments are unchecked: {error}");
            return vec![line_violation(
                10,
                &file.path,
                error.span().start().line,
                &problem,
            )];
        }
    };
    let mut violations = Vec::new();
    let mut in_safety_note = false;
    let mut previous: Option<&SourceToken> = None;
    let mut at_top_of_crate_root = is_crate_root_file(&file.path_in_crate);
    for token in &file.tokens {
        let continues_note = in_safety_note
            && previous.is_some_and(|previous| {
                previous.kind == TokenKind::Whitespace
                    && file.token_text(previous).matches('\n').count() == 1
            });
        previous = Some(token);
        let problem = match token.kind {
            TokenKind::LineComment { doc_style: None } => {
                in_safety_note = file.token_text(token).starts_with(SAFETY_NOTE) || continues_note;
                (!in_safety_note).then(|| format!("is a comment; {ALLOWED}"))
            }
            TokenKind::LineComment {
                doc_style: Some(DocStyle::Outer),
            } => (!public_doc_lines.contains(&token.line))
                .then(|| format!("is a /// doc on an item that is not public; {ALLOWED}")),
            TokenKind::LineComment {
                doc_style: Some(DocStyle::Inner),
            } => (!at_top_of_crate_root).then(|| {
                format!("is a //! doc that is not at the top of a crate's root file; {ALLOWED}")
            }),
            TokenKind::BlockComment { .. } => Some(format!("is a comment; {ALLOWED}")),
            TokenKind::Whitespace => continue,
            _ => None,
        };
        if !matches!(
            token.kind,
            TokenKind::LineComment {
                doc_style: Some(DocStyle::Inner)
            }
        ) {
            at_top_of_crate_root = false;
        }
        if !matches!(token.kind, TokenKind::LineComment { doc_style: None }) {
            in_safety_note = false;
        }
        if let Some(problem) = problem {
            violations.push(line_violation(10, &file.path, token.line, &problem));
        }
    }
    violations
}

fn is_crate_root_file(path_in_crate: &str) -> bool {
    CRATE_ROOT_FILES.contains(&path_in_crate)
        || path_in_crate
            .strip_prefix(PROGRAM_FOLDER)
            .is_some_and(|name| !name.contains('/'))
}

fn public_doc_lines(text: &str) -> syn::Result<BTreeSet<usize>> {
    let file = syn::parse_file(text)?;
    let mut finder = PublicDocFinder::default();
    finder.visit_file(&file);
    Ok(finder.lines)
}

#[derive(Default)]
struct PublicDocFinder {
    lines: BTreeSet<usize>,
}

impl PublicDocFinder {
    fn note(&mut self, attributes: &[Attribute], visibility: &Visibility) {
        if matches!(visibility, Visibility::Public(_)) {
            self.note_public(attributes);
        }
    }

    fn note_public(&mut self, attributes: &[Attribute]) {
        for attribute in attributes
            .iter()
            .filter(|attribute| attribute.path().is_ident("doc"))
        {
            self.lines.insert(attribute.span().start().line);
        }
    }
}

impl<'ast> Visit<'ast> for PublicDocFinder {
    fn visit_item(&mut self, i: &'ast syn::Item) {
        let item = i;
        match item {
            syn::Item::Const(item) => self.note(&item.attrs, &item.vis),
            syn::Item::Enum(item) => self.note(&item.attrs, &item.vis),
            syn::Item::ExternCrate(item) => self.note(&item.attrs, &item.vis),
            syn::Item::Fn(item) => self.note(&item.attrs, &item.vis),
            syn::Item::Mod(item) => self.note(&item.attrs, &item.vis),
            syn::Item::Static(item) => self.note(&item.attrs, &item.vis),
            syn::Item::Struct(item) => self.note(&item.attrs, &item.vis),
            syn::Item::Trait(item) => self.note(&item.attrs, &item.vis),
            syn::Item::TraitAlias(item) => self.note(&item.attrs, &item.vis),
            syn::Item::Type(item) => self.note(&item.attrs, &item.vis),
            syn::Item::Union(item) => self.note(&item.attrs, &item.vis),
            syn::Item::Use(item) => self.note(&item.attrs, &item.vis),
            syn::Item::Macro(item)
                if item
                    .attrs
                    .iter()
                    .any(|attribute| attribute.path().is_ident("macro_export")) =>
            {
                self.note_public(&item.attrs);
            }
            _ => {}
        }
        visit::visit_item(self, item);
    }

    fn visit_item_enum(&mut self, i: &'ast syn::ItemEnum) {
        let item = i;
        if matches!(item.vis, Visibility::Public(_)) {
            for variant in &item.variants {
                self.note_public(&variant.attrs);
                for field in &variant.fields {
                    self.note_public(&field.attrs);
                }
            }
        }
        visit::visit_item_enum(self, item);
    }

    fn visit_item_trait(&mut self, i: &'ast syn::ItemTrait) {
        let item = i;
        if matches!(item.vis, Visibility::Public(_)) {
            for trait_item in &item.items {
                let attributes = match trait_item {
                    syn::TraitItem::Const(trait_item) => &trait_item.attrs,
                    syn::TraitItem::Fn(trait_item) => &trait_item.attrs,
                    syn::TraitItem::Type(trait_item) => &trait_item.attrs,
                    syn::TraitItem::Macro(trait_item) => &trait_item.attrs,
                    _ => continue,
                };
                self.note_public(attributes);
            }
        }
        visit::visit_item_trait(self, item);
    }

    fn visit_field(&mut self, i: &'ast syn::Field) {
        let field = i;
        self.note(&field.attrs, &field.vis);
        visit::visit_field(self, field);
    }

    fn visit_impl_item(&mut self, i: &'ast syn::ImplItem) {
        let impl_item = i;
        match impl_item {
            syn::ImplItem::Const(impl_item) => self.note(&impl_item.attrs, &impl_item.vis),
            syn::ImplItem::Fn(impl_item) => self.note(&impl_item.attrs, &impl_item.vis),
            syn::ImplItem::Type(impl_item) => self.note(&impl_item.attrs, &impl_item.vis),
            _ => {}
        }
        visit::visit_impl_item(self, impl_item);
    }

    fn visit_foreign_item(&mut self, i: &'ast syn::ForeignItem) {
        let foreign_item = i;
        match foreign_item {
            syn::ForeignItem::Fn(foreign_item) => self.note(&foreign_item.attrs, &foreign_item.vis),
            syn::ForeignItem::Static(foreign_item) => {
                self.note(&foreign_item.attrs, &foreign_item.vis);
            }
            syn::ForeignItem::Type(foreign_item) => {
                self.note(&foreign_item.attrs, &foreign_item.vis);
            }
            _ => {}
        }
        visit::visit_foreign_item(self, foreign_item);
    }
}
