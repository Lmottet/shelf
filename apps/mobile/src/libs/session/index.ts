import { useStore } from 'zustand';

import type { Language } from '@shelf/shared';

import { connection } from '@/libs/api';
import { env } from '@/libs/config';
import { queryClient } from '@/libs/query-client';
import { reporting } from '@/libs/report';

import { createGoogleSignIn } from './google';
import { secureStore } from './secure-store';
import { createSession, type SessionState } from './session';

/** The app's one Session; screens read it with {@link useSession} and act through the functions below. */
const session = createSession({
  api: connection,
  google: createGoogleSignIn(env.googleWebClientId),
  store: secureStore,
  queryClient,
  reporting,
});

export const useSession = <T>(selector: (state: SessionState) => T): T => useStore(session, selector);

/** Reads the stored Session at launch (the root layout, once). */
export const bootstrap = () => session.getState().bootstrap();
/** Google picker, then the Session exchange, then `/me`. */
export const signIn = () => session.getState().signIn();
/** Revokes the Session (best effort) and always ends signed out on this phone. */
export const signOut = () => session.getState().signOut();
/** Checks and saves the display name, and the language on screen with it; resolves to why it was not saved, if it was not. */
export const chooseDisplayName = (input: string, language: Language) => session.getState().chooseDisplayName(input, language);
/** Changes the User's language, on screen at once; resolves to false when it could not be saved and changed back. */
export const switchLanguage = (language: Language) => session.getState().switchLanguage(language);
