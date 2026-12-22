#!/usr/bin/env python3
"""Follow NetHack's own repository: what is new there, what it means for the port, which fixes we take.

The C of a branch is upstream/pin.toml's `base` (a release) plus upstream/patches/*.patch (single upstream
commits, in order). scripts/nhversion.py gives every tool that tree, so data, oracle and checks read one C.

  upstream.py sync                 fetch the mirror (~/.cache/nethacked-upstream/NetHack.git); say what is new
  upstream.py new [--all]          the commits after `triaged` (--all: after the base) by what they touch
  upstream.py show SHA             one commit: its functions, our files and tests, later commits to the same functions
  upstream.py take SHA... --why W  write the commits as patches; on a conflict it leaves a folder to resolve in,
                                   then: take SHA --why W --resolved DIR
  upstream.py skip SHA --why W     leave the commit until the version move
  upstream.py triaged SHA          everything up to SHA was read
  upstream.py work [--since REV]   the work list of the fixes taken since REV (default origin/main): upstream_diff.py
  upstream.py move REV             export REV (a release tag; the branch, for a rehearsal) as a tree, say which
                                   fixes it already holds, and print the command of its work list
  upstream.py notes                the C this branch follows, for the release notes
  upstream.py issue                the body of the watch issue (.github/workflows/upstream.yml)
  upstream.py check                the pin and the patches are sound (offline; a step of CI)

Classes of `new`: `ported` changes a C function the engine cites; `data` a table the generators read;
`unported` only functions nobody ported yet (their port reads the C of its day); `other` the rest (windows,
platforms, comments). It proposes; what to take is the owner's decision. Standard library only.
"""
import argparse
import collections
import functools
import json
import multiprocessing
import os
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path[:0] = [str(HERE), str(HERE / "extract")]
import c_logic  # noqa: E402
import nhversion as nhv  # noqa: E402

SCOPES = ("src", "include", "dat", "util", "sys")  # what CI checks out; a patch holds nothing else
CLASSES = ("ported", "data", "unported", "other")
SHA = re.compile(r"^[0-9a-f]{40}$")
RELEASED = re.compile(r"^NetHack-(\d+)\.(\d+)\.(\d+)_Released$")
SCAN_VERSION = 1  # a change of what scan_commit returns


def die(msg):
    sys.exit(f"upstream: {msg}")


# ---------------------------------------------------------------- the pin

def load_pin(root):
    return tomllib.loads((Path(root) / "upstream" / "pin.toml").read_text())


def edit_pin(root, old, new):
    p = Path(root) / "upstream" / "pin.toml"
    text = p.read_text()
    got, n = re.subn(old, lambda _m: new, text, count=1, flags=re.M)
    if n != 1:
        die(f"{p}: no line {old!r}")
    p.write_text(got)


def header(patch):
    """{from, subject, date, why} of a patch file of ours."""
    out = {}
    for ln in Path(patch).read_text(errors="replace").splitlines():
        if ln.startswith("diff --git"):
            break
        k, sep, v = ln.partition(": ")
        if sep:
            out[k.lower()] = v
    return out


def taken(root):
    return {header(p).get("from", ""): p for p in nhv.series(root)}


# ---------------------------------------------------------------- the mirror

def mirror():
    return nhv.cache() / "NetHack.git"


def git(*args, cwd=None, check=True, text=True, stdin=None):
    p = subprocess.run(["git", *args], cwd=cwd or mirror(), capture_output=True, input=stdin)
    if check and p.returncode:
        die(f"git {' '.join(args[:3])}: {p.stderr.decode(errors='replace').strip()}")
    return p.stdout.decode(errors="replace") if text else p.stdout


def sync(pin):
    m = mirror()
    if not m.is_dir():
        m.parent.mkdir(parents=True, exist_ok=True)
        git("clone", "-q", "--bare", pin["repo"], str(m), cwd=m.parent)
    git("fetch", "-q", "--tags", "origin", f"+refs/heads/{pin['branch']}:refs/heads/{pin['branch']}")


def need_mirror():
    if not mirror().is_dir():
        die("no mirror yet: run `scripts/upstream.py sync`")


