# D054 — A listing request is answered by a listing that started after it
- **Status:** accepted
- **Decided by:** user
- **Date:** 2026-10-26
- **Context:** Concurrent listings of a folder share one request (`SingleFlight`, §6.4). Joining a listing that is
  already in flight returns data fetched before the call. D046 worked around this for `yield_to_remote` alone, with up
  to three listings. The pre-M4 review (B2) found the same problem in the event stream: `apply_events` can join a
  listing started before the event, apply it, and store the cursor past the event, so the change stays invisible until
  the folder is listed again. `revalidate`, `keep_remote`, the relist after a freed clash name, the merged-folder relist
  and the relist in `resolve_vanished` all need a listing that started after they asked, too.
- **Decision:**
  - Each listing takes a number when it starts (`listing_epoch`, an engine counter). `Engine::list(dir)` notes the
    counter before it joins. If the listing it joined started earlier, it waits for that listing and lists again. At most
    two rounds: the second listing has started after the call.
  - `ensure_listed` keeps joining any listing (it only needs the folder listed once). It is the only caller that does.
  - `yield_to_remote` lists once.
  - Unchanged: concurrent fresh requests still share one listing; a request costs one extra listing only when it joined
    one that started before it.
- **Alternatives:**
  - A fresh/any flag per caller: every caller has to choose, and all but one choose fresh.
  - A generation argument: callers would have to know which generation they need.
  - No sharing for event and refresh listings: each event page of a busy folder would list it again even when a fresh
    listing is already running (D027 pacing, 429 risk).
- **Consequences:**
  - An event for a folder whose listing is in flight costs one more listing of that folder (the joined one, then its
    own).
  - The cursor moves past an event only after a listing that started after the event was applied.
  - Supersedes D046's second bullet and its rejected alternative about a generation.
- **Refs:** docs/design/09-sync-engine.md §9.3; `crates/pdmount-core/src/{engine,events,journal,singleflight}.rs`; D046;
  `target/pre-m4-review/report.md` B2.
