#!/bin/bash
# iOS's Paste and our Copy beside it fade and grow as one as the toolbar comes and goes (#1164, #1172). The screen is
# filmed while a double tap on the word "first" brings the toolbar, and while a tap on the paper takes it away. In
# every frame the ink of Paste is as strong, beside its strength at rest, as Copy's is, and as far from Copy as Copy
# is from Cut. A film fails in which Paste is missing at rest, or is a frame late: with SCENARIO_PASTE_MISSING=1 the
# check reads the film as if Paste were not there, and with SCENARIO_PASTE_LATE_BY=1 as if it were late. Only the app
# runs it, on a library made by `generate-library --text short-note.txt`, in the simulator of an iPhone 17 Pro, whose
# places the taps and the measuring go by. It needs `ffmpeg`. The last line says whether every check is as expected.
# The films are for looking at.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s68-toolbar-comes-and-goes"
rm -rf "$out"
mkdir -p "$out"
printf 'pasted' | xcrun simctl pbcopy "$SCENARIO_UDID"
bash "$here/scenario.sh" keyboards "en_US@sw=QWERTY;hw=Automatic" "emoji@sw=Emoji"
launch_past_the_keyboards_tip
for turn in first second third; do
  film "$out/$turn-comes" "dtap:62,367"
  film "$out/$turn-goes" "tap:300,420"
done
xcrun simctl terminate "$SCENARIO_UDID" "$SCENARIO_BUNDLE" 2>/dev/null || true
python3 -I - "$out" "${SCENARIO_PASTE_LATE_BY:-0}" "${SCENARIO_PASTE_MISSING:-0}" <<'PY' | tee "$out/checks.txt"
import os, subprocess, sys

out, late_by, paste_is_missing = sys.argv[1], int(sys.argv[2]), sys.argv[3] == "1"
PIXELS_TO_A_POINT = 3
LEFT, TOP, WIDTH, HEIGHT = 0, 298, 402, 40
LABELS = 3
GAP_BETWEEN_LABELS = 7 * PIXELS_TO_A_POINT
FAINTEST = 20
MIDDLE_OF_PASTE_AT_REST, PLACE_OFF_BY = 176, 3
STRENGTH_OFF_BY, DISTANCE_OFF_BY = 0.15, 0.02
FADING_FRAMES_OF_THREE_FILMS = 6


def strips(name):
    size = WIDTH * PIXELS_TO_A_POINT, HEIGHT * PIXELS_TO_A_POINT
    film = subprocess.run(["ffmpeg", "-v", "error", "-i", os.path.join(out, f"{name}.mp4"), "-fps_mode", "passthrough", "-vf",
                           f"crop={size[0]}:{size[1]}:{LEFT * PIXELS_TO_A_POINT}:{TOP * PIXELS_TO_A_POINT},format=gray",
                           "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
    return [film[start:start + size[0] * size[1]] for start in range(0, len(film), size[0] * size[1])]


def labels(strip):
    """The strength of the ink of Cut, Copy and Paste, from their darkest places, and the middle of each across, in
    points; None where no three runs of ink are strong enough to be told from the paper and the lines between them."""
    row = WIDTH * PIXELS_TO_A_POINT
    paper = sorted(strip)[len(strip) // 2]
    strengths = [paper - min(strip[across::row]) for across in range(row)]
    if max(strengths) < FAINTEST:
        return None
    inked = [across for across, strength in enumerate(strengths) if strength > max(strengths) / 2]
    groups = [[inked[0]]]
    for across in inked[1:]:
        if across - groups[-1][-1] > GAP_BETWEEN_LABELS:
            groups.append([])
        groups[-1].append(across)
    if paste_is_missing:
        del groups[LABELS - 1 : LABELS]
    if len(groups) < LABELS:
        return None
    return [(max(strengths[group[0]:group[-1] + 1]), (group[0] + group[-1]) / 2 / PIXELS_TO_A_POINT) for group in groups[:LABELS]]


def moment(cut, copy, paste, at_rest):
    """Of one frame, beside the frame at rest: the strengths of Copy and Paste, and how far each of Cut and Paste is
    from Copy."""
    cut_there, copy_there, paste_there = at_rest
    return (round(copy[0] / copy_there[0], 3), round(paste[0] / paste_there[0], 3),
            round((copy[1] - cut[1]) / (copy_there[1] - cut_there[1]), 3),
            round((paste[1] - copy[1]) / (paste_there[1] - copy_there[1]), 3))


def check(name):
    seen = [labels(strip) for strip in strips(name)]
    at_rest = seen[-1 if name.endswith("comes") else 0]
    if at_rest is None:
        print(f"FAIL: {name} (no toolbar in the frame at rest)")
        return False, 0
    middle_of_third = at_rest[2][1]
    if abs(middle_of_third - MIDDLE_OF_PASTE_AT_REST) > PLACE_OFF_BY:
        print(f"FAIL: {name} (no Paste at rest: the third label's middle lies at {middle_of_third:.0f} across, Paste's at {MIDDLE_OF_PASTE_AT_REST})")
        return False, 0
    shown = [(frame, late) for frame, late in zip(seen[late_by:], seen) if frame and late]
    moments = [moment(frame[0], frame[1], late[2], at_rest) for frame, late in shown]
    fading = sorted({found for found in moments if min(found[:2]) < 0.97})
    passed = all(abs(ours - theirs) <= STRENGTH_OFF_BY and abs(near - far) <= DISTANCE_OFF_BY
                 for ours, theirs, near, far in fading)
    print(f"{'pass' if passed else 'FAIL'}: {name} (strengths of Copy and Paste, distances of Cut and Paste from Copy: {fading})")
    return passed, len(fading)


def check_all(way):
    films = [check(f"{turn}-{way}") for turn in ("first", "second", "third")]
    frames = sum(count for _, count in films)
    enough = frames >= FADING_FRAMES_OF_THREE_FILMS
    print(f"{'pass' if enough else 'FAIL'}: {way}: the films show the fade in at least {FADING_FRAMES_OF_THREE_FILMS} frames ({frames})")
    return enough and all(passed for passed, _ in films)


results = [check_all(way) for way in ("comes", "goes")]
print("ALL AS EXPECTED" if all(results) else "NOT AS EXPECTED")
PY
