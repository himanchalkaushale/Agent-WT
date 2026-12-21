# Changelog

All notable changes to agentwt are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Open-source project files: dual MIT/Apache-2.0 license texts, contributing
  guide, code of conduct, security policy, issue and pull request templates,
  and Dependabot configuration.

### Fixed

- README install instructions no longer point at an unpublished npm package;
  installation from source is documented until the first release is published.

## [0.1.0]

### Added

- Native Rust CLI that gives every coding task its own Git branch, worktree,
  terminal, and supervised agent process.
- Automatic detection and adapters for Pi, Codex, Claude, Aider, Cursor,
  Gemini, OpenCode, and custom CLI agents.
- Session lifecycle commands: `start`, `list`, `open`, `sync`, `diff`,
  `logs`, `merge` with conflict preview, `push`, `stop`, `cleanup`, and
  `doctor`.
- Safety guardrails: refusal of dirty state, collisions, unsafe paths, and
  destructive cleanup unless explicitly authorized; no automatic commits,
  merges, or force-pushes.
- Interactive terminal dashboard (TUI).
- Local web dashboard served on `127.0.0.1` with a per-process access token.
- Shell completion generation for bash, zsh, fish, and PowerShell.
- Windows and Linux support, with CI on both platforms.
