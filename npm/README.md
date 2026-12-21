# npm distribution

`agentwt` is published as a small launcher plus one binary package per platform.
This is the same pattern used by esbuild, Biome, and Turborepo.

## Packages

| Package | Platform |
|---|---|
| `agentwt` | Launcher, installed globally |
| `agentwt-win32-x64` | Windows x64 |
| `agentwt-linux-x64` | Linux x64 |
| `agentwt-linux-arm64` | Linux arm64 |
| `agentwt-darwin-x64` | macOS Intel |
| `agentwt-darwin-arm64` | macOS Apple Silicon |

The Linux packages are built against glibc. Alpine/musl users should build from
source or use a release archive built for their environment.

The launcher resolves the matching platform package at runtime. The platform
packages are declared as `optionalDependencies`, so npm installs only the one
that matches the current OS and CPU.

## Install

```console
npm install -g agentwt
agentwt --help
```

## Prepare packages locally

Build the binary for your host, then copy it into the matching package:

```console
cargo build --release --locked
node npm/scripts/prepare.js
```

For a specific target:

```console
cargo build --release --locked --target x86_64-pc-windows-msvc
TARGET_DIR=target node npm/scripts/prepare.js
```

`prepare.js` reads the version from `Cargo.toml` unless `VERSION` is set:

```console
VERSION=0.2.0 node npm/scripts/prepare.js
```

## Publish manually

1. Create an npm account and log in:

   ```console
   npm login
   ```

2. Prepare every platform package you want to publish.

3. Dry run:

   ```console
   node npm/scripts/publish.js --dry-run
   ```

4. Publish:

   ```console
   node npm/scripts/publish.js
   ```

Platform packages are published first, then the `agentwt` launcher.

## Publish from GitHub Actions

The `npm` workflow builds every target, prepares the packages, and publishes
them when a `v*` tag is pushed.

Add an npm automation token as the `NPM_TOKEN` repository secret:

1. npm → Access Tokens → Generate New Token → Automation.
2. GitHub → Settings → Secrets and variables → Actions → New repository secret.
3. Name: `NPM_TOKEN`, value: the token.

Then tag a release:

```console
git tag v0.1.0
git push origin v0.1.0
```

The workflow publishes:

- `agentwt-win32-x64`
- `agentwt-linux-x64`
- `agentwt-linux-arm64`
- `agentwt-darwin-x64`
- `agentwt-darwin-arm64`
- `agentwt`

## Versioning

Keep these in sync:

- `Cargo.toml` `version`
- every `npm/*/package.json` `version`
- the `optionalDependencies` versions in `npm/agentwt/package.json`

`prepare.js` updates all of them from `VERSION` or `Cargo.toml`.
