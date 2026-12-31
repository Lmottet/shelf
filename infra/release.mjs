// The shell of release.yml and rollback.yml, one command per step, so that it is tested before a
// release depends on it: node infra/release.mjs <check-rollback|preflight|running|deploy|wait|latest>.
// Everything comes from the environment. The deploy hook holds a key: it is never printed.
import { execFileSync } from 'node:child_process';
import { setTimeout as sleep } from 'node:timers/promises';
import { pathToFileURL } from 'node:url';

const imageName = (owner) => `ghcr.io/${owner.toLowerCase()}/shelf-api`;
const run = (command, args) => execFileSync(command, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] });

/** Refuses a Rollback to what was never released: not a full SHA, not on main, or with no image. */
export function checkRollback({ SHA, OWNER }, exec = run) {
  if (!/^[0-9a-f]{40}$/.test(SHA ?? '')) throw new Error('sha must be 40 hex chars');
  try {
    exec('git', ['merge-base', '--is-ancestor', SHA, 'origin/main']);
  } catch {
    throw new Error(`${SHA} is not on main`);
  }
  const image = `${imageName(OWNER)}:sha-${SHA}`;
  try {
    exec('docker', ['manifest', 'inspect', image]);
  } catch {
    throw new Error(`There is no image ${image}, or the registry could not be read (see above)`);
  }
}

/** A secret that wasn't passed or set is just empty, and must be found before production is touched. */
export function preflight(env) {
  const needed = [
    ['API_BASE_URL', 'the Actions variables'],
    ['RENDER_DEPLOY_HOOK', 'the production environment'],
  ];
  if (env.MIGRATE === 'true') {
    needed.push(
      ['NEON_DIRECT_URL', 'the production environment'],
      ['NEON_API_KEY', 'the production environment'],
      ['NEON_PROJECT_ID', 'the Actions variables'],
    );
  }
  const missing = needed.filter(([name]) => !env[name]).map(([name, where]) => `${name} is empty. Set it in ${where}.`);
  if (missing.length > 0) throw new Error(missing.join(' '));
}

/**
 * CI's previous-release check ran against the commit before this one. Warns when something else is
 * running and migrations were added since it: a failed or replaced Deploy, or a Rollback. Only
 * warns, so that the Deploy which repairs one is never blocked.
 */
export async function running({ API_BASE_URL, SHA }, exec = run, log = console.log) {
  try {
    // The host sleeps when idle and takes about a minute to wake.
    const answer = await fetch(`${API_BASE_URL}/healthz`, { signal: AbortSignal.timeout(90_000) });
    const live = answer.ok ? (await answer.json()).sha : undefined;
    // Checked before git is given it: it comes from outside.
    if (!/^[0-9a-f]{40}$/.test(live ?? '')) throw new Error(`/healthz named no commit (status ${answer.status})`);
    const checked = exec('git', ['rev-parse', `${SHA}^`]).trim();
    if (live === checked || live === SHA) return;
    const added = exec('git', ['diff', '--name-only', '--diff-filter=A', live, SHA, '--', 'apps/api/migrations']).trim();
    if (!added) return;
    log(`::warning::${live} is running, but the migrations were checked against ${checked}. Make sure it copes with: ${added.split('\n').join(' ')}`);
  } catch (error) {
    log(`::warning::The migrations could not be compared with the running release: ${error.message}`);
  }
}

/** Tells Render to run the commit's image. */
export async function deploy({ RENDER_DEPLOY_HOOK, OWNER, SHA }) {
  const image = `${imageName(OWNER)}:sha-${SHA}`;
  let status;
  try {
    const hook = `${RENDER_DEPLOY_HOOK}&imgURL=${encodeURIComponent(image)}`;
    ({ status } = await fetch(hook, { method: 'POST', redirect: 'manual' }));
  } catch (error) {
    // Not the error itself: it may quote the hook.
    throw new Error(`the Render deploy hook could not be called (${error.cause?.code ?? error.name})`);
  }
  if (status >= 400) throw new Error(`the Render deploy hook answered ${status}`);
}

/** Waits until /healthz reports the commit, for HEALTH_TIMEOUT seconds however long each try takes. */
export async function wait({ API_BASE_URL, SHA, HEALTH_TIMEOUT = '600' }, { pause = 10_000 } = {}) {
  const deadline = Date.now() + Number(HEALTH_TIMEOUT) * 1000;
  for (let attempt = 1; Date.now() < deadline; attempt += 1) {
    let got;
    try {
      const signal = AbortSignal.timeout(Math.max(1, Math.min(deadline - Date.now(), 20_000)));
      const answer = await fetch(`${API_BASE_URL}/healthz`, { signal });
      if (answer.ok) got = (await answer.json()).sha;
    } catch {
      // Asleep or restarting: asked again.
    }
    console.log(`attempt ${attempt}: ${got ?? 'no answer'}`);
    if (got === SHA) return;
    await sleep(Math.max(0, Math.min(deadline - Date.now(), pause)));
  }
  throw new Error(`healthz never reported ${SHA} within ${HEALTH_TIMEOUT}s`);
}

/** Copies the manifest in the registry, so that both tags keep one digest: no layer is pulled. */
export function latest({ OWNER, SHA }, exec = run) {
  const image = imageName(OWNER);
  const released = `${image}:sha-${SHA}`;
  exec('docker', ['buildx', 'imagetools', 'create', '--prefer-index=false', '--tag', `${image}:latest`, released]);
  const digest = (tag) => exec('docker', ['buildx', 'imagetools', 'inspect', tag, '--format', '{{.Manifest.Digest}}']).trim();
  const want = digest(released);
  const got = digest(`${image}:latest`);
  if (got !== want) throw new Error(`latest has digest ${got}, not ${want}`);
}

const commands = { 'check-rollback': checkRollback, preflight, running: (env) => running(env), deploy, wait, latest };

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const command = commands[process.argv[2]];
  if (!command) throw new Error(`no such command: ${process.argv[2]}`);
  try {
    await command(process.env);
  } catch (error) {
    console.error(`::error::${error.message}`);
    process.exit(1);
  }
}
