use crate::git_environment::in_folder_repository;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const TICKET_BODY: &str = "## Parent\n\n[Fix the findings of the crate review](https://github.com/maoniva/notebook/issues/482)\n\n\
## What to build\n\nFix these findings, in this order, each as its own commit.\n\n\
1. [A block kind's stored numbers are written out in the store](https://github.com/maoniva/notebook/issues/385) (#385)\n\
2. [The rule on what a block's text may hold is written four times](https://github.com/maoniva/notebook/issues/386) (#386)\n\
3. [An id's text form is written in the model](https://github.com/maoniva/notebook/issues/391) (#391)\n\n\
Built on a branch off `crate-review-fixes`.\n\n## Acceptance criteria\n\n\
- [ ] #385 meets its own Done\n- [ ] One commit for each finding fixed, naming its number\n";

struct Outcome {
    succeeded: bool,
    printed: String,
}

struct Ticket {
    root: PathBuf,
}

impl Ticket {
    fn new(name: &str) -> Self {
        let root = crate::scratch::test_folder(&format!("finding-commits-{name}"));
        let _gone = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("a scratch folder");
        fs::write(root.join("ticket-body.md"), TICKET_BODY).expect("the ticket's body");
        let ticket = Self { root };
        ticket.git(&["init", "--quiet", "--initial-branch=crate-review-fixes"]);
        ticket.commit("Start");
        ticket.git(&["switch", "--quiet", "-c", "ticket"]);
        ticket
    }

    fn git(&self, arguments: &[&str]) {
        let output = in_folder_repository(&mut Command::new("git"))
            .args(arguments)
            .current_dir(&self.root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_AUTHOR_DATE", "2026-12-01T12:00:00Z")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_DATE", "2026-12-01T12:00:00Z")
            .output()
            .expect("git runs");
        assert!(
            output.status.success(),
            "git {arguments:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn commit(&self, message: &str) -> &Self {
        self.git(&["commit", "--quiet", "--allow-empty", "-m", message]);
        self
    }

    fn check(&self, extra: &[&str]) -> Outcome {
        let output = in_folder_repository(&mut Command::new("python3"))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/check-finding-commits.py"))
            .args(["487", "crate-review-fixes", "--body-file", "ticket-body.md"])
            .args(extra)
            .current_dir(&self.root)
            .output()
            .expect("python3 runs the tool");
        Outcome {
            succeeded: output.status.success(),
            printed: format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ),
        }
    }

    fn remove(self) {
        fs::remove_dir_all(&self.root).expect("the scratch folder goes");
    }
}

#[test]
fn one_commit_for_each_finding_in_the_ticket_s_order_passes() {
    let ticket = Ticket::new("in-order");
    ticket
        .commit("Name a block kind's stored numbers in the model (#385)")
        .commit("Format the model as rustfmt writes it")
        .commit("Write the rule on a block's text once\n\nFixes #386.")
        .commit("Read an id's text form through the model, #391, as #400 also asks");

    let checked = ticket.check(&[]);

    assert_eq!(
        (checked.succeeded, checked.printed.as_str()),
        (
            true,
            "finding-commits: one commit for each of #385, #386, #391, in the ticket's order\n"
        )
    );
    ticket.remove();
}

#[test]
fn a_missing_finding_a_second_commit_and_a_fixup_each_fail() {
    let ticket = Ticket::new("broken");
    ticket
        .commit("Write the rule on a block's text once (#386)")
        .commit("Name a block kind's stored numbers in the model (#385)")
        .commit("Test a fragment's carriage return too (#386)")
        .commit("fixup! Name a block kind's stored numbers in the model (#385)")
        .commit("Name the numbers and the rule together (#385, #386)");

    let checked = ticket.check(&[]);

    assert_eq!(
        (checked.succeeded, checked.printed.as_str()),
        (
            false,
            "finding-commits: fixup! Name a block kind's stored numbers in the model (#385) is a fixup commit; \
             squash it with git rebase --autosquash crate-review-fixes\n\
             finding-commits: Name the numbers and the rule together (#385, #386) names #385 and #386; each finding \
             has a commit of its own\n\
             finding-commits: #386 is named by 2 commits (Write the rule on a block's text once (#386); Test a \
             fragment's carriage return too (#386)); make them one\n\
             finding-commits: #391 is named by no commit; fix it, or pass --skip 391 when it no longer holds and its \
             issue says so\n\
             finding-commits: the commits name #386, #385 in that order; the ticket lists them as #385, #386\n"
        )
    );
    ticket.remove();
}

#[test]
fn a_finding_skipped_as_no_longer_holding_needs_no_commit() {
    let ticket = Ticket::new("skipped");
    ticket
        .commit("Name a block kind's stored numbers in the model (#385)")
        .commit("Read an id's text form through the model (#391)");

    let checked = ticket.check(&["--skip", "386"]);

    assert_eq!(
        (checked.succeeded, checked.printed.as_str()),
        (
            true,
            "finding-commits: one commit for each of #385, #391, in the ticket's order; skipped #386\n"
        )
    );
    ticket.remove();
}

#[test]
fn findings_listed_with_a_full_stop_or_two_to_an_item_are_read_and_a_shared_commit_is_reported_once()
 {
    let ticket = Ticket::new("listed-otherwise");
    fs::write(
        ticket.root.join("ticket-body.md"),
        "## What to build\n\n1. [Stored numbers](https://github.com/maoniva/notebook/issues/385) (#385).\n\
         2. [Two rules on text](https://github.com/maoniva/notebook/issues/386) (#386, #387)\n",
    )
    .expect("the ticket's body");
    ticket.commit("Name the numbers and the rules together (#385, #386)");
    ticket.commit("Write the second rule once (#387)");

    let checked = ticket.check(&[]);

    assert_eq!(
        (checked.succeeded, checked.printed.as_str()),
        (
            false,
            "finding-commits: Name the numbers and the rules together (#385, #386) names #385 and #386; each \
             finding has a commit of its own\n"
        )
    );
    ticket.remove();
}
