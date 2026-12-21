<div align="center">

<img src="docs/assets/agentwt-logo.png" alt="agentwt" width="224" />

<p><strong>Parallel coding agents. Isolated Git worktrees. One safe workflow.</strong></p>

<p>
  A native Rust CLI that gives every coding task its own branch, worktree,<br />
  terminal, and supervised agent process—without disrupting your main checkout.
</p>

<p>
  <a href="https://github.com/himanchalkaushale/Agent-WT/actions/workflows/ci.yml"><img alt="CI status" src="https://github.com/himanchalkaushale/Agent-WT/actions/workflows/ci.yml/badge.svg?branch=main" /></a>
  <a href="https://github.com/himanchalkaushale/Agent-WT"><img alt="Rust 1.88+" src="https://img.shields.io/badge/Rust-1.88%2B-000000?logo=rust&amp;logoColor=white" /></a>
  <a href="#supported-platforms"><img alt="Windows and Linux" src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux-2563EB" /></a>
  <a href="#license"><img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-2563EB" /></a>
  <a href="https://github.com/himanchalkaushale/Agent-WT/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/himanchalkaushale/Agent-WT?style=flat&amp;logo=github" /></a>
</p>

<p>
  <a href="#installation"><strong>Install</strong></a>
  ·
  <a href="#quick-start"><strong>Quick Start</strong></a>
  ·
  <a href="#command-cheatsheet"><strong>Cheatsheet</strong></a>
  ·
  <a href="#command-reference"><strong>Commands</strong></a>
  ·
  <a href="#configuration"><strong>Configuration</strong></a>
  ·
  <a href="#safety-guarantees"><strong>Safety</strong></a>
  ·
  <a href="#interactive-dashboard"><strong>TUI</strong></a>
  ·
  <a href="#local-web-ui"><strong>Web UI</strong></a>
  ·
  <a href="CONTRIBUTING.md"><strong>Contributing</strong></a>
</p>

</div>

<p align="center">
  <a href="docs/assets/agentwt-cheatsheet.png">
    <img src="docs/assets/agentwt-cheatsheet.png" alt="agentwt command cheatsheet" width="100%" />
  </a>
</p>

> **Status:** early software, version 0.1.0, for Windows and Linux. The first
> packaged release is not published yet, so install from source for now.
> Feedback and contributions are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md).

---

> [!TIP]
> **One repository, many agents, zero shared-workspace collisions.** Start Pi, Codex, Claude, Aider, Cursor, Gemini, OpenCode, or any other CLI agent on independent tasks while Git remains the source of truth for every branch and worktree.

## Try it

```console
# Install from source (packaged releases are not published yet)
git clone https://github.com/himanchalkaushale/Agent-WT
cd Agent-WT
cargo install --path .

# Or install directly from Git:
# cargo install --git https://github.com/himanchalkaushale/Agent-WT

# Check the environment
agentwt doctor

# Start a task in an isolated worktree
agentwt start auth-refactor

# Review, merge, and clean up
agentwt diff auth-refactor --stat
agentwt merge auth-refactor --into main --preview
agentwt merge auth-refactor --into main
agentwt cleanup auth-refactor --yes
```

## Why agentwt?

| ⚡ Parallel by design | 🛡️ Safe by default | 🧩 Native integrations |
|:---|:---|:---|
| Give every task an independent branch and sibling worktree. | Refuse dirty state, collisions, unsafe paths, and destructive cleanup unless explicitly authorized. | Automatic detection for Pi, Codex, Claude, Aider, Cursor, Gemini, OpenCode, and more; Windows Terminal, Konsole, custom terminals, and native process control. |

`agentwt` manages worktree creation, local session state, selected configuration migration, terminal launching, agent supervision, synchronization, guarded cleanup, and explicit local merges. It never automatically commits, stashes, pushes, resets, or force-pushes, with one exception: when a repository has no commits yet, `agentwt start` creates the initial commit so it has a base to branch from.

## Start here

If you are new to `agentwt`, read this page in this order:

