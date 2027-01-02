import { QueryClient } from '@tanstack/react-query';

import { afterEach, describe, expect, it, vi } from 'vitest';

import { healthz, type Me } from '@shelf/contract';
import { ApiError } from '@shelf/shared';

import { connectApi, connection, unwrap } from '@/libs/api';
import { deferred, fakeGoogle, memoryStore } from '@/test/fakes';

import { createSession } from './session';
import type { GoogleSignInResult } from './types';

const BASE = 'https://api.test';
const TOKEN = 'shelf-session-token';
const NEXT_TOKEN = 'shelf-next-session-token';
const ADA: Me = {
  id: '0b8f7a3e-5d1c-4c1e-9a55-3f0e2c1d4b6a',
  email: 'ada@example.com',
  display_name: 'Ada',
  google_name: 'Ada Lovelace',
  role: 'admin',
  language: 'fr',
  organiser: false,
};
const NEWCOMER: Me = { ...ADA, display_name: null, role: 'member' };

const problem = (status: number, code: string) =>
  Response.json(
    { type: 'about:blank', title: code, status, detail: code, code, request_id: 'req-1' },
    { status, headers: { 'content-type': 'application/problem+json' } },
  );

type Route = 'POST /auth/google/mobile' | 'GET /me' | 'PATCH /me' | 'POST /auth/logout' | 'GET /healthz';
type Answer = () => Response | Promise<Response>;

/**
 * The outside world: Google, the API (a scripted `fetch` recording every request) and the secure
 * store. The session itself, the contract client and `unwrap` are the real ones.
 */
function harness({
  me = ADA,
  google = fakeGoogle(),
  store = memoryStore(),
}: { me?: Me; google?: ReturnType<typeof fakeGoogle>; store?: ReturnType<typeof memoryStore> } = {}) {
  const queryClient = new QueryClient();
  const calls: { route: string; authorization: string | null; body?: unknown }[] = [];
  // As the API does, each sign-in gets its own token.
  let issued = 0;
  const answers: Record<Route, Answer> = {
    'POST /auth/google/mobile': () => {
      issued += 1;
      return Response.json({ token: issued === 1 ? TOKEN : NEXT_TOKEN, expires_at: '2027-06-01T00:00:00Z' });
    },
    'GET /me': () => Response.json(me),
    'PATCH /me': () => Response.json({ ...me, display_name: 'Ada' }),
    'POST /auth/logout': () => new Response(null, { status: 204 }),
    'GET /healthz': () => Response.json({ status: 'ok', sha: 'abc1234' }),
  };

  vi.stubGlobal('fetch', async (input: Request) => {
    const route = `${input.method} ${new URL(input.url).pathname}`;
    const text = await input.clone().text();
    calls.push({ route, authorization: input.headers.get('authorization'), body: text ? JSON.parse(text) : undefined });
    const answer = answers[route as Route] as Answer | undefined;
    if (!answer) return problem(404, 'not_found');
    return answer();
  });
  connectApi(BASE);

  const reported: unknown[] = [];
  const identified: (string | undefined)[] = [];
  const reporting = { reportError: (error: unknown) => reported.push(error), identify: (id: string | undefined) => identified.push(id) };
  const session = createSession({ api: connection, google, store, queryClient, reporting });
  return {
    session,
    reported,
    identified,
    state: () => session.getState(),
    google,
    store,
    queryClient,
    calls,
    answers,
    routes: () => calls.map((c) => c.route),
  };
}

