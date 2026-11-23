use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

pub const SMALL_LAYERS: &str = r#"
adapters = ["drawing-vello"]
test-only = ["notebook-test-support"]
tools = ["xtask"]
kit = ["geometry", "drawing", "drawing-vello"]

[layers]
0 = ["geometry", "notebook-model"]
1 = ["drawing", "notebook-view"]
2 = ["notebook-app"]
3 = ["notebook-desktop", "xtask"]

[[heavy]]
kind = "graphics"
libraries = ["wgpu", "vello_*"]
crates = ["drawing-vello"]
"#;

pub const SMALL_PICTURE: &str = "# Architecture

### Layers

```
3  notebook-desktop  xtask
2  notebook-app
1  drawing           notebook-view
0  geometry          notebook-model

adapters, used only by layer 3 and by tests:
   drawing-vello

used only by tests and tools:
   notebook-test-support
```
";

pub const ALLOW_HINT: &str = "\nTo allow a failure, add its first two fields and a reason to exceptions.txt: check | place | reason\n";

/// A workspace that keeps every rule of `SMALL_LAYERS`.
pub fn small_workspace(name: &str) -> Fixture {
    Fixture::new(name)
        .layers(SMALL_LAYERS)
        .member("geometry", &[])
        .member("notebook-model", &[])
        .member("drawing", &["geometry"])
        .member("notebook-view", &["notebook-model", "geometry"])
        .member("notebook-app", &["notebook-view", "drawing"])
        .member("drawing-vello", &["drawing", "wgpu"])
        .library("wgpu", &[])
        .member("notebook-test-support", &["notebook-app"])
        .member("notebook-desktop", &["notebook-app", "drawing-vello"])
        .member("xtask", &["notebook-test-support"])
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PackageLocation {
    Member,
    Library,
}

struct Package {
    name: String,
    location: PackageLocation,
    dependencies: Vec<String>,
    dev_dependencies: Vec<String>,
}

pub struct Fixture {
    root: PathBuf,
    packages: Vec<Package>,
    files: Vec<(String, String)>,
}

pub struct CheckOutcome {
    pub succeeded: bool,
    pub output: String,
}

impl Fixture {
    pub fn new(name: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("fixtures")
            .join(name);
        if root.exists() {
            fs::remove_dir_all(&root).unwrap();
        }
        Self {
            root,
            packages: Vec::new(),
            files: Vec::new(),
        }
    }

    pub fn file(mut self, path: &str, text: &str) -> Self {
        self.files.push((path.to_owned(), text.to_owned()));
        self
    }

    pub fn layers(self, text: &str) -> Self {
        self.file("layers.toml", text)
    }

    pub fn layers_absent(mut self) -> Self {
        self.files.retain(|(path, _)| path != "layers.toml");
        self
    }

    pub fn exceptions(self, text: &str) -> Self {
        self.file("exceptions.txt", text)
    }

    pub fn member(self, name: &str, dependencies: &[&str]) -> Self {
        self.package(name, PackageLocation::Member, dependencies)
    }

    pub fn library(self, name: &str, dependencies: &[&str]) -> Self {
        self.package(name, PackageLocation::Library, dependencies)
    }

    pub fn without(mut self, name: &str) -> Self {
        self.packages.retain(|p| p.name != name);
        for package in &mut self.packages {
            package.dependencies.retain(|d| d != name);
        }
        self
    }

    pub fn dependency(mut self, from: &str, to: &str) -> Self {
        self.package_mut(from).dependencies.push(to.to_owned());
        self
    }

    pub fn dev_dependency(mut self, from: &str, to: &str) -> Self {
        self.package_mut(from).dev_dependencies.push(to.to_owned());
        self
    }

    fn package_mut(&mut self, name: &str) -> &mut Package {
        self.packages.iter_mut().find(|p| p.name == name).unwrap()
    }

    fn package(mut self, name: &str, location: PackageLocation, dependencies: &[&str]) -> Self {
        self.packages.push(Package {
            name: name.to_owned(),
            location,
            dependencies: dependencies.iter().map(|&d| d.to_owned()).collect(),
            dev_dependencies: Vec::new(),
        });
        self
    }

    pub fn check(&self, checks: &[&str]) -> CheckOutcome {
        self.xtask("check", checks)
    }

    pub fn speed(&self, arguments: &[&str]) -> CheckOutcome {
        self.xtask("speed", arguments)
    }

    pub fn push_needs(&self, commits: &[&str]) -> CheckOutcome {
        self.xtask("push-needs", commits)
    }

    /// Writes the files added since the last commit and commits them, with every file the fixture has written,
    /// returning the commit's hash.
    pub fn commit(&mut self) -> String {
        self.write();
        self.files.clear();
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "--message", "fixture"]);
        self.git(&["rev-parse", "HEAD"]).trim().to_owned()
    }

    pub fn remove(&self, path: &str) {
        fs::remove_file(self.root.join(path)).unwrap();
    }

    fn git(&self, arguments: &[&str]) -> String {
        fs::create_dir_all(&self.root).unwrap();
        if !self.root.join(".git").exists() {
            self.run_git(&["init", "--quiet"]);
        }
        self.run_git(arguments)
    }

    fn run_git(&self, arguments: &[&str]) -> String {
        let output = without_git_variables_such_as_a_hooks_git_dir(&mut Command::new("git"))
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.com",
            ])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(arguments)
            .current_dir(&self.root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {arguments:?} failed: {output:?}"
        );
        String::from_utf8(output.stdout).unwrap()
    }

    fn xtask(&self, command: &str, arguments: &[&str]) -> CheckOutcome {
        self.write();
        let output = without_git_variables_such_as_a_hooks_git_dir(&mut Command::new(env!(
            "CARGO_BIN_EXE_xtask"
        )))
        .arg(command)
        .args(arguments)
        .current_dir(&self.root)
        .env("CARGO_TARGET_DIR", self.root.join("target"))
        .output()
        .unwrap();
        CheckOutcome {
            succeeded: output.status.success(),
            output: String::from_utf8(output.stdout).unwrap()
                + &String::from_utf8(output.stderr).unwrap(),
        }
    }

    fn write(&self) {
        fs::create_dir_all(&self.root).unwrap();
        fs::write(
            self.root.join("Cargo.toml"),
            "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\nexclude = [\"libraries\"]\n",
        )
        .unwrap();
        for package in &self.packages {
            self.write_package(package);
        }
        for (path, text) in &self.files {
            let path = self.root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    }

    fn write_package(&self, package: &Package) {
        let directory = self.package_directory(&package.name);
        fs::create_dir_all(directory.join("src")).unwrap();
        fs::write(directory.join("src/lib.rs"), "").unwrap();
        let mut manifest = format!(
            "[package]\nname = \"{}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[dependencies]\n",
            package.name
        );
        self.write_dependencies(&mut manifest, &package.dependencies);
        manifest.push_str("\n[dev-dependencies]\n");
        self.write_dependencies(&mut manifest, &package.dev_dependencies);
        fs::write(directory.join("Cargo.toml"), manifest).unwrap();
    }

    fn write_dependencies(&self, manifest: &mut String, dependencies: &[String]) {
        for dependency in dependencies {
            let path = self.package_directory(dependency);
            writeln!(
                manifest,
                "{dependency} = {{ path = \"{}\" }}",
                path.display()
            )
            .unwrap();
        }
    }

    fn package_directory(&self, name: &str) -> PathBuf {
        let location = self
            .packages
            .iter()
            .find(|p| p.name == name)
            .map_or(PackageLocation::Member, |p| p.location);
        let folder = match location {
            PackageLocation::Member => "crates",
            PackageLocation::Library => "libraries",
        };
        self.root.join(folder).join(name)
    }
}

fn without_git_variables_such_as_a_hooks_git_dir(command: &mut Command) -> &mut Command {
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    command
}
