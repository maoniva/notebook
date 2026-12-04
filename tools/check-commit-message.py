#!/usr/bin/env python3
"""Checks a commit message against the commit's changes, for `.githooks/commit-msg` and for a commit already made.

    tools/check-commit-message.py --message <file>   the message git is about to commit, with what is staged
    tools/check-commit-message.py --commit <commit>  a commit that is made: its message and its own changes

It refuses a message that holds git's list of conflicted files: a line `Conflicts:` or `# Conflicts:` with a line
of a tab and a path under it. Git writes the list into a merge's message as comments, and keeps them when the
message is not edited, as with `git commit --no-edit`. A list of comments in a message git will strip, which the
message says by git's own line "Lines starting with '#' will be ignored", passes.

It refuses an ordinary commit that changes what an existing test expects unless its message holds a line starting
`Expected value:` and saying why the old value was wrong. A change counts when a stored image that was already
there changes, or when a script that was already there loses an `expect` line that no script the commit changes
gains back. A renamed image or script counts as the one it was. A new file, a deleted file, and a Rust test do not
count. A merge is not checked for this: its changes are those of the commits it brings, each checked as it was
made. An amend is checked for what it stages on top of the commit it replaces.
"""

import argparse
import re
import subprocess
import sys
from pathlib import Path

EXPECTED_VALUE_WORDS = "Expected value:"
STORED_IMAGE_FOLDERS = ("tools/end-to-end-frames/",)
STORED_IMAGE_FOLDER_NAME = "/stored-images/"
CONFLICTS_HEADING = re.compile(r"^(# ?)?Conflicts:\s*$")
CONFLICTED_PATH = re.compile(r"^#?\t\S")
STRIPPED_COMMENTS = re.compile(r"^#.*'#' will be ignored")
SCISSORS = re.compile(r"^# -+ >8 -+$")
DEVICE_PREFIX = re.compile(r"^on \S+\s+")


def git(*arguments: str) -> str:
    """What git prints for the arguments, which must succeed."""
    return subprocess.run(["git", *arguments], check=True, capture_output=True, text=True, errors="replace").stdout


def lines_git_keeps(message: str, stored: bool) -> list[str]:
    """The lines of a message that git keeps, with its comments when git will not strip them."""
    lines = message.split("\n")
    if stored:
        return lines
    scissors_at = next((index for index, line in enumerate(lines) if SCISSORS.match(line)), len(lines))
    lines = lines[:scissors_at]
    if any(STRIPPED_COMMENTS.match(line) for line in lines):
        return [line for line in lines if not line.startswith("#")]
    return lines


def holds_conflict_list(lines: list[str]) -> bool:
    """Whether the lines hold a `Conflicts:` heading with a conflicted path under it."""
    return any(
        CONFLICTS_HEADING.match(line) and index + 1 < len(lines) and CONFLICTED_PATH.match(lines[index + 1])
        for index, line in enumerate(lines)
    )


def says_expected_value(lines: list[str]) -> bool:
    """Whether a line starts with the words for a changed expected value and goes on to say why."""
    return any(line.startswith(EXPECTED_VALUE_WORDS) and line[len(EXPECTED_VALUE_WORDS) :].strip() for line in lines)


def is_stored_image(path: str) -> bool:
    """Whether the path is a stored image a test compares a frame against."""
    return path.endswith(".png") and (STORED_IMAGE_FOLDER_NAME in "/" + path or path.startswith(STORED_IMAGE_FOLDERS))


def changed_stored_images(name_status: str) -> list[str]:
    """The stored images that were there before and changed, from `git diff --name-status -M -z`."""
    fields = name_status.split("\0")
    changed = []
    index = 0
    while index < len(fields) and fields[index]:
        status = fields[index]
        paths = fields[index + 1 : index + (3 if status[0] in "RC" else 2)]
        index += 1 + len(paths)
        if (status == "M" or (status[0] == "R" and status != "R100")) and is_stored_image(paths[0]):
            changed.append(paths[-1])
    return changed


