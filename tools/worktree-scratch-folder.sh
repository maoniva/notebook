# Sourced by a tool after it sets repository_root, its checkout's root: sets worktree_scratch_folder, the folder under
# which the tool writes what one run makes, /var/tmp/notebook-rust/worktrees/<name of the checkout's folder>, so that
# removing files in one worktree's folder never reaches another's. notebook-test-support's worktree_scratch_folder
# names the same folder for the tests and scripts.
worktree_scratch_folder=/var/tmp/notebook-rust/worktrees/$(basename "$repository_root")
