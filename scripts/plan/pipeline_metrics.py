#!/usr/bin/env python3
"""Pipeline metrics from worker agent transcripts.

Reads the JSONL transcripts that Claude Code keeps for each worker agent
(`<session>/subagents/agent-*.jsonl`, with `agent-*.meta.json` beside each)
and splits every agent's wall time into:

- model: the agent thinking and writing (the interval that ends in one of its
  own messages);
- tool:<kind>: waiting for a foreground tool call (Bash, Read, Edit, ...);
- wait:<kind>: waiting until a background command it started reports back;
- idle: a gap of more than IDLE_MIN (10) minutes with no activity that the agent's own work
  explains (a machine asleep, a dropped network, a coordinator message that
  arrives late). Not idle: a gap that ends when a background command it started
  reports back, one that runs while such a command is still running, and one
  that ends the result of its own test, clippy, fmt, build or doc-check run.
  `active` is wall minus idle. Idle is split by cause, in this order: `limit` (the gap ends at or
  after a harness line about a usage limit, or after a run of `rate_limit`/`overloaded` errors),
  `bg` (a background command it started is still pending and never reports), `msg` (the gap ends in
  a message from the coordinator, after the agent had stopped), `unexpl` (nothing explains it).
  `sleep` is taken out first: the part of a gap over IDLE_MIN in which the Mac slept, from `pmset -g log`
  (Entering Sleep to a full Wake; a DarkWake does not end it), also in a gap that a command explains.

Tokens: input, cache read, cache write and output tokens, counted once per assistant message (by its
id; one message is written to the transcript as several lines), the peak context of one request
(input + cache read + cache write) and the full cache rewrites: a request whose cache write is more
than half its context, with the gap before it (the time the agent stood still since its previous
message).

Every agent: the agents of `SUBAGENTS_DIR/agent-*.jsonl`, the agents of workflows
(`SUBAGENTS_DIR/workflows/<run>/agent-*.jsonl`, their workflow's name in front of the description)
and the main session's own transcript (`<session>.jsonl` beside `subagents/`) as the row
`orchestrator`.

Bash commands are sorted into kinds by what they run (the whole-workspace test
run, crate tests, clippy, fmt, wasm, doc checks, the C logic map, reading C,
reading docs, reading code, git, oracle, other). It also reports the number of
whole-workspace test runs, the time before the first edit of a `.rs` file (through
Edit and Write, and through Bash: `sed -i`, `perl -pi`, `cat > f.rs`, `tee`, `>`/`>>`
redirects, `cp`/`mv` onto a `.rs`, `git apply`, python or perl scripts that write), tool
calls and output tokens.

Usage:
  pipeline_metrics.py SUBAGENTS_DIR... [--since 2026-12-11T00:00] [--until T] [--match M3]
                      [--json] [--no-main] [--by-day]

--by-day prints a table of the dollars (list prices) and the minutes idle on a usage limit for each
calendar day in local time (TZ), over every agent of the directories given; a limit gap that spans
midnight is cut there.
"""

import argparse
import collections
import datetime as dt
import functools
import glob
import json
import os
import re
import subprocess
import sys


def ts(s):
    return dt.datetime.fromisoformat(s.replace("Z", "+00:00"))


IDLE_MIN = 10
LIMIT_LINE = re.compile(r"hit your [^.]{0,60}limit|usage limit|limit[^.]{0,60}reset", re.I)
LIMIT_ERRORS = ("rate_limit", "overloaded", "overloaded_error")
PROMPT_LIMIT = re.compile(r"usage limit (stopped|has reset|was reached|refused)|limit is reset|limit has reset", re.I)
CAUSES = ("limit", "bg", "msg", "unexpl", "sleep")
PMSET_LINE = re.compile(r"(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d [+-]\d{4}) (Sleep|Wake) *\t(.*)")
PY_WRITE = re.compile(r"write_text|write_bytes|\.write\(|open\([^)]*['\"][wa]|os\.replace|shutil\.(copy|move)")
SHELL_EDIT = re.compile(
    r"\bsed\s+(-[A-Za-z]*i|--in-place)|\bperl\s+-[A-Za-z]*i|\bawk\s+-i\s+inplace|\btee\b|apply_patch|git\s+apply|"
    r"(?<![>=\-&|0-9])>>?\s*['\"]?[^\s&|;'\"<]+\.[A-Za-z]+\b|\b(cp|mv)\s+[^;&|]*\.(rs|toml|md)\b")
