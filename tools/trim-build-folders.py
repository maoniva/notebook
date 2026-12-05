#!/usr/bin/env python3
"""Trims the build folders (`target`) of this repository's checkouts on Linux.

Cargo keeps every build of a crate it ever made, one for each set of settings and dependencies, so a `target` grows
without end. For the primary checkout and every worktree `git worktree list` names, across the profile folders
of `target` (each folder that holds `.fingerprint`, such as `target/debug` or `target/aarch64-apple-ios/release`),
this keeps:

- the latest build of each of the checkout's own crates for each set of settings (profile, features, target), and
  every build those reach through their dependencies, from cargo's fingerprints, in any profile folder of the same
  `target`: a build for another target, such as `target/aarch64-apple-ios/debug`, reaches the build scripts and
  procedural macros it ran from `target/debug` or `target/release`;
- every build written in the last few days (`--days`, 3).

It removes every other build, and each incremental compilation folder rustc has not written for as many days. A
removed build that was still in use is compiled again once.

It removes the whole `target` of a folder under the T3 worktrees folder that is no longer a worktree, and each
worktree's scratch folder, `/var/tmp/notebook-rust/worktrees/<name>`, whose name is no worktree's and in which nothing
was written for as many days as builds are kept.

It leaves a `target` alone while a build holds one of cargo's locks in it, holds those locks while it removes, so a
build waits for it, and touches nothing outside `target` folders and those scratch folders. With `--dry-run` it only reports what it would
remove, and lets go of the locks as soon as it has seen them free, so that it holds up no build. The space it reports
is that of the files removed; blocks a reflink copy shares with another `target` stay in use there.
"""

import argparse
import fcntl
import json
import os
import re
import shutil
import subprocess
import sys
import time
from contextlib import ExitStack
from dataclasses import dataclass, field
from pathlib import Path

CARGO_LOCK_NAMES = (".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock")
FINGERPRINT_FOLDER_NAME = re.compile(r"^(?P<name>.+)-(?P<hash>[0-9a-f]{16})$")
OUTPUT_HASH = re.compile(r"-([0-9a-f]{16})(?:\.|$)")
FINGERPRINT_VALUE = re.compile(r"^[0-9a-f]{16}$")
PACKAGE_NAME = re.compile(r'^name\s*=\s*"([^"]+)"', re.MULTILINE)
SECONDS_IN_A_DAY = 24 * 60 * 60
T3_WORKTREES_FOLDER = Path.home() / ".t3" / "worktrees" / "notebook-rust"
WORKTREE_SCRATCH_FOLDERS = Path("/var/tmp/notebook-rust/worktrees")


@dataclass
class CrateBuild:
    crate_name: str
    fingerprint_folder: Path
    output_paths: list[Path]
    fingerprint_values: set[str]
    dependency_values: set[str]
    settings: tuple
    last_written: float


@dataclass
class TrimReport:
    removed_paths: int = 0
    removed_bytes: int = 0
    skipped_targets: list[str] = field(default_factory=list)


def main() -> int:
    arguments = parse_arguments()
    repository_root = arguments.repository or Path(__file__).resolve().parent.parent
    primary_checkout = find_primary_checkout(repository_root)
    worktrees = list_worktrees(primary_checkout)
    oldest_kept = time.time() - arguments.days * SECONDS_IN_A_DAY
    report = TrimReport()
    checkouts = [primary_checkout, *[worktree for worktree in worktrees if worktree != primary_checkout]]
    if arguments.checkout:
        chosen = {checkout.resolve() for checkout in arguments.checkout}
        checkouts = [checkout for checkout in checkouts if checkout.resolve() in chosen]
    for checkout in checkouts:
        trim_target(checkout, oldest_kept, arguments.dry_run, report)
    if not arguments.checkout:
        for orphan_target in find_orphan_targets(worktrees):
            remove_orphan_target(orphan_target, arguments.dry_run, report)
        for scratch_folder in find_orphan_scratch_folders(worktrees, oldest_kept):
            remove_orphan_scratch_folder(scratch_folder, arguments.dry_run, report)
    verb = "would remove" if arguments.dry_run else "removed"
    print(f"{verb} {format_size(report.removed_bytes)} of files in {report.removed_paths} paths")
    for skipped in report.skipped_targets:
        print(f"skipped {skipped}: a build holds its lock")
    return 0


def parse_arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Trims the build folders of this repository's checkouts.")
    parser.add_argument("--dry-run", action="store_true", help="report what would be removed, remove nothing")
    parser.add_argument("--days", type=float, default=3, help="keep every build written in this many days (3)")
    parser.add_argument("--checkout", type=Path, action="append", help="trim only this checkout's target (repeatable)")
    parser.add_argument("--repository", type=Path, help="a checkout of the repository (the one holding this file)")
    return parser.parse_args()


def find_primary_checkout(repository_root: Path) -> Path:
    common_folder = git_output(repository_root, "rev-parse", "--path-format=absolute", "--git-common-dir")
    return Path(common_folder).parent


