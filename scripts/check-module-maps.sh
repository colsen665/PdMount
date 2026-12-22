#!/usr/bin/env bash
# Checks that every module a file declares is named in that file's module map (D147): for each
# `mod <name>;` in a `.rs` file under `crates/*/src` (any visibility, with or without an attribute
# such as `#[cfg(test)]` before it; inline `mod <name> { ... }` blocks are skipped), the file's `//!`
# lines must contain `<name>` in backticks.
#
# Usage: scripts/check-module-maps.sh
# Prints `<file>: mod <name> not in the module map` for each module missing and exits 1 if there is
# one; exits 0 silently otherwise. Run by scripts/ci.sh in quick and full mode.
set -euo pipefail

cd "$(dirname "$0")/.."

missing=0
while IFS= read -r -d '' file; do
    docs=$(grep -E '^[[:space:]]*//!' "$file" || true)
    while IFS= read -r name; do
        if ! grep -qF -- "\`$name\`" <<<"$docs"; then
            echo "$file: mod $name not in the module map"
            missing=1
        fi
    done < <(sed -nE 's/^[[:space:]]*(#\[[^]]*\][[:space:]]*)*(pub(\([^)]*\))?[[:space:]]+)?mod[[:space:]]+(r#)?([A-Za-z_][A-Za-z0-9_]*)[[:space:]]*;.*/\5/p' "$file")
done < <(find crates/*/src -name '*.rs' -print0 | sort -z)

exit "$missing"
