//! Puts the licences file beside the program: Skia's notice, which Skia's licence asks every program that holds Skia
//! to carry. The build fails when it cannot.

use std::path::PathBuf;

const LICENCES_FILE: &str = "LICENSES.txt";

fn main() -> Result<(), String> {
    println!("cargo::rerun-if-changed={LICENCES_FILE}");
    let out_folder = PathBuf::from(std::env::var_os("OUT_DIR").ok_or("cargo gave no OUT_DIR")?);
    let program_folder = out_folder.ancestors().nth(3).ok_or_else(|| {
        format!(
            "{} lies in no folder of a build profile",
            out_folder.display()
        )
    })?;
    std::fs::copy(LICENCES_FILE, program_folder.join(LICENCES_FILE))
        .map(|_| ())
        .map_err(|error| format!("{LICENCES_FILE} is not put beside the program: {error}"))
}
