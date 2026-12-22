#!/usr/bin/env bash
# Rewrites and checks citations of the design, which is one file per section under docs/design/
# (`NN-<slug>.md` for section N, `appendix-<x>-<slug>.md` for an appendix; DESIGN.md is their index).
#
# Usage: scripts/design-cite.sh [--check] [<path>...]
#        scripts/design-cite.sh --rewrite [<path>...]
#   <path>       a file or a directory; none = every file git tracks
#   --check      (the default) exits 1 and lists each problem:
#                - a cite `docs/design/NN-<slug>.md §x` (or, inside docs/design/, the sibling form
#                  `NN-<slug>.md §x`; the path may be in backticks, and followed by `,`, `:` or `(`
#                  before §x) whose file does not exist or has no heading numbered x;
#                - a name under docs/design/, or a section file's name alone, that is no file there
#                  (a section number of one digit, say), or a link into one whose `#anchor` is not the
#                  id GitHub gives one of its headings (approximated: see github_id); a relative path
#                  (`../design/NN-<slug>.md`, `design/…` from docs/, `./…`) is resolved against the
#                  citing file and checked like the full one when it lands in docs/design/ (else skipped);
#                - a `§y` that continues such a cite (`, §y`, ` and §y`, `/§y`, `–§y`) but is in neither
#                  that file nor, inside docs/design/, the file it stands in;
#                - an RQ or F id that continues a cite but is not a row of the file that defines it
#                  (RQ: 01, F: 02);
#                - a cite of the old single file (the word DESIGN, with or without `.md`, followed,
#                  after blanks or `,`, `:` or `(`, by `§x`, `Appendix X`, `RQn` or `Fn`; also the link
#                  form `[…](DESIGN.md) §x`), and a link `DESIGN.md#…` (DESIGN.md is only an index);
#                - a bare `§x` or `Appendix X` inside docs/design/ that is not a heading of its own file.
#   --rewrite    rewrites those cites of the old single file in place, `§x` lists and ranges included, to
#                `docs/design/NN-<slug>.md §x`; consecutive cites into one file share its path. Inside
#                docs/design/ it also rewrites bare `§x` and `Appendix X` into another file to the sibling
#                form; a `§x` into the file itself stays bare. A `,`, `:` or `(` after the old name
#                stays after the path; such a cite that starts with `Appendix X`, the link form and
#                `DESIGN.md#…` are left for --check.
#
# Fenced code inside docs/design/ (diagrams, code) is neither checked nor rewritten. The RQ and F ids
# are unique, like D and P: inside docs/design/ they stay as they are; outside it, one in a rewritten
# cite gets the path of the file that defines it (RQ: 01, F: 02) unless the item before it is in that
# file, and --check accepts one after the first item when that file defines it.
# Outside docs/design/ a bare `§x` (one no path or old-file name starts) is neither checked nor
# rewritten. To leave files out, name the others (`--check $(git ls-files | grep -v '^docs/decisions')`).
# A `§` right after a document's name (`docs/pdcli-evaluation.md` §2, `cs/README.md` §3) belongs to that
# document and is neither checked nor rewritten. Dated records cite the old single file on purpose and are
# skipped, also when named: docs/security/*-review/, docs/plans/m3.md, docs/plans/m4.md,
# docs/pdcli-evaluation.md, docs/handoff-log.md. Also skipped: tests/selftest-scripts.sh, whose fixtures
# hold wrong cites on purpose.
#
# A path given must resolve inside the root (`../x` is refused). Symlinks among the files are skipped,
# neither read nor rewritten. Needs bash, GNU realpath and python3 (run isolated, `python3 -I`).
#
# Known limits (not checked): a range with a hyphen and no second `§` (`§6.1-6.3`), `§§6.1–6.3`, a
# cite that a word or dash separates from the name (`DESIGN.md (see §6)`, `DESIGN.md — §6`), and
# one after a semicolon (`DESIGN.md; §6`).
set -euo pipefail