const unreachable = () => {
  throw new TypeError('Network request failed');
};

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('sign-in', () => {
  it('trades the Google ID token for a Session, stores it and shows home', async () => {
    const h = harness();
    await h.state().signIn();

    expect(h.state().status).toBe('signedIn');
    expect(h.state().me?.display_name).toBe('Ada');
    expect(h.calls[0]).toEqual({ route: 'POST /auth/google/mobile', authorization: null, body: { id_token: 'google-id-token' } });
    expect(h.calls[1]).toMatchObject({ route: 'GET /me', authorization: `Bearer ${TOKEN}` });
    expect(h.store.data.get('session.token')).toBe(TOKEN);
  });

  it('signs in when only the User cannot be cached', async () => {
    const h = harness();
    const set = h.store.set.bind(h.store);
    h.store.set = (key, value) => (key === 'session.me' ? Promise.reject(new Error('disk full')) : set(key, value));
    await h.state().signIn();

    expect(h.state().status).toBe('signedIn');
    expect(h.store.data.get('session.token')).toBe(TOKEN);
  });

  it('asks a User without a display name to choose one first', async () => {
    const h = harness({ me: NEWCOMER });
    await h.state().signIn();

    expect(h.state().status).toBe('needsDisplayName');
    expect(h.state().me?.google_name).toBe('Ada Lovelace');
  });

  it('shows "not invited" when the API refuses, without treating it as an ended Session', async () => {
    const h = harness();
    h.answers['POST /auth/google/mobile'] = () => problem(401, 'unauthenticated');
    await h.state().signIn();

    expect(h.state()).toMatchObject({ status: 'signedOut', error: 'refused', notice: undefined, signingIn: false });
    expect(h.store.data.size).toBe(0);
    expect(h.routes()).toEqual(['POST /auth/google/mobile']);
    // So the picker offers every account on the next try.
    expect(h.google.signOuts).toBe(1);
  });

  it('says the account is disabled when the API says so', async () => {
    const h = harness();
    h.answers['POST /auth/google/mobile'] = () => problem(403, 'user_disabled');
    await h.state().signIn();

    expect(h.state()).toMatchObject({ status: 'signedOut', error: 'disabled', signingIn: false });
    expect(h.store.data.size).toBe(0);
    // So the picker offers every account on the next try.
    expect(h.google.signOuts).toBe(1);
  });

  it.each([
    ['the API cannot reach Google (502)', () => problem(502, 'upstream')],
    ['the API is too busy or waking up (503)', () => problem(503, 'unavailable')],
    ['the API cannot be reached', unreachable],
  ])('shows "unavailable" when %s', async (_, answer) => {
    const h = harness();
    h.answers['POST /auth/google/mobile'] = answer;
    await h.state().signIn();

    expect(h.state()).toMatchObject({ status: 'signedOut', error: 'unavailable' });
    expect(h.store.data.size).toBe(0);
  });

  it.each<[string, GoogleSignInResult, string]>([
    ['the picker is cancelled', { type: 'cancelled' }, 'cancelled'],
    ['Google is unavailable', { type: 'error', reason: 'unavailable' }, 'unavailable'],
    ['Google fails', { type: 'error', reason: 'failed' }, 'failed'],
  ])('stays on sign-in without calling the API when %s', async (_, result, error) => {
    const h = harness({ google: fakeGoogle(result) });
    await h.state().signIn();

    expect(h.state()).toMatchObject({ status: 'signedOut', error, signingIn: false });
    expect(h.calls).toEqual([]);
  });

  it('reports why Google failed, since nothing else would', async () => {
    const cause = new Error('DEVELOPER_ERROR');
    const h = harness({ google: fakeGoogle({ type: 'error', reason: 'failed', cause }) });
    await h.state().signIn();

    expect(h.reported).toEqual([cause]);
  });

  it('runs one sign-in at a time and reports it as running', async () => {
    const h = harness();
    const first = h.state().signIn();
    expect(h.state().signingIn).toBe(true);
    await h.state().signIn();
    await first;

    expect(h.routes().filter((r) => r === 'POST /auth/google/mobile')).toHaveLength(1);
    expect(h.state().signingIn).toBe(false);
  });

  it('clears the last error and notice when the User tries again', async () => {
    const h = harness({ google: fakeGoogle({ type: 'error', reason: 'failed' }) });
    await h.state().signIn();
    h.session.setState({ notice: 'sessionEnded' });
    await h.state().signIn();

    expect(h.state()).toMatchObject({ status: 'signedIn', error: undefined, notice: undefined });
  });

  it('gives the Session back and says it failed when the token cannot be stored', async () => {
    const h = harness();
    h.store.set = () => Promise.reject(new Error('Keystore unavailable'));
    await h.state().signIn();

    expect(h.state()).toMatchObject({ status: 'signedOut', error: 'failed', signingIn: false });
    expect(connection.bearer()).toBeUndefined();
    expect(h.calls.at(-1)).toMatchObject({ route: 'POST /auth/logout', authorization: `Bearer ${TOKEN}` });
  });

  it('gives the Session back when /me cannot be loaded right after the exchange', async () => {
    const h = harness();
    h.answers['GET /me'] = unreachable;
    await h.state().signIn();

    expect(h.state()).toMatchObject({ status: 'signedOut', error: 'unavailable' });
    expect(h.store.data.size).toBe(0);
    expect(h.calls.at(-1)).toMatchObject({ route: 'POST /auth/logout', authorization: `Bearer ${TOKEN}` });
  });
});

