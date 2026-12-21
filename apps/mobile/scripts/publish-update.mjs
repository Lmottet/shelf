// Publishes an over-the-air update to the production channel: pnpm --filter @shelf/mobile run update:production
// The update's message is the last commit's subject. Needs eas-cli on PATH (`npm install --global
// eas-cli`) and `eas login`. See README, "Releases".
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { productionUpdate } from './production-update.ts';

const root = join(import.meta.dirname, '..');
const easJson = JSON.parse(readFileSync(join(root, 'eas.json'), 'utf8'));
const message = spawnSync('git', ['log', '-1', '--format=%s'], { cwd: root, encoding: 'utf8' }).stdout.trim();
if (!message) throw new Error('Could not read the last commit message');

const { command, env } = productionUpdate(easJson, process.env, message);
const result = spawnSync(command, { cwd: root, env, stdio: 'inherit', shell: true });
process.exit(result.status ?? 1);
