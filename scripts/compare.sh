#!/bin/bash
set -euo pipefail
dir="$1"
python3 -I - "$dir" <<'PY'
import glob, json, os, sys
directory = sys.argv[1]
def window(state):
    text, (a, b) = state["text"], state["selection"]
    units = text.encode("utf-16-le")
    before = units[max(0, a - 40) * 2:a * 2].decode("utf-16-le", "replace")
    after = units[b * 2:(b + 40) * 2].decode("utf-16-le", "replace")
    return f"{before!r} | {after!r}"
ok = True
for rust_path in sorted(glob.glob(os.path.join(directory, "rust-*.json"))):
    name = os.path.basename(rust_path)[5:-5]
    ref_path = os.path.join(directory, f"ref-{name}.json")
    if not os.path.exists(ref_path):
        continue
    rust, ref = json.load(open(rust_path)), json.load(open(ref_path))
    same_text = rust["text"] == ref["text"]
    same_selection = rust["selection"] == ref["selection"]
    same_marked = rust.get("marked") == ref.get("marked")
    verdict = "same" if same_text and same_selection and same_marked else "DIFFERENT"
    ok &= verdict == "same"
    print(f"{name}: {verdict} (text {same_text}, selection {rust['selection']} vs {ref['selection']}, marked {rust.get('marked')} vs {ref.get('marked')}, undo {rust['canUndo']}/{ref['canUndo']})")
    print(f"  rust {window(rust)}")
    if not same_text or not same_selection:
        print(f"  ref  {window(ref)}")
print("ALL SAME" if ok else "DIFFERENCES FOUND")
PY
