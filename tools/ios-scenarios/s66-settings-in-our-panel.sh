#!/bin/bash
# The settings in our own panel on the iPhone (#1171), which the app shows there only when asked, with iOS's segmented
# controls in it. In `chosen` a tap chooses Dark and a drag across Weight chooses Light. A drag up that starts on Weight
# then scrolls the panel and leaves the choices as they were, with the notebook behind still, and a drag down from Weight
# scrolls it back. In `under` the settings scroll until Mode lies under the panel's header, which covers it, and a tap on
# the header there chooses nothing. Done closes the panel. The first frame of the settings has the controls at iOS's sizes
# already. Only the app runs it, on a library made by `generate-library` with `--text note.txt` given 20 times, in the
# simulator of an iPhone 17 Pro, whose places the taps are. Each move is a launch of its own. The last line says whether
# every check is as expected. For looking at: opened.png, dark.png and from-a-control.png in `chosen`, and under.png.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s66-settings-in-our-panel"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1 SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1 SIMCTL_CHILD_NOTEBOOK_SCENARIO_SETTINGS_IN_OUR_PANEL=1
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
close="tap:363,88 sleep:1.5"
run chosen $(read_as opened) tap:350,182 sleep:1 $(read_as dark) timeddrag:0.05,0.5,0.2,336,278,190,278 sleep:1 $(read_as light-weight) \
  timeddrag:0.05,0.4,0.4,266,278,266,208 sleep:1 $(read_as from-a-control) timeddrag:0.05,0.4,0.4,266,208,266,278 sleep:1 $(read_as back) $close
run under $(read_as opened) timeddrag:0.05,0.4,0.4,266,278,266,193 sleep:1 $(read_as under) tap:300,100 sleep:1 $close $(read_as closed)
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, re, subprocess, sys

out = sys.argv[1]
WIDTH, HEIGHT = 402, 874
CONTROLS = ("Mode", "Font", "Weight")
IOS_SIZES = "Mode:195x32,Font:206x32,Weight:231x32"
HEADER = (187, 76, 380, 111)


def labelled(moment, name):
    with open(os.path.join(out, moment, f"app-every-label-{name}.txt")) as file:
        return json.load(file)


def places(moment, name):
    return {label: round(frame["y"]) for label, _, frame in labelled(moment, name) if label in CONTROLS}


def notebook(moment, name):
    return [round(frame["y"]) for label, kind, frame in labelled(moment, name) if label is None and kind == "TextArea" and frame["x"] == 0]


def grey(moment, name):
    return subprocess.run(["ffmpeg", "-v", "error", "-i", os.path.join(out, moment, f"app-{name}.png"), "-vf",
                           f"scale={WIDTH}:{HEIGHT}:flags=area,format=gray", "-f", "rawvideo", "-"],
                          capture_output=True, check=True).stdout


def differing(one, other, area, by=24):
    left, top, right, bottom = area
    return sum(abs(one[y * WIDTH + x] - other[y * WIDTH + x]) > by for y in range(top, bottom) for x in range(left, right))


def settings(moment):
    with open(os.path.join(out, moment, "settings.txt")) as file:
        return dict(line.split("|") for line in file.read().splitlines())


checks = []


def check(what, passed, seen):
    checks.append(passed)
    print(f"{'pass' if passed else 'FAIL'}: {what} ({seen})")


opened = places("chosen", "opened")
check("the three controls are iOS's own, in the panel", opened == {"Mode": 166, "Font": 214, "Weight": 262}, opened)
with open(os.path.join(out, "chosen", "app-logged-opened.txt"), errors="replace") as file:
    log = file.read()
sizes = re.findall(r"^app area drawn: .* segmented_controls=(.*)$", log, re.M)
check("no sheet shows", "sheet drawn" not in log, log.count("sheet drawn"))
check("the first frame has the controls at iOS's sizes, and so has each after it", set(sizes) == {IOS_SIZES}, (len(sizes), set(sizes)))
check("a tap chooses Dark, and it is saved", settings("chosen").get("appearance_mode") == "dark", settings("chosen"))
check("a drag across chooses Light, kept through the drags after it", settings("chosen").get("font_weight") == "300", settings("chosen"))
check("the panel stays where it is through it", places("chosen", "light-weight") == opened, places("chosen", "light-weight"))
scrolled = places("chosen", "from-a-control")
check("a drag up from a control scrolls the panel", "Weight" in scrolled and 50 <= opened["Weight"] - scrolled["Weight"] <= 75, scrolled)
still = [notebook("chosen", name) for name in ("light-weight", "from-a-control", "back")]
check("and the notebook behind stays still", len(still[0]) == 1 and still[0] == still[1] == still[2], still)
back = places("chosen", "back")
check("a drag down from a control scrolls it back", list(back) == list(CONTROLS) and all(abs(back[control] - opened[control]) <= 5 for control in CONTROLS), back)
under = places("under", "under")
check("Mode scrolls to under the header", 75 <= under.get("Mode", 0) <= 105, under)
over = differing(grey("under", "opened"), grey("under", "under"), HEADER)
check("the header covers it", over < 20, over)
check("a tap there chooses nothing", "appearance_mode" not in settings("under"), settings("under"))
check("and the drag left the weight", "font_weight" not in settings("under"), settings("under"))
check("Done closes the panel, and its controls go", places("under", "closed") == {}, places("under", "closed"))
print("ALL AS EXPECTED" if all(checks) else "NOT AS EXPECTED")
PY