usage() {
	echo "usage: $0 [--check | --rewrite] [<path>...]" >&2
	exit 2
}

mode=check
case "${1:-}" in
--check) shift ;;
--rewrite)
	mode=rewrite
	shift
	;;
-h | --help) usage ;;
-*) usage ;;
esac

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
[[ -d "$root/docs/design" ]] || {
	echo "$0: no docs/design/ under $root" >&2
	exit 1
}

# Files, NUL-separated: the paths given (directories expanded), or every tracked file; a copy that
# is not a git checkout (a test copy) falls back to find.
list_files() {
	if git -C "$root" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
		git -C "$root" ls-files -z -- "$@"
	else
		# A path starting with `-` would be taken for an option: `./` in front.
		local p args=()
		for p in "${@:-.}"; do
			[[ "$p" == -* ]] && p=./$p
			args+=("$p")
		done
		(cd "$root" && find "${args[@]}" -type f -not -path '*/.git/*' -not -path './target/*' -print0)
	fi
}
# under_root <path>: the path relative to the root, symlinks resolved, if it exists and resolves
# inside the root.
under_root() {
	local abs
	abs=$(realpath -e -- "$1" 2>/dev/null) || return 1
	if [[ "$abs" == "$root" ]]; then
		echo .
	elif [[ "$abs" == "$root/"* ]]; then
		echo "${abs#"$root"/}"
	else
		return 1
	fi
}
# A path is taken relative to the current directory when it resolves there inside the root, else
# relative to the root; one that resolves outside the root (`../x`, a symlink out) is refused.
rel=()
for p in "$@"; do
	if r=$(under_root "$p") || r=$(cd "$root" && under_root "$p"); then
		rel+=("$r")
	else
		echo "$0: no such path under $root: $p" >&2
		exit 2
	fi
done

# The program is in single quotes on purpose: nothing in it is for the shell to expand.
# shellcheck disable=SC2016
list_files "${rel[@]}" | python3 -I -c '
import os, re, sys

root, mode = sys.argv[1], sys.argv[2]
files = [os.path.normpath(os.fsdecode(f)) for f in sys.stdin.buffer.read().split(b"\0") if f]
DIR = "docs/design"
DATED = re.compile(r"^(docs/security/[^/]*-review/|docs/plans/m3\.md$|docs/plans/m4\.md$|"
                   r"docs/pdcli-evaluation\.md$|docs/handoff-log\.md$|tests/selftest-scripts\.sh$)")

# A fence opens with three or more backticks or tildes (an info string after backticks holds none) and
# closes with a line of the same character, at least as long, and nothing else; one left open runs to
# the end of the file.
FENCE = re.compile(r" *(`{3,}|~{3,})(.*)")

def fence_lines(text):
    """The lines of a text (the last one with or without its newline), each with whether it is fenced
    code: a fence line or one between two."""
    out, open_ = [], None
    for line in re.findall(r"[^\n]*\n|[^\n]+$", text):
        m = FENCE.match(line.rstrip("\n"))
        if open_ is None:
            if m and not (m.group(1)[0] == "`" and "`" in m.group(2)):
                open_ = m.group(1)
            out.append((line, open_ is not None))
        else:
            if m and m.group(1)[0] == open_[0] and len(m.group(1)) >= len(open_) and not m.group(2).strip():
                open_ = None
            out.append((line, True))
    return out

def github_id(text, taken):
    """The id GitHub gives a heading, approximated: lowercase, all but letters, digits, `_`, `-` and
    spaces dropped, spaces as `-`; a repeated id gets `-1`, `-2`, ..."""
    base = re.sub(r"[^\w\- ]", "", text.lower()).replace(" ", "-")
    hid, n = base, 0
    while hid in taken:
        n += 1
        hid = f"{base}-{n}"
    return hid

