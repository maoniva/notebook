use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use host_contract::HostState;
use notebook_app::NotebookApp;
use notebook_test_support::ScriptHost;

use super::DrivenHost;

/// The script a driven window runs: its file, the folder its frames, frame log and report go to, and where a step
/// the window cannot take as the platform would is described, after which the script does not count.
pub struct DrivenScript<'a> {
    pub script: &'a Path,
    pub output_folder: &'a Path,
    pub step_not_taken: Rc<RefCell<Option<String>>>,
    pub stored_images_skipped: Rc<Cell<usize>>,
}

/// Opens the platform's host's driven window for the scene's `state` as a script host, for `driven`.
pub fn open_driven_host(
    app: NotebookApp,
    state: &HostState,
    driven: &DrivenScript<'_>,
) -> Result<Box<dyn ScriptHost>, String> {
    let mut host = DrivenHost::open(app, state, driven.script, driven.output_folder)?;
    host.step_not_taken = Rc::clone(&driven.step_not_taken);
    host.stored_images_skipped = Rc::clone(&driven.stored_images_skipped);
    Ok(Box::new(host))
}