describe('error reports', () => {
  const broken = () => problem(500, 'internal');

  it.each<[string, Route, (h: ReturnType<typeof harness>) => Promise<unknown>]>([
    ['the sign-in exchange', 'POST /auth/google/mobile', (h) => h.state().signIn()],
    ['/me', 'GET /me', (h) => h.state().signIn()],
    [
      'saving a display name',
      'PATCH /me',
      (h) =>
        h
          .state()
          .signIn()
          .then(() => h.state().chooseDisplayName('Ada', 'fr')),
    ],
    [
      'switching language',
      'PATCH /me',
      (h) =>
        h
          .state()
          .signIn()
          .then(() => h.state().switchLanguage('en')),
    ],
    [
      'logout',
      'POST /auth/logout',
      (h) =>
        h
          .state()
          .signIn()
          .then(() => h.state().signOut()),
    ],
  ])('hand over, once, the failure of %s', async (_, route, act) => {
    const h = harness();
    h.answers[route] = broken;

    await act(h);

    expect(h.reported).toHaveLength(1);
    expect(h.reported[0]).toMatchObject({ status: 500, code: 'internal', requestId: 'req-1' });
  });

  it('are told who is signed in, and when nobody is', async () => {
    const h = harness();

    await h.state().signIn();
    expect(h.identified.at(-1)).toBe(ADA.id);

    await h.state().signOut();
    expect(h.identified.at(-1)).toBeUndefined();
  });
});

