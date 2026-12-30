#!/bin/bash
# Touches and keys for the app in front, as idb sends them. Places are the app's own points. For an app wider than it is
# high they are turned as UIInterfaceOrientationLandscapeRight has it, the only one it knows: an app in LandscapeLeft would
# get them mirrored, so a scenario locks its app to LandscapeRight first (s63).
set -euo pipefail
source "$(dirname "$0")/env.sh"
python="$(head -1 "$(command -v idb)" | cut -c3-)"
"$python" -I - "$SCENARIO_UDID" "$@" <<'PY'
import asyncio, json, logging, subprocess, sys, time

from idb.common.types import DomainSocketAddress, HIDDelay, HIDDirection, HIDKey, HIDPress, HIDTouch, Point
from idb.grpc.client import Client

KEYCODES = {chr(ord("a") + i): 4 + i for i in range(26)}
KEYCODES.update({str(i): 30 + (i - 1) for i in range(1, 10)})
KEYCODES.update({"0": 39, "return": 40, "escape": 41, "backspace": 42, "tab": 43, "space": 44, "-": 45, "=": 46,
                 "[": 47, "]": 48, "\\": 49, ";": 51, "'": 52, "`": 53, ",": 54, ".": 55, "/": 56,
                 "right": 79, "left": 80, "down": 81, "up": 82,
                 "shift": 225, "ctrl": 224, "alt": 226, "cmd": 227})
SHIFTED = {'"': "'", "!": "1", "?": "/", ":": ";", "(": "9", ")": "0"}
ALIASES = {"\n": "return", "⌫": "delete"}


def press(code, direction):
    return HIDPress(action=HIDKey(keycode=code), direction=direction)


def chord(names):
    codes = [KEYCODES[name] for name in names.split("+")]
    events = [press(code, HIDDirection.DOWN) for code in codes]
    events += [press(code, HIDDirection.UP) for code in reversed(codes)]
    return events


def hardware_text(text):
    events = []
    for character in text:
        if character.isupper() or character in SHIFTED:
            events += chord("shift+" + SHIFTED.get(character, character.lower()))
        else:
            events += chord({" ": "space", "\n": "return"}.get(character, character))
        events.append(HIDDelay(duration=0.03))
    return events


SCALE = [1.0]
HEIGHT_ON_ITS_SIDE = [None]


def on_the_device(x, y):
    if HEIGHT_ON_ITS_SIDE[0] is not None:
        x, y = HEIGHT_ON_ITS_SIDE[0] - y, x
    return Point(x=x * SCALE[0], y=y * SCALE[0])


def tap(x, y, hold=0.05):
    point = on_the_device(x, y)
    return [HIDPress(action=HIDTouch(point=point), direction=HIDDirection.DOWN), HIDDelay(duration=hold),
            HIDPress(action=HIDTouch(point=point), direction=HIDDirection.UP)]


def touch(x, y, direction):
    return HIDPress(action=HIDTouch(point=on_the_device(x, y)), direction=direction)


def taps(x, y, count):
    events = []
    for index in range(count):
        events += [touch(x, y, HIDDirection.DOWN), HIDDelay(duration=0.04), touch(x, y, HIDDirection.UP)]
        if index + 1 < count:
            events.append(HIDDelay(duration=0.09))
    return events


def drag(argument):
    values = [float(value) for value in argument.split(",")]
    before, seconds, after = values[:3]
    points = list(zip(values[3::2], values[4::2]))
    events = [touch(*points[0], HIDDirection.DOWN), HIDDelay(duration=before)]
    for start, end in zip(points, points[1:]):
        steps = max(1, round(seconds / (len(points) - 1) * 60))
        for step in range(1, steps + 1):
            share = step / steps
            events += [touch(start[0] + (end[0] - start[0]) * share, start[1] + (end[1] - start[1]) * share, HIDDirection.DOWN), HIDDelay(duration=1 / 60)]
    events += [HIDDelay(duration=after), touch(*points[-1], HIDDirection.UP)]
    return events


def glide(argument):
    """A finger pressed at a point, moved to another in a time, then held there, moving by `jitter` points down and
    back every `period` seconds, as a resting finger does, or held still when `jitter` is 0."""
    before, approach, hold, jitter, period, x0, y0, x1, y1 = (float(value) for value in argument.split(","))
    events = [touch(x0, y0, HIDDirection.DOWN), HIDDelay(duration=before)]
    steps = max(1, round(approach * 60))
    for step in range(1, steps + 1):
        share = step / steps
        events += [touch(x0 + (x1 - x0) * share, y0 + (y1 - y0) * share, HIDDirection.DOWN), HIDDelay(duration=1 / 60)]
    if jitter != 0 and period > 0:
        for index in range(int(hold / period)):
            events += [touch(x1, y1 + (jitter if index % 2 == 0 else 0), HIDDirection.DOWN), HIDDelay(duration=period)]
    else:
        events.append(HIDDelay(duration=hold))
    events.append(touch(x1, y1, HIDDirection.UP))
    return events


