#!/usr/bin/env bash
# Local CI (TODO.md M0.7). The GitHub workflow ci.yml runs --quick on pushes and the full run weekly (D097).
#
# Runs formatting, lints, build and tests for the whole workspace. The SDK
# fork is fetched from GitHub at the commit pinned in
# Cargo.toml. Building proton-crypto needs Go, clang and protoc.
#
# Usage: scripts/ci.sh [--quick | --full] [--lanes <n>] [--fail-fast] [--verbose]
#   --quick     skips the release build and the scenario scripts.
#   --full      runs every scenario in every verify mode, `second` included (the
#               M scenarios, e2 and the X scenarios only in `live`), and the property tests at
#               10 000 cases; its scenarios run in one lane, one after another.
#   --lanes <n> the default run's scenarios in n lanes at once (1 to the number of lists in
#               lane_lists below; default: that number, lowered to nproc / 2 when smaller).
#               --lanes 1 runs them in one lane in the order of `sequence` (as before lanes).
#   --fail-fast stops at the first failed step. Without it every step runs and the
#               summary at the end lists each result (D098); the exit code is 1 if any
#               step failed or was skipped because a step it needs failed. In the
#               scenario lanes it stops every lane before its next scenario once a scenario
#               failed in any lane (those lanes show STOP), after each lane's clean-up.
#   --verbose   streams every step's output to the terminal (D147). Without it, a run
#               outside GitHub Actions (no CI variable) writes each step's output to
#               target/ci/<nn>-<step>.log (emptied at the start of a run) and prints one
#               line per step: result, seconds, name. A failed step adds an excerpt (the
#               failing tests and their panics, the clippy or fmt diagnostics, else the last
#               40 lines) and its log's path. With CI set (GitHub Actions) every step streams; the
#               lanes' lines carry the lane's name.
#               The test step runs the workspace's test binaries and the doc-tests at once, each
#               with its own log in target/ci/test/ (parallel_tests).
# By default a representative set of scenarios runs in `live` and `crash`
# mode, four of them also in `second` mode (a second device receives what the
# first one did), and the two-device scenarios m1..m7 and e1/e2, queue, ops
# and the stop-flush scenarios x1..x4 and x11, the conflict notifications x6, the pending marker x12, the desktop bus x13, the further roots x14, the Shared mount x15, writes into shares x16, the Photos mount x17, unverified signatures x18, `cache wipe` in every mount x19 and the slow-download notification x20 in `live` mode, the test of `scripts/repro/m6-desktop.sh` (`m6desktop`), and r1 and g1 in a share's tree (TARGET=share; with --full r1 g1 n1 m1 m3 in every mode). Scenarios run over the fake backend (BACKEND=fake, D030), with
# profiles, mountpoints and a fake drive of their own in tmpfs (SCENARIO_ROOT).
# The release build runs in the background beside the quick steps and is collected, as its
# own step, before the scenarios; the scenarios use target/debug/pdmount.
# The scenarios run in lanes at once (D098 amended), each a step with a root of its own:
# unless SCENARIO_ROOT is set, /dev/shm/pdmount-ci-<checksum of the checkout's path>-lane-<name>,
# so runs in different worktrees can go on at once too; with SCENARIO_ROOT set, its
# subdirectories lane-<name>. Each lane root is private (0700, refused when a symlink or
# another user's) and locked by its .lock; a SCENARIO_ROOT set by the caller is locked too.
# A lane's scenario logs stay in target/ci/scenarios/<lane>/; its step's log holds one line
# per scenario run, a failed one with its log's path, and the lane's clean-up.
# Every run, quick or full, first takes the
# checkout's lock target/ci.lock, before target/ci/ is emptied, so a second run in
# the same checkout is refused at once and leaves the first one's logs alone; with
# CI set too (a fresh runner: harmless). scripts/seed-target.sh takes target/ci.lock too, and
# counts a target/ holding only it and target/ci/ as empty. The steps, the release build and
# the lanes run with every lock's descriptor closed (8, 9 and the lane roots'), so a daemon a
# scenario leaves behind holds none once this script ends.
# Temporary files (CI.4): every step gets TMPDIR=<dir>/tmp, <dir> the local key PDMOUNT_CI_TMP
# (scripts/local-env.sh), created 0700 when missing. A TMPDIR set by the caller wins, and with
# CI set the key is not read. Without the key the script exits 3 before the first step.
# Interrupted (Ctrl-C, SIGTERM) or stopped early, the script first ends what it runs in the background,
# the release build, the test binaries and the scenario lanes, and only then gives up its locks (on_exit).
# clean_up sources lib.sh in a subshell on purpose: its variables stay there.
# shellcheck disable=SC2031
set -uo pipefail

