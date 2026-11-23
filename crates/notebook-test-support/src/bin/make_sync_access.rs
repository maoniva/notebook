//! Starts a scratch library on a sync server and writes an access file for each of its devices:
//! `make-sync-access <server address> <folder under /var/tmp> <devices>`, such as
//! `make-sync-access http://127.0.0.1:8787 /var/tmp/notebook-rust/sync-access 2`. Each program is then started with
//! `NOTEBOOK_SYNC_SERVER` and `NOTEBOOK_SYNC_ACCESS` naming one of the files, which it prints.

use std::path::Path;
use std::process::ExitCode;

use notebook_test_support::make_sync_access;

const USAGE: &str = "usage: make-sync-access <server address> <folder under /var/tmp> <devices>";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [address, folder, devices] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let Ok(devices) = devices.parse::<u8>() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match make_sync_access(address, Path::new(folder), devices) {
        Ok(files) => {
            for file in files {
                println!("{}", file.display());
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("make-sync-access: {message}");
            ExitCode::FAILURE
        }
    }
}