# The design: file per section number or appendix letter, the heading numbers in each file.
by_key, heads, labels, anchors = {}, {}, {}, {}
for name in sorted(os.listdir(os.path.join(root, DIR))):
    m = re.fullmatch(r"(\d\d)-[a-z0-9-]+\.md", name) or re.fullmatch(r"appendix-([a-z])-[a-z0-9-]+\.md", name)
    if not m:
        continue
    key = str(int(m.group(1))) if m.group(1).isdigit() else m.group(1).upper()
    by_key[key] = name
    heads[name], labels[name], anchors[name] = set(), set(), set()
    for line, fenced in fence_lines(open(os.path.join(root, DIR, name), encoding="utf-8").read()):
        if fenced:
            continue
        a = re.match(r"#{1,6} +(.*?)[ #]*$", line)
        if a:
            anchors[name].add(github_id(a.group(1), anchors[name]))
        h = re.match(r"#{1,4} (?:(\d+(?:\.\d+)*)\.?|Appendix ([A-Z])\.) ", line)
        if h:
            heads[name].add(h.group(1) or "Appendix " + h.group(2))
        for lab in re.findall(r"^\| (F\d+|RQ\d+) \|", line):
            labels[name].add(lab)

NUM = r"\d+(?:\.\d+)*"
# One whitespace run, which may cross one line break and the comment leader of the next line.
WS = r"(?:[ \t]+|[ \t]*\n[ \t]*(?://[/!]?|#)?[ \t]*)"
SEC = rf"§{NUM}(?:{WS}?[–—]{WS}?§?{NUM}(?![\d-])|-§{NUM})?"
APP = r"Appendix [A-Z]\b"
LAB = r"(?:RQ\d+|F\d+)\b"
PASS = r"(?:D\d{3}(?: amended)?|M\d+(?:\.\d+)*[a-z]?|P\d+)\b"
PAREN = rf"(?:{WS}?\([^()§\n]*\))"
SEP = rf"(?:{WS}?,{WS}?|{WS}?,?{WS}(?:and|or){WS}|{WS}?/{WS}?)"
ITEM = rf"(?:{SEC}|{APP}|{LAB}|{PASS})"
TAIL = rf"(?:{PAREN}?{SEP}{ITEM})*"
# The document a cite names: the old file, a path into the design, or any other document.
# Between the name of a document and its first item: blanks, or a comma, colon or opening parenthesis.
NSEP = rf"(?:{WS}?[,:(]{WS}?|{WS})"
# `)` after the old name: the link form `[DESIGN.md](DESIGN.md) §x` (reported, never rewritten).
OLD = (rf"(?P<oldpre>[ \t]*)(?:`DESIGN(?:\.md)?`|\bDESIGN(?:\.md)?(?P<oldclose>\))?)(?P<oldws>{NSEP})"
       rf"(?={SEC}|{APP}|{LAB})")
OLDANCHOR = r"\bDESIGN\.md#[\w%-]+"
# Any name under docs/design/, a relative path into a directory named design/ (resolved against the
# citing file), or a name of a section file alone (a malformed one too: reported missing).
PATH = (r"(?<![\w/.-])(?:docs/design/[\w.-]+?|(?:[\w.-]+/)*design/[\w.-]+?"
        r"|(?:\./)?(?:\d+|appendix-[a-z]+)-[a-z0-9-]+)\.md\b")
OTHER = r"(?:[\w./-]+\.(?:md|rs|sh|toml|yml|txt)|README)`?"

CHAIN = re.compile(rf"(?P<old>{OLD})(?P<o>(?:{SEC}|{APP}|{LAB}){TAIL})"
                   rf"|(?P<oldanchor>{OLDANCHOR})"
                   rf"|(?P<path>{PATH})`?{NSEP}(?P<p>(?:{SEC}|{LAB}){TAIL})"
                   rf"|(?P<path0>{PATH})(?:#(?P<anchor>[\w%-]*))?"
                   rf"|(?P<other>{OTHER}{WS}?)(?P<x>{SEC}{TAIL})"
                   rf"|(?P<bare>(?:{SEC}|{APP}){TAIL})")