cd "$(dirname "$0")/.." || exit 2

# The default run's scenarios in lanes (D098 amended): `<name> <seconds> <item>...` per list. The lists
# are balanced by the scenarios' times in six lanes (CI.1: the mean of two runs, the longest first into
# the least-loaded list, then m5 and x2 swapped), their seconds the sum; --lanes below the number of
# lists puts the longest list first into the least-loaded lane. A list keeps the order of `sequence`,
# except that x16 and the `second` runs, the timing-sensitive ones, come first in their list, and the
# `second` list first in a lane of several lists: a `second` run waits for device B to apply the events
# that earlier scenarios in its root left.
# An item is `<group>:<scenario>,...`, one run-all.sh call per scenario in the group's environment
# (group_env; no scenario: one call for all of them), or m6desktop or kill9.
lane_lists=(
    "second 478 second:r1,r3,g3,a1 live:x14,x19"
    "crash 485 lc:r1,r3,r4,r6,r7,g3,g4,g6,g6_read,n1,a1,a6,sha live:x15,x17 share:r1,g1 m6desktop kill9"
    "l1 501 live:x16,ops,x1,x13,x18"
    "l2 470 live:m3,m6,m7,queue,svc,x2,x3"
    "l3 492 live:e1,x4,x6,x11,x12"
    "l4 506 live:e2,m1,m4,m5,x20"
)
# --lanes 1: the same items in one sequence, in the order before lanes. --full: its own sequence.
sequence="lc:r1,r3,r4,r6,r7,g3,g4,g6,g6_read,n1,a1,a6,sha second:r1,r3,g3,a1"
sequence+=" live:e1,e2,m1,m3,m4,m5,m6,m7,queue,ops,svc,x1,x2,x3,x4,x6,x11,x12,x13,x14,x15,x16,x17,x18,x19,x20"
sequence+=" share:r1,g1 m6desktop kill9"
full_sequence="every: share-every:r1,g1,n1,m1,m3 m6desktop kill9"

usage() {
    echo "usage: $0 [--quick | --full] [--lanes <n>] [--fail-fast] [--verbose]" >&2
    exit 2
}
quick=0
full=0
lanes=""
lanes_given=0
fail_fast=0
verbose=0
[[ -n ${CI:-} && ${CI} != false ]] && verbose=1
while (($#)); do
    case "$1" in
        --quick) quick=1 ;;
        --full) full=1 ;;
        --lanes) (($# > 1)) || usage; lanes=$2 lanes_given=1; shift ;;
        --lanes=*) lanes=${1#--lanes=} lanes_given=1 ;;
        --fail-fast) fail_fast=1 ;;
        --verbose) verbose=1 ;;
        *) usage ;;
    esac
    shift
