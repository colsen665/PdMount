#!/usr/bin/env bash
# Self-tests of the repository's check and setup scripts: scripts/decision-index.sh,
# scripts/design-cite.sh, scripts/doc-index.sh, scripts/local-env.sh, scripts/seed-target.sh and
# scripts/ci.sh's locks. Each runs on a copy in a temporary directory, never on the repository's
# files; ci.sh runs there with stubs for cargo, the toolchain and the scripts it calls. Run by
# scripts/ci.sh. Needs no build and no mount.
# The texts in single quotes are test data, for the scripts to read; cleanup and said run
# indirectly (trap, holds).
# shellcheck disable=SC2016,SC2329
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
pids=()
cleanup() {
    local p
    for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
    rm -rf "$tmp"
}
trap cleanup EXIT
# git must not find a repository above the copies (local-env.sh would read its file).
export GIT_CEILING_DIRECTORIES=$tmp
failed=0
check() { # <name> <expected: ok|refused> <command...>
    local name=$1 expected=$2
    shift 2
    local got=ok
    "$@" >"$tmp/out" 2>&1 || got=refused
    if [[ $got == "$expected" ]]; then
        echo "$name: PASS"
    else
        echo "$name: FAIL (expected $expected, got $got)"
        sed 's/^/    /' "$tmp/out"
        failed=1
    fi
}
holds() { # <name> <test...>
    local name=$1
    shift
    if "$@"; then echo "$name: PASS"; else echo "$name: FAIL"; failed=1; fi
}
said() { grep -qF -- "$1" "$tmp/out"; } # <text>: the last check's output contains it

# A copy with the scripts, a small decision log and a small design.
copy() { # <dir>
    local d=$1
    mkdir -p "$d/scripts" "$d/docs/decisions" "$d/docs/design"
    cp "$repo"/scripts/{decision-index,design-cite,doc-index,local-env,seed-target,ci}.sh "$d/scripts/"
    printf '# D001 — First\n- **Status:** accepted\n- **Decided by:** user\n- **Date:** 2026-01-01\n' \
        >"$d/docs/decisions/D001-first.md"
    printf '# Decisions\n\n- IDs never assigned: none.\n\n<!-- index:start -->\n<!-- index:end -->\n' \
        >"$d/docs/decisions.md"
    printf '# 1. Goals\n\n| RQ | x |\n|---|---|\n| RQ2 | y |\n' >"$d/docs/design/01-goals.md"
    printf '# 2. Background\n\n| F | x |\n|---|---|\n| F3 | y |\n' >"$d/docs/design/02-background.md"
    printf '# 6. Read path\n\n## 6.3 The cache\n' >"$d/docs/design/06-read-path.md"
    "$d/scripts/decision-index.sh" --write >/dev/null
}

## decision-index.sh
copy "$tmp/di"
check "decision index: a valid log passes" ok "$tmp/di/scripts/decision-index.sh" --check
: >"$tmp/di/docs/decisions/D002-empty.md"
check "decision index: an empty entry file is refused" refused "$tmp/di/scripts/decision-index.sh" --check
holds "  it is named" said "D002-empty.md: empty file"
rm "$tmp/di/docs/decisions/D002-empty.md"
: >"$tmp/di/docs/decisions/D001-again.md"
check "decision index: an empty file beside an entry is refused" refused "$tmp/di/scripts/decision-index.sh" --check
rm "$tmp/di/docs/decisions/D001-again.md"
: >"$tmp/di/docs/decisions/notes.md"
check "decision index: an empty badly named file is refused" refused "$tmp/di/scripts/decision-index.sh" --check