RS_PATH = re.compile(r"\.rs\b")


def parse_pmset(text):
    """[(start, end)] of the sleeps in `pmset -g log`: from `Entering Sleep` to the next line of the domain
    `Wake` (not `DarkWake`, not `Wake Requests`). A sleep that no Wake ends is left out."""
    out, start = [], None
    for line in text.splitlines():
        m = PMSET_LINE.match(line)
        if not m:
            continue
        when = dt.datetime.strptime(m.group(1), "%Y-%m-%d %H:%M:%S %z")
        if m.group(2) == "Wake":
            if start:
                out.append((start, when))
            start = None
        elif m.group(3).startswith("Entering Sleep") and start is None:
            start = when
    return out


@functools.lru_cache(maxsize=None)
def read_sleeps():
    """The sleeps of this machine, read once; none where there is no `pmset`."""
    try:
        r = subprocess.run(["pmset", "-g", "log"], capture_output=True, text=True, errors="replace")
    except OSError:
        return ()
    return tuple(parse_pmset(r.stdout)) if r.returncode == 0 else ()


def awake_spans(t0, t1, sleeps):
    """The parts of t0..t1 outside the sleeps."""
    out, cur = [], t0
    for a, b in sleeps:
        if b <= cur or a >= t1:
            continue
        if a > cur:
            out.append((cur, a))
        cur = b
    if cur < t1:
        out.append((cur, t1))
    return out


def bash_edits(cmd, rs_only=False):
    """True when a Bash command writes a file (a `.rs` file with rs_only): sed -i, a redirect, tee,
    a patch, or a python/perl script that writes."""
    c = re.sub(r"\d*>>?\s*/dev/null|\d*>&\d|2>\s*\S+", "", cmd)
    hit = bool(SHELL_EDIT.search(c)) or (
        bool(re.search(r"\b(python3?|perl|ruby|node)\b", c)) and bool(PY_WRITE.search(c)))
    if not hit:
        return False
    return bool(RS_PATH.search(c)) if rs_only else True


def bash_kind(cmd):
    c = cmd
    if "cargo test" in c:
        if "--workspace" in c:
            return "check:workspace-tests"
        return "check:crate-tests"
    if "cargo clippy" in c:
        return "check:clippy"
    if "cargo fmt" in c:
        return "check:fmt"
    if "wasm32" in c:
        return "check:wasm"
    if re.search(r"cargo (build|check)", c):
        return "check:build"
    if re.search(r"--check\b|check-[a-z-]+\.(sh|py)|parity-summary|behaviour-coverage|"
                 r"tests/test_[a-z_]+\.py|c_logic\.py --join", c):
        return "check:doc-scripts"
    if re.search(r"c_logic\.py --(card|sheet|stubs)|sheet_skeleton\.py|logic-messages\.tsv", c):
        return "c:logic-map"
    if bash_edits(c):
        return "edit:bash"
    if "oracle" in c or "record.py" in c:
        return "oracle"
    if "NetHack-5.0.0" in c or re.search(r"\b[a-z_]+\.[ch]\b", c) and "src/" in c and "crates" not in c:
        return "c:read"
    if re.match(r"\s*(cd [^&]+&&\s*)?git\b", c):
        return "git"
    if "docs/" in c or "SKELETON.md" in c or ".cache/nethacked" in c:
        return "read:docs"
    if "crates/" in c or re.search(r"\b(grep|sed|cat|rg|wc|head|tail)\b", c):
        return "read:code"
    return "other"


def tool_kind(name, inp):
    if name == "Bash":
        return bash_kind(inp.get("command", ""))
    path = inp.get("file_path") or inp.get("path") or inp.get("pattern") or ""
    if name in ("Edit", "Write", "MultiEdit", "NotebookEdit"):
        return "edit:code" if path.endswith(".rs") else "edit:other"
    if "NetHack-5.0.0" in path:
        return "c:read"
    if "/docs/" in path or path.endswith(".md"):
        return "read:docs"
    if name in ("Read", "Grep", "Glob"):
        return "read:code"
    if name.startswith("mcp__codebase-memory"):
        return "graph"
    if name in ("ToolSearch", "TaskOutput", "Monitor", "TaskStop"):
        return "harness"
    return "tool:" + name


