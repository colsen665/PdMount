# D099 — Before M6: rebase the SDK fork onto upstream 0.5.1, check PdMount and the fork against the newest official SDK, and a Fable security review (M6.0.1–M6.0.4)
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-11-12
- **Context:** The fork's patches P1–P18 sit on `base/0.4.0`. Upstream has released 0.5.0 and 0.5.1, and its maintainer
  suggests updating. docs/design/16-milestones.md §16 had the fork rebase in M7. The official SDK reference (`cs/`) is pinned at `js/v0.21.0`,
  and newer tags exist. M6 builds on the notification path and M5.9–M5.14 on the SDK's share, device and photo APIs, so an
  outdated base or a behaviour that drifted from the official client would cost more later.
- **Decision:** Four tasks run before M6.1 (`docs/plans/m6.md`):
  - **M6.0.1:** rebase onto upstream `v0.5.1`. Each patch is dropped when upstream merged or superseded it, otherwise
    rebased as its own branch. The new base is tagged `base/0.5.1`, and a new integration branch `pdmount-0.5` is built.
    PdMount's pin moves after the full CI and, with the user's consent, a short real-account check. The fork's push needs
    the user's agreement.
  - **M6.0.2:** a read-only parity report, `docs/sdk-parity.md`. It compares PdMount and the fork, area by area, with the
    newest official SDK tag, including the operational rules of `cs/README.md`.
  - **M6.0.3:** a security review (added by the user the same day): Opus orchestrates, the reviewers and the verifier run
    on Fable, as in M4.0.1. It covers M5 so far, the release pipeline and the rebased fork.
  - **M6.0.4:** fixes of every High and Critical finding of M6.0.3, and of the parity findings the user picks.
- **Alternatives:** Keep the rebase in M7, with the risk that M6 and the further roots are built on 0.4.0 APIs that upstream
  has since changed. Only rebase, without the parity check: it would not catch behaviour that the official client changed.
- **Consequences:** M6.1 depends on M6.0.4. docs/design/16-milestones.md §16's M7 row keeps the upstream PRs, the crypto migration and later
  rebases. Old `pin/*` tags and `base/0.4.0` stay, so older PdMount commits still build.
- **Refs:** docs/plans/m6.md M6.0.1–M6.0.3; docs/sdk-patches.md; docs/design/16-milestones.md §16; D002, D030, D089.
