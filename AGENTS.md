# AGENTS.md

Instructions for any agent working in this repository.

## What this is

PdMount is a Linux FUSE filesystem that mounts Proton Drive "My Files" read-write. It is written in Rust using fuser 0.18
and builds on the community SDK (`proton-drive-sdk` / `proton-sdk-rs2` 0.5) through a patched fork.

It exists because pdcli's mount breaks `rsync` and `git` (`docs/pdcli-evaluation.md`). Requirements: D001–D010.

## Status

Status, next action, open questions, handoff notes: **`TODO.md`**.

## Session start

1. Read `TODO.md`: its Next action and Handoff notes sections.
2. Read the index table in `docs/decisions.md`.
3. Read only the design sections the task needs (`scripts/doc-index.sh docs/design`).

A task agent with a brief reads `docs/agent-brief.md`, its task section and the task's `Read:` field instead.

## Document map

| File | Use it for |
|---|---|
| `TODO.md` | Status, next action, task checklist, open questions (Q*), handoff notes, known gaps |
| `docs/handoff-log.md` | Handoff history, newest first; M0–M6 task checklists. Not read at session start |
| `docs/decisions.md` | Decision log (D*): rules, index; entries in `docs/decisions/` |
| `docs/design/` | The specification by section; index `DESIGN.md` |
| `docs/user-guide.md` | The user guide (task-oriented; points to the design) |
| `docs/sdk-patches.md` | SDK fork patches P1–P28: targets, fixes, upstream tracking |
| `docs/sdk-parity.md` | Parity with the official SDK (M6.0.2, D099; follow-ups M7.0.1, M7.0.3, M7.0.9): findings, patches P20 onward |
| `docs/pdcli-evaluation.md` | Why the project is not a pdcli fork; what is reused from it |
| `docs/sdk-evaluation-narrrl.md` | The community SDK `narrrl/proton-sdk-rs` against rs2 and the fork (M6.0.5) |
| `docs/multi-task-runs.md` | A request for several plan tasks, run with agents: waves, briefs, integration, CI, review (D098) |
| `docs/orchestration.md` | Orchestration profile and the task specification (T1–T10) every new plan task meets (D143) |
| `docs/agent-brief.md` | What every task agent reads first: rules, CI, standing notes, finish and report (D147) |
| `docs/testing.md` | Test tools: commands and pitfalls |
| `docs/plans/m3.md` … `m7.md` | Milestone task specifications; status in `TODO.md` |
| `docs/plans/doc-structure.md`, `ci-speed.md` | Tasks DS.1–DS.12 (D147); CI.1–CI.4 |
| `docs/security/` | Threat model (D070) and security review reports (`<date>-review/`) |
| `docs/reports/` | Reports: request flow with diagrams (`m6.0.11-request-flow.md`, D135), waits of the `second` runs (`ci3-second-waits.md`) |

## Rules

- **Decisions:** entries with `accepted` / `user` are fixed; ask the user before changing one.
  Entries with `proposed` / `claude` are open for review.
- **A request for several tasks** ("Mn", "Mn until Mn.m", "Mn except Mn.m"): use the `orchestrate` skill; it loads
  `docs/orchestration.md` and `docs/multi-task-runs.md`. New plan tasks meet its task spec (T1–T10, D143).
- **Keeping documents in sync:** every design change updates `docs/design/`, a decision entry (new or superseding) and
  `TODO.md` in the same commit.
- **End of every session:** update `TODO.md`: the "Last updated" line (date, one sentence), the Next action (open items
  only), the checkboxes, a rewrite of Handoff notes' "Current state". Budget: `TODO.md` ≤ 20 KB, "Current state" ≤ 3 KB.
  Standing notes about tools, tests and the environment go to `docs/agent-brief.md`; history to the session's entry at the
  top of `docs/handoff-log.md`.
- **Single source of truth:** each fact lives in one place: specifications in `docs/design/`, reasons in `docs/decisions/`,
  status in `TODO.md`. This file and `README.md` only point to them.
- **Conventions (accepted):** CLI path last (D009); milestone exit criteria in docs/design/16-milestones.md, from the docs/design/15-testing-strategy.md §15.3 scenarios
  (D005); denied writes return EROFS (D019); secrets go to files only with `--allow-file-secrets` or
  `--force-file-secrets` (D029); permission checks in the daemon, not `default_permissions` (D031).
- **Secrets:** never print the contents of `~/.config/pdcli`, keyrings, tokens or session files.

## Source citations

