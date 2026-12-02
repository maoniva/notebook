use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::checks::{Check, Violation, line_violation};
use crate::source_files::has_extension;
use crate::version_lists::{
    LIBRARY_CRATE_FOLDER, LIBRARY_FILE_SOURCE, NumberedLine, SAVED_FILES_FOLDER,
    SAVED_FILES_TESTS_FOLDER, SCHEMA_HASHES_SOURCE, UPGRADE_STEPS_FOLDER, folder_names,
    holds_library_crate, library_file_version, number_in_name, read_optional, schema_hashes,
    upgrade_steps,
};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "library-versions",
    rule: 20,
    summary: "the upgrade steps, their saved files and SCHEMA_HASHES cover each library file version once",
    limits: Some(
        "what each step's SQL builds and what a saved file holds, which the tests of notebook-store-sqlite check",
    ),
    reads_docs: false,
    run,
};

const RULE: u8 = 20;
const STEP_FILE_PREFIX: &str = "from_version_";
const STEP_FILE_SUFFIX: &str = ".sql";
const SAVED_FILE_PREFIX: &str = "version-";
const SAVED_FILE_SUFFIX: &str = ".sqlite";
const NEXT_VERSION: &str = "the branch that merges second takes the next version";

struct Versions {
    library_file_version: i64,
    version_line: usize,
    steps: Vec<NumberedLine>,
    first_step: i64,
}

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let root = workspace.root();
    let Some(source) = read_optional(root, LIBRARY_FILE_SOURCE)? else {
        if holds_library_crate(root) {
            return Err(format!(
                "{LIBRARY_FILE_SOURCE} is missing from a git repository that holds {LIBRARY_CRATE_FOLDER}; it \
                 declares LIBRARY_FILE_VERSION and UPGRADE_STEPS"
            ));
        }
        return Ok(Vec::new());
    };
    let (version_line, library_file_version) = library_file_version(&source)
        .ok_or_else(|| format!("{LIBRARY_FILE_SOURCE} declares no LIBRARY_FILE_VERSION"))?;
    let (_, steps) = upgrade_steps(&source)
        .ok_or_else(|| format!("{LIBRARY_FILE_SOURCE} declares no UPGRADE_STEPS"))?;
    let first_step = steps
        .iter()
        .map(|step| step.number)
        .min()
        .unwrap_or(library_file_version);
    let versions = Versions {
        library_file_version,
        version_line,
        steps,
        first_step,
    };
    let mut violations = step_violations(&versions);
    violations.extend(step_file_violations(root, &versions)?);
    violations.extend(saved_file_violations(root, &versions)?);
    violations.extend(schema_hash_violations(root, &versions)?);
    Ok(violations)
}

fn step_violations(versions: &Versions) -> Vec<Violation> {
    let mut violations = Vec::new();
    let mut seen = BTreeSet::new();
    for step in &versions.steps {
        let problem = if step.meaning
            != format!("{STEP_FILE_PREFIX}{}{STEP_FILE_SUFFIX}", step.number)
        {
            format!(
                "the upgrade step from version {} reads {}; each step reads the file of the version it upgrades from",
                step.number, step.meaning
            )
        } else if step.number >= versions.library_file_version {
            format!(
                "an upgrade step from version {}, which is not below LIBRARY_FILE_VERSION {}; raise \
                 LIBRARY_FILE_VERSION with the step",
                step.number, versions.library_file_version
            )
        } else if seen.contains(&step.number) {
            format!(
                "a second upgrade step from version {}; {NEXT_VERSION}",
                step.number
            )
        } else {
            seen.insert(step.number);
            continue;
        };
        seen.insert(step.number);
        violations.push(line_violation(
            RULE,
            LIBRARY_FILE_SOURCE,
            step.line,
            &problem,
        ));
    }
    for version in versions.first_step..versions.library_file_version {
        if !versions.steps.iter().any(|step| step.number == version) {
            let problem = format!(
                "LIBRARY_FILE_VERSION is {} and no upgrade step is from version {version}; the steps run from \
                 version {} to {} with no gap",
                versions.library_file_version,
                versions.first_step,
                versions.library_file_version - 1
            );
            violations.push(line_violation(
                RULE,
                LIBRARY_FILE_SOURCE,
                versions.version_line,
                &problem,
            ));
        }
    }
    violations
}

