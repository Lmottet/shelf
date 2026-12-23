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

/** One Neon API call. 423 (another operation holds the project) and 503 are safe to retry. */
async function neon(method, path, body) {
  try {
    return await request(method, path, body);
  } catch (error) {
    // Says which call failed; the query string is left out.
    const failed = new Error(`Neon API ${method} ${path.split('?')[0]}: ${error.message}`);
    failed.status = error.status;
    throw failed;
  }
}

async function request(method, path, body) {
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
    if ([423, 503].includes(response.status) && wait <= 16_000) {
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

/** The branch DATABASE_URL points at: its host starts with the id of one of the branch's computes. */
async function productionBranch() {
  const id = new URL(env.DATABASE_URL).hostname.split('.')[0].replace(/-pooler$/, '');
  const { endpoints } = await neon('GET', '/endpoints');
  const endpoint = endpoints.find((candidate) => candidate.id === id);
  if (!endpoint) {
    throw new Error(`DATABASE_URL's host is no compute of project ${env.NEON_PROJECT_ID}.`);
  }
  return endpoint.branch_id;
}

async function createBranch(name, parent) {
  // Just under an hour ahead: what removes the branch if this process is killed.
  const expiresAt = new Date(Date.now() + 3_599_000).toISOString().replace(/\.\d+Z$/, 'Z');
  const create = (branch) =>
    neon('POST', '/branches', {
      branch,
      endpoints: [{ type: 'read_write', autoscaling_limit_min_cu: 0.25, autoscaling_limit_max_cu: 0.25 }],
    });
  const branch = { name, parent_id: parent };
  try {
    try {
      return (await create({ ...branch, expires_at: expiresAt })).branch.id;
    } catch (error) {
      // Neon may keep expiry from this plan; the delete is what counts.
      if (!(error.status >= 400 && error.status < 500) || error.status === 423) throw error;
      const { id } = (await create(branch)).branch;
      console.log(`::warning::Branch ${name} was created without an expiry: ${error.message}`);
      return id;
    }
  } catch (error) {
    throw new Error(`Neon could not create the branch ${name}: ${error.message}`, { cause: error });
  }
}

/** Deletes what `creating` made. With no answer to go by, Neon may still have made it: by name. */
async function removeBranch(creating, name) {
  const id = await creating.catch(() => undefined);
  try {
    const ids = id
      ? [id]
      : (await neon('GET', `/branches?search=${name}`)).branches.filter((branch) => branch.name === name).map((branch) => branch.id);
    for (const each of ids) await neon('DELETE', `/branches/${each}`);
  } catch (error) {
    console.log(`::error::Delete branch ${id ?? name} by hand in Neon: ${error.message}`);
    process.exitCode = 1;
  }
}

/** Waits for the new compute, so that the limit times the migrations only. */
async function wake(url) {
  for (let attempt = 1; attempt <= 5; attempt += 1) {
    const info = await sqlx(url, ['info', '--connect-timeout', '30'], 40_000);
    if (info.ok) return;
    await sleep(3_000);
  }
  throw new Error('Could not connect to the branch.');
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

  await wake(uri);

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

  const parent = await productionBranch();
  const name = `deploy-check-${env.GITHUB_RUN_ID ?? Date.now()}-${env.GITHUB_RUN_ATTEMPT ?? 1}`;
  const creating = createBranch(name, parent);
  let removal;
  const remove = () => (removal ??= removeBranch(creating, name));
  // A cancelled run. release.yml execs node, so the runner's signals reach it.
  for (const signal of ['SIGINT', 'SIGTERM']) {
    process.once(signal, async () => {
      for (const child of children) child.kill('SIGKILL');
      await remove();
      process.exit(1);
    });
  }
  try {
    await migrate(await creating);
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