Design docs cite `prefix/file:line` against local sources:

| Prefix | Path and version |
|---|---|
| `fuser/` | `~/.cargo/registry/src/index.crates.io-*/fuser-0.18.0/src/` |
| `sdk/` | `…/proton-drive-sdk-0.5.1/src/` |
| `rs2/` | `…/proton-sdk-rs2-0.5.1/src/` |
| `pdcli/` | `…/pdcli-0.4.0/src/` |
| `cs/` | `<official SDK checkout>/` at tag `cs/v0.38.0` = `27a92f8c` (contains `js/v0.25.0`; M7.0.9); upstream rewrote its history twice, old hashes in `docs/sdk-parity.md` |

`sdk/` and `rs2/` cite upstream's published crates, not the fork; patched behaviour is cited as its patch (Pn). Dated
records (`docs/security/*-review/`, `docs/plans/m3.md`, `docs/plans/m4.md`, `docs/pdcli-evaluation.md`,
`docs/handoff-log.md`) cite 0.4.0 and `cs/` at `js/v0.21.0` (`e6a661f5`, now `0ce43f7c`), and are not updated;
`docs/sdk-parity.md` cites `cs/` at the tag its header names.

Also used: `proton-crypto` 0.12.1. A cargo registry cleanup deletes these sources: restore them with a scratch crate under the
scratchpad directory that depends on the exact versions and `cargo fetch`. `cs/`: `git clone
https://github.com/ProtonDriveApps/sdk <dir> && git -C <dir> checkout cs/v0.38.0`.

## Git

- Remote: `origin` = `git@github.com:colsen665/PdMount.git`, branch `master`; authentication is in the repo-local git config, from "Local paths" (D089).
- **GitHub (D089, D097):** this repo and the fork only; Actions only here (`ci.yml`, `release.yml` generated by dist); no upstream PRs or issues until the user says the patches are stable.
- **The repository is public.** Never write the account name, the user's local username or home path, a path on this machine, SSH key names or paths, hardware details, tokens or personal data into it or its commits (D090); write `<test account>` and `<user>`. Ask the user about any reference to a file outside the repository. Push only with the user's agreement. A false positive of the publishing scan goes in `.betterleaks.toml` or `.betterleaksignore`, by pattern, never by private value.
- SDK fork: `https://github.com/colsen665/proton-sdk-rs2` (`docs/sdk-patches.md`, "Fork repository").
- Commit or push only when the user asks. Exception during M3 (D039) and M4 (D056): one commit per task once CI passes
  (next bullet), message `M3.n: <title>` / `M4.n: <title>`; never push.
- **Which CI (D084):** `scripts/ci.sh --quick` before a commit by default, plus any scenario the task adds or changes. The
  full run for tasks marked `[full]` in `TODO.md`, or any that touch the journal, engine, tree, staging, store, cache,
  events, FUSE layer, backend adapters, the daemon's start or stop, or the scenario harness. Nothing goes to `master` until
  a full run has passed on what is pushed.
- Author: the repository's local git config.
- Commit trailer: the `Co-Authored-By` line of the model that made the change.

## Release (D097)

Only GitHub Actions builds releases (`release.yml`), from a `v*` tag, though any version-like tag starts one (D097);
a GitHub ruleset lets only the maintainer create tags. Archive: `pdmount-x86_64-unknown-linux-gnu.tar.gz`. To release:

1. The milestone's commits are squashed into one and its decisions consolidated (D090, D129). That commit passes the
   full local CI (D084), with the workspace version `0.<milestone>.0` in `Cargo.toml` and `THIRD-PARTY-LICENSES.html`
   regenerated.
2. `dist plan` shows one app and one `.tar.gz`; a local `dist build` check (not published) if the dist config changed.
3. Tag that commit `v0.<milestone>.0` (`-rc.<n>` for a prerelease); push the commit and the tag only with the user's
   agreement. The push runs the publishing scan; the tag push starts the release build.
4. Check it: `sha256sum -c`, `gh attestation verify <archive> --repo colsen665/PdMount`, `--version`.

## Local paths

Machine-local paths stay out of the repository (D090): `KEY=value` lines in the gitignored `.pdmount-local.env` of the
main checkout, found from any worktree by `scripts/local-env.sh`. **Missing file or key: ask the user, write it there;
never copy a value into a tracked file or commit.**

