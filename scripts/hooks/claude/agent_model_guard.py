#!/usr/bin/env python3
"""PreToolUse guard for the Agent tool in the NetHackED repo (registered in .claude/settings.json).

Owner's rule (docs/workflow.md, "Models"): Opus only ports C into the engine; tools, frontends
and mechanical work run on Sonnet; chores on Haiku; Fable only for planning or a review.

- The model is the call's `model`, else the `model:` line of `.claude/agents/<type>.md`.
- `general-purpose` (or no type) is refused: a batch runs as porter, worker, chore or reviewer.
- A description `M<n>[<letter>] batch ...` or `M<n>[<letter>] repair ...` (M5B batch Hit H1,H2)
  is an engine port and runs on Opus only.
- Opus otherwise needs a port description, or a review before 2026-12-25 (the Fable limit).
- Fable needs "review" or "plan" in the description.
Forks and the built-in types with their own model are not checked.
"""
import json
import os
import re
import sys
from datetime import date
from pathlib import Path

ROOT = Path(os.environ.get("CLAUDE_PROJECT_DIR") or Path(__file__).resolve().parents[3])
BATCH = re.compile(r"^M\d+[A-Za-z]? (batch|repair)\b")
PORT = re.compile(r"^M\d+[A-Za-z]? (batch|repair)\b|^M\d+ [SKXAEOB]\d+[a-z]?\b|\bport(s|ing)?\b", re.I)
OWN_MODEL_TYPES = {"Explore", "claude-code-guide", "web-fetch", "statusline-setup", "Plan"}
OPUS_REVIEW_UNTIL = date(2026, 12, 25)


def agent_model(kind):
    f = ROOT / ".claude" / "agents" / f"{kind}.md"
    if f.is_file():
        m = re.search(r"^model:\s*(\S+)", f.read_text(), re.M)
        if m:
            return m.group(1).lower()
    return None


def decide(inp, today):
    """The reason to refuse an Agent call with this tool_input, or None."""
    kind = inp.get("subagent_type") or "general-purpose"
    if kind == "fork" or (kind in OWN_MODEL_TYPES and not inp.get("model")):
        return None
    desc = inp.get("description") or ""
    if kind == "general-purpose":
        return f'Agent "{desc}" is general-purpose: launch porter, worker, chore or reviewer (.claude/agents).'
    model = (inp.get("model") or agent_model(kind) or "opus").lower()
    if BATCH.search(desc) and model != "opus":
        return f'Agent "{desc}" is an engine port and runs on Opus (porter), not {model}.'
    review = re.search(r"\breview", desc, re.I)
    if model == "opus" and not PORT.search(desc) and not (review and today < OPUS_REVIEW_UNTIL):
        return (f'Agent "{desc}" would run on Opus. Owner\'s rule: Opus only ports C into the engine '
                '(description "M5B batch ...", "M5B repair ..." or "port"); a review on Opus only until 2026-12-25. '
                'Use worker (Sonnet) or chore (Haiku).')
    if model == "fable" and not re.search(r"\b(review|plan)", desc, re.I):
        return f'Agent "{desc}" would run on Fable. Owner\'s rule: Fable only for planning or a review.'
    return None


def main():
    try:
        data = json.load(sys.stdin)
    except ValueError:
        return 0
    if data.get("tool_name") != "Agent":
        return 0
    reason = decide(data.get("tool_input") or {}, date.today())
    if reason:
        json.dump({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
                                          "permissionDecisionReason": reason}}, sys.stdout)
    return 0


if __name__ == "__main__":
    sys.exit(main())
