use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

/// The file that places every crate, relative to the workspace root.
pub const LAYERS_FILE: &str = "layers.toml";

/// Where a crate sits in `layers.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// In a numbered layer. It depends only on crates in a lower layer.
    Layer(u32),
    /// An adapter, used only by the top layer and by tests.
    Adapter,
    /// Used only by tests and tools.
    TestOnly,
}

/// One kind of heavy library and the crates that may see it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeavyLibraries {
    /// What the libraries are for, such as "graphics and windowing".
    pub kind: String,
    /// Package names. A name ending in `*` stands for every package that starts with the rest.
    pub libraries: Vec<String>,
    /// The crates that may depend on these libraries.
    pub crates: Vec<String>,
}

impl HeavyLibraries {
    /// Whether the package is one of these libraries.
    pub fn contains(&self, package: &str) -> bool {
        self.libraries.iter().any(|library| {
            library
                .strip_suffix('*')
                .map_or_else(|| package == library, |prefix| package.starts_with(prefix))
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct LayersFileText {
    adapters: Vec<String>,
    test_only: Vec<String>,
    tools: Vec<String>,
    kit: Vec<String>,
    layers: BTreeMap<String, Vec<String>>,
    heavy: Vec<HeavyLibraries>,
    #[serde(default)]
    unsafe_folders: Vec<String>,
    #[serde(default)]
    platform_crates: Vec<String>,
    #[serde(default)]
    sync_engine: Vec<String>,
    #[serde(default)]
    no_blocking_work: Vec<String>,
    #[serde(default)]
    blocking_work: Vec<String>,
    #[serde(default)]
    no_settings: Vec<String>,
    #[serde(default)]
    screen_crates: Vec<String>,
}

/// The contents of `layers.toml`: each crate's layer, the kit crates, and who may see which heavy libraries.
#[derive(Debug)]
pub struct Layers {
    /// The adapters, which are used only by the top layer and by tests.
    pub adapters: Vec<String>,
    /// The crates used only by tests and tools.
    pub test_only: Vec<String>,
    /// The crates in the top layer that are tools, and so may use the test-only crates.
    pub tools: Vec<String>,
    /// The kit crates, which never depend on a `notebook-` crate.
    pub kit: Vec<String>,
    /// The heavy libraries, by kind.
    pub heavy: Vec<HeavyLibraries>,
    /// The folders whose code talks to code outside Rust, the only places `unsafe` appears, relative to the root.
    pub unsafe_folders: Vec<String>,
    /// The crates where a check for the platform may appear: the hosts' own crates.
    pub platform_crates: Vec<String>,
    /// The crates of the sync engine, which the rest of the app sees only through the sync contract.
    pub sync_engine: Vec<String>,
    /// The crates on the interface thread, which do no blocking work.
    pub no_blocking_work: Vec<String>,
    /// The crates that do blocking work: storage, files and the network.
    pub blocking_work: Vec<String>,
    /// The crates given values made from the settings, which never depend on `notebook-settings`.
    pub no_settings: Vec<String>,
    /// The crates of screen code, which keep a handle only in their own scope.
    pub screen_crates: Vec<String>,
    numbered: Vec<(u32, Vec<String>)>,
}

impl Layers {
    pub fn read(root: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(root.join(LAYERS_FILE))
            .map_err(|error| format!("cannot read {LAYERS_FILE}: {error}"))?;
        Self::parse(&text).map_err(|error| format!("{LAYERS_FILE}: {error}"))
    }

    fn parse(text: &str) -> Result<Self, String> {
        let file: LayersFileText = toml::from_str(text).map_err(|error| error.to_string())?;
        let mut numbered = Vec::new();
        for (number, crates) in file.layers {
            let number: u32 = number
                .parse()
                .map_err(|error| format!("the layer {number:?} is not a whole number: {error}"))?;
            numbered.push((number, crates));
        }
        numbered.sort_by_key(|(number, _)| *number);
        if numbered.is_empty() {
            return Err("there are no layers".to_owned());
        }
        Ok(Self {
            adapters: file.adapters,
            test_only: file.test_only,
            tools: file.tools,
            kit: file.kit,
            heavy: file.heavy,
            unsafe_folders: file.unsafe_folders,
            platform_crates: file.platform_crates,
            sync_engine: file.sync_engine,
            no_blocking_work: file.no_blocking_work,
            blocking_work: file.blocking_work,
            no_settings: file.no_settings,
            screen_crates: file.screen_crates,
            numbered,
        })
    }

    /// The numbered layers, lowest first, each with its crates in the order the file lists them.
    pub fn numbered_layers(&self) -> &[(u32, Vec<String>)] {
        &self.numbered
    }

    /// The number of the highest layer.
    pub fn top_layer(&self) -> u32 {
        self.numbered.last().map_or(0, |(number, _)| *number)
    }

    /// Where the file places a crate, or nothing if the file does not list it.
    pub fn placement(&self, crate_name: &str) -> Option<Placement> {
        let listed = |crates: &[String]| crates.iter().any(|listed| listed == crate_name);
        if let Some((number, _)) = self.numbered.iter().find(|(_, crates)| listed(crates)) {
            Some(Placement::Layer(*number))
        } else if listed(&self.adapters) {
            Some(Placement::Adapter)
        } else if listed(&self.test_only) {
            Some(Placement::TestOnly)
        } else {
            None
        }
    }

    /// Whether the crate is a kit crate.
    pub fn is_kit(&self, crate_name: &str) -> bool {
        self.kit.iter().any(|kit| kit == crate_name)
    }

    /// Whether a check for the platform may appear in the crate.
    pub fn is_platform_crate(&self, crate_name: &str) -> bool {
        self.platform_crates
            .iter()
            .any(|listed| listed == crate_name)
    }

    /// Whether the crate is one of the sync engine's.
    pub fn is_sync_engine(&self, crate_name: &str) -> bool {
        self.sync_engine.iter().any(|listed| listed == crate_name)
    }

    /// Whether the crate is a tool.
    pub fn is_tool(&self, crate_name: &str) -> bool {
        self.tools.iter().any(|tool| tool == crate_name)
    }
}