describe('bootstrap', () => {
  it('shows sign-in without calling the API when no token is stored', async () => {
    const h = harness();
    await h.state().bootstrap();

    expect(h.state().status).toBe('signedOut');
    expect(h.calls).toEqual([]);
  });

  it('shows the cached User at once, then revalidates in the background', async () => {
    const cached = { ...ADA, display_name: 'Old name' };
    const h = harness({ store: memoryStore({ 'session.token': TOKEN, 'session.me': JSON.stringify(cached) }) });
    const held = deferred<Response>();
    h.answers['GET /me'] = () => held.promise;

    const { revalidated } = await h.state().bootstrap();
    expect(h.state()).toMatchObject({ status: 'signedIn', me: { display_name: 'Old name' } });

    held.resolve(Response.json(ADA));
    await revalidated;
    expect(h.state().me?.display_name).toBe('Ada');
    expect(h.calls).toEqual([{ route: 'GET /me', authorization: `Bearer ${TOKEN}`, body: undefined }]);
    expect(JSON.parse(h.store.data.get('session.me') ?? '')).toEqual(ADA);
  });

  it('keeps showing the cached User when revalidation cannot reach the API', async () => {
    const h = harness({ store: memoryStore({ 'session.token': TOKEN, 'session.me': JSON.stringify(ADA) }) });
    h.answers['GET /me'] = unreachable;
    await (
      await h.state().bootstrap()
    ).revalidated;

    expect(h.state()).toMatchObject({ status: 'signedIn', me: ADA });
    expect(h.store.data.get('session.token')).toBe(TOKEN);
  });

  it('still shows a User cached before Me had a language', async () => {
    const { language: _, ...cached } = ADA;
    const h = harness({ store: memoryStore({ 'session.token': TOKEN, 'session.me': JSON.stringify(cached) }) });
    h.answers['GET /me'] = unreachable;
    await (
      await h.state().bootstrap()
    ).revalidated;

    expect(h.state()).toMatchObject({ status: 'signedIn', me: ADA });
  });

  it('ends the Session when revalidation finds it revoked', async () => {
    const h = harness({ store: memoryStore({ 'session.token': TOKEN, 'session.me': JSON.stringify(ADA) }) });
    h.answers['GET /me'] = () => problem(401, 'unauthenticated');
    await (
      await h.state().bootstrap()
    ).revalidated;

    expect(h.state()).toMatchObject({ status: 'signedOut', notice: 'sessionEnded' });
    expect(h.store.data.size).toBe(0);
  });

  it('loads /me before showing anything when nothing is cached', async () => {
    const h = harness({ me: NEWCOMER, store: memoryStore({ 'session.token': TOKEN }) });
    const booting = h.state().bootstrap();
    expect(h.state().status).toBe('loading');
    await booting;

    expect(h.state().status).toBe('needsDisplayName');
    expect(h.routes()).toEqual(['GET /me']);
  });

  it('keeps the token but shows sign-in with "unavailable" when /me cannot be reached and nothing is cached', async () => {
    const h = harness({ store: memoryStore({ 'session.token': TOKEN }) });
    h.answers['GET /me'] = unreachable;
    await h.state().bootstrap();

    expect(h.state()).toMatchObject({ status: 'signedOut', error: 'unavailable' });
    expect(h.state().notice).toBeUndefined();
    // An outage is not a sign-out: the next launch tries the same Session again.
    expect(h.store.data.get('session.token')).toBe(TOKEN);
  });

  it('shows sign-in when the secure store cannot be read (e.g. its key was invalidated)', async () => {
    const store = memoryStore({ 'session.token': TOKEN, 'session.me': JSON.stringify(ADA) });
    store.get = () => Promise.reject(new Error('KeyPermanentlyInvalidatedException'));
    const h = harness({ store });
    await h.state().bootstrap();

    expect(h.state().status).toBe('signedOut');
    expect(h.calls).toEqual([]);
    expect(h.store.data.size).toBe(0);
  });

  it('signs in afresh, without the unverified token, after a launch that could not reach the API', async () => {
    const h = harness({ store: memoryStore({ 'session.token': 'old-token' }) });
    h.answers['GET /me'] = unreachable;
    await h.state().bootstrap();
    h.answers['GET /me'] = () => Response.json(ADA);
    await h.state().signIn();

    expect(h.calls.find((c) => c.route === 'POST /auth/google/mobile')?.authorization).toBeNull();
    expect(h.state().status).toBe('signedIn');
    expect(h.store.data.get('session.token')).toBe(TOKEN);
  });

  it('survives a restart: a second launch finds the Session the first one stored', async () => {
    const first = harness();
    await first.state().signIn();

    const second = harness({ store: memoryStore(Object.fromEntries(first.store.data)) });
    await (
      await second.state().bootstrap()
    ).revalidated;
    expect(second.state()).toMatchObject({ status: 'signedIn', me: ADA });
    expect(second.calls).toEqual([{ route: 'GET /me', authorization: `Bearer ${TOKEN}`, body: undefined }]);
  });
});

