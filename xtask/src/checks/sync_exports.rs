use std::collections::{BTreeMap, BTreeSet};

use syn::visit::{self, Visit};
use syn::{Item, ItemUse, Path, UseTree, Visibility};

use crate::checks::{Check, Violation};
use crate::source_files::SourceFile;
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "sync-exports",
    rule: 24,
    summary: "each name a crate of the sync engine exports from its lib.rs is named by another crate's code outside its tests",
    limits: Some(
        "public methods, fields and variants, which are not exported by name, what a pub use of a glob or a pub mod \
         exports, a name a glob import or a macro's body reaches, and the crate named through another name \
         (docs/not-yet.md)",
    ),
    reads_docs: false,
    run,
};

const RULE: u8 = 24;
const LIBRARY_ROOT: &str = "src/lib.rs";
const TESTS_FOLDER: &str = "tests";

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let files = workspace.source_files()?;
    let named = names_reached_through_crates_by_crate_identifier(&files.rust)?;
    let mut violations = Vec::new();
    for source_crate in files
        .crates
        .iter()
        .filter(|source_crate| layers.is_sync_engine(&source_crate.name))
    {
        let root_path = format!("{}/{LIBRARY_ROOT}", source_crate.folder);
        let Some(root) = files.rust.iter().find(|file| file.path == root_path) else {
            continue;
        };
        let parsed = syn::parse_file(&root.text)
            .map_err(|error| format!("{root_path} cannot be read as Rust: {error}"))?;
        let crate_identifier = source_crate.name.replace('-', "_");
        let empty = Names::new();
        let named_elsewhere = named.get(&crate_identifier).unwrap_or(&empty);
        for export in exported_names(&parsed.items) {
            let others = named_elsewhere
                .get(&export)
                .is_some_and(|crates| crates.iter().any(|name| name != &source_crate.name));
            if !others {
                violations.push(Violation {
                    place: format!("{}::{export}", source_crate.name),
                    message: format!(
                        "rule {RULE}: {root_path} exports {export}, which no other crate names outside its tests; \
                         a public item only tests use is a finding, so make it private, remove it, or give the \
                         exception's reason"
                    ),
                });
            }
        }
    }
    Ok(violations)
}

type Names = BTreeMap<String, BTreeSet<String>>;

fn names_reached_through_crates_by_crate_identifier(
    files: &[SourceFile],
) -> Result<BTreeMap<String, Names>, String> {
    let mut named: BTreeMap<String, Names> = BTreeMap::new();
    for file in files {
        let Some(crate_name) = &file.crate_name else {
            continue;
        };
        if file
            .path_in_crate
            .split('/')
            .any(|folder| folder == TESTS_FOLDER)
        {
            continue;
        }
        let parsed = syn::parse_file(&file.text)
            .map_err(|error| format!("{} cannot be read as Rust: {error}", file.path))?;
        let mut finder = CratePathFinder::default();
        finder.visit_file(&parsed);
        for (crate_identifier, name) in finder.found {
            named
                .entry(crate_identifier)
                .or_default()
                .entry(name)
                .or_default()
                .insert(crate_name.clone());
        }
    }
    Ok(named)
}

#[derive(Default)]
struct CratePathFinder {
    found: Vec<(String, String)>,
}

impl<'ast> Visit<'ast> for CratePathFinder {
    fn visit_item_use(&mut self, i: &'ast ItemUse) {
        if let UseTree::Path(path) = &i.tree {
            let mut names = Vec::new();
            collect_use_names(&path.tree, &mut names);
            let crate_identifier = path.ident.to_string();
            self.found.extend(
                names
                    .into_iter()
                    .map(|name| (crate_identifier.clone(), name)),
            );
        }
    }

    fn visit_path(&mut self, i: &'ast Path) {
        if let [first, second, ..] = i.segments.iter().collect::<Vec<_>>().as_slice() {
            self.found
                .push((first.ident.to_string(), second.ident.to_string()));
        }
        visit::visit_path(self, i);
    }
}

fn exported_names(items: &[Item]) -> Vec<String> {
    let mut names = Vec::new();
    for item in items {
        match item {
            Item::Use(item_use) if is_public(&item_use.vis) => {
                collect_exported_use_names(&item_use.tree, &mut names);
            }
            Item::Const(item) if is_public(&item.vis) => names.push(item.ident.to_string()),
            Item::Enum(item) if is_public(&item.vis) => names.push(item.ident.to_string()),
            Item::Fn(item) if is_public(&item.vis) => names.push(item.sig.ident.to_string()),
            Item::Static(item) if is_public(&item.vis) => names.push(item.ident.to_string()),
            Item::Struct(item) if is_public(&item.vis) => names.push(item.ident.to_string()),
            Item::Trait(item) if is_public(&item.vis) => names.push(item.ident.to_string()),
            Item::Type(item) if is_public(&item.vis) => names.push(item.ident.to_string()),
            _ => {}
        }
    }
    names
}

const fn is_public(visibility: &Visibility) -> bool {
    matches!(visibility, Visibility::Public(_))
}

fn collect_use_names(tree: &UseTree, names: &mut Vec<String>) {
    match tree {
        UseTree::Path(path) => collect_use_names(&path.tree, names),
        UseTree::Name(name) => names.push(name.ident.to_string()),
        UseTree::Rename(rename) => names.push(rename.ident.to_string()),
        UseTree::Group(group) => {
            for tree in &group.items {
                collect_use_names(tree, names);
            }
        }
        UseTree::Glob(_) => {}
    }
}

fn collect_exported_use_names(tree: &UseTree, names: &mut Vec<String>) {
    match tree {
        UseTree::Path(path) => collect_exported_use_names(&path.tree, names),
        UseTree::Name(name) => names.push(name.ident.to_string()),
        UseTree::Rename(rename) => names.push(rename.rename.to_string()),
        UseTree::Group(group) => {
            for tree in &group.items {
                collect_exported_use_names(tree, names);
            }
        }
        UseTree::Glob(_) => {}
    }
}
