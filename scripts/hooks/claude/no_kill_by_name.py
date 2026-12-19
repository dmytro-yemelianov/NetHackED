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

# what may stand before a command word: keywords and wrappers with their options
WRAP = (
    r"(?:(?:if|then|do|else|elif|while|until|!|sudo|command|exec|nohup|env|time|nice|timeout|xargs)\s+"
    r"(?:(?:-\S+|\w+=\S*|\d+[smhd]?)\s+)*)*"
)
# where a command word can start: line start or after ; & | ( ` { , then wrappers
START = r"(?:^|[;&|(`{])\s*" + WRAP + r"(?:\S*/)?"


def word(*names):
    return re.compile(START + r"(?:" + "|".join(names) + r")\b", re.M)


BY_NAME = word("pkill", "killall")
PGREP = word("pgrep", "pidof")
SEEK = word("ps", "lsof")
KILL = word("kill")
LSOF_C = re.compile(START + r"lsof\b[^;&|\n]*\s-\w*c", re.M)
PIPELINE = re.compile(r"\||\$\(|`|\bwhile\b|\bfor\b|\bxargs\b")
SHELL = r"\b(?:ba|z|da)?sh\b"
SHELL_C = re.compile(SHELL + r"[^;&|\n\"']*\s-\w*c\s+$|\beval\s+$")
HEREDOC = re.compile(r"<<-?\s*(['\"]?)(\w+)\1")
SUBST = re.compile(r"\$\([^)]*\)?|`[^`]*`?")


def drop_heredocs(command):
    """Blank the body of every here-document that is not fed to a shell."""
    out, end, keep = [], None, False
    for line in command.split("\n"):
        if end is not None:
            if line.strip() == end:
                end = None
                out.append(line)
            elif keep:
                out.append(line)
            continue
        out.append(line)
        m = HEREDOC.search(line)
        if m:
            end = m.group(2)
            keep = bool(re.search(SHELL + r"|\beval\b", line[: m.start()]))
    return "\n".join(out)


def mask(command):
    """Blank the text of quoted strings, so that a grep pattern naming the words is
    text. A string handed to `sh -c` or `eval` is code and stays; so does a command
    substitution inside double quotes."""
    s, out, i = command, [], 0
    while i < len(s):
        c = s[i]
        if c == "\\":
            out.append(s[i : i + 2])
            i += 2
        elif c in "'\"":
            j = i + 1
            while j < len(s) and s[j] != c:
                j += 2 if (s[j] == "\\" and c == '"') else 1
            body = s[i + 1 : j]
            if SHELL_C.search("".join(out)):
                out.append(";" + body + ";")
            elif c == '"':
                out.append('"' + "".join(m.group(0) for m in SUBST.finditer(body)) + '"')
            else:
                out.append("''")
            i = j + 1
        else:
            out.append(c)
            i += 1
    return "".join(out)


def denied(command):
    text = mask(drop_heredocs(command))
    if BY_NAME.search(text) or LSOF_C.search(text):
        return True
    if PGREP.search(text) and KILL.search(text):
        return True
    return bool(SEEK.search(text) and KILL.search(text) and PIPELINE.search(text))


def main():
    try:
        data = json.load(sys.stdin)
    except ValueError:
        return 0
    if data.get("tool_name") != "Bash":
        return 0
    command = (data.get("tool_input") or {}).get("command") or ""
    if denied(command):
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