describe('an ended Session', () => {
  async function signedIn() {
    const h = harness();
    await h.state().signIn();
    h.calls.length = 0;
    return h;
  }

  /** Holds the next `/me` until the test releases it with `answer`. */
  async function holdMe(h: ReturnType<typeof harness>, answer: () => Response) {
    const held = deferred<Response>();
    h.answers['GET /me'] = () => held.promise;
    const revalidating = h.state().revalidate();
    await vi.waitFor(() => {
      expect(h.routes()).toContain('GET /me');
    });
    return async () => {
      held.resolve(answer());
      await revalidating;
      // Sign-out cancelled the query, so `revalidating` may settle first: let the held answer run its course.
      await new Promise((resolve) => setTimeout(resolve, 50));
    };
  }

  it('returns to sign-in with "session ended" and clears everything on a 401', async () => {
    const h = await signedIn();
    // What a screen had loaded for this User.
    h.queryClient.setQueryData(['healthz'], { status: 'ok', sha: 'abc1234' });
    h.answers['GET /me'] = () => problem(401, 'unauthenticated');
    await h.state().revalidate();

    expect(h.state()).toMatchObject({ status: 'signedOut', notice: 'sessionEnded', me: undefined });
    expect(h.store.data.size).toBe(0);
    expect(h.queryClient.getQueryCache().getAll()).toHaveLength(0);
    // No silent re-sign-in, and nothing left to revoke.
    expect(h.routes()).toEqual(['GET /me']);
  });

  it("ends on a 401 from any screen's call, and later calls carry no token", async () => {
    const h = await signedIn();
    h.answers['GET /healthz'] = () => problem(401, 'unauthenticated');
    await expect(unwrap(healthz())).rejects.toThrow();

    await vi.waitFor(() => {
      expect(h.store.data.size).toBe(0);
    });
    expect(h.state()).toMatchObject({ status: 'signedOut', notice: 'sessionEnded' });
    h.answers['GET /healthz'] = () => Response.json({ status: 'ok', sha: 'abc1234' });
    await unwrap(healthz());
    expect(h.calls.at(-1)?.authorization).toBeNull();
  });

  it('a /me answering after sign-out does not restore the User', async () => {
    const h = await signedIn();
    const release = await holdMe(h, () => Response.json(ADA));
    await h.state().signOut();
    await release();

    expect(h.state()).toMatchObject({ status: 'signedOut', me: undefined, notice: undefined });
    expect(h.store.data.size).toBe(0);
    expect(h.queryClient.getQueryCache().getAll()).toHaveLength(0);
  });

  it('a 401 answering after sign-out does not turn it into "session ended"', async () => {
    const h = await signedIn();
    const release = await holdMe(h, () => problem(401, 'unauthenticated'));
    await h.state().signOut();
    await release();

    expect(h.state()).toMatchObject({ status: 'signedOut', notice: undefined });
  });

  it('a 401 from the previous Session does not end the next one', async () => {
    const h = await signedIn();
    const release = await holdMe(h, () => problem(401, 'unauthenticated'));
    await h.state().signOut();
    h.answers['GET /me'] = () => Response.json(ADA);
    await h.state().signIn();
    await release();

    expect(h.state().status).toBe('signedIn');
    expect(h.store.data.get('session.token')).toBe(NEXT_TOKEN);
  });

  it("a screen's call from the previous Session does not end the next one", async () => {
    const h = await signedIn();
    const held = deferred<Response>();
    h.answers['GET /healthz'] = () => held.promise;
    // As a screen does: through the app's `unwrap`, not the Session's own calls.
    const screen = unwrap(healthz()).catch((error: unknown) => error);
    await vi.waitFor(() => {
      expect(h.routes()).toContain('GET /healthz');
    });
    await h.state().signOut();
    await h.state().signIn();
    held.resolve(problem(401, 'unauthenticated'));

    expect(await screen).toBeInstanceOf(ApiError);
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(h.state()).toMatchObject({ status: 'signedIn', notice: undefined });
    expect(h.store.data.get('session.token')).toBe(NEXT_TOKEN);
  });

  it('a /me that lands while signing out leaves no cached User behind', async () => {
    const h = await signedIn();
    // The answer is in, but writing it to the secure store is slow: sign-out runs in between.
    const write = deferred<undefined>();
    const set = h.store.set;
    h.store.set = async (key, value) => {
      await write.promise;
      await set(key, value);
    };
    const revalidating = h.state().revalidate();
    await vi.waitFor(() => {
      expect(h.routes()).toContain('GET /me');
    });
    await new Promise((resolve) => setTimeout(resolve, 10));
    await h.state().signOut();
    write.resolve(undefined);
    await revalidating;

    expect(h.state()).toMatchObject({ status: 'signedOut', me: undefined });
    expect(h.store.data.size).toBe(0);
  });
});

