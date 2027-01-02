import type { QueryClient } from '@tanstack/react-query';

import { z } from 'zod';
import { createStore, type StoreApi } from 'zustand/vanilla';

import { getMe, googleMobile, logout, updateMe, type Me } from '@shelf/contract';
import {
  ApiError,
  createLanguageSwitch,
  displayNameRefusal,
  isDisplayNameMissing,
  isUnauthorized,
  languages,
  validateDisplayName,
  type ApiConnection,
  type DisplayNameRefusal,
  type Language,
} from '@shelf/shared';

import type { Reporting } from '@/libs/report/report';

import type { GoogleSignInPort, SecureStore } from './types';

/**
 * - `loading`: launch, until the stored Session is read (and, without a cached Me, checked).
 * - `signedOut`: the sign-in screen.
 * - `needsDisplayName`: signed in, but the User has not chosen a display name yet (#56).
 * - `signedIn`: the app.
 */
export type SessionStatus = 'loading' | 'signedOut' | 'needsDisplayName' | 'signedIn';

/**
 * Why sign-in did not complete; cleared when the User tries again. `cancelled` shows no message.
 * `refused`: the API's 401 (not invited, or Google's token was not accepted); `disabled`: an Admin
 * disabled this User; `unavailable`: Google
 * or the API could not be reached; `failed`: anything else.
 */
export type SignInError = 'cancelled' | 'refused' | 'disabled' | 'unavailable' | 'failed';

export interface SessionState {
  status: SessionStatus;
  /**
   * The signed-in User; set in `needsDisplayName` and `signedIn`. The Session is Me's one owner on
   * this app: screens read it here, never through the query cache.
   */
  me?: Me;
  /** True while a sign-in runs: the button is disabled. */
  signingIn: boolean;
  error?: SignInError;
  /** Why the User was returned to sign-in without asking to be. */
  notice?: 'sessionEnded';

  /**
   * Reads the stored Session at launch. Resolves once the launch status is shown; for a cached
   * User that is at once, and `revalidated` settles when the background `/me` check is done.
   */
  bootstrap: () => Promise<{ revalidated: Promise<void> }>;
  /** Google picker, then the Session exchange, then `/me`. */
  signIn: () => Promise<void>;
  /**
   * Checks the name with the shared rules, then saves it (`PATCH /me`) with the language on screen
   * (Me's is only a default until then) and shows home. Resolves to why it was not saved, or
   * nothing when it was (or the Session ended meanwhile).
   */
  chooseDisplayName: (input: string, language: Language) => Promise<DisplayNameRefusal | undefined>;
  /**
   * Changes Me's language at once, then saves it (`PATCH /me`). Resolves to false when it could not
   * be saved: Me then has the last saved language again.
   */
  switchLanguage: (language: Language) => Promise<boolean>;
  /** Revokes the Session on the server (best effort) and always ends signed out locally. */
  signOut: () => Promise<void>;
  /** Re-reads `/me`; this is how a revoked Session is found out. Keeps what is shown when the API is unreachable. */
  revalidate: () => Promise<void>;
}

export type Session = StoreApi<SessionState>;

export interface SessionDeps {
  /** The app's API connection: the Session attaches its token and its 401 handling to it. */
  api: ApiConnection;
  google: GoogleSignInPort;
  store: SecureStore;
  /** Cleared whenever the Session ends, so the next User sees nothing of this one's. */
  queryClient: QueryClient;
  /** The Session handles its own calls' failures, which no query cache sees: it hands them over here. */
  reporting: Pick<Reporting, 'reportError' | 'identify'>;
}

const TOKEN_KEY = 'session.token';
const ME_KEY = 'session.me';
/** Sign-out never waits longer than this for the server; the Session is gone locally either way. */
const LOGOUT_TIMEOUT_MS = 5000;

/**
 * The one owner of being signed in. The bearer token lives in memory (the contract reads it
 * synchronously on every request) and in secure storage (to survive restarts).
 *
 * There is no silent re-authentication: any 401 on an authenticated call ends the Session.
 * A response that arrives after its Session ended changes nothing: the connection drops its 401
 * (the token is no longer the one it was sent with), and an epoch counter, bumped whenever a
 * Session ends, stops it from restoring the old User.
 *
 * Attaches itself to the API connection it is given, replacing any Session attached before.
 * What a launch shows for each stored state: README, "Session at launch".
 */