## design-cite.sh (the copy is no git checkout: the files come from find)
copy "$tmp/dc"
cite() { # <expected> <name> <text> [<file>]: --check on a file (docs/note.md) holding the text
    local f=${4:-docs/note.md}
    mkdir -p "$(dirname "$tmp/dc/$f")"
    printf '%s\n' "$3" >"$tmp/dc/$f"
    check "design cite: $2" "$1" "$tmp/dc/scripts/design-cite.sh" --check "$f"
    rm "$tmp/dc/$f"
}
cite ok "a valid cite passes" 'See docs/design/06-read-path.md §6.3 and docs/design/01-goals.md RQ2, F3.'
cite ok "a valid cite in backticks passes" 'See `docs/design/06-read-path.md` §6.3.'
cite ok "a valid anchor passes" 'See [it](docs/design/06-read-path.md#63-the-cache).'
cite refused "the old name and a comma" 'See DESIGN.md, §6.3.'
cite refused "a path in backticks" 'See `docs/design/06-read-path.md` §6.99.'
cite refused "a path and a parenthesis" 'See docs/design/06-read-path.md (§6.99).'
cite refused "a path and a colon" 'See docs/design/06-read-path.md: §6.99.'
cite refused "an anchor that is no heading" 'See [it](docs/design/06-read-path.md#no-such-heading).'
cite refused "a malformed name" 'See docs/design/6-read-path.md.'
cite refused "an RQ id after the first item" 'See docs/design/06-read-path.md §6.3, RQ99.'
cite refused "an F id after the first item" 'See docs/design/01-goals.md RQ2 and F99.'
cite refused "the old name as a link target" 'See [DESIGN.md](DESIGN.md) §6.3.'
cite refused "an anchor into the old name" 'See [it](DESIGN.md#63-the-cache).'
cite ok "a relative link from docs/plans/" 'See [it](../design/06-read-path.md#63-the-cache).' docs/plans/note.md
cite refused "a relative link from docs/plans/ to no heading" 'See [it](../design/06-read-path.md#nope).' docs/plans/note.md
cite refused "a relative path from docs/ to no section" 'See design/06-read-path.md §6.99.'
cite refused "a relative path from docs/ to no file" 'See [it](design/07-none.md).'
cite ok "a relative path that leaves docs/design/ is not checked" 'See [it](../design/07-none.md).'
cite ok "a file whose name starts with - is read as a file" 'See docs/design/06-read-path.md §6.3.' -ok.md
cite refused "  and checked" 'See DESIGN.md §6.3.' -bad.md
holds "  with its own message" said "-bad.md:1: cite of the old single file"
printf 'See [DESIGN.md](DESIGN.md) §6.3 and [it](DESIGN.md#x).\n' >"$tmp/dc/docs/note.md"
"$tmp/dc/scripts/design-cite.sh" --rewrite docs/note.md >/dev/null
holds "design cite: --rewrite leaves the link forms alone" grep -qxF \
    'See [DESIGN.md](DESIGN.md) §6.3 and [it](DESIGN.md#x).' "$tmp/dc/docs/note.md"
# Fences: a ```` fence holds ``` lines; a fence line may end the file without a newline.
copy "$tmp/dcf"
printf '# 6. Read path\n\n````\n```\n## 6.9 Not a heading\nSee §6.99.\n```\n````\n\n## 6.3 The cache\n```' \
    >"$tmp/dcf/docs/design/06-read-path.md"
check "design cite: code in a longer fence is not checked" ok "$tmp/dcf/scripts/design-cite.sh" --check
printf 'See docs/design/06-read-path.md §6.9.\n' >"$tmp/dcf/docs/note.md"
check "design cite: a heading in a longer fence is none" refused "$tmp/dcf/scripts/design-cite.sh" --check docs/note.md
printf 'See docs/design/06-read-path.md §6.3.\n' >"$tmp/dcf/docs/note.md"
check "design cite: a heading before a fence line that ends the file counts" ok \
    "$tmp/dcf/scripts/design-cite.sh" --check docs/note.md
printf 'See DESIGN.md RQ2 and F3, and DESIGN.md, §6.3.\n' >"$tmp/dc/docs/note.md"
"$tmp/dc/scripts/design-cite.sh" --rewrite docs/note.md >/dev/null
holds "design cite: --rewrite gives F3 its own file" grep -qF \
    'See docs/design/01-goals.md RQ2 and docs/design/02-background.md F3, and docs/design/06-read-path.md, §6.3.' \
    "$tmp/dc/docs/note.md"