def resolve(rev):
    need_mirror()
    out = git("rev-parse", "--verify", "-q", rev + "^{commit}", check=False).strip()
    return out or die(f"no commit {rev} in the mirror (run sync)")


def newer_releases(pin):
    """The release tags after the base, oldest first."""
    m = RELEASED.match(pin["base"])
    base = tuple(map(int, m.groups())) if m else (0, 0, 0)
    tags = [(tuple(map(int, t.groups())), t.group()) for t in map(RELEASED.match, git("tag").split()) if t]
    return [t for v, t in sorted(tags) if v > base]


# ---------------------------------------------------------------- what a commit touches

@functools.lru_cache(maxsize=64)
def bodies(blob):
    """{function: its text without comments and spacing} of a C blob of the mirror."""
    if set(blob) == {"0"}:
        return {}
    text = git("cat-file", "blob", blob)
    return {name: c_logic.squash(text[text.rfind("\n", 0, npos) + 1:cl + 1])
            for name, npos, _op, cl in c_logic.find_bodies(c_logic.strip_c(text))}


def use_cache(path):
    """A worker of Linux's fork server keeps the environment of the server's start: name the cache to it."""
    os.environ["NETHACKED_UPSTREAM"] = path


def scan_commit(sha):
    """-> (sha, [[file, function]], [files of SCOPES])"""
    funcs, files = [], []
    for ln in git("diff-tree", "-r", "--no-commit-id", "--no-renames", "--no-abbrev", sha + "^1", sha, "--", *SCOPES).splitlines():
        meta, rel = ln.split("\t", 1)
        old, new = meta.split()[2:4]
        files.append(rel)
        if rel.startswith("src/") and rel.endswith(".c"):
            a, b = bodies(old), bodies(new)
            funcs += [[rel, n] for n in sorted(set(a) | set(b)) if a.get(n) != b.get(n)]
    return sha, funcs, files


def commits(since, branch):
    """[{sha, date, subject, body, funcs, files}] of the commits after `since` that touch SCOPES, oldest first."""
    out = []
    log = git("log", "--reverse", "--topo-order", "--no-merges", "--format=%H%x1f%cs%x1f%s%x1f%b%x1e", f"{since}..{branch}", "--", *SCOPES)
    for rec in log.split("\x1e"):
        if rec.strip():
            sha, date, subject, text = rec.strip("\n").split("\x1f")
            out.append({"sha": sha, "date": date, "subject": subject, "body": text})
    store = nhv.cache() / "scan.json"
    try:
        known = json.loads(store.read_text())
    except (OSError, ValueError):
        known = {}
    if known.get("version") != SCAN_VERSION:
        known = {"version": SCAN_VERSION}
    todo = [c["sha"] for c in out if c["sha"] not in known]
    if todo:
        with multiprocessing.Pool(min(8, os.cpu_count() or 1), use_cache, (str(nhv.cache()),)) as pool:
            for sha, funcs, files in pool.imap_unordered(scan_commit, todo, chunksize=4):
                known[sha] = [funcs, files]
        tmp = store.with_suffix(f".{os.getpid()}")
        tmp.write_text(json.dumps(known))
        tmp.replace(store)
    for c in out:
        c["funcs"], c["files"] = known[c["sha"]]
    return out


def index_of(root):
    """{function: record} of every C function with a body (the call graph, not the logic index: that one leaves out
    helpers such as `mergable`), with the Rust files that cite it now."""
    graph = json.loads((nhv.data_dir(root) / "call-graph.json").read_text())
    return {f["name"]: f for f in c_logic.join(graph, Path(root) / "crates")["functions"]}


def data_inputs():
    """The C files c_tables.py reads for a table, without the functions of src/ (their class says it)."""
    text = (HERE / "extract" / "c_tables.py").read_text()
    names = set(re.findall(r"\b([\w-]+\.(?:h|lua|c))\b", text))
    return {f"{d}/{n}" for n in names for d in ("include", "dat", "src")}


