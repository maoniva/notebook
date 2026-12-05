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
there changes, when a script that was already there loses an `expect` line that no script the commit changes
gains back, or when a test that was already there loses an assertion that no test the commit changes holds after
it, however laid out: in Rust a test is a `.rs` file in a `tests` folder and an assertion `assert!`, `assert_eq!`,
`assert_ne!` or a `prop_assert` macro, and in a TypeScript test under `services/` an `expect(...)` with the calls
chained on it. An assertion that holds a literal value (a string, a character, a number or a boolean) is kept when
an assertion the commit adds is of the same kind (the same macro, or the same calls chained on `expect`), has the
same operators, and either holds the same literal values and reads every name it read, method names among them, or
holds more literal values and reads exactly its names, so one that reads its value through another value or whose
list grew does not count, while `x` turned into `x.min(3)` does; one that changes or drops a value, a sign, an
operator, a name or its kind, or that holds no literal value, does. So does one made stricter by an added operator,
such as `n > 2` turned into `n > 2 && n < 5`, which needs the line though it asserts more. Nor does one in a string
or a comment count, nor `xtask/tests/every_check.rs`, which lists every check's output and changes with each
new check. A renamed file counts as the one it was. A new file and a deleted file do not count. A merge is not
checked for this: its changes are those of the commits it brings, each checked as it was made. An amend is checked
for what it stages on top of the commit it replaces.
"""

import argparse
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

EXPECTED_VALUE_WORDS = "Expected value:"
STORED_IMAGE_FOLDERS = ("tools/end-to-end-frames/",)
STORED_IMAGE_FOLDER_NAME = "/stored-images/"
CONFLICTS_HEADING = re.compile(r"^(# ?)?Conflicts:\s*$")
CONFLICTED_PATH = re.compile(r"^#?\t\S")
STRIPPED_COMMENTS = re.compile(r"^#.*'#' will be ignored")
SCISSORS = re.compile(r"^# -+ >8 -+$")
DEVICE_PREFIX = re.compile(r"^on \S+\s+")
RAW_STRING_START = re.compile(r'b?r(#*)"')
CHARACTER_LITERAL = re.compile(r"'(\\[^']*|[^\\'\n])'")
RUST_ASSERTION = re.compile(r"\b(?:assert|assert_eq|assert_ne|prop_assert\w*)!\s*[(\[{]")
TYPESCRIPT_EXPECTATION = re.compile(r"\bexpect\s*\(")
CHAINED_CALL = re.compile(r"\s*\.\s*\w+\s*")
LITERAL_WORD = re.compile(r"(?<![\w.])(?:\d[\w.]*|true|false|null|undefined|None)\b")
NAME = re.compile(r"\b[A-Za-z_]\w*\b")
LITERAL_NAMES = {"true", "false", "null", "undefined", "None"}
OPERATOR = re.compile(r"(?<![\w!])[-+*/%<>=!&|^?]+")
TESTS_LISTING_EVERY_CHECK = ("xtask/tests/every_check.rs",)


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


def is_rust_test(path: str) -> bool:
    """Whether the path is a Rust file of a test program, which sits in a `tests` folder."""
    return path.endswith(".rs") and "/tests/" in "/" + path


def is_sync_worker_test(path: str) -> bool:
    """Whether the path is a TypeScript test of a service, such as the sync Worker's `services/sync/test/*.test.ts`."""
    return path.startswith("services/") and path.endswith(".ts") and ("/test/" in path or path.endswith(".test.ts"))


def code_mask(text: str, rust: bool) -> list[bool]:
    """For each character of the source, whether it is code rather than a string, a character or a comment."""
    mask = [True] * len(text)
    index = 0
    while index < len(text):
        rest = text[index : index + 2]
        end = None
        if rest == "//":
            end = text.find("\n", index)
        elif rest == "/*":
            closing = text.find("*/", index + 2)
            end = closing + 2 if closing >= 0 else len(text)
        elif rust and (raw := RAW_STRING_START.match(text, index)) and not text[index - 1 : index].isalnum():
            hashes = raw.group(1)
            closing = text.find('"' + hashes, raw.end())
            end = closing + 1 + len(hashes) if closing >= 0 else len(text)
        elif text[index] == '"' or (not rust and text[index] in "'`"):
            quote = text[index]
            cursor = index + 1
            while cursor < len(text) and text[cursor] != quote:
                cursor += 2 if text[cursor] == "\\" else 1
            end = cursor + 1
        elif rust and (character := CHARACTER_LITERAL.match(text, index)):
            end = character.end()
        if end is None:
            index += 1
            continue
        end = len(text) if end < 0 else min(end, len(text))
        mask[index:end] = [False] * (end - index)
        index = end
    return mask


def closing_bracket(text: str, mask: list[bool], opening: int) -> int:
    """The index after the bracket that closes the one at `opening`, counting only brackets in code."""
    depth = 0
    for index in range(opening, len(text)):
        if not mask[index]:
            continue
        if text[index] in "([{":
            depth += 1
        elif text[index] in ")]}":
            depth -= 1
            if depth == 0:
                return index + 1
    return len(text)


def assertions(text: str, rust: bool) -> list[str]:
    """The assertions in a test's source, each as written: a Rust assertion macro, or a TypeScript `expect(...)` with
    the calls chained on it."""
    mask = code_mask(text, rust)
    found = []
    for start in (RUST_ASSERTION if rust else TYPESCRIPT_EXPECTATION).finditer(text):
        if not mask[start.start()]:
            continue
        end = closing_bracket(text, mask, start.end() - 1)
        while not rust and (call := CHAINED_CALL.match(text, end)):
            end = call.end()
            if text[end : end + 1] == "(":
                end = closing_bracket(text, mask, end)
        found.append(text[start.start() : end])
    return found