fn step_file_violations(root: &Path, versions: &Versions) -> Result<Vec<Violation>, String> {
    let mut violations = Vec::new();
    for (_, name) in numbered_files(
        root,
        UPGRADE_STEPS_FOLDER,
        STEP_FILE_PREFIX,
        STEP_FILE_SUFFIX,
    )? {
        if !versions.steps.iter().any(|step| step.meaning == name) {
            let path = format!("{UPGRADE_STEPS_FOLDER}/{name}");
            violations.push(file_violation(&path, "is not in UPGRADE_STEPS"));
        }
    }
    Ok(violations)
}

fn saved_file_violations(root: &Path, versions: &Versions) -> Result<Vec<Violation>, String> {
    let saved = numbered_files(
        root,
        SAVED_FILES_FOLDER,
        SAVED_FILE_PREFIX,
        SAVED_FILE_SUFFIX,
    )?;
    let tests = test_texts(root)?;
    let mut violations = Vec::new();
    let step_versions = versions.first_step..versions.library_file_version;
    for version in step_versions.clone() {
        if !saved.contains_key(&version) {
            let problem = format!(
                "has no {SAVED_FILE_PREFIX}{version}{SAVED_FILE_SUFFIX}, a saved file of the version the upgrade \
                 step from {version} upgrades"
            );
            violations.push(file_violation(SAVED_FILES_FOLDER, &problem));
        }
    }
    for (version, name) in &saved {
        let path = format!("{SAVED_FILES_FOLDER}/{name}");
        let folder_name = Path::new(SAVED_FILES_FOLDER)
            .file_name()
            .map_or_else(String::new, |folder| folder.to_string_lossy().into_owned());
        let included = format!("\"{folder_name}/{name}\"");
        if !step_versions.contains(version) {
            let problem =
                format!("is a saved file of version {version}, from which no upgrade step runs");
            violations.push(file_violation(&path, &problem));
        } else if !tests.iter().any(|text| text.contains(&included)) {
            violations.push(file_violation(
                &path,
                "is read by no test of notebook-store-sqlite; read it with include_bytes! in the test of the \
                 upgrades",
            ));
        }
    }
    Ok(violations)
}

fn schema_hash_violations(root: &Path, versions: &Versions) -> Result<Vec<Violation>, String> {
    let source = read_optional(root, SCHEMA_HASHES_SOURCE)?
        .ok_or_else(|| format!("{SCHEMA_HASHES_SOURCE} is missing; it holds SCHEMA_HASHES"))?;
    let (list_line, hashes) = schema_hashes(&source)
        .ok_or_else(|| format!("{SCHEMA_HASHES_SOURCE} declares no SCHEMA_HASHES"))?;
    let mut violations = Vec::new();
    let mut first_hashes: BTreeMap<i64, &str> = BTreeMap::new();
    for line in &hashes {
        let problem = if line.number > versions.library_file_version {
            format!(
                "SCHEMA_HASHES has a line for version {}, above LIBRARY_FILE_VERSION {}",
                line.number, versions.library_file_version
            )
        } else if let Some(first) = first_hashes.get(&line.number) {
            format!(
                "SCHEMA_HASHES has a second line for version {}, {} beside {first}; {NEXT_VERSION}",
                line.number, line.meaning
            )
        } else {
            first_hashes.insert(line.number, &line.meaning);
            continue;
        };
        violations.push(line_violation(
            RULE,
            SCHEMA_HASHES_SOURCE,
            line.line,
            &problem,
        ));
    }
    for version in 1..=versions.library_file_version {
        if !first_hashes.contains_key(&version) {
            let problem = format!(
                "SCHEMA_HASHES has no line for version {version}; it has one line for each version from 1 to {}",
                versions.library_file_version
            );
            violations.push(line_violation(
                RULE,
                SCHEMA_HASHES_SOURCE,
                list_line,
                &problem,
            ));
        }
    }
    Ok(violations)
}

fn file_violation(path: &str, problem: &str) -> Violation {
    Violation {
        place: path.to_owned(),
        message: format!("rule {RULE}: {path} {problem}"),
    }
}

fn numbered_files(
    root: &Path,
    folder: &str,
    prefix: &str,
    suffix: &str,
) -> Result<BTreeMap<i64, String>, String> {
    let mut files = BTreeMap::new();
    for name in folder_names(root, folder)? {
        if let Some(number) = number_in_name(&name, prefix, suffix) {
            files.insert(number, name);
        }
    }
    Ok(files)
}

fn test_texts(root: &Path) -> Result<Vec<String>, String> {
    let mut texts = Vec::new();
    for name in folder_names(root, SAVED_FILES_TESTS_FOLDER)? {
        if has_extension(&name, "rs") {
            let path = format!("{SAVED_FILES_TESTS_FOLDER}/{name}");
            texts.extend(read_optional(root, &path)?);
        }
    }
    Ok(texts)
}
