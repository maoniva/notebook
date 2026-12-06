#!/usr/bin/env python3
"""Refuses a merge of a pull request whose head `livetree task verify` has not passed on, as a Claude Code hook.

Claude Code runs it before each tool call that `.claude/settings.json` names, with the call as JSON on its input. A
Bash command that runs `gh pr merge`, and T3 Code's `mcp__t3-code__pull_request_merge`, are let through only when the
pull request's head is a line of `notebook-verified-heads` in the repository's common git folder, which
`tools/verify.sh` writes when it passes on a tree with nothing uncommitted. The head of `gh pr merge <number or url>`
is read with `gh pr view <it> -R maoniva/notebook --json headRefOid` (`-R` as the command gives it), and with no pull
request named, the current branch's; the merge tool's is its `expectedHeadSha`, since the tool refuses to merge any
other. A refusal exits with 2 and says why on its error output, which Claude Code shows the agent; so does any
failure of the check itself. A pull request that cannot be read is refused, and `gh pr merge --help` and
`--disable-auto` go through. A merge of a stack is refused, since its lower layers' heads are not named, and so is
an auto-merge (`--auto`, or the tool's `auto`), which would merge a later push.

`gh` is found by its file's name, so `/usr/bin/gh`, `command gh` and `env gh` count, in any simple command,
backticks and `$(...)` among them, and flags between `pr` and `merge`, such as `-R`, are read; redirections are left
out. A `gh api` call that names a pull request's merge route or the GraphQL merge mutations is refused, as is an MCP
tool other than T3 Code's whose name holds "merge", in any case, such as `mcp__linear__merge_diff`, which merges
no pull request but cannot be told apart.

Not seen: a `gh pr merge` inside a quoted string, such as one given to `sh -c` or `ssh`, or run by a script; one
inside `$(...)` or backticks within double quotes, which the shell runs but this check reads as part of a word; a
command written with `$'...'` quoting, which the shell runs with its escapes turned into characters but this check
reads as a `$` and a plain quoted word, so `gh pr $'\\x6derge' 5` merges unseen; `gh` under another name, such as an
alias or a link; a `gh api` call whose merge route or mutation is in a file, such as `gh api graphql -F
query=@merge.graphql`; a merge through `curl` or the website; and a head verified on another machine or clone, whose
`notebook-verified-heads` this one does not read.
"""

import json
import os
import re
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
AUTO_MERGE_REFUSED = (
    "an auto-merge merges whatever is pushed later, which verify has not passed on; merge the verified head "
    "without auto"
)
REDIRECTION_START = re.compile(r"&?[<>]+&?-?")
REDIRECTION_MARK = "redirection "
LINE_CONTINUATION = "\\\n"
MERGE_ROUTE = re.compile(r"pulls/[^/\s]+/merge|mergePullRequest|enablePullRequestAutoMerge", re.IGNORECASE)


class Refusal(Exception):
    """Why a merge is refused."""


def environment_of_folder_repository() -> dict[str, str]:
    """This process's environment without the variables that point git at one repository, which git hands a hook,
    so that git finds the repository of the folder it runs in."""
    local = subprocess.run(["git", "rev-parse", "--local-env-vars"], check=True, capture_output=True, text=True)
    return {name: value for name, value in os.environ.items() if name not in local.stdout.split()}


def verified_heads(folder: str) -> set[str]:
    """The heads verify has passed on, from the common git folder of the repository at the folder."""
    found = subprocess.run(
        ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
        capture_output=True,
        text=True,
        cwd=folder,
        env=environment_of_folder_repository(),
    )
    if found.returncode != 0:
        raise Refusal("cannot find the repository's git folder, so whether verify passed is unknown")
    path = Path(found.stdout.strip()) / VERIFIED_HEADS_FILE
    try:
        return {line.strip() for line in path.read_text().splitlines() if line.strip()}
    except FileNotFoundError:
        return set()


