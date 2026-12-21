#!/usr/bin/env node
'use strict';

const { spawn } = require('node:child_process');
const fs = require('node:fs');

const platform = process.platform;
const arch = process.arch;
const packageName = `agentwt-${platform}-${arch}`;
const binaryName = platform === 'win32' ? 'agentwt.exe' : 'agentwt';

let binaryPath;
try {
  binaryPath = require.resolve(`${packageName}/bin/${binaryName}`);
} catch {
  console.error(`agentwt does not ship a binary for ${platform}-${arch}.`);
  console.error(
    'Supported platforms: win32-x64, linux-x64, linux-arm64, darwin-x64, darwin-arm64.',
  );
  process.exit(1);
}

if (platform !== 'win32') {
  try {
    fs.chmodSync(binaryPath, 0o755);
  } catch {
    // The binary may already be executable or on a read-only filesystem.
  }
}

const child = spawn(binaryPath, process.argv.slice(2), { stdio: 'inherit' });

child.on('error', (error) => {
  console.error(`failed to launch agentwt: ${error.message}`);
  process.exit(1);
});

child.on('exit', (code, signal) => {
  if (signal) {
    process.kill(process.pid, signal);
  } else {
    process.exit(code ?? 1);
  }
});
