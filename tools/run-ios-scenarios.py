#!/usr/bin/env python3
"""Runs iPhone scenarios (`tools/ios-scenarios/`) in the Mac's simulator, from Linux, and brings the results back.

    tools/run-ios-scenarios.py run --library <file> [--name <name>] [--minutes <n>] [--set SCENARIO_X=<value>]...
                                   [--wait <minutes>] <scenario>...
    tools/run-ios-scenarios.py wait [--name <name>] [--wait <minutes>]
    tools/run-ios-scenarios.py stop [--name <name>]
    tools/run-ios-scenarios.py clean [--name <name>]

`run` waits until the Mac answers and is on its charger, checks this worktree out there with what is not committed,
and starts one job on the Mac that no longer needs the connection: it builds the scenarios' app, then runs each
scenario in a simulator lease of its own, so that nothing one leaves behind, such as a hardware keyboard, reaches the
next, and other agents get the simulator in between. A lease ends after 20 minutes in which `livetree simulator` was
not called, whatever the scenario does, so the job renews it. `--minutes` is the longest one scenario may take, 30
unless given; past it the scenario is stopped and fails. Before each scenario the job waits while the Mac is on
battery.

A scenario is a name in `tools/ios-scenarios/`, such as `s50-platform-menus`, or the path of a script of one's own, which
finds that folder in SCENARIO_SCRIPTS and the folder for its results in SCENARIO_RESULTS. `--set` hands every scenario
a variable of `tools/ios-scenarios/env.sh`; `~/` at the start of its value is the Mac's home folder. The library is one
made by `generate-library`.

`run` and `wait` follow the job for `--wait` minutes, 9 unless given, print what it does, and survive the connection
dropping. They exit with 0 when every scenario passed or left something to look at, 1 when one failed or the job broke
off, and 75 when it is not over yet: then `wait` goes on where the last call stopped, or `run` again if nothing was
started. At the end the results are in `/var/tmp/notebook-rust/ios-scenarios/<name>/`: a folder for each scenario, with
its output in `output.txt`, and `summary.json`.

The name is the worktree's folder's name unless given, and one job runs under a name at a time. `stop` ends the job and
the scenario it is in, and `clean` removes the name's checkout and results from the Mac.
"""

from __future__ import annotations

import argparse
import contextlib
import fcntl
import json
import os
import re
import shlex
import shutil
import signal
import subprocess
import sys
import threading
import time
import uuid
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from protected_data_folders import InProtectedDataFolder, refuse_protected_data_folder  # noqa: E402

REPOSITORY = Path(__file__).resolve().parent.parent
SCENARIOS = REPOSITORY / "tools/ios-scenarios"
SHARED_FOLDER = Path("/var/tmp/notebook-rust")
RESULTS_ON_LINUX = SHARED_FOLDER / "ios-scenarios"
MAC_HOST = os.environ.get("NOTEBOOK_MAC_HOST", "avinoam.local")
SSH_OPTIONS = ["-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "-o", "ServerAliveInterval=10",
               "-o", "ServerAliveCountMax=3"]
NOT_OVER_YET = 75
SHORTEST_CHECKOUT_SECONDS = 20
LONGEST_UNINSTALL_SECONDS = 60
SECONDS_FOR_A_SCENARIO_TO_END = 3
SECONDS_FOR_A_LEASE_TO_END = LONGEST_UNINSTALL_SECONDS + 4 * SECONDS_FOR_A_SCENARIO_TO_END
THE_RUNS_OWN_VARIABLES = ("SCENARIO_UDID", "SCENARIO_RESULTS", "SCENARIO_LIBRARY", "SCENARIO_SCRIPTS")
SSH_FAILED = 255
CONNECTION_LOST = (SSH_FAILED, 12, 30)
SECONDS_BETWEEN_RENEWALS = float(os.environ.get("NOTEBOOK_SCENARIO_LEASE_RENEWAL_SECONDS", "240"))
PASSED_LINES = ("ALL AS EXPECTED", "ALL SAME")
FAILED_LINES = ("NOT AS EXPECTED", "DIFFERENCES FOUND")


class Stopped(Exception):
    """What ends the command, with the sentence to say."""


