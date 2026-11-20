#!/bin/bash
# Compares each dump of the app with the reference's dump of the same name. The app's dump holds its input text, a
# stretch of whole blocks around the selection, so it is compared with the stretch of the reference's text that
# lines up with the selection: the same text, selection and marked range there make "same".
set -euo pipefail
python3 -I - "$1" <<'PY'
import glob, json, os, sys
directory = sys.argv[1]
def units(text):
    return text.encode("utf-16-le")
def window(text, start, end):
    data = units(text)
    return data[max(0, start - 40) * 2:start * 2].decode("utf-16-le", "replace"), data[end * 2:(end + 40) * 2].decode("utf-16-le", "replace")
ok = True
for app_path in sorted(glob.glob(os.path.join(directory, "app-*.json"))):
    name = os.path.basename(app_path)[4:-5]
    ref_path = os.path.join(directory, f"ref-{name}.json")
    if not os.path.exists(ref_path):
        continue
    app, ref = json.load(open(app_path)), json.load(open(ref_path))
    shift = ref["selection"][0] - app["selection"][0]
    app_text = units(app["text"])
    ref_part = units(ref["text"])[shift * 2:shift * 2 + len(app_text)] if shift >= 0 else b""
    starts_a_block = shift == 0 or units(ref["text"])[shift * 2 - 2:shift * 2] == units("\n")
    same_text = shift >= 0 and starts_a_block and ref_part == app_text
    same_selection = [s + shift for s in app["selection"]] == ref["selection"]
    app_marked = [m + shift for m in app["marked"]] if "marked" in app else None
    same_marked = app_marked == ref.get("marked")
    verdict = "same" if same_text and same_selection and same_marked else "DIFFERENT"
    ok &= verdict == "same"
    print(f"{name}: {verdict} (text {same_text}, selection {[s + shift for s in app['selection']]} vs {ref['selection']}, marked {app_marked} vs {ref.get('marked')}, input text from {shift})")
    print(f"  app  {window(app['text'], *app['selection'])!r}")
    if verdict != "same":
        print(f"  ref  {window(ref['text'], *ref['selection'])!r}")
print("ALL SAME" if ok else "DIFFERENCES FOUND")
PY