def explained(ev, before, uses, bg, notify_at):
    """Does the agent's own work explain a gap that ends at `ev`: a background command it started that
    is still running or reports now (a command that never reports does not explain a gap), or the result of its own test, clippy, fmt, build or doc-check run?"""
    when = ev[1]
    if ev[0] == "notify" and ev[2] in bg:
        return True
    if ev[0] == "result":
        u = uses.get(ev[2])
        if u and u[1].startswith("check:"):
            return True
    for cid in bg:
        start = uses[cid][0]
        if start <= before and cid in notify_at and notify_at[cid] >= when:
            return True
    return False


def ctx_of(u):
    return u["in"] + u["cr"] + u["cw"]


def usage_of(msg):
    u = msg.get("usage") or {}
    return {"in": u.get("input_tokens") or 0, "cr": u.get("cache_read_input_tokens") or 0,
            "cw": u.get("cache_creation_input_tokens") or 0, "out": u.get("output_tokens") or 0}


# List prices in dollars per million tokens: input, 5-minute cache write, 1-hour cache write, cache read,
# output. The key is a substring of `message.model`. A Haiku request whose prompt (input + cache read +
# cache write) is over LONG_PROMPT tokens costs LONG_FACTOR times that.
PRICES = {
    "opus": (4, 5, 8, 0.20, 20),
    "sonnet": (2, 2.5, 4, 0.10, 10),
    "fable": (8, 10, 16, 0.20, 40),
    "haiku": (0.10, 0.125, 0.20, 0.01, 0.50),
}
LONG_PROMPT = 100_000
LONG_FACTOR = 5
COMPACT_BELOW = 0.7
GAP_BUCKETS = ("<5 min", "5-60 min", ">60 min")


def family(model):
    return next((k for k in PRICES if k in (model or "")), None)


def gap_bucket(minutes):
    return GAP_BUCKETS[0] if minutes < 5 else GAP_BUCKETS[1] if minutes <= 60 else GAP_BUCKETS[2]


def req_ctx(r):
    return r["in"] + r["c5"] + r["c1"] + r["cr"]


def req_cost(r):
    """Dollars of one request at list prices: (input, cache write, cache read, output)."""
    p = PRICES[family(r["model"])]
    if family(r["model"]) == "haiku" and req_ctx(r) > LONG_PROMPT:
        p = tuple(LONG_FACTOR * x for x in p)
    return (r["in"] * p[0] / 1e6, (r["c5"] * p[1] + r["c1"] * p[2]) / 1e6, r["cr"] * p[3] / 1e6,
            r["out"] * p[4] / 1e6)


class Run:
    """The message ids of the whole run: a request that an earlier transcript already gave is a copy."""

    def __init__(self):
        self.seen = set()
        self.dropped = 0


def requests_of(lines, run):
    """The requests of one transcript by message id, in order: tokens (the largest of the lines that
    carry the id), model, effort, time span, tool calls. A message without usage or of the model
    `<synthetic>` is skipped; a model the price table does not know stops the run (exit 2); an id that
    an earlier transcript of the run gave is dropped (second result)."""
    rq, dropped = collections.OrderedDict(), set()
    for line in lines:
        try:
            d = json.loads(line)
        except ValueError:
            continue
        g = d.get("message") if d.get("type") == "assistant" else None
        if not isinstance(g, dict) or not g.get("id") or not g.get("usage") or g.get("model") == "<synthetic>":
            continue
        if g["id"] in run.seen:
            dropped.add(g["id"])
            continue
        if not family(g.get("model")):
            print(f"pipeline_metrics: no price for the model {g.get('model')!r}", file=sys.stderr)
            sys.exit(2)
        u, c = g["usage"], g["usage"].get("cache_creation") or {}
        r = rq.setdefault(g["id"], {"model": g["model"], "t0": d["timestamp"], "t": d["timestamp"], "in": 0,
                                    "c5": 0, "c1": 0, "cr": 0, "out": 0, "th": 0, "calls": set(),
                                    "eff": d.get("effort")})
        r["t"] = d["timestamp"]
        r["in"] = max(r["in"], u.get("input_tokens") or 0)
        r["cr"] = max(r["cr"], u.get("cache_read_input_tokens") or 0)
        w, h = u.get("cache_creation_input_tokens") or 0, c.get("ephemeral_1h_input_tokens") or 0
        r["c1"], r["c5"] = max(r["c1"], h), max(r["c5"], w - h)
        r["out"] = max(r["out"], u.get("output_tokens") or 0)
        r["th"] = max(r["th"], (u.get("output_tokens_details") or {}).get("thinking_tokens") or 0)
        r["eff"] = r["eff"] or d.get("effort")
        r["calls"].update(b["id"] for b in g.get("content") or []
                          if isinstance(b, dict) and b.get("type") == "tool_use")
    run.seen.update(rq)
    run.dropped += len(dropped)
    return rq, dropped