class MacAway(Exception):
    """The Mac did not answer."""


class MacJob:
    """The places of the job of one name on the Mac."""

    def __init__(self, name):
        self.name = name
        self.checkout = SHARED_FOLDER / f"ios-scenarios-checkout-{name}"
        self.folder = SHARED_FOLDER / f"ios-scenarios-run-{name}"
        self.results_here = RESULTS_ON_LINUX / name
        self.known_here = RESULTS_ON_LINUX / f".{name}.json"

    def remember(self, run_id, lines_said):
        """Keeps here which run was asked for, so that `wait` never takes an earlier one's results for it."""
        self.known_here.parent.mkdir(parents=True, exist_ok=True)
        self.known_here.write_text(json.dumps({"run_id": run_id, "lines_said": lines_said}))


def on_mac(command, text=True, **options):
    """The finished `command` on the Mac; raises `MacAway` when the Mac did not answer or the connection broke."""
    ran = subprocess.run(["ssh", *SSH_OPTIONS, MAC_HOST, command], text=text, capture_output=True, **options)
    if ran.returncode == SSH_FAILED:
        raise MacAway(words(ran.stderr).strip())
    return ran


def words(output):
    return output if isinstance(output, str) else output.decode(errors="replace")


def checked_on_mac(command, **options):
    ran = on_mac(command, **options)
    if ran.returncode != 0:
        raise Stopped(f"The Mac failed at: {command}\n{words(ran.stderr)}".rstrip())
    return ran.stdout


def packed(folder, names):
    """The files `names` of `folder` as a tar archive."""
    listed = "\0".join(map(str, names)).encode()
    return subprocess.run(["tar", "-C", str(folder), "--null", "-T", "-", "-cf", "-"], input=listed,
                          capture_output=True, check=True).stdout


def unpack_on_mac(archive, folder):
    """Unpacks into `folder` on the Mac, each file with the time it is now, since cargo takes a file older than its
    last build for one that build saw."""
    checked_on_mac(f"mkdir -p {shlex.quote(str(folder))} && tar -xmf - -C {shlex.quote(str(folder))}", input=archive,
                   text=False)


def growing_waits():
    seconds = 0.2
    while True:
        yield seconds
        seconds = min(seconds * 1.5, 10)


def on_battery(pmset_output):
    return "Battery Power" in pmset_output


def wait_for_the_mac(deadline):
    said = None
    for seconds in growing_waits():
        try:
            trouble = "is on battery" if on_battery(on_mac("pmset -g batt").stdout) else None
        except MacAway:
            trouble = "does not answer"
        if trouble is None:
            return
        if trouble != said:
            print(f"The Mac {trouble}; waiting for it", flush=True)
            said = trouble
        if time.monotonic() + seconds > deadline:
            print(f"The Mac still {trouble} and nothing was started: run this again", flush=True)
            raise SystemExit(NOT_OVER_YET)
        time.sleep(seconds)


def job_state(job):
    """The lines the job has written, the id of the run it is of, and whether it is `running`, `over` or, where no job
    was started, `none`."""
    folder = shlex.quote(str(job.folder))
    output = on_mac(
        f"if pid=$(cat {folder}/pid 2>/dev/null); then "
        f"ps -o command= -p \"$pid\" 2>/dev/null | grep -qF -- {folder} && state=running || state=over; "
        f"else state=none; fi; cat {folder}/progress.txt 2>/dev/null; echo '<state>'; "
        f"cat {folder}/run-id 2>/dev/null || echo; echo $state"
    ).stdout
    progress, _, state = output.rpartition("<state>\n")
    run_id, state = state.splitlines()
    return progress.splitlines(), run_id, state


