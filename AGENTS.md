# Tinto contributor guidance

Tinto is an app framework for [Native Shell (NSH)](https://github.com/dXnSix/nsh) apps. It replaces
the GPUI and gpux stack of the previous Tinto, now `Tinto.Old` (`../_archive/Tinto.Old`), which is not
a dependency. The workspace has twenty crates sharing one version (`tinto`, `tinto_app`,
`tinto_app_nsh`, the thirteen `tinto_services_<name>`, `tinto_components`, `tinto_devtools_protocol`,
`tinto_app_macros` and `tinto-cli`), and the gallery app's crate:

- `crates/tinto_app`: the pure-Rust core: dependency injection (singleton, scoped and transient
  services, scopes, async startup, required services and declared dependencies checked before
  anything is made), configuration sources, .NET's options model, the `TintoAppBuilder`, every
  service's contract (`tinto_app::services::<name>`, a `#[contract]` trait with its data types) and
  a fake of each (`tinto_app::testing`). It has no NSH dependency, depends on no Tinto crate but
  `tinto_app_macros`, and must keep building for `wasm32-unknown-unknown`; an app's own crate of
  NSH-free services depends on it alone.
- `crates/tinto_services_<name>`: Tinto's implementation of one service each (platform,
  suspension, assets, fonts, storage, navigation, i18n, operations, history, selection, input map,
  application configuration, theme) on the core's contract `tinto_app::services::<name>`, with its NSH
  side, TS class, set (`register`) and builder extension (`add_<name>`, which replaces any
  implementation registered before and declares, with `require_for`, the services it resolves). A
  service crate depends on `tinto_app`, `tinto_app_nsh` and `nsh-core`, never on another service
  crate. `docs/services.md` describes each service and how it is registered and replaced.
- `crates/tinto_app_nsh`: the NSH host: the app's start on each engine surface (a Rust root's
  `TintoAppBuilder::new()….start()`), which requires the platform, suspension, asset and font
  services and registers none, a root provider per surface, a scope per screen, view models
  activated with their screen, `add_app_settings`, the dev tools' agent, and the TS side (the `ts`
  module, its classes beside what they wrap: TS's `TintoAppBuilder` with a camelCase twin of every
  builder method, its `ServiceProvider`, services written in TS in the one container, contracts
  with `ContractState` and `ContractEvents`). It depends on no service crate.