export function createSession({ api, google, store, queryClient, reporting }: SessionDeps): Session {
  let token: string | undefined;
  let epoch = 0;
  /** What ended Sessions still have to remove from the phone: a sign-in waits for it. */
  let clearing: Promise<unknown> = Promise.resolve();
  /** The running Session's; replaced when it ends, so a slow save never holds up the next one. */
  let languageSwitch = newLanguageSwitch();
  /** Calls whose 401 is not "the Session ended": the sign-in refusal, and logout with a revoked token. */
  const unwrapQuiet = api.unwrapQuiet;

  api.attachSession({
    token: () => token,
    // Screens' calls and the Session's own: a 401 while holding a token ends the Session.
    onUnauthorized: () => {
      if (token !== undefined) void endSession('sessionEnded');
    },
  });

  const session = createStore<SessionState>((set, get) => ({
    status: 'loading',
    signingIn: false,

    async bootstrap() {
      const started = epoch;
      let stored: string | null;
      let cached: Me | null;
      try {
        stored = await store.get(TOKEN_KEY);
        cached = stored ? await readCachedMe() : null;
      } catch {
        // Unreadable storage (e.g. the Keystore key was invalidated): start over from sign-in.
        await Promise.allSettled([store.delete(TOKEN_KEY), store.delete(ME_KEY)]);
        stored = null;
        cached = null;
      }
      const nothingToRevalidate = { revalidated: Promise.resolve() };
      if (started !== epoch) return nothingToRevalidate;
      if (!stored) {
        set({ status: 'signedOut' });
        return nothingToRevalidate;
      }
      token = stored;
      if (cached) {
        show(cached);
        return { revalidated: get().revalidate() };
      }
      // Nothing cached: the app cannot show anything without knowing who this is.
      const result = await loadMe(started);
      // Unreachable: keep the stored token (an outage is not a sign-out), so the next launch tries
      // again, but stop sending it: a sign-in from this screen starts a fresh Session.
      if (result === 'unreachable' && started === epoch) {
        token = undefined;
        set({ status: 'signedOut', error: 'unavailable' });
      }
      return nothingToRevalidate;
    },

    async signIn() {
      if (get().signingIn) return;
      set({ signingIn: true, error: undefined, notice: undefined });
      const started = epoch;
      try {
        const error = await signInOnce(started);
        if (error) set({ status: 'signedOut', error });
      } finally {
        set({ signingIn: false });
      }
    },

    async chooseDisplayName(input, language) {
      const checked = validateDisplayName(input);
      if (!checked.ok) return { reason: checked.reason };
      const started = epoch;
      let me: Me;
      try {
        me = await api.unwrap(updateMe({ display_name: checked.value, language }));
      } catch (error) {
        if (started !== epoch || isUnauthorized(error)) return undefined;
        reporting.reportError(error);
        return displayNameRefusal(error);
      }
      if (started !== epoch) return undefined;
      if (!(await cacheMe(started, me))) return undefined;
      show(me);
      return undefined;
    },

    async switchLanguage(language) {
      const started = epoch;
      let saved = true;
      try {
        await languageSwitch.switchTo(language);
      } catch (error) {
        // An ended Session has nothing to say about it.
        if (started !== epoch || isUnauthorized(error)) return true;
        reporting.reportError(error);
        saved = false;
      }
      const { me } = get();
      if (started !== epoch || !me) return true;
      await cacheMe(started, me);
      return saved;
    },

    signOut: () => endSession(),

    async revalidate() {
      await loadMe(epoch);
    },
  }));

  /** Returns why sign-in failed, or nothing when it succeeded or was overtaken by the end of the Session. */
  async function signInOnce(started: number): Promise<SignInError | undefined> {
    // A late delete would take the new token, and a late Google sign-out the new account.
    await clearing;
    const picked = await google.signIn();
    if (picked.type === 'cancelled') return 'cancelled';
    if (picked.type === 'error') {
      if (picked.cause !== undefined) reporting.reportError(picked.cause);
      return picked.reason;
    }

    let issued: string;
    try {
      // No nonce: the free Google sign-in API cannot request one (infra/SETUP.md).
      issued = (await unwrapQuiet(googleMobile({ id_token: picked.idToken }))).token;
    } catch (error) {
      // The legacy Google client reuses the last account without a picker: forget it so the User can choose another.
      reporting.reportError(error);
      await forgetGoogleAccount();
      return exchangeError(error);
    }
    if (started !== epoch) return undefined;

    token = issued;
    try {
      if (!(await persist(started, TOKEN_KEY, issued))) return undefined;
    } catch {
      if (started !== epoch) return undefined;
      // The token cannot be kept: give the Session back rather than hold one no restart would find.
      await endSession();
      return 'failed';
    }
    const result = await loadMe(started);
    if (result !== 'unreachable' || started !== epoch) return undefined;
    // Signed in to Shelf, but `/me` failed: give the Session back rather than keep a half sign-in.
    await endSession();
    return 'unavailable';
  }

  /**
   * Fetches `/me` for the Session that asked (`started`) and shows the status it calls for. A 401
   * has ended the Session by the time it lands here; anything else that fails is 'unreachable'.
   */
  async function loadMe(started: number): Promise<'ok' | 'ended' | 'unreachable'> {
    const mayBeOutdated = languageSwitch.watch();
    try {
      const answer = await api.unwrap(getMe());
      if (started !== epoch) return 'ended';
      const shown = session.getState().me;
      const me = shown && mayBeOutdated() ? { ...answer, language: shown.language } : answer;
      if (!(await cacheMe(started, me))) return 'ended';
      // Storing it took a moment: a language switched meanwhile stays.
      const now = session.getState().me;
      show(now && mayBeOutdated() ? { ...me, language: now.language } : me);
      return 'ok';
    } catch (error) {
      if (started !== epoch || isUnauthorized(error)) return 'ended';
      reporting.reportError(error);
      return 'unreachable';
    }
  }

  /**
   * Stores `value` for the Session that asked (`started`). Returns false if that Session ended while
   * the write was pending: its delete may have run first, so what landed after it is removed again.
   */
  async function persist(started: number, key: string, value: string): Promise<boolean> {
    await store.set(key, value);
    if (started === epoch) return true;
    await store.delete(key);
    return false;
  }

  /**
   * `persist` of the cached Me, which only the next launch shows until `/me` answers: a write that
   * fails is reported and changes nothing else.
   */
  async function cacheMe(started: number, me: Me): Promise<boolean> {
    try {
      return await persist(started, ME_KEY, JSON.stringify(me));
    } catch (error) {
      reporting.reportError(error);
      return started === epoch;
    }
  }

  function newLanguageSwitch() {
    const started = epoch;
    return createLanguageSwitch({
      current: () => session.getState().me?.language ?? 'fr',
      show: (language) => {
        const { me } = session.getState();
        if (started === epoch && me) session.setState({ me: { ...me, language } });
      },
      save: (language) => api.unwrap(updateMe({ language })),
    });
  }

  function show(me: Me) {
    session.setState({ status: isDisplayNameMissing(me) ? 'needsDisplayName' : 'signedIn', me });
  }

  /** Clears everything about the Session at once, then the phone's storage, then tells the server; Google is forgotten alongside. */
  async function endSession(notice?: 'sessionEnded') {
    epoch += 1;
    languageSwitch = newLanguageSwitch();
    const ending = token;
    token = undefined;
    queryClient.clear();
    session.setState({ status: 'signedOut', me: undefined, error: undefined, notice });
    // Settled, not all: a failed delete must not stop the logout below.
    const deleted = Promise.allSettled([store.delete(TOKEN_KEY), store.delete(ME_KEY)]);
    clearing = Promise.allSettled([clearing, deleted, forgetGoogleAccount()]);
    // Google is not waited for here: it must not hold the token's revocation back.
    await deleted;
    // The bearer getter is already empty, so the ended token goes in the header itself.
    if (ending && notice === undefined) {
      try {
        await unwrapQuiet(logout({ headers: { Authorization: `Bearer ${ending}` }, signal: AbortSignal.timeout(LOGOUT_TIMEOUT_MS) }));
      } catch (error) {
        // Best effort: the Session is gone from this phone whatever the server said.
        reporting.reportError(error);
      }
    }
    await clearing;
  }

  async function forgetGoogleAccount() {
    try {
      await google.signOut();
    } catch {
      // Only affects which account the picker preselects next time.
    }
  }

  async function readCachedMe(): Promise<Me | null> {
    const raw = await store.get(ME_KEY);
    if (!raw) return null;
    const cached = cachedMeSchema.safeParse(parseJson(raw));
    if (cached.success) return cached.data;
    // An unreadable entry, or one from an older app version, is the same as none.
    await store.delete(ME_KEY);
    return null;
  }

  // Error reports name the User, and only by UUID.
  session.subscribe(({ me }) => {
    reporting.identify(me?.id);
  });

  return session;
}

/** What a cached Me must hold to be shown before `/me` answers; `/me` then replaces it. */
const cachedMeSchema = z.object({
  id: z.string(),
  email: z.string(),
  role: z.enum(['admin', 'member']),
  display_name: z.string().nullish(),
  google_name: z.string().nullish(),
  // Absent from a Me cached before it had one: the User stays signed in offline.
  language: z.enum(languages).default('fr'),
  organiser: z.boolean().default(false),
}) satisfies z.ZodType<Me>;

function parseJson(raw: string): unknown {
  try {
    return JSON.parse(raw);
  } catch {
    return undefined;
  }
}

function exchangeError(error: unknown): SignInError {
  if (!(error instanceof ApiError)) return 'failed';
  if (error.status === 401) return 'refused';
  if (error.code === 'user_disabled') return 'disabled';
  // 502: the API cannot reach Google. 503: it has no database connection, or is still waking up.
  if (error.kind === 'network' || error.status === 502 || error.status === 503) return 'unavailable';
  return 'failed';
}
