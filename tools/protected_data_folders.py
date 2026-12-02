"""The guard of the protected data folders, which hold the owner's real notes (docs/architecture.md, rule 19).

Every Python tool that takes or derives a data folder, a library file or a key store folder imports it from beside
itself and passes each such path through `refuse_protected_data_folder`. The list of the folders is
`protected-data-folders.txt` beside this file, the one list, which notebook-store and `protected-data-folders.sh`
read too: a folder whose name holds the first word of one of its lines anywhere, in upper or lower case, is a
protected data folder, as the Mac's disk, which does not tell the cases apart, would find it.
"""

from __future__ import annotations

from pathlib import Path

PROTECTED_DATA_FOLDERS_LIST = Path(__file__).with_name("protected-data-folders.txt")


class InProtectedDataFolder(Exception):
    """A path that lies in a protected data folder, by its text or through symbolic links."""


def protected_data_folder_prefixes() -> list[str]:
    """The starts of the names of the protected data folders: the first word of each line that is not a comment."""
    prefixes = []
    for line in PROTECTED_DATA_FOLDERS_LIST.read_text().splitlines():
        words = line.split("#", 1)[0].split()
        if words:
            prefixes.append(words[0])
    if not prefixes:
        raise InProtectedDataFolder(f"{PROTECTED_DATA_FOLDERS_LIST} names no protected data folder")
    return prefixes


def refuse_protected_data_folder(given: str | Path) -> Path:
    """The path `given` with its links followed as far as they exist, once neither it nor its text lies in a
    protected data folder; raises `InProtectedDataFolder`, naming the folder, when one does."""
    prefixes = [prefix.casefold() for prefix in protected_data_folder_prefixes()]
    resolved = Path(given).resolve()
    for path in (Path(given).absolute(), resolved):
        for part in path.parts:
            if any(prefix in part.casefold() for prefix in prefixes):
                raise InProtectedDataFolder(
                    f"{given} lies in {part}, a protected data folder (tools/protected-data-folders.txt)"
                )
    return resolved