def cost_stats(rq):
    """What made the cost of one agent, from its requests."""
    R = list(rq.values())
    ctxs = [req_ctx(r) for r in R]
    out = sum(r["out"] for r in R) or 1
    by_model = collections.defaultdict(lambda: [0.0] * 4)
    total = [0.0] * 4
    for r in R:
        for k, x in enumerate(req_cost(r)):
            total[k] += x
            by_model[family(r["model"])][k] += x
    return {
        "cost": total, "dollars": sum(total), "cost_by_model": dict(by_model),
        "models": sorted({r["model"].replace("claude-", "") for r in R}),
        "efforts": sorted({str(r["eff"]) for r in R if r["eff"]}),
        "requests": len(R),
        "calls_per_request": sum(len(r["calls"]) for r in R) / len(R) if R else 0,
        "first_ctx": ctxs[0] if R else 0, "mean_ctx": sum(ctxs) / len(R) if R else 0,
        "compactions": sum(1 for a, b in zip(ctxs, ctxs[1:]) if b < COMPACT_BELOW * a),
        "think_share": sum(r["th"] for r in R) / out,
    }


def idle_cause(events, i, uses, bg, notify_at):
    """Why an idle gap that ends at events[i] was idle: a usage limit, a background command that never
    reports, a coordinator message after the agent had stopped, or nothing we can see."""
    prev, ev = events[i - 1], events[i]
    if (prev[0] == "assistant" and prev[4]["limit"]) or (ev[0] == "assistant" and ev[4]["limit"]) \
            or (ev[0] == "prompt" and PROMPT_LIMIT.search(ev[4][:400])):
        return "limit"
    for cid in bg:
        if uses[cid][0] <= prev[1] and cid not in notify_at:
            return "bg"
    if ev[0] == "prompt" and not (prev[0] == "assistant" and prev[4]["err"]):
        return "msg"
    return "unexpl"


def local_day(when):
    return when.astimezone().date().isoformat()


def split_by_day(t0, t1):
    """[(local calendar day, seconds)] of the span t0..t1, cut at each local midnight."""
    out, cur = [], t0.astimezone()
    end = t1.astimezone()
    while cur < end:
        nxt = (cur + dt.timedelta(days=1)).replace(hour=0, minute=0, second=0, microsecond=0)
        stop = min(nxt, end)
        out.append((cur.date().isoformat(), (stop - cur).total_seconds()))
        cur = stop
    return out


def by_day(rq, limit_by_day):
    """{local day: {"dollars", "limit_min"}}: the list-price cost of the requests that ended that day
    and the minutes of idle time on a usage limit that fell on it."""
    days = collections.defaultdict(lambda: {"dollars": 0.0, "limit_min": 0.0})
    for r in rq.values():
        days[local_day(ts(r["t"]))]["dollars"] += sum(req_cost(r))
    for day, minutes in limit_by_day.items():
        days[day]["limit_min"] += minutes
    return {d: {k: round(v, 2) for k, v in x.items()} for d, x in sorted(days.items())}


def by_day_table(rows):
    total = collections.defaultdict(lambda: {"dollars": 0.0, "limit_min": 0.0})
    for r in rows:
        for day, x in r.get("by_day", {}).items():
            total[day]["dollars"] += x["dollars"]
            total[day]["limit_min"] += x["limit_min"]
    out = ["| day (local) | $ | idle on a usage limit, min |", "|---|---:|---:|"]
    out += [f"| {d} | {x['dollars']:.2f} | {x['limit_min']:.0f} |" for d, x in sorted(total.items())]
    out.append(f"| total | {sum(x['dollars'] for x in total.values()):.2f} | "
               f"{sum(x['limit_min'] for x in total.values()):.0f} |")
    return "\n".join(out)


