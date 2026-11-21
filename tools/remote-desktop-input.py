#!/usr/bin/python3
"""Presses keys, turns the wheel and moves the pointer in the running GNOME session through Mutter's RemoteDesktop
D-Bus interface, so they take the compositor's own path to the focused window, X11 or Wayland, through its input
method. It reaches the GNOME Shell on the session bus of its environment.

Usage: remote-desktop-input.py <word> ...
       remote-desktop-input.py --lines

A word is a key: one character, or one of the names in KEYSYMS, after any of `ctrl+`, `alt+` and `shift+`, which
hold those keys while it is pressed; `click`, a
press and release of the pointer's left button where it is, two of which make a double click; `sleep<seconds>`,
which waits;
`pointer<x>,<y>,<screen width>,<screen height>`, which moves the pointer to that place on the screen, by way of its
bottom right corner, and a pixel further after a pause, since Mutter tells the window under it only of a motion
after the pointer arrived; or `wheel-up<n>` or `wheel-down<n>`, which
turns the wheel n clicks, 4 ms apart.

With --lines it reads commands from standard input, one a line, and writes `done` after each:
`keys <word> ...`, `type <milliseconds apart> <text>`, and `wheel <up|down> <clicks> <milliseconds apart>`.
"""
import sys
import time

from gi.repository import Gio, GLib

KEYSYMS = {"space": 0x20, "Return": 0xFF0D, "BackSpace": 0xFF08, "Escape": 0xFF1B, "Right": 0xFF53,
           "Up": 0xFF52, "Down": 0xFF54}
MODIFIER_KEYSYMS = {"ctrl": 0xFFE3, "alt": 0xFFE9, "shift": 0xFFE1}
LEFT_BUTTON = 0x110
SESSION = "org.gnome.Mutter.RemoteDesktop.Session"
VERTICAL = 0
FAR_AWAY = 100000.0
WHEEL_CLICK_GAP = 0.004
SETTLING = 0.3

bus = Gio.bus_get_sync(Gio.BusType.SESSION)


def call(path, interface, method, arguments=None, reply_type=None):
    reply = GLib.VariantType(reply_type) if reply_type else None
    return bus.call_sync("org.gnome.Mutter.RemoteDesktop", path, interface, method, arguments, reply, 0, -1, None)


def keysym_of(name):
    keysym = KEYSYMS.get(name, ord(name) if len(name) == 1 else None)
    if keysym is None:
        sys.exit(f"remote-desktop-input.py: no keysym for {name!r}")
    return keysym


def press(session, keysym, pressed):
    call(session, SESSION, "NotifyKeyboardKeysym", GLib.Variant("(ub)", (keysym, pressed)))


def tap(session, keysym, gap=0.05):
    press(session, keysym, True)
    time.sleep(gap)
    press(session, keysym, False)


def move_pointer(session, x, y, width, height):
    relative_motion(session, FAR_AWAY, FAR_AWAY)
    relative_motion(session, x - width, y - height)
    time.sleep(SETTLING)
    relative_motion(session, 1.0, 1.0)
    time.sleep(SETTLING)


def relative_motion(session, dx, dy):
    call(session, SESSION, "NotifyPointerMotionRelative", GLib.Variant("(dd)", (dx, dy)))


def turn_wheel(session, direction, clicks, gap):
    step = -1 if direction == "up" else 1
    for _ in range(clicks):
        call(session, SESSION, "NotifyPointerAxisDiscrete", GLib.Variant("(ui)", (VERTICAL, step)))
        time.sleep(gap)


def do_word(session, word):
    if word.startswith("sleep"):
        time.sleep(float(word[len("sleep"):]))
    elif word.startswith("pointer"):
        move_pointer(session, *(float(number) for number in word[len("pointer"):].split(",")))
    elif word.startswith("wheel-"):
        direction = "up" if word.startswith("wheel-up") else "down"
        clicks = int(word[len("wheel-" + direction):])
        turn_wheel(session, direction, clicks, WHEEL_CLICK_GAP)
    elif word == "click":
        call(session, SESSION, "NotifyPointerButton", GLib.Variant("(ib)", (LEFT_BUTTON, True)))
        time.sleep(0.03)
        call(session, SESSION, "NotifyPointerButton", GLib.Variant("(ib)", (LEFT_BUTTON, False)))
        time.sleep(0.05)
    elif "+" in word[1:]:
        *modifiers, key = word.split("+")
        held = [MODIFIER_KEYSYMS[modifier] for modifier in modifiers]
        for keysym in held:
            press(session, keysym, True)
        tap(session, keysym_of(key))
        for keysym in reversed(held):
            press(session, keysym, False)
        time.sleep(0.25)
    else:
        tap(session, keysym_of(word))
        time.sleep(0.25)


def do_line(session, line):
    command, _, rest = line.strip().partition(" ")
    if command == "keys":
        for word in rest.split():
            do_word(session, word)
    elif command == "type":
        gap, _, text = rest.partition(" ")
        for character in text:
            tap(session, keysym_of("space" if character == " " else character), 0.005)
            time.sleep(float(gap) / 1000)
    elif command == "wheel":
        direction, clicks, gap = rest.split()
        turn_wheel(session, direction, int(clicks), float(gap) / 1000)
    else:
        sys.exit(f"remote-desktop-input.py: no command {command!r}")


session = call("/org/gnome/Mutter/RemoteDesktop", "org.gnome.Mutter.RemoteDesktop", "CreateSession", None, "(o)")[0]
call(session, SESSION, "Start")
if sys.argv[1:] == ["--lines"]:
    for line in sys.stdin:
        do_line(session, line)
        print("done", flush=True)
else:
    for word in sys.argv[1:]:
        do_word(session, word)
call(session, SESSION, "Stop")
