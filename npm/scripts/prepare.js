#!/usr/bin/env node
'use strict';

const fs = require('node:fs');
const path = require('node:path');

const root = path.resolve(__dirname, '..', '..');
const npmRoot = path.join(root, 'npm');
const targetRoot = process.env.TARGET_DIR
  ? path.resolve(process.env.TARGET_DIR)
  : path.join(root, 'target');
const mainOnly = process.argv.includes('--main-only');

const packages = [
  {
    name: 'agentwt-win32-x64',
    target: 'x86_64-pc-windows-msvc',
    binary: 'agentwt.exe',
  },
  {
    name: 'agentwt-linux-x64',
    target: 'x86_64-unknown-linux-gnu',
    binary: 'agentwt',
  },
  {
    name: 'agentwt-linux-arm64',
    target: 'aarch64-unknown-linux-gnu',
    binary: 'agentwt',
  },
  {
    name: 'agentwt-darwin-x64',
    target: 'x86_64-apple-darwin',
    binary: 'agentwt',
  },
  {
    name: 'agentwt-darwin-arm64',
    target: 'aarch64-apple-darwin',
    binary: 'agentwt',
  },
];

function readCargoVersion() {
  const cargo = fs.readFileSync(path.join(root, 'Cargo.toml'), 'utf8');
  const match = cargo.match(/^version\s*=\s*"([^"]+)"/m);
  if (!match) {
    throw new Error('cannot read version from Cargo.toml');
  }
  return match[1];
}

function hostTarget() {
  const platform = process.platform;
  const arch = process.arch;
  if (platform === 'win32' && arch === 'x64') return 'x86_64-pc-windows-msvc';
  if (platform === 'linux' && arch === 'x64') return 'x86_64-unknown-linux-gnu';
  if (platform === 'linux' && arch === 'arm64') return 'aarch64-unknown-linux-gnu';
  if (platform === 'darwin' && arch === 'x64') return 'x86_64-apple-darwin';
  if (platform === 'darwin' && arch === 'arm64') return 'aarch64-apple-darwin';
  return null;
}

function updatePackageJson(packageDir, update) {
  const file = path.join(packageDir, 'package.json');
  const json = JSON.parse(fs.readFileSync(file, 'utf8'));
  update(json);
  fs.writeFileSync(file, `${JSON.stringify(json, null, 2)}\n`);
}

function findBinary(pkg) {
  const candidates = [path.join(targetRoot, pkg.target, 'release', pkg.binary)];
  if (pkg.target === hostTarget()) {
    candidates.push(path.join(targetRoot, 'release', pkg.binary));
  }
  return candidates.find((candidate) => fs.existsSync(candidate));
}

const version = process.env.VERSION || readCargoVersion();

if (!mainOnly) {
  for (const pkg of packages) {
    const packageDir = path.join(npmRoot, pkg.name);
    const source = findBinary(pkg);
    if (!source) {
      console.warn(`skip ${pkg.name}: no binary for ${pkg.target}`);
      continue;
    }
    const binDir = path.join(packageDir, 'bin');
    fs.mkdirSync(binDir, { recursive: true });
    const destination = path.join(binDir, pkg.binary);
    fs.copyFileSync(source, destination);
    if (pkg.binary !== 'agentwt.exe') {
      fs.chmodSync(destination, 0o755);
    }
    updatePackageJson(packageDir, (json) => {
      json.version = version;
    });
    console.log(`prepared ${pkg.name}@${version} from ${source}`);
  }
}

updatePackageJson(path.join(npmRoot, 'agentwt'), (json) => {
  json.version = version;
  for (const name of Object.keys(json.optionalDependencies || {})) {
    json.optionalDependencies[name] = version;
  }
});
console.log(`prepared agentwt@${version}`);
