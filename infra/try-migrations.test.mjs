// Runs infra/try-migrations.mjs as the release job does, against a real local Postgres (two
// databases stand for production and the Neon branch of it) with the Neon API stubbed.
// The server is the one DATABASE_URL names, in the environment or else in the repo's .env, since
// its port differs from one machine to another; only the two databases above are touched.
//
//   node --test infra/try-migrations.test.mjs
//
// Needs sqlx-cli on PATH.
import assert from 'node:assert/strict';
import { execFile, execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, afterEach, beforeEach, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { parseEnv } from 'node:util';

const SCRIPT = fileURLToPath(new URL('try-migrations.mjs', import.meta.url));
const dotEnv = () => {
  try {
    return parseEnv(readFileSync(new URL('../.env', import.meta.url), 'utf8'));
  } catch {
    return {};
  }
};
// .env.example's, for a checkout without a .env.
const server = new URL(process.env.DATABASE_URL ?? dotEnv().DATABASE_URL ?? 'postgres://shelf:shelf@localhost:5432/shelf');
const database = (name) => {
  const url = new URL(server);
  url.pathname = `/${name}_${process.pid}`;
  return url.href;
};
const PRODUCTION = database('try_migrations_production');
const BRANCH = database('try_migrations_branch');

const sqlx = (url, ...args) => execFileSync('sqlx', args, { env: { ...process.env, DATABASE_URL: url }, encoding: 'utf8' });

let migrations;
let fake;
const migration = (file, sql) => writeFileSync(path.join(migrations, file), sql);

/** The Neon API, as far as the script uses it. `refuse` answers a request with an error instead. */
function fakeNeon() {
  const calls = [];
  const fake = { calls, branches: [], refuse: () => undefined, loseCreate: false };
  fake.server = createServer(async (req, res) => {
    let body = '';
    for await (const chunk of req) body += chunk;
    const url = new URL(req.url, 'http://neon');
    const call = {
      method: req.method,
      path: url.pathname,
      query: Object.fromEntries(url.searchParams),
      authorization: req.headers.authorization,
      body: body ? JSON.parse(body) : undefined,
    };
    calls.push(call);
    const send = (status, json) => {
      res.writeHead(status, { 'content-type': 'application/json' });
      res.end(JSON.stringify(json));
    };
    const refusal = fake.refuse(call);
    if (refusal) return send(refusal.status, { code: 'REFUSED', message: refusal.message });
    if (req.method === 'GET' && url.pathname.endsWith('/endpoints')) {
      const host = server.hostname.split('.')[0];
      return send(200, { endpoints: [{ id: host, branch_id: 'br-production' }] });
    }
    if (req.method === 'POST') {
      fake.branches.push({ id: 'br-test', name: call.body.branch.name });
      if (fake.loseCreate) return res.destroy();
      return send(201, { branch: { id: 'br-test' }, operations: [] });
    }
    if (req.method === 'DELETE') return send(200, {});
    if (url.pathname.endsWith('/branches')) {
      // Neon's search matches part of a name.
      return send(200, { branches: [{ id: 'br-other', name: 'deploy-check-42-20' }, ...fake.branches] });
    }
    return send(200, { uri: BRANCH });
  });
  return fake;
}

beforeEach(async () => {
  migrations = mkdtempSync(path.join(tmpdir(), 'try-migrations-'));
  migration('1_base.sql', 'CREATE TABLE people (email text);');
  for (const url of [PRODUCTION, BRANCH]) {
    sqlx(url, 'database', 'drop', '-y', '-f');
    sqlx(url, 'database', 'create');
    sqlx(url, 'migrate', 'run', '--source', migrations);
  }
  fake = fakeNeon();
  await new Promise((resolve) => fake.server.listen(0, '127.0.0.1', resolve));
});

afterEach(() => {
  fake.server.close();
  rmSync(migrations, { recursive: true, force: true });
});

after(() => {
  for (const url of [PRODUCTION, BRANCH]) sqlx(url, 'database', 'drop', '-y', '-f');
});

function run(env = {}, started = () => {}) {
  return new Promise((resolve) => {
    const child = execFile(
      process.execPath,
      [SCRIPT],
      {
        env: {
          ...process.env,
          DATABASE_URL: PRODUCTION,
          MIGRATIONS_DIR: migrations,
          NEON_API_URL: `http://127.0.0.1:${fake.server.address().port}`,
          NEON_API_KEY: 'test-key',
          NEON_PROJECT_ID: 'proj',
          GITHUB_RUN_ID: '42',
          GITHUB_RUN_ATTEMPT: '2',
          ...env,
        },
        timeout: 60_000,
      },
      (error, stdout, stderr) => resolve({ code: error?.code ?? 0, out: stdout + stderr }),
    );
    started(child);
  });
}

const branchCalls = () => fake.calls.filter((call) => !call.path.endsWith('/endpoints'));
const methods = () => branchCalls().map((call) => call.method);
const pending = (url) => /\/pending /.test(sqlx(url, 'migrate', 'info', '--source', migrations));

test('nothing pending: no Neon call', async () => {
  const { code, out } = await run();
  assert.equal(code, 0, out);
  assert.deepEqual(fake.calls, []);
});

test('a pending migration runs on a new branch, which is then deleted', async () => {
  migration('2_add.sql', 'ALTER TABLE people ADD COLUMN name text;');
  const { code, out } = await run({ GITHUB_ACTIONS: 'true' });
  assert.equal(code, 0, out);
  assert.ok(out.includes(`::add-mask::${BRANCH}`), 'the connection string is masked');
  assert.deepEqual(methods(), ['POST', 'GET', 'DELETE']);
  const [create, connect, remove] = branchCalls();
  assert.equal(create.path, '/projects/proj/branches');
  assert.equal(create.authorization, 'Bearer test-key');
  assert.equal(create.body.branch.name, 'deploy-check-42-2');
  assert.equal(create.body.branch.parent_id, 'br-production');
  const hours = (Date.parse(create.body.branch.expires_at) - Date.now()) / 3_600_000;
  assert.ok(hours > 0.9 && hours <= 1, `expires in ${hours} h`);
  assert.deepEqual(create.body.endpoints, [{ type: 'read_write', autoscaling_limit_min_cu: 0.25, autoscaling_limit_max_cu: 0.25 }]);
  assert.deepEqual(connect.query, {
    branch_id: 'br-test',
    database_name: new URL(PRODUCTION).pathname.slice(1),
    role_name: server.username,
  });
  assert.equal(remove.path, '/projects/proj/branches/br-test');
  assert.equal(pending(BRANCH), false, 'the branch was migrated');
  assert.equal(pending(PRODUCTION), true, 'production was not');
});

test('a failing migration stops the deploy, deletes the branch and prints no data', async () => {
  migration('2_bad.sql', "SELECT CAST('ada@example.test' AS int);");
  const { code, out } = await run();
  assert.equal(code, 1, out);
  assert.match(out, /Migration 2 failed/);
  assert.doesNotMatch(out, /ada@example/);
  assert.equal(methods().at(-1), 'DELETE');
});

test('a migration over the limit stops the deploy and deletes the branch', async () => {
  migration('2_slow.sql', 'SELECT pg_sleep(30);');
  const { code, out } = await run({ MIGRATE_TIMEOUT_MS: '2000' });
  assert.equal(code, 1, out);
  assert.match(out, /took more than 2 s/);
  assert.equal(methods().at(-1), 'DELETE');
});

test('a refused branch stops the deploy and says why', async () => {
  migration('2_add.sql', 'ALTER TABLE people ADD COLUMN name text;');
  fake.refuse = (call) => (call.method === 'POST' ? { status: 422, message: 'branches limit exceeded' } : undefined);
  const { code, out } = await run();
  assert.equal(code, 1, out);
  assert.match(out, /could not create the branch.*branches limit exceeded/i);
  assert.equal(pending(BRANCH), true);
});

test('a refused expiry is dropped, and the branch is still deleted', async () => {
  migration('2_add.sql', 'ALTER TABLE people ADD COLUMN name text;');
  fake.refuse = (call) => (call.body?.branch.expires_at ? { status: 403, message: 'expiry not on this plan' } : undefined);
  const { code, out } = await run();
  assert.equal(code, 0, out);
  assert.match(out, /without an expiry/);
  assert.deepEqual(methods(), ['POST', 'POST', 'GET', 'DELETE']);
});

test('a locked project is retried', async () => {
  migration('2_add.sql', 'ALTER TABLE people ADD COLUMN name text;');
  let locked = 2;
  fake.refuse = (call) => (call.method === 'DELETE' && locked-- > 0 ? { status: 423, message: 'locked' } : undefined);
  const { code, out } = await run();
  assert.equal(code, 0, out);
  assert.deepEqual(methods(), ['POST', 'GET', 'DELETE', 'DELETE', 'DELETE']);
});

test('a branch that cannot be deleted is reported', async () => {
  migration('2_add.sql', 'ALTER TABLE people ADD COLUMN name text;');
  fake.refuse = (call) => (call.method === 'DELETE' ? { status: 500, message: 'broken' } : undefined);
  const { code, out } = await run();
  assert.equal(code, 1, out);
  assert.match(out, /delete branch br-test by hand/i);
});

test('a missing key or project stops the deploy', async () => {
  for (const name of ['NEON_API_KEY', 'NEON_PROJECT_ID']) {
    const { code, out } = await run({ [name]: '' });
    assert.equal(code, 1, out);
    assert.match(out, new RegExp(`${name} is empty`));
  }
  assert.deepEqual(fake.calls, []);
});

test('a host that is no compute of the project stops the deploy', async () => {
  migration('2_add.sql', 'ALTER TABLE people ADD COLUMN name text;');
  const other = new URL(PRODUCTION);
  // The same server under another name, which the fake's computes do not have.
  other.hostname = other.hostname === 'localhost' ? '127.0.0.1' : 'localhost';
  const { code, out } = await run({ DATABASE_URL: other.href });
  assert.equal(code, 1, out);
  assert.match(out, /no compute of project proj/);
  assert.deepEqual(methods(), []);
});

test('a branch whose creation got no answer is found by name and deleted', async () => {
  migration('2_add.sql', 'ALTER TABLE people ADD COLUMN name text;');
  fake.loseCreate = true;
  const { code, out } = await run();
  assert.equal(code, 1, out);
  assert.match(out, /could not create the branch/);
  assert.deepEqual(methods(), ['POST', 'GET', 'DELETE']);
  assert.equal(branchCalls().at(-1).path, '/projects/proj/branches/br-test');
});

test('an unavailable Neon is retried', async () => {
  migration('2_add.sql', 'ALTER TABLE people ADD COLUMN name text;');
  let down = 1;
  fake.refuse = (call) => (call.method === 'DELETE' && down-- > 0 ? { status: 503, message: 'later' } : undefined);
  const { code, out } = await run();
  assert.equal(code, 0, out);
  assert.deepEqual(methods(), ['POST', 'GET', 'DELETE', 'DELETE']);
});

// Windows has no signals to send.
test('a cancelled run deletes the branch', { skip: process.platform === 'win32' }, async () => {
  migration('2_slow.sql', 'SELECT pg_sleep(30);');
  let child;
  fake.refuse = (call) => {
    if (call.path.endsWith('/connection_uri')) setTimeout(() => child.kill('SIGINT'), 1000);
    return undefined;
  };
  const { code, out } = await run({}, (started) => (child = started));
  assert.equal(code, 1, out);
  assert.equal(methods().at(-1), 'DELETE');
});

test('a refused key stops the deploy and names the call', async () => {
  migration('2_add.sql', 'ALTER TABLE people ADD COLUMN name text;');
  fake.refuse = () => ({ status: 401, message: 'bad key' });
  const { code, out } = await run();
  assert.equal(code, 1, out);
  assert.match(out, /Neon API GET \/endpoints: 401 bad key/);
});
