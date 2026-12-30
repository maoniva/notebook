#!/bin/bash
# iOS's own segmented controls in the settings pane's sheet (#1166). In `chosen` a tap chooses Dark, and a slanted drag
# down across Weight moves it to Light while the sheet stays. A drag up that starts on Weight then scrolls the settings
# and leaves the choices as they were, and so does one that starts beside a control, which may end a few points off as
# the played finger's last move differs. In `reset`, after Light was chosen, Reset Appearance puts the controls back as
# they were at first. In `under` the settings scroll until Mode lies under the tick, which shows over it as it did
# before, and a tap there closes the sheet and chooses nothing. In `closed` a drag down that starts on Font's other
# segment closes the sheet and leaves the font, and the first frame of the settings there has the controls at iOS's
# sizes already. In `dates`, with note dates shown, Space below and Show are iOS's own and choose too. Only the app runs
# it, on a library made by `generate-library` with `--text note.txt` given 20 times, in the simulator of an iPhone 17
# Pro, whose places the taps are. Each move is a launch of its own. The last line says whether every check is as
# expected. For looking at: opened.png and dark.png in `chosen`, iOS's own look in light and dark, and under.png.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s65-segmented-controls-in-the-settings"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1 SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1
export SCENARIO_STDERR="$HOME/Library/Caches/notebook-ios-scenarios-$name"
trap 'rm -f "$SCENARIO_STDERR-app.txt"' EXIT
run() {
  local moment="$1"
  shift
  bash "$here/drive.sh" "$out/$moment" app sleep:1 timeddrag:0.02,0.15,0,330,128,30,128 sleep:1.5 tap:315,803 sleep:2 logged:opened "$@" >/dev/null
  data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
  sqlite3 "$data/Documents/scenario.sqlite" "SELECT setting, value FROM synced_settings
    UNION SELECT setting, value FROM device_settings" > "$out/$moment/settings.txt"
}
read_as() {
  echo "everylabel:$1 shot:$1"
}
close="away:1 tap:366,573 sleep:1.5"
to_the_end="timeddrag:0.05,0.2,0.2,60,830,60,570 sleep:1.2"
to_the_top="timeddrag:0.05,0.2,0.2,60,600,60,830 sleep:1.2"
run chosen $(read_as opened) tap:342,660 sleep:1 $(read_as dark) timeddrag:0.05,0.5,0.2,336,740,190,780 sleep:1 $(read_as light-weight) \
  timeddrag:0.05,0.4,0.4,266,752,266,670 sleep:1 $(read_as from-a-control) timeddrag:0.05,0.4,0.4,60,680,60,762 sleep:1 $(read_as from-beside) $close
run reset $(read_as opened) tap:278,660 sleep:1 $(read_as light) $to_the_end tap:90,810 sleep:1.5 button:Reset sleep:1.5 \
  $to_the_top $(read_as reset) $close
run under $(read_as opened) timeddrag:0.05,0.6,0.5,60,780,60,683 sleep:1 $(read_as under) tap:366,573 sleep:1.5 $(read_as closed) away:1
run closed timeddrag:0.05,0.3,0,320,707,320,868 sleep:1.5 $(read_as closed) $close
show_note_dates_in_a_copy_at "$out/note-dates-shown.sqlite"
run dates $to_the_end $to_the_end $to_the_end $to_the_end $(read_as at-the-end) tap:329,764 sleep:1 $(read_as two-below) \
  tap:221,580 sleep:1.5 $(read_as no-dates) $close
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, re, subprocess, sys

out = sys.argv[1]
WIDTH, HEIGHT = 402, 874
CONTROLS = ("Mode", "Font", "Weight")
IOS_SIZES = "Mode:195x32,Font:206x32,Weight:231x32"
MODE, WEIGHT, TICK = (190, 647, 372, 674), (155, 739, 372, 766), (353, 560, 379, 586)


def labelled(moment, name):
    with open(os.path.join(out, moment, f"app-every-label-{name}.txt")) as file:
        return json.load(file)


def places(moment, name):
    return {label: round(frame["y"]) for label, _, frame in labelled(moment, name) if label in CONTROLS}


