#!/usr/bin/env bash
# Builds the decision log's index from the entry files in docs/decisions/, and checks it or writes it
# into docs/decisions.md between the lines `<!-- index:start -->` and `<!-- index:end -->`.
#
# Usage: scripts/decision-index.sh [--check | --write]
#   --check   (the default) exit 1 if the index differs from the entries or an entry file is wrong
#   --write   replace the index with the generated one (only if the entry files pass the checks)
#
# An entry is `docs/decisions/Dnnn-<slug>.md`. Its first line `# Dnnn — <title>` and its lines
# `- **Status:**`, `- **Decided by:**` and `- **Date:**` (each with its indented continuation lines,
# joined by one space: they are a wrapped sentence or a note such as `Accepted by user <date>`, which
# the index keeps) make the row `| [Dnnn](decisions/<file>) | <title> | <status> | <by> | <date> |`,
# rows in ID order, a `|` in a cell written `\|`. The checks name the files or IDs at fault: an
# empty file, a file name that is not `Dnnn-<slug>.md` or not its heading's ID, an ID in two files,
# an entry without one of the three fields, and an ID missing between D001 and the highest, unless
# docs/decisions.md's line `- IDs never assigned: …` names it.
set -euo pipefail

usage() {
	echo "usage: $0 [--check | --write]" >&2
	exit 2
}

mode="check"
case "${1:-}" in
"" | --check) mode="check" ;;
--write) mode="write" ;;
*) usage ;;
esac
[[ $# -le 1 ]] || usage

cd "$(dirname "$0")/.."
log=docs/decisions.md
dir=docs/decisions
start='<!-- index:start -->'
end='<!-- index:end -->'

[[ -f "$log" ]] || {
	echo "$0: no $log" >&2
	exit 1
}
for marker in "$start" "$end"; do
	n=$(grep -cxF -- "$marker" "$log" || true)
	[[ "$n" == 1 ]] || {
		echo "$log: needs exactly one line \`$marker\` (found $n)" >&2
		exit 1
	}
done

shopt -s nullglob
files=("$dir"/*.md)
[[ ${#files[@]} -gt 0 ]] || {
	echo "$0: no entry files in $dir/" >&2
	exit 1
}
mapfile -t files < <(printf '%s\n' "${files[@]}" | sort -V)

errors=()
# awk reads no record from an empty file, so it would never see one: each is named here.
for f in "${files[@]}"; do
	[[ -s "$f" ]] || errors+=("$f: empty file")
done
table=$(mktemp)
trap 'rm -f "$table"' EXIT

# One awk pass over all entry files: rows on stdout, `ERR <message>` lines for faulty files.
rows=$(LC_ALL=C awk -v dir="$dir" '
	function cell(s) { gsub(/\|/, "\\|", s); return s }
	function flush() {
		if (file == "") return
		if (id == "") { print "ERR " file ": first line is not `# Dnnn — <title>`"; return }
		missing = ""
		for (k = 1; k <= 3; k++) if (!(names[k] in val)) missing = missing ", " names[k]
		if (missing != "") { print "ERR " file ": no " substr(missing, 3) " line"; return }
		printf "| [%s](decisions/%s) | %s | %s | %s | %s |\n", id, base, cell(title), \
			cell(val["Status"]), cell(val["Decided by"]), cell(val["Date"])
	}
	BEGIN { names[1] = "Status"; names[2] = "Decided by"; names[3] = "Date" }
	FNR == 1 {
		flush()
		file = FILENAME; base = FILENAME; sub(/.*\//, "", base)
		delete val; cur = ""; id = ""; title = ""
		if (base !~ /^D[0-9][0-9][0-9]+-[a-z0-9]+(-[a-z0-9]+)*\.md$/) {
			print "ERR " file ": name is not `Dnnn-<slug>.md` (slug: [a-z0-9] words joined by -)"
		}
		if (match($0, /^# D[0-9][0-9][0-9]+ — /)) {
			id = $0; sub(/^# /, "", id); sub(/ — .*/, "", id)
			title = substr($0, RLENGTH + 1)
			if (index(base, id "-") != 1) print "ERR " file ": heading is " id ", name is not " id "-<slug>.md"
			print "ID " id " " file
		}
		next
	}
	match($0, /^- \*\*(Status|Decided by|Date):\*\* /) {
		cur = substr($0, 5, RLENGTH - 8)
		if (cur in val) { print "ERR " file ": two " cur " lines"; cur = ""; next }
		val[cur] = substr($0, RLENGTH + 1)
		next
	}
	cur != "" && /^  +([^ -]|-[^ ])/ { s = $0; sub(/^ +/, "", s); val[cur] = val[cur] " " s; next }
	{ cur = "" }
	END { flush() }