async def on_time(events):
    """`events` with each delay waited out here, by one clock from the first event, so that a late event makes no later
    one late. idb's companion waits up to half as long again as it is asked, by a different amount each time."""
    due = time.perf_counter()
    for event in events:
        if not isinstance(event, HIDDelay):
            yield event
            continue
        due += event.duration
        await asyncio.sleep(max(0.0, due - time.perf_counter() - 0.012))
        while time.perf_counter() < due:
            await asyncio.sleep(0)


def later_shot(argument):
    delay, _, path = argument.partition(",")
    subprocess.Popen(["bash", "-c", f"sleep {delay}; xcrun simctl io {UDID} screenshot {path} >/dev/null 2>&1"])


async def elements(client):
    output = subprocess.run(["idb", "ui", "describe-all", "--udid", UDID, "--json"], capture_output=True, text=True, check=True).stdout
    return json.loads(output)


async def find(client, label, kind=None, left_of=float("inf")):
    for element in await elements(client):
        if kind is not None and element.get("type") != kind:
            continue
        if element["frame"]["x"] + element["frame"]["width"] / 2 >= left_of:
            continue
        text = element.get("AXLabel") or ""
        if text == label or text.startswith(label + ", "):
            frame = element["frame"]
            return frame["x"] + frame["width"] / 2, frame["y"] + frame["height"] / 2
    return None


async def keymap(client):
    keys = {}
    for element in await elements(client):
        label = element.get("AXLabel") or ""
        if element.get("type") in ("Button", "Key") or element.get("role") == "AXButton":
            frame = element["frame"]
            if frame["y"] > 400:
                keys.setdefault(label, (frame["x"] + frame["width"] / 2, frame["y"] + frame["height"] / 2))
    return keys


async def stable_keymap(client):
    keys = await keymap(client)
    for _ in range(10):
        await asyncio.sleep(0.3)
        again = await keymap(client)
        if again == keys and keys:
            return keys
        keys = again
    return keys


async def soft_type(client, text, pause):
    keys = await stable_keymap(client)
    for character in text:
        label = ALIASES.get(character, character)
        point = keys.get(label) or keys.get(label.lower()) or keys.get(label.upper())
        if point is None:
            keys = await keymap(client)
            point = keys.get(label) or keys.get(label.lower()) or keys.get(label.upper())
        if point is None:
            for switch in ("more", "numbers", "letters"):
                if switch in keys:
                    await client.send_events(tap(*keys[switch]))
                    await asyncio.sleep(0.4)
                    keys = await keymap(client)
                    point = keys.get(label)
                    if point:
                        break
        if point is None:
            raise SystemExit(f"no key {label!r}; keys: {sorted(keys)}")
        await client.send_events(tap(*point))
        await asyncio.sleep(pause)


def bring_back_the_on_screen_keyboard():
    """iOS hides its keyboard when a hardware keyboard types, and shows it again once that keyboard is disconnected.
    idb connects it again for the next key."""
    said = subprocess.run(["idb", "set", "hardware-keyboard", "disable", "--udid", UDID], capture_output=True, text=True)
    if said.returncode != 0:
        raise SystemExit(f"the hardware keyboard was not disconnected: {said.stderr.strip()}")


ON_SCREEN_KEYBOARD_STEPS = ("soft", "spacedrag", "spaceglide", "candidate", "keys")
UDID = sys.argv[1]


