#!/usr/bin/env node
'use strict';

const { execFileSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const npmRoot = path.resolve(__dirname, '..');
const dryRun = process.argv.includes('--dry-run');
const npm = process.platform === 'win32' ? 'npm.cmd' : 'npm';

const packages = [
  'agentwt-win32-x64',
  'agentwt-linux-x64',
  'agentwt-linux-arm64',
  'agentwt-darwin-x64',
  'agentwt-darwin-arm64',
  'agentwt',
];

for (const name of packages) {
  const dir = path.join(npmRoot, name);
  const manifest = JSON.parse(
    fs.readFileSync(path.join(dir, 'package.json'), 'utf8'),
  );
  if (name !== 'agentwt') {
    const binary = name.includes('win32') ? 'agentwt.exe' : 'agentwt';
    if (!fs.existsSync(path.join(dir, 'bin', binary))) {
      console.warn(`skip ${name}: binary not prepared`);
      continue;
    }
  }
  const args = ['publish', '--access', 'public'];
  if (dryRun) {
    args.push('--dry-run');
  }
  console.log(`publishing ${name}@${manifest.version}`);
  execFileSync(npm, args, { cwd: dir, stdio: 'inherit' });
}
