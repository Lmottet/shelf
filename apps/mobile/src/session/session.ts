import type { QueryClient } from '@tanstack/react-query';

import { createStore, type StoreApi } from 'zustand/vanilla';

import { me as fetchMe, googleMobile, logout, updateMe, type Me } from '@shelf/contract';
import {
  ApiError,
  createUnwrap,
  isDisplayNameMissing,
  isDisplayNameTaken,
  meKeys,
  meQueryOptions,
  validateDisplayName,
  type DisplayNameProblem,
} from '@shelf/shared';

import { attachSession } from '@/api';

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
 * `refused`: the API's 401 (not invited, or Google's token was not accepted); `unavailable`: Google
 * or the API could not be reached; `failed`: anything else.
 */
export type SignInError = 'cancelled' | 'refused' | 'unavailable' | 'failed';

/**
 * Why a display name was not saved: a `reason` to show on the field (refused by the shared rules,
 * or `taken` by another User), or any other `error` from the API, for the shared `errors` messages.
 */
export type DisplayNameRefusal = { reason: DisplayNameProblem | 'taken' } | { error: unknown };

export interface SessionState {
  status: SessionStatus;
  /** The signed-in User; set in `needsDisplayName` and `signedIn`. */
  me?: Me;
  /** True while a sign-in runs: the button is disabled. */
  signingIn: boolean;
  error?: SignInError;
  /** Why the User was returned to sign-in without asking to be. */
  notice?: 'sessionEnded';

  /** Reads the stored Session at launch. */
  bootstrap: () => Promise<void>;
  /** Google picker, then the Session exchange, then `/me`. */
  signIn: () => Promise<void>;
  /**
   * Checks the name with the shared rules, then saves it (`PATCH /me`) and shows home. Resolves to
   * why it was not saved, or nothing when it was (or the Session ended meanwhile).
   */
  chooseDisplayName: (input: string) => Promise<DisplayNameRefusal | undefined>;
  /** Revokes the Session on the server (best effort) and always ends signed out locally. */
  signOut: () => Promise<void>;
  /** Re-reads `/me`; this is how a revoked Session is found out. Keeps what is shown when the API is unreachable. */
  revalidate: () => Promise<void>;
  /**
   * Resolves when the background revalidation started by `bootstrap` has finished. Test-only: the
   * app never waits for it, but the harness needs it to assert what that revalidation did.
   */
  settled: () => Promise<void>;
}

export type Session = StoreApi<SessionState>;

export interface SessionDeps {
  google: GoogleSignInPort;
  store: SecureStore;
  queryClient: QueryClient;
}

const TOKEN_KEY = 'session.token';
const ME_KEY = 'session.me';
/** Sign-out never waits longer than this for the server; the Session is gone locally either way. */
const LOGOUT_TIMEOUT_MS = 5000;

/** Calls whose 401 is not "the Session ended": the sign-in refusal, and logout with a revoked token. */
const unwrapQuiet = createUnwrap({ onUnauthorized: () => {} });

/**
 * The one owner of being signed in. The bearer token lives in memory (the contract reads it
 * synchronously on every request) and in secure storage (to survive restarts).
 *
 * There is no silent re-authentication: any 401 on an authenticated call ends the Session.
 * An epoch counter, bumped whenever a Session ends, stops a response that arrives afterwards
 * from restoring the old User or ending a newer Session.
 *
 * Attaches itself to the one API connection (module-global), so the last Session created wins.
 * What a launch shows for each stored state: README, "Session at launch".
 */