def follow(job, deadline):
    known = json.loads(job.known_here.read_text()) if job.known_here.exists() else {}
    seen = known.get("lines_said", 0)
    away = False
    for seconds in growing_waits():
        try:
            lines, run_id, state = job_state(job)
            if away:
                print("The Mac answers again", flush=True)
            away = False
            if state == "none" or known.get("run_id", run_id) != run_id:
                print("The Mac has not started this run: use `run` again", flush=True)
                return NOT_OVER_YET if known else 1
            for line in lines[seen:]:
                print(line, flush=True)
            seen = max(seen, len(lines))
            job.remember(run_id, seen)
            if state == "over":
                return finish(job)
        except MacAway:
            if not away:
                print("The Mac does not answer; the job goes on there while the Mac is awake", flush=True)
            away = True
        if time.monotonic() + seconds > deadline:
            print(f"Not over yet: go on with tools/run-ios-scenarios.py wait --name {job.name}", flush=True)
            return NOT_OVER_YET
        time.sleep(seconds)


def finish(job):
    archive = checked_on_mac(f"COPYFILE_DISABLE=1 tar -cf - -C {shlex.quote(str(job.folder))}/results .", text=False)
    shutil.rmtree(job.results_here, ignore_errors=True)
    job.results_here.mkdir(parents=True)
    unpacked = subprocess.run(["tar", "-xf", "-", "-C", str(job.results_here)], input=archive, capture_output=True)
    if unpacked.returncode != 0:
        raise Stopped(f"The results were not unpacked here: {words(unpacked.stderr)}".rstrip())
    print(f"The results are in {job.results_here}")
    summary_file = job.results_here / "summary.json"
    if not summary_file.exists():
        print(f"The job broke off before its end: see {job.results_here}/job.txt")
        return 1
    summary = json.loads(summary_file.read_text())
    if summary["trouble"]:
        print(summary["trouble"])
    for result in summary["scenarios"]:
        print(f"{result['verdict']}: {result['name']}: {result['last_line']} ({result['seconds']} s)")
    return 0 if not summary["trouble"] and all(r["verdict"] != "FAILED" for r in summary["scenarios"]) else 1


def scenario_script(given):
    in_folder = SCENARIOS / f"{given}.sh"
    if re.fullmatch(r"[\w-]+", given) and in_folder.is_file():
        return in_folder
    own = Path(given).resolve()
    if own.is_file() and own.suffix == ".sh":
        return own
    raise Stopped(f"No scenario is named {given}, and no script lies at {own}")


def variables(given):
    for one in given:
        if not re.fullmatch(r"SCENARIO_[A-Z_]+=.*", one, re.DOTALL):
            raise Stopped(f"--set takes SCENARIO_X=<value>, not {one}")
        if one.split("=", 1)[0] in THE_RUNS_OWN_VARIABLES:
            raise Stopped(f"{one.split('=', 1)[0]} is the run's own to give")
    return dict(one.split("=", 1) for one in given)


def git(*arguments):
    return subprocess.run(["git", "-C", str(REPOSITORY), *arguments], text=True, capture_output=True,
                          check=True).stdout


def changed_files(*filters):
    return [path for path in git("diff", "--name-only", "--no-renames", "-z", *filters, "HEAD").split("\0") if path]


