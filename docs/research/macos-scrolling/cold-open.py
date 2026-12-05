"""Cold opens of notebook-desktop: from just before the process is spawned to the frame log's first frame presented.

Usage: cold-open.py <binary> <library> <launches> <variant-label> [--first]
Run it inside a lease of the display marked for agents, with HOST_WINDOW_REGION set from it
(tools/mac-agent-display.sh): a launch counts only when its window was on that display.
With --first, the Metal shader caches every unbundled program shares, which the program run from its build folder
uses, are deleted before each launch, as after an install. The last line is the median, as `median <ms>`.
"""
import os, re, shutil, signal, statistics, subprocess, sys, time

binary, library, launches, label = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
first = "--first" in sys.argv
cache_root = subprocess.run(["getconf", "DARWIN_USER_CACHE_DIR"], capture_output=True, text=True).stdout.strip()
metal_caches = [os.path.join(cache_root, name) for name in ("com.apple.metal", "com.apple.metalfe")]
scratch = f"/var/tmp/notebook-rust/cold-open/{label}"
os.makedirs(scratch, exist_ok=True)
totals, lines_kept = [], []
for launch in range(launches + 1):
    if first:
        for cache in metal_caches:
            shutil.rmtree(cache, ignore_errors=True)
    copy = os.path.join(scratch, "library.sqlite")
    for suffix in ("", "-wal", "-shm"):
        if os.path.exists(copy + suffix):
            os.remove(copy + suffix)
    shutil.copy(library, copy)
    time.sleep(1.5)
    env = dict(os.environ, NOTEBOOK_FRAME_LOG="1")
    started_ms = time.time() * 1000
    process = subprocess.Popen([binary, copy], stderr=subprocess.PIPE, text=True, env=env)
    log = []
    for line in process.stderr:
        log.append(line.rstrip())
        if line.startswith("frame 1 presented"):
            break
    check = subprocess.run(["livetree", "display", "check", "--pid", str(process.pid), "--json"],
                           capture_output=True, text=True).stdout
    placed = os.environ.get("LIVETREE_DISPLAY_UUID", "?") in check
    time.sleep(0.5)
    process.send_signal(signal.SIGTERM)
    process.wait()
    presented = [l for l in log if l.startswith("frame 1 presented")]
    if not presented:
        print("no frame presented:", log[-5:])
        continue
    if not placed:
        print(f"{label} launch {launch}: its window was not on the leased display; not counted")
        continue
    unix_ms = float(re.search(r"unix_ms=([0-9.]+)", presented[0]).group(1))
    total = unix_ms - started_ms
    if launch == 0 and not first:
        continue
    totals.append(total)
    lines_kept.append(log)
    card = [l for l in log if l.startswith("graphics card ready")]
    print(f"{label} launch {launch}: {total:.1f} ms; {card[0].split('unix_ms=')[1] if card else ''}; " + "; ".join(l.split(":")[0] + " " + l.split("since_start_ms=")[1].split()[0] for l in log if "since_start_ms=" in l and not l.startswith("scroller")))
print(f"{label}: median {statistics.median(totals):.1f} ms, fastest {min(totals):.1f}, slowest {max(totals):.1f}, of {len(totals)}")
print(f"median {statistics.median(totals):.1f}")
