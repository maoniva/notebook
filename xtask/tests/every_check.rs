use crate::fixture::{SMALL_PICTURE, small_workspace};

#[test]
fn check_with_no_names_runs_every_check_in_order() {
    let outcome = small_workspace("every_check")
        .file("docs/architecture.md", SMALL_PICTURE)
        .check(&[]);

    assert_eq!(
        outcome.output,
        "layers-file: ok\nlayer-order: ok\nkit-crates: ok\nheavy-libraries: ok\ngraphite-switch: ok\npart-timing-switch: ok\n  not checked: a feature of a crate other than \
         notebook-desktop, interface-kit, host-shared, host-linux and notebook-app that is off by default and turns part timing on\nlayer-picture: ok\n\
         database-queries: ok\n  not checked: queries built from pieces at run time or written in a macro, and \
         under tools/ any table of the sync engine's but sync_library, sync_records and sync_held (docs/not-yet.md)\n\
         platform-checks: ok\n  not checked: platform checks made at run time other than \
         std::env::consts (docs/not-yet.md)\nunsafe: ok\nplatforms: ok\n  \
         not checked: linking a program, the targets x86_64-apple-darwin and aarch64-apple-ios-sim, the \
         programs, the tools and the test-only crates but the platform crates, Objective-C method names in \
         defined classes, which system versions have an API, and running (docs/research/apple-check-from-linux.md)\n\
         source-size: ok\nlint-markers: ok\n  not checked: the lints tables of each Cargo.toml \
         (docs/not-yet.md)\ncomments: ok\nscroller-requests: ok\nsync-engine: ok\n\
         conflict-markers: ok\n  not checked: a line of seven equals signs in a Markdown file right under a line \
         of text, where it underlines a heading, and in a git repository the files git does not track\n\
         task-rows: ok\n  not checked: tasks named outside tables, and the Task column of the table of what each \
         task leaves on disk\n\
         queued-builds: ok\n  not checked: a cargo command inside a quoted string, such as one given to sh -c or \
         ssh, and tools that are not shell scripts\nprogram-main: ok\n\
         app-identifiers: ok\n  not checked: names put together at run time or by a macro from pieces\n\
         tuple-parameters: ok\n  not checked: closures, a tuple behind a type alias, such as type Pair = (f32, f32), and functions \
         inside a macro's body\n\
         library-versions: ok\n  not checked: what each step's SQL builds and what a saved file holds, which the \
         tests of notebook-store-sqlite check\n\
         shared-numbers: ok\n  not checked: branches other than origin/main, origin/phase-* and origin/spec-*, commits \
         not fetched since the last fetch, a rule's text in docs/architecture.md, which is compared through its \
         checks' names, and the sync Worker's migration tags (docs/not-yet.md)\n\
         protected-data-folders: ok\n  not checked: a folder's name built from pieces at run time, a name of the \
         app identifier's start written with no / beside it (an argument to Path::join), a # inside a string of a \
         shell or Python file, which is taken for a comment, whether a script passes each path it handles to the \
         guard, and scripts outside tools/ or not ending in .sh or .py\n\
         glossary-names: ok\n  not checked: names a macro puts together from pieces, words in comments, string literals and Markdown, and a function giving a TextOffset unless it is named exactly offset or offsets (docs/not-yet.md)\n\
         drawn-expectations: ok\n  not checked: a \
         record of what the app drew whose accessor on NotebookApp has no \"drawn\" in its name, other than \
         block_text_offset\n\
         sync-exports: ok\n  not checked: public methods, fields and variants, which are not exported by name, what a pub use of a glob or a pub mod exports, a name a glob import or a macro's body reaches, and the crate named through another name (docs/not-yet.md)\n\
         named-dependencies: ok\n  not checked: a crate named by any identifier of its name, such as a local variable, a name under tests/ for an entry of [dependencies], and a crate renamed in Cargo.toml or given another library name (docs/not-yet.md)\n\
         not-yet-rows: ok\n  not checked: a reason that puts something off in words other than until, for now, \
         later, yet, waits on and put off (docs/not-yet.md)\n\
         handle-escapes: ok\n  not checked: a handle whose type is inferred or behind a type alias or a renamed \
         import, a handle inside a type of the crate's own held in a holder, a holder in a return type, and code \
         inside a macro's body other than thread_local! (docs/not-yet.md)\n\
         blocking-work: ok\n  not checked: calls written inside a macro's arguments, the file system reached \
         through a method of Path or PathBuf, and the file system or the network reached through another library \
         (docs/not-yet.md)\n\
         no-settings: ok\nhost-platform-readers: ok\n  not checked: a pattern that names every field of HostAbilities, the platform told from settings_platform or from \
         a whole HostAbilities compared with another or printed, and an adaptive component or a call of VersionChoice::picked_on used to tell it \
         (docs/not-yet.md)\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_check_name_that_does_not_exist_fails_listing_the_checks() {
    let outcome = small_workspace("unknown_check").check(&["layering"]);

    assert_eq!(
        outcome.output,
        "there is no check named layering; the checks are layers-file, layer-order, kit-crates, \
         heavy-libraries, graphite-switch, part-timing-switch, layer-picture, database-queries, platform-checks, unsafe, platforms, \
         source-size, lint-markers, comments, scroller-requests, sync-engine, conflict-markers, task-rows, \
         queued-builds, program-main, app-identifiers, tuple-parameters, library-versions, \
         shared-numbers, protected-data-folders, glossary-names, drawn-expectations, sync-exports, named-dependencies, \
         not-yet-rows, handle-escapes, blocking-work, no-settings, host-platform-readers\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn check_docs_runs_only_the_checks_that_read_docs() {
    let outcome = small_workspace("docs_checks")
        .file("docs/architecture.md", SMALL_PICTURE)
        .check(&["--docs"]);

    assert_eq!(
        outcome.output,
        "layer-picture: ok\nconflict-markers: ok\n  not checked: a line of seven equals signs in a Markdown file \
         right under a line of text, where it underlines a heading, and in a git repository the files git does not \
         track\ntask-rows: ok\n  not checked: tasks named outside tables, and the Task column of the table of \
         what each task leaves on disk\n\
         shared-numbers: ok\n  not checked: branches other than origin/main, origin/phase-* and origin/spec-*, commits \
         not fetched since the last fetch, a rule's text in docs/architecture.md, which is compared through its \
         checks' names, and the sync Worker's migration tags (docs/not-yet.md)\n\
         glossary-names: ok\n  not checked: names a macro puts together from pieces, words in comments, string literals and Markdown, and a function giving a TextOffset unless it is named exactly offset or offsets (docs/not-yet.md)\n\
         not-yet-rows: ok\n  not checked: a reason that puts something off in words other than until, for now, \
         later, yet, waits on and put off (docs/not-yet.md)\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn check_docs_with_check_names_fails() {
    let outcome = small_workspace("docs_and_names").check(&["--docs", "layer-order"]);

    assert_eq!(
        outcome.output,
        "cargo xtask check takes either --docs or the names of checks, not both\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn check_quick_runs_every_check_but_platforms_in_order() {
    let workspace = small_workspace("quick_checks").file("docs/architecture.md", SMALL_PICTURE);
    let every = workspace.check(&[]);
    let quick = workspace.check(&["--quick"]);

    let platforms = "platforms: ok\n  not checked: linking a program, the targets x86_64-apple-darwin and \
                     aarch64-apple-ios-sim, the programs, the tools and the test-only crates but the platform \
                     crates, Objective-C method names in defined classes, which system versions have an API, and \
                     running (docs/research/apple-check-from-linux.md)\n";
    assert!(every.output.contains(platforms), "{}", every.output);
    assert_eq!(quick.output, every.output.replace(platforms, ""));
    assert!(quick.succeeded);
}

#[test]
fn check_quick_with_check_names_fails() {
    let outcome = small_workspace("quick_and_names").check(&["--quick", "layer-order"]);

    assert_eq!(
        outcome.output,
        "cargo xtask check takes either --quick or the names of checks, not both\n"
    );
    assert!(!outcome.succeeded);
}
