//! Tests of `cargo xtask check`, `cargo xtask speed` and `cargo xtask touches-sync`, each run on a small fixture
//! workspace, and of `tools/sync-library-key.py`, run on folders under `/var/tmp`.

mod comments;
mod database_queries;
mod every_check;
mod exceptions;
mod fixture;
mod heavy_libraries;
mod kit_crates;
mod layer_order;
mod layer_picture;
mod layers_file;
mod lint_markers;
mod platform_checks;
mod platforms;
mod protected_data_folder_guards;
mod protected_data_folders;
mod scroller_requests;
mod source_size;
mod speed;
mod speed_while_pulling;
mod sync_engine;
mod sync_library_key;
mod touches_sync;
mod unsafe_folders;