1. [Install](#installation) `agentwt`.
2. Run `agentwt doctor` inside a Git repository.
3. Run `agentwt start my-first-task`.
4. Run `agentwt list --status`.
5. Run `agentwt diff my-first-task --stat` to review the change.
6. Run `agentwt merge my-first-task --into main` when it looks right.
7. Run `agentwt cleanup my-first-task --yes` when it is merged.

That is the whole loop. Everything else is optional.

> If `start` refuses because the worktree is dirty, commit or stash your changes first. `agentwt` will not silently discard them.

### What you need

- Git.
- A CLI coding agent such as Pi, Codex, Claude, Aider, Gemini, or OpenCode.
- A terminal that can open new windows (Windows Terminal on Windows, Konsole on Linux).
- Node.js only if you rebuild the web frontend or build a JavaScript project.

### The 30-second mental model

| Term | Meaning |
|---|---|
| **Repository** | Your normal project folder with `.git`. |
| **Branch** | A named line of work, e.g. `agent/hero`. |
| **Worktree** | A second folder checked out on its own branch. |
| **Session** | `agentwt`'s record of one branch + worktree + agent. |
| **Agent** | The CLI tool that writes code, e.g. `pi`. |
| **Merge** | Combining a branch back into `main`. |

`agentwt` creates one worktree per task. Agents never share a folder, so they cannot overwrite each other's files.

Merging is the one step that touches a shared branch, so it is deliberately explicit: you choose the target, preview conflicts, and merge. Publishing is a second, separate command.

### What agentwt does not do

`agentwt` does **not**:

- commit your changes,
- push to a remote,
- resolve merge conflicts,
- merge automatically,
- send prompts to agents for you.

`agentwt merge` exists, but it is explicit, local only, and refuses to run when the target is dirty or the agent is still working. You still review, commit, choose the target, resolve conflicts, and push.

## Command cheatsheet

<p align="center">
  <a href="docs/assets/agentwt-cheatsheet.png">
    <img src="docs/assets/agentwt-cheatsheet.png" alt="agentwt command cheatsheet covering setup, session creation, management, synchronization, cleanup, and safety flags" width="100%" />
  </a>
</p>

<p align="center"><sub>Click the image to open the full-resolution version.</sub></p>

<details>
<summary><strong>Accessible text version</strong></summary>

```console
# Check and set up
agentwt doctor
agentwt agents
agentwt init --global

# Interactive dashboard
agentwt ui
agentwt snapshot --pr

# Local web dashboard
agentwt serve --open

# Merge locally, then push separately
agentwt merge <name> --into main --preview
agentwt merge <name> --into main
agentwt push <name> --into main

# Inspect a session
agentwt diff <name>
agentwt logs <name>

# Start a session (automatic preference: lowest-priority installed adapter)
agentwt start <name>
agentwt start <name> --no-launch
agentwt start <name> --agent codex

# Manage sessions
agentwt list --status
agentwt open <name> --agent
agentwt stop <name>

# Preview and repair
agentwt plan start <name>
agentwt reconcile --dry-run
agentwt gc --yes

# Sync safely
agentwt sync <name> --dry-run
agentwt sync <name>

# Finish and clean
agentwt cleanup <name> --dry-run
agentwt cleanup <name> --yes
agentwt forget <name> --yes        # drop a stale record only

# Short aliases
agentwt new <name>                 # start
agentwt ls                         # list
agentwt rm <name> --yes            # cleanup
agentwt preview start <name>       # plan start
agentwt merge <name> -i main -p    # merge preview
agentwt integrate <name> -i main   # merge
agentwt diff <name> -s             # diffstat

# Review before exceptional operations
git status --short --ignored
```

Use `--allow-dirty` only after reviewing the dirty source. Use `--force-unmerged` only after confirming that deleting the unmerged branch is safe.

</details>

## Command aliases and short flags

Every command has a memorable alias. Aliases are shown in `agentwt --help` and accepted anywhere the canonical name is accepted.

| Command | Aliases | What it does |
|---|---|---|
| `init` | `configure` | Write configuration |
| `start` | `new`, `create` | Create a worktree and launch an agent |
| `list` | `ls` | Show sessions |
| `open` | `o` | Reopen a session |
| `sync` | `pull` | Rebase onto the recorded base |
| `merge` | `integrate` | Merge a session branch locally |
| `push` | — | Push a branch to its remote |
| `logs` | — | Print recent supervisor log lines |
| `diff` | — | Show the changes in a session worktree |
| `stop` | `kill` | Stop the running agent |
| `cleanup` | `rm`, `remove` | Remove a worktree and branch |
| `forget` | `drop` | Drop a stale record only |
| `doctor` | `check` | Diagnose integrations and state |
| `agents` | `agent` | List configured agent adapters |
| `snapshot` | `snap` | Emit one JSON snapshot for dashboards |
| `ui` | `tui` | Open the interactive terminal dashboard |
| `serve` | `web` | Serve the local web UI and JSON API |
| `reconcile` | `repair` | Compare state with Git and the filesystem |
| `gc` | `prune` | Drop stale records and prune Git metadata |
| `plan` | `preview` | Preview start/sync/cleanup as JSON |
| `completions` | `completion` | Print a shell completion script |

Short flags mean different things on different commands, so here they are per command:

| Flag | Commands | Meaning |
|---|---|---|
| `-n` | `start`, `sync`, `cleanup`, `reconcile`, `gc`, `init`, `plan *` | `--dry-run` |
| `-y` | `init`, `cleanup`, `forget`, `reconcile`, `gc`, `doctor --repair` | `--yes` |
| `-j` | `list`, `agents`, `snapshot` | `--json` |
| `-a` | `list`, `sync` | `--all` |
| `-a` | `start`, `open` | `--agent` |
| `-b` | `start`, `sync` | `--base` |
| `-r` | `start`, `sync`, `push` | `--remote` |
| `-r` | `doctor` | `--repair` |
| `-t` | `start` | `--terminal` |
| `-N` | `start` | `--no-launch` |
| `-f` | `stop` | `--force` |
| `-f` | `agents` | `--found` |
| `-m` | `cleanup` | `--merged` |
| `-p` | `cleanup` | `--prune-orphans` |
| `-p` | `reconcile` | `--prune` |
| `-p` | `serve` | `--port` |
| `-o` | `serve` | `--open` |
| `-p` | `merge` | `--preview` |
| `-p` | `logs` | `--path` |
| `-k` | `cleanup` | `--keep-branch` |
| `-U` | `cleanup` | `--force-unmerged` |
| `-D` | `cleanup` | `--force-dirty` |
| `-s` | `list` | `--status` |
| `-s` | `diff` | `--stat` |
| `-g` | `init` | `--global` |
| `-d` | `reconcile` | `--drop-stale` |
| `-i` | `merge`, `push` | `--into` |
| `-n` | `logs` | `--lines` |
| `-n` | `diff` | `--name-only` |

When in doubt, run `agentwt <command> --help`; it always shows the flags that command accepts.

Help is layered:

- `agentwt` with no arguments prints the full command map and quick start.
- `agentwt <command> -h` prints a concise summary.
- `agentwt <command> --help` prints detailed behavior, defaults, examples, notes, and related commands.
- `agentwt help <command>` is equivalent to `agentwt <command> --help`.

## Contents

- [Start here](#start-here)
- [Command cheatsheet](#command-cheatsheet)
- [Command aliases and short flags](#command-aliases-and-short-flags)
- [Interactive dashboard](#interactive-dashboard)
- [Merge, logs, and diff](#merge-logs-and-diff)
- [Why agentwt](#why-agentwt)
- [Supported platforms](#supported-platforms)
- [Requirements](#requirements)
- [Installation](#installation)
- [Quick start](#quick-start)
- [Build a portfolio with 10 Pi agents](#build-a-portfolio-with-10-pi-agents)
- [How sessions are laid out](#how-sessions-are-laid-out)
- [Common workflows](#common-workflows)
- [Command reference](#command-reference)
- [Configuration](#configuration)
- [Local configuration migration](#local-configuration-migration)
- [State and process management](#state-and-process-management)
- [Safety guarantees](#safety-guarantees)
- [Troubleshooting](#troubleshooting)
- [Glossary](#glossary)
- [Common beginner mistakes](#common-beginner-mistakes)
- [Known limitations](#known-limitations)
- [Development and releases](#development-and-releases)

## Interactive dashboard

`agentwt ui` opens a terminal dashboard for the current repository. It refreshes every second and shows sessions, branches, ahead/behind counts, agent status, PR/MR status, configured agents, doctor results, and repository health. The layout adapts to the terminal width: narrow terminals stack the session list above the details panel instead of squeezing both side by side.

```console
agentwt ui
```

Press `?` for the full key map.

| Key | Action |
|---|---|
| `1` `2` `3` / `Tab` | Worktrees, Agents, Doctor |
| `j` / `k` | Move selection |
| `PgUp` / `PgDn` | Scroll the details, doctor, help, or output panel |
| `Home` / `End` | Jump to the top or bottom |
| `n` | Create a session |
| `o` | Open the worktree in a terminal |
| `a` | Open the worktree with its recorded agent |
| `y` | Sync the selected session |
| `x` | Stop the running agent |
| `d` | Remove the worktree and branch (discards uncommitted work) |
| `f` | Discard the session, or forget a record whose worktree is already gone |
| `r` | Refresh |
| `p` | Refresh PR/MR status |
| `R` / `G` / `D` | Reconcile / GC / Doctor repair |
| `?` | Show the key map |
| `q` | Quit |

Mutating actions run the same `agentwt` commands in a subprocess, so their output is captured instead of corrupting the screen. Destructive actions ask for confirmation.

The terminal dashboard reads the same typed `Service` API as the web UI, so both always show the same data.

### Local web UI

`agentwt serve` starts a local HTTP server with the same dashboard in a browser plus a JSON API.

```console
agentwt serve --open
```

The server binds to `127.0.0.1:7878` by default and prints a URL containing a per-process access token. The token is required in the `X-Agentwt-Token` header for API calls. The React frontend is embedded in the binary, so no Node runtime is required at runtime.

Always open the URL that `agentwt serve` printed, including the `?token=...` part. If the dashboard shows **The access token is missing or out of date**, see [The web dashboard says the token is missing or out of date](#the-web-dashboard-says-the-token-is-missing-or-out-of-date).

Lost the URL? `agentwt serve --status` prints it from any directory, including outside a repository.

To develop the frontend with hot reload, see [Live-reload the frontend](#live-reload-the-frontend).

The dashboard has:

- **Top-bar navigation:** Worktrees and Doctor, with no side panel. The bar also shows the repository menu (copy path or branch), running/dirty indicators, session and doctor badges, a search entry point for the command palette, a refresh progress bar, and a New session split menu with Batch create.
- **Summary cards:** running agents, dirty worktrees, open PRs, agents found.
- **Worktrees:** name, branch, status, clean/dirty, ahead/behind, and PR columns.
- **Details tabs:** Overview, PR, Logs, and Diff.
- **Diff viewer:** full-screen GitHub-style review with syntax highlighting, unified and split layouts, line numbers, word wrap, collapsible files, and a file sidebar.
- **Doctor:** repository, terminal, selected agent, issues, warnings, and a full agent-adapter table (executable, resolved path, priority, aliases, found/missing).
- **Merge helper:** preview conflicts with `git merge-tree --write-tree`, then merge locally.
- **Batch create:** one session per line as `name: prompt`.
- **Command palette:** `Ctrl+K`.
- **Light and dark themes**, dark by default.

Useful options:

```console
agentwt serve --port 8080
agentwt serve --host 127.0.0.1 --token my-fixed-token
```

Keyboard shortcuts:

| Key | Action |
|---|---|
| `n` | New session |
| `b` | Batch create |
| `r` | Refresh |
| `p` | Refresh PR status |
| `j` / `k` | Move selection |
| `Enter` | Open the selected worktree |
| `m` | Merge the selected session |
| `Ctrl+K` | Command palette |
| `g` then `w` / `d` | Worktrees / Doctor |
| `?` | Shortcut help |
| `Esc` | Close the current dialog |

For scripts and integrations, `agentwt snapshot` emits the same data as one JSON document.

### Merge, logs, and diff

```console
# Preview conflicts without touching any working tree
agentwt merge auth-refactor --into main --preview
```

`--preview` runs `git merge-tree --write-tree main agent/auth-refactor`. It prints either `merges cleanly` with the resulting tree, or the conflicting paths. Nothing is written.

```console
# Merge locally
agentwt merge auth-refactor --into main
```

The merge is refused when:

- the target branch is not checked out in a worktree,
- the target worktree is dirty,
- the session's agent is still running,
- another merge is already in progress there.

A conflicting merge is reported with the conflicted paths and left in place. agentwt never aborts it, never resolves it, and never pushes.

```console
# Publish separately, when you are ready
agentwt push auth-refactor --into main
```

```console
# Inspect a session
agentwt diff auth-refactor --stat
agentwt diff auth-refactor
agentwt logs auth-refactor --lines 50
agentwt logs auth-refactor --path
```

`diff` is computed against the session's recorded base branch and includes untracked files, which is what agents usually create first. `logs` shows supervisor output: launch, PID, exit code, and runner failures.

## Why agentwt

Running multiple coding agents in one checkout creates avoidable contention: agents modify the same files, share local secrets and editor state, and can interfere with each other's Git operations. `agentwt` gives each task a separate worktree without requiring a second full clone.

For a repository named `payments` and a session named `auth-refactor`, the defaults are:

```text
parent-directory/
|-- payments/                         # main worktree
`-- .payments.agentwt/
    `-- auth-refactor/                # agent worktree

branch: agent/auth-refactor
```

The session directory is a sibling of the main repository, so it cannot accidentally be staged from the main worktree.

`agentwt` deliberately does not commit, stash, push, reset, or force-push for you. `merge` is an explicit, local-only command; it never runs on its own and never publishes.

## Supported platforms

| Platform | Git | Automatic terminal | Process control |
|---|---|---|---|
| Windows 10/11 x86-64 | Git for Windows | Windows Terminal (`wt.exe`) | Process groups, named pipe, Job Object |
| Linux x86-64 | Standard Git | Konsole (`konsole`) | Unix process groups and signals |

Native Windows operation does not route commands through WSL, PowerShell, or `cmd.exe`. WSL users can run the Linux binary entirely inside WSL, but a single invocation must not mix Windows and WSL paths.

## Requirements

At runtime:

- Git must be available on `PATH`, unless supplied with the global `--git` option.
- The default terminal must be installed if automatic launching is used:
  - Windows Terminal on Windows.
  - Konsole on Linux.
- The selected agent executable must be installed or configured. Built-in adapters cover common CLI coding agents, and any other CLI agent can be added under `[agents.<name>]`. Automatic selection picks the installed adapter with the lowest `priority` number.

To build from source:

- Rust 1.88 or newer. The TUI depends on `ratatui` 0.30 and `time` 0.3.55, which
  require 1.88; `rust-toolchain.toml` tracks `stable` so a plain `cargo build`
  uses a compatible compiler.
- A native Windows MSVC or Linux GNU build environment.
- Node.js 22 or newer, only if you are rebuilding the web frontend.

## Installation

Install the single `agentwt` executable in a permanent folder that is included in your user `PATH`. Administrator/root access is not required when using the recommended locations below.

> **Important:** Copy only the commands inside code blocks. Text such as `PS C:\>`, `$`, `>`, `>>`, or `›` is a terminal prompt and must not be copied as part of a command.

### Install from source

Packaged releases (release archives, npm, crates.io) are not published yet.
Until the first release, install from source with Rust 1.88 or newer:

```console
git clone https://github.com/himanchalkaushale/Agent-WT
cd Agent-WT
cargo install --path .
agentwt --help
```

Or install directly from Git without cloning first:

```console
cargo install --git https://github.com/himanchalkaushale/Agent-WT
```

Supported platforms today: Windows and Linux.

### Obtain the executable

Use a release archive when one is available, or build from source.

Build from source with Rust 1.88 or newer:

```console
git clone https://github.com/himanchalkaushale/Agent-WT
cd Agent-WT
cargo build --release --locked
```

The compiled executable is:

- Windows: `target\release\agentwt.exe`
- Linux: `target/release/agentwt`

Release archives use these names:

```text
agentwt-<version>-x86_64-pc-windows-msvc.zip
agentwt-<version>-x86_64-unknown-linux-gnu.tar.gz
SHA256SUMS
```

### Windows installation for beginners

Open **PowerShell** or **Windows Terminal** normally. Administrator mode is not required.

Run each command below separately. If you built from source and PowerShell is open in the repository directory, set the source file with:

```powershell
$AgentwtSourceFile = (Resolve-Path ".\target\release\agentwt.exe").Path
```

If you downloaded `agentwt.exe`, provide its actual downloaded location instead:

```powershell
$AgentwtSourceFile = "$env:USERPROFILE\Downloads\agentwt.exe"
```

Confirm that Windows can find the source file:

```powershell
Test-Path -LiteralPath $AgentwtSourceFile
```

This must print `True`. If it prints `False`, correct `$AgentwtSourceFile` before continuing.

Choose the permanent per-user installation folder:

```powershell
$AgentwtInstallFolder = "$env:LOCALAPPDATA\Programs\agentwt"
```

Create the folder and copy the executable:

```powershell
New-Item -ItemType Directory -Force -Path $AgentwtInstallFolder | Out-Null
```

```powershell
Copy-Item -LiteralPath $AgentwtSourceFile -Destination "$AgentwtInstallFolder\agentwt.exe" -Force
```

Confirm the installed copy exists:

```powershell
Test-Path -LiteralPath "$AgentwtInstallFolder\agentwt.exe"
```

This must also print `True`.

Add the installation folder to the permanent user `PATH`. These commands intentionally avoid a multiline `if/elseif` statement, so they can safely be pasted one at a time:

```powershell
$AgentwtUserPath = [Environment]::GetEnvironmentVariable("Path", "User")
```

```powershell
$AgentwtPathFolders = @($AgentwtUserPath -split ";" | Where-Object { $_ -and $_ -ne $AgentwtInstallFolder })
```

```powershell
$AgentwtNewPath = (@($AgentwtPathFolders) + $AgentwtInstallFolder) -join ";"
```

```powershell
[Environment]::SetEnvironmentVariable("Path", $AgentwtNewPath, "User")
```

The last command normally prints nothing. That is expected.

Make the command available in the PowerShell window that is already open:

```powershell
$env:Path = "$AgentwtInstallFolder;$env:Path"
```

Verify the installation:

```powershell
agentwt --version
```

Expected output:

```text
agentwt 0.1.0
```

Also verify the help screen:

```powershell
agentwt --help
```

Close PowerShell completely, open a new PowerShell window, and run `agentwt --version` again. If it still works, the permanent `PATH` installation is complete.

#### Windows installation troubleshooting

- **`› is not recognized`:** the `›` prompt character was copied. Run the command again without it.
- **`elseif is not recognized`:** parts of a multiline `if/elseif` statement were pasted separately. Use the four single-line `PATH` commands above instead.
- **`Test-Path` prints `False`:** `$AgentwtSourceFile` does not point to the downloaded or compiled executable.
- **`agentwt is not recognized`:** run `$env:Path = "$AgentwtInstallFolder;$env:Path"`, or close and reopen PowerShell after saving the user `PATH`.
- **Access denied:** do not copy the executable into `C:\Windows\System32`. Use `%LOCALAPPDATA%\Programs\agentwt`, which belongs to the current user.

To see which executable Windows will run:

```powershell
Get-Command agentwt
```

### Linux installation for beginners

Open a terminal in the repository after building, or extract the downloaded Linux archive. Create a personal binary directory:

```bash
mkdir -p "$HOME/.local/bin"
```

Install the compiled binary:

```bash
install -m 755 target/release/agentwt "$HOME/.local/bin/agentwt"
```

If you downloaded a release, replace `target/release/agentwt` with the path to the extracted `agentwt` file.

Make it available in the current terminal:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

Verify it:

```bash
agentwt --version
agentwt --help
```

To make the `PATH` change permanent, add this line to the startup file used by your shell, such as `~/.profile`, `~/.bashrc`, or `~/.zshrc`:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

Then close and reopen the terminal.

### Verify a downloaded release

Compare downloaded files with `SHA256SUMS` before installation.

Windows PowerShell:

```powershell
Get-FileHash .\agentwt-*.zip -Algorithm SHA256
Get-Content .\SHA256SUMS
```

Linux:

```bash
sha256sum --check SHA256SUMS
```

### Optional global configuration

The executable works with built-in defaults immediately. To create one user configuration shared by all repositories, first change into any Git repository and run:

```console
agentwt init --global --dry-run
agentwt init --global
```

The generated configuration uses `default_agent = "auto"`: Codex is selected when installed, with Claude as the fallback. `init --global` must be executed inside a Git repository because initialization also validates the repository and installed integrations.

## Quick start

Run these commands from inside the Git repository you want to manage.

### 1. Inspect initialization

```console
agentwt init --dry-run
```

This reports the repository, Git common directory, current platform, configured terminal, configured agents, and the configuration file it would create.

### 2. Create repository configuration

```console
agentwt init
```

This creates `.agentwt.toml` in the main worktree. It never overwrites an
existing file, so running it twice is safe. To create user configuration
instead, use:

```console
agentwt init --global
```

`init --global` still needs to be run from a Git repository because initialization also validates the current repository and integrations.

### 3. Start a session

```console
agentwt start auth-refactor
```

This creates:

- Branch `agent/auth-refactor` from the current branch's committed `HEAD`.
- Worktree `../.<repository-name>.agentwt/auth-refactor`.
- A managed session record.
- A new terminal window running the configured agent.

To create the worktree without opening a terminal:

```console
agentwt start auth-refactor --no-launch
```

Forward arguments to the agent after `--`:

```console
agentwt start auth-refactor -- --model opus --permission-mode plan
```

Every forwarded value remains a separate process argument. No shell command string is generated.

### 4. Inspect sessions

```console
agentwt list --status
```

Include unmanaged Git worktrees:

```console
agentwt list --all --status
```

Machine-readable output:

```console
agentwt list --json --all --status
```

### 5. Synchronize a session

```console
agentwt sync auth-refactor
```

This fetches the recorded remote and rebases the clean session branch onto `<remote>/<base-branch>`.

### 6. Review what the agent changed

```console
agentwt diff auth-refactor --stat
agentwt diff auth-refactor --name-only
agentwt logs auth-refactor --lines 50
```

`diff` is measured against the session's recorded base branch and includes untracked files, which is what an agent usually produces first. `logs` shows the supervisor lifecycle: launch, PID, and exit code.

### 7. Merge when it looks right

```console
agentwt merge auth-refactor --into main --preview
agentwt merge auth-refactor --into main
```

The preview uses `git merge-tree --write-tree` and touches nothing. The merge itself is local only and refuses to run if `main` is dirty or the agent is still working.

### 8. Clean up when merged

```console
agentwt cleanup auth-refactor --dry-run
agentwt cleanup auth-refactor --yes
```

Normal cleanup removes the worktree and deletes the session branch only after confirming that the worktree is clean, inactive, not in the middle of another Git operation, and merged into its recorded base.

> Want to run 10 agents in parallel? Jump to [Build a portfolio with 10 Pi agents](#build-a-portfolio-with-10-pi-agents).

## Build a portfolio with 10 Pi agents

This is a complete, real-world example. You will create a portfolio website by running 10 Pi agents in parallel, each owning a different part of the site.

> **Important:** `agentwt` gives each agent its own branch and folder. It does **not** merge the branches for you. You will merge them with Git at the end. If two agents edit the same file, you will get a merge conflict. The workflow below avoids that by assigning each agent its own files.

### What you will build

A one-page portfolio with these sections:

1. Hero
2. About
3. Projects
4. Skills
5. Experience
6. Contact
7. Notes
8. Testimonials
9. SEO metadata
10. Theme tokens

Each agent owns one section and its files.

### Step 0 — Create the project

```console
mkdir portfolio
cd portfolio
git init -b main
```

Create a minimal foundation. For example, a plain HTML/CSS/JS site:

```console
mkdir -p src/sections src/data src/styles public
```

Create `index.html`, `src/main.js`, `src/styles/tokens.css`, and a first commit:

```console
git add .
git commit -m "scaffold portfolio"
```

If you prefer React + Vite:

```console
npm create vite@latest . -- --template react-ts
npm install
git add .
git commit -m "scaffold portfolio"
```

> **Tip:** If you use Node, each worktree needs its own `node_modules`. Use `pnpm` to share the package store and make installs much faster.

> **Note:** The examples below use React + Vite file names (`.tsx`). If you use plain HTML/CSS/JS, replace `src/sections/Hero.tsx` with `src/sections/hero.html` and `Hero.css` with `hero.css`, and adjust the imports.

### Step 1 — Write the design spec

Create `design.md` and commit it. Every agent reads it.

```markdown
# Portfolio design

- Dark background, light text.
- Accent color: #4cc2ff.
- Font: system-ui.
- Max width: 1100px.
- Section order: hero, about, projects, skills, experience, contact, notes, testimonials.
- Each section exports a default component.
- Do not edit files outside your assigned list.
```

### Step 2 — Assign file ownership

| Agent | Owns | Must not edit |
|---|---|---|
| `hero` | `src/sections/Hero.tsx`, `Hero.css` | `App.tsx`, `package.json` |
| `about` | `src/sections/About.tsx`, `About.css` | `App.tsx`, `package.json` |
| `projects` | `src/sections/Projects.tsx`, `src/data/projects.ts` | `App.tsx`, `package.json` |
| `skills` | `src/sections/Skills.tsx`, `src/data/skills.ts` | `App.tsx`, `package.json` |
| `experience` | `src/sections/Experience.tsx`, `src/data/experience.ts` | `App.tsx`, `package.json` |
| `contact` | `src/sections/Contact.tsx`, `src/lib/contact.ts` | `App.tsx`, `package.json` |
| `notes` | `src/sections/Notes.tsx`, `src/data/notes.ts` | `App.tsx`, `package.json` |
| `testimonials` | `src/sections/Testimonials.tsx`, `src/data/testimonials.ts` | `App.tsx`, `package.json` |
| `seo` | `src/lib/seo.ts`, `public/robots.txt`, `public/sitemap.xml` | `App.tsx`, `package.json` |
| `theme` | `src/styles/tokens.css`, `src/styles/theme.css` | `App.tsx`, `package.json` |

**Shared files** (`App.tsx`, `package.json`, `vite.config.ts`, global CSS) should be owned by you or one foundation agent. Do not let 10 agents edit them.

A good trick: use Vite's `import.meta.glob` so each agent only adds its own file and nobody edits a shared import list:

```tsx
const sections = import.meta.glob('./sections/*.tsx', { eager: true })
```

### Step 3 — Create 10 sessions

```console
for name in hero about projects skills experience contact notes testimonials seo theme; do
  agentwt start "$name" --agent pi --no-launch
done
```

PowerShell:

```powershell
$names = "hero","about","projects","skills","experience","contact","notes","testimonials","seo","theme"
foreach ($name in $names) {
  agentwt start $name --agent pi --no-launch
}
```

This creates 10 branches and 10 worktrees:

```text
agent/hero
agent/about
...
agent/theme
```

Check them:

```console
agentwt list --status
```

### Step 4 — Launch 10 Pi agents

```console
for name in hero about projects skills experience contact notes testimonials seo theme; do
  agentwt open "$name" --agent
done
```

PowerShell:

```powershell
$names = "hero","about","projects","skills","experience","contact","notes","testimonials","seo","theme"
foreach ($name in $names) {
  agentwt open $name --agent
}
```

This opens 10 terminal windows, each running Pi inside its own worktree.

### Step 5 — Give each agent a prompt

Example for the hero agent:

```console
agentwt open hero --agent -- "You own only src/sections/Hero.tsx and src/sections/Hero.css. Build a hero section for a developer portfolio. Use the design tokens in src/styles/tokens.css. Do not edit App.tsx, package.json, or any other section. Export a default React component named Hero."
```

Repeat for each agent. Keep the prompt short and specific:

- what to build,
- which files it owns,
- which files it must not touch,
- what to export,
- how to verify.

### Step 6 — Monitor

```console
agentwt list --status
agentwt snapshot --pr
```

Or use the UI:

```console
agentwt serve --open
```

- **Worktrees** tab: status, clean/dirty, ahead/behind.
- **Agents** tab: Pi is the top adapter.
- **PR** button: PR/MR status.
- **Agent** button: reopen Pi in a worktree.
- **Sync** button: rebase onto base.
- **Cleanup** button: remove after merge.

### Step 7 — Commit in each worktree

`agentwt` does not commit. Each agent may commit, but verify:

```console
cd ../.portfolio.agentwt/hero
git status
git add .
git commit -m "feat: hero section"
```

Repeat for all 10.

### Step 8 — Merge sequentially

Preview every merge first. This uses `git merge-tree`, so it cannot break your working tree:

```console
agentwt merge hero --into main --preview
agentwt merge about --into main --preview
```

Then merge one at a time, checking the diff before each one:

```console
agentwt diff hero --stat
agentwt merge hero --into main
agentwt merge about --into main
```

`agentwt merge` refuses to run when `main` has uncommitted changes or the agent is still working. That refusal is a feature: it stops you from merging on top of half-finished work.

If you prefer a separate integration branch, create it and point `--into` at it:

```console
cd ../portfolio
git switch -c portfolio/integration
cd -

agentwt merge hero --into portfolio/integration
agentwt merge about --into portfolio/integration
agentwt merge projects --into portfolio/integration
agentwt merge skills --into portfolio/integration
agentwt merge experience --into portfolio/integration
agentwt merge contact --into portfolio/integration
agentwt merge notes --into portfolio/integration
agentwt merge testimonials --into portfolio/integration
agentwt merge seo --into portfolio/integration
agentwt merge theme --into portfolio/integration
```

When they are all in, merge the integration branch into `main`:

```console
cd ../portfolio
git switch main
git merge --no-ff portfolio/integration
cd -
```

If a conflict appears, resolve it in the target worktree:

```console
cd ../portfolio
git status
# edit the conflicted files, keeping what both branches intended
git add .
git commit
```

Or abandon just that merge:

```console
git merge --abort
```

Do not start the next merge until the current one is finished or aborted.

### Step 9 — Test and build

```console
npm install
npm run build
npm run dev
```

Open the site, check every section, fix integration issues.

### Step 10 — Clean up

After merging:

```console
for name in hero about projects skills experience contact notes testimonials seo theme; do
  agentwt cleanup "$name" --yes
done
```

PowerShell:

```powershell
$names = "hero","about","projects","skills","experience","contact","notes","testimonials","seo","theme"
foreach ($name in $names) {
  agentwt cleanup $name --yes
}
```

### Using the UI instead of the CLI

1. Start the web UI:

   ```console
   agentwt serve --open
   ```

2. Click **Batch** and paste one session per line:

   ```text
   hero: build the hero section with a headline and CTA
   about: build the about page
   projects: build the projects grid
   skills: build the skills section
   experience: build the experience timeline
   contact: build the contact form
   notes: build the notes list
   testimonials: build the testimonials grid
   seo: add meta tags and Open Graph images
   theme: add the shared design tokens and CSS variables
   ```

3. Choose `pi` as the agent and click **Create 10 sessions**.
4. Each row appears with its own status. Click **Agent** to reopen Pi.
5. Open the **Diff** tab to review what an agent changed before merging.
6. Select a row, click **Merge**, choose `main`, then **Preview merge**.
7. If it merges cleanly, click **Merge locally**. The merge is local only.
8. Push is a separate button. Nothing is published automatically.

Batch create runs `agentwt start` once per line and reports each result separately, so one bad name does not stop the rest.

### Why conflicts still happen

Even with file ownership, conflicts can happen if:

- two agents edit the same shared file,
- two agents edit the same data file,
- one agent reformats a file another agent changed,
- `package.json` or the lockfile is edited by multiple agents.

To reduce risk:

- keep shared files under one owner,
- use `import.meta.glob` instead of editing `App.tsx`,
- use CSS modules or per-section CSS,
- do not let agents run `npm install` or edit `package.json`,
- merge one branch at a time,
- review each diff before merging.

### Reality check

10 agents can save time, but:

- API rate limits and cost apply.
- Each Node worktree may need its own `npm install`.
- Agents may make inconsistent design choices.
- Agents may ignore file ownership.
- Integration and QA are still human work.
- `agentwt` does not resolve conflicts for you.
- `agentwt` never pushes automatically.

If you want a true one-click “10 agents” workflow, you still need to write 10 prompts and merge 10 branches.

## How sessions are laid out

For a main repository at:

```text
C:\Users\User\src\payments       # Windows
/home/user/src/payments            # Linux
```

the default container is:

```text
C:\Users\User\src\.payments.agentwt
/home/user/src/.payments.agentwt
```

The naming formulas are:

```text
container = <main-repository-parent>/.<repository-name>.agentwt
worktree  = <container>/<session-name>
branch    = agent/<session-name>
```

The container is removed automatically only when cleanup leaves it empty.

Session names should be simple slugs such as `auth-refactor`, `issue_42`, or `test-hardening`. Names containing path separators, control characters, `..`, unsafe Git-ref characters, trailing dots/spaces, or Windows reserved device names are rejected.

## Common workflows

### Complete parallel-development workflow

The following example uses three Codex agents to develop sorting, searching, and tree features independently. Run `agentwt` commands from the main repository unless a step explicitly says otherwise.

First, confirm that the main checkout contains a committed starting point:

```console
git status
git add -A
git commit -m "Save project before parallel agent work"
```

Create three isolated sessions:

```console
agentwt start sorting --agent codex
agentwt start searching --agent codex
agentwt start trees --agent codex
agentwt list --status
```

`start` creates a new branch and worktree. Do not use it to restart an existing session. If a terminal was closed while its worktree still exists, reopen it instead:

```console
agentwt open sorting --agent
agentwt open searching --agent
agentwt open trees --agent
```

Open a normal shell in an existing worktree without launching its agent:

```console
agentwt open sorting
```

Each agent should test and commit its work on its own branch before integration. From the corresponding worktree, use the project's normal verification commands and create a commit:

```console
npm test
npm run lint
npm run build
git add -A
git commit -m "Implement sorting algorithms and visualizer"
```

Repeat that step in the searching and trees worktrees with appropriate commit messages. A clean main checkout does not prove that linked worktrees are committed. Inspect all branch-only commits from the main checkout:

```console
git log --oneline main..agent/sorting
git log --oneline main..agent/searching
git log --oneline main..agent/trees
```

If a merge says `Already up to date` but an agent visibly changed files, inspect that agent's worktree. The changes are probably uncommitted:

```console
git -C "../.AlgoVisualizer.agentwt/sorting" status --short
```

After all agent work is committed, merge one branch at a time. Preview each merge before running it:

```console
agentwt merge sorting --into main --preview
agentwt merge sorting --into main

agentwt merge searching --into main --preview
agentwt merge searching --into main

agentwt merge trees --into main --preview
agentwt merge trees --into main
```

`agentwt merge` never runs on its own, never resolves conflicts, and never pushes. Keeping integration explicit prevents an agent session from unexpectedly changing `main`.

Plain Git works identically if you prefer it:

```console
git switch main
git merge --no-ff agent/sorting -m "Merge sorting algorithms"
```

The difference is that `agentwt merge` also verifies the target worktree is clean, refuses while an agent is still running, and can preview conflicts first.

If a merge reports conflicts, do not begin the next merge. Inspect and resolve the current operation first:

```console
git status
# edit each unmerged file and preserve the intended changes from both branches
git add -A
git commit
```

To abandon only the current unfinished merge and return to the state before it began:

```console
git merge --abort
```

After all merges, verify the combined application and push the main branch when a remote is configured:

```console
npm test
npm run lint
npm run build
git push origin main
```

Finally, preview and remove the finished sessions:

```console
agentwt cleanup sorting --dry-run
agentwt cleanup sorting --yes
agentwt cleanup searching --yes
agentwt cleanup trees --yes
```

Cleanup removes the linked worktree and its `agent/<name>` branch. Code already merged into `main` remains in `main`.

### Test multiple web worktrees on different localhost ports

Each worktree is a separate project directory, so install its dependencies separately. For a Vite project, open one ordinary terminal per session and give each development server a unique port:

```console
agentwt open sorting
# in the new sorting terminal
npm install
npm run dev -- --port 5173 --strictPort
```

```console
agentwt open searching
# in the new searching terminal
npm install
npm run dev -- --port 5174 --strictPort
```

```console
agentwt open trees
# in the new trees terminal
npm install
npm run dev -- --port 5175 --strictPort
```

The three versions are then available independently at:

| Session | URL |
|---|---|
| Sorting | `http://localhost:5173` |
| Searching | `http://localhost:5174` |
| Trees | `http://localhost:5175` |

Press `Ctrl+C` in each development-server terminal to stop it. `agentwt stop <name>` supervises the recorded coding-agent process; it does not manage unrelated development servers launched from a separate shell.

### Start when only generated or ignored files are present

The source safety check covers tracked and untracked files. Ignored files are excluded, so common generated entries such as `node_modules/`, `dist/`, and `*.tsbuildinfo` do not block `start`.

If you want to inspect ignored content anyway:

```console
git status --short
git status --short --ignored
```

Short-status markers have these meanings:

| Marker | Meaning |
|---|---|
| `M` | Modified tracked file |
| `??` | Untracked file |
| `!!` | Ignored file |

Uncommitted source changes are not copied into the new worktree, so commit meaningful source changes before starting a session. Use `--allow-dirty` only when you intentionally want to start from a source worktree that has tracked or untracked changes:

```console
agentwt start sorting --agent codex --allow-dirty
```

### Merge a finished session

```console
agentwt list --status
agentwt diff sorting --stat
agentwt merge sorting --into main --preview
agentwt merge sorting --into main
```

If the preview reports conflicts, fix them in the session worktree before merging rather than after:

```console
agentwt sync sorting          # rebase onto the latest base first
agentwt merge sorting --into main --preview
```

Rebasing onto the updated base resolves most conflicts while the change is still small and yours, which is much cheaper than resolving them in `main`.

### Merge several sessions in order

Merge one branch at a time and re-check the next preview each time. Each merge changes `main`, which can invalidate the previous preview:

```console
agentwt merge hero --into main --preview
agentwt merge hero --into main

agentwt merge about --into main --preview
agentwt merge about --into main
```

If `about` now conflicts because of what `hero` changed, sync and retry:

```console
agentwt sync about
agentwt merge about --into main --preview
```

### Review a session before merging

```console
agentwt diff sorting --name-only
agentwt diff sorting --stat
agentwt diff sorting
agentwt logs sorting --lines 50
```

`diff` includes untracked files, so files the agent created but never committed still show up. That matters because many agents finish without committing.

### Publish a merge

Merging and publishing are separate on purpose:

```console
agentwt merge sorting --into main
agentwt push sorting --into main
```

`push` publishes the target branch after the merge. The session branch stays local unless you push it explicitly too.

### Clean up after a local-only merge

Normal cleanup checks the session branch against its recorded `<remote>/<base>` reference. If the repository has no configured `origin`, or `main` was merged locally but not pushed, the remote reference may not exist even though the branch is an ancestor of local `main`.

Check local ancestry explicitly:

```console
git merge-base --is-ancestor agent/sorting main
```

Exit status `0` means the branch is contained in local `main`. The preferred solution for a repository with a remote is to push the base branch and then use normal cleanup:

```console
git push origin main
agentwt cleanup sorting --force-dirty --yes
```

For a deliberately local-only repository, after confirming the ancestry check returned `0`, bypass the unavailable remote check explicitly:

```console
agentwt cleanup sorting --force-dirty --force-unmerged --yes
```

In this specific situation, `--force-unmerged` authorizes bypassing remote verification; it does not imply that the branch failed the local ancestry check. `--force-dirty` is needed only when the worktree still contains generated, ignored, untracked, or modified content that will be deleted.

### Start from another base branch

```console
agentwt start payment-retry --base release/2026-q3
```

Detached `HEAD` is rejected unless `--base` is supplied explicitly.

### Use another remote

```console
agentwt start auth-refactor --remote upstream
agentwt sync auth-refactor --remote upstream
```

The selected remote and base are recorded with the session. Passing new values to `sync` updates the record after a successful rebase.

### Select another configured agent

```console
agentwt start pi-task --agent pi
agentwt start codex-review --agent codex
agentwt start claude-task --agent claude
agentwt start aider-task --agent aider
agentwt start cursor-task --agent cursor-agent
```

`agentwt` ships with built-in adapters for common CLI coding agents:

```text
pi, codex, claude, aider, cursor-agent, gemini, opencode, goose, amp,
copilot, qwen, crush, droid, openhands, gptme, aichat, mods, sgpt,
llm, fabric, open-interpreter
```

With `default_agent = "auto"`, `start` picks the installed adapter with the lowest `priority` number. Pi is preferred, then Codex, then Claude, then Aider, and so on. You can always force an adapter with `--agent`.

List what is configured and installed:

```console
agentwt agents
agentwt agents --found
agentwt agents --json
```

Any other CLI agent can be added under `[agents.<name>]` in configuration. See [Agent adapters](#agent-adapters).

### Override the terminal for one session

```console
agentwt start no-ui-task --terminal none
agentwt start konsole-task --terminal konsole
agentwt start windows-task --terminal windows-terminal
```

Valid terminal adapter names are `auto`, `konsole`, `windows-terminal`, `custom`, and `none`.

If terminal launch fails after creation, the valid worktree is preserved. Open it later with `agentwt open`, or change directory to the path printed by `start`.

### Reopen an existing session

Open the terminal's default shell:

```console
agentwt open auth-refactor
```

Run the session's recorded agent adapter:

```console
agentwt open auth-refactor --agent
agentwt open auth-refactor --agent -- --model sonnet
```

### Synchronize every managed session

Preview first:

```console
agentwt sync --all --dry-run
agentwt sync --all
```

Each remote is fetched once per batch. Active, dirty, detached, or mid-operation worktrees are refused before rebasing.

### Stop a running agent

Request graceful termination:

```console
agentwt stop auth-refactor
```

Force termination only when graceful shutdown is insufficient:

```console
agentwt stop auth-refactor --force
```

On Linux, graceful and forced stopping use `SIGTERM` and `SIGKILL` on the verified process group. On Windows, `_run` accepts a local named-pipe request; graceful stopping sends `CTRL_BREAK_EVENT`, while forced stopping terminates the Job Object and its child processes.

### Clean up merged sessions in a batch

```console
agentwt cleanup --merged --dry-run
agentwt cleanup --merged --yes
```

Sessions that do not meet normal cleanup conditions are skipped in `--merged` mode.

### Keep the branch after removing the worktree

```console
agentwt cleanup auth-refactor --keep-branch --yes
```

### Explicitly authorize exceptional cleanup

```console
agentwt cleanup auth-refactor --force-dirty --yes
agentwt cleanup auth-refactor --force-unmerged --yes
agentwt cleanup auth-refactor --force-dirty --force-unmerged --yes
```

These flags authorize different risks and are intentionally separate:

- `--force-dirty` permits forced removal of a worktree containing changes.
- `--force-unmerged` permits deletion of a branch not merged into the recorded base.

Always use `--dry-run` and inspect the worktree manually before using either option.

## Command reference

Commands, in workflow order:

| Stage | Commands |
|---|---|
| Set up | `init`, `doctor`, `agents` |
| Create | `start` |
| Inspect | `list`, `snapshot`, `diff`, `logs` |
| Work | `open`, `sync`, `stop` |
| Integrate | `merge`, `push` |
| Finish | `cleanup`, `forget` |
| Dashboard | `ui`, `serve` |
| Repair | `reconcile`, `gc`, `plan` |
| Shell | `completions` |

All commands accept the global options:

```text
--git <GIT>              Use a specific Git executable
--lock-timeout <SECONDS> Wait this long for a repository or session lock (default: 30)
```

Exit codes are stable and suitable for scripting:

| Code | Meaning |
|---|---|
| `0` | Success |
| `1` | General failure (I/O, Git, state, or a refused confirmation) |
| `2` | Invalid input or configuration (bad name, unknown adapter, bad config) |
| `3` | Safety check refused the operation |
| `4` | A required executable was not found on `PATH` |

Examples:

```console
agentwt --git "C:\Program Files\Git\cmd\git.exe" list
agentwt --git /usr/local/bin/git doctor
```

### `agentwt init`

```text
agentwt init [--global] [--dry-run] [--yes]
```

- Discovers the current repository and Git common directory.
- Reports platform integrations and whether configured agents are available.
- Writes repository configuration by default or user configuration with `--global`.
- Writes immediately. `init` only creates a file that does not exist, so it does not ask for confirmation; use `--dry-run` to preview. `--yes` is still accepted for compatibility.
- Does not overwrite an existing configuration file.

`init` requires a Git repository. If the directory is not one yet, create it
first:

```console
cd "3d game"
git init
git add .
git commit -m "initial commit"
agentwt init
```

A commit is not required for `init` itself, but `agentwt start` needs one.

### `agentwt start`

```text
agentwt start <NAME>
    [--base <REF>]
    [--remote <REMOTE>]
    [--agent <ADAPTER>]
    [--terminal <ADAPTER>]
    [--prompt <PROMPT>]
    [--no-launch]
    [--allow-dirty]
    [--dry-run]
    [-- <AGENT_ARGS>...]
```

Before mutation, `start` checks the session name, generated branch, source status, base commit, destination, registered Git worktrees, configuration, and collisions. The branch and directory are never reused automatically.

If the repository has no commits yet, `start` creates an initial commit (`git add -A` plus `git commit -m "initial commit"`) so the session has a base to branch from. `--dry-run` and `plan start` stay read-only and report the missing commit instead.

By default, tracked and untracked source changes cause refusal. Ignored files such as build output and dependency directories are excluded. `--allow-dirty` bypasses this source-worktree check; it does not copy arbitrary changes into the new worktree.

Creation and configuration-migration failures trigger rollback. Terminal-launch failure does not remove a successfully created worktree.

`--prompt` stores a first task for the agent and forwards it as the first argument, before any arguments from `--`:

```console
agentwt start hero --prompt "build the hero section with a headline and CTA"
agentwt start review --prompt "review the auth flow" -- --model opus
```

The prompt is stored on the session record, so `agentwt open hero --agent` reuses it. `agentwt start --dry-run` shows the resulting argument list.

### `agentwt list`

```text
agentwt list [--json] [--all] [--status] [--pr]
```

- Default output contains managed sessions.
- `--all` also includes registered external worktrees without adopting them.
- `--status` adds a `CLEAN` column showing whether each displayed worktree is clean.
- `--pr` refreshes pull/merge request status through `gh` or `glab` before printing.
- `--json` emits stable structured output suitable for scripts.

The table always includes a `STATUS` column (`created`, `running`, `closed`, `synced`, `external`). With `--status` it also includes `CLEAN`:

```text
NAME               KIND      BRANCH                   STATUS     CLEAN    PATH
auth-refactor      managed   agent/auth-refactor      created    clean    C:\src\.payments.agentwt\auth-refactor
```

When no sessions exist, `list` prints a hint instead of nothing.

Example JSON object:

```json
{
  "id": "3f2a9c1d4e5b6a7c8d9e0f12",
  "name": "auth-refactor",
  "managed": true,
  "platform": "windows",
  "branch": "agent/auth-refactor",
  "base": "main",
  "path": "C:\\src\\.payments.agentwt\\auth-refactor",
  "clean": true,
  "agent_status": "created",
  "agent": "codex",
  "head": "3a418982ce16fcd537b45238190a1fc1161b2d60",
  "ahead": 2,
  "behind": 0,
  "created_at": 1796987277,
  "last_sync_at": null,
  "last_result": "created",
  "pr": {
    "provider": "github",
    "number": 42,
    "title": "Add authentication",
    "state": "open",
    "url": "https://github.com/owner/repo/pull/42",
    "checks": "passing",
    "review": "approved",
    "mergeable": "mergeable"
  },
  "pr_reason": null
}
```

### `agentwt open`

```text
agentwt open <NAME> [--agent] [-- <AGENT_ARGS>...]
```

Without `--agent`, opens the recorded worktree in the session's recorded terminal's default shell. With `--agent`, runs the recorded adapter through the internal `_run` process supervisor. Arguments passed to `start` after `--` are stored with the session and reused by `open --agent` unless new arguments are supplied.

### `agentwt sync`

```text
agentwt sync [<NAME> | --all]
    [--base <BRANCH>]
    [--remote <REMOTE>]
    [--dry-run]
```

Synchronization performs:

```text
git fetch -- <remote>
git rebase <remote>/<base>
```

It never auto-stashes, merges, resets, pushes, or force-pushes. State is persisted after each session, so a conflict in one session does not discard the synchronization already completed for earlier sessions.

If a rebase conflicts, Git's recoverable state is left in the worktree:

```console
git status
# resolve files
git add <resolved-files>
git rebase --continue
```

To abandon the rebase:

```console
git rebase --abort
```

### `agentwt merge`

```text
agentwt merge <NAME> [--into <BRANCH>] [--preview]
```

Merges the session branch into a target branch inside the worktree where that target is checked out. The default target is the session's recorded base branch.

`--preview` runs:

```text
git merge-tree --write-tree --name-only <target> <branch>
```

Exit code 0 means the merge is clean and prints `merges cleanly` plus the written tree. Exit code 1 means conflicts, and the conflicting paths are printed. Nothing in the working tree changes.

A real merge runs:

```text
git merge --no-ff -m "Merge branch '<branch>' into <target>" <branch>
```

It is refused when:

| Condition | Reason |
|---|---|
| Target branch does not exist | Nothing to merge into |
| Target branch is not checked out in a worktree | The merge would need a working tree |
| Target worktree is dirty | Uncommitted work would be mixed in |
| Session agent is still running | The branch may be mid-edit |
| Another merge is already in progress | Git cannot start a second one |
| `git merge-tree` is unavailable | Git older than 2.38; only affects `--preview` |

On conflict the merge is **left in place**. agentwt prints the conflicted paths and the worktree to resolve them in. It never aborts, resolves, or force-pushes.

agentwt never pushes. Merging and publishing are separate commands by design.

### `agentwt push`

```text
agentwt push <NAME> [--into <BRANCH>] [--remote <REMOTE>]
```

Pushes explicitly, and only when the session agent is not running. There is no force-push path.

### `agentwt logs`

```text
agentwt logs <NAME> [--lines <COUNT>] [--path]
```

Prints the trailing supervisor log lines: launch, agent PID, exit code, and runner failures. `--path` prints the log file location in the agentwt state directory. Agent output itself goes to the terminal the agent was launched in.

### `agentwt diff`

```text
agentwt diff <NAME> [--stat | --name-only]
```

Shows the session worktree's changes against its recorded base branch, including **untracked files**. Agents create new files constantly, so excluding untracked files would hide most of their work.

### `agentwt stop`

```text
agentwt stop <NAME> [--force]
```

The recorded PID and platform process identity are verified before signaling, reducing the risk of acting on a reused PID. `--force` escalates to the platform's force-termination mechanism.

### `agentwt cleanup`

```text
agentwt cleanup <NAME>
    [--keep-branch]
    [--force-unmerged]
    [--force-dirty]
    [--yes]
    [--dry-run]

agentwt cleanup --merged [--yes] [--dry-run]
agentwt cleanup --prune-orphans --yes [--dry-run]
```

Mutation requires `--yes`. Normal cleanup requires a managed, inactive, clean worktree with no in-progress Git operation and a branch merged into its recorded remote/base.

If the recorded worktree no longer exists (for example, it was removed with `git worktree remove`), `cleanup` drops the stale session record instead of failing. If the worktree is removed but the branch cannot be deleted, the branch is kept and the session record is still dropped so state never points at a missing worktree. Use `agentwt forget` when you want to drop only the record and leave the branch untouched.

`--prune-orphans` runs Git worktree pruning. It repairs Git metadata only; it does not adopt external worktrees.

### `agentwt forget`

```text
agentwt forget <NAME> [--yes]
```

Drops a session record from agentwt's state without touching Git or the filesystem. Use it when a worktree was removed outside agentwt and the record is left behind. It refuses while the agent is running or while the recorded worktree still exists; use `agentwt cleanup` in that case. The session branch is left untouched.

### `agentwt doctor`

```text
agentwt doctor [--repair] [--yes]
```

Checks the repository, configured terminal and agents, recorded worktree paths, Git worktree inventory, stale runner records, desktop-session hints on Linux, and long-path configuration on Windows.

The default operation is read-only. `--repair` requires `--yes` and prunes stale Git worktree metadata. A non-zero exit status means one or more required integrations or managed records need attention.

### `agentwt agents`

```text
agentwt agents [--json] [--found]
```

Lists every configured agent adapter with its executable, priority, aliases, and whether it is installed.

- `--found` hides adapters whose executable is not on `PATH`.
- `--json` emits structured output including the resolved executable path.
- Built-in adapters are available without configuration.
- Add any CLI agent under `[agents.<name>]` in `.agentwt.toml`.

### `agentwt snapshot`

```text
agentwt snapshot [--pr]
```

Emits one JSON document containing repository information, managed and external worktrees, configured agents, and the doctor report. This is the same data the TUI and local web UI consume.

- Read-only: no state, Git, or filesystem changes are made.
- `--pr` refreshes pull/merge request status through `gh` or `glab` before emitting the snapshot.
- Missing PR tooling is reported per worktree in `pr_reason` instead of failing the command.

### `agentwt ui`

```text
agentwt ui
```

Opens an interactive terminal dashboard for the current repository. It refreshes every second and shows sessions, branches, ahead/behind counts, agent status, PR/MR status, configured agents, doctor results, and repository health. The layout adapts to the terminal width: narrow terminals stack the session list above the details panel instead of squeezing both side by side.

Key bindings:

| Key | Action |
|---|---|
| `1`–`3`, `Tab` | Switch view |
| `j`/`k`, arrows | Move selection |
| `PgUp`/`PgDn` | Scroll the details, doctor, help, or output panel |
| `Home`/`End` | Jump to the top or bottom |
| `r` | Refresh snapshot |
| `p` | Refresh PR/MR status |
| `n` | New session |
| `o` | Open selected worktree |
| `a` | Open selected with its agent |
| `y` | Sync selected |
| `x` | Stop selected agent |
| `d` | Remove the worktree and branch (`cleanup --discard`) |
| `f` | Discard the session, or forget a record whose worktree is gone |
| `R` | Reconcile |
| `G` | GC |
| `D` | Doctor repair |
| `?` | Help |
| `q` | Quit |

Mutating actions run the same `agentwt` commands in a subprocess, so their output is captured instead of corrupting the screen. Destructive actions ask for confirmation.

### `agentwt serve`

```text
agentwt serve [--port 7878] [--host 127.0.0.1] [--open] [--token TOKEN]
              [--allow-origin ORIGIN]...
agentwt serve --status
```

Starts the local web dashboard and JSON API.

- Binds to `127.0.0.1` by default.
- Generates a random access token unless `--token` is supplied.
- Prints a URL containing the token; API calls must send it in the `X-Agentwt-Token` header.
- `--open` launches the default browser.
- `--allow-origin` permits an extra browser origin to call the API, repeatable. Needed only when a separate dev server proxies to the API, such as Vite on `http://localhost:5173`.
- `--status` prints the URL of every server that is still running, then exits. It works from any directory, including outside a repository, so a lost token is always recoverable.
- The React frontend is embedded in the binary; no Node runtime is required.
- Every API request needs the token. Requests are also checked against the page `Origin`.
- Mutating endpoints shell out to the same `agentwt` commands, so the UI can never do something the CLI cannot.

Frontend stack: React 19, TypeScript, Vite, Tailwind CSS, shadcn/ui, Radix primitives, TanStack Query, GSAP, Lucide icons, Geist and Geist Mono. Sessions poll every 2 seconds while an agent is running and every 10 seconds when idle.

API endpoints:

| Method | Path | Purpose |
|---|---|---|
| `GET` | `/api/health` | Liveness check |
| `GET` | `/api/snapshot` | Repository, worktrees, agents, doctor |
| `GET` | `/api/pr` | Refresh PR/MR status |
| `GET` | `/api/worktrees/{name}/logs` | Recent supervisor log lines (`?lines=200`) |
| `GET` | `/api/worktrees/{name}/logs/download` | Full log as `text/plain` |
| `GET` | `/api/worktrees/{name}/diff` | Stat, patch, and changed files |
| `POST` | `/api/actions/start` | Create a session (accepts `prompt`) |
| `POST` | `/api/actions/batch-start` | Create several sessions, reporting each |
| `POST` | `/api/actions/merge/preview` | Preview conflicts with `merge-tree` |
| `POST` | `/api/actions/merge` | Merge locally |
| `POST` | `/api/actions/push` | Push a branch |
| `POST` | `/api/actions/open` | Open a worktree |
| `POST` | `/api/actions/sync` | Sync a session |
| `POST` | `/api/actions/stop` | Stop an agent |
| `POST` | `/api/actions/cleanup` | Remove a worktree and branch |
| `POST` | `/api/actions/forget` | Drop a stale record |
| `POST` | `/api/actions/reconcile` | Reconcile state |
| `POST` | `/api/actions/gc` | Drop stale records and prune |
| `POST` | `/api/actions/doctor` | Run or repair doctor |

### `agentwt reconcile`

```text
agentwt reconcile [--drop-stale] [--prune] [--yes] [--dry-run]
```

Compares agentwt's state with `git worktree list` and the filesystem. It reports stale runner records, session records whose worktree is missing, and unmanaged directories in the worktree container.

- `--drop-stale` removes session records whose worktree no longer exists. The branch is left untouched.
- `--prune` runs `git worktree prune` to repair stale Git metadata.
- Mutating flags require `--yes`; `--dry-run` previews every change.
- Without flags, the command is read-only.

### `agentwt gc`

```text
agentwt gc [--yes] [--dry-run]
```

Shorthand for `agentwt reconcile --drop-stale --prune`. Use it after a crash or after removing worktrees outside agentwt.

### `agentwt plan`

```text
agentwt plan start <NAME> [START OPTIONS]
agentwt plan sync [<NAME> | --all] [SYNC OPTIONS]
agentwt plan cleanup <NAME> [CLEANUP OPTIONS]
```

Prints a structured JSON plan for the matching command without changing state, Git, or the filesystem. The plan includes the branch, base commit, worktree path, selected agent and terminal, files that would be migrated, and the ordered actions. Use it in scripts or before an exceptional `--yes` operation.

### `agentwt completions`

```text
agentwt completions <bash|elvish|fish|powershell|zsh>
```

Examples:

```powershell
agentwt completions powershell | Out-String | Invoke-Expression
```

```bash
agentwt completions bash > ~/.local/share/bash-completion/completions/agentwt
agentwt completions zsh > ~/.zfunc/_agentwt
agentwt completions fish > ~/.config/fish/completions/agentwt.fish
```

Persist completions using the location recommended by your shell and operating system.

## Configuration

Configuration precedence, from highest to lowest, is:

1. Command-line options.
2. `<main-worktree>/.agentwt.toml`.
3. Platform user configuration.
4. Built-in defaults.

User configuration locations:

| Platform | Path |
|---|---|
| Windows | `%APPDATA%\agentwt\config.toml` |
| Linux with XDG | `$XDG_CONFIG_HOME/agentwt/config.toml` |
| Linux fallback | `$HOME/.config/agentwt/config.toml` |

### Full example

```toml
branch_prefix = "agent/"
default_agent = "auto"
default_remote = "origin"

[terminal]
kind = "auto"

[platform.windows]
worktree_root = "../.${repo_name}.agentwt"

[platform.linux]
worktree_root = "../.${repo_name}.agentwt"

[agents.codex]
executable = "codex"
args = []
priority = 10

# Add any CLI agent:
[agents.my-agent]
executable = "my-agent"
args = ["--flag"]
env = { MY_AGENT_MODEL = "fast" }
workdir = "packages/app"
priority = 50
aliases = ["mine"]
detect = ["my-agent", "my-agent-cli"]

[agents.my-agent.platform.windows]
executable = "my-agent.exe"
args = ["--flag"]

[agents.my-agent.platform.linux]
executable = "my-agent"
args = ["--flag"]
```

Logical worktree patterns use `/`. `${repo_name}` expands to the main repository directory name, after which the path is converted to the native platform representation.

### Custom terminal adapter

```toml
[terminal]
kind = "custom"

[terminal.custom]
executable = "kitty"
args = [
  "--directory",
  "{worktree}",
  "agentwt",
  "_run",
  "{session_id}"
]
```

Available placeholders are:

| Placeholder | Meaning |
|---|---|
| `{worktree}` | Native worktree path |
| `{name}` | Session name/title |
| `{session_id}` | Internal managed session ID |

Each template entry becomes exactly one argument. Placeholder expansion never splits an argument and never invokes a shell.

If the configured terminal executable is missing, `start` preserves the created worktree and prints recovery instructions. It does not silently choose another terminal.

### Agent adapters

Any CLI agent can be used. Built-in adapters cover common tools; add or override adapters under `[agents.<name>]`.

```toml
[agents.my-agent]
executable = "my-agent"            # command or path
args = ["--flag"]                  # applied before forwarded arguments
env = { MY_AGENT_MODEL = "fast" }  # environment for the agent process
workdir = "packages/app"           # optional subdirectory inside the worktree
priority = 50                      # lower wins during auto-detection
aliases = ["mine"]                 # accepted by --agent
detect = ["my-agent", "my-agent-cli"] # extra executable names to try
```

Fields:

| Field | Meaning |
|---|---|
| `executable` | Command name or path. Required. |
| `args` | Arguments applied before arguments forwarded after `--`. |
| `env` | Environment variables applied to the agent process. |
| `workdir` | Optional relative directory inside the worktree. Must not escape it. |
| `priority` | Lower numbers are preferred by `default_agent = "auto"`. |
| `aliases` | Alternative names accepted by `--agent`. |
| `detect` | Additional executable names to try when `executable` is not found. |
| `platform.linux` / `platform.windows` | Per-platform `executable`, `args`, `env`, and `workdir` overrides. |

Arguments and environment values support these placeholders:

| Placeholder | Meaning |
|---|---|
| `{worktree}` | Native worktree root |
| `{cwd}` | Alias for `{worktree}` |

Configured arguments are applied first, followed by arguments forwarded after `--` on `start` or `open`. Each value remains a separate process argument; no shell command string is generated.

Executables are resolved using native `PATH` behavior. On Windows, `.exe`, `.cmd`, and `.bat` candidates are recognized. Unsafe control characters in arguments forwarded to command shims are rejected.

Use `agentwt agents` to see every configured adapter, its priority, aliases, and whether it is installed. Use `agentwt agents --json` for scripts.

### Pull request status

`agentwt list --pr`, `agentwt snapshot --pr`, and the TUI's `p` key look up pull/merge request status for each managed session.

- GitHub repositories use the `gh` CLI.
- GitLab repositories use the `glab` CLI.
- No tokens are read or stored by agentwt; the CLIs use their own authentication.
- If the CLI is missing, unauthenticated, or the remote is unsupported, the worktree still appears with a `pr_reason` explaining why status is unavailable.
- Branch, ahead/behind, and last-commit data remain available without `gh` or `glab`.

PR status is cached for 30 seconds per session so polling does not repeatedly invoke the CLI.

The web UI's **PR** tab shows the number, title, state, URL, checks, review decision, mergeability, base and head branches, and last update time. The TUI shows the same cached data in its PR column.

### Merge preview and conflict detection

`agentwt merge --preview` uses:

```text
git merge-tree --write-tree --name-only <target> <branch>
```

This requires Git 2.38 or newer. It performs a real merge into the object database and writes a tree object, but it never checks anything out and never touches a working tree, so it is safe to run at any time.

| Output | Meaning |
|---|---|
| Exit 0, prints the tree OID | The merge is clean |
| Exit 1, prints paths | Those paths conflict |

agentwt reads the paths from `git diff --name-only --diff-filter=U` so a conflicting merge reports real file names instead of an empty error.

### Supervisor logs

Each session gets a log file in the agentwt state directory:

```text
<state-root>/repos/<repo-id>/logs/<session-id>.log
```

Logged events:

- supervisor launch, with the agent name, worktree, and forwarded argument count,
- agent PID,
- agent exit code,
- launch, wait, and state-write failures.

The log lives outside the worktree on purpose: it must survive `cleanup` and must never be committed by accident. Read it with `agentwt logs <name>`, or download it from the UI's **Logs** tab.

## Local configuration migration

After creating a worktree, `agentwt` discovers local-only files reported by Git and copies selected content into the new worktree:

- `.env` and `.env.*` files.
- Untracked or ignored files under `.claude/`.
- Untracked or ignored files under `.cursor/`.

Tracked files are already populated by Git and are not migrated. Existing destination content is never overwritten. Symlinks, sockets, devices, named pipes, directories masquerading as files, and other special files are rejected.

Copies are written through temporary files and renamed into place. A migration failure removes files created by that migration and rolls back the newly created worktree and branch.

Permissions:

- Linux files are restricted to `0600`; private directories use `0700`.
- Windows files and directories receive a restrictive ACL for the owner and `SYSTEM`.

Important: the default source cleanliness check covers tracked and untracked files; ignored files are excluded. If the repository contains local `.env`, `.claude/`, or `.cursor/` content that you intentionally want migrated, inspect `git status --ignored`, then explicitly allow the dirty source:

```console
agentwt start auth-refactor --allow-dirty
```

`--allow-dirty` authorizes session creation from a dirty source. Only the selected local configuration paths above are copied; unrelated changes are not transferred.

Never assume a migrated secret remains synchronized. Copies are intentionally independent per worktree.

## State and process management

State locations:

| Platform | Path |
|---|---|
| Windows | `%LOCALAPPDATA%\agentwt\state\repos\<repository-id>\` |
| Linux with XDG | `$XDG_STATE_HOME/agentwt/repos/<repository-id>/` |
| Linux fallback | `$HOME/.local/state/agentwt/repos/<repository-id>/` |

Each repository directory contains:

```text
operation.lock
state.json
locks/          # per-session-name creation locks
sessions/       # per-session runner locks
```

The state record includes session identity, branch/base/remote information, canonical native path, timestamps, selected agent and terminal, forwarded agent arguments, migrated paths, runner PID, process identity, and the latest lifecycle result.

State is versioned. Older documents are migrated on load, and a document written by a newer agentwt is rejected instead of being silently misread.

Paths are stored in a platform-tagged byte-safe representation. State is local to one operating system and should not be copied between Windows and Linux.

Mutating operations acquire an exclusive repository lock with a bounded wait (`--lock-timeout`). `start` holds a per-name lock across the long worktree-creation and migration steps, so the repository lock is only held for short state reads and writes. The supervised runner holds a per-session lock for its lifetime, which prevents two agents from running in one session.

State writes use a same-directory temporary file, flush and filesystem synchronization, restrictive permissions, and atomic replacement. `sync` and `cleanup` persist progress after each session, so a later failure does not discard completed work.

Do not hand-edit `state.json` while an `agentwt` command is running. Use `agentwt doctor` to diagnose discrepancies, and `agentwt reconcile` or `agentwt gc` to repair them.

## Safety guarantees

`agentwt` applies the following safeguards:

- Uses structured executable and argument values; it does not build shell command strings.
- Treats `git worktree list --porcelain -z` as the worktree authority.
- Keeps native paths as `PathBuf`/`OsString` values and parses Git worktree output as raw bytes.
- Rejects unsafe session names and invalid Git refs.
- Rejects existing branches, directories, sessions, and registered-worktree collisions.
- Rejects destinations inside registered worktrees.
- Rejects unexpected symlink or junction traversal in destination parents.
- Uses case-insensitive path/session comparisons on Windows and case-sensitive comparisons on Linux.
- Serializes state mutations with a timeout-bounded advisory repository lock.
- Holds a per-name lock across worktree creation so parallel `start` calls cannot collide.
- Holds a per-session lock for the lifetime of a supervised runner, preventing duplicate agents in one session.
- Persists `sync` and `cleanup` progress after each session.
- Propagates the supervised agent's exit status instead of collapsing it to a generic failure.
- Migrates older state documents and rejects unsupported future versions.
- Clears stale runner records when the recorded process identity no longer matches.
- Detects an agent whose terminal was closed and clears it automatically, so a finished agent never lingers as `running` in the CLI, TUI, or web dashboard.
- Rolls back creation and migration failures in reverse order.
- Preserves valid worktrees after terminal-launch failure.
- Refuses dirty source and managed worktrees by default.
- Excludes ignored files from the dirty check, so build output and dependencies do not block work.
- Never changes permissions on directories it did not create, including the repository root.
- Refuses sync or cleanup while an agent is actually running; stale runner records are cleared automatically.
- Verifies process identity before stopping an agent.
- Never adopts or mutates external worktrees automatically.
- Never automatically commits, stashes, pushes, resets, or force-pushes. The one exception is the initial commit in a repository that has no commits, which `agentwt start` creates so it can branch.
- Merges only on an explicit `agentwt merge`, only into a target branch that is checked out, and only when that worktree is clean and inactive.
- Previews merges with `git merge-tree --write-tree`, which writes objects but never touches a working tree.
- Leaves a conflicted merge in place with the conflicted paths reported; it never aborts, resolves, or rewrites history.
- Pushes only on an explicit `agentwt push`, and only when the session agent is not running.
- Has no force-push path at all.

Force options are narrow authorizations. They do not disable unrelated validation.

## Troubleshooting

### `not inside a Git repository`

`agentwt` needs a Git repository. If the directory has not been initialized yet,
create one first:

```console
cd "my project"
git init
git add .
git commit -m "initial commit"
agentwt init
```

If it is already a repository, run `agentwt` from the main worktree or one of
the repository's registered linked worktrees:

```console
git rev-parse --show-toplevel
git worktree list
```

This message is only reported when Git itself says the directory is not a repository. Other Git failures, such as a "dubious ownership" warning or a broken `.git` directory, are shown verbatim so you can act on the real cause.

### Source worktree is dirty

Inspect all tracked, untracked, and ignored content:

```console
git status --short --ignored
```

Commit, remove, or relocate unintended changes. Use `--allow-dirty` only after reviewing them and understanding that unrelated changes will not appear in the new worktree.

### Branch or destination already exists

`agentwt` never reuses either automatically. Inspect:

```console
git branch --list "agent/*"
git worktree list --porcelain
```

Choose a different session name or manually resolve stale Git metadata. `agentwt doctor --repair --yes` can prune stale worktree registrations, but it does not delete arbitrary directories or branches.

### Terminal executable is missing

The worktree remains usable. Either:

```console
agentwt open <name>
```

or change directory to the path reported by `agentwt start`. Install the expected default terminal, configure a custom adapter, or use `--no-launch`/`--terminal none`.

On Linux, also verify that `DISPLAY` or `WAYLAND_DISPLAY` is set in the desktop session.

### Agent executable is missing

Check adapter detection:

```console
agentwt doctor
```

Then verify the executable on `PATH` or configure an absolute/native executable path under `[agents.<name>]`.

### Sync fails because the remote is unavailable

No branch is rewritten before a successful fetch. Verify connectivity and the recorded remote:

```console
git remote -v
git fetch -- <remote>
```

Retry `agentwt sync` after connectivity is restored.

### Rebase conflict

The worktree is intentionally left in a recoverable rebase state. Resolve and continue, or abort, using the commands printed by `agentwt`. Sync and cleanup remain blocked until the Git operation is completed or aborted.

### Stop refuses because the PID identity changed

The recorded PID may have been reused after an unclean exit. `agentwt` never signals a process whose identity differs from the recorded runner. Current builds safely clear that stale runner record when `stop` confirms the mismatch:

```console
agentwt stop <name>
```

Expected recovery output is similar to:

```text
cleared stale runner record for `<name>`; no process was terminated
```

Cleanup can then proceed normally. `agentwt reconcile --drop-stale --yes` also clears stale runner records without touching the reused PID. Do not use `taskkill`, `kill`, or `Stop-Process` on the reused PID because it may now belong to an unrelated application.

### Cleanup says the branch is unmerged

Confirm the intended remote/base and inspect ancestry:

```console
git fetch origin
git merge-base --is-ancestor agent/<name> origin/<base>
```

If `origin/<base>` does not exist, check whether the repository has a remote and whether the local base was pushed:

```console
git remote -v
git merge-base --is-ancestor agent/<name> <base>
git push origin <base>
```

Use `--force-unmerged` only if losing the branch is intentional, or after separately proving that it is contained in the local base and the recorded remote reference is intentionally unavailable. Use `--keep-branch` when you want to remove only the worktree.

### Merge is refused

Each refusal names its cause. The common ones:

| Message | Cause | Fix |
|---|---|---|
| `agent for <name> is still running` | The supervised agent has an active process | `agentwt stop <name>` |
| `worktree is dirty: <path>` | The target worktree has uncommitted changes | Commit or stash them in that worktree |
| `target branch <branch> is not checked out in any worktree` | Nothing has the target checked out | Check it out in a worktree first |
| `a merge is already in progress in <path>` | A previous merge was not finished | Resolve and commit it, or `git merge --abort` there |
| `requires Git 2.38 or newer` | `--preview` needs newer Git | Upgrade Git, or merge without `--preview` |

If a merge stops on conflicts, agentwt prints the conflicted paths and leaves the worktree alone:

```console
cd <target-worktree>
git status
# edit the conflicted files
git add <resolved-files>
git commit
```

Or abandon it:

```console
git merge --abort
```

agentwt never resolves, aborts, or rewrites a merge for you.

### Merge preview says "merges cleanly" but the merge fails

`git merge-tree` simulates against the branch tips only. It does not account for:

- uncommitted changes in the target worktree,
- a different local `HEAD` than the branch tip,
- filters, hooks, or line-ending conversion that run during checkout.

`agentwt merge` re-checks dirty state and in-progress merges immediately before merging, so these cases fail loudly rather than silently.

### Push is refused

`agentwt push` refuses while the session agent is still running. Stop it first:

```console
agentwt stop <name>
agentwt push <name> --into main
```

There is no force-push path. If the remote rejected the push because it diverged, that is a real signal to inspect before acting:

```console
git fetch <remote>
git log --oneline --left-right <remote>/<branch>...<branch>
```

### Windows long paths

`agentwt doctor` warns when Git's long-path support is not enabled. With an appropriately configured Git for Windows installation, inspect or enable it according to your organization's policy:

```console
git config --show-origin --get core.longpaths
git config --global core.longpaths true
```

Elevated system policy may still be required for some Windows environments.

### State and Git disagree

Start with the read-only diagnostic:

```console
agentwt doctor
agentwt reconcile
```

`reconcile` reports stale runner records, session records whose worktree is missing, and unmanaged directories in the worktree container. Preview repairs with `--dry-run`, then apply them:

```console
agentwt reconcile --drop-stale --prune --dry-run
agentwt reconcile --drop-stale --prune --yes
```

`agentwt gc --yes` is shorthand for the same repair. It drops stale records and prunes stale Git worktree metadata, but never deletes branches or arbitrary directories.

If a session record points at a worktree that no longer exists, `agentwt cleanup <name> --yes` also drops the record. To drop only the record and leave the branch untouched, use `agentwt forget <name> --yes`.

External worktrees remain external and are never automatically adopted.

### `Permission denied` when removing a worktree

On Windows, `git worktree remove` deletes files one at a time and stops at the
first one it cannot unlink. That is normal: an editor, a terminal, a file
explorer window, a search indexer, antivirus, or the agent process itself can
hold a handle anywhere inside the worktree. The result is a half-deleted
directory and a Git error that does not say what to do next.

`agentwt` handles this instead of leaving you a broken session:

1. It runs `git worktree remove` first and keeps Git's message, because that
   message usually names the file that is locked.
2. If Git fails or leaves files behind, it finishes the deletion itself,
   retrying for a few seconds and clearing read-only bits first. Most transient
   holds (a just-closed editor, a scanner finishing a read) clear in that
   window, so the removal simply succeeds.
3. If the directory is still in use, it stops, keeps the session record, and
   the record keeps pointing at a directory that really exists. It then names
   the likely holder and the next step.

A refused removal looks like this:

```text
error: safety check failed: cannot delete C:\repo\.repo.agentwt\hero-section:
Git command failed (exit code: 255): error: failed to delete
'C:/repo/.repo.agentwt/hero-section': Permission denied; another process is
holding a file in `hero-section` open. Close any editor, terminal, file
explorer, or running agent whose working directory is inside it, then retry
(session `hero-section` and its worktree were kept; close the holder and run
`agentwt reconcile --yes` to retry)
```

To recover, close whatever holds the directory and run one command:

```console
agentwt reconcile --yes
```

The deletion is recorded, so `reconcile` retries it even in a later shell or
after a reboot:

```text
deleted leftover directory C:\repo\.repo.agentwt\hero-section
dropped session hero-section (its leftover directory is now deleted)
```

The record is dropped in the same run that deletes the directory, so state never
points at a directory that is gone. If the directory is *still* held,
`reconcile` says so, keeps the record, and changes nothing:

```text
leftover directory still in use: C:\repo\.repo.agentwt\hero-section (The process cannot access the file because it is being used by another process.)
```

If you are not sure what is holding it, find the holder before forcing anything:

```console
handle.exe "hero-section"     # Sysinternals, when installed
```

A batch removal skips what it cannot delete instead of stopping:

```console
agentwt cleanup --merged --yes
```

```text
remove alpha (C:\repo\.repo.agentwt\alpha)
skipped alpha: worktree could not be deleted; close whatever holds it open and run `agentwt reconcile --yes` to retry
remove beta (C:\repo\.repo.agentwt\beta)
```

The rest of the batch completes, the skipped directory is recorded as a leftover,
and the same `agentwt reconcile --yes` retries it. Nothing is deleted without
`--yes`, and a dry run only previews:

```console
agentwt reconcile --dry-run
```

```text
would delete leftover worktree directory C:\repo\.repo.agentwt\hero-section
```

The retry clears read-only files as well as locks, so a `.git` directory copied
from another machine (where Git object files are read-only) removes cleanly
too. If deletion keeps failing, confirm you are not holding the directory
open yourself — a shell whose working directory is inside the worktree is
the most common cause:

```console
cd ..
agentwt reconcile --yes
```

`forget` never pretends a worktree is gone. It refuses while the directory
exists, because dropping the record would orphan the directory:

```console
agentwt forget hero-section --yes
```

```text
error: safety check failed: worktree still exists at C:\repo\.repo.agentwt\hero-section;
use `agentwt cleanup hero-section --discard` to remove the worktree and branch,
or delete the directory yourself and rerun `agentwt forget hero-section --yes`
```

### The dashboard still shows an agent after I closed its terminal

Closing the terminal kills the supervisor process, so it never gets to record
its own exit. Older builds left the session saying `running` (or `stale-runner`)
until you ran `reconcile`, which made a closed agent look alive forever.

The status is now settled automatically. Any refresh settles it:

- the TUI re-reads the snapshot every second;
- the web dashboard polls `/api/snapshot`;
- `agentwt list` and `agentwt snapshot` do it too;
- `agentwt stop <name>` reports that the agent had already exited instead of
refusing.

```console
agentwt list
```

```text
NAME               KIND      BRANCH                   STATUS     PATH
hero-section       managed   agent/hero-section       closed     C:\repo\.repo.agentwt\hero-section
```

The record is corrected on disk at the same time, so the next reader sees the
same thing. `closed` means nothing is attached to the session: the agent exited,
its terminal was closed, or it was stopped. The worktree and branch are
untouched — use `agentwt cleanup <name> --discard` when you want the session
gone as well.

A process that is *still running* is never cleared, and neither is one whose pid
was reused by an unrelated program. Those are reported as `running` and
`stale-runner` and stay that way until you decide:

```console
agentwt stop <name>          # clears a stale runner only if its pid is gone
agentwt reconcile --drop-stale --yes
```

If you started the agent in an external terminal with `agentwt open <name>
--agent` rather than a supervised launch, there is no supervisor to notice, so
the status stays at whatever the last `start` recorded.

### The web dashboard says the token is missing or out of date

`agentwt serve` mints a **new access token every time it starts**, and the browser
keeps the previous one in `sessionStorage`. Two situations produce the same
error:

- you restarted the server and reloaded the old tab, so the cached token is
  stale;
- you opened `http://127.0.0.1:7878` by typing the address instead of using
  the URL the server printed, so there is no token at all.

The header reads `missing or invalid token`, which is accurate but not
actionable, so the dashboard detects this case and explains it:

```text
The access token is missing or out of date
agentwt generates a new access token every time `agentwt serve` starts, and
this tab has an older one. Run `agentwt serve --status` to print the current
URL, or paste the token from the terminal that started the server.
```

It also shows a field for the token, so recovery does not require editing the
address bar.

Choose one of:

1. **Ask the running server for its URL.** This is the quickest fix and does not
   require restarting anything:

   ```console
   agentwt serve --status
   ```

   ```text
   http://127.0.0.1:7878/?token=<current-token>
   ```

   The server records its URL when it starts, so the token survives losing the
   terminal that printed it. Records left by a server that has exited are
   removed, so this never points at a dead port.

2. **Paste the current token into the dashboard.** Copy it from the terminal
   that runs `agentwt serve` and press **Use token**. The page stores it and
   reloads. If the failing page was loaded from a stale `?token=` URL, that
   parameter is dropped first, because it would otherwise take precedence over
   the token you just pasted.

3. **Open the URL that the server printed.** It already contains the token, so
   nothing needs pasting:

   ```console
   agentwt serve --open
   ```

   ```text
   agentwt web UI: http://127.0.0.1:7878/?token=<current-token>
   press Ctrl+C to stop
   ```

4. **Use a stable token** when restarting often. A fixed token survives
   restarts, which is convenient for a dev loop:

   ```console
   agentwt serve --token dev-token
   ```

   ```text
   http://127.0.0.1:7878/?token=dev-token
   ```

   A fixed token is a long-lived credential on your machine. Use it only on a
   loopback bind you control, and never commit or share it.

A token from one server never works on another: the token belongs to the
process that printed it. Restarting also releases the port, so if the server
refuses to start and reports the port is in use, stop the previous instance
first (Ctrl+C in its terminal) rather than expecting the token to carry over.

The API returns `401` with `{"error":"missing or invalid token"}` for any
request that is missing the token, carries a stale one, or arrives with an
unexpected `Origin` header. Requests from the served page itself are accepted
for `http://127.0.0.1:<port>` and `http://localhost:<port>`.

### `cargo build` fails with `rustc 1.85.0 is not supported`

The TUI depends on `ratatui` 0.30 and `time` 0.3.55, which require Rust 1.88. An
older `rust-toolchain.toml` pinned 1.85.0, so `cargo` selected a compiler the
dependencies reject:

```text
error: rustc 1.85.0 is not supported by the following packages:
  ratatui@0.30.2 requires rustc 1.88.0
  time@0.3.55 requires rustc 1.88.0
```

The repository now pins `stable` and declares `rust-version = "1.88"`. If you
still see this, a stale toolchain override is winning:

```console
rustup show active-toolchain
rustup update stable
```

If you deliberately need an older compiler, set `RUSTUP_TOOLCHAIN` for one
command instead of editing the pin:

```console
RUSTUP_TOOLCHAIN=stable cargo build --offline
```

### The web UI change did not appear

`rust-embed` copies `web/dist` into the binary at compile time. Building the
frontend alone changes nothing that the server serves:

```console
cd web && npm run build && cd ..
cargo build --release --locked
```

Restart `agentwt serve` afterwards; the running process keeps the assets it
started with.

## Glossary

| Term | Meaning |
|---|---|
| **Worktree** | A second working directory attached to the same Git repository. Each worktree has its own checked-out branch. |
| **Branch** | A named line of commits. `agentwt` creates `agent/<name>`. |
| **Session** | `agentwt`'s record of a branch, worktree, agent, terminal, and status. |
| **Agent** | A CLI coding tool such as Pi, Codex, Claude, Aider, Gemini, or OpenCode. |
| **Terminal adapter** | The program `agentwt` uses to open a new terminal window. |
| **Base branch** | The branch a session starts from and syncs onto, usually `main`. |
| **Sync** | Fetch the remote and rebase the session branch onto the base. |
| **Cleanup** | Remove the worktree and, if merged, the branch. |
| **Forget** | Drop the session record without touching Git or the filesystem. |
| **Reconcile** | Compare `agentwt` state with Git and the filesystem. |
| **Merge conflict** | Git cannot combine two branches automatically because they changed the same lines. |
| **Merge preview** | `git merge-tree --write-tree` simulation that reports conflicts without touching any working tree. |
| **Target branch** | The branch that receives a merge, e.g. `main`. It must be checked out in a worktree. |
| **Push** | Publishing a branch to its remote. Always a separate, explicit command. |
| **Supervisor log** | The per-session record of launch, PID, exit code, and runner failures. |

## Common beginner mistakes

| Mistake | What happens | Fix |
|---|---|---|
| Running `agentwt` outside a Git repository | `not inside a Git repository` | Run `git init` there, or `cd` into an existing repo. |
| Starting from a dirty worktree | `safety check failed: worktree is dirty` | Commit or stash your changes, or use `--allow-dirty` after reviewing. |
| Forgetting to commit in a worktree | The branch has no new commits to merge | `cd` into the worktree and commit. |
| Letting two agents edit `App.tsx` | Merge conflict | Give shared files one owner. |
| Running `npm install` in every worktree | Slow and disk-heavy | Use `pnpm`, or a no-build static site. |
| Expecting `agentwt` to merge on its own | Nothing is merged until you ask | Run `agentwt merge <name> --into main`. |
| Merging while the agent is still working | `agent ... is still running` | `agentwt stop <name>` first, then merge. |
| Merging into a target with uncommitted edits | `worktree is dirty` | Commit or stash in the target worktree. |
| Expecting a merge to publish | The merge stays local | Run `agentwt push <name> --into main` afterwards. |
| Expecting `push` after `merge` automatically | Nothing is pushed | Publishing is deliberate; run it yourself. |
| Looking for agent output in `agentwt logs` | Only supervisor lines appear | Agent output is in the terminal the agent runs in. |
| Deleting a worktree manually | State and Git disagree | `agentwt reconcile` or `git worktree prune`. |
| Using `--force-unmerged` casually | You can lose unmerged work | Only use after confirming the branch is safe to delete. |

## Known limitations

Version 1 scope intentionally excludes:

- macOS release artifacts in the GitHub release workflow (npm packages are built for macOS, but no archive is published yet).
- ARM64 artifacts in the GitHub release workflow (npm packages are built for ARM64 Linux and macOS).
- Built-in Windows/WSL path translation.
- Mixing native Windows and WSL worktrees in one invocation.
- Automatic submodule initialization.
- Automatic Git LFS installation or repair.
- Automatic fallback to unrelated terminal applications.
- Automatic commit, stash, push, reset, or force-push operations.
- Automatic merges. `merge` and `push` are explicit commands; nothing runs them for you.
- Capturing full agent terminal output. `logs` records the supervisor lifecycle (launch, PID, exit code, failures); an embedded PTY that tees agent output is planned.
- Embedded terminals in the UI. The TUI and web UI launch external terminals.

PR/MR status requires `gh` or `glab` and degrades to branch-only information when neither is available. The TUI requires an interactive terminal.

Desktop terminal behavior cannot be fully verified in ordinary headless CI. Validate Windows Terminal and Konsole launching in the desktop environments used for deployment.

## Development and releases

### Prerequisites

| Tool | Version | Needed for |
|---|---|---|
| Rust | 1.88 or newer | Building the CLI, TUI, and web server |
| Node.js | 22 or newer | Rebuilding the web frontend only |
| Git | 2.38 or newer | `merge --preview` uses `git merge-tree --write-tree` |

`rust-toolchain.toml` pins the `stable` channel, so `cargo` picks a compatible
compiler without any environment setup. `rust-version` in `Cargo.toml` records
the real floor of 1.88, which comes from `ratatui` 0.30 and `time` 0.3.55.

### Build from source

```console
git clone https://github.com/himanchalkaushale/Agent-WT
cd Agent-WT
cargo build --release --locked
```

The binary lands in `target/release/agentwt`. The web frontend is embedded at
compile time, so a plain `cargo build` serves whatever is in `web/dist`. If that
directory is missing, `build.rs` writes a placeholder page that tells the user to
build the frontend, and the build still succeeds.

### Rebuild the web frontend

Run this **before** `cargo build` whenever you change anything under `web/`.
`rust-embed` bakes `web/dist` into the binary, so a frontend-only build does not
change what the server serves:

```console
cd web
npm install
npm run build      # runs `tsc --noEmit` first, then Vite
cd ..
cargo build --release --locked
```

Forgetting the second step is the most common cause of "my UI change did not
show up".

### Live-reload the frontend

For UI work, run Vite against a running server instead of rebuilding the binary
on every change. The API rejects origins other than the served page, so the dev
server has to be allowed explicitly:

```console
# terminal 1: the API, with a fixed token and the Vite origin allowed
agentwt serve --token dev-token --allow-origin http://localhost:5173

# terminal 2: the frontend with hot reload
cd web
npm run dev
```

Open `http://localhost:5173/?token=dev-token`. The token is stored in
`sessionStorage`, so it survives reloads. Vite proxies `/api` to
`127.0.0.1:7878` and forwards both the token and the `Origin` header.

Without `--allow-origin`, every API call returns `401` even though the token is
correct, because the request arrives from `http://localhost:5173` rather than
the served page. `--allow-origin` is opt-in per invocation, so the default stays
loopback-only.

### Verify a change

Run the same checks CI runs:

```console
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
cargo build --release --locked
```

Add `--offline` to any of these when the dependency cache is already populated
and you do not want Cargo to touch the network.

The suite is **38 unit tests and 53 integration tests**. The integration tests
run against real Git repositories and cover the merge preview, merge refusals,
diff with untracked files, supervisor logs, prompt forwarding, worktree removal
under a held file handle, leftover recovery, server token recovery, `init`
idempotence, and the web API.

### Layout

The frontend lives in `web/`. It is a Vite + React + TypeScript app:

```text
web/src/
├── api/            typed client, TanStack Query hooks, DTOs
├── components/
│   ├── common/     wordmark, badges, dialogs, command palette, theme toggle,
│   │               snapshot error with token recovery
│   ├── dashboard/  summary cards, worktree list, details panel
│   ├── details/    logs and diff tabs
│   ├── layout/     app shell, top bar, nav tabs
│   ├── merge/      merge dialog with conflict preview
│   ├── sessions/   new session and batch create dialogs
│   └── ui/         shadcn/ui primitives
├── pages/          worktrees, agents, doctor, config
├── hooks/          keyboard shortcuts, GSAP
└── lib/            formatting, notifications, motion
```

The Rust side is split the same way:

```text
src/
├── api/        serializable DTOs shared by the CLI, TUI, and web UI
├── pr/         `gh` / `glab` PR and MR lookup
├── tui/        terminal dashboard
└── web/        axum JSON API plus embedded assets
```

`Service` in `src/worktree/mod.rs` is the single implementation behind all three frontends; the TUI and web UI never read Git or state directly.

The CI matrix runs formatting, Clippy, tests, and release compilation on both `ubuntu-latest` and `windows-latest`.

Generate completion artifacts for packaging:

```console
agentwt completions bash > agentwt.bash
agentwt completions zsh > _agentwt
agentwt completions fish > agentwt.fish
agentwt completions powershell > agentwt.ps1
```

Tagged releases build x86-64 Linux GNU and Windows MSVC archives, then publish a `SHA256SUMS` file alongside them.

### npm publishing

The npm packages live under `npm/`. The `npm` GitHub Actions workflow builds every supported target, prepares the platform packages, and publishes them when a `v*` tag is pushed. See [`npm/README.md`](npm/README.md) for the manual workflow and the required `NPM_TOKEN` secret.

## Contributing

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for setup,
checks, and the pull request process, and please follow the
[Code of Conduct](CODE_OF_CONDUCT.md). Security issues should be reported
privately as described in [SECURITY.md](SECURITY.md).

## License

Licensed under either of:

- [Apache License, Version 2.0](LICENSE-APACHE)
- [MIT license](LICENSE-MIT)

at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this project by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