export function createSession({ google, store, queryClient }: SessionDeps): Session {
  let token: string | undefined;
  let epoch = 0;
  let pending: Promise<void> = Promise.resolve();

  attachSession({
    token: () => token,
    // Screens' calls: a 401 while holding a token ends the Session; once signed out, it is old news.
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
      if (started !== epoch) return;
      if (!stored) {
        set({ status: 'signedOut' });
        return;
      }
      token = stored;
      if (cached) {
        queryClient.setQueryData(meKeys.detail(), cached);
        show(cached);
        pending = get().revalidate();
        return;
      }
      // Nothing cached: the app cannot show anything without knowing who this is.
      const result = await loadMe(started);
      // Unreachable: keep the stored token (an outage is not a sign-out), so the next launch tries
      // again, but stop sending it: a sign-in from this screen starts a fresh Session.
      if (result === 'unreachable' && started === epoch) {
        token = undefined;
        set({ status: 'signedOut', error: 'unavailable' });
      }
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

    async chooseDisplayName(input) {
      const checked = validateDisplayName(input);
      if (!checked.ok) return { reason: checked.reason };
      const started = epoch;
      let me: Me;
      try {
        me = await unwrapFor(started)(updateMe({ display_name: checked.value }));
      } catch (error) {
        if (started !== epoch || (error instanceof ApiError && error.status === 401)) return undefined;
        return isDisplayNameTaken(error) ? { reason: 'taken' } : { error };
      }
      if (started !== epoch) return undefined;
      if (!(await persist(started, ME_KEY, JSON.stringify(me)))) return undefined;
      queryClient.setQueryData(meKeys.detail(), me);
      void queryClient.invalidateQueries({ queryKey: meKeys.all });
      show(me);
      return undefined;
    },

    signOut: () => endSession(),

    async revalidate() {
      await loadMe(epoch);
    },

    settled: () => pending,
  }));

  /** Returns why sign-in failed, or nothing when it succeeded or was overtaken by the end of the Session. */
  async function signInOnce(started: number): Promise<SignInError | undefined> {
    const picked = await google.signIn();
    if (picked.type === 'cancelled') return 'cancelled';
    if (picked.type === 'error') return picked.reason;

    let issued: string;
    try {
      // No nonce: the free Google sign-in API cannot request one (infra/SETUP.md).
      issued = (await unwrapQuiet(googleMobile({ id_token: picked.idToken }))).token;
    } catch (error) {
      // The legacy Google client reuses the last account without a picker: forget it so the User can choose another.
      await forgetGoogleAccount();
      return exchangeError(error);
    }
    if (started !== epoch) return undefined;

    token = issued;
    if (!(await persist(started, TOKEN_KEY, issued))) return undefined;
    const result = await loadMe(started);
    if (result !== 'unreachable' || started !== epoch) return undefined;
    // Signed in to Shelf, but `/me` failed: give the Session back rather than keep a half sign-in.
    await endSession();
    return 'unavailable';
  }

  /**
   * Fetches `/me` and shows the status it calls for. A 401 ends the Session only if it belongs to
   * the Session that asked (`started`); anything else that fails is 'unreachable'.
   */
  async function loadMe(started: number): Promise<'ok' | 'ended' | 'unreachable'> {
    const unwrap = unwrapFor(started);
    try {
      const me = await queryClient.fetchQuery({ ...meQueryOptions((signal) => unwrap(fetchMe({ signal }))), staleTime: 0, retry: false });
      if (started !== epoch) return 'ended';
      if (!(await persist(started, ME_KEY, JSON.stringify(me)))) return 'ended';
      show(me);
      return 'ok';
    } catch (error) {
      if (started !== epoch || (error instanceof ApiError && error.status === 401)) return 'ended';
      return 'unreachable';
    }
  }

  /** An `unwrap` whose 401 ends the Session only if it is still the one that asked (`started`). */
  function unwrapFor(started: number) {
    return createUnwrap({
      onUnauthorized: () => {
        if (started === epoch) void endSession('sessionEnded');
      },
    });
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

  function show(me: Me) {
    session.setState({ status: isDisplayNameMissing(me) ? 'needsDisplayName' : 'signedIn', me });
  }

  /** Clears everything about the Session at once, then tells the server and Google (best effort). */
  async function endSession(notice?: 'sessionEnded') {
    epoch += 1;
    const ending = token;
    token = undefined;
    queryClient.clear();
    session.setState({ status: 'signedOut', me: undefined, error: undefined, notice });
    await Promise.all([store.delete(TOKEN_KEY), store.delete(ME_KEY)]);
    // The bearer getter is already empty, so the ended token goes in the header itself.
    if (ending && notice === undefined) {
      try {
        await unwrapQuiet(logout({ headers: { Authorization: `Bearer ${ending}` }, signal: AbortSignal.timeout(LOGOUT_TIMEOUT_MS) }));
      } catch {
        // Best effort: the Session is gone from this phone whatever the server said.
      }
    }
    await forgetGoogleAccount();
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
    try {
      const parsed = JSON.parse(raw) as Partial<Me>;
      if (typeof parsed.id === 'string' && typeof parsed.email === 'string' && (parsed.role === 'admin' || parsed.role === 'member')) {
        return parsed as Me;
      }
    } catch {
      // An unreadable entry is the same as none.
    }
    await store.delete(ME_KEY);
    return null;
  }

  return session;
}

function exchangeError(error: unknown): SignInError {
  if (!(error instanceof ApiError)) return 'failed';
  if (error.status === 401) return 'refused';
  if (error.kind === 'network' || error.status === 502) return 'unavailable';
  return 'failed';
}
