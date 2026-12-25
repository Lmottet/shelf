// Brings the local dev database up to the migrations of origin/main, and only those: a branch's
// migration may still be renumbered or edited, which the database would then refuse. Branch work
// uses a throwaway database (AGENTS.md, "Database and tests").
// Usage, from anywhere in the repo: node scripts/dev-db.mjs
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseEnv } from 'node:util';

const root = fileURLToPath(new URL('..', import.meta.url));
const git = (args, options) => execFileSync('git', args, { cwd: root, ...options });

const fail = (message) => {
  console.error(`dev db: ${message}`);
  process.exit(1);
};

const fromDotEnv = () => {
  try {
    return parseEnv(readFileSync(join(root, '.env'), 'utf8')).DATABASE_URL;
  } catch {
    return undefined;
  }
};

const url = process.env.DATABASE_URL ?? fromDotEnv();
if (!url) fail('no DATABASE_URL in the environment or .env');
// Never a shared database: this applies migrations without asking.
const { hostname, pathname } = new URL(url);
if (!['localhost', '127.0.0.1', '[::1]'].includes(hostname)) fail(`${hostname} is not local`);

let stale = '';
try {
  git(['fetch', '--quiet', 'origin', 'main'], {
    stdio: 'ignore',
    timeout: 15_000,
    env: { ...process.env, GIT_TERMINAL_PROMPT: '0', GCM_INTERACTIVE: 'never' },
  });
} catch {
  stale = ' (fetch failed: origin/main as last fetched)';
}

const source = mkdtempSync(join(tmpdir(), 'shelf-migrations-'));
try {
  const files = git(['ls-tree', '--name-only', 'origin/main', 'apps/api/migrations/'], {
    encoding: 'utf8',
  });
  for (const file of files.trim().split('\n')) {
    writeFileSync(join(source, basename(file)), git(['show', `origin/main:${file}`]));
  }
  const out = execFileSync('sqlx', ['migrate', 'run', '--source', source], {
    cwd: source,
    env: { ...process.env, DATABASE_URL: url },
    encoding: 'utf8',
    stdio: 'pipe',
    timeout: 60_000,
  });
  const applied = out.match(/^Applied /gm)?.length ?? 0;
  const state = applied ? `applied ${applied} migration(s)` : 'up to date';
  console.log(`dev db: ${pathname.slice(1)} ${state} with origin/main${stale}`);
} catch (error) {
  fail([error.stdout, error.stderr].join('').trim() || error.message);
} finally {
  rmSync(source, { recursive: true, force: true });
}