def classify(c, index, inputs):
    """Sets c["class"] and c["ours"] (the ported functions it changes)."""
    c["ours"] = [n for _f, n in c["funcs"] if index.get(n, {}).get("rust_src")]
    in_function = {f for f, _n in c["funcs"]}
    if c["ours"]:
        c["class"] = "ported"
    elif any(f in inputs and f not in in_function for f in c["files"]):
        c["class"] = "data"
    elif any(n in index for _f, n in c["funcs"]):
        c["class"] = "unported"
    else:
        c["class"] = "other"
    return c


def our_findings(root):
    """({issue number: finding}, [(sha prefix, finding)]) of docs/findings.md."""
    issues, shas = {}, []
    p = Path(root) / "docs" / "findings.md"
    for ln in p.read_text().splitlines() if p.is_file() else []:
        m = re.match(r"\| (F\d+) \|", ln)
        if m:
            issues.update({n: m.group(1) for n in re.findall(r"NetHack/issues/(\d+)", ln)})
            shas += [(s, m.group(1)) for s in re.findall(r"\b[0-9a-f]{9,40}\b", ln)]
    return issues, shas


def marks(c, issues, shas):
    """What a reader must know before taking the commit."""
    out = []
    text = c["subject"] + "\n" + c["body"]
    ours = {issues[n] for n in re.findall(r"(?:#|NetHack/issues/)(\d+)", text) if n in issues} | {f for s, f in shas if c["sha"].startswith(s)}
    if ours:
        out.append("our " + ", ".join(sorted(ours)))
    if re.match(r'revert\b', c["subject"], re.I):
        out.append("a revert")
    if re.search(r"follow[- ]?up", text, re.I):
        out.append("a follow-up")
    return out


def later(c, all_commits, done):
    """The commits after `c` that change one of its functions and were not taken: a fix of the fix, perhaps."""
    mine = {tuple(f) for f in c["funcs"]}
    i = next(i for i, x in enumerate(all_commits) if x["sha"] == c["sha"])
    return [(x, sorted({n for f, n in x["funcs"] if (f, n) in mine})) for x in all_commits[i + 1:]
            if x["sha"] not in done and any((f, n) in mine for f, n in x["funcs"])]


# ---------------------------------------------------------------- the reports

def line(c, notes):
    names = c["ours"] if c["class"] == "ported" else [n for _f, n in c["funcs"]] or [Path(f).name for f in c["files"]]
    shown = " ".join(names[:5]) + (f" +{len(names) - 5}" if len(names) > 5 else "")
    return f"{c['sha'][:10]} {c['date']} {c['subject'][:76]}  [{shown}]" + (f"  <{'; '.join(notes)}>" if notes else "")


def report(root, everything=False, classes=CLASSES, limit=None):
    """-> (counts by class, Markdown). The commit lines stand in code blocks: GitHub then turns no `#123`
    of a subject into a link back to NetHack's issues, and no `@name` into a mention."""
    pin = load_pin(root)
    need_mirror()
    index, inputs = index_of(root), data_inputs()
    issues, shas = our_findings(root)
    done = set(taken(root)) | set(pin.get("skip", {}))
    since = pin["base_sha"] if everything else pin["triaged"]
    groups = collections.defaultdict(list)
    for c in commits(since, pin["branch"]):
        if c["sha"] not in done:
            groups[classify(c, index, inputs)["class"]].append(c)
    n = {k: len(groups[k]) for k in CLASSES}
    out = [f"C of this branch: {describe(root)}. Upstream `{pin['branch']}` is at `{resolve(pin['branch'])[:10]}`.",
           "", "Commits after `" + since[:10] + "`, neither taken nor skipped: " + ", ".join(f"{n[k]} {k}" for k in CLASSES) + "."]
    rel = newer_releases(pin)
    if rel:
        out[:0] = [f"**New release: {', '.join(rel)}.** `scripts/upstream.py move {rel[-1]}` starts the move.", ""]
    for k in classes:
        rows = groups[k][::-1]
        if rows:
            shown = rows[:limit]
            out += ["", f"### {k}", "", "```", *(line(c, marks(c, issues, shas)).replace("```", "'''") for c in shown)]
            if len(rows) > len(shown):
                out.append(f"... {len(rows) - len(shown)} older: scripts/upstream.py new")
            out.append("```")
    return n, "\n".join(out) + "\n"


