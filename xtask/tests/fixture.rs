use crate::git_environment::in_folder_repository;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub const SMALL_LAYERS: &str = r#"
adapters = ["drawing-skia"]
test-only = ["notebook-test-support"]
tools = ["xtask"]
kit = ["geometry", "drawing", "drawing-skia"]

[layers]
0 = ["geometry", "notebook-model"]
1 = ["drawing", "notebook-view"]
2 = ["notebook-app"]
3 = ["notebook-desktop", "xtask"]

[[heavy]]
kind = "graphics"
libraries = ["winit", "skia-*"]
crates = ["drawing-skia"]
"#;

pub const SMALL_PICTURE: &str = "# Architecture

### Layers

```
3  notebook-desktop  xtask
2  notebook-app
1  drawing           notebook-view
0  geometry          notebook-model

adapters, used only by layer 3 and by tests:
   drawing-skia

used only by tests and tools:
   notebook-test-support
```
";

pub const SMALL_PROTECTED_DATA_FOLDERS: &str =
    "# The protected data folders of the fixture.\norg.example. identifier\nnet.old.\n";

pub const ALLOW_HINT: &str = "\nTo allow a failure, add its first two fields and a reason to exceptions.txt: check | place | reason\n";

/// A workspace that keeps every rule of `SMALL_LAYERS`.
pub fn small_workspace(name: &str) -> Fixture {
    Fixture::new(name)
        .layers(SMALL_LAYERS)
        .file(
            "tools/protected-data-folders.txt",
            SMALL_PROTECTED_DATA_FOLDERS,
        )
        .member("geometry", &[])
        .member("notebook-model", &[])
        .member("drawing", &["geometry"])
        .member("notebook-view", &["notebook-model", "geometry"])
        .member("notebook-app", &["notebook-view", "drawing"])
        .member("drawing-skia", &["drawing", "winit"])
        .library("winit", &[])
        .member("notebook-test-support", &["notebook-app"])
        .member("notebook-desktop", &["notebook-app", "drawing-skia"])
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
    features: Vec<String>,
}

pub struct Fixture {
    root: PathBuf,
    packages: Vec<Package>,
    files: Vec<(String, String)>,
    git_tracked: Option<Vec<String>>,
    unmerged: Vec<String>,
    remote_branches: Vec<RemoteBranch>,
}

struct RemoteBranch {
    name: String,
    files: Vec<(String, String)>,
    merged: bool,
}

