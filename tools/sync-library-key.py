#!/usr/bin/env python3
"""Copies library keys from one Linux data folder to another, so two programs on Linux sync one library.

On Linux the host's key store keeps each library key in a file of its own, `library-keys/<library id>`, in the app's
data folder, and no key reaches another data folder by itself (`docs/design/sync.md`, "The host's key store"). Two
desktop programs on this machine, each started with its own data folder under `/var/tmp` (`XDG_DATA_HOME`), join one
library once one holds the other's key.

    tools/sync-library-key.py <from data folder> <to data folder> [--library <id>] [--store <folder>]

It copies every key of the store folder (`library-keys`, or `--store`, such as `test-library-keys`) of the first data
folder into the second, or only the key of `--library`. Each is kept as the key store keeps it: the folder the
user's alone (0700), the file too (0600), written to a new name and linked into place, so a key already there is
never overwritten. A key already there with the same bytes is left as it is; one with other bytes is refused, and
the tool exits with failure.

It refuses data folders outside `/var/tmp`, and any path through a folder of `com.avinoam.notebook` or
`com.avinoam.notebook2`, which belong to the old apps, or of `com.avinoam.notebook-rust`, this app's folder from before
its identifier changed: each holds the owner's real notes. It never prints a key.
"""

import argparse
import os
import sys
from pathlib import Path

SCRATCH_ROOT = Path("/var/tmp")
OTHER_APP_FOLDERS = ("com.avinoam.notebook", "com.avinoam.notebook2", "com.avinoam.notebook-rust")
FOLDER_MODE = 0o700
FILE_MODE = 0o600


class Refused(Exception):
    """A data folder, a store or a key the tool will not touch."""


def checked_data_folder(given: str) -> Path:
    """The data folder `given`, resolved, once it is under `/var/tmp` and not another app's."""
    refuse_other_app_folder(given, Path(given).absolute())
    resolved = Path(given).resolve()
    refuse_other_app_folder(given, resolved)
    if not resolved.is_relative_to(SCRATCH_ROOT) or resolved == SCRATCH_ROOT:
        raise Refused(f"{given} is not under {SCRATCH_ROOT}")
    return resolved


def refuse_other_app_folder(given: str, path: Path) -> None:
    """Refuses `given` when `path` passes through a folder of another app that holds the owner's real notes."""
    for part in path.parts:
        if part in OTHER_APP_FOLDERS:
            raise Refused(f"{given} is in {part}, which holds the owner's real notes")


def is_plain_file_name(name: str) -> bool:
    """Whether `name` is a name the key store keeps a secret under: not empty, not hidden, no folder in it."""
    return bool(name) and not name.startswith(".") and "/" not in name and "\0" not in name


def keys_to_copy(store_folder: Path, library: str | None) -> list[Path]:
    """The key files of `store_folder` to copy: every one, or only `library`'s."""
    if library is not None:
        if not is_plain_file_name(library):
            raise Refused(f"{library!r} is not a library id")
        key = store_folder / library
        if not key.is_file():
            raise Refused(f"{store_folder} holds no key of {library}")
        return [key]
    if not store_folder.is_dir():
        raise Refused(f"{store_folder} holds no keys")
    keys = sorted(
        entry for entry in store_folder.iterdir() if is_plain_file_name(entry.name) and entry.is_file()
    )
    if not keys:
        raise Refused(f"{store_folder} holds no keys")
    return keys


def make_user_only_folder(folder: Path) -> None:
    """Makes `folder` if it is missing, and makes it the user's alone."""
    folder.mkdir(mode=FOLDER_MODE, parents=True, exist_ok=True)
    os.chmod(folder, FOLDER_MODE)


def copy_key(key: Path, store_folder: Path) -> str:
    """Copies the key file `key` into `store_folder` without overwriting, and says what it did."""
    key_bytes = key.read_bytes()
    target = store_folder / key.name
    new_file = store_folder / f".{key.name}.{os.getpid()}.new"
    new_file.unlink(missing_ok=True)
    descriptor = os.open(new_file, os.O_WRONLY | os.O_CREAT | os.O_EXCL, FILE_MODE)
    try:
        with os.fdopen(descriptor, "wb") as written:
            written.write(key_bytes)
            written.flush()
            os.fsync(written.fileno())
        os.link(new_file, target)
        said = f"copied {key.name}"
    except FileExistsError:
        if target.read_bytes() != key_bytes:
            raise Refused(f"{target} holds another key of {key.name}, which is never overwritten") from None
        said = f"{key.name} is there already"
    finally:
        new_file.unlink(missing_ok=True)
    folder_descriptor = os.open(store_folder, os.O_RDONLY)
    try:
        os.fsync(folder_descriptor)
    finally:
        os.close(folder_descriptor)
    return said


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("from_data_folder", help="the data folder that holds the key")
    parser.add_argument("to_data_folder", help="the data folder to copy it to")
    parser.add_argument("--library", help="the library id whose key to copy; every key when not given")
    parser.add_argument("--store", default="library-keys", help="the store's folder (default: library-keys)")
    arguments = parser.parse_args()
    try:
        if not is_plain_file_name(arguments.store):
            raise Refused(f"{arguments.store!r} is not a store's folder")
        from_folder = checked_data_folder(arguments.from_data_folder)
        to_folder = checked_data_folder(arguments.to_data_folder)
        if from_folder == to_folder:
            raise Refused("the two data folders are one")
        keys = keys_to_copy(from_folder / arguments.store, arguments.library)
        to_store_folder = to_folder / arguments.store
        make_user_only_folder(to_store_folder)
        for key in keys:
            print(f"sync-library-key: {copy_key(key, to_store_folder)}")
    except Refused as refused:
        print(f"sync-library-key: refused: {refused}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