def expect_step(line: str) -> str | None:
    """The line, with its spaces closed up, when it is a script's expectation, such as `on A: expect frame`."""
    step = re.sub(r"\s+", " ", line.strip())
    return step if DEVICE_PREFIX.sub("", step).startswith("expect") else None


def removed_expect_steps(script_diff: str) -> list[tuple[str, str]]:
    """The expectations removed from scripts that were there before and are still there, and not added back in any
    script changed."""
    removed: list[tuple[str, str]] = []
    added: set[str] = set()
    path = None
    in_header = False
    for line in script_diff.split("\n"):
        if line.startswith("diff --git "):
            in_header = True
            path = None
        elif in_header:
            in_header = not line.startswith("@@")
            if line.startswith("--- "):
                path = None if line == "--- /dev/null" else line[len("--- a/") :]
            elif line == "+++ /dev/null":
                path = None
        elif line.startswith("+"):
            added.add(expect_step(line[1:]) or "")
        elif line.startswith("-") and path is not None and (step := expect_step(line[1:])):
            removed.append((path, step))
    return [(path, step) for path, step in removed if step not in added]


def expected_value_changes(base: str, commit: str | None) -> list[str]:
    """What the changes from `base` to `commit`, or to what is staged, change of what existing tests expect."""
    target = [base, commit] if commit else ["--cached", base]
    images = changed_stored_images(git("diff", "--name-status", "-M", "-z", *target, "--"))
    script_diff = git("diff", "-M", "-U0", "--no-color", *target, "--", "*.script")
    steps = removed_expect_steps(script_diff)
    return [f"  {image}: the stored image" for image in images] + [f"  {path}: {step}" for path, step in steps]


def merge_in_progress() -> bool:
    """Whether the commit about to be made is a merge."""
    return Path(git("rev-parse", "--git-path", "MERGE_HEAD").strip()).exists()


def base_of_staged_changes() -> str | None:
    """The commit the staged changes are made on, if there is one."""
    found = subprocess.run(["git", "rev-parse", "--verify", "--quiet", "HEAD"], capture_output=True, text=True)
    return found.stdout.strip() if found.returncode == 0 else None


def refusals(lines: list[str], changes: list[str]) -> list[str]:
    """What is wrong with a message that keeps the lines, for a commit that makes the changes."""
    found = []
    if holds_conflict_list(lines):
        found.append(
            "the message holds git's list of conflicted files (a line \"Conflicts:\" and the paths under it); delete "
            "the list"
        )
    if changes and not says_expected_value(lines):
        found.append(
            "the commit changes what existing tests expect:\n"
            + "\n".join(changes)
            + f'\nadd a line to the message that starts with "{EXPECTED_VALUE_WORDS}" and says why the old value was'
            + ' wrong, such as "Expected value: the toolbar floats 15 from the selection now, as iOS\'s edit menu'
            + ' does"; a test that fails is fixed in the code it tests instead (CODING_STANDARDS.md, "Tests")'
        )
    return found


def check(arguments: argparse.Namespace) -> list[str]:
    """What is wrong with the message and the changes the arguments name."""
    if arguments.commit:
        lines = lines_git_keeps(git("log", "-1", "--format=%B", arguments.commit), stored=True)
        parents = git("rev-list", "--parents", "-n", "1", arguments.commit).split()[1:]
        changes = expected_value_changes(parents[0], arguments.commit) if len(parents) == 1 else []
        return refusals(lines, changes)
    lines = lines_git_keeps(Path(arguments.message).read_text(errors="replace"), stored=False)
    base = base_of_staged_changes()
    changes = [] if base is None or merge_in_progress() else expected_value_changes(base, None)
    return refusals(lines, changes)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    given = parser.add_mutually_exclusive_group(required=True)
    given.add_argument("--message", help="the file of the message git is about to commit")
    given.add_argument("--commit", help="a commit already made")
    found = check(parser.parse_args())
    for refusal in found:
        print(f"commit-msg: {refusal}", file=sys.stderr)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
