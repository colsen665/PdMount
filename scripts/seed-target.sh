#!/usr/bin/env bash
# Seeds a new worktree's target/ from another checkout's build by reflink
# (D147, docs/multi-task-runs.md §3), so the first build recompiles only what
# differs: the copy takes neither time nor space on btrfs.
#
# Usage: scripts/seed-target.sh [--release]
#   --release  copy the seed's release/ as well as debug/ (for a full CI run)
#
# The seed is PDMOUNT_TARGET_SEED, read through scripts/local-env.sh (the
# environment wins over .pdmount-local.env): a target/ directory on the same
# btrfs file system, or `none` to turn seeding off. This script never writes
# that file; when the key is missing it prints the question to ask and exits 3.
#
# Exit status: 0 seeded, or seeding off; 1 refused or failed (a failure after
# the copy has started removes the profiles this run put into target/, and
# nothing else: target/ and target/ci.lock stay, and count as empty); 2 usage;
# 3 PDMOUNT_TARGET_SEED not set.
#
# - The worktree's target/ must not exist or be empty; scripts/ci.sh's lock
#   file target/ci.lock and its log directory target/ci/ do not count, since
#   any ci.sh run leaves them, even one stopped at its toolchain check. The
#   script creates target/ and target/ci.lock if needed and holds that lock
#   from before the emptiness check until it exits: it refuses to start while
#   a ci.sh runs in this checkout, and a ci.sh started meanwhile is refused.
# - A profile directory that appears in target/ during the copy (a cargo run
#   by hand, which takes no ci.lock) is never written into or removed: the
#   copy is not moved there, and the script fails.
# - The seed is resolved (`readlink -f`) and a profile directory in it that is
#   a symlink is refused: `cp -r` would copy the link, and builds here would
#   write into the seed.
# - `cp --reflink=always`: a file system that cannot reflink stops the script;
#   there is never a full copy.
# - The copy holds a shared flock(2) on the seed's lock files: cargo (1.100)
#   takes .cargo-build-lock and .cargo-artifact-lock exclusively while it
#   builds (and .cargo-lock shared; older cargo, exclusively), so a running
#   build there is waited for, never copied half-written.
# - Freshness: cargo judges path packages by mtime. The copy keeps the seed's
#   timestamps and every tracked file of this worktree is then touched, so the
#   workspace crates rebuild from this worktree's sources while the registry
#   crates are reused. A path dependency outside the worktree (the SDK fork
#   through .cargo/config.toml) is reused only when it is the same path and
#   unchanged since the seed's build.
set -euo pipefail

usage() {
    sed -n '2,/^set -euo/{/^set -euo/d;s/^# \{0,1\}//;p}' "$0" >&2
    exit 2
}

profiles=(debug)
for arg in "$@"; do
    case $arg in
    --release) profiles+=(release) ;;
    *) usage ;;
    esac
done

fail() {
    echo "seed-target.sh: $*" >&2
    exit 1
}

root=$(CDPATH='' cd "$(dirname "$0")/.." && pwd -P)
# shellcheck source=scripts/local-env.sh
source "$root/scripts/local-env.sh"

seed=${PDMOUNT_TARGET_SEED:-}
if [[ -z $seed ]]; then
    echo "PDMOUNT_TARGET_SEED is not set in .pdmount-local.env. Ask the user: which target/ directory should" \
        "new worktrees be seeded from (an absolute path on the same btrfs filesystem), or 'none' to turn" \
        "seeding off?" >&2
    exit 3
fi
if [[ $seed == none ]]; then
    echo "seeding off"
    exit 0
fi