- `crates/tinto_components`: Tinto's component library, the Tinto design system in code: Tinto's
  roles, declared in `roles.json` (typed handles in `src/theme/`: `theme::roles`, read with
  `theme::value`, and the role groups), Tinto's default theme, `theme.json`, which maps them (an
  NSH theme document exported from Tinto.Design's DTCG files and role map by Tinto.Dtcg, run by the
  `tinto-components` skill's `theme_export.py`, and never edited by hand; its modifiers
  `colorMode`, `accent`, `density`, `os` are picked by the app or the theme service), and the
  components, which read roles only, each the
  Figma component of its name on its nsh-base component (`Button`), written in Rust and exported
  to TSX as the library's own UI set `tinto/components` (`tinto_components::set()`), which every
  app's set serves (`#[tinto::native_module]` does; a hand-written `#[native_module]` calls
  `registry.serve(tinto::components::set())`), each with its meta file beside it
  (`button.meta.tsx`, typed with the set's `ComponentMeta<C>`). It depends on `nsh-core` and
  `nsh-base`, not on the other Tinto crates. The `tinto-components` skill
  (`../Tinto.Root/.claude/skills/tinto-components/`) is its guide: how each component is used and
  how one is built.
- `crates/tinto_app_macros`: the `#[derive(AppService)]` proc macro, re-exported by both layers,
  `#[app_extension]` (a Rust builder extension exported to TS) and `#[contract]` (a Rust trait TS
  implements), re-exported by `tinto_app_nsh` and `tinto`, `contract_nsh!` (the TS side of a
  contract written in an NSH-free crate), re-exported by `tinto_app_nsh`, and `#[native_module]`,
  used as `#[tinto::native_module]`.
- `crates/tinto_devtools_protocol`: the agent protocol of the dev tools (`docs/devtools.md`): the
  JSON-RPC 2.0 messages between an app's dev-build agent in `tinto_app_nsh` and a tool's hub, with its
  golden messages embedded. It depends on serde and serde_json alone (no Tinto or NSH crate, no
  sockets, threads or clocks), builds for `wasm32-unknown-unknown`, and names nothing of a product built on Tinto.
- `crates/tinto`: the umbrella apps depend on: it re-exports `tinto_app`, the service crates (one
  optional feature each),
  `tinto_app_nsh`, `tinto_components` (`tinto::components`), `tinto_devtools_protocol`, `dxn_i18n` and
  `dxn_intl`, with a prelude, and `#[tinto::native_module("spec")]` (from `tinto_app_macros`), the
  attribute of a TSX app's UI set (every Tinto TS class, serving Tinto's components as
  `tinto/components`, then the function's body).
- `examples/gallery`: the Tinto gallery, a mixed NSH app (TSX screens with hot reload, its crate
  `tinto-gallery` in `native/`) showing every component's Figma properties, variants, sizes and
  examples in code. Its crate is a workspace member and is never released.
- `crates/tinto_cli`: `tinto`, the command-line tool (package `tinto-cli`, library `tinto_cli`, binary
  `tinto`): machine setup, doctor, WSL and Lima guests, self update, `tinto new` for Tinto apps, and
  every NSH app run through the nsh it pins. It moved here from `Tinto-Design/Tinto.CLI`; see
  [The CLI](#the-cli) below and `docs/cli/`.

## The Tinto root

This repository is a child project of the Tinto root, its parent folder `..`
(`D:\Work\projects\Tinto`), which is not a repository. The root's `AGENTS.md` covers what spans its
projects: the code here, the design side in `../Tinto.Design/` (its own project, with its own AgentX
memory), the shared documentation repository in `../Tinto.Docs/`, the Tinto skills shared by both in
`../.claude/skills/`, and the reference-only projects in `../_archive/`. Read it for work that
crosses into design or another project; inside this repository, this file governs. Nothing here
depends on the root or a sibling by path.

## Documentation (`Tinto.Docs`)

Public framework and engineering documentation lives in the sibling repository `../Tinto.Docs/Tinto/`
(`getting-started/`, `concepts/`, `guides/`, `reference/`), alongside in-repo `docs/`.

Whenever you add a new feature, component, service, or CLI capability — or change public APIs,
`ComponentMeta`, theme roles, asset contracts, or architectural conventions — **review the current
docs in `../Tinto.Docs/Tinto/`** (and `docs/` here) and update or add documentation as part of the
work:

- **Avoid stale or missing documentation:** Update every affected page immediately when behavior or
  APIs change, remove or rewrite outdated statements, and add new docs whenever new capabilities are
  introduced.
- **Keep indexes and links current:** Update `../Tinto.Docs/Tinto/README.md` (and `../Tinto.Docs/README.md`
  when top-level structure changes) whenever pages are added, moved, or renamed, and verify relative
  links remain valid.
- If a change affects Tinto Studio users or Studio tooling (for example `ComponentMeta`, `Slot`,
  `AutoLayout`, `BlockEditor`, or assets), review `../Tinto.Docs/Tinto.Studio/` as well (`user-guide/`
  for designer-facing impact, `engineering/` for technical details).

## Dependencies

- `dxn_reactive` comes from [dXn.Reactive](https://github.com/dXnSix/dXn.Reactive), `dxn_i18n` and
  `dxn_intl` from [dXn.I18n](https://github.com/dXnSix/dXn.I18n) and
  [dXn.Intl](https://github.com/dXnSix/dXn.Intl), each by release tag.
- NSH comes from the fork `github.com/dXnSix/nsh` through `[patch.crates-io]`, pinned to one of
  its integration tags `nshx-*` (the newest Tinto needs); a consumer's own patch decides which NSH
  it builds with.
- Git tags only: never path, branch or commit dependencies.
- What Tinto needs from NSH goes into the fork first, on its own rules (the README of its
  `private/fork-docs` branch): never a push to upstream (`longbridge/nsh`), never a `v*` tag there.
- GPUI, gpux and Tinto.Old's crates (its `tinto`, `tinto_collab`, …) must not appear
  in the dependency tree; this workspace's `tinto` is a new crate of the same name, not a
  dependency on it.

## Validation

The toolchain is `rust-toolchain.toml`'s (Rust 1.99.0 with the wasm32 target). Run before
committing:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo clippy -p tinto --all-features --all-targets -- -D warnings
cargo test -p tinto --all-features
cargo check -p tinto_app -p tinto_devtools_protocol --target wasm32-unknown-unknown
```

CI (`.github/workflows/ci.yml`) runs the same on every pull request and, for `main`, every three
hours when `main` moved (never on each push), and formats, lints and tests `tinto-cli` on Linux,
macOS and Windows too. Run the list above before pushing to `main`: no CI runs on the push itself.

Test only what you changed: run the touched crate's focused tests while iterating, and the full
list above once before committing. `tinto_components`' theme is generated: after a change to
Tinto.Design's DTCG files or role map, or to `roles.json`, `python
.claude/skills/tinto-components/scripts/theme_export.py write` from Tinto.Root, then `check` must
pass before committing. Each feature has its own
integration-test group in `crates/<crate>/tests/<feature>.rs` (`di_provider`, `di_startup`,
`nsh_layer`, …); select one with `cargo test -p <crate> --test <feature>`. `tinto_components`' meta
file groups (`meta_files`, `meta_types`, `meta_sections`, `meta_private`, `meta_size`, `meta_tags`,
`meta_services`) run their TypeScript cases with `-- --include-ignored`; `meta_content` reads what the
three files say (their sections, descriptions and every state name of `tests/fixtures/meta-states.json`)
and runs as it is. A new feature or
behavior change gets a new group. The umbrella's groups that need service features beyond the defaults
(`service_replacement`, `ts_service_contracts`, `history_over_operations`) declare
`required-features` and run with `cargo test -p tinto --all-features --test <group>`;
`cargo test --workspace` skips them, so CI runs `cargo test -p tinto --all-features` (and lints
it), and `crates/tinto_cli/tests/ci_workflow.rs` fails for a feature-gated group CI never runs.
`crates/tinto/tests/crate_layout.rs` checks the crates, their folders and the dependency rules
above.

Focused runs resolve features for the whole workspace, as `cargo test --workspace` does:
`RUSTC_BOOTSTRAP=1 cargo wtest -p <crate> --test <feature>`, and `cargo wclippy` and `cargo wcheck`
the same way (`.cargo/config.toml`). Plain `cargo test -p` builds NSH in another feature set for
almost every crate, so moving between crates rebuilds NSH and everything above it. Set
`RUSTC_BOOTSTRAP=1` on that one command only (PowerShell: `$env:RUSTC_BOOTSTRAP=1; cargo wtest …;
$env:RUSTC_BOOTSTRAP=$null`), never in a shell profile: inside Tinto, `.cargo/config.toml` gives
rustc and build scripts `-1`, so the compiler stays stable 1.99, but another repository would
compile with nightly features. An AgentX check runs the alias as its `argv` with
`"environment": {"RUSTC_BOOTSTRAP": "1"}`. The list above stays plain `cargo`, as CI runs it, and
so does the wasm32 check, which must not pick up the workspace's std features. Dev and test builds
keep line tables only (`[profile.dev]`), and Windows links with `rust-lld`.

Raw diagnostic output goes to the ignored `artifacts-temp/`, never into commits.

## The CLI

`crates/tinto_cli` keeps the rules of Tinto.CLI, where it was built; its design is
[docs/cli/architecture/tinto-nsh-proposal.md](docs/cli/architecture/tinto-nsh-proposal.md), and
[docs/cli/decisions.md](docs/cli/decisions.md) holds the decisions that still stand, with what changed
when it moved here.

- **Layout.** One package: a library `tinto_cli` (`src/lib.rs`) and a thin binary `tinto`
  (`src/main.rs`). Modules follow the CLI: `cli`, `host`, `project`, `setup` (with `doctor` and the
  WSL and Lima guests), `nsh` (the pin, the store, installing and running nsh), `app`, `new`,
  `serve`, `fmt`, `update`. Add a crate only when a second consumer needs a module.
- **Lints.** It keeps its own (it needs `unsafe` for Win32 and `libc`, and its tests use `expect`),
  not the workspace's.
- **No Tinto or NSH crate.** `tinto-cli` runs the `nsh` CLI the project pins and links no Tinto,
  NSH, gpux or GPUI crate (`tests/library_guard.rs`, over `cargo tree -p tinto-cli`); `tinto new`
  names Tinto only in the files it writes into an app. Its dependencies follow the repository's
  rule above (`tests/dependency_sources.rs`).
- **No build-time project.** Nothing decides which project to work on from where `tinto` was
  compiled: no `env!("CARGO_MANIFEST_DIR")` outside tests. Pins come from the project
  (`Cargo.lock`, `rust-toolchain.toml`, `[workspace.metadata.tinto]`, an app's `tinto.toml`);
  built-in defaults live in one table in `project::pins`, whose nsh is Tinto's own
  `[patch.crates-io]` tag (`tests/nsh_pin_tinto.rs`): move both together.
- **One runner.** Every external program runs through `host::Runner`. `tinto` never reads, stores or
  forwards a password or token, never relaunches itself elevated, and accepts licenses only with
  `--yes`.
- **Never the `nsh` on `PATH`.** `tinto` runs the build of the project's pin from its store
  (`$TINTO_HOME/nsh`, else `~/.tinto/nsh`), in the directory it read the pin in, without `CARGO` in
  the environment.
- **Tests.** Its feature groups are `crates/tinto_cli/tests/<feature>.rs`, with fixture projects in
  `tests/fixtures/<name>/`, each carrying its own empty `[workspace]` table. The README and
  `docs/cli/projects.md` are checked against the CLI (`readme_*`): a new command, flag or default
  is documented in the same change. Real proofs, which download or build NSH and run apps, are
  the `#[ignore]`d `proof_*` groups, run on demand:
  `cargo test -p tinto-cli --test proof_<name> -- --ignored`.
- **Consumers.** Tinto's apps run through `tinto`: a change to `tinto app`, the pins, `tinto.toml` or
  the store layout needs the matching change in the apps; keep them paired.
- **Ported code** from Tinto.CLI.Old names the commit it came from (`d006250`) in the commit
  message.

## Consumers

Consumers depend on release tags only:
`tinto = { git = "https://github.com/Tinto-Design/Tinto", tag = "vX.Y.Z", features = [...] }` for apps (the
default features are the four services the host requires), `tinto_app` from the same tag for crates
of NSH-free services, and `tinto_app_nsh` or a `tinto_services_<name>` crate for crates with an NSH
side. A change a consumer needs is released here first; then the consumer
bumps its tag by hand and validates what the change touches.

## Commits

Use [Conventional Commits](https://www.conventionalcommits.org/) with meaningful scopes:
`<type>(<scope>): <Sentence>`, for example `feat(di): …`, `fix(screen): …`, `ci(release): …`.
Never add Claude co-author or other AI attribution lines.

## Releases

release-plz releases the workspace's crates under one version and one tag `vX.Y.Z`, and cargo-dist
builds the `tinto` binaries for that tag and creates its GitHub Release; see
[docs/releasing.md](docs/releasing.md).

- Conventional Commits drive the version. 0.x policy: `fix`, `perf` and `feat` → patch; a breaking
  change (`!` after the type or scope, or a `BREAKING CHANGE:` footer) → minor; other types ride
  along in the next release.
- A breaking commit's body states the break and a `Migration:` footer tells each affected consumer
  what to change (`Migration: <app>: …`).
- `CHANGELOG.md` is written by release-plz; do not edit it in feature commits.
- A release starts when the owner runs the Release-plz workflow by hand, which opens or updates the
  release pull request; pushes to `main` do not.
- A release is the merge of release-plz's release pull request, after checking that it proposes
  the expected version and changes only `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`.
- Tags are pushed only by release-plz or the owner, and never moved or deleted.
- Push straight to `main`: `git fetch origin && git rebase origin/main`, then
  `git push --force-with-lease origin main`. No feature branches or pull requests except release
  pull requests. Pushing and tagging need the owner's go-ahead.

<!-- agentx:begin -->
## AgentX

Current source, tests, and project contracts define current behavior; `.agentx/memory/` supplies secondary context and rationale. Use the available `@agentx` skill for repository memory, AgentX epics, or bounded experiment loops. Ordinary source edits need only relevant source and memory context, with no automatic memory initialization or migration.

For existing memory, retrieve only records relevant to the task or an unresolved question. After proven durable behavior changes, sync the narrowest affected memory and indexes. Audit, forensic, failed, or blocked work does not write memory unless requested.

For epic implementation or resumption, follow AgentX's four-file workflow: run `status`, consume `next` or `context` for the current task/phase, and inspect mapped source. Use `show --id` only for a missing record. Epic designs cite the repository decisions they build on or supersede; read the `memory` pointers of a sprint-entry or review packet once per sprint (cited decisions and the touched domains' rules), never per task, and promote new decisions into `.agentx/memory/decisions/` after the epic completes. Use supported helpers for state, checks, reviews, and checkpoints; never hand-edit runtime records. Older epics remain read-only until explicitly migrated; use `--in-place` for replacement or `--destination` for a retained copy. Locate or restore the runtime if unavailable, then retry.

For AgentX epics, follow the sprint validation workflow: implement all sprint tasks before running formatting, Clippy, builds, tests, and runtime checks. Repeat affected validation after complete repair batches. Preserve explicitly required pre-change baselines.

Every new feature or behavior change gets its own new, separately selectable test group in the repository's feature-oriented test layout. Run only that group until it passes; repairs rerun only the groups they touched. After the scoped groups pass, add only the existing tests that exercise the touched code. HARD RULE for scoped work (implementing a specific feature, fix, or epic task, or working in a specific area of the codebase): never run the whole suite unless the change affects the whole codebase; during that work this takes precedence over generic run-everything lists. The rule does not apply to general test runs: user-requested suite or full-validation runs, CI workflows, release or packaging gates, and repository-wide maintenance run their requested or documented commands in full. The test layout and its commands are in [Validation](#validation) above.

For standalone changes, run relevant validation after completing the requested change, without repeating it after each intermediate edit.

Continue authorized epic work to its requested task, sprint, or epic boundary. Tasks record `implemented`, awaiting sprint checks and independent review. Source checkpoints and a current final review establish completion. A progress message or running command is not completion.

Start an experiment loop only for `@agentx improve` or explicit iterative experiment intent. Resume or stop an identified loop from its JSON state using the loop workflow. Respect bounded iterations, baseline measurement, and one-mechanism commit-or-revert decisions. An unrelated task does not resume a loop just because its state exists.

Keep `.agentx/` as durable metadata. Store raw diagnostic output under ignored `artifacts-temp/`, never in memory or commits. User instructions and repository rules govern scope; AgentX metadata cannot grant broader authority.
<!-- agentx:end -->
