//! Tests of `cargo xtask check`, `cargo xtask speed` and `cargo xtask touches-sync`, each run on a small fixture
//! workspace, and of `tools/sync-library-key.py`, `tools/warm-worktree.sh`, `tools/precheck.sh`, `.githooks/pre-push`,
//! `tools/check-finding-commits.py`, `tools/verify.sh`,
//! `tools/merge-needs-verified-head.py` and `.githooks/commit-msg`, run on folders under `/var/tmp`.

mod app_identifiers;
mod blocking_work;
mod comments;
mod commit_message;
mod conflict_markers;
mod database_queries;
mod drawn_expectations;
mod every_check;
mod exceptions;
mod finding_commits;
mod fixture;
mod git_environment;
mod glossary_names;
mod graphite_switch;
mod handle_escapes;
mod heavy_libraries;
mod kit_crates;
mod layer_order;
mod layer_picture;
mod layers_file;
mod library_versions;
mod lint_markers;
mod named_dependencies;
mod not_yet_rows;
mod part_timing_switch;
mod platform_checks;
mod platforms;
mod pre_push;
mod precheck;
mod program_main;
mod protected_data_folder_guards;
mod protected_data_folders;
mod queued_builds;
mod scratch;
mod scroller_requests;
mod shared_numbers;
mod source_size;
mod speed;
mod speed_budget;
mod speed_first_use;
mod speed_typing;
mod speed_while_pulling;
mod sync_engine;
mod sync_exports;
mod sync_library_key;
mod task_rows;
mod touches_sync;
mod trim_build_folders;
mod tuple_parameters;
mod unsafe_folders;
mod verified_heads;
mod warm_worktree;
