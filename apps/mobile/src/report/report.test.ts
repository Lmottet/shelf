import type { ErrorEvent } from '@sentry/react-native';
import { describe, expect, it } from 'vitest';

import { ApiError } from '@shelf/shared';

import { createReporting, type ReportingSdk } from './report';

const DSN = 'https://public@sentry.test/1';
const USER_ID = '0b8f7a3e-5d1c-4c1e-9a55-3f0e2c1d4b6a';

function fakeSdk() {
  const calls = { init: [] as Parameters<ReportingSdk['init']>[0][], users: [] as unknown[], tags: [] as unknown[] };
  const sdk: ReportingSdk = {
    init: (options) => calls.init.push(options),
    captureException: () => undefined,
    setUser: (user) => calls.users.push(user),
    setTag: (key, value) => calls.tags.push([key, value]),
  };
  return { sdk, calls };
}

/** Reporting as a production build with a DSN starts it, and the function that strips its events. */
function started() {
  const { sdk, calls } = fakeSdk();
  const reporting = createReporting(sdk);
  reporting.start({ dsn: DSN, production: true });
  const options = calls.init[0];
  const beforeSend = options?.beforeSend;
  if (!beforeSend) throw new Error('reporting did not start');
  const send = async (event: Partial<ErrorEvent>, error: unknown) => beforeSend({ type: undefined, ...event }, { originalException: error });
  return { reporting, calls, options, send };
}

describe('the setup', () => {
  it.each([
    ['without a DSN', { dsn: undefined, production: true }],
    ['outside a production build', { dsn: DSN, production: false }],
  ])('initialises nothing %s', (_, config) => {
    const { sdk, calls } = fakeSdk();

    createReporting(sdk).start(config);

    expect(calls.init).toEqual([]);
  });

  it('limits what the native SDK, which never calls beforeSend, can carry', () => {
    const { options } = started();

    expect(options).toMatchObject({
      dsn: DSN,
      environment: 'production',
      defaultIntegrations: false,
      sendDefaultPii: false,
      maxBreadcrumbs: 0,
      attachScreenshot: false,
      attachViewHierarchy: false,
      attachThreads: false,
      enableAutoSessionTracking: false,
      sendClientReports: false,
      enableNetworkEventBreadcrumbs: false,
      enableActivityLifecycleBreadcrumbs: false,
      enableAppLifecycleBreadcrumbs: false,
      enableSystemEventBreadcrumbs: false,
      enableAppComponentBreadcrumbs: false,
    });
    // Present at all, even as 0, they would switch tracing or replay on.
    for (const key of ['tracesSampleRate', 'replaysSessionSampleRate', 'replaysOnErrorSampleRate']) expect(options).not.toHaveProperty(key);
  });
});

describe('what leaves', () => {
  const full: Partial<ErrorEvent> = {
    event_id: 'e1',
    release: 'dev.lmottet.shelf@0.1.0+3',
    dist: '3',
    platform: 'javascript',
    message: 'bo@example.com',
    exception: {
      values: [
        {
          type: 'ApiError',
          value: '500 internal: bo@example.com wrote "my private note" (request req-500)',
          stacktrace: {
            frames: [{ function: 'unwrap', filename: 'app:///index.android.bundle', lineno: 1, colno: 2, vars: { token: 'secret' } }],
          },
        },
      ],
    },
    debug_meta: { images: [{ type: 'sourcemap', debug_id: 'd1', code_file: 'app:///index.android.bundle' }] },
    breadcrumbs: [{ message: 'bo@example.com' }],
    contexts: { device: { name: 'Bo’s phone' } },
    extra: { note: 'my private note' },
    request: { url: 'https://api.test/me?token=secret' },
    tags: { route: '/(app)', 'expo.updates.update_id': 'u1', note: 'my private note' },
    user: { id: 'installation-id', email: 'bo@example.com', ip_address: '10.0.0.1' },
    server_name: 'Bo’s phone',
  };
  const failure = new ApiError(
    { kind: 'problem', status: 500, code: 'internal', title: 't', detail: 'bo@example.com wrote "my private note"', requestId: 'req-500' },
    'GET /me',
  );

  it('keeps the stack, release, route, update, request_id and User UUID, and nothing else', async () => {
    const { reporting, send } = started();
    reporting.identify(USER_ID);

    expect(await send(full, failure)).toEqual({
      type: undefined,
      event_id: 'e1',
      release: 'dev.lmottet.shelf@0.1.0+3',
      dist: '3',
      platform: 'javascript',
      environment: undefined,
      fingerprint: ['api', 'GET /me', '500', 'internal'],
      exception: {
        values: [
          {
            type: 'ApiError',
            value: '500 internal',
            mechanism: undefined,
            stacktrace: { frames: [{ function: 'unwrap', filename: 'app:///index.android.bundle', lineno: 1, colno: 2 }] },
          },
        ],
      },
      debug_meta: { images: [{ type: 'sourcemap', debug_id: 'd1', code_file: 'app:///index.android.bundle' }] },
      tags: { route: '/(app)', 'expo.updates.update_id': 'u1', request_id: 'req-500' },
      user: { id: USER_ID },
    });
  });

  it('keeps a captured message, scrubbed, as the SDK makes it: its own original exception, with a stack', async () => {
    const { send } = started();
    const said = 'no such user bo@example.com';

    expect(await send({ level: 'info', message: said, exception: { values: [{ value: said }] } }, said)).toMatchObject({
      message: 'no such user ?',
    });
  });

  it('keeps nothing of a thrown string', async () => {
    const { send } = started();
    const thrown = 'my private note';

    expect(JSON.stringify(await send({ level: 'error', message: thrown }, thrown))).not.toContain(thrown);
  });

  it('drops expected failures: a refusal, something not found, no network', async () => {
    const { send } = started();
    const notFound = new ApiError({ kind: 'problem', status: 404, code: 'not_found', title: 't', detail: 'd', requestId: 'r' });

    expect(await send(full, notFound)).toBeNull();
    expect(await send(full, new ApiError({ kind: 'network', cause: new TypeError('Network request failed') }))).toBeNull();
  });
});

describe('who and where', () => {
  it('tells the SDK the UUID alone, once per change, so native crashes carry it', () => {
    const { reporting, calls } = started();

    reporting.identify(USER_ID);
    reporting.identify(USER_ID);
    reporting.identify(undefined);

    expect(calls.users).toEqual([{ id: USER_ID }, null]);
  });

  it('tags the route by the names of its files, never a URL', () => {
    const { reporting, calls } = started();

    reporting.route(['(app)', 'editions', '[id]']);

    expect(calls.tags).toEqual([['route', '/(app)/editions/[id]']]);
  });
});