| Key | Meaning |
|---|---|
| `PDMOUNT_SSH_KEY`, `PDMOUNT_FORK_SSH_KEY` | Push SSH keys: repo (`core.sshCommand`), fork |
| `PDMOUNT_FORK_CHECKOUT` | SDK fork's working copy (`<working copy>`) |
| `PDMOUNT_CS_SDK` | Official SDK checkout (`<official SDK checkout>`) |
| `FSX`, `PJDFSTEST` | For `tests/fsx.sh`, `tests/pjdfstest.sh` (`<tools dir>`) |
| `PDMOUNT_WRITE_SHARE` | Editor share for M5.14a's writes under `pdmount-test/` (D028 amended) |
| `PDMOUNT_TARGET_SEED` | Seed of new worktrees' `target/` (`scripts/seed-target.sh`, D147), or `none` |
| `PDMOUNT_TARGET_MAX_GB` | `target/` size above which a clean is offered (`docs/multi-task-runs.md` §8) |
| `PDMOUNT_CI_TMP` | Parent of the CI's `TMPDIR` (CI.4) |

## Environment (verified 2026-10-19)

Gentoo; `/home` on btrfs (FICLONE reflinks); no `user_allow_other` in `/etc/fuse.conf`, so no AutoUnmount (D020); stable Rust,
Go, clang, protoc, pkg-config, fusermount3, git, rsync; pjdfstest and fsx from source ("Local paths"). The agent
user (a sandbox user) has no session bus or display: no keyring (pass `--force-file-secrets`, D029), no browser.

## Commands

- `scripts/ci.sh [--quick] [--lanes <n>]`: local CI (fmt, clippy, tests, build, scenarios in lanes; full: 12 min);
  logs in `target/ci/`, `--verbose` streams. Which: Git, "Which CI"; more: `docs/agent-brief.md`, "CI".
- `cargo test --workspace` / `cargo test -p pdmount-backend fake`: tests only. Scenario scripts, `fake …` commands,
  benchmarks, probes, pjdfstest, fsx, `scripts/repro/*`: `docs/testing.md`, "Commands".
- `cargo run -p pdmount -- doctor | status | login [--browser|--no-browser] | logout`, with `--profile <name>` and, as the
  sandbox user, `--force-file-secrets` (D029).
- `pdmount mount [--foreground] [<mnt>] | unmount [--force] [<mnt>] | stats [--json] [--reset] | reset --keep-login | trash empty --yes`
  (D036). The daemon logs to `~/.local/state/pdmount/<profile>.log`.
- `pdmount service [install|uninstall] [--manager openrc|systemd]`: a user service for the profile (D094).
- `dist plan`: what a release would contain; also checks `release.yml` against `dist-workspace.toml`. `dist generate`
  rewrites `release.yml` after a config change (never edit it by hand). `dist build --artifacts=local --target
  x86_64-unknown-linux-gnu`: a local archive under `target/distrib/`, to check its contents; it embeds local build paths,
  so delete it afterwards. `cargo-dist` and `cargo-about` (`--features cli`): `cargo install --locked <tool>@<version>`,
  versions in `dist-workspace.toml` and `.github/workflows/ci.yml`.
- `cargo about generate --locked --workspace -c about.toml about.hbs -o THIRD-PARTY-LICENSES.html`: regenerates the licence
  file in the archive (`ci.yml` fails when it is stale). Run it after any `Cargo.lock` change.
- `scripts/build-doctor.sh [--no-network]`: build prerequisites, a package per failure.
- `scripts/doc-index.sh [--over KB] <file|dir>...`: headings, line ranges, sizes.
- `scripts/design-cite.sh [--rewrite] [<path>...]`, `scripts/decision-index.sh [--write]`: check or fix cites, the index.

Crates (docs/design/03-architecture.md §3.1, module maps in crate roots): `pdmount-core` (config, store, inode tree, cache, engine),
`pdmount-backend` (`Backend` trait, `fake`, `proton`), `pdmount-fuse` (fuser `Filesystem`), `pdmount` (CLI, daemon).

Never run `login` against the user's account without being asked; it creates a real session. Real-account tests (profile
`default`, account `<test account>`) may create, change and delete only under `My Files/pdmount-test/` (and `pdmount-test/` in
the editor test share, D028 amended); everything else, `pdmount-m1/` in particular, is read-only for agents (the trash may be
emptied when storage runs low, D036). Ask the user before any long-running real-account test (D030); details:
`docs/testing.md`, "Real account". `login` and `logout` write to the keyring or open a browser, which can open desktop
dialogs: tell the user first. For smoke tests, use a throwaway `--profile` and run `logout` afterwards.
