---
agentx:
  kind: rules
  scope: knowledge/core
  status: current
  created: 2026-11-04T19:30:18+01:00
  updated: 2026-11-18T03:10:00+01:00
  topics:
    - tinto_app
    - tinto_app_macros
    - contracts
  supersedes: []
  superseded_by: []
---
# core: rules

- `tinto_app` (the core; `tinto_core` before the service-crates epic) never depends on `nsh-core`,
  any NSH crate or any Tinto crate but `tinto_app_macros`, and must keep building with
  `cargo check -p tinto_app --target wasm32-unknown-unknown` (`crates/tinto/tests/crate_layout.rs`
  checks the dependencies).
- A service's contract (its `#[contract]` trait) and every data type it uses live in
  `tinto_app::services::<name>` and cross to TS (serde); generic or closure-taking calls are Rust
  helpers on `dyn Trait`. Its fake goes in `tinto_app::testing`. Options belong to the
  implementation's crate, not the core.
- Every member of a contract is a command, a published value (`#[state]`, `#[events]`) or a
  constant; nothing in the trait says which implementation is behind it.
- Nothing is pre-registered: `TintoAppBuilder::new()` is empty and no registration registers
  another service. A needed service is declared with `require`/`require_for` and fails the build
  with its hint.
- Each feature's tests go in their own group `crates/tinto_app/tests/<feature>.rs`.