def after(lines, since, until=""):
    """The lines stamped from `since` to before `until` (ISO, UTC, any precision): a window of a transcript."""
    out = []
    for line in lines:
        try:
            when = json.loads(line).get("timestamp", "")
        except ValueError:
            continue
        if when and when >= since and not (until and when >= until):
            out.append(line)
    return out


def analyse(path, name=None, workflow="", run=None, since="", until="", sleeps=None):
    meta_path = path[: -len(".jsonl")] + ".meta.json"
    meta = {}
    if os.path.exists(meta_path):
        with open(meta_path) as mf:
            meta = json.load(mf)
    events = []
    uses = {}
    bg = {}
    seen_ids = set()
    usage_by_id = {}
    with open(path) as f:
        lines = f.readlines()
    if since or until:  # 2026-12-20: the orchestrator's row, begun a day earlier, was dropped whole by --since
        lines = after(lines, since, until)
    rq, dropped = requests_of(lines, run or Run())
    for line in lines:  # one message is several lines with the same id: its usage is counted once
        try:
            d = json.loads(line)
        except ValueError:
            continue
        m = d.get("message") if d.get("type") == "assistant" else None
        if isinstance(m, dict) and m.get("id") and m["id"] not in dropped:
            cur = usage_by_id.setdefault(m["id"], {"in": 0, "cr": 0, "cw": 0, "out": 0})
            for k, v in usage_of(m).items():
                cur[k] = max(cur[k], v)
    for line in lines:
        try:
            d = json.loads(line)
        except ValueError:
            continue
        t = d.get("type")
        if "timestamp" not in d:
            continue
        if t == "attachment":
            # a finished background command arrives as a queued command, not as a user message
            a = d.get("attachment") or {}
            text = a.get("prompt") if isinstance(a.get("prompt"), str) else ""
            if a.get("type") == "queued_command" and "<task-notification>" in text:
                m = re.search(r"<tool-use-id>([^<]+)</tool-use-id>", text)
                events.append(("notify", ts(d["timestamp"]), m.group(1) if m else None, None, None))
            continue
        if t not in ("assistant", "user"):
            continue
        when = ts(d["timestamp"])
        msg = d.get("message") or {}
        content = msg.get("content")
        if t == "assistant":
            mid = msg.get("id")
            first = mid is None or mid not in seen_ids
            seen_ids.add(mid)
            copy = mid in dropped
            use = {"in": 0, "cr": 0, "cw": 0, "out": 0} if copy else usage_by_id.get(mid) or usage_of(msg)
            out = use["out"] if first and not copy else 0
            texts = " ".join(c.get("text", "") for c in content or [] if isinstance(c, dict)
                             and c.get("type") == "text") if isinstance(content, list) else ""
            err = d.get("error") if d.get("isApiErrorMessage") else None
            limit = bool(err in LIMIT_ERRORS or (
                (err or msg.get("model") == "<synthetic>") and LIMIT_LINE.search(texts)))
            info = {"first": first and not copy and not err and msg.get("model") != "<synthetic>", "usage": use,
                    "limit": limit, "err": bool(err), "id": mid}
            calls = []
            for c in content or []:
                if c.get("type") == "tool_use":
                    inp = c.get("input") or {}
                    kind = tool_kind(c.get("name", ""), inp)
                    uses[c["id"]] = (when, kind, c.get("name"), inp)
                    if c.get("name") == "Bash" and inp.get("run_in_background"):
                        bg[c["id"]] = kind
                    calls.append(c["id"])
            events.append(("assistant", when, out, calls, info))
        else:
            if isinstance(content, list) and content and content[0].get("type") == "tool_result":
                events.append(("result", when, content[0].get("tool_use_id"), None, None))
            else:
                text = content if isinstance(content, str) else json.dumps(content)
                m = re.search(r"<tool-use-id>([^<]+)</tool-use-id>", text or "")
                if "<task-notification>" in (text or ""):
                    events.append(("notify", when, m.group(1) if m else None, None, None))
                else:
                    events.append(("prompt", when, None, None, text or ""))
    events.sort(key=lambda e: e[1])
    if not events or (dropped and not rq):  # an agent whose requests are all copies is a copy
        return None
    notify_at = {}
    for ev in events:
        if ev[0] == "notify" and ev[2] not in notify_at:
            notify_at[ev[2]] = ev[1]
    buckets = collections.Counter()
    idle = 0.0
    idle_at = []  # (event index, seconds)
    idle_by = collections.Counter()
    limit_by_day = collections.Counter()
    tot = collections.Counter()
    peak = 0
    rewrites = []  # the gap in seconds before each full cache rewrite
    rewrite_cost = collections.Counter()  # dollars of the full rewrites by the gap before them
    last_asst = None
    first_rs_idx = None
    model_by = collections.Counter()
    tokens_by = collections.Counter()
    first_rs_edit = None
    tokens = 0
    tool_calls = 0
    graph_calls = 0
    ws_runs = 0
    for i, ev in enumerate(events):
        kind, when = ev[0], ev[1]
        if kind == "assistant":
            tokens += ev[2]
            info = ev[4]
            if info["first"] and ctx_of(info["usage"]) > 0:
                u = info["usage"]
                tot["in"] += u["in"]
                tot["cr"] += u["cr"]
                tot["cw"] += u["cw"]
                peak = max(peak, ctx_of(u))
                if last_asst is not None and u["cw"] * 2 > ctx_of(u):
                    prev_ev = events[i - 1]
                    gap_s = 0.0 if prev_ev[0] == "assistant" else (prev_ev[1] - last_asst).total_seconds()
                    rewrites.append(gap_s)
                    if info["id"] in rq:
                        rewrite_cost[gap_bucket(gap_s / 60)] += req_cost(rq[info["id"]])[1]
            last_asst = when
            nxt_t = "text"
            for ev2 in events[i:]:
                if ev2[0] != "assistant":
                    break
                if ev2[3]:
                    u0 = uses.get(ev2[3][0])
                    nxt_t = u0[1] if u0 else "?"
                    break
            tokens_by[nxt_t] += ev[2]
            tool_calls += len(ev[3])
            for cid in ev[3]:
                u = uses.get(cid)
                if u and u[1] == "check:workspace-tests":
                    ws_runs += 1
                if u and u[1] == "graph":
                    graph_calls += 1
                if u and first_rs_edit is None and (
                        u[1] == "edit:code" or (u[2] == "Bash" and bash_edits(u[3].get("command", ""), rs_only=True))):
                    first_rs_edit = when
                    first_rs_idx = i
        if i == 0:
            continue
        gap = (when - events[i - 1][1]).total_seconds()
        if gap <= 0:
            continue
        if gap > IDLE_MIN * 60:
            awake = awake_spans(events[i - 1][1], when, read_sleeps() if sleeps is None else sleeps)
            slept = gap - sum((b - a).total_seconds() for a, b in awake)
            gap -= slept
            cause = None if explained(ev, events[i - 1][1], uses, bg, notify_at) else \
                idle_cause(events, i, uses, bg, notify_at)
            lost = slept + (gap if cause else 0)
            if lost:
                idle += lost
                idle_at.append((i, lost))
                idle_by["sleep"] += slept
                buckets["idle"] += lost
            if cause:
                idle_by[cause] += gap
                if cause == "limit":
                    for a, b in awake:
                        for day, sec in split_by_day(a, b):
                            limit_by_day[day] += sec / 60
                continue
        if kind == "assistant":
            nxt = "text"
            for ev2 in events[i:]:
                if ev2[0] != "assistant":
                    break
                if ev2[3]:
                    u = uses.get(ev2[3][0])
                    nxt = u[1] if u else "?"
                    break
            buckets["model"] += gap
            model_by[nxt] += gap
        elif kind == "result":
            u = uses.get(ev[2])
            k = u[1] if u else "tool:?"
            if ev[2] in bg:
                k = "harness"  # the background launch returns at once
            buckets["tool:" + k if not k.startswith("tool:") else k] += gap
        elif kind == "notify":
            k = bg.get(ev[2], "?")
            buckets["wait:" + k] += gap
        else:
            buckets["prompt"] += gap
    start, end = events[0][1], events[-1][1]
    return {
        "agent": os.path.basename(path)[len("agent-"):-len(".jsonl")],
        "workflow": workflow,
        "desc": name or (workflow + ": " if workflow else "") + meta.get("description", ""),
        "model": meta.get("model", ""),
        "start": start.isoformat(timespec="minutes"),
        "wall_min": round((end - start).total_seconds() / 60, 1),
        "idle_min": round(idle / 60, 1),
        "active_min": round(((end - start).total_seconds() - idle) / 60, 1),
        "to_first_rs_edit_min": round(((first_rs_edit - start).total_seconds()
                                       - sum(g for k, g in idle_at if k <= first_rs_idx)) / 60, 1)
        if first_rs_edit else None,
        "workspace_test_runs": ws_runs,
        "tool_calls": tool_calls,
        "graph_calls": graph_calls,
        "output_tokens": tokens,
        "input_tokens": tot["in"],
        "cache_read_tokens": tot["cr"],
        "cache_write_tokens": tot["cw"],
        "peak_context": peak,
        "cache_rewrites": len(rewrites),
        "rewrite_gaps_min": [round(g / 60, 1) for g in rewrites],
        "idle_by_cause_min": {c: round(idle_by[c] / 60, 1) for c in CAUSES},
        "by_day": by_day(rq, limit_by_day),
        "buckets_min": {k: round(v / 60, 1) for k, v in buckets.most_common()},
        "model_before_min": {k: round(v / 60, 1) for k, v in model_by.most_common()},
        "tokens_before": dict(tokens_by.most_common()),
        **cost_stats(rq),
        "rewrite_cost": {k: rewrite_cost[k] for k in GAP_BUCKETS},
        "copies": len(dropped),
    }


