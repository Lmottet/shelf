// Publishes an over-the-air update to the production channel: pnpm --filter @shelf/mobile run update:production
// Needs eas-cli on PATH (`npm install --global eas-cli`) and `eas login`. See README, "Releases".
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { productionUpdate } from './production-update.ts';

const root = join(import.meta.dirname, '..');
const { args, env } = productionUpdate(JSON.parse(readFileSync(join(root, 'eas.json'), 'utf8')), process.env);
// Every argument is a fixed word from eas.json or production-update.ts, so the shell (needed to run
// eas.cmd on Windows) has nothing to interpret.
const result = spawnSync(['eas', ...args].join(' '), { cwd: root, env, stdio: 'inherit', shell: true });
process.exit(result.status ?? 1);
