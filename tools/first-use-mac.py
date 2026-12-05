"""The Mac app's first use in each arrangement: its cold open and the slowest frame after the first.

Usage: first-use-mac.py <release-folder> <library> <output-folder> <launches> <arrangement>...

For each arrangement named (nothing, warm-up-frame), it launches, as many times as asked, both as the first launch
after an install, with the system's Metal shader caches emptied first, and as a later launch:

- notebook-desktop on a fresh copy of the library, from just before the process is spawned to the frame log's first
  frame presented, its cold open;
- the script driver's `first-use` trace on another fresh copy, with the caches emptied again for a first launch after
  an install, whose frame log gives the slowest frame after the first: the app's part and the drawing, on the main
  thread, where Metal compiles what Skia asks of it.

NOTEBOOK_FIRST_USE names the arrangement to both. The program on macOS runs unbundled, so Metal keeps what it compiled
for it in the caches every unbundled program shares, `com.apple.metal` and `com.apple.metalfe` in the user's cache
folder; Skia keeps no pipelines on the Mac (docs/not-yet.md). Run it inside a lease of the display marked for agents,
with HOST_WINDOW_REGION set from it (tools/mac-agent-display.sh): a launch counts only when its window was on that
display, and the run stops at the first window found elsewhere. Logs go in the output folder, and the table of results is printed.
"""
from __future__ import annotations

import os, re, shutil, signal, statistics, subprocess, sys, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from protected_data_folders import refuse_protected_data_folder

AFTER_INSTALL, LATER_LAUNCH = "after-install", "later-launch"
TWO_REFRESHES_MS = 33.3
WAIT_BEFORE_LAUNCH_S = 1.5
WAIT_AFTER_THE_FIRST_FRAME_S = 0.5
PLACEMENT_CHECKS = 20
FRAME = re.compile(r"^frame (\d+) presented: .*unix_ms=([0-9.]+) app_ms=([0-9.]+) draw_ms=([0-9.]+)")


def metal_caches() -> list[Path]:
    root = subprocess.run(["getconf", "DARWIN_USER_CACHE_DIR"], capture_output=True, text=True).stdout.strip()
    return [refuse_protected_data_folder(Path(root) / name) for name in ("com.apple.metal", "com.apple.metalfe")]


def empty_metal_caches() -> None:
    for cache in metal_caches():
        shutil.rmtree(cache, ignore_errors=True)


def fresh_library(library: Path, copy: Path) -> Path:
    for suffix in ("", "-wal", "-shm"):
        Path(f"{copy}{suffix}").unlink(missing_ok=True)
    shutil.copy(library, copy)
    return copy


def on_the_leased_display(pid: int) -> bool:
    check = subprocess.run(["livetree", "display", "check", "--pid", str(pid), "--json"],
                           capture_output=True, text=True).stdout
    return os.environ.get("LIVETREE_DISPLAY_UUID", "?") in check


def stop_off_the_leased_display(process: subprocess.Popen, log: Path) -> None:
    check = subprocess.run(["livetree", "display", "check", "--pid", str(process.pid), "--json"],
                           capture_output=True, text=True).stdout
    process.kill()
    process.wait()
    sys.exit(f"{log.name}: its window was not on the leased display, so the run stops; livetree saw: {check}")


def cold_open(release: Path, library: Path, environment: dict, log: Path) -> float | None:
    started_ms = time.time() * 1000
    process = subprocess.Popen([str(release / "notebook-desktop"), str(library)], stderr=subprocess.PIPE, text=True,
                               env=environment)
    lines = []
    for line in process.stderr:
        lines.append(line)
        if line.startswith("frame 1 presented"):
            break
    placed = False
    for _ in range(PLACEMENT_CHECKS):
        if process.poll() is not None:
            break
        placed = on_the_leased_display(process.pid)
        if placed:
            break
        time.sleep(0.1)
    log.write_text("".join(lines))
    if not placed and process.poll() is None:
        stop_off_the_leased_display(process, log)
    if placed:
        time.sleep(WAIT_AFTER_THE_FIRST_FRAME_S)
        process.send_signal(signal.SIGTERM)
    process.wait()
    first = next((FRAME.match(line) for line in lines if FRAME.match(line)), None)
    if not first:
        print(f"{log.name}: not counted: no frame presented, exit {process.returncode}")
        return None
    if not placed:
        print(f"{log.name}: not counted: it exited ({process.returncode}) before its window was found on the leased "
              "display")
        return None
    return float(first.group(2)) - started_ms


