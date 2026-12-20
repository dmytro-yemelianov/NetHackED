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


# the lines a table file adds to the state lines (sight, names)
TABLE_TAGS = ("group", "row", "name", "case", "mhm", "cleanup", "end")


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
    if tag not in TAGS + TABLE_TAGS:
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


B64 = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz+/"


def plane(text, width=2):
    """Decode one plane of a `level row` (or a 0/1 plane of a sight `row`,
    width 1): the values of the squares x=0..79."""
    out, i = [], 0
    while i < len(text):
        tok = text[i:i + width]
        v = 0
        for ch in tok:
            v = v * 64 + B64.index(ch)
        i += width
        if i < len(text) and text[i] == "{":
            j = text.index("}", i)
            out += [v] * int(text[i + 1:j])
            i = j + 1
        else:
            out.append(v)
    return out
