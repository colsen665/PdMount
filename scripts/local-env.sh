# shellcheck shell=bash
# Local settings (AGENTS.md, "Local paths"): sourced by the scripts that need a key
# of the gitignored .pdmount-local.env. Bash; safe under `set -euo pipefail`.
#
# Reads the main checkout's file, found from `git rev-parse --git-common-dir`
# (its parent directory), then this script's own checkout's file over it, so
# an agent worktree sees every key of the main checkout's file and its own file
# wins per key; no path is stored anywhere. A variable already set in the
# environment wins over both files: their lines for it are skipped, so a value
# built from it (`C=$B-x`) uses the environment's. One assignment per line: a
# second one on the same line is not looked at. Prints nothing; returns 1
# (message on stderr, naming the file as the main or this checkout's and the
# line number only) when a line of either file is neither blank, a comment nor
# KEY=value, and then sets nothing.

_pdmount_local_env() {
    local _le_root _le_own _le_main="" _le_common _le_file _le_which _le_line _le_name _le_n
    local -a _le_files=()
    local -A _le_saved=()

    _le_root=$(CDPATH='' cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)
    _le_own=$_le_root/.pdmount-local.env
    if _le_common=$(git -C "$_le_root" rev-parse --path-format=absolute --git-common-dir 2>/dev/null); then
        # A bare repository's worktrees have no main checkout to read from.
        if [[ $(basename "$_le_common") == .git ]] &&
            _le_main=$(CDPATH='' cd "$(dirname "$_le_common")" 2>/dev/null && pwd -P); then
            _le_main=$_le_main/.pdmount-local.env
        else
            _le_main=""
        fi
    fi
    # The main checkout first, the own file over it; in the main checkout they are one file.
    [[ -n $_le_main && $_le_main != "$_le_own" && -f $_le_main ]] && _le_files+=("$_le_main")
    [[ -f $_le_own ]] && _le_files+=("$_le_own")
    ((${#_le_files[@]})) || return 0

    # Every file is checked before anything is set; the names already set in the
    # environment are noted.
    for _le_file in "${_le_files[@]}"; do
        _le_which="this checkout's"
        [[ $_le_file == "$_le_own" ]] || _le_which="the main checkout's"
        _le_n=0
        while IFS= read -r _le_line || [[ -n $_le_line ]]; do
            _le_n=$((_le_n + 1))
            [[ $_le_line =~ ^[[:space:]]*(#.*)?$ ]] && continue
            if [[ ! $_le_line =~ ^[[:space:]]*(export[[:space:]]+)?([A-Za-z_][A-Za-z0-9_]*)= ]]; then
                echo "local-env.sh: $_le_which .pdmount-local.env line $_le_n is not KEY=value" >&2
                return 1
            fi
            _le_name=${BASH_REMATCH[2]}
            if [[ -v $_le_name ]]; then
                _le_saved[$_le_name]=1
            fi
        done <"$_le_file"
    done

    # Line by line, skipping the keys the environment sets, so a value that uses one
    # (`C=$B-x`) sees the environment's value; each line is evaluated as `source` would.
    for _le_file in "${_le_files[@]}"; do
        while IFS= read -r _le_line || [[ -n $_le_line ]]; do
            [[ $_le_line =~ ^[[:space:]]*(#.*)?$ ]] && continue
            [[ $_le_line =~ ^[[:space:]]*(export[[:space:]]+)?([A-Za-z_][A-Za-z0-9_]*)= ]] || continue
            [[ -v _le_saved[${BASH_REMATCH[2]}] ]] || eval "$_le_line"
        done <"$_le_file"
    done
}

if _pdmount_local_env; then
    unset -f _pdmount_local_env
else
    unset -f _pdmount_local_env
    return 1
fi
