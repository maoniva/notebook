"""Reads what a scenario's `kinds` or `drift` step saved: a line for each run of one kind down a line of the window, as
`<kind>,<x>,<top>,<bottom>`. The app looks at one point in every whole point of the height, so a run whose last look
was at `bottom` reaches to the next look."""

POINTS_BETWEEN_LOOKS = 1


def kind_at(kinds_file, y):
    with open(kinds_file, encoding="utf-8") as saved:
        runs = [line.split(",") for line in saved.read().split()]
    for kind, _, top, bottom in runs:
        if float(top) <= y < float(bottom) + POINTS_BETWEEN_LOOKS:
            return kind
    return None
