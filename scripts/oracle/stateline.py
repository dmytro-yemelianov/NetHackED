"""Parse the state lines of a monster trace (tests/oracle/README.md,
*Monster state lines*): `level sq mon mongone hero vitals call poss ret`.

parse(line) -> (tag, words, fields): `words` are the leading bare words and
numbers (`sq 3 4` gives ['3', '4']), `fields` the `key=value` pairs with
values read as int (decimal or 0x hex), JSON (`[...]`, `{...}`, `"..."`) or
the text itself. Raises ValueError on a line that does not follow the format.
"""
import json
import re

TAGS = ("level", "sq", "mon", "mongone", "hero", "vitals", "call", "poss",
        "ret")


def tokens(text):
    """Split on spaces outside double quotes, brackets and braces."""
    out, cur, depth, quoted, esc = [], "", 0, False, False
    for ch in text:
        if quoted:
            cur += ch
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                quoted = False
            continue
        if ch == '"':
            quoted = True
        elif ch in "[{":
            depth += 1
        elif ch in "]}":
            depth -= 1
        if ch == " " and depth == 0:
            if cur:
                out.append(cur)
            cur = ""
        else:
            cur += ch
    if quoted or depth:
        raise ValueError("unbalanced quote or bracket")
    if cur:
        out.append(cur)
    return out


def value(text):
    if re.fullmatch(r"-?\d+", text):
        return int(text)
    if re.fullmatch(r"0x[0-9a-fA-F]+", text):
        return int(text, 16)
    if text[:1] in '[{"':
        return json.loads(text)
    return text


def parse(line):
    tag, _, rest = line.partition(" ")
    if tag not in TAGS:
        raise ValueError(f"unknown tag {tag}")
    words, fields = [], {}
    for tok in tokens(rest):
        key, eq, val = tok.partition("=")
        if eq and re.fullmatch(r"[A-Za-z_][A-Za-z_0-9]*", key):
            if key in fields:
                raise ValueError(f"{key} twice")
            fields[key] = value(val)
        else:
            words.append(tok)
    return tag, words, fields
