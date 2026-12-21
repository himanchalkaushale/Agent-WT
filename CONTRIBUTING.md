# Contributing to agentwt

Thanks for your interest in agentwt. Bug reports, documentation fixes, tests,
and code contributions are all welcome.

## Before you start

- Search the [issue tracker](https://github.com/himanchalkaushale/Agent-WT/issues)
  before opening a new issue.
- For anything larger than a small fix, open an issue first and describe the
  problem and your proposed approach. This avoids duplicated work and design
  surprises.
- To claim an issue, comment on it saying you would like to work on it. If
  there is no response within a week, feel free to open a pull request anyway
  and reference the issue.
- Issues labelled `good first issue` are a good place to start.

## Development setup

Requirements:

- Rust 1.88 or newer (`rust-toolchain.toml` tracks stable and installs
  `clippy` and `rustfmt`).
- Git on `PATH`.
- Node.js 22 or newer, only if you rebuild the web frontend in `web/`.

```console
git clone https://github.com/himanchalkaushale/Agent-WT
cd Agent-WT
cargo build
```

To rebuild the embedded web frontend:

```console
cd web
npm ci
npm run build
cd ..
cargo build
```

## Verify your change

Run the same checks CI runs before opening a pull request:

```console
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
cargo build --release --locked
```

CI runs these on both Ubuntu and Windows. If your change is platform-specific,
say so in the pull request and note which platform you tested on.

Add or update tests for behaviour changes. The integration tests in `tests/`
run against real Git repositories; follow the existing patterns there.

## Pull requests

- Keep pull requests focused: one fix or feature per PR.
- Use [Conventional Commits](https://www.conventionalcommits.org/) style, as
  the existing history does: `feat:`, `fix:`, `docs:`, `test:`, `ci:`,
  `refactor:`, `chore:`. Example: `fix: refuse cleanup of unmerged branch`.
- Explain what changed and why, and link the related issue.
- Update the README or other docs when behaviour or commands change.
- Add a line to the `Unreleased` section of `CHANGELOG.md` for user-visible
  changes.

## Safety expectations

agentwt's core promise is that it never silently destroys work: it refuses
dirty state, collisions, and destructive cleanup unless explicitly
authorized, and it never auto-commits, auto-merges, or force-pushes.
Contributions must preserve those guarantees. Changes that weaken a guardrail
need a strong justification and tests proving the new behaviour is still safe.

## Code of conduct

This project follows the [Contributor Covenant](CODE_OF_CONDUCT.md). By
participating, you agree to uphold it.

## License

By contributing, you agree that your contributions will be dual licensed
under the [MIT license](LICENSE-MIT) and the
[Apache License, Version 2.0](LICENSE-APACHE), at the user's option, matching
the rest of the project.
