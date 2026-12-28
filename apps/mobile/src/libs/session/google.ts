import { GoogleSignin, isErrorWithCode, statusCodes } from '@react-native-google-signin/google-signin';

import type { GoogleSignInPort, GoogleSignInResult } from './types';

/** Google Play services' CommonStatusCodes, as the Android module reports them. */
const NETWORK_ERROR = '7';
const DEVELOPER_ERROR = '10';

/**
 * The native Google account picker (the library's free "original" API). `webClientId` is the
 * *web* client ID, so the ID token's `aud` is what the API's GOOGLE_MOBILE_AUD expects. The free
 * API takes no nonce (see infra/SETUP.md), so none is sent. Not covered by Vitest: checked by hand.
 */
export function createGoogleSignIn(webClientId: string): GoogleSignInPort {
  GoogleSignin.configure({ webClientId });

  return {
    async signIn(): Promise<GoogleSignInResult> {
      try {
        await GoogleSignin.hasPlayServices({ showPlayServicesUpdateDialog: true });
        const response = await GoogleSignin.signIn();
        if (response.type === 'cancelled') return { type: 'cancelled' };
        if (!response.data.idToken) return { type: 'error', reason: 'failed' };
        return { type: 'success', idToken: response.data.idToken };
      } catch (error) {
        return failure(error);
      }
    },
    async signOut() {
      await GoogleSignin.signOut();
    },
  };
}

function failure(error: unknown): GoogleSignInResult {
  if (!isErrorWithCode(error)) return { type: 'error', reason: 'failed' };
  switch (error.code) {
    case statusCodes.SIGN_IN_CANCELLED:
    case statusCodes.IN_PROGRESS:
      return { type: 'cancelled' };
    case statusCodes.PLAY_SERVICES_NOT_AVAILABLE:
    case NETWORK_ERROR:
      return { type: 'error', reason: 'unavailable' };
    case DEVELOPER_ERROR:
      // The app's package and signing SHA-1 match no Android OAuth client: see infra/SETUP.md.
      console.error('Google sign-in DEVELOPER_ERROR: no Android OAuth client matches this package and signing key.');
      return { type: 'error', reason: 'failed' };
    default:
      return { type: 'error', reason: 'failed' };
  }
}
