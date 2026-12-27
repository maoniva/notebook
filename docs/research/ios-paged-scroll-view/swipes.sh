# The swipes both sides are given, or those SWIPE_NAMES lists, sourced by run.sh and by s34-pane-settle.sh and
# s37-short-flicks-change-pane.sh in tools/ios-scenarios/. Each is a name and the finger's x at each sixtieth of a
# second for a swipe to the left; it lifts a sixtieth after it has reached the last. The steady ones keep one speed; a
# flick starts slowly and is fastest as it lifts, as a thumb's does; those named for a travel, such as 90pt-300, go
# that far at one speed, less than half the screen, so that the page they pick rests on their speed. The speeds named
# are those asked for; settle.py works out each swipe's own from its touches.
swipe_names="${SWIPE_NAMES:-steady-300 steady-600 steady-1200 steady-2400 steady-4800 flick-to-1800 flick-to-3600 flick-to-6000 slowing-to-300 40pt-300 40pt-450 40pt-600 40pt-900 90pt-150 90pt-240 90pt-300 90pt-360 90pt-600 150pt-150 150pt-240 150pt-300 150pt-360}"
swipe_places() {
  python3 -I - "$1" "${2:-left}" <<'PY'
import sys
name, way = sys.argv[1:]
kind, speed = name.rsplit("-", 1)
speed = float(speed)
step = 1 / 60
if name.startswith("steady"):
    travel = 250
    count = max(2, round(travel / (speed * step)))
    steps = [speed * step] * count
elif name.startswith("flick"):
    shares = [0.05, 0.1, 0.2, 0.4, 0.7, 1.0]
    steps = [speed * step * share for share in shares]
elif name.startswith("slowing"):
    shares = [6, 6, 5, 4, 3, 2, 1, 1]
    steps = [speed * step * share for share in shares]
else:
    steps = [speed * step] * max(3, round(float(kind[:-2]) / (speed * step)))
x = 360.0
places = [x]
for one in steps:
    x -= one
    places.append(x)
if way == "right":
    places = [402 - x for x in places]
print(" ".join(f"{x:.2f}" for x in places))
PY
}
# The step of hid.sh, timed so that the same swipe has the same speed each time, that makes the swipe at height $2, the finger held still for 0.02 s first.
swipe_drag() {
  places="$(swipe_places "$1" "$3")"
  count=$(($(echo "$places" | wc -w) - 1))
  points="$(for x in $places; do printf ',%s,%s' "$x" "$2"; done)"
  echo "timeddrag:0.02,$(python3 -I -c "print($count / 60)"),0$points"
}