describe('choosing a display name', () => {
  async function needingAName() {
    const h = harness({ me: NEWCOMER });
    await h.state().signIn();
    h.calls.length = 0;
    return h;
  }

  it.each([
    ['empty', '   '],
    ['too_long', 'a'.repeat(41)],
    ['control_characters', 'Ada\u0007'],
  ])('refuses a name that is %s without calling the API', async (reason, input) => {
    const h = await needingAName();

    expect(await h.state().chooseDisplayName(input, 'en')).toEqual({ reason });
    expect(h.calls).toEqual([]);
    expect(h.state().status).toBe('needsDisplayName');
  });

  it('shows home when the saved User cannot be cached', async () => {
    const h = await needingAName();
    h.store.set = () => Promise.reject(new Error('disk full'));

    expect(await h.state().chooseDisplayName('Ada', 'en')).toBeUndefined();
    expect(h.state()).toMatchObject({ status: 'signedIn', me: { display_name: 'Ada' } });
    expect(h.reported).toHaveLength(1);
  });

  it('saves the trimmed name with the language on screen, keeps the new User and shows home', async () => {
    const h = await needingAName();
    h.answers['PATCH /me'] = () => Response.json({ ...NEWCOMER, display_name: 'Ada L.' });

    expect(await h.state().chooseDisplayName('  Ada L. ', 'en')).toBeUndefined();

    expect(h.calls).toEqual([{ route: 'PATCH /me', authorization: `Bearer ${TOKEN}`, body: { display_name: 'Ada L.', language: 'en' } }]);
    expect(h.state()).toMatchObject({ status: 'signedIn', me: { display_name: 'Ada L.' } });
    expect(JSON.parse(h.store.data.get('session.me') ?? '')).toMatchObject({ display_name: 'Ada L.' });
  });

  it('shows "name taken" on a 409 and stays on the step', async () => {
    const h = await needingAName();
    h.answers['PATCH /me'] = () => problem(409, 'conflict');

    expect(await h.state().chooseDisplayName('Ada', 'en')).toEqual({ reason: 'taken' });
    expect(h.state()).toMatchObject({ status: 'needsDisplayName', me: NEWCOMER });
  });

  it.each([
    ['the API fails', () => problem(500, 'internal'), 'internal'],
    ['the API cannot be reached', unreachable, undefined],
  ])('hands back the error when %s', async (_, answer, code) => {
    const h = await needingAName();
    h.answers['PATCH /me'] = answer;

    const refusal = await h.state().chooseDisplayName('Ada', 'en');
    expect(refusal).toEqual({ error: expect.any(ApiError) as unknown });
    expect((refusal as { error: ApiError }).error.code).toBe(code);
    expect(h.state().status).toBe('needsDisplayName');
  });

  it('ends the Session on a 401', async () => {
    const h = await needingAName();
    h.answers['PATCH /me'] = () => problem(401, 'unauthenticated');

    expect(await h.state().chooseDisplayName('Ada', 'en')).toBeUndefined();
    expect(h.state()).toMatchObject({ status: 'signedOut', notice: 'sessionEnded' });
    expect(h.store.data.size).toBe(0);
  });

  it('a name saved after sign-out does not restore the User', async () => {
    const h = await needingAName();
    const held = deferred<Response>();
    h.answers['PATCH /me'] = () => held.promise;
    const choosing = h.state().chooseDisplayName('Ada', 'en');
    await vi.waitFor(() => {
      expect(h.routes()).toContain('PATCH /me');
    });
    await h.state().signOut();
    held.resolve(Response.json(ADA));

    expect(await choosing).toBeUndefined();
    expect(h.state()).toMatchObject({ status: 'signedOut', me: undefined });
    expect(h.store.data.size).toBe(0);
    expect(h.queryClient.getQueryCache().getAll()).toHaveLength(0);
  });

  it('a 401 answering after sign-out does not end the next Session', async () => {
    const h = await needingAName();
    const held = deferred<Response>();
    h.answers['PATCH /me'] = () => held.promise;
    const choosing = h.state().chooseDisplayName('Ada', 'en');
    await vi.waitFor(() => {
      expect(h.routes()).toContain('PATCH /me');
    });
    await h.state().signOut();
    h.answers['GET /me'] = () => Response.json(ADA);
    await h.state().signIn();
    held.resolve(problem(401, 'unauthenticated'));
    await choosing;
    await new Promise((resolve) => setTimeout(resolve, 50));

    expect(h.state()).toMatchObject({ status: 'signedIn', notice: undefined });
    expect(h.store.data.get('session.token')).toBe(NEXT_TOKEN);
  });
});