def describe(root):
    pin, n = load_pin(root), len(nhv.series(root))
    m = RELEASED.match(pin["base"])
    name = "NetHack " + ".".join(m.groups()) if m else pin["base"]
    return name + (f" with {n} later upstream fix{'es' if n > 1 else ''}" if n else "")


def show(root, sha):
    pin = load_pin(root)
    index = index_of(root)
    every = commits(pin["base_sha"], pin["branch"])
    c = next((x for x in every if x["sha"] == sha), None)
    if not c:
        die(f"{sha[:10]} is not a commit of {pin['branch']} after {pin['base']} that touches {', '.join(SCOPES)}")
    classify(c, index, data_inputs())
    text = c["body"].rstrip().splitlines()
    print(f"{sha}\n{c['date']}  {c['subject']}\n" + "".join(f"  | {t}\n" for t in text[:12] + ["..."] * (len(text) > 12)) + f"class: {c['class']}"
          + "".join(f"; {m}" for m in marks(c, *our_findings(root))))
    for f, n in c["funcs"]:
        rec = index.get(n, {})
        print(f"  {f} {n}: " + (", ".join(rec.get("rust_src", [])) or "not ported")
              + ("; tests " + ", ".join(rec["rust_test"]) if rec.get("rust_test") else ""))
    for x, names in later(c, every, set(taken(root))):
        print(f"  later: {x['sha'][:10]} {x['date']} {x['subject'][:70]} [{' '.join(names)}]")


def notes(root):
    print(f"C reference: {describe(root)}.")
    for p in nhv.series(root):
        h = header(p)
        print(f"- `{h['from'][:10]}` {h['why']}")


# ---------------------------------------------------------------- taking a fix

def staged_tree(root, pin):
    """A worktree of the mirror at the base with the branch's patches committed: where the next one applies."""
    d = Path(tempfile.mkdtemp(prefix="upstream-take-")) / "nethack"
    git("worktree", "add", "-q", "--detach", str(d), pin["base_sha"])
    for p in nhv.series(root):
        git("apply", "--index", str(p.resolve()), cwd=d)
    commit(d, "the series")
    return d


def commit(d, msg):
    git("-c", "user.name=upstream", "-c", "user.email=upstream@localhost", "-c", "core.hooksPath=/dev/null",
        "-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", msg, cwd=d)


def drop_tree(d):
    git("worktree", "remove", "--force", str(d))
    d.parent.rmdir()


def write_patch(root, d, sha, why):
    git("add", "-A", cwd=d)
    diff = git("diff", "--cached", "--no-color", "--no-ext-diff", "--full-index", "--", *SCOPES, cwd=d, text=False)
    if not diff:
        return None
    if re.search(rb"^\+(<{7}|>{7}) ", diff, re.M):
        die(f"conflict markers are left in {d}")
    if b"GIT binary patch" in diff or b"\nBinary files " in diff:
        die(f"{sha[:10]} changes a binary file: patch(1) cannot carry it")
    subject, date = git("log", "-1", "--format=%s%x1f%cs", sha).strip().split("\x1f")
    have = nhv.series(root)
    n = int(have[-1].name[:4]) + 1 if have else 1
    p = Path(root) / "upstream" / "patches" / f"{n:04d}-{sha[:10]}.patch"
    p.write_bytes(f"From: {sha}\nSubject: {subject}\nDate: {date}\nWhy: {why}\n\n".encode() + diff)
    commit(d, subject)
    return p


