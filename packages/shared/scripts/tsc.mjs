import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';

// Two compilers on purpose: `@typescript/native` is TS 7 (the fast check, same
// version as @shelf/contract) and `typescript` is TS 6.0.3, the version Expo
// supports and the one typescript-eslint can load (TS 7 has no compiler API).
// Both ship a `tsc` bin and the tiebreak between them is undefined, so bare
// `tsc` may run either one. Resolve the one asked for instead.
// Usage: node scripts/tsc.mjs <@typescript/native|typescript> [tsc args]
const [pkg, ...args] = process.argv.slice(2);
if (pkg !== '@typescript/native' && pkg !== 'typescript') {
  console.error('usage: node scripts/tsc.mjs <@typescript/native|typescript> [tsc args]');
  process.exit(2);
}
const require = createRequire(import.meta.url);
const manifestPath = require.resolve(`${pkg}/package.json`);
const tsc = join(dirname(manifestPath), require(manifestPath).bin.tsc);
const result = spawnSync(process.execPath, [tsc, ...args], { stdio: 'inherit' });
if (result.error) console.error(result.error);
process.exit(result.status ?? 1);
