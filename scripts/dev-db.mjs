// Brings the local dev database up to the migrations of origin/main, and only those: a branch's
// migration may still be renumbered or edited, which the database would then refuse. Branch work
// uses a throwaway database (AGENTS.md, "Database and tests").
// First starts the server if it is stopped and SHELF_PG_HOME (a folder holding a portable
// Postgres in pgsql/ and its cluster in data/) says where it is.
// Run by the SessionStart hook in .claude/settings.json, or by hand: node scripts/dev-db.mjs
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { connect } from 'node:net';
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

const dotEnv = () => {
  try {
    return parseEnv(readFileSync(join(root, '.env'), 'utf8'));
  } catch {
    return {};
  }
};

const env = { ...dotEnv(), ...process.env };
const url = env.DATABASE_URL;
// A worktree or a fresh clone has no .env: nothing to sync, and not an error.
if (!url) {
  console.log('dev db: no DATABASE_URL in the environment or .env, nothing to do');
  process.exit(0);
}
// Never a shared database: this applies migrations without asking.
const { hostname, port, pathname } = new URL(url);
if (!['localhost', '127.0.0.1', '[::1]'].includes(hostname)) fail(`${hostname} is not local`);

const listening = () =>
  new Promise((resolve) => {
    const socket = connect({ host: hostname.replace(/[[\]]/g, ''), port: Number(port || 5432) });
    socket.once('connect', () => {
      socket.destroy();
      resolve(true);
    });
    socket.once('error', () => resolve(false));
  });

if (!(await listening())) {
  const home = env.SHELF_PG_HOME;
  if (home) {
    // Detached with no pipes: pg_ctl would otherwise hold its caller open on Windows.
    const server = spawn(
      join(home, 'pgsql', 'bin', 'pg_ctl'),
      ['-D', join(home, 'data'), '-l', join(home, 'pg.log'), '-o', `-p ${port || 5432}`, 'start'],
      { detached: true, stdio: 'ignore', windowsHide: true },
    );
    server.once('error', (error) => fail(`SHELF_PG_HOME: ${error.message}`));
    server.unref();
    for (let tries = 0; tries < 40 && !(await listening()); tries++) {
      await new Promise((resolve) => setTimeout(resolve, 500));
    }
  }
  if (!(await listening())) {
    fail(`nothing listens on ${hostname}:${port || 5432}; start Postgres (README, "Quick start")`);
  }
}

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
