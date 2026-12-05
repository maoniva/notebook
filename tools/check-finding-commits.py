#!/usr/bin/env python3
"""Checks that a ticket's branch has one commit for each finding the ticket lists, in the ticket's order.

    tools/check-finding-commits.py <ticket number> <base ref> [--skip <finding> ...] [--body-file <file>]

A ticket of a spec that fixes review findings, such as #482's, lists its findings as a numbered list, each item
ending with the finding's issue, `(#385)`, or its issues, `(#386, #387)`, a full stop after it or not, and asks for
one commit for each finding, in that order, whose message names its number. A commit that names two findings is
reported once, not again as missing either. The tool reads the ticket's body with `gh issue view <ticket> -R maoniva/notebook --json body`, or
from `--body-file`, and the commits of `git log <base>..HEAD --no-merges`, oldest first. It fails for:

- a `fixup!`, `squash!` or `amend!` commit, which is left unsquashed;
- a commit that names two of the ticket's findings;
- a finding named by more than one commit, or by none, unless `--skip` names it as one that no longer holds;
- commits that name the findings in another order than the ticket lists them.

A commit that names none of the ticket's findings, such as one that formats, passes, as does a number the ticket
does not list.
"""

import argparse
import json
import re
import subprocess
import sys

REPOSITORY = "maoniva/notebook"
LISTED_FINDING = re.compile(r"^\s*\d+\.\s.*\((#\d+(?:\s*,\s*#\d+)*)\)[.;,]?\s*$")
NAMED_NUMBER = re.compile(r"#(\d+)\b")
UNSQUASHED = re.compile(r"^(fixup|squash|amend)! ")


def ticket_body(ticket: str, body_file: str | None) -> str:
    """The ticket's body, from the file when one is given and from GitHub otherwise."""
    if body_file:
        with open(body_file, encoding="utf-8") as file:
            return file.read()
    shown = subprocess.run(
        ["gh", "issue", "view", ticket, "-R", REPOSITORY, "--json", "body"],
        check=True,
        capture_output=True,
        text=True,
    )
    return json.loads(shown.stdout)["body"]


def listed_findings(body: str) -> list[str]:
    """The findings the body's numbered list names, in its order."""
    return [
        number
        for line in body.splitlines()
        if (found := LISTED_FINDING.match(line))
        for number in NAMED_NUMBER.findall(found.group(1))
    ]


def commits_since(base: str) -> list[tuple[str, str]]:
    """Each commit after the base, oldest first, as its subject and its whole message."""
    log = subprocess.run(
        ["git", "log", "--no-merges", "--reverse", "--format=%s%x1f%B%x1e", f"{base}..HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    commits = []
    for record in log.split("\x1e"):
        if "\x1f" in record:
            subject, message = record.split("\x1f", 1)
            commits.append((subject.strip(), message))
    return commits


def joined(findings: list[str]) -> str:
    """The findings as `#385, #386`."""
    return ", ".join(f"#{finding}" for finding in findings)


def problems(findings: list[str], skipped: list[str], commits: list[tuple[str, str]], base: str) -> list[str]:
    """What breaks the rule of one commit for each finding, in the ticket's order."""
    found = []
    named_by: dict[str, list[str]] = {finding: [] for finding in findings}
    named_order: list[str] = []
    in_shared_commits: set[str] = set()
    for subject, message in commits:
        if UNSQUASHED.match(subject):
            found.append(f"{subject} is a fixup commit; squash it with git rebase --autosquash {base}")
            continue
        named = [number for number in dict.fromkeys(NAMED_NUMBER.findall(message)) if number in named_by]
        if len(named) > 1:
            names = " and ".join(f"#{number}" for number in named)
            found.append(f"{subject} names {names}; each finding has a commit of its own")
            in_shared_commits.update(named)
            continue
        for number in named:
            named_by[number].append(subject)
            if number not in named_order:
                named_order.append(number)
    for finding in findings:
        subjects = named_by[finding]
        if finding in skipped or (finding in in_shared_commits and not subjects):
            continue
        if len(subjects) > 1:
            found.append(f"#{finding} is named by {len(subjects)} commits ({'; '.join(subjects)}); make them one")
        elif not subjects:
            found.append(
                f"#{finding} is named by no commit; fix it, or pass --skip {finding} when it no longer holds and its "
                "issue says so"
            )
    expected_order = [finding for finding in findings if finding in named_order]
    if named_order != expected_order:
        found.append(
            f"the commits name {joined(named_order)} in that order; the ticket lists them as {joined(expected_order)}"
        )
    return found


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("ticket", help="the ticket's issue number")
    parser.add_argument("base", help="the ref the ticket's branch started from")
    parser.add_argument("--skip", action="append", default=[], help="a finding that no longer holds")
    parser.add_argument("--body-file", help="a file holding the ticket's body, read in place of GitHub")
    arguments = parser.parse_args()
    findings = listed_findings(ticket_body(arguments.ticket, arguments.body_file))
    if not findings:
        print(f"finding-commits: the body of #{arguments.ticket} lists no finding as `1. ... (#n)`", file=sys.stderr)
        return 2
    skipped = [number.lstrip("#") for number in arguments.skip]
    found = problems(findings, skipped, commits_since(arguments.base), arguments.base)
    for problem in found:
        print(f"finding-commits: {problem}", file=sys.stderr)
    if found:
        return 1
    checked = [finding for finding in findings if finding not in skipped]
    skipped_note = f"; skipped {joined(skipped)}" if skipped else ""
    print(f"finding-commits: one commit for each of {joined(checked)}, in the ticket's order{skipped_note}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
