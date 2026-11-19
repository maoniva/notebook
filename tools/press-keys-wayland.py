#!/usr/bin/python3
"""Presses keys in the running GNOME session through Mutter's RemoteDesktop D-Bus interface, so they take the
compositor's own path to the focused window, through its input method.

Usage: press-keys-wayland.py <key or sleep<seconds>> ...

A key is one character, or one of the names in KEYSYMS. `sleep0.5` waits half a second.
"""
import sys
import time

from gi.repository import Gio, GLib

KEYSYMS = {"space": 0x20, "Return": 0xFF0D, "BackSpace": 0xFF08, "Escape": 0xFF1B}
SESSION = "org.gnome.Mutter.RemoteDesktop.Session"

bus = Gio.bus_get_sync(Gio.BusType.SESSION)


def call(path, interface, method, arguments=None, reply_type=None):
    reply = GLib.VariantType(reply_type) if reply_type else None
    return bus.call_sync("org.gnome.Mutter.RemoteDesktop", path, interface, method, arguments, reply, 0, -1, None)


session = call("/org/gnome/Mutter/RemoteDesktop", "org.gnome.Mutter.RemoteDesktop", "CreateSession", None, "(o)")[0]
call(session, SESSION, "Start")
for word in sys.argv[1:]:
    if word.startswith("sleep"):
        time.sleep(float(word[len("sleep"):]))
        continue
    keysym = KEYSYMS.get(word, ord(word) if len(word) == 1 else None)
    if keysym is None:
        sys.exit(f"press-keys-wayland.py: no keysym for {word!r}")
    for pressed in (True, False):
        call(session, SESSION, "NotifyKeyboardKeysym", GLib.Variant("(ub)", (keysym, pressed)))
        time.sleep(0.05)
    time.sleep(0.25)
call(session, SESSION, "Stop")
