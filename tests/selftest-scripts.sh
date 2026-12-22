#!/usr/bin/env bash
# Self-tests of the repository's check and setup scripts: scripts/decision-index.sh,
# scripts/design-cite.sh, scripts/doc-index.sh, scripts/local-env.sh, scripts/seed-target.sh and
# scripts/ci.sh's locks, scenario lanes, options and temporary directory. Each runs on a copy in a temporary directory,
# never on the repository's files; ci.sh runs there with stubs for cargo, the toolchain and the
# scripts it calls. Run by scripts/ci.sh. Needs no build and no mount.
# The texts in single quotes are test data, for the scripts to read; cleanup and said run
# indirectly (trap, holds).
# shellcheck disable=SC2016,SC2329
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
cleanup() {
    local p
    # the stand-in daemons of every run, and the sleeping stubs a failed check left
    cat "$tmp/daemons" "$tmp/sleepers" 2>/dev/null | while read -r p; do kill "$p" 2>/dev/null || true; done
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
for t in go clang protoc; do printf '#!/bin/sh\nexit 0\n' >"$tmp/bin/$t"; done
# sleeper <stage>: shell lines for a stub: when $STUB_SLEEP names the stage, the stub writes its pid and a child's
# to $tmp/sleepers and waits, so that a run can be interrupted there.
sleeper() {
    printf 'case " $STUB_SLEEP " in *" %s "*) echo $$ >>"%s/sleepers"; sleep 300 & echo $! >>"%s/sleepers"; wait ;; esac\n' \
        "$1" "$tmp" "$tmp"
}
# cargo lists one test binary, a stub that exits as $TEST_EXIT says (`--no-run --message-format=json` as in ci.sh's test step).
{
    echo '#!/bin/sh'
    sleeper test
    echo 'exit "${TEST_EXIT:-0}"'
} >"$tmp/bin/test-binary"
{
    printf '#!/bin/sh\ncase " $* " in *" --no-run "*)\n'
    sleeper build
    printf '  [ -n "${NO_TEST_BINARY:-}" ] || echo '"'"'{'
    printf '"reason":"compiler-artifact","manifest_path":"%s/ci/Cargo.toml",' "$tmp"
    printf '"target":{"kind":["lib"],"crate_types":["lib"],"name":"stub"},"profile":{"test":true},'
    printf '"executable":"%s/bin/test-binary"}'"'"' ;;\n*" --release "*)\n' "$tmp"
    sleeper release
    printf ';;\nesac\nexit 0\n'
} >"$tmp/bin/cargo"
printf '#!/bin/sh\necho 12\n' >"$tmp/bin/nproc" # six lanes by default here as on any machine with 12 CPUs
for s in scripts/check-module-maps.sh scripts/decision-index.sh scripts/design-cite.sh tests/selftest-scripts.sh \
    tests/scenarios/selftest-lib.sh; do
    printf '#!/bin/sh\nexit 0\n' >"$tmp/ci/$s"
done
for s in m6desktop kill9; do
    printf '#!/bin/sh\necho "%s||||||$SCENARIO_ROOT|" >>"%s/ran"\n' "$s" "$tmp" >"$tmp/ci/tests/scenarios/$s.sh"
done
# run-all.sh records its call (environment, scenarios, root) and prints run-all's lines; the run named by
# STUB_FAIL (<scenario>:<mode>) fails. The first call in a root leaves a "daemon" behind, with every
# descriptor it got.
cat >"$tmp/ci/tests/scenarios/run-all.sh" <<STUB
#!/bin/sh
echo "\$MODES|\${TARGET:-}|\${R_FILES:-}|\${R_BIG_MIB:-}|\${G3_COMMITS:-}|\$*|\$SCENARIO_ROOT|\$LOG_DIR" >>"$tmp/ran"
if [ ! -e "\$SCENARIO_ROOT/.daemon" ]; then
    : >"\$SCENARIO_ROOT/.daemon"
    sleep 300 >/dev/null 2>&1 &
    echo \$! >>"$tmp/daemons"
fi
rc=0
for m in \$MODES; do
    if [ "\$1:\$m" = "\${STUB_FAIL:-}" ]; then echo "\$1 [\$m]: FAIL (0 s): FAIL: stub"; rc=1
    else echo "\$1 [\$m]: PASS (0 s)"; fi
done
echo "logs: \$LOG_DIR"
exit \$rc
STUB
{
    echo '#!/bin/sh'
    sleeper lanes
    sed 1d "$tmp/ci/tests/scenarios/run-all.sh"
} >"$tmp/run-all" && mv "$tmp/run-all" "$tmp/ci/tests/scenarios/run-all.sh"
printf 'pd() { :; }\npd2() { :; }\nMNT=m MNT2=m2 XDG_RUNTIME_DIR="%s/run"\n' "$tmp" >"$tmp/ci/tests/scenarios/lib.sh"
chmod +x "$tmp"/bin/* "$tmp"/ci/scripts/*.sh "$tmp"/ci/tests/*.sh "$tmp"/ci/tests/scenarios/*.sh
git -C "$tmp/ci" init -q && git -C "$tmp/ci" add -A
ci=(env -u CI TMPDIR="$tmp" PATH="$tmp/bin:$PATH" SCENARIO_ROOT="$tmp/root" XDG_RUNTIME_DIR="$tmp/run" "$tmp/ci/scripts/ci.sh")
# ran <file>: the calls of the last run, without root and log directory, sorted.
ran() { cut -d'|' -f1-6 "$tmp/ran" | sort >"$1"; rm -f "$tmp/ran"; }
# The file exists even when the run fails before any scenario, so the check's output is what shows.
: >"$tmp/daemons"
check "ci: a full run with stubs passes" ok "${ci[@]}"
holds "  the scenarios left daemons" test -s "$tmp/daemons"
holds "  a daemon a scenario left holds no scenario-root lock" flock -n "$tmp/root/.lock" true
holds "  nor a lane root's" bash -c 'for l in "$1"/lane-*/.lock; do flock -n "$l" true || exit 1; done' _ "$tmp/root"
holds "  nor target/ci.lock" flock -n "$tmp/ci/target/ci.lock" true
holds "  in six lanes" test "$(find "$tmp/root" -mindepth 1 -maxdepth 1 -name 'lane-*' | wc -l)" = 6
holds "  each root private and with its .lock" \
    bash -c 'for d in "$1"/lane-*; do [ "$(stat -c %a "$d")" = 700 ] && [ -f "$d/.lock" ] || exit 1; done' _ "$tmp/root"
holds "  each lane in its own root" test "$(cut -d'|' -f7 "$tmp/ran" | sort -u | wc -l)" = 6
holds "  the logs of each lane in target/ci/scenarios/<lane>" \
    grep -q '|target/ci/scenarios/l1$' "$tmp/ran"
ran "$tmp/ran-lanes"
check "ci: --lanes 1 passes" ok "${ci[@]}" --lanes 1
holds "  in one lane" said "scenarios in 1 lane(s): all"
holds "  with its own root" test "$(cut -d'|' -f7 "$tmp/ran" | sort -u)" = "$tmp/root/lane-all"
cp "$tmp/ran" "$tmp/ran-one-order"
ran "$tmp/ran-one"
holds "  runs what the lanes ran" cmp -s "$tmp/ran-lanes" "$tmp/ran-one"
holds "  in the order before lanes: the live and crash set first, kill9 last" \
    bash -c 'head -n1 "$1" | grep -q "^live crash|.*|r1|" && tail -n1 "$1" | grep -q "^kill9|"' _ "$tmp/ran-one-order"
for n in 2 3 4 5; do
    check "ci: --lanes $n passes" ok "${ci[@]}" "--lanes=$n"
    holds "  in $n lanes" said "scenarios in $n lane(s): "
    # a lane's name is part of its D-Bus sockets' paths
    holds "  whose names hold only letters, digits and -" \
        test -z "$(cut -d'|' -f7 "$tmp/ran" | sed 's|.*/lane-||' | grep -v '^[A-Za-z0-9-]*$')"
    holds "  the second runs first in theirs" \
        test "$(grep -m1 '/lane-[^/|]*second' "$tmp/ran" | cut -d'|' -f1,6)" = "second|r1"
    ran "$tmp/ran-n"
    holds "  runs what the six lanes ran" cmp -s "$tmp/ran-lanes" "$tmp/ran-n"
done
check "ci: a failed scenario fails its lane" refused env STUB_FAIL=x16:live "${ci[@]}"
holds "  with the lane's name" grep -Eq '^FAIL +[0-9]+ s  scenarios, lane l1$' "$tmp/out"
holds "  the run and its log" said "x16 [live]: FAIL (0 s): FAIL: stub; log: target/ci/scenarios/l1/x16-live.log"
holds "  and the other lanes' results" \
    test "$(sed '/^==> summary/q' "$tmp/out" | grep -Ec '^PASS +[0-9]+ s  scenarios, lane ')" = 5
holds "  the lane ran to its end" grep -q '|x18|' "$tmp/ran"
rm -f "$tmp/ran"
for bad in "--lanes 0" "--lanes 7" "--lanes x" "--lanes" "--lanes=" "--quick --lanes 2" "--full --lanes 1"; do
    read -ra args <<<"$bad"
    check "ci: $bad is refused" refused "${ci[@]}" "${args[@]}"
done
holds "  before any step" test ! -e "$tmp/ran"
mkdir -p "$tmp/elsewhere"
rm -rf "$tmp/root/lane-l2"
ln -s "$tmp/elsewhere" "$tmp/root/lane-l2"
check "ci: a lane root that is a symlink is refused" refused "${ci[@]}"
holds "  with a message" said "refusing scenario root $tmp/root/lane-l2"
rm "$tmp/root/lane-l2"
check "ci: a lane root locked by another run is refused" refused flock "$tmp/root/lane-l3/.lock" "${ci[@]}"
holds "  with a message" said "another scripts/ci.sh uses the scenario root $tmp/root/lane-l3"
holds "  before any scenario" test ! -e "$tmp/ran"
check "ci: a failing test binary fails the run" refused env TEST_EXIT=101 "${ci[@]}" --quick
holds "  its footer names the binary, the exit code and the log" said \
    "--- FAILED (exit 101): ci lib stub; log: target/ci/test/ci-lib-stub.log"
check "ci: no test binary in cargo's output fails the run" refused env NO_TEST_BINARY=1 "${ci[@]}" --quick
holds "  with a message" said "no test binary found"
# interrupted <stages> <sleepers> <signal> <exit code> [pipe]: a run whose stubs sleep in the stages gets the signal once
# <sleepers> pids are there. It ends with the code, leaves no process of a stage, and nothing holds its locks.
# With `pipe` its output goes to a reader that is gone by then (`ci.sh | tee`).
interrupted() {
    local pid rc=0 i=0 p left=0 start out=$tmp/out reader=
    : >"$tmp/sleepers"
    # A background process ignores SIGINT; ci.sh started from a terminal does not.
    if [[ ${5:-} == pipe ]]; then
        out=$tmp/fifo
        mkfifo "$out"
        cat "$out" >"$tmp/out" &
        reader=$!
    fi
    env --default-signal=INT,PIPE STUB_SLEEP="$1" "${ci[@]}" >"$out" 2>&1 &
    pid=$!
    while [[ $(wc -l <"$tmp/sleepers") -lt $2 ]] && ((i++ < 400)); do sleep 0.05; done
    if [[ -n $reader ]]; then
        kill "$reader"
        wait "$reader" 2>/dev/null || true
        rm -f "$out"
    fi
    start=$SECONDS
    kill "-$3" "$pid"
    wait "$pid" || rc=$?
    while read -r p; do
        kill -0 "$p" 2>/dev/null && left=$((left + 1))
    done <"$tmp/sleepers"
    holds "ci: SIG$3 with $1 running${5:+, the output a closed pipe}: all of them had started" test "$(wc -l <"$tmp/sleepers")" = "$2"
    holds "  exit code $4" test "$rc" = "$4"
    holds "  without waiting for the stubs' 300 s" test $((SECONDS - start)) -lt 60
    holds "  no process left" test "$left" = 0
    holds "  no temporary directory left" test -z "$(find "$tmp" -maxdepth 1 -name 'pdmount-ci-*')"
    holds "  the checkout's lock free" flock -n "$tmp/ci/target/ci.lock" true
    rm -f "$tmp/ran"
}
interrupted "build release" 4 TERM 143
interrupted "test release" 4 TERM 143
interrupted "test release" 4 INT 130
interrupted lanes 12 TERM 143
interrupted lanes 12 INT 130
interrupted lanes 12 TERM 143 pipe
# the mounts it detaches are those under the run's directory, by mountinfo's escaped names
eval "$(sed -n '/^test_mounts() {/,/^}/p' "$repo/scripts/ci.sh")"
printf '1 2 0:1 / %s rw - fuse x rw\n' '/x/ci\0401/t/a' '/x/ci\0401/t2/b' '/x/ci\0401/t/c\134040d' /y >"$tmp/mountinfo"
# shellcheck disable=SC2034 # read by test_mounts
test_tmp="/x/ci 1/t"
holds "ci: the test step's mounts are found under a path with a space" \
    test "$(test_mounts "$tmp/mountinfo")" = "/x/ci 1/t/a"$'\n'"/x/ci 1/t/c\\040d"
: >"$tmp/sleepers"
check "ci: --fail-fast with a failed test step stops" refused env TEST_EXIT=1 STUB_SLEEP=release "${ci[@]}" --fail-fast
holds "  and ends the release build" \
    bash -c '[ -s "$1" ] || exit 1; while read -r p; do ! kill -0 "$p" 2>/dev/null || exit 1; done <"$1"' _ "$tmp/sleepers"
check "ci: a second run in the checkout is refused" refused flock "$tmp/ci/target/ci.lock" "${ci[@]}" --quick
holds "  at once" said "another scripts/ci.sh"
check "seed: target/ holding only ci.lock and ci/ is seeded" ok env PDMOUNT_TARGET_SEED="$tmp/seed" "$tmp/ci/scripts/seed-target.sh"
holds "  debug/ is there" test -d "$tmp/ci/target/debug"
rm -rf "$tmp/ci/target/debug"
check "seed: refused while ci.sh holds target/ci.lock" refused \
    flock "$tmp/ci/target/ci.lock" env PDMOUNT_TARGET_SEED="$tmp/seed" "$tmp/ci/scripts/seed-target.sh"
touch "$tmp/ci/target/other"
check "seed: any other file in target/ is refused" refused env PDMOUNT_TARGET_SEED="$tmp/seed" "$tmp/ci/scripts/seed-target.sh"

## ci.sh's temporary directory (CI.4): a stubbed step writes down the TMPDIR it got, and another key of the file
printf '#!/bin/sh\necho "$TMPDIR$PDMOUNT_OTHER" >"%s/seen"\n' "$tmp" >"$tmp/ci/scripts/check-module-maps.sh"
ci_args=("${ci[@]:4}" --quick) # without `env -u CI TMPDIR=...`
ci_tmp=(env -u CI -u TMPDIR -u PDMOUNT_CI_TMP "${ci_args[@]}")
rm -f "$tmp/seen"
check "ci: without PDMOUNT_CI_TMP it stops" refused "${ci_tmp[@]}"
holds "  the key and the file are named" said "PDMOUNT_CI_TMP is not set in .pdmount-local.env"
holds "  before the first step" test ! -e "$tmp/seen"
rc=0
"${ci_tmp[@]}" >/dev/null 2>&1 || rc=$?
holds "  with exit code 3" test "$rc" = 3
printf "PDMOUNT_CI_TMP='%s'\nexport PDMOUNT_OTHER=leaked\n" "$tmp/ci tmp/d" >"$tmp/ci/.pdmount-local.env"
check "ci: a caller's TMPDIR wins over PDMOUNT_CI_TMP" ok "${ci[@]}" --quick
holds "  the steps get it" test "$(cat "$tmp/seen")" = "$tmp"
holds "  and the key's directory is not made" test ! -e "$tmp/ci tmp"
check "ci: with CI set the key is not read" ok env -u TMPDIR -u PDMOUNT_CI_TMP CI=true "${ci_args[@]}"
holds "  and TMPDIR stays unset" test -z "$(cat "$tmp/seen")"
check "ci: with PDMOUNT_CI_TMP set it runs" ok bash -c 'umask 022; exec "$@"' _ "${ci_tmp[@]}"
holds "  the steps get <dir>/tmp and no other key" test "$(cat "$tmp/seen")" = "$tmp/ci tmp/d/tmp"
holds "  both directories are made private" test "$(stat -c %a "$tmp/ci tmp/d" "$tmp/ci tmp/d/tmp" | sed 's/.*\(...\)$/\1/' | xargs)" = "700 700" # no setgid bit
: >"$tmp/seen"
check "ci: CI=false reads the key" ok env -u TMPDIR -u PDMOUNT_CI_TMP CI=false "${ci_args[@]}"
holds "  the steps get <dir>/tmp" test "$(cat "$tmp/seen")" = "$tmp/ci tmp/d/tmp"
echo "PDMOUNT_CI_TMP=rel" >"$tmp/ci/.pdmount-local.env"
check "ci: a relative PDMOUNT_CI_TMP is refused" refused "${ci_tmp[@]}"
holds "  with a message" said "not an absolute path"
mkdir -p "$tmp/ro/tmp"
chmod 500 "$tmp/ro/tmp"
echo "PDMOUNT_CI_TMP='$tmp/ro'" >"$tmp/ci/.pdmount-local.env"
if ((EUID)); then # root writes there anyway
    check "ci: an unwritable PDMOUNT_CI_TMP is refused" refused "${ci_tmp[@]}"
    holds "  with a message" said "cannot create or write"
fi
rm "$tmp/ci/.pdmount-local.env" "$tmp/seen"
check "ci: with CI set the key is not needed" ok env -u TMPDIR -u PDMOUNT_CI_TMP CI=true "${ci_args[@]}"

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