done
((quick && full)) && usage
if ((lanes_given)); then
    if ((quick || full)); then
        echo "--lanes is for the default run (no --quick or --full)" >&2
        exit 2
    fi
    if [[ ! $lanes =~ ^[1-9][0-9]*$ ]] || ((lanes > ${#lane_lists[@]})); then
        echo "--lanes takes 1 to ${#lane_lists[@]}" >&2
        exit 2
    fi
else
    lanes=${#lane_lists[@]}
    half=$(($(nproc 2>/dev/null || echo 2) / 2))
    ((half < lanes)) && lanes=$((half > 1 ? half : 1))
fi

step() { printf '\n==> %s\n' "$*"; }

# ci_tmpdir: exports TMPDIR for every step (see the header). The local settings are read in a
# subshell, so no other key reaches the steps.
ci_tmpdir() {
    local dir
    [[ -n ${CI:-} && ${CI} != false ]] && return 0
    [[ -n ${TMPDIR:-} ]] && return 0
    # shellcheck source=scripts/local-env.sh
    dir=$(source scripts/local-env.sh && printf '%s' "${PDMOUNT_CI_TMP:-}") || exit 1
    if [[ -z $dir ]]; then
        echo "PDMOUNT_CI_TMP is not set in .pdmount-local.env. Ask the user: which directory should hold the" \
            "CI's temporary files (an absolute path, not mounted noexec; created when missing)?" \
            "TMPDIR set by the caller wins." >&2
        exit 3
    fi
    if [[ $dir != /* ]]; then
        echo "PDMOUNT_CI_TMP is not an absolute path" >&2
        exit 1
    fi
    if ! (umask 077 && mkdir -p -- "$dir/tmp") || [[ ! -w $dir/tmp ]]; then
        echo "PDMOUNT_CI_TMP: cannot create or write $dir/tmp" >&2
        exit 1
    fi
    export TMPDIR=$dir/tmp
}
ci_tmpdir

# What the script runs in the background (the release build, the test binaries, the lanes) is started with
# job control on (set -m), each in a process group of its own: a terminal's Ctrl-C reaches only ci.sh, and
# on_exit ends each one with the processes it started.
release_pid=""
test_pids=()
test_tmp=""
declare -A lane_of=() # the running lanes: pid -> index
# end_groups <seconds> <pid>...: ends the processes' groups, with SIGTERM, and with SIGKILL when one is still
# there after <seconds>; returns when they are gone. A process in an uninterruptible wait (a test that holds a
# FUSE request of its own mount when it is killed) outlasts SIGKILL: that wait is bounded, and the group is named.
end_groups() {
    local grace=$1 signal pid i left=()
    shift
    (($#)) || return 0
    for signal in TERM KILL; do
        for pid in "$@"; do kill "-$signal" -- "-$pid" 2>/dev/null; done
        for ((i = 0; i <= grace * 10; i++)); do
            left=()
            for pid in "$@"; do kill -0 -- "-$pid" 2>/dev/null && left+=("$pid"); done
            ((${#left[@]})) || return 0
            sleep 0.1
        done
        grace=5
    done
    echo "warning: the process groups ${left[*]} did not end after SIGKILL" >&2
}
# interruptible: from here SIGINT and SIGTERM end the script at once where it waits for background work (exit 130
# or 143, through on_exit); `trap - INT TERM` undoes it.
interruptible() {
    trap 'exit 130' INT
    trap 'exit 143' TERM
}
stop_release() {
    [[ -n $release_pid ]] || return 0
    end_groups 5 "$release_pid"
    release_pid=""
}
# stop_lanes: 15 s, since a daemon in the foreground of a scenario takes up to 10 s to unmount.
stop_lanes() {
    ((${#lane_of[@]})) || return 0
    echo "interrupted: ending the scenario lanes; mounts and profiles may be left under $(lane_root '<name>')" >&2
    end_groups 15 "${!lane_of[@]}"
    lane_of=()
}
on_exit() {
    trap '' INT TERM PIPE # PIPE: the reader of a `ci.sh | tee` may be gone, and the messages below must not end this
    stop_tests
    stop_lanes
    stop_release
}
trap on_exit EXIT

# slug <name>: the name in lowercase, runs of other characters as one dash.
slug() {
    local s=${1,,}
    s=${s//[^a-z0-9]/-}
    while [[ $s == *--* ]]; do s=${s//--/-}; done
    s=${s#-}
    echo "${s%-}"
}

names=()
declare -A result=() seconds=()

summary() {
    local name failed=()
    step "summary"
    for name in "${names[@]}"; do
        printf '%-4s %5s s  %s\n' "${result[$name]}" "${seconds[$name]}" "$name"
        [[ ${result[$name]} == PASS ]] || failed+=("$name")
    done
    if ((${#failed[@]})); then
        step "FAILED: ${failed[*]}"
        ((verbose)) || echo "logs: target/ci/"
        exit 1
    fi
    step "ok"
}

# excerpt <kind> <log>: what a failed step shows on the terminal, at most 60 lines (the
# cut is counted); a step without a recognised kind shows the last 40 lines.
excerpt() {
    local kind=$1 out="" log
    log=$(mktemp "${TMPDIR:-/tmp}/pdmount-ci-excerpt.XXXXXX")
    sed 's/\x1b\[[0-9;]*[A-Za-z]//g' "$2" >"$log" # no colour codes (rustfmt colours a file)
    case $kind in
        test) # the `failures:` block of each test binary, up to its `test result:` line, under the
            # binary's header line (parallel_tests); a binary that failed without one (a crash) by its footer
            out=$(awk '
                /^--- test binary: / { head = $0; shown = 0 }
                /^failures:$/ { p = 1; if (!shown) { print head; shown = 1 } }
                p { print }
                /^test result:/ { p = 0 }
                /^--- FAILED \(exit / { print }' "$log") ;;
        fmt) out=$(grep -v '^$' "$log") ;;
    esac
    if [[ -z $out && ( $kind == test || $kind == clippy ) ]]; then
        # compiler diagnostics: error and warning lines with their locations
        # (warnings only when there is no error: those of a dependency built by path are noise)
        out=$(awk '
            { lines[NR] = $0 }
            /^error(\[[A-Za-z0-9]+\])?:/ { errors = 1 }
            END {
                for (i = 1; i <= NR; i++) {
                    if (lines[i] ~ /^(error|warning)(\[[A-Za-z0-9]+\])?:/) {
                        show = (lines[i] ~ /^error/ || !errors)
                    }
                    if (show && lines[i] ~ /^(error|warning|  *-->)/) print lines[i]
                }
            }' "$log")
    fi
    if [[ -z $out ]]; then
        tail -n 40 "$log"
        rm -f "$log"
        return
    fi
    local total
    total=$(printf '%s\n' "$out" | wc -l)
    printf '%s\n' "$out" | head -n 60
    ((total > 60)) && printf '... %d more lines cut; see the log\n' $((total - 60))
    rm -f "$log"
    return 0
}

# kind_of <command...>: the excerpt kind of a step.
kind_of() {
    case "$*" in
        *"cargo test"* | parallel_tests) echo test ;;
        *"cargo clippy"*) echo clippy ;;
        *"cargo fmt"*) echo fmt ;;
        *) echo other ;;
    esac
}

# parallel_tests: the "test" step. Builds the workspace's test binaries once (`cargo test --no-run`, which lists them
# in its JSON output), then runs them and the doc-tests at once, each with its own log under target/ci/test/. A
# binary's own test threads are as `cargo test` leaves them. Each log is then printed, in the order of the list and as
# one block, under a header line (`--- test binary: <label>; log: <path>`, which `excerpt` shows); a binary that
# fails gets a `--- FAILED (exit <n>)` line after its block. Fails when any binary or the doc-tests fail. A binary
# runs as cargo runs it: in its package's directory, with CARGO_MANIFEST_DIR set (the tests read no other CARGO_*
# variable at run time). The targets named in $serial_tests run after the others have ended: `service`'s OpenRC test
# starts a real supervise-daemon whose stand-in daemon exits at once, and when many processes start at the same
# moment the supervisor sometimes never reaps it and its stop hangs (120 s, then the test fails).
# Each test process runs in a process group of its own and in a temporary directory of the run (TMPDIR, removed at the
# end); when ci.sh ends during the step, stop_tests detaches the FUSE mounts under that directory and ends every group.
serial_tests=" service "
# stop_tests: ends every test process started and the processes it started (the groups of test_pids). Not reached:
# what left its group, as the OpenRC supervisor of a `service` test does (its stand-in daemon sleeps for 10 min).
stop_tests() {
    # The mounts first: a test killed while its own mount has a request in flight cannot end.
    unmount_test_tmp
    end_groups 5 "${test_pids[@]}"
    test_pids=()
    remove_test_tmp
}
# test_mounts [<file>]: the mounts under $test_tmp, the test binaries' temporary directory; only those, so that
# the mounts of another run's tests stay. Reads <file>, default /proc/self/mountinfo, which escapes a space, a tab
# and a backslash as \040, \011 and \134.
test_mounts() {
    local mnt
    while read -r _ _ _ _ mnt _; do
        mnt=${mnt//'\040'/ }
        mnt=${mnt//'\011'/$'\t'}
        mnt=${mnt//'\134'/"\\"}
        [[ $mnt == "$test_tmp"/* ]] && printf '%s\n' "$mnt"
    done <"${1:-/proc/self/mountinfo}"
    return 0
}
# unmount_test_tmp: detaches them.
unmount_test_tmp() {
    local mnt
    [[ -n $test_tmp ]] || return 0
    while IFS= read -r mnt; do
        fusermount3 -u -z -- "$mnt" 2>/dev/null
    done < <(test_mounts)
}
# remove_test_tmp: removes $test_tmp unless a mount is left under it (rm would walk into it).
remove_test_tmp() {
    [[ -n $test_tmp ]] || return 0
    unmount_test_tmp
    if [[ -n $(test_mounts) ]]; then
        echo "warning: a mount is left under $test_tmp" >&2
    else
        rm -rf --one-file-system "$test_tmp"
    fi
    test_tmp=
}
# end_tests: back to the traps and job control of before parallel_tests; every test has ended, so no pid is kept
# for on_exit (another process could have it by then).
end_tests() {
    set +m
    test_pids=()
    remove_test_tmp
    trap - INT TERM
}
parallel_tests() {
    local json list dir exe manifest kind name label i bad=0
    local -a labels=() test_logs=() late=()
    test_pids=()
    # The tests' temporary directory is one of ours, short for the daemons' socket paths.
    test_tmp=$(mktemp -d "${TMPDIR:-/tmp}/pdmount-ci-tmp.XXXXXX") || return 1
    test_tmp=$(realpath -- "$test_tmp") || return 1 # as mountinfo names it
    interruptible
    set -m
    # In the background, so that an interrupt need not wait for the compiler.
    # json-render-diagnostics: the compiler's messages go to stderr as in a plain `cargo test`
    json=$test_tmp/cargo.json
    cargo test --workspace --locked --no-run --message-format=json-render-diagnostics >"$json" </dev/null &
    test_pids=($!)
    if ! wait "${test_pids[0]}"; then
        end_tests
        return 1
    fi
    test_pids=()
    # one line per test binary: manifest path, target kind, target name, executable
    list=$(grep '"reason":"compiler-artifact"' "$json" | grep '"profile":{[^}]*"test":true' |
        grep -v '"executable":null' |
        sed -E 's/.*"manifest_path":"([^"]*)".*"target":\{"kind":\["([^"]*)".*"name":"([^"]*)".*"executable":"([^"]*)".*/\1\t\2\t\3\t\4/')
    rm -f "$json"
    if [[ -z $list ]]; then
        echo "no test binary found in cargo's output" >&2
        end_tests
        return 1
    fi
    rm -rf target/ci/test
    mkdir -p target/ci/test
    # start_test <label> <directory> <executable>: runs it in the background, its log named after the label
    start_test() {
        local file
        file=target/ci/test/$(slug "$1").log
        labels+=("$1")
        test_logs+=("$file")
        (cd "$2" && CARGO_MANIFEST_DIR=$2 TMPDIR=$test_tmp exec "$3") >"$file" 2>&1 </dev/null &
        test_pids+=($!)
    }
    # finish_tests <from>: waits for the tests from index <from> on and prints each one's log as a block
    finish_tests() {
        local i code
        for ((i = $1; i < ${#test_pids[@]}; i++)); do
            wait "${test_pids[i]}"
            code=$?
            printf -- '--- test binary: %s; log: %s\n' "${labels[i]}" "${test_logs[i]}"
            cat "${test_logs[i]}"
            if ((code)); then
                printf -- '--- FAILED (exit %d): %s; log: %s\n' "$code" "${labels[i]}" "${test_logs[i]}"
                bad=1
            fi
        done
    }
    while IFS=$'\t' read -r manifest kind name exe; do
        dir=${manifest%/Cargo.toml}
        label="${dir##*/} $kind $name"
        if [[ $serial_tests == *" $name "* ]]; then
            late+=("$label"$'\t'"$dir"$'\t'"$exe")
        else
            start_test "$label" "$dir" "$exe"
        fi
    done <<<"$list"
    labels+=("doc-tests")
    test_logs+=("target/ci/test/doc-tests.log")
    cargo test --workspace --locked --doc >target/ci/test/doc-tests.log 2>&1 </dev/null &
    test_pids+=($!)
    finish_tests 0
    i=${#test_pids[@]}
    for label in "${late[@]}"; do
        IFS=$'\t' read -r label dir exe <<<"$label"
        start_test "$label" "$dir" "$exe"
    done
    finish_tests "$i"
    end_tests
    return "$bad"
}

# run <name> <command...>: runs one step, records its result and goes on (or stops
# with --fail-fast). Streams the output with --verbose or CI, else logs it (see the header).
run() {
    local name=$1 start code log=""
    shift
    names+=("$name")
    start=$SECONDS
    if ((verbose)); then
        step "$name"
        "$@" 8>&- 9>&-
        code=$?
    else
        log=target/ci/$(printf '%02d' "${#names[@]}")-$(slug "$name").log
        "$@" >"$log" 2>&1 8>&- 9>&-
        code=$?
    fi
    seconds[$name]=$((SECONDS - start))
    if ((code == 0)); then
        result[$name]=PASS
    else
        result[$name]=FAIL
        ((verbose)) && echo "step '$name' failed (exit $code)" >&2
    fi
    if ((!verbose)); then
        printf '%-4s %5s s  %s\n' "${result[$name]}" "${seconds[$name]}" "$name"
        if ((code)); then
            printf 'step failed (exit %d); excerpt of the log:\n' "$code"
            excerpt "$(kind_of "$@")" "$log"
            printf 'log: %s\n' "$log"
        fi
    fi
    ((code && fail_fast)) && summary
    return 0
}

# run_after <needed step> <name> <command...>: like run, but skipped when the
# step it needs did not pass.
run_after() {
    local needed=$1 name=$2
    if [[ ${result[$needed]:-} != PASS ]]; then
        if ((verbose)); then
            step "$name"
            echo "skipped: '$needed' did not pass" >&2
        else
            printf '%-4s %5s s  %s (needs: %s)\n' SKIP 0 "$name" "$needed"
        fi
        names+=("$name")
        result[$name]=SKIP
        seconds[$name]=0
        ((fail_fast)) && summary
        return 0
    fi
    shift
    run "$@"
}

# One run per checkout (see the header); fd 8 stays open until the script exits, and so do the
# scenario roots' locks once taken (fd 9 for a SCENARIO_ROOT set by the caller, lock_fds the lanes').
mkdir -p target
exec 8>target/ci.lock
if ! flock -n 8; then
    echo "another scripts/ci.sh (or scripts/seed-target.sh) runs in this checkout (lock: $PWD/target/ci.lock);" \
        "wait for it to finish" >&2
    exit 1
fi

step "toolchain"
missing=()
for tool in cargo go clang protoc; do
    command -v "$tool" >/dev/null || missing+=("$tool")
done
if ((${#missing[@]})); then
    echo "missing build tools: ${missing[*]}" >&2
    exit 1
fi
cargo --version
if ((!verbose)); then
    rm -rf target/ci
fi
mkdir -p target/ci

# The release build, in the background from here until collect_release; it writes only
# target/release/. Its log is numbered when collected.
if ((quick == 0)); then
    set -m
    (
        start=$SECONDS
        cargo build --workspace --release --locked >target/ci/release-build.log 2>&1
        code=$?
        echo "$((SECONDS - start))" >target/ci/release-build.seconds
        exit "$code"
    ) </dev/null 8>&- 9>&- &
    release_pid=$!
    set +m
fi

run "format" cargo fmt --all -- --check
run "clippy" cargo clippy --workspace --all-targets --locked -- -D warnings
run "clippy, fake backend" cargo clippy -p pdmount --all-targets --features fake-backend --locked -- -D warnings
run "test" parallel_tests
if ((full)); then
    run "property tests, 10 000 cases" env PROPTEST_CASES=10000 cargo test -p pdmount-core --locked proptests
fi
# self_tests: lib.sh's safety checks, then the check and setup scripts (both run either way).
self_tests() {
    local code=0
    tests/scenarios/selftest-lib.sh || code=1
    tests/selftest-scripts.sh || code=1
    return "$code"
}
run "script self-tests" self_tests
run "module maps" scripts/check-module-maps.sh
run "decision index" scripts/decision-index.sh --check
run "design citations" scripts/design-cite.sh --check

# collect_release: waits for the release build and records it as a step, as `run` does.
collect_release() {
    local name="release build" code=0 log=target/ci/release-build.log
    wait "$release_pid" || code=$?
    release_pid=""
    names+=("$name")
    seconds[$name]=$(cat target/ci/release-build.seconds 2>/dev/null || echo 0)
    rm -f target/ci/release-build.seconds
    if ((code == 0)); then result[$name]=PASS; else result[$name]=FAIL; fi
    if ((verbose)); then
        step "$name"
        cat "$log"
        rm -f "$log"
        ((code)) && echo "step '$name' failed (exit $code)" >&2
    else
        mv "$log" "target/ci/$(printf '%02d' "${#names[@]}")-$(slug "$name").log"
        log="target/ci/$(printf '%02d' "${#names[@]}")-$(slug "$name").log"
        printf '%-4s %5s s  %s\n' "${result[$name]}" "${seconds[$name]}" "$name"
        if ((code)); then
            printf 'step failed (exit %d); excerpt of the log:\n' "$code"
            excerpt other "$log"
            printf 'log: %s\n' "$log"
        fi
    fi
    ((code && fail_fast)) && summary
    return 0
}

# Removing the runtime directory, as a reboot does, makes the next run's first mount create it.
clean_up() {
    # shellcheck source=tests/scenarios/lib.sh
    # The mountpoints are named: without one, `unmount` takes the profile's default, ~/ProtonDrive, and would
    # unmount a real drive mounted there. The profiles of the scenarios in a share's tree (TARGET=share) first,
    # while their sockets are there.
    (TARGET=share && source tests/scenarios/lib.sh &&
        { pd unmount "$MNT" >/dev/null 2>&1 || true; pd2 unmount "$MNT2" >/dev/null 2>&1 || true; })
    (source tests/scenarios/lib.sh && { pd unmount "$MNT" >/dev/null; pd2 unmount "$MNT2" >/dev/null 2>&1 || true; } &&
        rm -rf "$XDG_RUNTIME_DIR")
}

# group_env <group>: sets env_, run-all.sh's environment for a lane item's group.
group_env() {
    case $1 in
        lc) env_=(R_FILES=200 R_BIG_MIB=10 "MODES=live crash") ;;
        second) env_=(R_FILES=200 R_BIG_MIB=10 G3_COMMITS=30 MODES=second) ;;
        live) env_=(MODES=live) ;;
        share) env_=(TARGET=share R_FILES=200 R_BIG_MIB=10 MODES=live) ;;
        every) env_=("MODES=live remount crash fresh second") ;;
        share-every) env_=(TARGET=share "MODES=live remount crash fresh") ;;
        *) echo "unknown lane group: $1" >&2; return 1 ;;
    esac
}

# plan_lanes <n>: sets lane_names and lane_items, the scenario lanes of this run.
plan_lanes() {
    local n=$1 name secs items i best
    local -a load=()
    lane_names=() lane_items=()
    if ((full)); then
        lane_names=(full) lane_items=("$full_sequence")
        return
    fi
    if ((n == 1)); then
        lane_names=(all) lane_items=("$sequence")
        return
    fi
    for ((i = 0; i < n; i++)); do load[i]=0 lane_names[i]="" lane_items[i]=""; done
    while read -r name secs items; do
        best=0
        for ((i = 1; i < n; i++)); do ((load[i] < load[best])) && best=$i; done
        ((load[best] += secs))
        # Joined with `-`: the name is part of the root's path, and D-Bus refuses a `+` in a socket's path.
        if [[ $items == second:* ]]; then
            lane_names[best]=$name${lane_names[best]:+-}${lane_names[best]}
            lane_items[best]=$items${lane_items[best]:+ }${lane_items[best]}
        else
            lane_names[best]+=${lane_names[best]:+-}$name
            lane_items[best]+=${lane_items[best]:+ }$items
        fi
    done < <(printf '%s\n' "${lane_lists[@]}" | sort -s -k2,2nr)
}

# lane_say <line>: a lane's line, to its step's log and, with --verbose or CI, to the terminal (fd 3)
# under the lane's name.
lane_say() {
    printf '%s\n' "$1"
    ((verbose)) && printf '[%s] %s\n' "$lane_name" "$1" >&3
    return 0
}

# lane_call <log dir> <item> [<scenario>]: one run-all.sh call, or m6desktop or kill9; their lines, a
# failed run's with its log's path. Fails when a run failed.
lane_call() {
    local logs=$1 item=$2 scenario=${3:-} dir line mode start code=0
    if [[ $item == m6desktop || $item == kill9 ]]; then
        start=$SECONDS
        "tests/scenarios/$item.sh" >"$logs/$item.log" 2>&1 3>&- || code=1
        if ((code == 0)); then
            lane_say "$item: PASS ($((SECONDS - start)) s)"
        else
            lane_say "$item: FAIL ($((SECONDS - start)) s): $(grep -m1 '^FAIL' "$logs/$item.log" ||
                tail -n 1 "$logs/$item.log"); log: $logs/$item.log"
        fi
        return "$code"
    fi
    local -a env_
    group_env "${item%%:*}" || return 1
    dir=$logs
    [[ $item == share* ]] && dir=$logs/share
    env "${env_[@]}" LOG_DIR="$dir" tests/scenarios/run-all.sh ${scenario:+"$scenario"} >"$logs/.out" 2>&1 3>&- ||
        code=1
    while IFS= read -r line; do
        case $line in
            "logs: "* | *" runs failed") ;; # the lane names its logs once
            *"]: FAIL ("*)
                mode=${line#*\[}
                lane_say "$line; log: $dir/${line%% \[*}-${mode%%\]*}.log"
                ;;
            *) lane_say "$line" ;;
        esac
    done <"$logs/.out"
    rm -f "$logs/.out"
    return "$code"
}

# run_lane <name> <root> <item>...: a lane's items in order in its own root, then clean_up there. Every
# item runs (D098); with --fail-fast the lane stops at its first failure and, once the stop file is there,
# before its next run. Exit 0 when all passed, 1 when a run or the clean-up failed, 3 when stopped.
run_lane() {
    lane_name=$1
    export SCENARIO_ROOT=$2
    shift 2
    local logs=$scenario_logs/$lane_name item s code=0 stopped=0
    local -a calls
    mkdir -p "$logs"
    lane_say "root: $SCENARIO_ROOT; logs: $logs"
    for item in "$@"; do
        calls=("")
        if [[ $item == *:* && -n ${item#*:} ]]; then IFS=, read -ra calls <<<"${item#*:}"; fi
        for s in "${calls[@]}"; do
            if [[ -e $stop_file ]]; then
                stopped=1
                lane_say "stopped (--fail-fast): a scenario failed"
                break 2
            fi
            if ! lane_call "$logs" "$item" "$s"; then
                code=1
                if ((fail_fast)); then
                    : >"$stop_file"
                    break 2
                fi
            fi
        done
    done
    if clean_up >"$logs/clean-up.log" 2>&1 3>&-; then
        lane_say "clean-up: PASS"
    else
        lane_say "clean-up: FAIL; log: $logs/clean-up.log"
        code=1
    fi
    ((code)) && return 1
    ((stopped)) && return 3
    return 0
}

# lock_root <dir>: makes a scenario root private and locks its .lock on a new descriptor (lock_fd,
# added to lock_fds), or exits. The lock lives inside the root, made private first as lib.sh's
# private_root does: a lock file beside it would be a name in /dev/shm that another user could
# take first (V-13).
lock_root() {
    local dir=$1
    # shellcheck disable=SC2174
    mkdir -p -m 0700 "$dir"
    if [[ -L $dir || ! -O $dir ]]; then
        echo "refusing scenario root $dir: it is a symlink or belongs to another user" >&2
        exit 1
    fi
    chmod 0700 "$dir"
    exec {lock_fd}>"$dir/.lock"
    if ! flock -n "$lock_fd"; then
        echo "another scripts/ci.sh uses the scenario root $dir; wait for it or set SCENARIO_ROOT" >&2
        exit 1
    fi
    lock_fds+=("$lock_fd")
}

if ((quick == 0)); then
    run "fake-backend build" cargo build -p pdmount --features fake-backend --locked
    collect_release
    export BACKEND=fake PDMOUNT=$PWD/target/debug/pdmount
    plan_lanes "$lanes"
    if [[ ${result[fake-backend build]} != PASS ]]; then
        for name in "${lane_names[@]}"; do run_after "fake-backend build" "scenarios, lane $name" :; done
    else
        lock_fds=()
        if [[ -n ${SCENARIO_ROOT:-} ]]; then
            lock_root "$SCENARIO_ROOT"
            exec 9>&"$lock_fd"
            exec {lock_fd}>&-
            lock_fds=()
            lane_root() { echo "$SCENARIO_ROOT/lane-$1"; }
        else
            checkout=$(pwd -P | cksum | cut -d' ' -f1)
            if [[ -d /dev/shm && -w /dev/shm ]]; then
                base=/dev/shm/pdmount-ci-$checkout
            else
                base=${XDG_CACHE_HOME:-$HOME/.cache}/pdmount-ci-$checkout
            fi
            lane_root() { echo "$base-lane-$1"; }
        fi
        for name in "${lane_names[@]}"; do lock_root "$(lane_root "$name")"; done
        scenario_logs=target/ci/scenarios
        stop_file=$scenario_logs/.stop
        rm -rf "$scenario_logs"
        mkdir -p "$scenario_logs"
        step "scenarios in ${#lane_names[@]} lane(s): ${lane_names[*]}"
        echo "roots: $(lane_root '<name>'); logs: $scenario_logs/<name>/"
        declare -A lane_log=()
        lanes_start=$SECONDS
        interruptible
        set -m
        for i in "${!lane_names[@]}"; do
            name="scenarios, lane ${lane_names[i]}"
            names+=("$name")
            lane_log[$i]=target/ci/$(printf '%02d' "${#names[@]}")-$(slug "$name").log
            read -ra items <<<"${lane_items[i]}"
            (
                exec 8>&- 9>&-
                for fd in "${lock_fds[@]}"; do exec {fd}>&-; done
                run_lane "${lane_names[i]}" "$(lane_root "${lane_names[i]}")" "${items[@]}"
            ) 3>&1 >"${lane_log[$i]}" 2>&1 </dev/null &
            lane_of[$!]=$i
        done
        set +m
        while ((${#lane_of[@]})); do
            done_pid=""
            code=0
            wait -n -p done_pid "${!lane_of[@]}" || code=$?
            [[ -n $done_pid ]] || break
            i=${lane_of[$done_pid]}
            unset "lane_of[$done_pid]"
            name="scenarios, lane ${lane_names[i]}"
            seconds[$name]=$((SECONDS - lanes_start))
            case $code in
                0) result[$name]=PASS ;;
                3) result[$name]=STOP ;;
                *) result[$name]=FAIL ;;
            esac
            if ((verbose)); then
                printf '%s: %s (%s s)\n' "$name" "${result[$name]}" "${seconds[$name]}"
                ((code == 0)) || echo "step '$name' did not pass (exit $code)" >&2
            else
                printf '%-4s %5s s  %s\n' "${result[$name]}" "${seconds[$name]}" "$name"
                if [[ ${result[$name]} != PASS ]]; then
                    grep -E ': FAIL|^stopped' "${lane_log[$i]}"
                    printf 'log: %s\n' "${lane_log[$i]}"
                fi
            fi
        done
        trap - INT TERM
    fi
fi

summary