PIECE = re.compile(rf"(?P<sep>{PAREN}?{SEP})?(?P<item>{ITEM})")

def key_of(item):
    """The design key an item cites (section number, appendix letter), or None for D/M/P."""
    if item.startswith("§"):
        return re.match(r"§(\d+)", item).group(1)
    if item.startswith("Appendix"):
        return item[-1]
    if item.startswith("RQ"):
        return "1"
    if item.startswith("F"):
        return "2"
    return None

def pieces(text):
    """Splits a chain into (separator, item) pairs; the first separator is empty."""
    return [(m.group("sep") or "", m.group("item")) for m in PIECE.finditer(text)]

def range_ends(item):
    """The section numbers of an item: one, or both ends of a range."""
    return re.findall(NUM, item) if item.startswith("§") else []

def render(chain, here):
    """Rewrites the items of a chain, each run of items into one file named once. `here` is the
    design file being rewritten (its own sections stay bare; others get the sibling name) or None
    (others get docs/design/ paths)."""
    out, cur = [], None
    for sep, item in pieces(chain):
        k = key_of(item)
        if k is None or (re.fullmatch(LAB, item) and here is not None):
            # D/M/P ids stay as they are; so do the RQ and F ids inside the design, which are unique
            # like them. Outside it, an RQ or F id gets the path of the file that defines it, unless the
            # item before it is in that file.
            out.append(sep + item)
            continue
        name = by_key.get(k)
        if name is None:
            return None
        ends = range_ends(item)
        if len(ends) == 2 and by_key.get(ends[1].split(".")[0]) != name:
            # A range across files: each end names its file.
            a, b = re.split(r"[–—-]§?", item[1:], maxsplit=1)
            dash = re.search(r"[–—-]", item).group(0)
            other = by_key.get(b.split(".")[0])
            if other is None:
                return None
            item = "§" + a.strip() + dash + prefix(other, here) + "§" + b.strip()
        if item.startswith("Appendix"):
            out.append(sep + ("Appendix " + k if name == here else prefix(name, here).rstrip()))
            cur = name
            continue
        if name == cur or (name == here and cur is None):
            out.append(sep + item)
        else:
            out.append(sep + prefix(name, here) + item)
        cur = name
    return "".join(out)

def prefix(name, here):
    if name == here:
        return ""
    return (name if here else DIR + "/" + name) + " "

def design_name(f, path):
    """The file under docs/design/ a path in file f names, or None for one elsewhere: a docs/design/
    path is from the root, a name alone is that of a section file, any other path is relative to f."""
    if path.startswith(DIR + "/") or "/" not in path:
        return os.path.basename(path)
    p = os.path.normpath(os.path.join(os.path.dirname(f), path))
    return os.path.basename(p) if os.path.dirname(p) == DIR else None

def line_of(text, pos):
    return text.count("\n", 0, pos) + 1

problems, changed = [], []

def check_item(f, text, pos, name, item, why):
    where = f"{f}:{line_of(text, pos)}"
    if name not in heads:
        problems.append(f"{where}: {why}: no file {DIR}/{name}")
    elif item.startswith("§"):
        for n in range_ends(item):
            if n not in heads[name]:
                problems.append(f"{where}: {why}: §{n} is not a heading of {name}")
    elif item.startswith("Appendix"):
        if item not in heads[name]:
            problems.append(f"{where}: {why}: {item} is not {name}")
    elif item not in labels[name]:
        problems.append(f"{where}: {why}: {item} is not a row of {name}")

