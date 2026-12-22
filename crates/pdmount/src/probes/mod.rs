//! Probes of the real account (test builds; `#[ignore]`d, run by hand with
//! `cargo test -p pdmount <name> -- --ignored --nocapture`, docs/testing.md).
//!
//! # Module map
//!
//! - `q1_q6`: the Q1/Q6 probe (M3.1): the revision and name-hash
//!   preconditions and draft ownership.
//! - `parity`: the M6.0.4 checks of the parity patches.
//! - `roots`: the M5.9 probe of the further roots: invitations, shares,
//!   devices, Photos and their event streams.

mod parity;
mod q1_q6;
mod roots;