async def main(udid, steps):
    address = DomainSocketAddress(path=f"/tmp/idb/{udid}_companion.sock")
    described = json.loads(subprocess.run(["idb", "describe", "--udid", UDID, "--json"], capture_output=True, text=True, check=True).stdout)
    async with Client.build(address=address, logger=logging.getLogger("hid")) as client:
        application = [e for e in await elements(client) if e.get("type") == "Application"]
        if application and application[0]["frame"]["width"] > 0:
            window = application[0]["frame"]
            SCALE[0] = described["screen_dimensions"]["width_points"] / min(window["width"], window["height"])
            if window["width"] > window["height"]:
                HEIGHT_ON_ITS_SIDE[0] = window["height"]
        pause = 0.25
        hardware_keyboard_typed = False
        for step in steps:
            verb, _, argument = step.partition(":")
            if hardware_keyboard_typed and verb in ON_SCREEN_KEYBOARD_STEPS:
                bring_back_the_on_screen_keyboard()
                hardware_keyboard_typed = False
            hardware_keyboard_typed = hardware_keyboard_typed or verb in ("hw", "chord")
            if verb == "pause":
                pause = float(argument)
            elif verb == "wait":
                await asyncio.sleep(float(argument))
            elif verb == "tap":
                x, y = (float(value) for value in argument.split(","))
                await client.send_events(tap(x, y))
            elif verb in ("dtap", "ttap"):
                x, y = (float(value) for value in argument.split(","))
                await client.send_events(taps(x, y, 2 if verb == "dtap" else 3))
            elif verb == "hold":
                x, y, seconds = (float(value) for value in argument.split(","))
                await client.send_events([touch(x, y, HIDDirection.DOWN), HIDDelay(duration=seconds), touch(x, y, HIDDirection.UP)])
            elif verb == "drag":
                await client.send_events(drag(argument))
            elif verb == "timeddrag":
                await client.hid(on_time(drag(argument)))
            elif verb == "spacedrag":
                keys = await stable_keymap(client)
                space = keys.get(" ")
                if space is None:
                    raise SystemExit(f"no space key; keys: {sorted(keys)}")
                values = [float(value) for value in argument.split(",")]
                offsets = [(0.0, 0.0)] + list(zip(values[3::2], values[4::2]))
                points = [f"{space[0] + dx:.1f},{space[1] + dy:.1f}" for dx, dy in offsets]
                await client.send_events(drag(",".join([str(value) for value in values[:3]] + points)))
            elif verb == "spaceglide":
                keys = await stable_keymap(client)
                space = keys.get(" ")
                if space is None:
                    raise SystemExit(f"no space key; keys: {sorted(keys)}")
                before, approach, hold, jitter, period, dx, dy = (float(value) for value in argument.split(","))
                await client.send_events(glide(",".join(str(value) for value in (
                    before, approach, hold, jitter, period, space[0], space[1], space[0] + dx, space[1] + dy))))
            elif verb == "glide":
                await client.send_events(glide(argument))
            elif verb == "bgshot":
                later_shot(argument)
            elif verb == "menu":
                print("menu", json.dumps([(e.get("AXLabel"), e.get("type"), e["frame"]) for e in await elements(client) if e.get("type") != "Application" and e["frame"]["y"] < 470], ensure_ascii=False))
            elif verb == "maybe":
                point = await find(client, argument)
                if point is not None:
                    await client.send_events(tap(*point))
                    await asyncio.sleep(1)
            elif verb in ("label", "button"):
                point = await find(client, argument, "Button" if verb == "button" else None)
                if point is None:
                    raise SystemExit(f"no {'button' if verb == 'button' else 'element'} labelled {argument!r}")
                await client.send_events(tap(*point))
            elif verb == "labelleft":
                across, _, label = argument.partition(",")
                point = await find(client, label, left_of=float(across))
                if point is None:
                    raise SystemExit(f"nothing labelled {label!r} left of {across}")
                await client.send_events(tap(*point))
            elif verb == "candidate":
                described = await elements(client)
                offered = [e for e in described if e["frame"]["y"] > 400 and e.get("type") != "Application" and (e.get("AXLabel") or "") not in ("", "More suggestions", "Close more suggestions")]
                bar_top = min((e["frame"]["y"] for e in offered), default=0)
                row = sorted((e for e in offered if abs(e["frame"]["y"] - bar_top) < 10), key=lambda e: e["frame"]["x"])
                if len(row) <= int(argument):
                    raise SystemExit(f"no candidate {argument}: {[e.get('AXLabel') for e in row]}")
                chosen = row[int(argument)]
                print("candidate", chosen.get("AXLabel", "").split(",")[0])
                frame = chosen["frame"]
                await client.send_events(tap(frame["x"] + frame["width"] / 2, frame["y"] + frame["height"] / 2))
            elif verb == "soft":
                await soft_type(client, argument.replace("\\n", "\n"), pause)
            elif verb == "hw":
                await client.send_events(hardware_text(argument.replace("\\n", "\n")))
            elif verb == "chord":
                await client.send_events(chord(argument))
            elif verb == "keys":
                print(json.dumps(sorted((await keymap(client)).items())))
            elif verb == "labels":
                print(json.dumps([(e.get("AXLabel"), e.get("type"), e["frame"]) for e in await elements(client)], ensure_ascii=False))
            else:
                raise SystemExit(f"unknown step {step!r}")
        if hardware_keyboard_typed:
            bring_back_the_on_screen_keyboard()


asyncio.run(main(sys.argv[1], sys.argv[2:]))
PY
