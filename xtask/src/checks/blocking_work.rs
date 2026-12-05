use std::collections::HashMap;

use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Path, UseTree};

use crate::checks::{Check, Violation, dependency_place, line_violation};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "blocking-work",
    rule: RULE,
    summary: "the crates on the interface thread reach no storage crate and call no file system, network or sleep",
    limits: Some(
        "calls written inside a macro's arguments, the file system reached through a method of Path or PathBuf, \
         and the file system or the network reached through another library (docs/not-yet.md)",
    ),
    reads_docs: false,
    run,
};

const RULE: u8 = 28;
const WAY_OUT: &str =
    "a crate on the interface thread hands such work to a worker value or to the storage thread";

const BLOCKING_CALLS_AS_NAME_PAIRS: &[(&str, &str, &str)] = &[
    ("std", "fs", "the file system"),
    ("std", "net", "the network"),
    ("unix", "fs", "the file system"),
    ("unix", "net", "the network"),
    ("thread", "sleep", "thread::sleep"),
];

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let layers = workspace.layers()?;
    let graph = workspace.dependency_graph()?;
    let mut violations = Vec::new();
    for member in graph.members() {
        if !layers.no_blocking_work.contains(member) {
            continue;
        }
        for (reached, chain) in graph.members_reached(member) {
            if layers.blocking_work.contains(&reached) {
                violations.push(dependency_violation(&chain));
            }
        }
    }
    for file in &workspace.source_files()?.rust {
        let on_the_interface_thread = file
            .crate_name
            .as_ref()
            .is_some_and(|name| layers.no_blocking_work.contains(name));
        if !on_the_interface_thread || !file.path_in_crate.starts_with("src/") {
            continue;
        }
        let parsed =
            syn::parse_file(&file.text).map_err(|error| format!("{}: {error}", file.path))?;
        let mut finder = BlockingCallFinder {
            collecting_aliases: true,
            ..BlockingCallFinder::default()
        };
        finder.visit_file(&parsed);
        finder.collecting_aliases = false;
        finder.visit_file(&parsed);
        for (line, what) in finder.found {
            let problem = format!("calls {what}; {WAY_OUT}");
            violations.push(line_violation(RULE, &file.path, line, &problem));
        }
    }
    Ok(violations)
}

fn dependency_violation(chain: &[String]) -> Violation {
    let (member, reached) = (&chain[0], &chain[chain.len() - 1]);
    let how = if chain.len() == 2 {
        format!("{member} depends on {reached}")
    } else {
        format!("{member} reaches {reached} through {}", chain.join(" -> "))
    };
    Violation {
        place: dependency_place(member, reached),
        message: format!("rule {RULE}: {how}, which does blocking work; {WAY_OUT}"),
    }
}

#[derive(Default)]
struct BlockingCallFinder {
    found: Vec<(usize, &'static str)>,
    collecting_aliases: bool,
    aliases: HashMap<String, Vec<String>>,
}

impl BlockingCallFinder {
    fn check_names(&mut self, names: &[String], line: usize) {
        if self.collecting_aliases {
            return;
        }
        for pair in names.windows(2) {
            let blocking = BLOCKING_CALLS_AS_NAME_PAIRS
                .iter()
                .find(|(first, second, _)| pair[0] == *first && pair[1] == *second);
            if let Some((_, _, what)) = blocking {
                self.found.push((line, what));
            }
        }
    }

    fn check_use_tree(&mut self, tree: &UseTree, prefix: &mut Vec<String>) {
        match tree {
            UseTree::Path(path) => {
                prefix.push(path.ident.to_string());
                self.check_use_tree(&path.tree, prefix);
                prefix.pop();
            }
            UseTree::Name(name) => self.check_use_end(prefix, &name.ident, tree),
            UseTree::Rename(rename) => {
                self.check_use_end(prefix, &rename.ident, tree);
                let mut named = prefix.clone();
                if rename.ident != "self" {
                    named.push(rename.ident.to_string());
                }
                self.add_alias(rename.rename.to_string(), named);
            }
            UseTree::Glob(_) => {
                self.check_names(prefix, tree.span().start().line);
                self.add_glob_aliases(prefix);
            }
            UseTree::Group(group) => {
                for inner in &group.items {
                    self.check_use_tree(inner, prefix);
                }
            }
        }
    }

    fn add_alias(&mut self, alias: String, named: Vec<String>) {
        if self.collecting_aliases {
            self.aliases.insert(alias, named);
        }
    }

    fn add_glob_aliases(&mut self, prefix: &[String]) {
        for (first, second, _) in BLOCKING_CALLS_AS_NAME_PAIRS {
            if prefix.last().is_some_and(|last| last == first) {
                let mut named = prefix.to_vec();
                named.push((*second).to_owned());
                self.add_alias((*second).to_owned(), named);
            }
        }
    }

    fn check_use_end(&mut self, prefix: &[String], last: &syn::Ident, tree: &UseTree) {
        let mut names = prefix.to_vec();
        names.push(last.to_string());
        self.check_names(&names, tree.span().start().line);
    }
}

impl<'ast> Visit<'ast> for BlockingCallFinder {
    fn visit_path(&mut self, i: &'ast Path) {
        let path = i;
        let mut names: Vec<String> = path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect();
        if let Some(named) = names.first().and_then(|first| self.aliases.get(first)) {
            names.splice(0..1, named.clone());
        }
        self.check_names(&names, path.span().start().line);
        visit::visit_path(self, path);
    }

    fn visit_item_use(&mut self, i: &'ast syn::ItemUse) {
        let item = i;
        self.check_use_tree(&item.tree, &mut Vec::new());
    }
}
