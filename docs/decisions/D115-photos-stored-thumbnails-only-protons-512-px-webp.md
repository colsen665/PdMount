# D115 — Photos' stored thumbnails: only Proton's 512 px WebP, as PNG, never the 1920 px preview (amends D081); PdMount checks each against its revision's signed manifest (the SDK's `enumerate_thumbnails` checks nothing), a listing per photo on the session's gate, `normal`/`large`/`x-large` scaled down, GLib's URI escaping, files kept while their URI and mtime match, notes per session; every WebP frame's size read from its own header and checked before decoding
- **Status:** accepted; amended by D135 (the listing's first page only), by D152 and D153 (a batch asks for its URLs in its turn, then waits for the download slot without one)
- **Decided by:** user
- **Date:** 2026-11-13; consolidated 2026-11-17
- **Context:** D081 decided that Photos' thumbnails go to `~/.cache/thumbnails` as PNG for the file manager, at prefetch
  priority, after the manifest check, with `photos.thumbnail_cache` to turn it off, assuming "JPEG, about 512 px". The
  M5.9 probe (`docs/plans/m5.md`, "M5.9", Outcome) found Proton's thumbnails are WebP, 512 px (about 26 KB) and 1920 px
  (about 200 KB). Left open for M5.13b: what verifies a thumbnail, which sizes, the exact URI, how finished work is
  skipped, the pacing, and the bounds on untrusted bytes. The SDK's `enumerate_thumbnails` checks nothing but that a
  thumbnail decrypts, as the official SDKs do: the JS SDK passes no verification keys ("We ignore verification for
  thumbnails", `cs/client/js/src/internal/download/cryptoService.ts`), and the C# `BlockDownloader` computes the SHA-256
  that `DownloadThumbnailAsync` drops. What can be checked is what the block path checks: a revision's manifest
  signature covers the SHA-256 of each encrypted thumbnail, then of each block (`sdk/node/download.rs`,
  `build_revision_manifest`; `sdk/node/file/block_map.rs`, `verify_block_listing`). The M5.8 security review (V-5, from
  C2-1) found that the decoder's dimension check did not bound memory: for an extended WebP (`VP8X`) `dimensions()` are
  the canvas, but `image-webp` 0.2.4 decodes the inner `VP8 ` frame, and an `ANMF` frame's, at the size the frame's own
  header declares (up to 16383 × 16383, about 0.4 GB of planes) before comparing it with the canvas, and
  `set_memory_limit` covers only ICCP/EXIF/XMP.
- **Decision:**
  - **Source** (amends D081): only Proton's 512 px WebP (type 1), decoded, scaled down where a size needs it, written as
    PNG. The 1920 px preview is never fetched for the cache.
  - **Verification:** the revision's listing and its manifest signature, verified by PdMount with the keys a block read
    uses; the downloaded encrypted thumbnail's SHA-256 must be the listed digest before it is decrypted. Built from the
    SDK's public parts, without an SDK patch. [Since D135: one request per photo lists the revision's first page only;
    the manifest is verified when that page is the whole listing, and a larger revision's thumbnail is checked by
    decryption only.]
  - **Pacing:** background turns of the session's gate (D110, D027), one per photo's listing and one per batch of at most
    30 thumbnails; about two photos a second, the month opened last first. [Since D153: the batch's turn covers the
    request for the URLs only; a thumbnail whose URL expired before its download is tried again at the next open.]
  - **Sizes:** `normal` 128 px, `large` 256 px and `x-large` 512 px (thumbnail spec 0.9, which file managers ask for at
    large icon sizes); never scaled up; no `xx-large`.
  - **The PNG** carries the URI as GLib's `g_filename_to_uri` escapes it (what file managers hash), the capture time as
    mtime, and the revision, so that a photo replaced by a new revision with the same capture time gets a new thumbnail.
  - **Skipping:** a valid file of a size is kept, whoever wrote it; done and unusable photos are noted per session only.
  - **Untrusted bytes:** 1 MiB at most; PdMount walks the WebP's RIFF chunks and frame headers itself before decoding
    and refuses any frame over 1024 px a side, over the canvas, or more than 1024 × 1024 pixels in all, and any layout
    other than WebP's three; decoding under `catch_unwind`. Any failure leaves the photo to the file manager.
- **Alternatives:**
  - Also fetching the 1920 px preview for `xx-large`: sharper large icons, about 8 times the bytes.
  - The SDK's `enumerate_thumbnails`: no check beyond decryption, so the server could show any picture for a photo.
  - An SDK patch keeping the thumbnails' digests in the `BlockMap`, or verifying in `enumerate_thumbnails`: one listing
    for both reads and thumbnails, but a fork change and push, which needs the user; possible later.
  - The digest from the node's active revision (`ActiveRevisionDto.thumbnails`), which `get_nodes` already has: no
    request more, but no signature covers it without the block digests.
  - `normal` and `large` only: fewer files, but a file manager at large icon sizes would open the originals.
  - A stored note of what is done: no file reads after a remount, but it goes stale when the cache is cleaned; the files
    say it already.
- **Consequences:**
  - One listing request per photo, which the official clients do not make; paced, only for opened months, and once per
    photo as long as its thumbnails stay in the cache. A month of 300 photos takes about two and a half minutes.
  - A photo without a thumbnail costs one listing per session in which its month is opened.
  - Icon sizes above 512 px are left to the file manager, which scales up or reads the original.
  - Thumbnails of deleted photos stay until the file manager's or the user's clean-up, as with any thumbnailer.
  - The URIs follow the mountpoint's path: a file manager that reaches the mount through another path (a symlink it
    resolves) finds none and reads the originals.
  - Real-account checks: a photo's revision listing and its manifest through the Photos drive client; a revision signed
    by an address (its keys); the thumbnail-blocks response; that a file manager shows the thumbnails without opening the
    originals.
- **Refs:** docs/design/14-cli-socket-operations.md §14.5, App. B; docs/plans/m5.md M5.9 (Outcome, item 6), M5.10, M5.11–M5.13;
  docs/security/2026-11-15-review/verification.md (V-5), area2.md (C2-1); D027, D081, D110, D113, D135;
  `crates/pdmount-core/src/photos/thumbnails.rs`,
  `crates/pdmount-core/src/photos/thumbnails/frames.rs`, `crates/pdmount-backend/src/photos.rs`
  (`Photos::thumbnail_ref`, `Photos::locate_thumbnails`, `Photos::fetch_thumbnails`), `crates/pdmount-backend/src/proton.rs`
  (`verify_block_listing`, `FileOperations::get_secrets`; the listing was `get_revision_with_all_blocks`),
  `crates/pdmount-core/src/paths.rs` (`ProfilePaths::thumbnails_dir`); `sdk/node/file/mod.rs`
  (`enumerate_thumbnails`); freedesktop Thumbnail Managing Standard 0.9.
  - Merged from: D107 (user, 2026-11-13; its thumbnail rule, the polling and naming rules in D112), D115 (claude,
    2026-11-15, accepted by user 2026-11-15; amended by the M5.8 security review, V-5).
- **Specified in:** docs/design/14-cli-socket-operations.md §14.5.6 (order and pacing, verification, untrusted bytes, the PNGs, done work), §14.5.4
  (thumbnail hook), docs/design/15-testing-strategy.md §15.1.1 (fake thumbnails), App. B (`photos.thumbnail_cache`).