def check_out_on_the_mac(job, deadline):
    """Checks the branch out there, then makes its files those of this work tree, committed or not."""
    sync = subprocess.Popen(["tools/sync-mac.sh", str(job.checkout)], cwd=REPOSITORY, text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
    try:
        said, _ = sync.communicate(timeout=max(deadline - time.monotonic(), SHORTEST_CHECKOUT_SECONDS))
    except subprocess.TimeoutExpired:
        os.killpg(sync.pid, signal.SIGTERM)
        try:
            said, _ = sync.communicate(timeout=SECONDS_FOR_A_SCENARIO_TO_END)
        except subprocess.TimeoutExpired:
            os.killpg(sync.pid, signal.SIGKILL)
            said, _ = sync.communicate()
        raise MacAway(f"The checkout there took too long\n{said}".rstrip()) from None
    if sync.returncode in CONNECTION_LOST:
        raise MacAway(f"The connection dropped during the checkout there\n{said}".rstrip())
    if sync.returncode != 0:
        on_mac("true")
        raise Stopped(f"tools/sync-mac.sh failed\n{said}".rstrip())
    untracked = [path for path in git("ls-files", "-z", "--others", "--exclude-standard").split("\0") if path]
    changed = changed_files("--diff-filter=d") + untracked
    deleted = changed_files("--diff-filter=D")
    if deleted:
        checked_on_mac(f"cd {shlex.quote(str(job.checkout))} && xargs -0 rm -f --", input="\0".join(deleted))
    if changed:
        unpack_on_mac(packed(REPOSITORY, changed), job.checkout)
    print(f"The Mac has {git('rev-parse', '--short', 'HEAD').strip()}"
          + (f" with {len(changed)} files changed and {len(deleted)} deleted, not committed" if changed or deleted
             else ""), flush=True)


@contextlib.contextmanager
def starting_alone(job):
    """Keeps a second `run` of the name from starting beside this one."""
    RESULTS_ON_LINUX.mkdir(parents=True, exist_ok=True)
    with open(RESULTS_ON_LINUX / f".{job.name}.lock", "w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise Stopped(f"Another run named {job.name} is starting: give this one another --name") from None
        yield


def run(arguments, job, deadline):
    scripts = [scenario_script(given) for given in arguments.scenarios]
    names = [script.stem for script in scripts]
    if len(set(names)) != len(names):
        raise Stopped("Two of the scenarios have one name")
    library = refuse_protected_data_folder(arguments.library)
    if not library.is_file():
        raise Stopped(f"{library} is not a library file")
    own_scripts = [script for script in scripts if script.parent != SCENARIOS]
    plan = {
        "checkout": str(job.checkout), "minutes": arguments.minutes, "variables": variables(arguments.set),
        "scenarios": [
            {"name": script.stem, "script": f"{job.folder}/scripts/{script.name}" if script in own_scripts
             else f"{job.checkout}/tools/ios-scenarios/{script.name}"} for script in scripts
        ],
    }
    with starting_alone(job):
        start(job, plan, library, own_scripts, deadline)
    return follow(job, deadline)


def start(job, plan, library, own_scripts, deadline):
    wait_for_the_mac(deadline)
    if job_state(job)[2] == "running":
        raise Stopped(f"A run named {job.name} is not over: wait for it, stop it, or give this one another --name")
    run_id = uuid.uuid4().hex
    shutil.rmtree(job.results_here, ignore_errors=True)
    job.remember(run_id, 0)
    check_out_on_the_mac(job, deadline)
    folder = shlex.quote(str(job.folder))
    checked_on_mac(f"rm -rf {folder} && mkdir -p {folder}/results {folder}/outcomes")
    checked_on_mac(f"cat >{folder}/plan.json", input=json.dumps(plan))
    checked_on_mac(f"cat >{folder}/library.sqlite", input=library.read_bytes(), text=False)
    for script in own_scripts:
        unpack_on_mac(packed(script.parent, [script.name]), job.folder / "scripts")
    checked_on_mac(f"echo {run_id} >{folder}/run-id")
    checked_on_mac(
        f"cd {shlex.quote(str(job.checkout))} && . tools/mac-env.sh && "
        f"{{ nohup python3 -I tools/run-ios-scenarios.py on-the-mac {folder} "
        f">{folder}/results/job.txt 2>&1 </dev/null & echo $! >{folder}/pid; }}"
    )


def stop(job):
    folder = shlex.quote(str(job.folder))
    if job_state(job)[2] != "running":
        print(f"No run named {job.name} is going on")
        return 0
    checked_on_mac(f"kill -TERM \"$(cat {folder}/pid)\"")
    for seconds in growing_waits():
        if job_state(job)[2] != "running":
            print(f"Stopped {job.name}")
            return 0
        time.sleep(seconds)


def clean(job):
    if job_state(job)[2] == "running":
        raise Stopped(f"A run named {job.name} is not over: stop it first")
    checked_on_mac(f"rm -rf {shlex.quote(str(job.folder))} {shlex.quote(str(job.checkout))}")
    print(f"Removed the checkout and the results of {job.name} from the Mac")
    return 0


# What follows runs on the Mac.


def say(folder, line):
    with open(folder / "progress.txt", "a") as progress:
        progress.write(f"{time.strftime('%H:%M:%S')} {line}\n")


class RunningCommand:
    """The one command this process is in, in a process group of its own, which ends when this process is told to."""

    current = None
    out_of_time = False
    seconds_to_end = SECONDS_FOR_A_SCENARIO_TO_END

    @classmethod
    def run(cls, command, **options):
        cls.current = subprocess.Popen(command, start_new_session=True, **options)
        try:
            if cls.out_of_time:
                cls.end()
            return cls.current.wait()
        except BaseException:
            cls.end()
            raise
        finally:
            cls.current = None

    @classmethod
    def end(cls):
        command = cls.current
        if command is None:
            return
        for sent in (signal.SIGTERM, signal.SIGKILL):
            try:
                os.killpg(command.pid, sent)
            except (ProcessLookupError, PermissionError):
                return
            last_moment = time.monotonic() + (cls.seconds_to_end if sent == signal.SIGTERM else 0)
            while command.poll() is None and time.monotonic() < last_moment:
                time.sleep(0.05)

    @classmethod
    def ends_with_this_process(cls):
        def told_to_end(_signal, _frame):
            for further in (signal.SIGTERM, signal.SIGINT):
                signal.signal(further, signal.SIG_IGN)
            raise SystemExit(143)

        for sent in (signal.SIGTERM, signal.SIGINT):
            signal.signal(sent, told_to_end)


def whole_job(folder):
    """Builds the app and runs each scenario in a lease of its own, writing `results/summary.json` at the end."""
    plan = json.loads((folder / "plan.json").read_text())
    RunningCommand.seconds_to_end = SECONDS_FOR_A_LEASE_TO_END
    RunningCommand.ends_with_this_process()
    summary = {"trouble": "", "scenarios": []}
    say(folder, "building the scenarios' app")
    if build(folder, plan) != 0:
        summary["trouble"] = "The app was not built: see job.txt"
    else:
        for scenario in plan["scenarios"]:
            summary["scenarios"].append(one_scenario(folder, scenario["name"]))
    (folder / "results/summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    say(folder, "the job is over")


def build(folder, plan):
    program = "target/aarch64-apple-ios-sim/release/notebook-ios-scenarios"
    commands = (
        ["env", "IPHONEOS_DEPLOYMENT_TARGET=17.4", "livetree", "task", "--medium", "--", "cargo", "build", "--locked",
         "--release", "-j", "2", "-p", "notebook-ios-scenarios", "--target", "aarch64-apple-ios-sim"],
        ["tools/bundle-ios.sh", "--identifier", "com.maoniva.notebook.scenarios", program, str(folder / "scenarios.app")],
    )
    return next((status for command in commands
                 if (status := RunningCommand.run(command, cwd=plan["checkout"])) != 0), 0)


def one_scenario(folder, name):
    wait_while_on_battery(folder)
    say(folder, f"{name}: waiting for the simulator")
    result_file = folder / "outcomes" / f"{name}.json"
    status = RunningCommand.run(["livetree", "simulator", "run", "--platform", "ios", "--light", "--wait", "--",
                                 sys.executable, "-I", str(Path(__file__).resolve()), "in-the-simulator",
                                 str(folder), name])
    if result_file.exists():
        result = json.loads(result_file.read_text())
    else:
        result = {"name": name, "verdict": "FAILED", "seconds": 0,
                  "last_line": f"the simulator's lease ended with {status} before the scenario did: see job.txt"}
    say(folder, f"{name}: {result['verdict']} in {result['seconds']} s")
    return result


def wait_while_on_battery(folder):
    said = False
    for seconds in growing_waits():
        if not on_battery(subprocess.run(["pmset", "-g", "batt"], text=True, capture_output=True).stdout):
            return
        if not said:
            say(folder, "the Mac is on battery; waiting for its charger")
            said = True
        time.sleep(seconds)


def in_the_simulator(folder, name):
    """Runs one scenario in the lease that holds this process, and writes its result."""
    plan = json.loads((folder / "plan.json").read_text())
    scripts = Path(plan["checkout"]) / "tools/ios-scenarios"
    results = folder / "results" / name
    results.mkdir(parents=True, exist_ok=True)
    environment = {
        **os.environ,
        **{variable: os.path.expanduser(value) for variable, value in plan["variables"].items()},
        "SCENARIO_SCRIPTS": str(scripts), "SCENARIO_RESULTS": str(results),
        "SCENARIO_LIBRARY": str(folder / "library.sqlite"),
    }
    script = next(scenario["script"] for scenario in plan["scenarios"] if scenario["name"] == name)
    step = ["bash", str(scripts / "scenario.sh")]
    RunningCommand.ends_with_this_process()
    threading.Thread(target=renew_the_lease, args=(folder, name), daemon=True).start()

    def end_it():
        RunningCommand.out_of_time = True
        RunningCommand.end()

    limit = threading.Timer(plan["minutes"] * 60, end_it)
    began = time.monotonic()
    say(folder, f"{name}: started")
    output_file = results / "output.txt"
    try:
        with open(output_file, "w") as output:
            to_output = {"cwd": plan["checkout"], "env": environment, "stdout": output, "stderr": subprocess.STDOUT}
            limit.start()
            status = RunningCommand.run([*step, "install", str(folder / "scenarios.app")], **to_output)
            if status == 0 and not RunningCommand.out_of_time:
                status = RunningCommand.run(["bash", script], **to_output)
    finally:
        limit.cancel()
        uninstall(folder, name, [*step, "uninstall"], cwd=plan["checkout"], env=environment)
    lines = output_file.read_text(errors="replace").splitlines()
    last_line = lines[-1] if lines else "no output"
    if RunningCommand.out_of_time:
        status, last_line = 1, f"stopped after {plan['minutes']:g} minutes, at: {last_line}"
    (folder / "outcomes" / f"{name}.json").write_text(json.dumps({
        "name": name, "verdict": verdict(status, last_line), "seconds": round(time.monotonic() - began),
        "last_line": last_line[:400],
    }))


def uninstall(folder, name, command, **options):
    try:
        subprocess.run(command, capture_output=True, timeout=LONGEST_UNINSTALL_SECONDS, **options)
    except subprocess.TimeoutExpired:
        say(folder, f"{name}: the app was not uninstalled in {LONGEST_UNINSTALL_SECONDS} s")


def verdict(status, last_line):
    if status != 0 or last_line in FAILED_LINES:
        return "FAILED"
    return "passed" if last_line in PASSED_LINES else "LOOK AT IT"


def renew_the_lease(folder, name):
    while True:
        time.sleep(SECONDS_BETWEEN_RENEWALS)
        renewed = subprocess.run(["livetree", "simulator", "keepalive"], text=True, capture_output=True)
        if renewed.returncode != 0:
            say(folder, f"{name}: the lease was not renewed: {(renewed.stderr or renewed.stdout).strip()[:300]}")


def read_arguments():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    for command in ("run", "wait", "stop", "clean"):
        its = commands.add_parser(command)
        its.add_argument("--name", default=REPOSITORY.name)
        if command in ("run", "wait"):
            its.add_argument("--wait", type=float, default=9)
        if command == "run":
            its.add_argument("--library", required=True)
            its.add_argument("--minutes", type=float, default=30)
            its.add_argument("--set", action="append", default=[])
            its.add_argument("scenarios", nargs="+")
    arguments = parser.parse_args()
    if not re.fullmatch(r"[\w-][\w.-]*", arguments.name):
        parser.error("a name holds letters, digits, dots, dashes and underscores")
    return arguments


def main():
    if sys.argv[1:2] == ["on-the-mac"]:
        return whole_job(Path(sys.argv[2]))
    if sys.argv[1:2] == ["in-the-simulator"]:
        return in_the_simulator(Path(sys.argv[2]), sys.argv[3])
    arguments = read_arguments()
    job = MacJob(arguments.name)
    deadline = time.monotonic() + getattr(arguments, "wait", 0) * 60
    try:
        if arguments.command == "run":
            return run(arguments, job, deadline)
        if arguments.command == "wait":
            return follow(job, deadline)
        return stop(job) if arguments.command == "stop" else clean(job)
    except MacAway as away:
        print(f"The Mac does not answer: run this again. {away}", file=sys.stderr)
        return NOT_OVER_YET
    except (Stopped, InProtectedDataFolder) as stopped:
        print(stopped, file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
