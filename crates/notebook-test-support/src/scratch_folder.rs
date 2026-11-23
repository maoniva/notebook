use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};

const SCRATCH_ROOT: &str = "/var/tmp/notebook-rust";

const SWEPT_AFTER: Duration = Duration::from_hours(24);

static NEXT_FOLDER: AtomicU32 = AtomicU32::new(0);

static SWEPT_AREAS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A new, empty folder for one test's or one script's files, at `/var/tmp/notebook-rust/<area>/<process>-<n>`.
///
/// It is removed when dropped, unless the thread is panicking, as it is when a test fails: then it is kept and its
/// path printed. [`ScratchFolder::keep`] keeps it in any case. The first folder a process makes in an area sweeps
/// that area of folders more than a day old, which a run that was killed leaves. A folder of that name left by an
/// earlier process that had the same process id, such as a failed script's kept library, is passed over, not removed.
#[derive(Debug)]
pub struct ScratchFolder {
    path: PathBuf,
    kept: bool,
}

impl ScratchFolder {
    /// Makes a new folder in `area`, a path under `/var/tmp/notebook-rust/` such as `tests/notebook-app`.
    ///
    /// # Errors
    ///
    /// Returns why the folder cannot be made.
    pub fn new(area: &str) -> std::io::Result<Self> {
        let area_folder = Path::new(SCRATCH_ROOT).join(area);
        sweep_once(area, &area_folder);
        std::fs::create_dir_all(&area_folder)?;
        loop {
            let path = area_folder.join(format!(
                "{}-{}",
                std::process::id(),
                NEXT_FOLDER.fetch_add(1, Ordering::Relaxed)
            ));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path, kept: false }),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
    }

    /// The folder's path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Leaves the folder on disk, and gives its path.
    #[must_use]
    pub fn keep(mut self) -> PathBuf {
        self.kept = true;
        self.path.clone()
    }
}

impl Drop for ScratchFolder {
    fn drop(&mut self) {
        let path = self.path.display();
        if self.kept {
            return;
        }
        if std::thread::panicking() {
            eprintln!("the scratch folder is kept at {path}");
        } else if let Err(error) = std::fs::remove_dir_all(&self.path) {
            eprintln!("the scratch folder {path} cannot be removed: {error}");
        }
    }
}

fn sweep_once(area: &str, area_folder: &Path) {
    let first_in_area = SWEPT_AREAS.lock().is_ok_and(|mut swept| {
        let first = !swept.iter().any(|swept_area| swept_area == area);
        if first {
            swept.push(area.to_owned());
        }
        first
    });
    if first_in_area {
        sweep(area_folder);
    }
}

fn sweep(area_folder: &Path) {
    let Ok(entries) = std::fs::read_dir(area_folder) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > SWEPT_AFTER);
        if old && entry.path().is_dir() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}
