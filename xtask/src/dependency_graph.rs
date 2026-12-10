use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

/// What a dependency is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DependencyKind {
    Normal,
    Build,
    Dev,
}

/// One dependency of a workspace crate, as resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    /// The workspace crate that depends.
    pub from: String,
    /// The package it depends on.
    pub to: String,
    /// Whether `to` is a crate of the workspace.
    pub to_member: bool,
    /// What the dependency is for. A dependency listed for several uses appears once for each.
    pub kind: DependencyKind,
}

/// The workspace's crates and every package they reach, resolved by `cargo metadata`.
pub struct DependencyGraph {
    members: Vec<String>,
    names: HashMap<String, String>,
    member_ids: HashMap<String, String>,
    member_folders: Vec<(String, PathBuf)>,
    dependencies: HashMap<String, Vec<(String, Vec<DependencyKind>)>>,
    features: HashMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<MetadataPackage>,
    workspace_members: Vec<String>,
    resolve: MetadataResolve,
}

#[derive(Deserialize)]
struct MetadataPackage {
    id: String,
    name: String,
    manifest_path: PathBuf,
}

#[derive(Deserialize)]
struct MetadataResolve {
    nodes: Vec<MetadataNode>,
}

#[derive(Deserialize)]
struct MetadataNode {
    id: String,
    deps: Vec<MetadataDependency>,
    #[serde(default)]
    features: Vec<String>,
}

#[derive(Deserialize)]
struct MetadataDependency {
    pkg: String,
    dep_kinds: Vec<MetadataDependencyKind>,
}

#[derive(Deserialize)]
struct MetadataDependencyKind {
    kind: Option<String>,
}

impl DependencyGraph {
    pub fn read(root: &Path) -> Result<Self, String> {
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let output = Command::new(cargo)
            .args(["metadata", "--format-version", "1", "--manifest-path"])
            .arg(root.join("Cargo.toml"))
            .output()
            .map_err(|error| format!("cannot run cargo metadata: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "cargo metadata failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let metadata: Metadata = serde_json::from_slice(&output.stdout)
            .map_err(|error| format!("cannot read the output of cargo metadata: {error}"))?;
        Ok(Self::from_metadata(metadata))
    }

    fn from_metadata(metadata: Metadata) -> Self {
        let mut member_folders: Vec<(String, PathBuf)> = (metadata.packages.iter())
            .filter(|package| metadata.workspace_members.contains(&package.id))
            .filter_map(|package| {
                let folder = package.manifest_path.parent()?;
                Some((package.name.clone(), folder.to_owned()))
            })
            .collect();
        member_folders.sort();
        let names: HashMap<String, String> = metadata
            .packages
            .into_iter()
            .map(|package| (package.id, package.name))
            .collect();
        let mut members: Vec<String> = metadata
            .workspace_members
            .iter()
            .map(|id| names[id].clone())
            .collect();
        members.sort();
        let member_ids = metadata
            .workspace_members
            .into_iter()
            .map(|id| (names[&id].clone(), id))
            .collect();
        let mut features = HashMap::new();
        let dependencies = metadata
            .resolve
            .nodes
            .into_iter()
            .map(|node| {
                features.insert(names[&node.id].clone(), node.features);
                (
                    node.id,
                    node.deps.into_iter().map(read_dependency).collect(),
                )
            })
            .collect();
        Self {
            members,
            names,
            member_ids,
            member_folders,
            dependencies,
            features,
        }
    }

    /// The names of the workspace's crates, sorted.
    pub fn members(&self) -> &[String] {
        &self.members
    }

    /// Each workspace crate's name with the folder that holds its `Cargo.toml`, as an absolute path, sorted by name.
    pub fn member_folders(&self) -> &[(String, PathBuf)] {
        &self.member_folders
    }

    /// The name of the package with a package id, as `cargo` prints the id in its messages.
    pub fn package_name(&self, package_id: &str) -> Option<&str> {
        self.names.get(package_id).map(String::as_str)
    }

    /// The features the workspace's build turns on in a package, with each crate's default features and no others:
    /// none for a package the build does not reach.
    pub fn features_on(&self, package: &str) -> &[String] {
        self.features.get(package).map_or(&[], Vec::as_slice)
    }

    /// Whether the workspace's build turns on `feature` in `package`, with each crate's default features and no
    /// others.
    pub fn feature_on(&self, package: &str, feature: &str) -> bool {
        self.features_on(package).iter().any(|on| on == feature)
    }

    /// Every direct dependency of every workspace crate, sorted by the crate and then the dependency.
    pub fn member_dependencies(&self) -> Vec<Dependency> {
        let mut found = Vec::new();
        for member in &self.members {
            for (to_id, kinds) in &self.dependencies[&self.member_ids[member]] {
                for &kind in kinds {
                    found.push(Dependency {
                        from: member.clone(),
                        to: self.names[to_id].clone(),
                        to_member: self.member_ids.values().any(|id| id == to_id),
                        kind,
                    });
                }
            }
        }
        found.sort_by(|a, b| (&a.from, &a.to).cmp(&(&b.from, &b.to)));
        found.dedup_by(|a, b| a.from == b.from && a.to == b.to && a.kind == b.kind);
        found
    }

    /// Every package outside the workspace that a workspace crate reaches without passing through another
    /// workspace crate, each with the shortest chain of packages that leads to it, starting with the crate.
    ///
    /// The first step may be a dependency of any kind. Later steps follow what the crate's build links in:
    /// normal and build dependencies.
    pub fn libraries_reached(&self, member: &str) -> BTreeMap<String, Vec<String>> {
        self.reached_through(member, false).into_iter().collect()
    }

    /// Every other workspace crate that a workspace crate reaches through workspace crates, in the order they are
    /// first reached, each with the shortest chain of crates that leads to it, starting with the crate.
    ///
    /// The first step may be a dependency of any kind. Later steps follow what the crate's build links in:
    /// normal and build dependencies.
    pub fn members_reached(&self, member: &str) -> Vec<(String, Vec<String>)> {
        self.reached_through(member, true)
    }

    fn reached_through(&self, member: &str, through_members: bool) -> Vec<(String, Vec<String>)> {
        let mut reached: Vec<(String, Vec<String>)> = Vec::new();
        let mut queue: VecDeque<(String, Vec<String>)> = VecDeque::new();
        for (to_id, _) in &self.dependencies[&self.member_ids[member]] {
            queue.push_back((to_id.clone(), vec![member.to_owned()]));
        }
        while let Some((id, mut chain)) = queue.pop_front() {
            let is_member = self.member_ids.values().any(|member_id| *member_id == id);
            let name = &self.names[&id];
            let seen = name == member || reached.iter().any(|(seen, _)| seen == name);
            if is_member != through_members || seen {
                continue;
            }
            chain.push(name.clone());
            for (to_id, kinds) in &self.dependencies[&id] {
                if kinds.iter().any(|&kind| kind != DependencyKind::Dev) {
                    queue.push_back((to_id.clone(), chain.clone()));
                }
            }
            reached.push((name.clone(), chain));
        }
        reached
    }
}

fn read_dependency(dependency: MetadataDependency) -> (String, Vec<DependencyKind>) {
    let kinds = dependency
        .dep_kinds
        .iter()
        .map(|kind| match kind.kind.as_deref() {
            Some("dev") => DependencyKind::Dev,
            Some("build") => DependencyKind::Build,
            _ => DependencyKind::Normal,
        })
        .collect();
    (dependency.pkg, kinds)
}