' "${files[@]}")

while IFS= read -r line; do
	case "$line" in
	"ERR "*) errors+=("${line#ERR }") ;;
	"ID "*) ;;
	*) printf '%s\n' "$line" >>"$table" ;;
	esac
done <<<"$rows"

# IDs: duplicates and gaps.
declare -A where=() never=()
highest=0
while read -r _ d f; do
	if [[ -n "${where[$d]:-}" ]]; then
		errors+=("$d is the heading of two files: ${where[$d]} and $f")
	fi
	where[$d]=$f
	((10#${d#D} > highest)) && highest=$((10#${d#D}))
done < <(grep '^ID ' <<<"$rows" || true)
for d in $(grep -m1 '^- IDs never assigned:' "$log" | grep -oE 'D[0-9]{3,}' || true); do
	never[$d]=1
	[[ -z "${where[$d]:-}" ]] || errors+=("$d is listed as never assigned in $log but has an entry: ${where[$d]}")
done
missing=()
for ((n = 1; n <= highest; n++)); do
	d=$(printf 'D%03d' "$n")
	[[ -n "${where[$d]:-}" || -n "${never[$d]:-}" ]] || missing+=("$d")
done
[[ ${#missing[@]} -eq 0 ]] || errors+=("no entry for ${missing[*]} (D001 to D$(printf '%03d' "$highest"); IDs never used go on the line \`- IDs never assigned:\` in $log)")

if [[ ${#errors[@]} -gt 0 ]]; then
	printf '%s\n' "${errors[@]}" >&2
	echo "$0: ${#errors[@]} problem(s) in $dir/" >&2
	exit 1
fi

generated=$(printf '%s\n%s\n' '| ID | Title | Status | Decided by | Date |' '|---|---|---|---|---|'; cat "$table")
current=$(awk -v s="$start" -v e="$end" '$0 == e { p = 0 } p { print } $0 == s { p = 1 }' "$log")

if [[ "$mode" == write ]]; then
	[[ "$generated" == "$current" ]] && exit 0
	out=$(mktemp)
	trap 'rm -f "$table" "$out"' EXIT
	awk -v s="$start" -v e="$end" -v t="$table" '
		$0 == s { print; print "| ID | Title | Status | Decided by | Date |"; print "|---|---|---|---|---|"
			while ((getline l < t) > 0) print l; skip = 1; next }
		$0 == e { skip = 0 }
		!skip { print }
	' "$log" >"$out"
	cat "$out" >"$log"
	echo "$log: index written (${#where[@]} entries)"
	exit 0
fi

if [[ "$generated" != "$current" ]]; then
	differ=$(diff <(printf '%s\n' "$current") <(printf '%s\n' "$generated") | grep -oE '^[<>] \| \[?D[0-9]{3,}' |
		grep -oE 'D[0-9]{3,}' | sort -uV | tr '\n' ' ' || true)
	echo "$log: the index differs from the entries in $dir/${differ:+; rows: ${differ% }}" >&2
	echo "run scripts/decision-index.sh --write" >&2
	exit 1
fi
