#!/usr/bin/env python3
"""Refuses a merge of a pull request whose head `livetree task verify` has not passed on, as a Claude Code hook.

Claude Code runs it before each tool call that `.claude/settings.json` names, with the call as JSON on its input. A
Bash command that runs `gh pr merge`, and T3 Code's `mcp__t3-code__pull_request_merge`, are let through only when the
pull request's head is a line of `notebook-verified-heads` in the repository's common git folder, which
`tools/verify.sh` writes when it passes on a tree with nothing uncommitted. The head of `gh pr merge <number or url>`
is read with `gh pr view <it> -R maoniva/notebook --json headRefOid` (`-R` as the command gives it), and with no pull
request named, the current branch's; the merge tool's is its `expectedHeadSha`, since the tool refuses to merge any
other. A refusal exits with 2 and says why on its error output, which Claude Code shows the agent. A pull request
that cannot be read is refused, and `gh pr merge --help` goes through. A merge of a stack is refused, since its lower
layers' heads are not named. A `gh pr merge` inside a quoted string, such as one given to `sh -c`, is not seen.
"""

import json
import shlex
import subprocess
import sys
from pathlib import Path

REPOSITORY = "maoniva/notebook"
VERIFIED_HEADS_FILE = "notebook-verified-heads"
MERGE_TOOL = "mcp__t3-code__pull_request_merge"
GH_MERGE_OPTIONS_WITH_VALUES = {
    "-A",
    "--author-email",
    "-b",
    "--body",
    "-F",
    "--body-file",
    "--match-head-commit",
    "-R",
    "--repo",
    "-t",
    "--subject",
}
COMMAND_SEPARATORS = {"&&", "||", ";", "|", "&", "(", ")"}


class Refusal(Exception):
    """Why a merge is refused."""


def verified_heads(folder: str) -> set[str]:
    """The heads verify has passed on, from the common git folder of the repository at the folder."""
    found = subprocess.run(
        ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
        capture_output=True,
        text=True,
        cwd=folder,
    )
    if found.returncode != 0:
        raise Refusal("cannot find the repository's git folder, so whether verify passed is unknown")
    path = Path(found.stdout.strip()) / VERIFIED_HEADS_FILE
    try:
        return {line.strip() for line in path.read_text().splitlines() if line.strip()}
    except FileNotFoundError:
        return set()


def gh_merge_arguments(command: str) -> list[list[str]]:
    """The arguments after each `gh pr merge` the command runs."""
    if "merge" not in command:
        return []
    try:
        lexer = shlex.shlex(command, posix=True, punctuation_chars=True)
        lexer.whitespace_split = True
        words = list(lexer)
    except ValueError as error:
        if "gh" in command and "pr" in command:
            raise Refusal(f"cannot read the command ({error}), so whether it merges is unknown") from error
        return []
    merges = []
    for index in range(len(words) - 2):
        if words[index : index + 3] == ["gh", "pr", "merge"]:
            arguments = []
            for word in words[index + 3 :]:
                if word in COMMAND_SEPARATORS:
                    break
                arguments.append(word)
            merges.append(arguments)
    return merges


def pull_request_head(arguments: list[str], folder: str) -> str | None:
    """The head of the pull request `gh pr merge` is given, or None when it only asks for help."""
    if "--help" in arguments or "-h" in arguments:
        return None
    named = None
    repository = REPOSITORY
    skip_value = False
    for index, word in enumerate(arguments):
        if skip_value:
            skip_value = False
            continue
        if word in GH_MERGE_OPTIONS_WITH_VALUES:
            skip_value = True
            if word in ("-R", "--repo") and index + 1 < len(arguments):
                repository = arguments[index + 1]
            continue
        if word.startswith("--repo="):
            repository = word.split("=", 1)[1]
        elif not word.startswith("-") and named is None:
            named = word
    view = ["gh", "pr", "view", named, "-R", repository] if named else ["gh", "pr", "view"]
    shown = subprocess.run([*view, "--json", "headRefOid"], capture_output=True, text=True, cwd=folder)
    which = f"pull request {named}" if named else "the current branch's pull request"
    if shown.returncode != 0:
        why = shown.stderr.strip()
        raise Refusal(f"cannot read the head of {which} ({why}), so the merge is refused until it can be")
    try:
        return json.loads(shown.stdout)["headRefOid"]
    except (ValueError, KeyError) as error:
        raise Refusal(f"cannot read the head of {which} from gh's answer, so the merge is refused") from error


def heads_to_merge(call: dict, folder: str) -> list[str]:
    """The heads the tool call would merge."""
    tool_input = call.get("tool_input") or {}
    if call.get("tool_name") == MERGE_TOOL:
        if tool_input.get("stack"):
            raise Refusal("a merge of a stack merges heads this check cannot see; merge each pull request on its own")
        expected = tool_input.get("expectedHeadSha")
        if not expected:
            raise Refusal("the merge names no expectedHeadSha, so whether verify passed on it is unknown")
        return [expected]
    if call.get("tool_name") == "Bash":
        merges = gh_merge_arguments(tool_input.get("command") or "")
        heads = [pull_request_head(arguments, folder) for arguments in merges]
        return [head for head in heads if head]
    return []


def main() -> int:
    try:
        call = json.load(sys.stdin)
        folder = call.get("cwd") or "."
        heads = heads_to_merge(call, folder)
        if heads:
            verified = verified_heads(folder)
            for head in heads:
                if head not in verified:
                    raise Refusal(
                        f"verify has not passed on {head}; run livetree task verify on that commit, with nothing "
                        "uncommitted, and merge again"
                    )
    except Refusal as refusal:
        print(f"merge-needs-verified-head: {refusal}", file=sys.stderr)
        return 2
    except Exception as error:
        print(
            f"merge-needs-verified-head: the check failed ({type(error).__name__}: {error}), so the call is refused",
            file=sys.stderr,
        )
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