def slowest_frame_after_the_first(release: Path, library: Path, environment: dict, log: Path, trace: Path):
    with log.open("w") as frame_log:
        process = subprocess.Popen([str(release / "notebook-script-driver"), "trace", "first-use", "app",
                                    str(library), str(trace)], stderr=frame_log, stdout=subprocess.DEVNULL,
                                   env=environment)
        placed = False
        for _ in range(PLACEMENT_CHECKS * 2):
            if process.poll() is not None or on_the_leased_display(process.pid):
                placed = process.poll() is None
                break
            time.sleep(0.1)
        if not placed and process.poll() is None:
            stop_off_the_leased_display(process, log)
        process.wait()
    frames = [FRAME.match(line) for line in log.read_text().splitlines()]
    frames = [(int(m.group(1)), float(m.group(3)) + float(m.group(4))) for m in frames if m]
    if process.returncode != 0 or not placed or len(frames) < 2:
        print(f"{log.name}: not counted: exit {process.returncode}, placed {placed}, {len(frames)} frames")
        return None
    return max(took for number, took in frames if number > 1), len(frames)


def main() -> None:
    release, library, output = Path(sys.argv[1]), Path(sys.argv[2]), refuse_protected_data_folder(sys.argv[3])
    launches, arrangements = int(sys.argv[4]), sys.argv[5:]
    output.mkdir(parents=True, exist_ok=True)
    results = {}
    for arrangement in arrangements:
        environment = dict(os.environ, NOTEBOOK_FRAME_LOG="1", NOTEBOOK_FIRST_USE=arrangement)
        for number in range(1, launches + 1):
            for kind in (AFTER_INSTALL, LATER_LAUNCH):
                name = f"{arrangement}-{kind}-{number:02}"
                copy = fresh_library(library, output / "library.sqlite")
                time.sleep(WAIT_BEFORE_LAUNCH_S)
                if kind == AFTER_INSTALL:
                    empty_metal_caches()
                opened = cold_open(release, copy, environment, output / f"{name}-cold-open.log")
                copy = fresh_library(library, output / "library.sqlite")
                time.sleep(WAIT_BEFORE_LAUNCH_S)
                if kind == AFTER_INSTALL:
                    empty_metal_caches()
                used = slowest_frame_after_the_first(release, copy, environment, output / f"{name}-frame-log.txt",
                                                     output / f"{name}-trace.txt")
                slowest = used[0] if used else None
                print(f"{name}: cold open {opened and round(opened, 1)} ms, slowest frame after the first "
                      f"{slowest and round(slowest, 1)} ms of {used and used[1]} frames", flush=True)
                results.setdefault((arrangement, kind), []).append((opened, slowest))
    print()
    print("| Arrangement | Launch | Cold open, median (fastest to slowest) | Slowest frame after the first, each launch |")
    print("|---|---|---|---|")
    for (arrangement, kind), runs in results.items():
        opens = [opened for opened, _ in runs if opened is not None]
        slowest = [f"{took:.1f}" for _, took in runs if took is not None]
        over = sum(1 for _, took in runs if took is not None and took > TWO_REFRESHES_MS)
        opened_words = (f"{statistics.median(opens):.1f} ms ({min(opens):.1f} to {max(opens):.1f})"
                        if opens else "none counted")
        print(f"| {arrangement} | {kind} | {opened_words} | {', '.join(slowest)} ms; {over} over "
              f"{TWO_REFRESHES_MS} |")


if __name__ == "__main__":
    main()
