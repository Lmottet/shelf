import type { GoogleSignInPort, GoogleSignInResult, SecureStore } from '@/libs/session/types';

/** In-memory stand-in for the platform secure store; `data` shows what is stored. */
export function memoryStore(initial: Record<string, string> = {}): SecureStore & { data: Map<string, string> } {
  const data = new Map(Object.entries(initial));
  return {
    data,
    get: (key) => Promise.resolve(data.get(key) ?? null),
    set: (key, value) => {
      data.set(key, value);
      return Promise.resolve();
    },
    delete: (key) => {
      data.delete(key);
      return Promise.resolve();
    },
  };
}

/** Google's account picker, answering with the queued results in order (a success by default). */
export function fakeGoogle(...results: GoogleSignInResult[]): GoogleSignInPort & { signOuts: number; queue: GoogleSignInResult[] } {
  const google = {
    signOuts: 0,
    queue: results,
    signIn: (): Promise<GoogleSignInResult> => Promise.resolve(google.queue.shift() ?? { type: 'success', idToken: 'google-id-token' }),
    signOut: () => {
      google.signOuts += 1;
      return Promise.resolve();
    },
  };
  return google;
}

/** A promise resolved from outside, to hold a response until the test releases it. */
export function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}
