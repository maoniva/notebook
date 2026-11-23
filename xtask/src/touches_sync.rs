use std::io::Read as _;
use std::path::Path;
use std::process::ExitCode;

use crate::layers_file::Layers;

/// The crate the app sees sync through, which is not under `sync-engine` in `layers.toml` and whose changes the real
/// Worker's tests check all the same.
const SYNC_CONTRACT_CRATE: &str = "notebook-sync-contract";

/// The scripts and settings that run the real Worker's tests.
const REAL_WORKER_TEST_FILES: [&str; 2] = ["tools/sync-worker.sh", ".config/nextest.toml"];

const WORKER_FOLDER: &str = "services/sync/";

/// Reads the paths a push changes, one to a line, and says whether any is of the sync Worker, a crate of the sync
/// engine or the sync contract, or what runs the real Worker's tests: `yes: <the first such path>` or `no`.
pub fn run(root: &Path) -> ExitCode {
    let layers = match Layers::read(root) {
        Ok(layers) => layers,
        Err(error) => {
            eprintln!("touches-sync: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut changed_paths = String::new();
    if let Err(error) = std::io::stdin().read_to_string(&mut changed_paths) {
        eprintln!("touches-sync: cannot read the changed paths: {error}");
        return ExitCode::FAILURE;
    }
    let sync_crate_folders: Vec<String> = (layers.sync_engine.iter())
        .map(String::as_str)
        .chain([SYNC_CONTRACT_CRATE])
        .map(|crate_name| format!("crates/{crate_name}/"))
        .collect();
    let of_sync = |path: &&str| {
        path.starts_with(WORKER_FOLDER)
            || REAL_WORKER_TEST_FILES.contains(path)
            || (sync_crate_folders.iter()).any(|folder| path.starts_with(folder.as_str()))
    };
    match changed_paths.lines().map(str::trim).find(of_sync) {
        Some(path) => println!("yes: {path}"),
        None => println!("no"),
    }
    ExitCode::SUCCESS
}
