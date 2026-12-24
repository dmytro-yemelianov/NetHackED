#!/usr/bin/env python3
"""One definition of a `not modelled` / `not ported` marker and of its owner (GR12-20).

call_tree.py and check-markers-owned.py both import this; neither keeps its own regex.

  MARKER_RE          the words that make a comment a marker
  marker_owner(text, cards=None) -> the owner a marker text names, or None

An owner is one of: `M5c card S1` / `M5b card H0` / `card S1`, a milestone (M6a to M6c, M6, M7a to M7c, M7, M8),
an F, T or GR row (`F183`, `T3`, `GR11-2`), or a bare card id. With `cards` (the ids of the
plan's `### Task <id>:` headings) only those ids count as a bare card; without, any `A1` does
(call_tree.py then decides whether the card is the plan's).
"""
import re

MARKER_RE = re.compile(r"not (?:modell?ed|ported)", re.I)
_FIXED = r"M\d+[a-z]? card [A-Z]+\d+|card [A-Z]+\d+|M6[abc]?|M7[abc]?|M8|F\d+|T\d+|GR\d+(?:-\d+)?"


def owner_rx(cards=None):
    if cards is None:
        bare = r"[A-Z]\d+"
    else:
        bare = "|".join(sorted({re.escape(c) for c in cards}, key=len, reverse=True))
    return re.compile(rf"\b(?:{_FIXED}{'|' + bare if bare else ''})\b")


def marker_owner(text, cards=None):
    m = owner_rx(cards).search(text)
    return m.group(0) if m else None