def sheet_shows(moment, name):
    return any(label is None and kind == "TextArea" and frame["x"] == 8 for label, kind, frame in labelled(moment, name))


def grey(moment, name):
    return subprocess.run(["ffmpeg", "-v", "error", "-i", os.path.join(out, moment, f"app-{name}.png"), "-vf",
                           f"scale={WIDTH}:{HEIGHT}:flags=area,format=gray", "-f", "rawvideo", "-"],
                          capture_output=True, check=True).stdout


def differing(one, other, area, by=24, down=0):
    """How many of the points of `area` differ by more than `by` of 255 between two pictures, the other's area
    `down` points further down."""
    left, top, right, bottom = area
    return sum(abs(one[y * WIDTH + x] - other[(y + down) * WIDTH + x]) > by for y in range(top, bottom) for x in range(left, right))


def settings(moment):
    with open(os.path.join(out, moment, "settings.txt")) as file:
        return dict(line.split("|") for line in file.read().splitlines())


checks = []


def check(what, passed, seen):
    checks.append(passed)
    print(f"{'pass' if passed else 'FAIL'}: {what} ({seen})")


opened = places("chosen", "opened")
check("the three controls are iOS's own", list(opened) == list(CONTROLS), opened)
check("a tap chooses Dark, and it is saved", settings("chosen").get("appearance_mode") == "dark", settings("chosen"))
check("a slanted drag across chooses Light, and it is saved and kept through the drags after it", settings("chosen").get("font_weight") == "300", settings("chosen"))
moved = differing(grey("chosen", "dark"), grey("chosen", "light-weight"), WEIGHT)
check("and Weight shows it", moved > 200, moved)
check("the sheet stays where it is", places("chosen", "light-weight") == opened, places("chosen", "light-weight"))
scrolled = places("chosen", "from-a-control")
check("a drag up from a control scrolls the settings", "Weight" in scrolled and 60 <= opened["Weight"] - scrolled["Weight"] <= 85, scrolled)
back = places("chosen", "from-beside")
check("a drag down from beside a control scrolls them back", list(back) == list(CONTROLS) and all(abs(back[control] - opened[control]) <= 5 for control in CONTROLS), back)
at_first, light, reset = (grey("reset", name) for name in ("opened", "light", "reset"))
shift = back.get("Weight", 0) - opened["Weight"]
kept = differing(grey("chosen", "light-weight"), grey("chosen", "from-beside"), WEIGHT, down=shift)
check("and Weight still shows Light", kept < 600, kept)
check("a tap on Light moves Mode's choice", differing(at_first, light, MODE) > 200, differing(at_first, light, MODE))
check("Reset Appearance puts it back", places("reset", "reset") == opened and differing(at_first, reset, MODE) < 20,
      (places("reset", "reset"), differing(at_first, reset, MODE)))
under = places("under", "under")
check("Mode scrolls to under the tick", "Mode" in under and abs(under["Mode"] + 15 - 573) <= 12, under)
over = differing(grey("under", "opened"), grey("under", "under"), TICK, by=10)
check("the tick shows over it as before", over < 20, over)
check("a tap there closes the sheet", not sheet_shows("under", "closed"), labelled("under", "closed"))
check("and chooses nothing", "appearance_mode" not in settings("under"), settings("under"))
check("a drag down from a control closes the sheet", not sheet_shows("closed", "closed"), labelled("closed", "closed"))
check("and leaves the font", "font" not in settings("closed"), settings("closed"))
with open(os.path.join(out, "closed", "app-logged-opened.txt"), errors="replace") as file:
    sizes = re.findall(r"^sheet drawn: .* segmented_controls=(.*)$", file.read(), re.M)
check("the first frame has the controls at iOS's sizes", sizes[:1] == [IOS_SIZES], sizes)
at_the_end = [label for label, _, _ in labelled("dates", "at-the-end")]
check("Show and Space below are iOS's own", "Show" in at_the_end and "Space below" in at_the_end, at_the_end)
check("a tap chooses 2 lines below", settings("dates").get("note_date_space_below") == "2", settings("dates"))
check("and a tap on None hides the note dates", settings("dates").get("note_date_shown") == "none", settings("dates"))
print("ALL AS EXPECTED" if all(checks) else "NOT AS EXPECTED")
PY
