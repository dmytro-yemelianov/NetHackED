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
  `active` is wall minus idle.

Bash commands are sorted into kinds by what they run (the whole-workspace test
run, crate tests, clippy, fmt, wasm, doc checks, the C logic map, reading C,
reading docs, reading code, git, oracle, other). It also reports the number of
whole-workspace test runs, the time before the first edit of a `.rs` file (through
Edit and Write, and through Bash: `sed -i`, `perl -pi`, `cat > f.rs`, `tee`, `>`/`>>`
redirects, `cp`/`mv` onto a `.rs`, `git apply`, python or perl scripts that write), tool
calls and output tokens.

Usage:
  pipeline_metrics.py SUBAGENTS_DIR [--since 2026-12-11T00:00] [--match M3]
                      [--json]
"""

import argparse
import collections
import datetime as dt
import glob
import json
import os
import re
import sys


def ts(s):
    return dt.datetime.fromisoformat(s.replace("Z", "+00:00"))


IDLE_MIN = 10
PY_WRITE = re.compile(r"write_text|write_bytes|\.write\(|open\([^)]*['\"][wa]|os\.replace|shutil\.(copy|move)")
SHELL_EDIT = re.compile(
    r"\bsed\s+(-[A-Za-z]*i|--in-place)|\bperl\s+-[A-Za-z]*i|\bawk\s+-i\s+inplace|\btee\b|apply_patch|git\s+apply|"
    r"(?<![>=\-&|0-9])>>?\s*['\"]?[^\s&|;'\"<]+\.[A-Za-z]+\b|\b(cp|mv)\s+[^;&|]*\.(rs|toml|md)\b")
RS_PATH = re.compile(r"\.rs\b")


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


def analyse(path):
    meta_path = path[: -len(".jsonl")] + ".meta.json"
    meta = json.load(open(meta_path)) if os.path.exists(meta_path) else {}
    events = []
    uses = {}
    bg = {}
    with open(path) as f:
        for line in f:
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
                    events.append(("notify", ts(d["timestamp"]), m.group(1) if m else None, None))
                continue
            if t not in ("assistant", "user"):
                continue
            when = ts(d["timestamp"])
            msg = d.get("message") or {}
            content = msg.get("content")
            if t == "assistant":
                out = (msg.get("usage") or {}).get("output_tokens", 0)
                calls = []
                for c in content or []:
                    if c.get("type") == "tool_use":
                        inp = c.get("input") or {}
                        kind = tool_kind(c.get("name", ""), inp)
                        uses[c["id"]] = (when, kind, c.get("name"), inp)
                        if c.get("name") == "Bash" and inp.get("run_in_background"):
                            bg[c["id"]] = kind
                        calls.append(c["id"])
                events.append(("assistant", when, out, calls))
            else:
                if isinstance(content, list) and content and content[0].get("type") == "tool_result":
                    events.append(("result", when, content[0].get("tool_use_id"), None))
                else:
                    text = content if isinstance(content, str) else json.dumps(content)
                    m = re.search(r"<tool-use-id>([^<]+)</tool-use-id>", text or "")
                    if "<task-notification>" in (text or ""):
                        events.append(("notify", when, m.group(1) if m else None, None))
                    else:
                        events.append(("prompt", when, None, None))
    events.sort(key=lambda e: e[1])
    if not events:
        return None
    notify_at = {}
    for ev in events:
        if ev[0] == "notify" and ev[2] not in notify_at:
            notify_at[ev[2]] = ev[1]
    buckets = collections.Counter()
    idle = 0.0
    idle_at = []  # (event index, seconds)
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
        if gap > IDLE_MIN * 60 and not explained(ev, events[i - 1][1], uses, bg, notify_at):
            idle += gap
            idle_at.append((i, gap))
            buckets["idle"] += gap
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
        "desc": meta.get("description", ""),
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
        "buckets_min": {k: round(v / 60, 1) for k, v in buckets.most_common()},
        "model_before_min": {k: round(v / 60, 1) for k, v in model_by.most_common()},
        "tokens_before": dict(tokens_by.most_common()),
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


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("dir")
    ap.add_argument("--since", default="")
    ap.add_argument("--match", default="")
    ap.add_argument("--json", action="store_true")
    a = ap.parse_args()
    rows = []
    for p in sorted(glob.glob(os.path.join(a.dir, "agent-*.jsonl"))):
        r = analyse(p)
        if not r or (a.since and r["start"] < a.since) or (a.match and a.match not in r["desc"]):
            continue
        rows.append(r)
    rows.sort(key=lambda r: r["start"])
    if a.json:
        json.dump(rows, sys.stdout, indent=1)
        return
    heads = [g for g, _ in GROUPS]
    print("| agent | model | start | wall | active | " + " | ".join(heads)
          + " | ws test runs | to 1st .rs edit | graph calls | tool calls | out tokens |")
    print("|" + "---|" * (5 + len(heads) + 5))
    tot = collections.Counter()
    for r in rows:
        g = grouped(r["buckets_min"])
        tot["wall"] += r["wall_min"]
        tot["active"] += r["active_min"]
        for k, v in g.items():
            tot[k] += v
        tot["ws"] += r["workspace_test_runs"]
        print(f"| {r['desc']} | {r['model']} | {r['start'][5:16]} | {r['wall_min']} | {r['active_min']} | "
              + " | ".join(f"{g[h]:.0f}" for h in heads)
              + f" | {r['workspace_test_runs']} | {r['to_first_rs_edit_min']} | "
              f"{r['graph_calls']} | {r['tool_calls']} | {r['output_tokens']} |")
    if rows and tot["wall"]:
        print()
        print(f"Total wall {tot['wall']:.0f} min over {len(rows)} agents, of which active {tot['active']:.0f}; "
              f"whole-workspace test runs: {tot['ws']}.")
        for h in heads:
            print(f"- {h}: {tot[h]:.0f} min ({tot[h] / tot['wall']:.0%})")


if __name__ == "__main__":
    main()