describe('switching language', () => {
  async function signedIn() {
    const h = harness();
    await h.state().signIn();
    h.calls.length = 0;
    return h;
  }

  const inEnglish = () => Response.json({ ...ADA, language: 'en' });
  const storedLanguage = (h: ReturnType<typeof harness>) => (JSON.parse(h.store.data.get('session.me') ?? '{}') as Partial<Me>).language;

  it('changes Me at once, sends only the language and keeps it for the next launch', async () => {
    const h = await signedIn();
    h.answers['PATCH /me'] = inEnglish;
    const switching = h.state().switchLanguage('en');
    expect(h.state().me?.language).toBe('en');

    expect(await switching).toBe(true);
    expect(h.calls).toEqual([{ route: 'PATCH /me', authorization: `Bearer ${TOKEN}`, body: { language: 'en' } }]);
    expect(h.state().me).toEqual({ ...ADA, language: 'en' });
    expect(storedLanguage(h)).toBe('en');
  });

  it('goes back and says so when it cannot be saved', async () => {
    const h = await signedIn();
    h.answers['PATCH /me'] = unreachable;

    expect(await h.state().switchLanguage('en')).toBe(false);
    expect(h.state()).toMatchObject({ status: 'signedIn', me: { language: 'fr' } });
    expect(storedLanguage(h)).toBe('fr');
  });

  it('ends the Session on a 401, without reporting a failed switch', async () => {
    const h = await signedIn();
    h.answers['PATCH /me'] = () => problem(401, 'unauthenticated');

    expect(await h.state().switchLanguage('en')).toBe(true);
    expect(h.state()).toMatchObject({ status: 'signedOut', notice: 'sessionEnded', me: undefined });
    await vi.waitFor(() => {
      expect(h.store.data.size).toBe(0);
    });
  });

  it('is not undone by a /me asked for before it', async () => {
    const h = await signedIn();
    const held = deferred<Response>();
    h.answers['GET /me'] = () => held.promise;
    h.answers['PATCH /me'] = inEnglish;
    const revalidating = h.state().revalidate();
    await h.state().switchLanguage('en');
    held.resolve(Response.json({ ...ADA, display_name: 'Countess' }));
    await revalidating;

    expect(h.state().me).toEqual({ ...ADA, display_name: 'Countess', language: 'en' });
    expect(storedLanguage(h)).toBe('en');
  });

  it('is not undone by a /me being stored when it is made', async () => {
    const h = await signedIn();
    h.answers['PATCH /me'] = inEnglish;
    const write = deferred<undefined>();
    const set = h.store.set;
    h.store.set = async (key, value) => {
      await write.promise;
      await set(key, value);
    };
    const revalidating = h.state().revalidate();
    await new Promise((resolve) => setTimeout(resolve, 20));
    const switching = h.state().switchLanguage('en');
    write.resolve(undefined);
    await Promise.all([revalidating, switching]);

    expect(h.state().me?.language).toBe('en');
    expect(storedLanguage(h)).toBe('en');
  });

  it('made on another device is picked up at the next /me', async () => {
    const h = await signedIn();
    h.answers['GET /me'] = inEnglish;
    await h.state().revalidate();

    expect(h.state().me?.language).toBe('en');
    expect(storedLanguage(h)).toBe('en');
  });

  it('answering after sign-out changes nothing, and does not hold up the next Session', async () => {
    const h = await signedIn();
    const held = deferred<Response>();
    h.answers['PATCH /me'] = () => held.promise;
    const switching = h.state().switchLanguage('en');
    await vi.waitFor(() => {
      expect(h.routes()).toContain('PATCH /me');
    });
    await h.state().signOut();
    expect(h.store.data.size).toBe(0);
    await h.state().signIn();
    h.answers['PATCH /me'] = inEnglish;
    expect(await h.state().switchLanguage('en')).toBe(true);
    held.resolve(problem(500, 'internal'));

    expect(await switching).toBe(true);
    expect(h.state().me?.language).toBe('en');
  });
});