def check(f, text, here):
    for m in CHAIN.finditer(text):
        if m.group("old"):
            problems.append(f"{f}:{line_of(text, m.start())}: cite of the old single file: "
                            + " ".join(m.group(0).split()))
            continue
        if m.group("oldanchor"):
            problems.append(f"{f}:{line_of(text, m.start())}: anchor into the old single file: "
                            + m.group("oldanchor"))
            continue
        if m.group("path0"):
            name = design_name(f, m.group("path0"))
            if name is None:
                continue
            if name not in heads:
                problems.append(f"{f}:{line_of(text, m.start())}: no file {DIR}/{name}")
            elif m.group("anchor") and m.group("anchor") not in anchors[name]:
                anchor = m.group("anchor")
                problems.append(f"{f}:{line_of(text, m.start())}: #{anchor} is not a heading of {name}")
            continue
        if m.group("path"):
            cur, start, body = design_name(f, m.group("path")), m.start("p"), m.group("p")
            if cur is None:
                continue
        elif m.group("bare") and here is not None:
            cur, start, body = None, m.start("bare"), m.group("bare")
        else:
            continue
        first = True
        for pm in PIECE.finditer(body):
            item, pos = pm.group("item"), start + pm.start("item")
            k = key_of(item)
            if k is None:
                first = False
                continue
            if not first and re.fullmatch(LAB, item):
                # Unique like a D id: checked in the file that defines it.
                check_item(f, text, pos, by_key.get(k, f"<section {k}>"), item, "cite")
                continue
            if cur is not None and (first or by_key.get(k) == cur):
                check_item(f, text, pos, cur, item, "cite")
            elif here is not None:
                check_item(f, text, pos, here, item, "bare cite in " + here)
            else:
                problems.append(f"{f}:{line_of(text, pos)}: {item} continues a cite of {cur} but is not in it")
            first = False

def rewrite(f, text, here):
    def sub(m):
        if m.group("old"):
            if m.group("oldclose"):
                return m.group(0)
            r = render(m.group("o"), None)
            if r is None:
                return m.group(0)
            ws = m.group("oldws")
            if ws.strip(" \t\n/!#"):
                # `DESIGN.md, §x`, `DESIGN.md: §x`, `DESIGN.md (§x)`: the path replaces the name
                # and keeps what follows it; an Appendix, whose path replaces the item, is left for
                # --check to report.
                first, _, rest = r.partition(" ")
                if not first.endswith(".md") or not rest:
                    return m.group(0)
                return m.group("oldpre") + first + ws + rest
            # A cite that starts on the next line keeps that line break (and no trailing blank).
            return (ws if "\n" in ws else m.group("oldpre")) + r
        if m.group("bare") and here is not None:
            r = render(m.group("bare"), here)
            return m.group(0) if r is None else r
        return m.group(0)
    return CHAIN.sub(sub, text)

for f in files:
    if DATED.search(f):
        continue
    path = os.path.join(root, f)
    # A symlink is skipped: reading or rewriting it would act on a file that may be outside the root.
    if os.path.islink(path) or not os.path.realpath(path).startswith(root + os.sep):
        continue
    try:
        text = open(path, encoding="utf-8").read()
    except (UnicodeDecodeError, IsADirectoryError, FileNotFoundError):
        continue
    if not any(w in text for w in ("§", "DESIGN", "Appendix", ".md")):
        continue
    here = os.path.basename(f) if os.path.dirname(f) == DIR and os.path.basename(f) in heads else None
    if here is not None:
        # Fenced code inside the design (diagrams, code), fence lines included, is left as it is: its
        # column layout matters. The parts alternate: text, code, text, ...
        parts = [""]
        for line, code in fence_lines(text):
            if code != (len(parts) % 2 == 0):
                parts.append("")
            parts[-1] += line
    else:
        parts = [text]
    if mode == "rewrite":
        new = "".join(p if i % 2 else rewrite(f, p, here) for i, p in enumerate(parts))
        if new != text:
            open(path, "w", encoding="utf-8").write(new)
            changed.append(f)
    else:
        masked = "".join(re.sub(r"[^\n]", " ", p) if i % 2 else p for i, p in enumerate(parts))
        check(f, masked, here)

if mode == "rewrite":
    for f in changed:
        print("rewritten:", f)
    sys.exit(0)
for p in problems:
    print(p)
sys.exit(1 if problems else 0)
' "$root" "$mode"
