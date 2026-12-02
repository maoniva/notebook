#!/usr/bin/env python3
"""Copies library keys from one Linux data home to another, so two programs on Linux sync one library.

On Linux the host's key store keeps each library key in a file of its own, `library-keys/<library id>`, in the app's
data folder, and no key reaches another data folder by itself (`docs/design/sync.md`, "The host's key store"). Two
desktop programs on this machine, each started with a data home of its own under `/var/tmp` (`XDG_DATA_HOME`), join
one library once one holds the other's key.

    tools/sync-library-key.py <from data home> <to data home> [--library <id>] [--store <folder>]

Each data home is the `XDG_DATA_HOME` a program ran with. The app's data folder is the one folder of the first that
holds the store folder (`library-keys`, or `--store`, such as `test-library-keys`), and the keys go to the folder of
the same name in the second: every key, or only the key of `--library`. Each is kept as the key store keeps it: the
folder the user's alone (0700), the file too (0600), written to a new name and linked into place, so a key already
there is never overwritten. A key already there with the same bytes is left as it is; one with other bytes is
refused, and the tool exits with failure.

It refuses data homes outside `/var/tmp` and any that lies in a protected data folder, by its text or through
links (`protected_data_folders.py`), and a data folder, store or key that a link leads out of its data home. It never
prints a key.
"""

import argparse
import os
import sys
from pathlib import Path

from protected_data_folders import InProtectedDataFolder, refuse_protected_data_folder

SCRATCH_ROOT = Path("/var/tmp")
FOLDER_MODE = 0o700
FILE_MODE = 0o600


class Refused(Exception):
    """A data folder, a store or a key the tool will not touch."""


def checked_data_home(given: str) -> Path:
    """The data home `given`, resolved, once it is under `/var/tmp` and lies in no protected data folder."""
    try:
        resolved = refuse_protected_data_folder(given)
    except InProtectedDataFolder as refused:
        raise Refused(str(refused)) from None
    if not resolved.is_relative_to(SCRATCH_ROOT) or resolved == SCRATCH_ROOT:
        raise Refused(f"{given} is not under {SCRATCH_ROOT}")
    return resolved


def inside_data_home(path: Path, data_home: Path) -> Path:
    """`path` with its links followed, once it stays inside `data_home`, which is resolved and checked already; a link
    that leads it out, as into a protected data folder, is refused."""
    resolved = path.resolve()
    if not resolved.is_relative_to(data_home) or resolved == data_home:
        raise Refused(f"{path} leads out of {data_home}, its data home")
    return resolved


def app_data_folder_name(data_home: Path, store: str) -> str:
    """The name of the one folder of `data_home` that holds the store folder `store`."""
    names = []
    if data_home.is_dir():
        names = sorted(entry.name for entry in data_home.iterdir() if (entry / store).is_dir())
    if len(names) != 1:
        raise Refused(f"{data_home} holds no single data folder with {store} in it, but {len(names)}")
    return names[0]


def is_plain_file_name(name: str) -> bool:
    """Whether `name` is a name the key store keeps a secret under: not empty, not hidden, no folder in it."""
    return bool(name) and not name.startswith(".") and "/" not in name and "\0" not in name


def keys_to_copy(store_folder: Path, library: str | None, data_home: Path) -> list[Path]:
    """The key files of `store_folder` to copy, every one or only `library`'s, each inside `data_home`."""
    if library is not None:
        if not is_plain_file_name(library):
            raise Refused(f"{library!r} is not a library id")
        key = store_folder / library
        if not key.is_file():
            raise Refused(f"{store_folder} holds no key of {library}")
        inside_data_home(key, data_home)
        return [key]
    if not store_folder.is_dir():
        raise Refused(f"{store_folder} holds no keys")
    keys = sorted(
        entry for entry in store_folder.iterdir() if is_plain_file_name(entry.name) and entry.is_file()
    )
    if not keys:
        raise Refused(f"{store_folder} holds no keys")
    for key in keys:
        inside_data_home(key, data_home)
    return keys


def make_user_only_folder(folder: Path) -> None:
    """Makes `folder` if it is missing, and makes it the user's alone."""
    folder.mkdir(mode=FOLDER_MODE, parents=True, exist_ok=True)
    os.chmod(folder, FOLDER_MODE)


def copy_key(key: Path, store_folder: Path, data_home: Path) -> str:
    """Copies the key file `key` into `store_folder`, inside `data_home`, without overwriting, and says what it did."""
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
        if inside_data_home(target, data_home).read_bytes() != key_bytes:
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
    parser.add_argument("from_data_home", help="the data home whose app data folder holds the key")
    parser.add_argument("to_data_home", help="the data home to copy it to")
    parser.add_argument("--library", help="the library id whose key to copy; every key when not given")
    parser.add_argument("--store", default="library-keys", help="the store's folder (default: library-keys)")
    arguments = parser.parse_args()
    try:
        if not is_plain_file_name(arguments.store):
            raise Refused(f"{arguments.store!r} is not a store's folder")
        from_home = checked_data_home(arguments.from_data_home)
        to_home = checked_data_home(arguments.to_data_home)
        if from_home == to_home:
            raise Refused("the two data homes are one")
        data_folder = app_data_folder_name(from_home, arguments.store)
        from_store_folder = inside_data_home(from_home / data_folder / arguments.store, from_home)
        keys = keys_to_copy(from_store_folder, arguments.library, from_home)
        inside_data_home(to_home / data_folder, to_home)
        to_store_folder = inside_data_home(to_home / data_folder / arguments.store, to_home)
        make_user_only_folder(to_store_folder)
        inside_data_home(to_store_folder, to_home)
        for key in keys:
            print(f"sync-library-key: {copy_key(key, to_store_folder, to_home)}")
    except Refused as refused:
        print(f"sync-library-key: refused: {refused}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
