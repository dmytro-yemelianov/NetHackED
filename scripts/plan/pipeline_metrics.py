#!/usr/bin/env python3
"""Pipeline metrics from worker agent transcripts.

Reads the JSONL transcripts that Claude Code keeps for each worker agent
(`<session>/subagents/agent-*.jsonl`, with `agent-*.meta.json` beside each)
and splits every agent's wall time into:

- model: the agent thinking and writing (the interval that ends in one of its
  own messages);
- tool:<kind>: waiting for a foreground tool call (Bash, Read, Edit, ...);
- wait:<kind>: idle until a background command it started reports back.

Bash commands are sorted into kinds by what they run (the whole-workspace test
run, crate tests, clippy, fmt, wasm, doc checks, the C logic map, reading C,
reading docs, reading code, git, oracle, other). It also reports the number of
whole-workspace test runs, the time before the first edit of a `.rs` file, tool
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
    if re.search(r"sed -i|perl -pi|\bcat\s*>|\btee\b|>\s*\S+\.(rs|toml|md)\b|python3? -( -)?\s*<<|"
                 r"python3? - \S+ <<|apply_patch|git apply", c):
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
            if t not in ("assistant", "user") or "timestamp" not in d:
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
    buckets = collections.Counter()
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
                if u and u[1] == "edit:code" and first_rs_edit is None:
                    first_rs_edit = when
        if i == 0:
            continue
        gap = (when - events[i - 1][1]).total_seconds()
        if gap <= 0:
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
        "to_first_rs_edit_min": round((first_rs_edit - start).total_seconds() / 60, 1)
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
    print("| agent | model | start | wall | " + " | ".join(heads)
          + " | ws test runs | to 1st .rs edit | graph calls | tool calls | out tokens |")
    print("|" + "---|" * (4 + len(heads) + 5))
    tot = collections.Counter()
    for r in rows:
        g = grouped(r["buckets_min"])
        tot["wall"] += r["wall_min"]
        for k, v in g.items():
            tot[k] += v
        tot["ws"] += r["workspace_test_runs"]
        print(f"| {r['desc']} | {r['model']} | {r['start'][5:16]} | {r['wall_min']} | "
              + " | ".join(f"{g[h]:.0f}" for h in heads)
              + f" | {r['workspace_test_runs']} | {r['to_first_rs_edit_min']} | "
              f"{r['graph_calls']} | {r['tool_calls']} | {r['output_tokens']} |")
    if rows and tot["wall"]:
        print()
        print(f"Total wall {tot['wall']:.0f} min over {len(rows)} agents; whole-workspace test runs: {tot['ws']}.")
        for h in heads:
            print(f"- {h}: {tot[h]:.0f} min ({tot[h] / tot['wall']:.0%})")


if __name__ == "__main__":
    main()