GROUPS = [
    ("model", lambda k: k == "model"),
    ("full checks", lambda k: k.endswith(("workspace-tests", "clippy", "fmt", "wasm", "build"))
     or k.endswith("doc-scripts")),
    ("crate tests", lambda k: k.endswith("crate-tests")),
    ("C logic map", lambda k: k.endswith("c:logic-map")),
    ("read C", lambda k: k.endswith("c:read")),
    ("read docs", lambda k: k.endswith("read:docs")),
    ("read code", lambda k: k.endswith("read:code")),
    ("edit", lambda k: "edit:" in k),
    ("oracle", lambda k: k.endswith("oracle")),
    ("idle", lambda k: k == "idle"),
    ("other", lambda k: True),
]


def grouped(b):
    out = collections.OrderedDict((g, 0.0) for g, _ in GROUPS)
    for k, v in b.items():
        for g, pred in GROUPS:
            if pred(k):
                out[g] += v
                break
    return out


def workflow_name(sessiondir, run):
    """The name a workflow's script gives itself (`export const meta = {name: '...'`), else its run id."""
    try:
        with open(os.path.join(sessiondir, "workflows", run + ".json")) as wf:
            script = json.load(wf).get("script", "")
        m = re.search(r"\bname:\s*['\"]([^'\"]+)['\"]", script)
        if m:
            return m.group(1)
    except (OSError, ValueError, AttributeError):
        pass
    return run