def assertion_key(assertion: str) -> str:
    """The assertion with its layout taken out, so that one rustfmt or Prettier wrapped differently is the same."""
    return re.sub(r",([)\]}])", r"\1", re.sub(r"\s+", "", assertion))


def file_at(revision: str, path: str) -> str:
    """The file at the revision, or at what is staged when the revision is empty."""
    return git("show", f"{revision}:{path}")


def assertion_signature(assertion: str, rust: bool) -> tuple[str, Counter[str], Counter[str]]:
    """What an assertion asserts, apart from the names it reads: its kind, the Rust macro, such as `assert_ne`, or the
    calls chained on `expect(...)`, such as `not.toBe`, its literal values (strings, characters, numbers and booleans)
    and its operators, each as written."""
    mask = code_mask(assertion, rust)
    tokens: Counter[str] = Counter()
    start = None
    for index, is_code in enumerate([*mask, True]):
        if not is_code and start is None:
            start = index
        elif is_code and start is not None:
            tokens[assertion[start:index]] += 1
            start = None
    code = "".join(character if is_code else " " for character, is_code in zip(assertion, mask))
    opening = code.index("(") if "(" in code else len(code)
    if rust:
        kind = code[: code.index("!")].strip() if "!" in code else code[:opening].strip()
        body = code[opening:]
    else:
        argument_end = closing_bracket(assertion, mask, opening)
        kind = ".".join(re.findall(r"\.\s*(\w+)", code[argument_end:]))
        body = code[opening:]
    tokens.update(LITERAL_WORD.findall(body))
    return kind, tokens, Counter(OPERATOR.findall(body))


def asserts_at_least(
    old: tuple[str, Counter[str], Counter[str]],
    old_names: set[str],
    new: tuple[str, Counter[str], Counter[str]],
    new_names: set[str],
) -> bool:
    """Whether the new assertion asserts all the old one did: the same kind and operators, and either the same
    literal values and every name the old one read, method names among them, or more literal values, such as a list
    that grew, with exactly the old names, so that a value gained through a new call, such as `x.min(3)`, counts."""
    old_kind, old_literals, old_operators = old
    new_kind, new_literals, new_operators = new
    return (
        old_kind == new_kind
        and old_operators == new_operators
        and (
            (old_literals == new_literals and old_names <= new_names)
            or (old_literals < new_literals and old_names == new_names)
        )
    )


def assertion_names(assertion: str, rust: bool) -> set[str]:
    """The names an assertion reads, such as `width` and `model`, leaving out its kind and its literal values."""
    mask = code_mask(assertion, rust)
    code = "".join(character if is_code else " " for character, is_code in zip(assertion, mask))
    body = code[code.index("(") :] if "(" in code else code
    return set(NAME.findall(body)) - LITERAL_NAMES


def holds_a_literal(assertion: str, rust: bool) -> bool:
    """Whether the assertion holds a string, a character, a number or a boolean."""
    mask = code_mask(assertion, rust)
    code = "".join(character if is_code else " " for character, is_code in zip(assertion, mask))
    return not all(mask) or bool(LITERAL_WORD.search(code))


def removed_assertions(name_status: str, base: str, commit: str | None) -> list[tuple[str, str]]:
    """The assertions taken out of tests that were there before and are still there, or changed. An assertion found
    again, however laid out, in any test the commit changes is kept, and so is one that holds a literal value when an
    assertion the commit adds asserts at least as much (`asserts_at_least`)."""
    fields = name_status.split("\0")
    after: Counter[str] = Counter()
    after_signatures: dict[str, tuple[str, Counter[str], Counter[str]]] = {}
    after_names: dict[str, set[str]] = {}
    before: list[tuple[str, str, bool]] = []
    index = 0
    while index < len(fields) and fields[index]:
        status = fields[index]
        paths = fields[index + 1 : index + (3 if status[0] in "RC" else 2)]
        index += 1 + len(paths)
        rust = is_rust_test(paths[-1])
        if paths[-1] in TESTS_LISTING_EVERY_CHECK or (not rust and not is_sync_worker_test(paths[-1])):
            continue
        if status[0] != "D":
            for found in assertions(file_at(commit or "", paths[-1]), rust):
                after[assertion_key(found)] += 1
                after_signatures[assertion_key(found)] = assertion_signature(found, rust)
                after_names[assertion_key(found)] = assertion_names(found, rust)
        if status == "M" or status[0] == "R":
            before.append((paths[0], file_at(base, paths[0]), rust))
    unmatched = []
    for path, text, rust in before:
        for found in assertions(text, rust):
            key = assertion_key(found)
            if after[key] > 0:
                after[key] -= 1
            else:
                unmatched.append((path, found, rust))
    removed = []
    for path, found, rust in unmatched:
        signature = assertion_signature(found, rust)
        holder = None
        if holds_a_literal(found, rust):
            names = assertion_names(found, rust)
            holder = next(
                (
                    key
                    for key, count in after.items()
                    if count > 0 and asserts_at_least(signature, names, after_signatures[key], after_names[key])
                ),
                None,
            )
        if holder is None:
            removed.append((path, re.sub(r"\s+", " ", found)))
        else:
            after[holder] -= 1
    return removed


def expected_value_changes(base: str, commit: str | None) -> list[str]:
    """What the changes from `base` to `commit`, or to what is staged, change of what existing tests expect."""
    target = [base, commit] if commit else ["--cached", base]
    name_status = git("diff", "--name-status", "-M", "-z", *target, "--")
    images = changed_stored_images(name_status)
    script_diff = git("diff", "-M", "-U0", "--no-color", *target, "--", "*.script")
    steps = removed_expect_steps(script_diff) + removed_assertions(name_status, base, commit)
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
