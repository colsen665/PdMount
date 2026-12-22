# PdMount — Design

| | |
|---|---|
| Status | Draft 1, design phase. Current status and next steps: [TODO.md](TODO.md) |
| Decisions | [docs/decisions.md](docs/decisions.md) (who decided what, and why) |
| Date | 2026-10-19 |
| Scope | Proton Drive "My Files", mounted read-write on Linux through FUSE |
| Language / libraries | Rust (edition 2024), fuser 0.18, proton-drive-sdk / proton-sdk-rs2 0.5 (patched fork on 0.5.1, M6.0.1; 0.4 before), tokio, rusqlite |

Source citations use these prefixes:

| Prefix | Location |
|---|---|
| `fuser/` | `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/fuser-0.18.0/src/` |
| `sdk/` | `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/proton-drive-sdk-0.5.1/src/` (upstream's crate, not the fork) |
| `rs2/` | `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/proton-sdk-rs2-0.5.1/src/` (upstream's crate, not the fork) |
| `pdcli/` | `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/pdcli-0.4.0/src/` |
| `cs/` | `<official SDK checkout>/` (official Proton Drive SDK, C# and JS, used as the behaviour reference; clone of `https://github.com/ProtonDriveApps/sdk` at tag `cs/v0.38.0` = `27a92f8c`, which contains `js/v0.25.0`; M7.0.9. Hashes before upstream's history rewrites of November and December 2026: `docs/sdk-parity.md`, "Follow-up to `js/v0.24.0`" and "Follow-up to `cs/v0.34.0`") |


The specification is one file per section under [docs/design/](docs/design/); headings keep their section numbers
(`## 6.3`, `### 6.3.1` in `06-read-path.md`), and `scripts/doc-index.sh docs/design` lists them with line ranges and
sizes.

| § | Section | File |
|---|---|---|
| §1 | Goals, non-goals, requirements | [docs/design/01-goals-requirements.md](docs/design/01-goals-requirements.md) |
| §2 | Background and findings | [docs/design/02-background-findings.md](docs/design/02-background-findings.md) |
| §3 | Architecture overview | [docs/design/03-architecture.md](docs/design/03-architecture.md) |
| §4 | Concurrency model | [docs/design/04-concurrency.md](docs/design/04-concurrency.md) |
| §5 | Low-latency design (RQ2) | [docs/design/05-low-latency.md](docs/design/05-low-latency.md) |
| §6 | Read path | [docs/design/06-read-path.md](docs/design/06-read-path.md) |
| §7 | Write path | [docs/design/07-write-path.md](docs/design/07-write-path.md) |
| §8 | Namespace operations | [docs/design/08-namespace-operations.md](docs/design/08-namespace-operations.md) |
| §9 | Sync engine | [docs/design/09-sync-engine.md](docs/design/09-sync-engine.md) |
| §10 | Multi-device and conflicts (RQ3) | [docs/design/10-multi-device-conflicts.md](docs/design/10-multi-device-conflicts.md) |
| §11 | Access control per path (RQ4) | [docs/design/11-access-control.md](docs/design/11-access-control.md) |
| §12 | Authentication and session | [docs/design/12-authentication-session.md](docs/design/12-authentication-session.md) |
| §13 | Storage | [docs/design/13-storage.md](docs/design/13-storage.md) |
| §14 | CLI, control socket, operations | [docs/design/14-cli-socket-operations.md](docs/design/14-cli-socket-operations.md) |
| §15 | Testing strategy | [docs/design/15-testing-strategy.md](docs/design/15-testing-strategy.md) |
| §16 | Milestones | [docs/design/16-milestones.md](docs/design/16-milestones.md) |
| §17 | Risks | [docs/design/17-risks.md](docs/design/17-risks.md) |
| App. A | Error mapping | [docs/design/appendix-a-error-mapping.md](docs/design/appendix-a-error-mapping.md) |
| App. B | Configuration reference | [docs/design/appendix-b-configuration.md](docs/design/appendix-b-configuration.md) |

Dated records cite this file's sections by number, as in "§6.3 of DESIGN.md"; this table resolves them.
