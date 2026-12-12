#!/usr/bin/env python3
"""Oracle kit: run scenarios of C that are expected to NOT end normally
(a hang, a crash) and write a short log of how each ended.

usage: stops.py <name>...     run tests/oracle/stops/<name>.script, write <name>.log
       stops.py --all         every script there
       stops.py --check       run them again and compare the exit class with the log

record.py cannot take these (it refuses a driver that exits non-zero), and
scenarios/*.script is what `record.py --all` records, so they live apart. A
script is the ordinary format of scripts/oracle/README.md; `@lua` names the
setup file in scenarios/, `@timeout S` is the limit: the driver's own
watchdog (`alarm`, exit 4, a backtrace on stderr) and, 10 s later, a SIGKILL
sent by PID from here. The stack size is the system's default (not changed).
The `; expect: <class>` line of a script is what --check holds the run to:
`ok` (exit 0), `hang` (watchdog, exit 4) or `signal <N>`.
"""
import os
import re
import resource
import signal
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import record as R  # noqa: E402

STOPS = R.KIT.parent.parent / "tests" / "oracle" / "stops"
REPORTS = Path.home() / "Library" / "Logs" / "DiagnosticReports"


def expected(path):
    m = re.search(r"^; expect: (.+)$", path.read_text(), re.M)
    return m.group(1).strip() if m else None


def exit_class(rc):
    if rc == 0:
        return "ok"
    if rc == 4:
        return "hang"
    return f"signal {-rc}" if rc < 0 else f"exit {rc}"


def crash_frames(pid):
    """Best effort: the frames of macOS's crash report for this PID."""
    import json
    for _ in range(40):
        for f in REPORTS.glob("driver-*.ips"):
            try:
                head, body = f.read_text().split("\n", 1)
                b = json.loads(body)
            except (ValueError, OSError):
                continue
            if b.get("pid") == pid:
                th = [t for t in b["threads"] if t.get("triggered")][0]
                fr = th["frames"]
                out = [f"crash report: {b['exception']['type']} "
                       f"{b['exception'].get('subtype', '')}, {len(fr)} frames kept"]
                for x in fr[:3] + [None] + fr[-12:]:
                    out.append("  ..." if x is None else
                               f"  {x.get('symbol', '?')} {x.get('sourceFile', '')}"
                               f":{x.get('sourceLine', '')}".rstrip(":"))
                region = re.search(r"Stack\s+\S+\s+\[\s*(\S+)\]", b.get("vmRegionInfo", ""))
                if region:
                    out.append(f"stack region: {region.group(1)}")
                return out
        time.sleep(0.5)
    return ["crash report: none found"]


def run(name):
    path = STOPS / f"{name}.script"
    meta, items = R.expand(name, path)
    limit = int(meta["timeout"])
    R.reset_playground(name)
    R.LOGS.mkdir(parents=True, exist_ok=True)
    script, log = R.LOGS / f"{name}.script", R.LOGS / f"{name}.log"
    script.write_text("\n".join(items) + "\n")
    log.unlink(missing_ok=True)
    opts = (f"{R.OPTIONS},role:{meta['role']},race:{meta['race']},"
            f"gender:{meta['gender']},align:{meta['align']}")
    env = dict(os.environ, NETHACKOPTIONS=opts, NH_RNGLOG=str(log),
               NH_DRIVER_TIMEOUT=str(limit))
    t0 = time.time()
    outfile = R.LOGS / f"{name}.out"
    with outfile.open("wb") as fo:
        p = subprocess.Popen([str(R.DRIVER), str(script), "-u", "Oracle", "-D"],
                             cwd=R.PLAY, env=env, stdin=subprocess.DEVNULL,
                             stdout=fo, stderr=subprocess.STDOUT)
        killed = False
        while True:
            pid, status, ru = os.wait4(p.pid, os.WNOHANG)
            if pid:
                break
            if time.time() - t0 > limit + 10:
                os.kill(p.pid, signal.SIGKILL)  # only the PID we started
                killed = True
            time.sleep(0.02)
    wall = time.time() - t0
    p.returncode = (-os.WTERMSIG(status) if os.WIFSIGNALED(status)
                    else os.WEXITSTATUS(status))
    cls = "killed" if killed else exit_class(p.returncode)
    lines = log.read_text(errors="replace").splitlines() if log.exists() else []
    body = []
    on = False
    for ln in lines:
        if ln == "=== log on":
            on = True
        elif ln == "=== log off":
            on = False
        elif on and not ln.startswith("=== mark") and not ln.startswith("rng "):
            body.append(ln)
    body += [ln for ln in lines if ln.startswith("=== game exit")
             or ln.startswith("=== script done")]
    text = outfile.read_text(errors="replace")
    frames = [re.sub(r"^(\d+)\s+driver\s+0x[0-9a-f]+ ", r"  #\1 ", ln)
              for ln in text.splitlines() if re.match(r"^\d+\s+driver\s+0x", ln)]
    head = [f"# scenario: {name}",
            f"# command: driver {name}.script -u Oracle -D  (options: {opts})",
            f"# limit: {limit} s (driver watchdog; SIGKILL by PID at {limit + 10} s)",
            f"# stack: default, ulimit -s {resource.getrlimit(resource.RLIMIT_STACK)[0] // 1024} KB",
            f"# exit: {cls} (rc {p.returncode}), wall {wall:.2f} s, "
            f"cpu (user+sys) {ru.ru_utime + ru.ru_stime:.2f} s",
            f"# expect: {expected(path)}"]
    tail = []
    if cls == "hang":
        tail = ["backtrace at the watchdog:"] + [f for f in frames if "on_alarm" not in f
                                                  and "_sigtramp" not in f]
    elif cls.startswith("signal"):
        tail = crash_frames(p.pid)
    (STOPS / f"{name}.log").write_text("\n".join(head + body + tail) + "\n")
    return cls


def main():
    args = sys.argv[1:]
    check = "--check" in args
    names = [a for a in args if not a.startswith("--")]
    if "--all" in args or check and not names:
        names = sorted(p.stem for p in STOPS.glob("*.script"))
    bad = []
    for name in names:
        want = expected(STOPS / f"{name}.script")
        got = run(name)
        print(f"{name}: {got}" + (f" (expected {want})" if want else ""))
        if check and got != want:
            bad.append(name)
    if bad:
        print("unexpected: " + " ".join(bad), file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
