#!/usr/bin/env bash
# Lists the headings (`#` to `####`) of Markdown files with the line range and size of each
# heading's section, so a brief can cite one part and an agent can read it with offset and limit.
#
# Usage: scripts/doc-index.sh [--over <KB>] <markdown file or directory>...
#   --over <KB>   print only headings whose section is larger than <KB> kilobytes
#   a directory stands for its `*.md` files, in name order (`scripts/doc-index.sh docs/design`); one
#   without any is an error
#
# A section runs from its heading to the line before the next heading of the same or a higher
# level (fewer `#`), so a `##` section includes its `###` subsections. Headings inside fenced
# code blocks are ignored. Output, one line per heading:
#   <first>-<last> <tab> <size> KB <tab> <indent><heading text>
# with two spaces of indent per level below `#`, and the size in KB (1024 bytes) with one decimal.
# With more than one file, each file's lines follow a line with its path (a file with no line to
# print, under --over, is left out).
set -euo pipefail

usage() {
	echo "usage: $0 [--over <KB>] <markdown file or directory>..." >&2
	exit 2
}

over=""
files=()
while [[ $# -gt 0 ]]; do
	case "$1" in
	--over)
		[[ $# -ge 2 ]] || usage
		over="$2"
		[[ "$over" =~ ^[0-9]+([.][0-9]+)?$ ]] || usage
		shift 2
		;;
	-h | --help) usage ;;
	-*) usage ;;
	*)
		if [[ -d "$1" ]]; then
			found=0
			for f in "${1%/}"/*.md; do
				[[ -f "$f" ]] || continue
				files+=("$f")
				found=1
			done
			if ((!found)); then
				echo "$0: no Markdown files in $1" >&2
				exit 1
			fi
		elif [[ -f "$1" ]]; then
			files+=("$1")
		else
			echo "$0: no such file or directory: $1" >&2
			exit 1
		fi
		shift
		;;
	esac
done
[[ ${#files[@]} -gt 0 ]] || usage

index() {
	LC_ALL=C awk -v over="$over" '
	# Bytes per line, newline included (awk length counts characters; LC_ALL=C makes them bytes).
	{ bytes[NR] = length($0) + 1 }
	/^ *(```|~~~)/ { fence = !fence; next }
	!fence && /^#+ / {
		match($0, /^#+/)
		if (RLENGTH > 4) next
		n++
		start[n] = NR
		level[n] = RLENGTH
		text[n] = substr($0, RLENGTH + 2)
	}
	END {
		total = NR
		cum[0] = 0
		for (i = 1; i <= total; i++) cum[i] = cum[i - 1] + bytes[i]
		for (h = 1; h <= n; h++) {
			last = total
			for (k = h + 1; k <= n; k++) {
				if (level[k] <= level[h]) { last = start[k] - 1; break }
			}
			kb = (cum[last] - cum[start[h] - 1]) / 1024
			if (over != "" && kb <= over + 0) continue
			indent = ""
			for (l = 1; l < level[h]; l++) indent = indent "  "
			printf "%d-%d\t%.1f KB\t%s%s\n", start[h], last, kb, indent, text[h]
		}
	}
	' "$1"
}

for file in "${files[@]}"; do
	if [[ ${#files[@]} -eq 1 ]]; then
		index "$file"
	else
		out="$(index "$file")"
		[[ -z "$out" ]] || printf '%s\n%s\n' "$file" "$out"
	fi
done
