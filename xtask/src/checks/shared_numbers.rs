use crate::checks::{Check, Violation};
use crate::number_claims::{
    NumberClaims, Tree, branch_name, branches_built_beside, claims, require_sources_of_numbers,
};
use crate::workspace::Workspace;

pub const CHECK: Check = Check {
    name: "shared-numbers",
    rule: 21,
    summary: "no number raised by hand is taken for two things, here or here and on a branch built beside this one",
    limits: Some(
        "branches other than origin/main, origin/phase-* and origin/spec-*, commits not fetched since the last \
         fetch, a rule's text in docs/architecture.md, which is compared through its checks' names, and the sync \
         Worker's migration tags (docs/not-yet.md)",
    ),
    reads_docs: true,
    run,
};

const RULE: u8 = 21;

fn run(workspace: &Workspace) -> Result<Vec<Violation>, String> {
    let root = workspace.root();
    require_sources_of_numbers(root)?;
    let ours = claims(&Tree::Working(root))?;
    let mut violations = doubled_here(&ours);
    for reference in branches_built_beside(root) {
        let theirs = claims(&Tree::Branch {
            root,
            reference: &reference,
        })?;
        violations.extend(taken_on_branch(&ours, &theirs, branch_name(&reference)));
    }
    Ok(violations)
}

fn doubled_here(ours: &NumberClaims) -> Vec<Violation> {
    ours.iter()
        .filter(|((kind, _), meanings)| kind.takes_one_meaning() && meanings.len() > 1)
        .map(|((kind, number), meanings)| {
            let described = kind.describe(number);
            Violation {
                message: format!(
                    "rule {RULE}: {described} is taken twice here, by {}; the one merged second takes the next \
                     number",
                    kind.describe_meanings(meanings)
                ),
                place: described,
            }
        })
        .collect()
}

fn taken_on_branch(ours: &NumberClaims, theirs: &NumberClaims, branch: &str) -> Vec<Violation> {
    let mut violations = Vec::new();
    for ((kind, number), our_meanings) in ours {
        let Some(their_meanings) = theirs.get(&(*kind, number.clone())) else {
            continue;
        };
        if their_meanings
            .iter()
            .any(|meaning| our_meanings.contains(meaning))
        {
            continue;
        }
        let described = kind.describe(number);
        violations.push(Violation {
            place: format!("{branch}: {described}"),
            message: format!(
                "rule {RULE}: {described} is {} here and {} on {branch}; the branch that merges second takes the \
                 next number",
                kind.describe_meanings(our_meanings),
                kind.describe_meanings(their_meanings)
            ),
        });
    }
    violations
}