def take(root, shas, why, resolved=None):
    pin = load_pin(root)
    if resolved and len(shas) != 1:
        die("--resolved goes with one commit")
    have = taken(root)
    for s in shas:
        if s in have:
            die(f"{s[:10]} is taken: {have[s].name}")
        if s in pin.get("skip", {}):
            die(f"{s[:10]} is skipped in upstream/pin.toml: {pin['skip'][s]}")
        if subprocess.run(["git", "merge-base", "--is-ancestor", s, pin["base_sha"]], cwd=mirror()).returncode == 0:
            die(f"{s[:10]} is in {pin['base']} already")
    order = git("rev-list", "--reverse", "--topo-order", *shas, "^" + pin["base_sha"]).split()
    shas = sorted(shas, key=order.index)
    d = Path(resolved).resolve() if resolved else staged_tree(root, pin)
    for s in shas:
        if not resolved:
            diff = git("diff", "--binary", "--full-index", s + "^1", s, "--", *SCOPES, text=False)
            if not diff:
                drop_tree(d)
                die(f"{s[:10]} changes nothing under {', '.join(SCOPES)}")
            p = subprocess.run(["git", "apply", "--3way", "--index", "-"], cwd=d, input=diff, capture_output=True)
            if p.returncode:
                print(p.stderr.decode(errors="replace").strip(), file=sys.stderr)
                files = git("diff", "--name-only", s + "^1", s, "--", *SCOPES).split()
                before = git("log", "--no-merges", "--format=  %h %cs %s", f"{pin['base_sha']}..{s}^1", "--", *files).splitlines()
                print(f"earlier commits to the same files, one of which it may need ({len(before)}):", *before[:12], sep="\n", file=sys.stderr)
                die(f"{s[:10]} does not apply. Take what it needs first, or resolve it in {d} and run\n"
                    f"  scripts/upstream.py take {s[:10]} --why ... --resolved {d}")
        p = write_patch(root, d, s, why)
        print(f"wrote {p.relative_to(root)}" if p else f"{s[:10]}: nothing left to take, the series holds it")
    drop_tree(d)
    every = commits(pin["base_sha"], pin["branch"])
    done = set(taken(root))
    for s in shas:
        c = next((x for x in every if x["sha"] == s), None)
        for x, names in later(c, every, done) if c else []:
            print(f"look at {x['sha'][:10]} too, it changes {' '.join(names)} after {s[:10]}: {x['subject'][:70]}")


# ---------------------------------------------------------------- the work lists

def upstream_diff(old, new):
    return subprocess.run([sys.executable, str(HERE / "plan" / "upstream_diff.py"), str(old), str(new)]).returncode


def work(root, since):
    base = Path(root) / nhv.DEFAULT_TREE
    if not base.is_dir():
        die(f"no C tree at {base}")
    with tempfile.TemporaryDirectory(prefix="upstream-work-") as tmp:
        old = []
        for rel in git("ls-tree", "-r", "--name-only", since, "--", "upstream/patches/", cwd=root).split():
            if rel.endswith(".patch"):
                p = Path(tmp) / Path(rel).name
                p.write_bytes(git("show", f"{since}:{rel}", cwd=root, text=False))
                old.append(p)
        a = nhv.patched(base, sorted(old)) if old else base
        fixes = nhv.series(root)
        return upstream_diff(a, nhv.patched(base, fixes) if fixes else base)


def export(rev):
    """The tree of `rev` in the cache, read-only; a tag keeps its version as its name."""
    sha = resolve(rev)
    m = RELEASED.match(rev)
    out = nhv.cache() / "trees" / ("NetHack-" + ".".join(m.groups()) if m else f"NetHack-{sha[:10]}")
    if not out.is_dir():
        out.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix=".tmp-", dir=out.parent) as tmp:
            new = Path(tmp) / out.name
            new.mkdir()
            subprocess.run(["tar", "-x", "-C", str(new)], input=git("archive", sha, text=False), check=True)
            for p in new.rglob("*"):
                if p.is_file() and not p.is_symlink():
                    p.chmod(p.stat().st_mode & ~0o222)
            new.rename(out)
    return out


def move(root, rev):
    out = export(rev)
    sha = resolve(rev)
    print(f"tree: {out}" + ("" if RELEASED.match(rev) else "\n(not a release: a rehearsal, not a move)"))
    for s, p in taken(root).items():
        held = subprocess.run(["git", "merge-base", "--is-ancestor", s, sha], cwd=mirror()).returncode == 0
        print(f"  {p.name}: " + ("in it, delete the patch" if held else "NOT in it, take it again on the new base"))
    print(f"work list: python3 scripts/plan/upstream_diff.py {nhv.tree(root)} {out}\nthen docs/workflow.md, \"A new version of NetHack\"")