[[ $seed == /* ]] || fail "PDMOUNT_TARGET_SEED is not an absolute path"
seed=$(readlink -f -- "$seed") || fail "PDMOUNT_TARGET_SEED cannot be resolved"
for p in "${profiles[@]}"; do
    [[ ! -L $seed/$p ]] || fail "the seed's $p/ is a symlink; builds here would write into the seed"
    [[ -d $seed/$p ]] || fail "the seed has no $p/ (build it there first, or leave out --release)"
done

target=$root/target
if [[ -d $seed && -d $target && $(CDPATH='' cd "$seed" && pwd -P) == "$(CDPATH='' cd "$target" && pwd -P)" ]]; then
    fail "the seed is this worktree's own target/"
fi
# target/ci.lock, created if needed, is held from here until the script exits
# (the descriptor closes then), so no ci.sh starts between the emptiness check
# and the end of the copy.
[[ -e $target || -L $target ]] || mkdir -p -- "$target"
[[ -d $target && ! -L $target ]] || fail "target exists and is not a directory"
if [[ -L $target/ci.lock || (-e $target/ci.lock && ! -f $target/ci.lock) ]]; then
    fail "target/ci.lock is not a regular file"
fi
exec {ci_lock}>>"$target/ci.lock" || fail "cannot open target/ci.lock"
flock -n "$ci_lock" || fail "scripts/ci.sh runs in this checkout (target/ci.lock is held)"
other=$(find "$target" -mindepth 1 -maxdepth 1 ! \( -name ci.lock -type f \) ! \( -name ci -type d \) -print -quit)
[[ -z $other ]] || fail "target/ exists and is not empty; seeding is for a new worktree"

tmp=$target/.seeding.$$
done_ok=0
moved=()
# On any failure: the profiles this run moved into target/ go too (copied
# artifacts whose sources were not touched could pass for fresh); nothing else
# in target/ is touched. target/ and its ci.lock stay: removing a lock file
# another process may have opened would let two runs hold different ones.
cleanup() {
    local p
    rm -rf "$tmp" || echo "seed-target.sh: could not remove $tmp" >&2
    ((done_ok)) && return
    for p in "${moved[@]}"; do
        rm -rf "${target:?}/$p" || echo "seed-target.sh: could not remove target/$p" >&2
    done
    if ((${#moved[@]})); then
        echo "seed-target.sh: removed the copied profiles from target/: ${moved[*]}" >&2
    fi
}
trap cleanup EXIT
mkdir "$tmp"

# Shared locks on every cargo lock file of the profiles copied, held until the
# copy is done (the descriptors close when the script exits).
for p in "${profiles[@]}"; do
    for lock in .cargo-lock .cargo-build-lock .cargo-artifact-lock; do
        [[ -f $seed/$p/$lock ]] || continue
        exec {fd}<"$seed/$p/$lock"
        if ! flock -s -n "$fd"; then
            echo "seed-target.sh: waiting for a cargo build in the seed's $p/" >&2
            flock -s "$fd"
        fi
    done
done

no_reflink="no reflinks on this file system, or the seed is on another one; nothing was copied in full, and target/ holds no copy"
# One file first, so a file system without reflinks fails once, not per file.
probe=$(find "$seed/${profiles[0]}" -type f -size +0 -print -quit)
if [[ -n $probe ]]; then
    cp --reflink=always "$probe" "$tmp/.probe" || fail "$no_reflink"
    rm "$tmp/.probe"
fi
for p in "${profiles[@]}"; do
    cp -r --reflink=always --preserve=timestamps "$seed/$p" "$tmp/$p" ||
        fail "cp --reflink=always of $p/ failed: $no_reflink"
done
# A profile that appeared meanwhile is refused, and `mv -T` never moves the
# copy into a directory (it fails on a non-empty one that appears after the test).
for p in "${profiles[@]}"; do
    [[ ! -e $target/$p && ! -L $target/$p ]] ||
        fail "target/$p appeared during the copy (a cargo build not run by scripts/ci.sh?); it is left alone"
    mv -T -- "$tmp/$p" "$target/$p" || fail "moving the copied $p/ into target/ failed"
    moved+=("$p")
done

# This worktree's sources newer than every copied artifact (see the header).
git -C "$root" ls-files -z | (cd "$root" && xargs -0 -r touch -c --) ||
    fail "touching this worktree's tracked files failed"

done_ok=1
echo "target/ seeded: ${profiles[*]}"
