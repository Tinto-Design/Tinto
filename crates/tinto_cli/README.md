# tinto

`tinto` is the Tinto command-line tool for [Native Shell (NSH)](https://github.com/dXnSix/nsh) apps.
One prebuilt binary sets up a machine for NSH work and runs any NSH app through the `nsh` its
project pins, so a project needs no tooling of its own to find, build or install nsh.

## Install

Latest release, macOS and Linux:

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Tinto-Design/Tinto/releases/latest/download/tinto-cli-installer.sh | sh
```

Latest release, Windows (PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/Tinto-Design/Tinto/releases/latest/download/tinto-cli-installer.ps1 | iex"
```

A pinned version (here 0.6.0) uses the same installers from that release:

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Tinto-Design/Tinto/releases/download/v0.6.0/tinto-cli-installer.sh | sh
```

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/Tinto-Design/Tinto/releases/download/v0.6.0/tinto-cli-installer.ps1 | iex"
```

An installed `tinto` can switch release, in either direction, with `tinto self update --release
0.6.1` (see [Choosing a release](#choosing-a-release-and-going-back)).

The installer puts `tinto` in `~/.tinto/bin` (`$TINTO_HOME/bin` when `TINTO_HOME` is set), adds that
directory to your `PATH` (open a new shell afterwards) and writes the install receipt that
`tinto self update` reads. Run the installer again, or `tinto self update`, to update in place.

Release binaries cover Windows x64 and ARM64, Linux x64 and ARM64 (static musl), and macOS ARM64
and x64. Every archive carries a GitHub artifact attestation; check one you downloaded with

```bash
gh attestation verify tinto-cli-aarch64-apple-darwin.tar.xz --repo Tinto-Design/Tinto
```

If you download an archive by hand in a browser on macOS, remove the quarantine flag with
`xattr -d com.apple.quarantine tinto` (the binaries are not notarized yet); the installers need no
such step. How releases are made, and how to check one, is in [Releasing Tinto](../../docs/releasing.md).

## A new CLI, and the old one

This `tinto` ships with Tinto: every Tinto release `vX.Y.Z` from 0.6.0 on has a `tinto` X.Y.Z, built
from this workspace's `crates/tinto_cli`. The previous `tinto`, for GPUI and gpux apps, lives on as
[`Tinto-Design/Tinto.CLI.Old`](https://github.com/Tinto-Design/Tinto.CLI.Old); its releases (up to 1.4.1)
stay there.

- **The machine side carried over:** `setup`, `doctor`, the WSL and Lima guests, `self update` and
  `fmt` work as before, without the GPU set (NSH draws with the system's own graphics stack).
- **The app side is new:** `tinto app` runs nsh's own commands (`tinto app run --target web`), so
  the old grammar (`tinto app <dir> build wasm`) is gone, and GPUI apps stay on the old CLI.
- **The installer replaces the old binary:** both install `~/.tinto/bin/tinto`. A machine that still
  builds GPUI apps keeps the old `tinto` by not installing this one. The old `tinto self update` does
  not move to this CLI by itself (it sees 0.6.0 as older than 1.4.1); run this installer instead.
- **Records and guests carry over:** `setup.json` and `guests.json` stay where the old CLI keeps
  them, in the same format, so `tinto setup --update` re-runs the recorded setups and refreshes the
  WSL and Lima guests the old CLI created, putting this `tinto` into them.

## Commands

| Command | What it does |
| --- | --- |
| `tinto setup` | Installs everything NSH development needs on this machine, including the project's nsh. |
| `tinto doctor` | Reports every requirement on this host with the exact fix, the pins and the guests. |
| `tinto wsl` | Shows the WSL status, compacts the WSL virtual disk and removes a distribution `tinto` created. |
| `tinto lima` | Removes a Lima VM `tinto` created (macOS). |
| `tinto self update` | Updates `tinto` to the latest release, or installs the release `--release` names, and offers to refresh this machine and its guests. |
| `tinto fmt` | Formats the project, one workspace member at a time. |
| `tinto app` | Runs an nsh command with the project's pinned nsh. |
| `tinto nshx` | Shows, installs, locates and prunes the nsh builds `tinto` keeps, and builds a project on a local NSH checkout (`tinto nsh` still works). |
| `tinto dev` | Builds and keeps the prebuilt `nsh` and `tinto` that a local NSH checkout and a design tool run, in `~/.tinto/dev`. |
| `tinto new` | Creates a new Tinto app (or, with `--nsh-only`, a plain NSH app) pinned to `tinto`'s default nsh. |
| `tinto serve` | Serves a packaged web app on `127.0.0.1`. |

Run `tinto --help`, or `tinto <command> --help`, for the options of each command.

### `tinto setup`

`tinto setup` installs the base set; flags add the others, and `--all` adds every set the host
supports. `--check` only reports what is missing (with the exact commands), and a second run
installs nothing. `tinto` never reads or stores a password or token, never relaunches itself
elevated, and accepts licenses only with `--yes`; what needs `sudo` or administrator rights asks
for it once, in your console.

Something that is installed but outdated or unusable (a Node older than the pin, a `wasm-bindgen`
at the wrong version, a Homebrew too old to run on this macOS) is an update, not a first install:
in a terminal `tinto setup` asks `… is outdated or unusable (…). Update it now? [y/N]` before it
touches it. `--yes` updates without asking. Without a terminal and without `--yes` nothing is
updated: the step is reported with the commands that would update it and `tinto setup` exits 1.

| Flag | Installs |
| --- | --- |
| (none) | The base set: system packages (NSH's build and GTK 4 packages through apt on Ubuntu 24.04 and Debian 13 or later, Visual Studio Build Tools, LLVM and the WebView2 runtime check on Windows, the Command Line Tools and Homebrew on macOS), `rustup`, the project's Rust toolchain, and last the project's nsh (see [How `tinto` chooses and installs nsh](#how-tinto-chooses-and-installs-nsh)). Windows x64 and ARM64, Ubuntu and Debian x64 and ARM64, and macOS are supported. |
| `--web` | The `wasm32-unknown-unknown` target, `wasm-bindgen-cli` at the version `Cargo.lock` locks (only when it locks one), and Homebrew's LLVM on macOS (Linux and Windows have LLVM in the base set). |
| `--test` | Node.js, pnpm (through corepack), the Linux libraries headed Chromium needs, and the project's Playwright package with its Chromium. |
| `--android` | JDK 21 and `JAVA_HOME`, Android Studio, the SDK with its command-line tools, platform, build tools and NDK (a set `ANDROID_NDK_HOME` must name an NDK; `tinto app` sets it to the pinned one), the emulator system image and a default AVD, emulator acceleration, and the Rust Android targets. |
| `--ios` | (macOS) Xcode through `xcodes`, its command line tools, license and first launch, the Simulator runtime, and the iOS, simulator and Catalyst targets. |
| `--wsl` | From Windows: WSL 2 with `Ubuntu-24.04`, the Linux `tinto` of the same version in it, and the same `tinto setup` run inside it. `--clone [<dir>]` also clones the current checkout (only that one) into the distribution. |
| `--lima` | From macOS: a Lima VM (`tinto`, or the name `--vm` gives) with Ubuntu 24.04, the Linux `tinto` of the same version in it, and the same `tinto setup` run inside it; see [`tinto setup --lima`](#tinto-setup---lima). Never part of `--all`. |
| `--update` | Re-runs the setup recorded on this machine and refreshes its guests; see [`tinto setup --update`](#records-tinto-setup---update-and-the-refresh). |
| `--release <X.Y.Z>` | With `--lima`, `--wsl` or `--update`: puts exactly that release of the Linux `tinto` in the guest; see [Choosing a release](#choosing-a-release-and-going-back). |
| `--vm <name>` | With `--lima`: the VM's name (default `tinto`). With `--update`: refreshes only the named guests (repeatable). |

The sets each `tinto app` command needs are in [Sets per target](#sets-per-target).

### `tinto setup --lima`

On macOS, `tinto setup --lima [--clone [<dir>]] [set flags]` makes a Linux guest the way `--wsl`
does on Windows. It needs macOS 13 or later and Homebrew (run `tinto setup` first if you have none),
installs Lima with `brew install lima` when it is missing (an older Lima is an update and is asked
about), and creates **one** VM named `tinto` (or the name `--vm <name>` gives, see below): `vz`, the
Ubuntu 24.04 template, 6 CPUs, 12 GiB memory and a 100 GiB sparse disk, with your macOS home
mounted **read-only** and Lima's container runtime off. Then it puts the Linux `tinto` of the same
version inside (the release installer, so `tinto self update` works there too) and runs `tinto setup`
with the same set flags inside. `--check` prints every command, including the `limactl create`
line, and creates nothing. `--all` does not imply `--lima`: a VM and its 620 MB image are not a
requirement of the host. No step needs `sudo`.

Sizes are capped to what the Mac can spare: all CPUs but two, and half the memory (a 16 GiB Mac
gets 8 GiB, and `tinto` says so). In a terminal, before it creates the VM, `tinto` prints the
effective settings and asks once `Create Lima VM tinto: … Customize? [y/N]`; `y` asks for CPUs,
memory, disk and whether the home is writable. Unattended runs use `--vm-cpus <n>`,
`--vm-memory <GiB>`, `--vm-disk <GiB>` and `--vm-home-writable` (values above the caps, or a disk
under 30 GiB, are refused before anything runs); `--yes` and a missing terminal ask nothing. A VM
needs 10 GiB free on the volume Lima uses, and `tinto` warns when the running VMs plus the new one
would take more than three quarters of the memory.

The home is read-only on purpose, so the VM cannot damage your macOS files. That is why a
checkout is built inside the VM from its own copy: `--clone [<dir>]` clones **the current checkout
only** (default `~/<checkout name>`; it must be under your home, which the VM mounts) into the VM,
and Cargo fetches every dependency there. Run `tinto setup --lima --clone` again to fetch new
commits.

A re-run without `--vm-*` flags asks nothing about the VM and changes nothing. `--vm-*` flags that
differ from the existing VM are an update: `tinto` lists it (`4 -> 6 CPUs`), asks, and runs
`limactl stop`, `limactl edit` and `limactl start`; a smaller disk is refused because Lima cannot
shrink one. VMs `tinto` did not create are never started, stopped, edited, updated or removed.

`--vm <name>` gives the VM its own name, so one VM per project repository works:
`tinto setup --lima --vm app` creates, starts and records a VM `app` (default `tinto`, which behaves
exactly as before). A name is 1 to 40 lowercase letters, digits and hyphens, starts with a letter
and is not `default`; anything else is refused with that rule before any command runs. Every VM has
its own record with its own flags, clones and settings, the sizing flags change only the VM they are
given with, and a migration of `app` keeps the old VM as `app-<old version>`. A VM that exists in
Lima but is not in `guests.json` is **never adopted**, whatever its name and `tinto` included: remove
or rename it with `limactl`, or choose another `--vm` name. Nothing is created while `guests.json`
cannot be read.

### Choosing a release and going back

By default a machine runs the latest `tinto` and its guests run the version of the `tinto` that
refreshes them. To try another release, in either direction:

- `tinto self update --release 0.6.1 [--yes] [--check]` installs exactly that release over the
  installed one, for a `tinto` the release installers made (the install receipt). The name is
  `--release`, not `--version`. A release that does not exist exits 1 with `release X was not found`,
  and `--check` prints the installed release, the requested one and the direction (`upgrade`,
  `downgrade` or `same`) and installs nothing.
- `tinto setup --lima|--wsl --release 0.6.1` and `tinto setup --update --release 0.6.1` put that
  release of the Linux `tinto` in the guest, from that tag's own installer, instead of the running
  version. The release is looked for first (a header request, nothing downloaded) and nothing
  changes if it is missing. It cannot be combined with `TINTO_LIMA_BINARY` or `TINTO_WSL_BINARY`.

Installing an older release than the one in place is a downgrade and is confirmed:
`Install tinto 0.6.1 over 0.7.0, an older release? [y/N]` for the host and `Install tinto 0.6.1 in
<guest> over 0.7.0, an older release? [y/N]` for a guest. `--yes` skips the question, no terminal
and no `--yes` refuses, and a no changes nothing (exit 1). Nothing is remembered: a later plain
`tinto self update` installs the latest release, and a later plain `tinto setup --update` brings the
guests back to the running version.

`--release` names a Tinto release with a `tinto`, 0.6.0 or later: an older Tinto release has none and
is not found. The old CLI's releases (1.0.0 to 1.4.1) are in `Tinto-Design/Tinto.CLI.Old` and cannot be
installed by this `tinto`. Every release of this CLI has `setup --update` and the refresh offer.

### Records, `tinto setup --update` and the refresh

Every `tinto setup` run records on the machine it ran on which sets it installed and in which
project, in `setup.json` next to `guests.json` in `$XDG_CONFIG_HOME/tinto` (`~/.config/tinto`), or
`%LOCALAPPDATA%\tinto` on Windows. `setup --wsl` and `--lima` also record the guests they manage in
`guests.json`: kind, name, Ubuntu version, set flags, clones and VM settings. The records hold
names, versions, flags, paths and sizes, nothing secret, and `--check` records nothing.

`tinto setup --update [--yes] [--check]` re-runs setup for the recorded sets once per recorded
project (in that project, so its pins apply, its nsh among them; a project that no longer exists is
reported and dropped), then refreshes every current guest of this host: it asks `Update lima guest tinto? [y/N]` (no question
with `--yes`, and no terminal without `--yes` means not updated and exit 1), starts a stopped VM and
stops it again afterwards, puts the Linux `tinto` of the running version inside, runs
`sudo apt-get update` and `sudo apt-get upgrade`, and runs `tinto setup --update` inside. A failing
guest is reported and the next still runs. `apt-get upgrade` runs only inside guests `tinto`
manages, never on the host. Last it offers `tinto nshx prune` for the nsh builds no recorded project
pins any more. `--check` inspects running guests (a stopped VM is not started) and changes nothing.

`tinto setup --update --vm <name>` (repeat the flag for more) refreshes only the named recorded,
current guests, Lima VMs and WSL distributions alike, and skips the host part: an explicit target
is not a host run. A name that is not a recorded current guest of this host is refused with the
recorded names, before any command runs. `--check` then inspects only the named running guests.

After `tinto self update` installed a newer release and a record exists, it asks `Refresh this
machine's setup and guests with tinto <new>? [y/N]`; yes, or `tinto self update --yes`, runs the new
binary's `setup --update`, and its exit code is the command's. Otherwise it prints
``run `tinto setup --update` to refresh the setup and guests``.

### Ubuntu versions and replacing a guest

All guests use the one Ubuntu pin (24.04, built in: a guest serves every project on the machine).
A guest older than the pin is never upgraded in place. `tinto setup --lima`, `--wsl` and
`--update` list the clones in it that hold uncommitted work or commits on no remote, say the old
guest is kept, and ask `Create <new> with Ubuntu 24.04 next to <old>? [y/N]`. On yes, a Lima VM is
renamed `tinto-<old version>` (`<name>-<old version>` for a VM chosen with `--vm`) and a new `tinto`
is created from the pinned image with the same size and home mount; on WSL `Ubuntu-24.04` is
installed next to the old distribution. Either way the Linux `tinto`, the recorded clones (copied
again from their checkouts) and the recorded setup flags are restored in the new guest, and the old
one is kept, retired, until you remove it. An interrupted migration continues on the next run. A
guest newer than the pin is reported and its release left alone.

### `tinto lima` and removing guests

- `tinto lima remove <name> [--yes]` (macOS) runs `limactl delete --force <name>`.
- `tinto wsl remove <name> [--yes]` (Windows) runs `wsl --unregister <name>`.

Both work only for guests in `guests.json` (a name `tinto` did not create is refused with how to
remove it yourself), list the clones in the guest that hold unpushed work, ask `Remove <name> and
everything in it? [y/N]` (without a terminal and without `--yes` they refuse), and drop the guest
from the record afterwards. Removing the current guest says that `tinto setup --lima` (with
`--vm <name>` for a named VM) or `--wsl` creates it again; `tinto doctor` names the removal command
for every retired guest.

### `tinto doctor`

Reports every requirement of the selected sets as present, missing or the wrong version, with the
version found and the exact fix, plus the desktop session (`interactiveDesktop`) and, from Windows,
the size of each WSL virtual disk. It shows every pin with its source, the project's nsh among them
(`nsh  nshx-0.8.0-4 (96a9a0e)  project  installed  3.1 GiB`). On macOS it reports Lima (the
`limactl` version, or missing with `tinto setup --lima`), and on macOS and Windows every guest
`tinto` manages: state (running, stopped, missing), CPUs, memory and disk, whether the home is
read-only or writable, the Ubuntu version, whether the guest is current, outdated or retired, and
for a retired or missing one the command that removes it. `--json` prints the same for tools, with
an `nsh` object and a `guests` array. Doctor never starts a VM, never installs nsh, and exits 0
whenever the host could be inspected.

### `tinto wsl`

- `tinto wsl status [--json]` lists the WSL distributions with their default user, the size of each
  `ext4.vhdx` on the Windows disk, the space used and free inside, and the size of the build output
  (`target/`, `artifacts/`, `artifacts-temp/` and the apps' `.nsh/`) under the checkouts
  `setup --wsl --clone` made.
- `tinto wsl compact [--distro <name>] [--clean] [--yes]` gives unused space back to Windows: it
  optionally deletes that build output, runs `fstrim` inside the distribution, asks before
  `wsl --shutdown` (which stops every distribution, including VS Code remote sessions), and
  compacts the virtual disk with `Optimize-VHD` (or `diskpart`) in one elevated child, reporting
  the size before and after. It never enables sparse disks, which WSL 2.6 disabled because they can
  corrupt a distribution.
- `tinto wsl remove <name> [--yes]` unregisters a distribution `tinto` created; see
  [`tinto lima` and removing guests](#tinto-lima-and-removing-guests).

### `tinto app`

`tinto app [-C <dir>] [--no-install] <command> [nsh arguments] [-- app arguments]` runs an nsh
command with the nsh the project pins:

| Option | What it does |
| --- | --- |
| `-C <dir>` | Runs in `<dir>` instead of the current directory: the pin is read and nsh runs there. |
| `--no-install` | Reports missing prerequisites (the pinned nsh among them) with the `tinto setup` command that installs them, instead of installing them. |

The commands are nsh's: `init`, `build`, `check`, `dev`, `run`, `test`, `package`, `publish`,
`keygen`, `certify`, `verify`, `revoke` and `symbolicate`. Everything after the command goes to nsh
unchanged, `--` and what follows included: `tinto` reads only the command name, `--target` and
`--browser`, so nsh's own documentation applies and a new nsh flag needs no `tinto` release.
`tinto app <command> --help` prints nsh's own help.

Before nsh starts, `tinto` checks the base set and the sets the command and its `--target` need
([Sets per target](#sets-per-target)). What is missing and needs no administrator rights and no
license answer (the pinned nsh, a Rust target) is installed on the spot, with a line saying so.
Anything that needs `sudo`, administrator rights or a license is asked about in a terminal, and
otherwise the command stops with the exact `tinto setup` command. On a host `tinto setup` does not
support, only the pinned nsh is checked, with `tinto nshx install -C <dir>` as its command.

nsh runs in the directory the pin was read in, without `CARGO` in its environment. When they are
unset, `tinto` sets `CC_wasm32_unknown_unknown` and `AR_wasm32_unknown_unknown` to the LLVM the web
set installed, and `ANDROID_NDK_HOME` to the pinned NDK, and it puts `~/.cargo/bin` first on `PATH`
when that directory exists and `PATH` lacks it (the prerequisite step may just have installed
rustup); everything else passes through. On macOS
and Linux `tinto` replaces itself with nsh, so a process manager that stops `tinto` stops nsh; on
Windows it leaves Ctrl+C to nsh, waits for it and exits with nsh's code.

#### Sets per target

| `tinto app` command and target | Sets beyond the base set |
| --- | --- |
| any command with `--target web` | `--web` |
| `test --target web` | `--web` and `--test`; with no Chrome, Edge or Chromium installed, `tinto` passes nsh `--browser` with Playwright's Chromium (see below) |
| `--target ios`, `ios-simulator` or `catalyst` | `--ios` |
| `--target android` | `--android` |
| `--target macos`, `linux`, `windows` or `gpui`, or no target | none |
| `build`, `check`, `init`, `keygen`, `certify`, `publish`, `verify`, `revoke`, `symbolicate` | none |

Playwright's Chromium is the one `--test` installs for the project's Playwright package (its
`tools-node` directory, see [Projects](../../docs/cli/projects.md)), else the newest in Playwright's per-user
cache. An app without a Playwright package, such as one `tinto new` makes, gets none from `--test`:
on a host with no browser, put one in the cache with `pnpm dlx playwright install chromium` (with
`--with-deps` on Linux). Ubuntu 24.04 and later let only known browsers create the user namespaces
Chromium's sandbox needs, and nsh starts it sandboxed, so Playwright's Chromium there needs the
AppArmor profile that [Manual verification](../../docs/cli/manual-verification.md) shows.

### How `tinto` chooses and installs nsh

`tinto` never runs the `nsh` on your `PATH`. Every project names its nsh, and `tinto` reads that pin
in the directory it runs nsh in:

1. **`Cargo.lock`:** in the project's Cargo workspace (`cargo locate-project --workspace`, or the
   crates `nsh.json` lists under `"rust"` when there is none), every NSH package (NSH's own crates,
   not an app's `nsh-app-*`) has one and the same `source`. Without a lock, `cargo metadata` writes it first, and two sources stop with both
   named. A git source with a tag (`git+https://github.com/dXnSix/nsh?tag=nshx-0.8.0-4#96a9a0e…`)
   installs from that tag's release, a branch or bare commit from source, crates.io's `0.2.0` from
   upstream's `v0.2.0` release, and a path dependency runs that checkout (see below).
2. **`tinto.toml`:** an app without Rust crates names its nsh in the `[nsh]` table of `tinto.toml`
   beside its `nsh.json` (`git`, `tag` and `commit`, or `version = "0.2.0"` for an upstream
   release). The commit is checked against what the tag gives. An app with both is refused: its
   pin is `Cargo.lock`'s, so remove the table.
3. **The default:** with neither, `tinto` uses the nsh this release was tested with (`nshx-0.8.0-4`
   at `96a9a0e`) and says so in an app, with the three lines that pin it.

The project contract (the pins, their sources and the `tinto.toml` table) is in
[Projects](../../docs/cli/projects.md).

**The store.** Each pin is installed once per machine, in `$TINTO_HOME/nsh/<id>` (`~/.tinto/nsh`):
the id is the commit's first 12 hex digits (`96a9a0e4723a`), or `v0.2.0` for an upstream release.
An install downloads the release's `nsh-<platform>.tar.gz` (`.zip` on Windows) and its `.sha256`,
checks the digest and unpacks it. A pin with no release archive for this host is built from source:
a shallow checkout of the commit, its own Rust toolchain, and
`cargo build --release --locked -p nsh-cli --target-dir target`. Either way `nsh --version` must name the pinned version
and commit, and `receipt.json`, written last, makes the entry complete; an unfinished entry is
downloaded again, or its build resumed. A second `tinto` installing the same pin waits for the first.
Everything runs as you, with no question and no administrator rights.

| Command | What it does |
| --- | --- |
| `tinto nshx status [-C <dir>] [--json]` | Shows the pin, where it comes from (`project`, `tinto.toml` or `default`) and its store entry; on a local checkout, its commit, its uncommitted files and the tag to go back to. |
| `tinto nshx path [-C <dir>] [--no-install]` | Prints the pinned CLI's path, installing it first when it is missing (for scripts that need the binary). |
| `tinto nshx install [-C <dir>]` | Installs the pin into the store. |
| `tinto nshx prune [--yes]` | Lists the entries no recorded project and no default pins, with their sizes, and removes them after asking. |
| `tinto nshx use <checkout>\|local\|<tag>\|latest [-C <dir>]` | Builds the project's NSH from a local NSH checkout, or moves it to a tag of the fork (below). |

**Working on NSH itself.** A path dependency on an NSH checkout makes `tinto` run the prebuilt `nsh` in
`~/.tinto/dev` (`$TINTO_HOME/dev`), which `tinto dev install nsh <checkout>` builds ([below](#tinto-dev-and-the-prebuilt-clis)),
copying nothing into the store: `tinto` never builds a CLI when it runs one, and a change to NSH's libraries needs no
new one. `tinto nshx use ../nsh` makes that dependency in the checkout you already work
in: every `[patch.crates-io]` line of an NSH crate, in the workspace's `Cargo.toml` and in each
`.cargo/config.toml` under it (the gallery's), points at that crate in the checkout by a path
relative to that file (never an absolute one), with a comment keeping what it was, and Cargo relocks. Nothing waits for an nshx release while you work on both.
`tinto nshx use local` takes the checkout in a folder above the project: the first `dXn/nsh/nsh` or
`nsh/nsh` holding `crates/nsh-cli`, nearest first (`…/projects/dXn/nsh/nsh` beside
`…/projects/Tinto/Tinto`). `tinto nshx use <tag>` puts the lines back at that tag of the fork
(`nshx-0.5.0-8`) and relocks, and `tinto nshx use latest` at the fork's newest `nshx-*` tag (by NSH
version, then build number). The project's NSH version requirements follow: one the new NSH does not
meet moves to the checkout crate's version, or to the version the tag names (`nshx-0.6.0-2` is NSH
0.6.0), so going back to the old tag moves it back. The icon crates (`nsh-icon`,
`nsh-icon-phosphor`) are released on their own and keep theirs. In Tinto's own repository a new tag also moves the
default pin and every tracked file that names it, the way a pin bump does (`CHANGELOG.md`,
`.agentx/` and the command's own tests keep theirs): the tag, also percent-encoded in a lock source,
the commit, and, for a tag of another NSH version, that version where it goes with the pin (nsh's
`--version` answers, NSH crates' requirements in any manifest or template, their lock entries, and the
Rust values of files that name the pin), never Tinto's own versions. While the lines point at a checkout, commit neither them nor
`Cargo.lock`: `tests/nsh_pin_tinto.rs` fails until the tag is back. A checkout Cargo cannot lock, or
that lacks a patched crate, is refused with every file as it was. `TINTO_NSH=<path>` runs that binary instead of the pin's, with a warning on
every command: `tinto: TINTO_NSH=<path> replaces the project's nsh 96a9a0e4723a`. A relative path is
read against the directory `tinto` started in (never searched on `PATH`), and `tinto nshx path` prints
it too, for scripts that need the binary.

A source entry or a path checkout builds nsh's hosts and runtimes into its own `target/` the first
time a command needs them. nsh's web-runtime build follows `CARGO_TARGET_DIR` but looks for its
output in the checkout's `target/`, so unset `CARGO_TARGET_DIR` while such an nsh builds its web
runtime (the fork's release archives bring every runtime prebuilt).

### `tinto dev` and the prebuilt CLIs

Working on NSH and Tinto themselves, the two CLIs come prebuilt from one local folder, `~/.tinto/dev`
(`$TINTO_HOME/dev`), outside every repository, so each checkout and worktree on the machine runs the same
ones. Nothing compiles either CLI when it runs: a design tool that starts a project waits only for the
project's own build.

| Command | What it does |
| --- | --- |
| `tinto dev install nsh [<checkout>]` | Builds the NSH checkout's `nsh-cli` and puts `nsh` in the folder, replacing the one there in one step. Without a checkout: the one the current folder is in, else the one `tinto nshx use local` finds. |
| `tinto dev install tinto [<checkout>]` | The same for a Tinto checkout's `tinto-cli`. |
| `tinto dev status [--json]` | Shows each CLI and the checkout, commit and uncommitted files it was built from. |

`tinto dev install nsh|tinto` builds in the checkout's own `target/quick/` with `cargo build --profile quick`: release
without link-time optimization, in 16 codegen units, built incrementally, defined in the build's environment
(`CARGO_PROFILE_QUICK_*`). After a change it rebuilds `nsh-cli` in seconds where NSH's release profile takes
minutes, and the CLI bundles as fast. Beside each CLI the folder keeps `<tool>.json`: the checkout, the commit,
the uncommitted files and when it was installed. Run it after a change to a CLI's own code; `tinto` warns when
NSH's CLI code (`crates/nsh-cli`, `nsh-bundler`, `nsh-dev`, `nsh-package`) changed since the prebuilt `nsh`'s
commit, or when it was built from another checkout, and runs it all the same. A project on a local checkout
with no prebuilt `nsh` stops with the command that builds one.

The installed `tinto` (`~/.tinto/bin/tinto`, which the release installers put first on `PATH`) hands
its command line over to the prebuilt `~/.tinto/dev/tinto` whenever there is one, so a release older
than the prebuilt CLI never runs a checkout's commands (an older `tinto` builds NSH's CLI from the
checkout). `tinto self update` runs the installed one, and `TINTO_NO_DEV_HANDOVER=1` keeps it from handing
over; the prebuilt one, or a link to it, runs itself.

### `tinto new`

`tinto new <dir> [--name <name>] [--template mixed|ts|rust] [--nsh-only]` creates a Tinto app that
names its nsh from its first commit: it installs the default pin, runs its `nsh init`, makes the app
a Tinto app and pins it.

- **Tinto:** the app's `Cargo.toml` depends on `tinto` at this `tinto`'s own tag with the features its
  builder uses beyond the defaults (git `https://github.com/Tinto-Design/Tinto`, `tag = "vX.Y.Z"`,
  `features = ["theme", "storage", "operations", "history"]`; the defaults are the four services the
  host requires), and Tinto's files take the place of nsh's: for `mixed` (the default: TSX with a
  Rust crate at the app's root) a `src/lib.rs` whose UI set is Tinto's attribute,
  `#[tinto::native_module("<specifier>")] fn native(registry: &mut Registry)` (every Tinto TS class,
  serving Tinto's components as the set `tinto/components`, and in its body Tinto's dev tools:
  `DevTools` and the `DevLayer` component),
  an `App.tsx` that builds the app's services with `new TintoAppBuilder()`,
  `.addPlatform().addSuspension().addAssets().addFonts()` (the four the host requires, each
  replaceable by the app's own) then `.addTheme().addDefaultKeyValueStore().addOperations().addHistory()`,
  `await`s `start()` and resolves a service from the `ServiceProvider` it gives, and mounts
  `<DevLayer />` (absolute, out of the layout), its test and a README; for `rust` a root component
  that builds `TintoAppBuilder::new()` with the same services (`add_platform()`, `add_suspension()`,
  `add_assets(..)`, `add_fonts(..)`, then `add_theme(..)`, `add_default_key_value_store()`, `add_operations()`,
  `add_history()`) and calls `.start()`, shows `app_state()` and mounts `dev_layer()`. In a dev
  build the dev tools are the in-app agent a tool connects to and its layer; a release build has
  neither. `ts` has no Rust crate to hold Tinto's classes, so it needs `--nsh-only`.
- **`--nsh-only`:** a plain NSH app, as `nsh init` writes it.
- **The pin:** `mixed` and `rust` get a `.cargo/config.toml` that patches to the default pin's tag
  the NSH crates Tinto patches, those of the hosts, runners and platforms nsh generates for the
  app's Rust crate (which crates.io lacks, or has as upstream's builds) and any other NSH crate the
  app's `Cargo.toml` names, and a `Cargo.lock` from `cargo generate-lockfile`; `ts` gets a
  `tinto.toml` with the `[nsh]` table. Cargo warns of each patch a build does not use.

Then it prints the next steps: `tinto setup --web` (with `--ios` on a Mac) and
`tinto app run --target web`. A directory nsh refuses (one with files in it) is left unchanged, and
so is one that already has the file `tinto new` would write (`.cargo/config.toml`, or `tinto.toml`
for `ts`).

### `tinto serve`

`tinto serve [--dir <site>] [--port <port>]` serves what `tinto app package --target web` writes, on
`127.0.0.1` only (the port from `--port`, else `PORT`, else 8080): files with their MIME types
(`.wasm` as `application/wasm`), `index.html` for a directory, `index.html` too for a path without
a file extension that names no file (`/projects/12`, a single-page app's own route, which the app reads
from its location; `/missing.js` stays a 404), `GET /health`, nothing outside the site, and
`Cache-Control: no-store` on every response.

### `tinto fmt`

`tinto fmt [--check]` formats the project's Rust sources one workspace member at a time; `--check`
reports the unformatted members instead.

### Versions and where they come from

Every version `tinto` needs is resolved in this order: the project (`Cargo.lock` for `nsh` and
`wasm-bindgen`, `rust-toolchain.toml` for Rust, `[workspace.metadata.tinto]` for the rest), then the
built-in default. `tinto doctor` shows each pin with its source, `project` or `default`.

| Pin | Default | Project key |
| --- | --- | --- |
| nsh | `nshx-0.8.0-4` at `96a9a0e` | none: the NSH crates' source in `Cargo.lock`, or `tinto.toml` |
| Rust toolchain | stable | none: `rust-toolchain.toml` |
| wasm-bindgen | none | none: `Cargo.lock` |
| Node.js | 22 | `node` |
| JDK | 21 | `jdk` |
| Android platform | `android-35` | `android-platform` |
| Android build tools | `35.0.1` | `android-build-tools` |
| Android NDK | 28.0.12674087 | `android-ndk` |
| Emulator system image | `<platform>;google_apis` | `android-system-image` |
| Xcode | the newest stable | `xcode` |
| Guest Ubuntu (WSL and Lima) | 24.04 | none: built in, since a guest serves every project |

## Building from source

`tinto` is the package `tinto-cli` of the Tinto workspace:

```bash
cargo build -p tinto-cli
cargo test -p tinto-cli --test <group>
```

It builds from a clean clone with crates.io dependencies only, and links none of Tinto or NSH. The
real proofs, which install nsh and run apps, are the ignored `proof_*` groups
(`cargo test -p tinto-cli --test proof_<name> -- --ignored`); what is checked by hand on Linux,
Windows and WSL is in [Manual verification](../../docs/cli/manual-verification.md), and the
decisions behind the CLI are in [the CLI's decisions](../../docs/cli/decisions.md).

## License

`MIT OR Apache-2.0`, as all of Tinto: see [LICENSE-MIT](../../LICENSE-MIT) and
[LICENSE-APACHE](../../LICENSE-APACHE).
