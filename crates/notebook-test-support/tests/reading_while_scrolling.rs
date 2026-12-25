use std::cell::RefCell;
use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;

use host_test::TestHost;
use notebook_model::BlockId;
use notebook_test_support::{ScriptHost, run_script_on};

use crate::other_hosts::{ChangedFrames, LayerCheckSwitch, WatchedHost};

const SCROLL_UP_TO_THE_START: &str = "library small
host linux desktop
app area 480 by 360
launched at 2026-09-21 14:13:20

refresh
repeat until no frame, scroll 100 pixels up, refresh, expect no drift
expect viewport offset 0
";

fn loaded_at_each_frame(text: &str) -> Vec<Vec<BlockId>> {
    let loaded = Rc::new(RefCell::new(Vec::new()));
    let result = run_script_on(
        Path::new("reading.script"),
        text,
        &mut |app, state, _, _| {
            let host: Box<dyn ScriptHost> = Box::new(WatchedHost {
                host: TestHost::new(app, state),
                steps: Rc::default(),
                loaded_at_each_frame: Rc::clone(&loaded),
                finish_failure: None,
                drawn_image: None,
                planted_frame: None,
                frame_change: None,
                changed_frames: ChangedFrames::default(),
                layer_checks: LayerCheckSwitch::Off,
            });
            Ok(Some(host))
        },
    );
    assert_eq!(result.map_err(|failure| failure.to_string()), Ok(None));
    loaded.take()
}

#[test]
fn scrolling_from_the_end_to_the_start_reads_each_block_once() {
    let frames = loaded_at_each_frame(SCROLL_UP_TO_THE_START);

    let mut read: HashSet<BlockId> = HashSet::new();
    let mut let_go: HashSet<BlockId> = HashSet::new();
    let mut read_again = Vec::new();
    let mut loaded_before: HashSet<BlockId> = HashSet::new();
    for loaded in &frames {
        let loaded: HashSet<BlockId> = loaded.iter().copied().collect();
        for block in loaded.difference(&loaded_before) {
            if let_go.contains(block) {
                read_again.push(*block);
            }
            read.insert(*block);
        }
        let_go.extend(loaded_before.difference(&loaded));
        loaded_before = loaded;
    }

    assert_eq!(read.len(), 36);
    assert_eq!(read_again, []);
    assert!(!let_go.is_empty());
}
