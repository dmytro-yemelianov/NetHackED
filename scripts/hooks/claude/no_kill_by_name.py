#!/usr/bin/env python3
"""PreToolUse guard for the Bash tool in the NetHackED repo.

Owner's decision (2026-12-13): nobody stops processes by name here. Other lanes
and the owner's other projects run the same commands (2026-12-12: one
`pkill -f 'cargo test'` ended a check here and test runs of another project).
Denied: pkill, killall, and kill fed by pgrep. Allowed: kill <pid>, and text
that only mentions the words (grep pkill docs). Registered in .claude/settings.json,
so it runs only in this repository.
"""
import json
import re
import sys

# where a command word can start: line start, after ; & | ( ` { or a keyword or
# a wrapper, or at the start of a `-c` string
START = (
    r"(?:^|[;&|(`{]|\b(?:then|do|else|sudo|command|exec|nohup|env|time)\s|"
    r"\bxargs\s+(?:-\S+\s+(?:\d+\s+)?)*|\s-c\s+[\"'])\s*(?:\S*/)?"
)
BY_NAME = re.compile(START + r"(?:pkill|killall)\b", re.M)
PGREP_KILL = re.compile(
    START + r"kill\b[^;\n]*(?:\$\(|`)[^)`]*\bpgrep\b|\bpgrep\b[^;\n]*\|[^;\n]*\bkill\b", re.M
)


def main():
    try:
        data = json.load(sys.stdin)
    except ValueError:
        return 0
    if data.get("tool_name") != "Bash":
        return 0
    command = (data.get("tool_input") or {}).get("command") or ""
    if BY_NAME.search(command) or PGREP_KILL.search(command):
        json.dump(
            {
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "deny",
                    "permissionDecisionReason": (
                        "Owner's rule: never stop processes by name (pkill, killall, "
                        "pgrep | kill): other lanes and other projects run the same "
                        "commands. Stop only what you started: by its task id "
                        "(TaskStop), or `kill <pid>` with the PID you saved."
                    ),
                }
            },
            sys.stdout,
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
