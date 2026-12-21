import { useStore } from 'zustand';

import { env } from '@/config';
import { queryClient } from '@/lib/query-client';

import { createGoogleSignIn } from './google';
import { secureStore } from './secure-store';
import { createSession, type SessionState } from './session';

export type { DisplayNameRefusal } from './session';

/** The app's one Session. Screens call its operations: `session.getState().signIn()`. */
export const session = createSession({
  google: createGoogleSignIn(env.googleWebClientId),
  store: secureStore,
  queryClient,
});

export const useSession = <T>(selector: (state: SessionState) => T): T => useStore(session, selector);