const FIXTURE_IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "fixture"),
    ("GIT_AUTHOR_EMAIL", "fixture@example.invalid"),
    ("GIT_COMMITTER_NAME", "fixture"),
    ("GIT_COMMITTER_EMAIL", "fixture@example.invalid"),
];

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
            git_tracked: None,
            unmerged: Vec::new(),
            remote_branches: Vec::new(),
        }
    }

    pub fn file(mut self, path: &str, text: &str) -> Self {
        self.files.push((path.to_owned(), text.to_owned()));
        self
    }

    /// Makes the workspace a git repository in which only these paths are tracked.
    pub fn tracked_by_git(mut self, paths: &[&str]) -> Self {
        self.git_tracked = Some(paths.iter().map(|&path| path.to_owned()).collect());
        self
    }

    /// Leaves a tracked path unmerged in git's index, at the three stages of a merge's conflict, as it is during a
    /// merge that stopped. Needs `tracked_by_git`.
    pub fn unmerged_in_git(mut self, path: &str) -> Self {
        self.unmerged.push(path.to_owned());
        self
    }

    /// Adds a remote-tracking branch, such as `origin/phase-4-sync`, of a commit that holds only these files and
    /// shares no history with the workspace's own commit. Needs `tracked_by_git`.
    pub fn remote_branch(self, name: &str, files: &[(&str, &str)]) -> Self {
        self.add_remote_branch(name, files, false)
    }

    /// Adds a remote-tracking branch as `remote_branch` does, and merges it into the workspace's own commit, whose
    /// files stay as they are.
    pub fn merged_remote_branch(self, name: &str, files: &[(&str, &str)]) -> Self {
        self.add_remote_branch(name, files, true)
    }

    fn add_remote_branch(mut self, name: &str, files: &[(&str, &str)], merged: bool) -> Self {
        self.remote_branches.push(RemoteBranch {
            name: name.to_owned(),
            files: files
                .iter()
                .map(|&(path, text)| (path.to_owned(), text.to_owned()))
                .collect(),
            merged,
        });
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

    /// Gives a package a feature that turns on nothing else, for a dependency named `package/feature` to turn on.
    pub fn feature(mut self, package: &str, feature: &str) -> Self {
        self.package_mut(package).features.push(feature.to_owned());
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
            features: Vec::new(),
        });
        self
    }

    pub fn check(&self, checks: &[&str]) -> CheckOutcome {
        self.check_with_environment(checks, &[])
    }

    pub fn check_with_environment(
        &self,
        checks: &[&str],
        environment: &[(&str, &str)],
    ) -> CheckOutcome {
        self.write();
        let output = in_folder_repository(&mut Command::new(env!("CARGO_BIN_EXE_xtask")))
            .arg("check")
            .args(checks)
            .current_dir(&self.root)
            .env("CARGO_TARGET_DIR", self.root.join("target"))
            .envs(environment.iter().copied())
            .output()
            .unwrap();
        CheckOutcome {
            succeeded: output.status.success(),
            output: String::from_utf8(output.stdout).unwrap()
                + &String::from_utf8(output.stderr).unwrap(),
        }
    }

    pub fn speed(&self, arguments: &[&str]) -> CheckOutcome {
        self.run_xtask("speed", arguments)
    }

    pub fn speed_budget(&self, arguments: &[&str]) -> CheckOutcome {
        self.run_xtask("speed-budget", arguments)
    }

    pub fn instruction_counts(&self, arguments: &[&str]) -> CheckOutcome {
        self.run_xtask("instruction-counts", arguments)
    }

    pub fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).unwrap()
    }

    fn run_xtask(&self, command: &str, arguments: &[&str]) -> CheckOutcome {
        self.write();
        let output = in_folder_repository(&mut Command::new(env!("CARGO_BIN_EXE_xtask")))
            .arg(command)
            .args(arguments)
            .current_dir(&self.root)
            .output()
            .unwrap();
        CheckOutcome {
            succeeded: output.status.success(),
            output: String::from_utf8(output.stdout).unwrap()
                + &String::from_utf8(output.stderr).unwrap(),
        }
    }

    /// Commits the workspace and tags that commit `base`, commits these files over it, and runs `cargo xtask
    /// tested-crates` with these arguments.
    pub fn tested_crates_after(
        &self,
        changed_files: &[(&str, &str)],
        arguments: &[&str],
    ) -> CheckOutcome {
        self.write();
        self.git_output(&["init", "--quiet"], None, "");
        self.commit_everything("base");
        self.git_output(&["tag", "base"], None, "");
        for (path, text) in changed_files {
            let path = self.root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        self.commit_everything("change");
        self.run_xtask("tested-crates", arguments)
    }

    fn commit_everything(&self, message: &str) {
        self.git_output(&["add", "--all"], None, "");
        self.git_output(
            &[
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--quiet",
                "--no-verify",
                "--allow-empty",
                "-m",
                message,
            ],
            None,
            "",
        );
    }

    pub fn touches_sync(&self, changed_paths: &str) -> CheckOutcome {
        self.write();
        let mut child = in_folder_repository(&mut Command::new(env!("CARGO_BIN_EXE_xtask")))
            .arg("touches-sync")
            .current_dir(&self.root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(changed_paths.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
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
        if let Some(tracked) = &self.git_tracked {
            self.run_git(&["init", "--quiet"]);
            self.run_git(
                &[
                    &["add", "--"][..],
                    &tracked.iter().map(String::as_str).collect::<Vec<_>>(),
                ]
                .concat(),
            );
            if !self.remote_branches.is_empty() {
                self.write_remote_branches();
            }
            for path in &self.unmerged {
                let blob = self.git_output(&["hash-object", "-w", "--", path], None, "");
                let stages = format!(
                    "0 {}\t{path}\n100644 {blob} 1\t{path}\n100644 {blob} 2\t{path}\n100644 {blob} 3\t{path}\n",
                    "0".repeat(40)
                );
                self.git_output(&["update-index", "--index-info"], None, &stages);
            }
        }
    }

    fn write_remote_branches(&self) {
        let workspace_tree = self.git_output(&["write-tree"], None, "");
        let commit = self.git_output(
            &["commit-tree", &workspace_tree, "-m", "workspace"],
            None,
            "",
        );
        self.run_git(&["update-ref", "HEAD", &commit]);
        let index = self.root.join(".git/fixture-branch-index");
        for branch in &self.remote_branches {
            if index.exists() {
                fs::remove_file(&index).unwrap();
            }
            for (path, text) in &branch.files {
                let blob = self.git_output(&["hash-object", "-w", "--stdin"], None, text);
                let entry = format!("100644,{blob},{path}");
                self.git_output(
                    &["update-index", "--add", "--cacheinfo", &entry],
                    Some(&index),
                    "",
                );
            }
            let tree = self.git_output(&["write-tree"], Some(&index), "");
            let commit = self.git_output(&["commit-tree", &tree, "-m", &branch.name], None, "");
            self.run_git(&[
                "update-ref",
                &format!("refs/remotes/{}", branch.name),
                &commit,
            ]);
            if branch.merged {
                let merge = self.git_output(
                    &[
                        "commit-tree",
                        &workspace_tree,
                        "-p",
                        "HEAD",
                        "-p",
                        &commit,
                        "-m",
                        "merge",
                    ],
                    None,
                    "",
                );
                self.run_git(&["update-ref", "HEAD", &merge]);
            }
        }
    }

    fn git_output(&self, arguments: &[&str], index: Option<&PathBuf>, input: &str) -> String {
        let mut command = Command::new("git");
        in_folder_repository(&mut command)
            .args(arguments)
            .current_dir(&self.root)
            .envs(FIXTURE_IDENTITY)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        if let Some(index) = index {
            command.env("GIT_INDEX_FILE", index);
        }
        let mut child = command.spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "git {arguments:?} failed");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn run_git(&self, arguments: &[&str]) {
        let status = in_folder_repository(&mut Command::new("git"))
            .args(arguments)
            .current_dir(&self.root)
            .status()
            .unwrap();
        assert!(status.success(), "git {arguments:?} failed");
    }

    fn write_package(&self, package: &Package) {
        let directory = self.package_directory(&package.name);
        fs::create_dir_all(directory.join("src")).unwrap();
        let mut names = String::new();
        for dependency in package.dependencies.iter().chain(&package.dev_dependencies) {
            writeln!(names, "use {} as _;", dependency.replace('-', "_")).unwrap();
        }
        fs::write(directory.join("src/lib.rs"), names).unwrap();
        let mut manifest = format!(
            "[package]\nname = \"{}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[dependencies]\n",
            package.name
        );
        self.write_dependencies(&mut manifest, &package.dependencies);
        manifest.push_str("\n[dev-dependencies]\n");
        self.write_dependencies(&mut manifest, &package.dev_dependencies);
        manifest.push_str("\n[features]\n");
        for feature in &package.features {
            writeln!(manifest, "{feature} = []").unwrap();
        }
        fs::write(directory.join("Cargo.toml"), manifest).unwrap();
    }

    fn write_dependencies(&self, manifest: &mut String, dependencies: &[String]) {
        for dependency in dependencies {
            let (name, features) = dependency
                .split_once('/')
                .map_or((dependency.as_str(), ""), |(name, feature)| (name, feature));
            let path = self.package_directory(name);
            let features = if features.is_empty() {
                String::new()
            } else {
                format!(", features = [\"{features}\"]")
            };
            writeln!(
                manifest,
                "{name} = {{ path = \"{}\"{features} }}",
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
