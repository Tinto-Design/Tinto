---
agentx:
  kind: decision
  scope: decisions/governance/memory
  status: current
  created: 2026-11-04T19:30:18+01:00
  updated: 2026-11-18T03:10:00+01:00
  topics:
    - taxonomy
    - agentx
  supersedes: []
  superseded_by: []
---
# Decision: Tinto's memory taxonomy

**Date:** 2026-11-04. **Status:** current. The domains kept their names when the epic
`service-crates` split the crates (see [Crates since 2026-11-17](#crates-since-2026-11-17)).

## Context

Tinto had no AgentX memory. The repository is a Cargo workspace of six crates sharing one version
(`AGENTS.md`, `docs/architecture.md`), with docs per feature in `docs/`, a CLI with its own
decision record (`docs/cli/decisions.md`), and release automation (release-plz, cargo-dist). It is a
child project of the Tinto root (`..`), which is not a repository and whose `AGENTS.md` covers what
spans the code (`Tinto/`) and the design side (`Tinto.Design/`, with its own AgentX memory).

## Decision

Domains follow the crates and the repository's own cross-cutting rules:

- `core` (`tinto_core`, with `tinto_app_macros`), subdomains `di` and `configuration`: the two
  documented halves of the core (`docs/dependency-injection.md`, `docs/startup.md`,
  `docs/configuration.md`).
- `runtime` (`tinto_runtime`): the app services, one doc each under `docs/services/`. No
  subdomains yet; a service gets one when it gathers memory of its own.
- `app` (`tinto_app`, with the umbrella `tinto`): the only NSH-facing layer.
- `cli` (`tinto_cli`): its standing decisions stay in `docs/cli/decisions.md`; memory here only
  adds what those docs do not hold.
- `dependencies`: the git-tag-only rule and the NSH fork pin cut across every crate and the CLI.
- `releasing`: release-plz, cargo-dist, CI and the 0.x policy.
- `governance`, subdomain `memory`: the relationship to the Tinto root and the rules of this tree.

## Excluded

- UI components and theme: Tinto has none in code yet (`../AGENTS.md`).
- Design tokens and Figma: owned by `Tinto.Design/` and the root's `tinto-figma` skill.
- NSH internals: `.references/nsh-main/` is a read-only copy; NSH knowledge enters only as what
  Tinto depends on (`dependencies`).
- Tinto.Old, Tinto.CLI and other archived projects: reference only, never dependencies.

## Alternatives rejected

- One domain per service in `runtime`: twelve near-empty folders; `docs/services/*.md` already
  routes by service.
- Folding `dependencies` and `releasing` into `governance`: they are build and delivery systems
  with their own files and tests, not agent process.
- Sharing Tinto.Design's memory tree: the root keeps the two projects separate, each with its own
  rules and life.

## Crates since 2026-11-17

The epic `service-crates` renamed and split the crates; the domains follow them under the same
names ([crate structure decision](../../runtime/service-crates/2026-11-16-runtime-service-crates-crate-structure.md)):
`core` covers `tinto_app` (the old `tinto_core`) and `tinto_app_macros`, `runtime` the service
crates `tinto_services_*` (`tinto_runtime` is gone), and `app` the NSH host `tinto_app_nsh` (the old
`tinto_app`) and the umbrella `tinto`. Renaming the domains would break every backlink for no
retrieval gain; a service gets a `runtime` subdomain when it gathers memory of its own.