check "design cite: the rewritten file passes" ok "$tmp/dc/scripts/design-cite.sh" --check docs/note.md
rm "$tmp/dc/docs/note.md"
# A path out of the root is refused (no git checkout: it once passed as root-relative).
printf 'See DESIGN.md §6.3.\n' >"$tmp/outside.md"
check "design cite: --rewrite of a path outside the root is refused" refused \
    bash -c 'cd "$1/dc" && "$1/dc/scripts/design-cite.sh" --rewrite ../outside.md' _ "$tmp"
holds "  the file outside is unchanged" grep -qxF 'See DESIGN.md §6.3.' "$tmp/outside.md"
# In a git checkout: a name git quotes, and a tracked symlink out of the root.
cp -r "$tmp/dc" "$tmp/dcg"
printf 'See DESIGN.md §6.3.\n' >"$tmp/dcg/docs/naïve note.md"
git -C "$tmp/dcg" init -q && git -C "$tmp/dcg" add -A
check "design cite: a file name git quotes is checked" refused "$tmp/dcg/scripts/design-cite.sh" --check
holds "  it is named" said "docs/naïve note.md:1: cite of the old single file"
printf 'See DESIGN.md §6.3.\n' >"$tmp/outside.md"
ln -s ../../outside.md "$tmp/dcg/docs/link.md"
git -C "$tmp/dcg" add -A
"$tmp/dcg/scripts/design-cite.sh" --rewrite >/dev/null
holds "design cite: --rewrite leaves a symlink's target alone" grep -qxF 'See DESIGN.md §6.3.' "$tmp/outside.md"

## doc-index.sh
mkdir -p "$tmp/nomd"
check "doc index: a directory without Markdown files is refused" refused "$repo/scripts/doc-index.sh" "$tmp/nomd"
holds "  with its own message" said "no Markdown files in $tmp/nomd"

## local-env.sh: the environment's value is the one a later value uses
mkdir -p "$tmp/le/scripts"
cp "$repo/scripts/local-env.sh" "$tmp/le/scripts/"
printf 'B=file\nC=$B-x\n' >"$tmp/le/.pdmount-local.env"
holds "local env: a value built from a key the environment sets uses its value" \
    test "$(env B=env bash -c 'source "$1/le/scripts/local-env.sh" && echo "$B $C"' _ "$tmp")" = "env env-x"
holds "local env: without it, the file's" \
    test "$(env -u B bash -c 'source "$1/le/scripts/local-env.sh" && echo "$B $C"' _ "$tmp")" = "file file-x"

## ci.sh's locks and seed-target.sh after a CI run, in a git copy with stubs
copy "$tmp/ci"
mkdir -p "$tmp/ci/tests/scenarios" "$tmp/bin" "$tmp/seed/debug"
for t in cargo go clang protoc; do printf '#!/bin/sh\nexit 0\n' >"$tmp/bin/$t"; done
for s in scripts/check-module-maps.sh scripts/decision-index.sh scripts/design-cite.sh tests/selftest-scripts.sh \
    tests/scenarios/selftest-lib.sh tests/scenarios/m6desktop.sh tests/scenarios/kill9.sh; do
    printf '#!/bin/sh\nexit 0\n' >"$tmp/ci/$s"