def collect(subdir, main=True, run=None, since="", until=""):
    """Every agent under a `subagents/` directory: the agents of the session, the agents of workflows
    (`workflows/<run>/agent-*.jsonl`) and, beside the directory, the session's own transcript."""
    run = run or Run()
    rows = []
    for p in sorted(glob.glob(os.path.join(subdir, "agent-*.jsonl"))):
        rows.append(analyse(p, run=run, since=since, until=until))
    sessiondir = os.path.dirname(os.path.abspath(subdir.rstrip("/")))
    for p in sorted(glob.glob(os.path.join(subdir, "workflows", "*", "agent-*.jsonl"))):
        wf = os.path.basename(os.path.dirname(p))
        rows.append(analyse(p, workflow=workflow_name(sessiondir, wf), run=run, since=since, until=until))
    session = sessiondir + ".jsonl"
    if main and os.path.exists(session):
        r = analyse(session, name="orchestrator", run=run, since=since, until=until)
        if r:
            r["agent"] = "orchestrator"
            rows.append(r)
    return [r for r in rows if r]


def cost_cells(r):
    c = r["cost"]
    return " | ".join([f"{r['dollars']:.1f}"] + [f"{x:.1f}" for x in c] + [
        ",".join(r["models"]), ",".join(r["efforts"]) or "-", str(r["requests"]), f"{r['calls_per_request']:.2f}",
        f"{r['first_ctx'] / 1e3:.0f}", f"{r['mean_ctx'] / 1e3:.0f}", str(r["compactions"]),
        f"{r['think_share']:.0%}"] + [f"{r['rewrite_cost'][g]:.1f}" for g in GAP_BUCKETS])


def share_line(label, c):
    t = sum(c) or 1
    return (f"{label}: ${sum(c):.0f}; input {c[0] / t:.0%}, cache write {c[1] / t:.0%}, "
            f"cache read {c[2] / t:.0%}, output {c[3] / t:.0%}")