def list_worktrees(primary_checkout: Path) -> list[Path]:
    porcelain = git_output(primary_checkout, "worktree", "list", "--porcelain")
    return [Path(line.removeprefix("worktree ")) for line in porcelain.splitlines() if line.startswith("worktree ")]


def environment_of_folder_repository() -> dict[str, str]:
    """This process's environment without the variables that point git at one repository, which git hands a hook,
    so that git finds the repository of the folder it runs in."""
    local = subprocess.run(["git", "rev-parse", "--local-env-vars"], check=True, capture_output=True, text=True)
    return {name: value for name, value in os.environ.items() if name not in local.stdout.split()}


def git_output(folder: Path, *arguments: str) -> str:
    return subprocess.run(
        ["git", "-C", str(folder), *arguments],
        check=True,
        capture_output=True,
        text=True,
        env=environment_of_folder_repository(),
    ).stdout.strip()


def find_orphan_targets(worktrees: list[Path]) -> list[Path]:
    if not T3_WORKTREES_FOLDER.is_dir():
        return []
    worktree_set = {worktree.resolve() for worktree in worktrees}
    return [
        folder / "target"
        for folder in sorted(T3_WORKTREES_FOLDER.iterdir())
        if folder.is_dir()
        and not folder.is_symlink()
        and folder.resolve() not in worktree_set
        and (folder / "target").is_dir()
        and not (folder / "target").is_symlink()
    ]


def trim_target(checkout: Path, oldest_kept: float, dry_run: bool, report: TrimReport) -> None:
    target = checkout / "target"
    if not target.is_dir() or target.is_symlink():
        return
    removed_before = report.removed_bytes
    own_crate_names = read_package_names(checkout)
    with ExitStack() as locks:
        if not hold_cargo_locks(target, locks):
            report.skipped_targets.append(str(target))
            return
        if dry_run:
            locks.close()
        profile_folders = find_profile_folders(target)
        for path in unreached_crate_builds(profile_folders, own_crate_names, oldest_kept):
            remove_path(path, dry_run, report)
        for profile_folder in profile_folders:
            for path in unused_incremental_folders(profile_folder, oldest_kept):
                remove_path(path, dry_run, report)
    verb = "would remove" if dry_run else "removed"
    print(f"{target}: {verb} {format_size(report.removed_bytes - removed_before)} of files")


def read_package_names(checkout: Path) -> set[str]:
    names = set()
    for folder, subfolders, files in os.walk(checkout):
        subfolders[:] = [name for name in subfolders if name not in ("target", ".git")]
        if "Cargo.toml" in files:
            found = PACKAGE_NAME.search((Path(folder) / "Cargo.toml").read_text())
            if found:
                names.add(found[1])
    return names


def find_orphan_scratch_folders(worktrees: list[Path], oldest_kept: float) -> list[Path]:
    if not WORKTREE_SCRATCH_FOLDERS.is_dir():
        return []
    worktree_names = {worktree.name for worktree in worktrees}
    return [
        folder
        for folder in sorted(WORKTREE_SCRATCH_FOLDERS.iterdir())
        if folder.is_dir()
        and not folder.is_symlink()
        and folder.name not in worktree_names
        and newest_write(folder) < oldest_kept
    ]


def remove_orphan_scratch_folder(folder: Path, dry_run: bool, report: TrimReport) -> None:
    print(f"{'would remove' if dry_run else 'removing'} {folder}, the scratch folder of no worktree")
    report.removed_paths += 1
    report.removed_bytes += disk_usage(folder)
    if not dry_run:
        shutil.rmtree(folder, ignore_errors=True)


def remove_orphan_target(target: Path, dry_run: bool, report: TrimReport) -> None:
    with ExitStack() as locks:
        if not hold_cargo_locks(target, locks):
            report.skipped_targets.append(str(target))
            return
        if dry_run:
            locks.close()
        print(f"{'would remove' if dry_run else 'removing'} {target}, whose folder is no longer a worktree")
        remove_path(target, dry_run, report)


