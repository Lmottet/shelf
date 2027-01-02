/** The platform's secure storage (Android Keystore). Keys may only use letters, digits, `.`, `-` and `_`. */
export interface SecureStore {
  get: (key: string) => Promise<string | null>;
  set: (key: string, value: string) => Promise<void>;
  delete: (key: string) => Promise<void>;
}

/** What the Google account picker gave back. */
export type GoogleSignInResult =
  | { type: 'success'; idToken: string }
  | { type: 'cancelled' }
  /**
   * `unavailable`: Google could not be reached (no Play services, no network); `failed`: anything else,
   * with its `cause` for the error report.
   */
  | { type: 'error'; reason: 'unavailable' | 'failed'; cause?: unknown };

/** The native Google sign-in, behind a port so tests can script it. */
export interface GoogleSignInPort {
  /** Shows the account picker. Never throws: failures come back as `{ type: 'error' }`. */
  signIn: () => Promise<GoogleSignInResult>;
  /** Forgets the chosen account, so the picker offers every account next time. */
  signOut: () => Promise<void>;
}
