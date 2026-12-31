// The release's and the rollback's steps, against a local server for Render and /healthz, with git
// and docker stubbed.
//
//   node --test infra/release.test.mjs
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { createServer } from 'node:http';
import { after, before, beforeEach, test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { checkRollback, deploy, latest, preflight, running, wait } from './release.mjs';

const SHA = 'a'.repeat(40);
const IMAGE = `ghcr.io/owner/shelf-api:sha-${SHA}`;

let server;
let url;
let requests;
/** Answers one request: [status, body]. */
let answer;

before(async () => {
  server = createServer((req, res) => {
    requests.push(`${req.method} ${req.url}`);
    const [status, body] = answer();
    res.writeHead(status).end(body);
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  url = `http://127.0.0.1:${server.address().port}`;
});
after(() => server.close());
beforeEach(() => {
  requests = [];
  answer = () => [200, ''];
});

/** git and docker: records each call, and `reply` answers or throws. */
function stub(reply = () => '') {
  const calls = [];
  const exec = (command, args) => {
    calls.push([command, ...args].join(' '));
    return reply(command, args);
  };
  return { calls, exec };
}
const fail = () => {
  throw new Error('exit 1');
};

test('a Rollback takes a commit of main that has an image', () => {
  const { calls, exec } = stub();
  checkRollback({ SHA, OWNER: 'Owner' }, exec);
  assert.deepEqual(calls, [`git merge-base --is-ancestor ${SHA} origin/main`, `docker manifest inspect ${IMAGE}`]);
});

test('a Rollback refuses anything else, before asking docker', () => {
  const short = stub();
  assert.throws(() => checkRollback({ SHA: 'abc123', OWNER: 'o' }, short.exec), /40 hex/);
  assert.deepEqual(short.calls, []);
  const elsewhere = stub(fail);
  assert.throws(() => checkRollback({ SHA, OWNER: 'o' }, elsewhere.exec), /not on main/);
  assert.equal(elsewhere.calls.length, 1);
  const unpublished = stub((command) => (command === 'docker' ? fail() : ''));
  assert.throws(() => checkRollback({ SHA, OWNER: 'o' }, unpublished.exec), /no image/);
});

test('the preflight names every missing setting', () => {
  const set = { API_BASE_URL: 'u', RENDER_DEPLOY_HOOK: 'h' };
  preflight({ ...set, MIGRATE: 'false' });
  preflight({ ...set, MIGRATE: 'true', NEON_DIRECT_URL: 'd', NEON_API_KEY: 'k', NEON_PROJECT_ID: 'p' });
  assert.throws(() => preflight({ MIGRATE: 'false' }), /API_BASE_URL.*RENDER_DEPLOY_HOOK/s);
  assert.throws(() => preflight({ ...set, MIGRATE: 'true' }), /NEON_DIRECT_URL.*NEON_API_KEY.*NEON_PROJECT_ID/s);
});

/** What `running` logs when `live` answers and `added` migrations came since. */
async function compared(live, { added = '', checked = 'b'.repeat(40) } = {}) {
  answer = () => [200, JSON.stringify({ sha: live })];
  const lines = [];
  const { exec } = stub((_, args) => (args[0] === 'rev-parse' ? `${checked}\n` : added));
  await running({ API_BASE_URL: url, SHA }, exec, (line) => lines.push(line));
  return lines;
}

test('nothing is said when the release checked against is running, or no migration came since', async () => {
  const added = 'apps/api/migrations/2_new.sql\n';
  assert.deepEqual(await compared('b'.repeat(40), { added }), []);
  assert.deepEqual(await compared(SHA, { added }), []);
  assert.deepEqual(await compared('c'.repeat(40)), []);
});

test('another running release with migrations since is warned about, not refused', async () => {
  const live = 'c'.repeat(40);
  const [line, ...rest] = await compared(live, { added: 'apps/api/migrations/2_a.sql\napps/api/migrations/3_b.sql\n' });
  assert.match(line, new RegExp(`^::warning::${live} is running.*2_a\\.sql apps/api/migrations/3_b\\.sql$`));
  assert.deepEqual(rest, []);
});

test('a running release that cannot be compared is warned about, not refused', async () => {
  const [unnamed] = await compared('--output=x');
  assert.match(unnamed, /^::warning::.*named no commit/);
  answer = () => [200, JSON.stringify({ sha: 'c'.repeat(40) })];
  const lines = [];
  await running({ API_BASE_URL: url, SHA }, stub(fail).exec, (line) => lines.push(line));
  assert.match(lines[0], /^::warning::.*exit 1/);
});

test('the hook is called with the image of the commit', async () => {
  await deploy({ RENDER_DEPLOY_HOOK: `${url}/deploy/srv?key=k`, OWNER: 'Owner', SHA });
  assert.deepEqual(requests, [`POST /deploy/srv?key=k&imgURL=${encodeURIComponent(IMAGE)}`]);
});

test('a hook that refuses or cannot be called fails without printing it', async () => {
  answer = () => [401, ''];
  await assert.rejects(deploy({ RENDER_DEPLOY_HOOK: `${url}/d?key=secret`, OWNER: 'o', SHA }), (error) => {
    assert.match(error.message, /401/);
    assert.doesNotMatch(error.message, /secret/);
    return true;
  });
  await assert.rejects(deploy({ RENDER_DEPLOY_HOOK: 'not a url?key=secret', OWNER: 'o', SHA }), (error) => {
    assert.doesNotMatch(error.message, /secret/);
    return true;
  });
});

test('the wait ends once /healthz reports the commit', async () => {
  const answers = [
    [503, ''],
    [200, '{"sha":"old"}'],
    [200, JSON.stringify({ sha: SHA })],
  ];
  answer = () => answers.shift();
  await wait({ API_BASE_URL: url, SHA, HEALTH_TIMEOUT: '30' }, { pause: 1 });
  assert.deepEqual(requests, Array(3).fill('GET /healthz'));
});

test('the wait gives up after its time', async () => {
  answer = () => [200, '{"sha":"old"}'];
  await assert.rejects(wait({ API_BASE_URL: url, SHA, HEALTH_TIMEOUT: '1' }, { pause: 100 }), /never reported/);
});

test(':latest is moved to the released image and checked', () => {
  const { calls, exec } = stub((_, args) => (args.includes('inspect') ? 'sha256:one\n' : ''));
  latest({ OWNER: 'Owner', SHA }, exec);
  assert.equal(calls[0], `docker buildx imagetools create --prefer-index=false --tag ghcr.io/owner/shelf-api:latest ${IMAGE}`);
  const moved = stub((_, args) => (args.some((arg) => arg.endsWith(':latest')) ? 'sha256:two' : 'sha256:one'));
  assert.throws(() => latest({ OWNER: 'o', SHA }, moved.exec), /sha256:two, not sha256:one/);
});

test('run as a step, a failure is an annotation and a failed exit', async () => {
  const script = fileURLToPath(new URL('release.mjs', import.meta.url));
  const { code, stderr } = await new Promise((resolve) => {
    execFile(process.execPath, [script, 'preflight'], { env: { MIGRATE: 'false' } }, (error, _, stderr) => resolve({ code: error?.code, stderr }));
  });
  assert.equal(code, 1);
  assert.match(stderr, /^::error::API_BASE_URL is empty/);
});