def hold_cargo_locks(target: Path, locks: ExitStack) -> bool:
    for lock_path in sorted(path for name in CARGO_LOCK_NAMES for path in target.rglob(name)):
        lock_file = locks.enter_context(open(lock_path, "rb"))
        try:
            fcntl.flock(lock_file, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return False
    return True


WARMING_SUFFIX = ".warming"

def find_profile_folders(target: Path) -> list[Path]:
    return sorted(
        fingerprints.parent
        for fingerprints in target.glob("**/.fingerprint")
        if fingerprints.is_dir() and not fingerprints.parent.name.endswith(WARMING_SUFFIX)
    )


def unreached_crate_builds(profile_folders: list[Path], own_crate_names: set[str], oldest_kept: float) -> list[Path]:
    builds = [build for profile_folder in profile_folders for build in read_crate_builds(profile_folder)]
    kept = [build for build in builds if build.last_written >= oldest_kept]
    latest_own_builds: dict[tuple, CrateBuild] = {}
    for build in builds:
        if build.crate_name in own_crate_names:
            latest = latest_own_builds.get(build.settings)
            if latest is None or build.last_written > latest.last_written:
                latest_own_builds[build.settings] = build
    kept.extend(latest_own_builds.values())
    reached = reach_dependencies(builds, kept)
    removable: list[Path] = []
    for build in builds:
        if id(build) not in reached:
            removable.extend([build.fingerprint_folder, *build.output_paths])
    return removable


def reach_dependencies(builds: list[CrateBuild], starts: list[CrateBuild]) -> set[int]:
    builds_by_value: dict[str, list[CrateBuild]] = {}
    for build in builds:
        for value in build.fingerprint_values:
            builds_by_value.setdefault(value, []).append(build)
    reached = {id(build) for build in starts}
    waiting = list(starts)
    while waiting:
        for value in waiting.pop().dependency_values:
            for dependency in builds_by_value.get(value, []):
                if id(dependency) not in reached:
                    reached.add(id(dependency))
                    waiting.append(dependency)
    return reached


def read_crate_builds(profile_folder: Path) -> list[CrateBuild]:
    outputs_by_hash = index_outputs_by_hash(profile_folder)
    builds = []
    for fingerprint_folder in (profile_folder / ".fingerprint").iterdir():
        folder_name = FINGERPRINT_FOLDER_NAME.match(fingerprint_folder.name)
        fingerprint = read_fingerprint(fingerprint_folder) if folder_name else None
        if folder_name is None or fingerprint is None:
            continue
        fingerprint_values, dependency_values, settings = fingerprint
        output_paths = outputs_by_hash.get(folder_name["hash"], [])
        last_written = max(newest_write(path) for path in [fingerprint_folder, *output_paths])
        builds.append(
            CrateBuild(
                folder_name["name"],
                fingerprint_folder,
                output_paths,
                fingerprint_values,
                dependency_values,
                (folder_name["name"], settings),
                last_written,
            )
        )
    return builds


def index_outputs_by_hash(profile_folder: Path) -> dict[str, list[Path]]:
    outputs: dict[str, list[Path]] = {}
    for output_folder_name in ("deps", "build", "examples"):
        output_folder = profile_folder / output_folder_name
        if not output_folder.is_dir():
            continue
        for path in output_folder.iterdir():
            found = OUTPUT_HASH.search(path.name)
            if found:
                outputs.setdefault(found[1], []).append(path)
    return outputs


def read_fingerprint(fingerprint_folder: Path) -> tuple[set[str], set[str], tuple] | None:
    fingerprint_values: set[str] = set()
    dependency_values: set[str] = set()
    settings = []
    try:
        for path in sorted(fingerprint_folder.iterdir()):
            if path.suffix == ".json":
                fingerprint = json.loads(path.read_text())
                dependency_values.update(
                    dependency[3].to_bytes(8, "little").hex() for dependency in fingerprint.get("deps", [])
                )
                settings.append(read_build_settings(path.name, fingerprint))
            elif not path.name.startswith("dep-") and path.suffix != ".timestamp":
                value = path.read_bytes().strip()
                if FINGERPRINT_VALUE.match(value.decode("ascii", errors="replace")):
                    fingerprint_values.add(value.decode("ascii"))
    except (OSError, ValueError, IndexError, TypeError):
        return None
    if not settings:
        return None
    return fingerprint_values, dependency_values, tuple(settings)


def read_build_settings(file_name: str, fingerprint: dict) -> tuple:
    return (
        file_name,
        fingerprint.get("rustc"),
        fingerprint.get("target"),
        fingerprint.get("profile"),
        fingerprint.get("path"),
        fingerprint.get("features"),
        fingerprint.get("config"),
        fingerprint.get("compile_kind"),
    )


def unused_incremental_folders(profile_folder: Path, oldest_kept: float) -> list[Path]:
    incremental = profile_folder / "incremental"
    if not incremental.is_dir():
        return []
    return [folder for folder in incremental.iterdir() if folder.is_dir() and newest_write(folder) < oldest_kept]


def newest_write(path: Path) -> float:
    try:
        newest = path.lstat().st_mtime
        if path.is_dir() and not path.is_symlink():
            for folder, _, files in os.walk(path):
                for name in files:
                    newest = max(newest, (Path(folder) / name).lstat().st_mtime)
    except OSError:
        return time.time()
    return newest


def remove_path(path: Path, dry_run: bool, report: TrimReport) -> None:
    if "target" not in path.relative_to(path.anchor).parts:
        raise RuntimeError(f"refusing to remove {path}, which is outside a target folder")
    report.removed_paths += 1
    report.removed_bytes += disk_usage(path)
    if dry_run:
        return
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path)
    else:
        path.unlink(missing_ok=True)


def disk_usage(path: Path) -> int:
    if not path.is_dir() or path.is_symlink():
        return path.lstat().st_blocks * 512
    total = 0
    for folder, _, files in os.walk(path):
        total += sum((Path(folder) / name).lstat().st_blocks * 512 for name in files)
    return total


def format_size(size: int) -> str:
    return f"{size / 1024**3:.1f} GB"


if __name__ == "__main__":
    sys.exit(main())
