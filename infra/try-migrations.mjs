// Before a release migrates production, runs the pending migrations on a temporary Neon branch of it
// (release.yml). Exits non-zero to stop the deploy. See "Trying migrations first" in SETUP.md.
//
// The branch holds production data and this repository's logs are public: nothing the database says
// about it is printed (an error can quote a row), only which migrations ran and which one failed.
import { spawn } from 'node:child_process';
import { setTimeout as sleep } from 'node:timers/promises';

const env = process.env;
const migrations = env.MIGRATIONS_DIR || 'apps/api/migrations';
const api = env.NEON_API_URL || 'https://console.neon.tech/api/v2';
/** For the migration run alone: not the branch's creation, nor waking its compute. */
const limit = Number(env.MIGRATE_TIMEOUT_MS || 60_000);

const children = new Set();

function sqlx(url, args, timeout) {
  return new Promise((resolve, reject) => {
    const child = spawn('sqlx', ['migrate', ...args, '--source', migrations], {
      env: { ...env, DATABASE_URL: url },
    });
    children.add(child);
    let stdout = '';
    let stderr = '';
    let timedOut = false;
    const timer =
      timeout &&
      setTimeout(() => {
        timedOut = true;
        child.kill('SIGKILL');
      }, timeout);
    child.stdout.on('data', (chunk) => (stdout += chunk));
    child.stderr.on('data', (chunk) => (stderr += chunk));
    child.on('error', reject);
    child.on('close', (code) => {
      clearTimeout(timer);
      children.delete(child);
      resolve({ ok: code === 0, stdout, stderr, timedOut });
    });
  });
}

/** One Neon API call. 423 means another operation holds the project, and is safe to retry. */
async function neon(method, path, body) {
  for (let wait = 250; ; wait *= 2) {
    const response = await fetch(`${api}/projects/${env.NEON_PROJECT_ID}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${env.NEON_API_KEY}`,
        'content-type': 'application/json',
      },
      body: body && JSON.stringify(body),
      signal: AbortSignal.timeout(30_000),
    });
    if (response.status === 423 && wait <= 16_000) {
      await sleep(wait);
      continue;
    }
    const json = await response.json().catch(() => ({}));
    if (response.ok) return json;
    const error = new Error(`${response.status} ${json.message ?? response.statusText}`);
    error.status = response.status;
    throw error;
  }
}

async function createBranch() {
  const name = `deploy-check-${env.GITHUB_RUN_ID ?? Date.now()}-${env.GITHUB_RUN_ATTEMPT ?? 1}`;
  // Just under an hour ahead: what removes the branch if this process is killed.
  const expiresAt = new Date(Date.now() + 3_599_000).toISOString().replace(/\.\d+Z$/, 'Z');
  const create = (branch) =>
    neon('POST', '/branches', {
      branch,
      endpoints: [{ type: 'read_write', autoscaling_limit_min_cu: 0.25, autoscaling_limit_max_cu: 0.25 }],
    });
  try {
    try {
      return (await create({ name, expires_at: expiresAt })).branch.id;
    } catch (error) {
      // Neon may keep expiry from this plan; the delete below is what counts.
      if (![400, 403, 422].includes(error.status)) throw error;
      const { branch } = await create({ name });
      console.log(`::warning::Branch ${name} was created without an expiry: ${error.message}`);
      return branch.id;
    }
  } catch (error) {
    throw new Error(`Neon could not create the branch ${name}: ${error.message}`, { cause: error });
  }
}

async function migrate(branch) {
  const production = new URL(env.DATABASE_URL);
  const query = new URLSearchParams({
    branch_id: branch,
    database_name: decodeURIComponent(production.pathname.slice(1)),
    role_name: decodeURIComponent(production.username),
  });
  const { uri } = await neon('GET', `/connection_uri?${query}`);
  if (env.GITHUB_ACTIONS === 'true') {
    console.log(`::add-mask::${uri}`);
    console.log(`::add-mask::${new URL(uri).password}`);
  }

  // Wakes the compute, so that the limit times the migrations only.
  const awake = await sqlx(uri, ['info', '--connect-timeout', '60']);
  if (!awake.ok) throw new Error('Could not connect to the branch.');

  const run = await sqlx(uri, ['run'], limit);
  for (const line of run.stdout.split('\n')) {
    if (/^Applied \d+\//.test(line)) console.log(line);
  }
  if (run.timedOut) {
    throw new Error(`The migrations took more than ${limit / 1000} s on the branch.`);
  }
  if (!run.ok) {
    const version = /^error: .*?migration (\d+)/m.exec(run.stdout + run.stderr)?.[1];
    throw new Error(
      `${version ? `Migration ${version}` : 'sqlx'} failed on the branch. Its message can quote ` +
        'production data, so it is not shown: see "Trying migrations first" in infra/SETUP.md.',
    );
  }
}

async function main() {
  for (const name of ['DATABASE_URL', 'NEON_API_KEY', 'NEON_PROJECT_ID']) {
    if (!env[name]) throw new Error(`${name} is empty.`);
  }
  const info = await sqlx(env.DATABASE_URL, ['info']);
  if (!info.ok) throw new Error(`Could not read production's migrations: ${(info.stdout + info.stderr).trim()}`);
  if (!/^\d+\/pending /m.test(info.stdout)) {
    console.log('No pending migration: no Neon branch needed.');
    return;
  }

  const branch = await createBranch();
  let removal;
  const remove = () =>
    (removal ??= neon('DELETE', `/branches/${branch}`).catch((error) => {
      console.log(`::error::Delete branch ${branch} by hand in Neon: ${error.message}`);
      process.exitCode = 1;
    }));
  // A cancelled run.
  for (const signal of ['SIGINT', 'SIGTERM']) {
    process.once(signal, async () => {
      for (const child of children) child.kill('SIGKILL');
      await remove();
      process.exit(1);
    });
  }
  try {
    await migrate(branch);
    console.log('The pending migrations ran on the branch.');
  } finally {
    await remove();
  }
}

try {
  await main();
} catch (error) {
  console.log(`::error::${error.message}`);
  process.exitCode = 1;
}