describe('sign-out', () => {
  it('revokes the Session on the server, clears everything and signs out of Google', async () => {
    const h = harness();
    await h.state().signIn();
    await h.state().signOut();

    expect(h.state()).toMatchObject({ status: 'signedOut', me: undefined, notice: undefined, error: undefined });
    expect(h.calls.at(-1)).toMatchObject({ route: 'POST /auth/logout', authorization: `Bearer ${TOKEN}` });
    expect(h.store.data.size).toBe(0);
    expect(h.queryClient.getQueryCache().getAll()).toHaveLength(0);
    expect(h.google.signOuts).toBe(1);
  });

  it('lets a sign-in made while the server is still answering keep its Session', async () => {
    const google = fakeGoogle();
    const asked: string[] = [];
    const { signIn, signOut } = google;
    google.signIn = () => (asked.push('picker'), signIn());
    google.signOut = () => (asked.push('forget'), signOut());
    const h = harness({ google });
    await h.state().signIn();
    const answered = deferred<Response>();
    h.answers['POST /auth/logout'] = () => answered.promise;
    const signedOut = h.state().signOut();

    await h.state().signIn();
    answered.resolve(new Response(null, { status: 204 }));
    await signedOut;

    expect(h.state().status).toBe('signedIn');
    expect(h.store.data.get('session.token')).toBe(NEXT_TOKEN);
    // The first account is forgotten before the picker opens again, never after.
    expect(asked).toEqual(['picker', 'forget', 'picker']);
  });

  it('keeps the next token when the last one is slow to be deleted', async () => {
    const h = harness();
    await h.state().signIn();
    const deletes = deferred<undefined>();
    const remove = h.store.delete.bind(h.store);
    h.store.delete = async (key) => {
      await deletes.promise;
      await remove(key);
    };
    const signedOut = h.state().signOut();
    const signedIn = h.state().signIn();
    // Long enough for a sign-in that did not wait to have stored its token.
    await new Promise((resolve) => setTimeout(resolve, 20));
    deletes.resolve(undefined);
    await Promise.all([signedOut, signedIn]);

    expect(h.state().status).toBe('signedIn');
    expect(h.store.data.get('session.token')).toBe(NEXT_TOKEN);
  });

  it('still revokes the Session on the server when the stored token cannot be deleted', async () => {
    const h = harness();
    await h.state().signIn();
    h.store.delete = () => Promise.reject(new Error('Keystore unavailable'));
    await h.state().signOut();

    expect(h.state()).toMatchObject({ status: 'signedOut', me: undefined });
    expect(h.calls.at(-1)).toMatchObject({ route: 'POST /auth/logout', authorization: `Bearer ${TOKEN}` });
    expect(h.google.signOuts).toBe(1);
  });

  it.each([
    ['the server cannot be reached', unreachable],
    ['the server already ended the Session (401)', () => problem(401, 'unauthenticated')],
    ['the server fails', () => problem(500, 'internal')],
  ])('still ends signed out locally when %s', async (_, answer) => {
    const h = harness();
    await h.state().signIn();
    h.answers['POST /auth/logout'] = answer;
    await h.state().signOut();

    expect(h.state()).toMatchObject({ status: 'signedOut', notice: undefined });
    expect(h.store.data.size).toBe(0);
    expect(h.google.signOuts).toBe(1);
  });

  it('revokes the Session on the server without waiting for Google', async () => {
    const google = fakeGoogle();
    google.signOut = () => deferred<undefined>().promise;
    const h = harness({ google });
    await h.state().signIn();
    void h.state().signOut();

    await vi.waitFor(() => {
      expect(h.routes()).toContain('POST /auth/logout');
    });
  });

  it('still ends signed out when Google sign-out fails', async () => {
    const google = fakeGoogle();
    google.signOut = () => Promise.reject(new Error('Play services gone'));
    const h = harness({ google });
    await h.state().signIn();
    await h.state().signOut();

    expect(h.state().status).toBe('signedOut');
    expect(h.store.data.size).toBe(0);
  });
});
