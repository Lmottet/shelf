// Writes expo-router's typed-routes types (.expo/types/router.d.ts) and expo-env.d.ts, which
// only `expo start` generates, so `tsc` on a clean checkout (CI) checks every `href` too.
// Starts Metro in CI mode on a spare port, waits for the files, then stops it.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const routerTypes = join(root, '.expo', 'types', 'router.d.ts');
const envTypes = join(root, 'expo-env.d.ts');
const timeoutMs = 120_000;

rmSync(routerTypes, { force: true });
const cli = createRequire(join(root, 'package.json')).resolve('expo/bin/cli');
const port = String(19_000 + Math.floor(Math.random() * 1000));
const metro = spawn(process.execPath, [cli, 'start', '--port', port], {
  cwd: root,
  env: { ...process.env, CI: '1', EXPO_NO_TELEMETRY: '1' },
  stdio: ['ignore', 'pipe', 'pipe'],
});
let output = '';
metro.stdout.on('data', (chunk) => (output += chunk));
metro.stderr.on('data', (chunk) => (output += chunk));

function stop() {
  if (metro.exitCode !== null) return;
  if (process.platform === 'win32') spawnSync('taskkill', ['/pid', String(metro.pid), '/T', '/F'], { stdio: 'ignore' });
  else metro.kill('SIGTERM');
}

const started = Date.now();
const timer = setInterval(() => {
  if (existsSync(routerTypes) && existsSync(envTypes)) {
    clearInterval(timer);
    stop();
    process.exit(0);
  }
  if (metro.exitCode !== null || Date.now() - started > timeoutMs) {
    clearInterval(timer);
    stop();
    console.error(`typegen: expo start did not write ${routerTypes}\n${output}`);
    process.exit(1);
  }
}, 250);