def totals(rows, run, by_model):
    tc = [sum(r["cost"][k] for r in rows) for k in range(4)]
    print(share_line("Cost at list prices", tc) + f"; {run.dropped} requests dropped as copies.")
    if by_model:
        per = collections.defaultdict(lambda: [0.0] * 4)
        for r in rows:
            for m, c in r["cost_by_model"].items():
                per[m] = [x + y for x, y in zip(per[m], c)]
        for m, c in sorted(per.items()):
            print("- " + share_line(m, c))


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("dir", nargs="+", help="session directories; an earlier one keeps a message that a later one repeats")
    ap.add_argument("--since", default="", help="count only what happened from this UTC time on (2026-12-20T08:48): "
                    "a transcript that began earlier is cut there, the orchestrator's too")
    ap.add_argument("--until", default="", help="count only what happened before this UTC time")
    ap.add_argument("--match", default="")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--by-model", action="store_true", help="print the total per model")
    ap.add_argument("--by-day", action="store_true", help="print only the dollars and the minutes idle on a "
                    "usage limit per calendar day (local time)")
    ap.add_argument("--no-main", action="store_true", help="leave out the main session's transcript")
    a = ap.parse_args()
    run = Run()
    rows = [r for d in a.dir for r in collect(d, main=not a.no_main, run=run, since=a.since, until=a.until)
            if not (a.match and a.match not in r["desc"])]
    rows.sort(key=lambda r: r["start"])
    if a.by_day:
        print(by_day_table(rows))
        return
    if a.json:
        json.dump(rows, sys.stdout, indent=1)
        print()
        return
    heads = [g for g, _ in GROUPS]
    cause_heads = ["idle " + c for c in CAUSES]
    tok_heads = ["in k", "cache read M", "cache write k", "out k", "peak ctx k", "rewrites", "rewrite gaps min"]
    cost_heads = ["$", "in $", "write $", "read $", "out $", "model", "effort", "requests", "calls/req",
                  "first ctx k", "mean ctx k", "compactions", "think %"] + ["rewrite $ " + g for g in GAP_BUCKETS]
    cols = (["agent", "model", "start", "wall", "active"] + heads + cause_heads
            + ["ws test runs", "to 1st .rs edit", "graph calls", "tool calls"] + tok_heads + cost_heads)
    print("| " + " | ".join(cols) + " |")
    print("|" + "---|" * len(cols))
    tot = collections.Counter()
    for r in rows:
        g = grouped(r["buckets_min"])
        tot["wall"] += r["wall_min"]
        tot["active"] += r["active_min"]
        for k, v in g.items():
            tot[k] += v
        tot["ws"] += r["workspace_test_runs"]
        ic = r["idle_by_cause_min"]
        gaps = ",".join(f"{x:g}" for x in r["rewrite_gaps_min"])
        print(f"| {r['desc']} | {r['model']} | {r['start'][5:16]} | {r['wall_min']} | {r['active_min']} | "
              + " | ".join(f"{g[h]:.0f}" for h in heads) + " | " + " | ".join(f"{ic[c]:.0f}" for c in CAUSES)
              + f" | {r['workspace_test_runs']} | {r['to_first_rs_edit_min']} | "
              f"{r['graph_calls']} | {r['tool_calls']} | {r['input_tokens'] / 1e3:.0f} | "
              f"{r['cache_read_tokens'] / 1e6:.1f} | {r['cache_write_tokens'] / 1e3:.0f} | "
              f"{r['output_tokens'] / 1e3:.0f} | {r['peak_context'] / 1e3:.0f} | {r['cache_rewrites']} | {gaps} | {cost_cells(r)} |")
    if rows and tot["wall"]:
        print()
        print(f"Total wall {tot['wall']:.0f} min over {len(rows)} agents, of which active {tot['active']:.0f}; "
              f"whole-workspace test runs: {tot['ws']}.")
        for h in heads:
            print(f"- {h}: {tot[h]:.0f} min ({tot[h] / tot['wall']:.0%})")
        by = {c: sum(r["idle_by_cause_min"][c] for r in rows) for c in CAUSES}
        print("- idle by cause: " + ", ".join(f"{c} {by[c]:.0f} min" for c in CAUSES))
    if rows:
        totals(rows, run, a.by_model)


if __name__ == "__main__":
    main()
