# A change is held to its base's instruction counts

A pull request into a spec's branch is held to the instruction counts of the commit it is built on, not to
`baseline.txt`: each count may grow at most 0.5% past its base's count. A pull request into `main` is still held to
`baseline.txt`, with 1% allowed, so a spec's growth over all its tickets is decided once, when the spec lands, with a
reason line. Decided on 26 December 2026 (#932).

- **What went wrong.** The job held every count to the baseline set whenever someone last wrote it. Each ticket of a
  spec added 0.05% to 0.2%, which passed, until the one that took a count past 1% was stopped for growth it did not
  cause, and whose fixer could find nothing in its own change to fix. Over the specs Polish, Appearance settings and
  Spelling that stopped #704, #707 twice, #714, #839 and #895, and took four pull requests by hand to raise or win back
  the counts (#829, #841, #898, and #707's baseline). `placing-the-caret` came into Spelling already 0.61% up, from
  Appearance.
- **The noise.** The same code counted 804,420 instructions for `placing-the-caret` on #894's pull request and 805,906
  on its merge, 0.18% apart, where `docs/speed-measurements.md` gave that count a spread of 0.00%. With 1% to share,
  a count that has drifted near the line passes or fails by chance, and the branch went red after a green pull request
  merged.
- **Why not count the base in every run.** It doubles the job. Each merge into a spec's branch has a push run that
  counts that commit anyway, so the run saves what it counted and the pull requests built on it read it back. The job
  counts the base itself only when nothing was saved, such as when the cache was cleared or the base's run has not
  finished, and then counts the change first and the base after it, with the change's own xtask, so that neither
  count runs the other's build.

## What stands

- **`baseline.txt`** stays the record of each count and the reason it is what it is, and every count needs a line in
  it, as does every script.
- **A change that needs more** than 0.5% sets its line in `baseline.txt` to the count, with the reason. Only a line
  the change itself set to another count or reason, compared with the line as the base holds it, lets the count grow
  past 0.5%, to within 1% of the new line. A baseline left above the base's count by an earlier change that made it
  shrink lets nothing through, so the room it leaves is not spent without a reason; setting it to the count, which may
  lower it, does.
- **A spec's pull request into `main`** fails when a count has grown past 1% of its baseline over the spec. Its baseline
  is then set, from that run's counts, with the spec's reason (`cargo xtask instruction-counts --measured <file>
  --write "<why>"`).

- **A merge may leave a count 1% past the commit before it,** twice what a change may add. The merge is another
  count of the change, beside whatever merged since its pull request was counted. On 29 December 2026 #1087 passed with
  `placing-the-caret` at +0.40%, 2,720 instructions; merged three minutes after #1100, which had made the same count
  smaller, it came out at +0.51%, 3,401 instructions, the rest being noise or the two changes together, though the
  count was 0.75% under its baseline. The branch went red for growth the pull request had not shown, and held the
  merges behind it. The pull request's 0.5% still limits each change, and `main`'s 1% the spec. A run by hand on the
  branch is judged as its merge was.
- **A push that makes a branch is held to `baseline.txt`,** as `main` is, since it replaces no commit. It was held to
  the first parent of its commit until `spec-native` was made on 28 December 2026 from the merge of a whole spec
  into `main` (#939): the spec's growth of `switching-notebooks` over eighteen tickets, 0.52%, was taken for one
  change's, and the new branch started red. A branch made partway through another spec, whose counts may stand more than
  1% past their baselines, still starts red; the next merge into it is held to its own base and passes.
- **A count starts and ends with the other threads done.** The storage thread merges the search index after it has
  answered a save. That merge, about 46,000 instructions, fell in the count or after it by how the threads took turns,
  mostly the same way through a whole job, so `saving` came out up to 1.4% apart on the same code (#981). The script
  runner now sleeps 100 ms inside each counted step, and for a second before the first, so that nothing the setup left
  running, such as closing an earlier launch's library, is counted. Sixteen counts on eight of GitHub's runners, of
  five processor models, then put `saving` 0.14% apart and no interaction more than 0.25%.
- **A count that moved past what a change may add, up or down, is counted twice more**, after a merge too, and the
  middle of the three stands and is saved. It catches a count that jumps in one run, and not one that holds for a whole job, as `saving`'s did. A
  growth the change made shows in every run and still fails.

## Consequences

- A merge into a spec's branch is checked against the commit before it, so a merge that leaves a count more than 1%
  past that commit's turns the branch red, and the run says which merge did it.
- The allowance for a change, 0.5%, sits above the noise seen so far and below the spec's 1%. If the noise grows past
  it, counts will fail by chance again, and the allowance or the counting changes.
- GitHub's cache keeps an entry seven days unless it is read, and drops the oldest when the repository passes 10 GB. A
  pull request whose base was counted longer ago than that counts it again, which takes about as long as its own count.