def shell_tokens(command: str) -> list[tuple[str, bool]]:
    """The command's words and operators, each with whether it is an operator, read as the shell reads them: quotes
    and backslashes make a word of what they hold, and only an unquoted `;`, `&`, `|`, `(`, `)`, backtick, new line,
    `<` or `>` is an operator. A run of digits written right before an unquoted `<` or `>` is the descriptor of that
    redirection, part of the operator. An unquoted `#` that starts a word starts a comment, which runs to the end of
    its line."""
    tokens: list[tuple[str, bool]] = []
    word: list[str] | None = None
    word_quoted = False
    index = 0

    def end_word() -> None:
        nonlocal word, word_quoted
        if word is not None:
            tokens.append(("".join(word), False))
        word = None
        word_quoted = False

    while index < len(command):
        character = command[index]
        if character in " \t":
            end_word()
            index += 1
        elif character in "<>" or (character == "&" and command[index + 1 : index + 2] in ("<", ">")):
            if word is not None and not word_quoted and "".join(word).isdigit():
                word = None
            end_word()
            run = REDIRECTION_START.match(command, index)
            tokens.append((REDIRECTION_MARK + run.group(0), True))
            index = run.end()
        elif character in ";&|()`\n":
            end_word()
            run = re.compile(re.escape(character) + "+").match(command, index)
            tokens.append((run.group(0), True))
            index = run.end()
        elif character == "'":
            closing = command.find("'", index + 1)
            if closing < 0:
                raise ValueError("a single quote is not closed")
            word = (word or []) + [command[index + 1 : closing]]
            word_quoted = True
            index = closing + 1
        elif character == '"':
            cursor = index + 1
            held = []
            while cursor < len(command) and command[cursor] != '"':
                if command.startswith(LINE_CONTINUATION, cursor):
                    cursor += len(LINE_CONTINUATION)
                    continue
                if command[cursor] == "\\" and cursor + 1 < len(command):
                    cursor += 1
                held.append(command[cursor])
                cursor += 1
            if cursor >= len(command):
                raise ValueError("a double quote is not closed")
            word = (word or []) + held
            word_quoted = True
            index = cursor + 1
        elif character == "#" and word is None:
            new_line = command.find("\n", index)
            index = len(command) if new_line < 0 else new_line
        elif command.startswith(LINE_CONTINUATION, index):
            index += len(LINE_CONTINUATION)
        elif character == "\\":
            word = (word or []) + [command[index + 1 : index + 2]]
            word_quoted = True
            index += 2
        else:
            word = (word or []) + [character]
            index += 1
    end_word()
    return tokens


def simple_commands(command: str) -> list[list[str]]:
    """The words of each simple command in the shell command, split at `&&`, `;`, `|`, backticks and the like, with
    each redirection and its target left out."""
    commands: list[list[str]] = [[]]
    tokens = shell_tokens(command)
    index = 0
    while index < len(tokens):
        text, is_operator = tokens[index]
        if is_operator and text.startswith(REDIRECTION_MARK):
            index += 2
            continue
        if is_operator:
            commands.append([])
        else:
            commands[-1].append(text)
        index += 1
    return [words for words in commands if words]


def gh_merge_arguments(command: str) -> list[list[str]]:
    """The arguments of each `gh pr merge` the command runs, with the flags given between `pr` and `merge`. A command
    the shell reading cannot follow, such as a here-document holding an apostrophe, is refused only when it holds
    "merge"."""
    try:
        commands = simple_commands(command)
    except ValueError as error:
        if "merge" not in command.lower():
            return []
        raise Refusal(f"cannot read the command ({error}), so whether it merges is unknown") from error
    merges = []
    for words in commands:
        for index, word in enumerate(words):
            if Path(word).name != "gh":
                continue
            rest = words[index + 1 :]
            group = first_word_not_a_flag(rest)
            if group is None:
                continue
            if rest[group] == "api" and any(MERGE_ROUTE.search(argument) for argument in rest[group + 1 :]):
                raise Refusal(
                    "gh api reaches a pull request's merge, which this check cannot follow; merge with gh pr merge"
                )
            if rest[group] != "pr":
                continue
            after_group = rest[group + 1 :]
            subcommand = first_word_not_a_flag(after_group)
            if subcommand is not None and after_group[subcommand] == "merge":
                merges.append(after_group[:subcommand] + after_group[subcommand + 1 :])
    return merges


def first_word_not_a_flag(words: list[str]) -> int | None:
    """Where the first word that is neither a flag nor a flag's value is, if there is one."""
    skip_value = False
    for index, word in enumerate(words):
        if skip_value:
            skip_value = False
        elif word in GH_MERGE_OPTIONS_WITH_VALUES:
            skip_value = True
        elif not word.startswith("-"):
            return index
    return None


def pull_request_head(arguments: list[str], folder: str) -> str | None:
    """The head of the pull request `gh pr merge` is given, or None when it only asks for help."""
    named = None
    repository = REPOSITORY
    flags = []
    skip_value = False
    for index, word in enumerate(arguments):
        if skip_value:
            skip_value = False
            continue
        if word in GH_MERGE_OPTIONS_WITH_VALUES:
            skip_value = True
            if word in ("-R", "--repo") and index + 1 < len(arguments):
                repository = arguments[index + 1]
        elif word.startswith("-"):
            flags.append(word)
            if word.startswith("--repo="):
                repository = word.split("=", 1)[1]
        elif named is None:
            named = word
    if any(flag in ("--help", "-h", "--disable-auto") for flag in flags):
        return None
    if any(flag == "--auto" or (flag.startswith("--auto=") and flag != "--auto=false") for flag in flags):
        raise Refusal(AUTO_MERGE_REFUSED)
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
        if tool_input.get("auto") in (True, "true"):
            raise Refusal(AUTO_MERGE_REFUSED)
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
    tool_name = str(call.get("tool_name") or "")
    if tool_name.startswith("mcp__") and "merge" in tool_name.lower():
        raise Refusal(f"{tool_name} may merge, and this check knows only {MERGE_TOOL}; merge with gh pr merge")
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
