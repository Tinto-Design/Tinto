# Projects

What `tinto` reads from a project, and where. A project is a Cargo workspace, an NSH app (a
directory with `nsh.json`), or both. `tinto` writes into it only what a command is for: `tinto new`
creates the app ([below](#what-tinto-new-writes)), `tinto fmt` formats it, `tinto setup --test` installs the Playwright package's
dependencies, and a command that installs or runs nsh writes the `Cargo.lock` a Cargo workspace
lacks (as `cargo metadata` does; `--check`, `doctor` and `tinto nshx status` write nothing).

## What `tinto new` writes

A Tinto app (`mixed`, the default, and `rust`) is nsh's template with Tinto's files in place of
nsh's, on the API Tinto documents in its `docs/tsx.md` and `docs/startup.md`:

| Template | `src/lib.rs` | The app's start |
| --- | --- | --- |
| `mixed` | `#[tinto::native_module("<specifier>")]` on `fn native`: every Tinto TS class, serving Tinto's components (`tinto/components`), and, in its body, Tinto's dev tools (`DevTools`, `DevLayer`) | `App.tsx`: `new TintoAppBuilder().addPlatform().addSuspension().addAssets().addFonts().addTheme().addDefaultKeyValueStore().addOperations().addHistory().start()`, then a service from the `ServiceProvider` it resolves with |
| `rust` | `#[tinto::native_module("<specifier>")]`: Tinto's TS classes, serving Tinto's components (`tinto/components`), and the root component `App` | `App`: `TintoAppBuilder::new().add_platform().add_suspension().add_assets(..).add_fonts(..).add_theme(..).add_default_key_value_store().add_operations().add_history().start()`, then `app_state()` |

Both register the four services the host requires (platform, suspension, assets and fonts) before
the theme, storage and history, with a comment saying so: each can be replaced by the app's own
implementation of its contract, the theme keeps the theme's light/dark modifier in step with the
system, and history needs operations. Both mount Tinto's dev tools' layer
at the root (`<DevLayer />`, `dev_layer()`), which only a dev build carries, and test that the app
reaches `Ready` (`App.test.tsx`). Beside them: `tinto` in `Cargo.toml` at this `tinto`'s tag with the
features the builder uses beyond the defaults, `features = ["theme", "storage", "operations", "history"]`
(the defaults are the four the host requires), a README, and the pin ([below](#the-nsh-pin)).

## Finding the project

`tinto` starts in the current directory, or the one `-C <dir>` names (`tinto app`, `tinto nshx`):

1. **The Cargo workspace:** `cargo locate-project --workspace`, with `RUSTUP_AUTO_INSTALL=0` so
   finding the project never installs a toolchain. On a machine where Cargo does not run yet, the
   manifests are read directly.
2. **An app without a workspace there:** the crates the app's `nsh.json` lists under `"rust"`, each
   in its own workspace.
3. **Neither:** no project. `tinto setup` then installs only what the machine needs, with the
   built-in defaults.

## The nsh pin

The NSH an app is built with, read in the directory nsh runs in:

| Where | What | Example |
| --- | --- | --- |
| `Cargo.lock` | the one `source` of every NSH package (NSH's own crates, not an app's `nsh-app-*`) | `git+https://github.com/dXnSix/nsh?tag=nshx-0.8.0-4#96a9a0e4723ac01090582d5ea52b16c88d93d0df` |
| `tinto.toml` beside `nsh.json` | the `[nsh]` table, for an app with no NSH crates | see below |
| built in | the nsh this release of `tinto` was tested with | `nshx-0.8.0-4` at `96a9a0e` |

A `Cargo.lock` source is one of:

| Source | Installed from | Store id |
| --- | --- | --- |
| a git URL with `?tag=` and the commit | the tag's release archive for this host, else a checkout of the commit | the commit's first 12 hex digits |
| a git URL with `?branch=` or `?rev=`, or no ref | a checkout of the commit | the commit's first 12 hex digits |
| crates.io (`registry+https://github.com/rust-lang/crates.io-index`) at 0.2.0 | upstream's `v0.2.0` release archive, else a checkout of `longbridge/nsh` at `v0.2.0` | `v0.2.0` |
| none (a path dependency on an NSH checkout) | nothing: `tinto` runs the prebuilt `nsh` in `~/.tinto/dev` (`tinto dev install nsh`) | none |

Two different sources in one lock, or locks of the `"rust"` crates that disagree, stop with both
named. A crate patched to the fork in `.cargo/config.toml` (`[patch.crates-io]`) shows up in the lock
as the fork's git source, which is how `tinto new` pins `mixed` and `rust` apps.

### `tinto.toml`

An app of TSX only has no Cargo project to lock NSH, so `tinto new --template ts --nsh-only` writes its pin
next to `nsh.json`:

```toml
[nsh]
git = "https://github.com/dXnSix/nsh"
tag = "nshx-0.8.0-4"
commit = "96a9a0e4723ac01090582d5ea52b16c88d93d0df"
```

`tag` may be `branch` or `rev` instead, and an upstream release is `version = "0.2.0"` alone. The
commit is checked against what the tag gives before anything is installed. An app that has NSH
crates and an `[nsh]` table is refused: its pin is `Cargo.lock`'s.

## The other pins

The other versions come from the project first, then from the built-in defaults; `tinto doctor`
shows each with its source.

| Pin | Project source | Default |
| --- | --- | --- |
| Rust toolchain | `rust-toolchain.toml` (or `rust-toolchain`) from the app's directory up to the workspace root | stable |
| wasm-bindgen | the `wasm-bindgen` package in `Cargo.lock` | none: `wasm-bindgen-cli` is installed only when the lock has it |
| Node.js | `node` | 22 |
| JDK | `jdk` | 21 |
| Android platform | `android-platform` | `android-35` |
| Android build tools | `android-build-tools` | `35.0.1` |
| Android NDK | `android-ndk` | 28.0.12674087 |
| Emulator system image | `android-system-image` | `<platform>;google_apis` |
| Xcode | `xcode` | the newest stable |

The keys are in the workspace's `[workspace.metadata.tinto]` table:

```toml
[workspace.metadata.tinto]
node = "24"
jdk = "21"
android-platform = "android-35"
android-build-tools = "35.0.1"
android-ndk = "28.0.12674087"
android-system-image = "android-35;google_apis"
xcode = "26.0"
tools-node = "tests/e2e"
```

`tools-node` is the directory of the project's Playwright package, relative to the workspace root
(default `tools-node`): `tinto setup --test` installs its packages with pnpm and the Chromium of
its Playwright (`pnpm exec playwright install chromium`). The guests' Ubuntu (24.04) is built in and has no key, since a guest serves every project
on the machine.

## What `tinto` leaves alone

nsh's caches (`NSH_CACHE`), Cargo's registry and git caches, and each app's `.nsh/` and `target/`
stay where nsh and Cargo put them. `tinto` keeps only its store (`$TINTO_HOME/nsh`, else
`~/.tinto/nsh`) and its records (`setup.json` and `guests.json`).
