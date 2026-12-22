# shellcheck shell=bash
# Helpers for the access-rule scenarios A1-A6 (docs/design/11-access-control.md §11, docs/design/15-testing-strategy.md §15.3).
# Rules are local state: `reset --keep-login` removes them, so in fresh mode
# the scenarios check only what reached the backend. Device B of the `second`
# mode never had the rules, so it is checked like a fresh mount.

# `pdmount access` reaches My Files only (D110): in a share's tree the role
# is the write gate (x16).
if [[ ${TARGET:-my-files} == share ]]; then
    echo "$(basename "$0" .sh): access rules reach My Files only (D110); skipped for TARGET=share"
    exit 0
fi

# Runs a command that must fail with "Read-only file system" (EROFS, D019).
expect_erofs() { # <what> <command...>
    local what=$1 err
    shift
    if err=$("$@" 2>&1); then fail "$what succeeded in a read-only subtree"; fi
    grep -qi 'read-only file system' <<<"$err" || fail "$what failed differently: $err"
    echo "$what: Read-only file system"
}

expect_ok() { # <what> <command...>
    local what=$1 err
    shift
    err=$("$@" 2>&1) || fail "$what failed: $err"
}

rules_kept() { [[ $VERIFY_MODE != fresh && $VERIFY_MODE != second ]]; }
