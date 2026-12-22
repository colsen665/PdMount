# D097 — Release archives with cargo-dist, built by GitHub Actions; a quick CI workflow on GitHub; a tag per milestone push (supersedes D089's "no Actions")
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12; amended 2026-11-18 by claude for M6.0.3 V-4 and V-15, a fix the user chose
- **Context:** The only way to install PdMount is `cargo install --path crates/pdmount`, which needs Go, clang, protoc and the
  Rust toolchain. The user asked for one command that makes a `.tar.gz` of the release build, using cargo-dist, and for CI on
  GitHub now that the repository is public. D089 kept hosted CI and Actions off.
- **Decision:**
  - **cargo-dist** (`dist`, version pinned in `dist-workspace.toml`) packages `pdmount` as
    `pdmount-x86_64-unknown-linux-gnu.tar.gz` with a SHA-256 file: the stripped binary, `LICENSE`, `README.md`,
    `docs/user-guide.md` and the third-party licence texts (`cargo-about`, pinned). No installer scripts. Only
    `x86_64-unknown-linux-gnu`, built on Ubuntu 22.04 (glibc ≥ 2.35).
  - **Releases are built only on GitHub:** dist's generated `release.yml` runs on a `v*` tag push and creates the GitHub
    Release. A local `dist build` is for checking the contents only, since it embeds local build paths, and is never published.
  - **A quick CI workflow** (`ci.yml`) runs `scripts/ci.sh --quick` on pushes and pull requests to `master`, and the full
    `scripts/ci.sh` on demand and weekly, on the fake backend only. Actions are pinned by commit, permissions are read-only
    except the release job's `contents: write`, no secrets beyond `GITHUB_TOKEN`, no `pull_request_target`, never the real
    account (D028, D030).
  - **Build attestations** (amended 2026-11-18, M6.0.3 V-4, V-15): `github-attestations = true` in `dist-workspace.toml`.
    The build job attests the archive and runs with `contents: read` (plus `attestations` and `id-token: write`), so
    build scripts and proc-macros never hold the write token; only dist's `plan`, `build-global-artifacts`, `host` and `announce` jobs keep
    `contents: write`. A Release is checked with `gh attestation verify` as well as `sha256sum -c`.
  - **Versions and tags:** the workspace version follows the milestone (M5 → 0.5.0); every milestone push to `master`
    (one commit per milestone, D090) gets the tag `v0.<milestone>.0` and so a Release.
  - The local full CI before every push stays (D084); the GitHub CI is in addition to it. Pushing still needs the user's
    agreement.
- **Alternatives:** An in-repository `cargo xtask dist` (nothing to install, no GitHub coupling; claude's recommendation):
  the user chose cargo-dist and GitHub releases. Building archives locally and uploading them by hand: leaks local paths and
  needs a manual step each time.
- **Consequences:** cargo-dist, cargo-about, the GitHub runner image and the pinned actions join the build-time supply chain
  (threat model, reviewed in M5.8). The binary needs `libdbus-1` and `fusermount3` at run time and glibc ≥ 2.35. The GitHub
  repository needs Actions enabled; `release.yml` asks for its write permission itself, so the default workflow
  permissions stay read-only (corrected 2026-11-19; the settings that limit the token are in the threat model). Work is planned as M5.15.
  Restated 2026-12-15, DS review: dist's `release.yml` starts a release for any tag matching `**[0-9]+.[0-9]+.[0-9]+*`,
  not only `v*`, so the GitHub ruleset that lets only the maintainer create tags covers that pattern (M6.0.3 V-5).
- **Refs:** docs/plans/m5.md M5.15; docs/design/15-testing-strategy.md §15.1, docs/design/16-milestones.md §16; D023, D070, D084, D089, D090.