# ---------------------------------------------------------------- the check

def check(root):
    bad = []
    pin = load_pin(root)
    for k in ("base_sha", "triaged"):
        if not SHA.match(pin.get(k, "")):
            bad.append(f"pin.toml: {k} is not a full sha")
    base = Path(root) / nhv.DEFAULT_TREE
    if base.is_dir() and nhv.tag(base) != pin["base"]:
        bad.append(f"pin.toml: base is {pin['base']}, the tree {nhv.DEFAULT_TREE} is {nhv.tag(base)}")
    seen = set()
    fixes = nhv.series(root)
    for i, p in enumerate(fixes, 1):
        h = header(p)
        sha = h.get("from", "")
        if not SHA.match(sha) or p.name != f"{i:04d}-{sha[:10]}.patch":
            bad.append(f"{p.name}: number {i:04d} and the sha of its From: line expected")
        if not h.get("why") or not h.get("subject"):
            bad.append(f"{p.name}: no Why: or Subject: line")
        if sha in seen:
            bad.append(f"{p.name}: {sha[:10]} is taken twice")
        if sha in pin.get("skip", {}):
            bad.append(f"{p.name}: taken and skipped")
        seen.add(sha)
        out = [f for f in re.findall(r"^diff --git a/(\S+)", p.read_text(errors="replace"), re.M) if f.split("/")[0] not in SCOPES]
        if out:
            bad.append(f"{p.name}: changes {out[0]}, outside {', '.join(SCOPES)}")
    for sha, why in pin.get("skip", {}).items():
        if not SHA.match(sha) or not why.strip():
            bad.append(f"pin.toml: skip {sha}: a full sha and a reason expected")
    if not bad and fixes and base.is_dir():
        nhv.patched(base, fixes)  # stops with the patch that does not apply
    for b in bad:
        print(b)
    if not bad:
        print(f"upstream pin ok: {describe(root)}")
    return 1 if bad else 0


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--root", default=str(ROOT))
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("sync", "notes", "issue", "check"):
        sub.add_parser(name)
    sub.add_parser("new").add_argument("--all", action="store_true")
    for name in ("show", "triaged", "move"):
        sub.add_parser(name).add_argument("rev")
    p = sub.add_parser("take")
    p.add_argument("rev", nargs="+")
    p.add_argument("--why", required=True)
    p.add_argument("--resolved")
    p = sub.add_parser("skip")
    p.add_argument("rev")
    p.add_argument("--why", required=True)
    sub.add_parser("work").add_argument("--since", default="origin/main")
    a = ap.parse_args(argv)
    root = Path(a.root).resolve()
    if "\n" in getattr(a, "why", "") or not getattr(a, "why", "x").strip():
        die("--why is one line")
    if a.cmd == "sync":
        sync(load_pin(root))
        print(report(root, classes=())[1], end="")
    elif a.cmd == "new":
        print(report(root, a.all)[1], end="")
    elif a.cmd == "issue":
        print(report(root, classes=("ported", "data"), limit=100)[1], end="")
    elif a.cmd == "show":
        show(root, resolve(a.rev))
    elif a.cmd == "take":
        take(root, [resolve(r) for r in a.rev], a.why, a.resolved)
    elif a.cmd == "skip":
        sha = resolve(a.rev)
        if sha in taken(root) or sha in load_pin(root).get("skip", {}):
            die(f"{sha[:10]} is taken or skipped already")
        edit_pin(root, r"^\[skip\]$", f"[skip]\n{json.dumps(sha)} = {json.dumps(a.why, ensure_ascii=False)}")
    elif a.cmd == "triaged":
        edit_pin(root, r'^triaged = ".*"$', f'triaged = "{resolve(a.rev)}"')
    elif a.cmd == "work":
        return work(root, a.since)
    elif a.cmd == "move":
        move(root, a.rev)
    elif a.cmd == "notes":
        notes(root)
    else:
        return check(root)
    return 0


if __name__ == "__main__":
    sys.exit(main())
