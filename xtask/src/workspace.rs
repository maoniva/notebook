use std::cell::OnceCell;
use std::path::{Path, PathBuf};

use crate::dependency_graph::DependencyGraph;
use crate::layers_file::Layers;
use crate::source_files::SourceFiles;

/// The workspace under check. What a check needs is read once, on first use, and shared with the other checks.
pub struct Workspace {
    root: PathBuf,
    layers: OnceCell<Result<Layers, String>>,
    dependency_graph: OnceCell<Result<DependencyGraph, String>>,
    source_files: OnceCell<Result<SourceFiles, String>>,
}

impl Workspace {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            layers: OnceCell::new(),
            dependency_graph: OnceCell::new(),
            source_files: OnceCell::new(),
        }
    }

    /// The folder that holds the workspace's `Cargo.toml`.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The contents of `layers.toml`.
    pub fn layers(&self) -> Result<&Layers, String> {
        self.layers
            .get_or_init(|| Layers::read(&self.root))
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The workspace's resolved dependencies, as `cargo metadata` reports them.
    pub fn dependency_graph(&self) -> Result<&DependencyGraph, String> {
        self.dependency_graph
            .get_or_init(|| DependencyGraph::read(&self.root))
            .as_ref()
            .map_err(Clone::clone)
    }

    /// Every file under the root, outside build output and folders whose names start with a dot.
    pub fn source_files(&self) -> Result<&SourceFiles, String> {
        self.source_files
            .get_or_init(|| SourceFiles::read(&self.root))
            .as_ref()
            .map_err(Clone::clone)
    }
}