done
# The scenarios leave a "daemon" behind, with every descriptor they got.
printf '#!/bin/sh\nsleep 300 >/dev/null 2>&1 &\necho $! >>"%s/daemons"\n' "$tmp" >"$tmp/ci/tests/scenarios/run-all.sh"
printf 'pd() { :; }\npd2() { :; }\nMNT=m MNT2=m2 XDG_RUNTIME_DIR=%s/run\n' "$tmp" >"$tmp/ci/tests/scenarios/lib.sh"
chmod +x "$tmp"/bin/* "$tmp"/ci/scripts/*.sh "$tmp"/ci/tests/*.sh "$tmp"/ci/tests/scenarios/*.sh
git -C "$tmp/ci" init -q && git -C "$tmp/ci" add -A
ci=(env -u CI PATH="$tmp/bin:$PATH" SCENARIO_ROOT="$tmp/root" XDG_RUNTIME_DIR="$tmp/run" "$tmp/ci/scripts/ci.sh")
# The file exists even when the run fails before any scenario, so the check's output is what shows.
: >"$tmp/daemons"
check "ci: a full run with stubs passes" ok "${ci[@]}"
while read -r p; do pids+=("$p"); done <"$tmp/daemons"
holds "  a daemon a scenario left holds no scenario-root lock" flock -n "$tmp/root/.lock" true
holds "  nor target/ci.lock" flock -n "$tmp/ci/target/ci.lock" true
check "ci: a second run in the checkout is refused" refused flock "$tmp/ci/target/ci.lock" "${ci[@]}" --quick
holds "  at once" said "another scripts/ci.sh"
check "seed: target/ holding only ci.lock and ci/ is seeded" ok env PDMOUNT_TARGET_SEED="$tmp/seed" "$tmp/ci/scripts/seed-target.sh"
holds "  debug/ is there" test -d "$tmp/ci/target/debug"
rm -rf "$tmp/ci/target/debug"
check "seed: refused while ci.sh holds target/ci.lock" refused \
    flock "$tmp/ci/target/ci.lock" env PDMOUNT_TARGET_SEED="$tmp/seed" "$tmp/ci/scripts/seed-target.sh"
touch "$tmp/ci/target/other"
check "seed: any other file in target/ is refused" refused env PDMOUNT_TARGET_SEED="$tmp/seed" "$tmp/ci/scripts/seed-target.sh"

## seed-target.sh in a new worktree (no target/) while ci.sh, or a cargo run by hand, starts: a cp
# shim stops the copy until the test says go, so the order is fixed.
rm -rf "$tmp/ci/target"
mkdir -p "$tmp/cpbin"
printf '#!/bin/sh\ncase " $* " in *" -r "*)\n  : >"%s/cp-entered"\n  i=0\n' "$tmp" >"$tmp/cpbin/cp"
printf '  while [ ! -e "%s/cp-go" ] && [ $i -lt 200 ]; do sleep 0.05; i=$((i+1)); done ;;\nesac\n' "$tmp" >>"$tmp/cpbin/cp"
printf 'exec %s "$@"\n' "$(command -v cp)" >>"$tmp/cpbin/cp"
chmod +x "$tmp/cpbin/cp"
seed_paused() { # <then...>: seeds with the copy stopped, runs the command meanwhile, lets the copy go
    rm -f "$tmp/cp-entered" "$tmp/cp-go"
    env PATH="$tmp/cpbin:$PATH" PDMOUNT_TARGET_SEED="$tmp/seed" "$tmp/ci/scripts/seed-target.sh" \
        >"$tmp/seed-out" 2>&1 &
    local seeder=$! i=0
    while [[ ! -e $tmp/cp-entered ]] && ((i++ < 200)); do sleep 0.05; done
    "$@" >"$tmp/out" 2>&1 && got=ok || got=refused
    : >"$tmp/cp-go"
    seed_rc=0
    wait "$seeder" || seed_rc=$?
}
seed_paused "${ci[@]}" --quick
holds "seed: a ci.sh started during seeding into a new worktree is refused" test "$got" = refused
holds "  at once" said "another scripts/ci.sh"
holds "  and the seed goes on" test "$seed_rc" = 0
rm -rf "$tmp/ci/target"
seed_paused flock -n "$tmp/ci/target/ci.lock" mkdir "$tmp/ci/target/debug"
holds "seed: a stand-in for ci.sh cannot take target/ci.lock during seeding" test "$got" = refused
holds "  and nothing is nested" test ! -e "$tmp/ci/target/debug/debug"
rm -rf "$tmp/ci/target"
seed_paused bash -c 'mkdir "$1/debug" && touch "$1/debug/mine"' _ "$tmp/ci/target"
holds "seed: a debug/ made meanwhile without the lock fails the seed" test "$seed_rc" = 1
holds "  is not written into" test ! -e "$tmp/ci/target/debug/debug"
holds "  and is not removed" test -e "$tmp/ci/target/debug/mine"
exit "$failed"
