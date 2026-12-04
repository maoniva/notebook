use std::fs;
use std::path::Path;
use std::process::Command;

const NEWEST_WRITE_WHILE_FILES_GO: &str = "\
import importlib.util, os, sys
from pathlib import Path
spec = importlib.util.spec_from_file_location('trim_build_folders', sys.argv[1])
trim = importlib.util.module_from_spec(spec)
spec.loader.exec_module(trim)
folder = Path(sys.argv[2])
os.utime(folder, (1000, 1000))
walk = os.walk
def walk_while_files_go(path):
    for found_folder, subfolders, files in walk(path):
        for name in files:
            os.remove(os.path.join(found_folder, name))
        yield found_folder, subfolders, files
trim.os.walk = walk_while_files_go
print('written since 2000:', trim.newest_write(folder) > 2000)
";

#[test]
fn a_folder_whose_file_goes_while_it_is_examined_counts_as_just_written() {
    let folder = crate::scratch::test_folder("trim-build-folders-file-goes");
    let _gone = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("run")).expect("a scratch folder");
    fs::write(folder.join("run/frames.log"), "a frame").expect("a file");

    let output = Command::new("python3")
        .arg("-I")
        .arg("-c")
        .arg(NEWEST_WRITE_WHILE_FILES_GO)
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/trim-build-folders.py"))
        .arg(&folder)
        .output()
        .expect("python3 runs");

    assert_eq!(
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).into_owned()
        ),
        (true, "written since 2000: True\n".to_owned()),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}
