# D058 — Upload parallelism with P7: 4 files, 5 blocks over all of them; fork patch P18
- **Status:** accepted
- **Decided by:** claude
- **Date:** 2026-10-28
- **Context:** D033 keeps transfers slightly below the official SDKs. Uploads went one file at a time, since PdMount never
  set P7's `max_concurrent_file_transfers`, with the community SDK's fixed 6 blocks: equal to C#'s limit (6 files, 6
  blocks in total), not below it. `upload.concurrency` (4) prepared 4 jobs, but only one reached the network.
- **Decision:**
  - Fork patch P18 adds `ProtonDriveClient::with_block_transfer_parallelism(n)` (docs/sdk-patches.md).
  - Every drive client PdMount builds (`session::TransferLimits`: daemon, re-login, `status`, `trash`, the probe) gets
    `with_max_concurrent_file_transfers(upload.concurrency)` and `with_block_transfer_parallelism(5)`.
  - `upload.concurrency` must be 1–4; above 4 is a config error naming D033. The default stays 4.
- **Alternatives:**
  - Build the client with `from_components`: duplicates the SDK's construction of its API clients and cache.
  - 5 files: equal to JS's limit, not below it.
  - Keep one file at a time: small-file workloads (git, untar) wait on one round trip chain per file.
- **Consequences:** up to 4 uploads in flight, sharing 5 block transfers; the JS SDK's 40 MiB total of expected upload
  size has no counterpart yet. The client's download queue gets the same limits: block downloads now wait for one of 5
  SDK permits, the same number as PdMount's own `DOWNLOADS`. The real-account rate (Q7) is measured in M4.15.
- **Refs:** docs/design/06-read-path.md §6.4, App. B; docs/sdk-patches.md P7, P18; docs/plans/m4.md M4.7; D033. Accepted by user 2026-10-29.
