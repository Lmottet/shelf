// Publishes an over-the-air update to the production channel, then uploads its source maps to
// Sentry: pnpm --filter @shelf/mobile run update:production
// The update's message is the last commit's subject. Refuses a checkout that is not a clean commit of
// origin/main, which it fetches first. Needs eas-cli on PATH (`npm install --global
// eas-cli`), `eas login` and SENTRY_AUTH_TOKEN. With `--upload-only`, only uploads the maps of the
// update left in dist, after an upload that failed. See README, "Releases".
import { spawnSync } from 'node:child_process';
import { readdirSync, readFileSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';

import { assertPublishable, assertSourceMap, productionUpdate, UPLOAD_COMMAND } from './production-update.ts';

const root = join(import.meta.dirname, '..');
const easJson = JSON.parse(readFileSync(join(root, 'eas.json'), 'utf8'));
const message = spawnSync('git', ['log', '-1', '--format=%s'], { cwd: root, encoding: 'utf8' }).stdout.trim();
if (!message) throw new Error('Could not read the last commit message');

const { command, env } = productionUpdate(easJson, process.env, message);

// The upload tool runs `@sentry/cli`'s JavaScript launcher as a program, which Windows cannot: give
// it the binary itself. Found before publishing, so that a broken install publishes nothing.
const require = createRequire(import.meta.url);
const uploader = require.resolve('@sentry/expo-upload-sourcemaps/package.json', {
  paths: [require.resolve('@sentry/react-native/package.json')],
});
const sentryCli = createRequire(uploader)('@sentry/cli').SentryCli.getPath();

const run = (line) => spawnSync(line, { cwd: root, env: { ...env, SENTRY_CLI_EXECUTABLE: sentryCli }, stdio: 'inherit', shell: true }).status ?? 1;
const dist = join(root, 'dist');

if (!process.argv.includes('--upload-only')) {
  const git = (...args) => spawnSync('git', args, { cwd: root, encoding: 'utf8' });
  if (git('fetch', 'origin', 'main').status !== 0) throw new Error('Could not fetch origin/main to check HEAD against it');
  const status = git('status', '--porcelain');
  if (status.status !== 0) throw new Error('Could not read the state of the checkout');
  assertPublishable({ changes: status.stdout, isOnMain: git('merge-base', '--is-ancestor', 'HEAD', 'origin/main').status === 0 });
  // An earlier export's maps must not pass for this one's.
  rmSync(dist, { recursive: true, force: true });
  const published = run(command);
  if (published !== 0) process.exit(published);
}
try {
  assertSourceMap(readdirSync(dist, { recursive: true, encoding: 'utf8' }).map((file) => join(dist, file)));
  if (run(UPLOAD_COMMAND) !== 0) throw new Error('the source map upload failed');
} catch (error) {
  console.error(`\nThe update IS published, but its errors will have unreadable stacks: ${error.message}`);
  console.error('Keep apps/mobile/dist, then retry from apps/mobile: eas env:exec production "pnpm run update:production --upload-only"');
  process.exit(1);
}
