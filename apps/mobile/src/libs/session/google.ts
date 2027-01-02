import { GoogleSignin, isErrorWithCode, statusCodes } from '@react-native-google-signin/google-signin';

import type { GoogleSignInPort, GoogleSignInResult } from './types';

/** Google Play services' CommonStatusCodes, as the Android module reports them. */
const NETWORK_ERROR = '7';

/**
 * The native Google account picker (the library's free "original" API). `webClientId` is the
 * *web* client ID, so the ID token's `aud` is what the API's GOOGLE_MOBILE_AUD expects. The free
 * API takes no nonce (see docs/adr/0010), so none is sent. Not covered by Vitest: checked by hand.
 */
export function createGoogleSignIn(webClientId: string): GoogleSignInPort {
  GoogleSignin.configure({ webClientId });

  return {
    async signIn(): Promise<GoogleSignInResult> {
      try {
        await GoogleSignin.hasPlayServices({ showPlayServicesUpdateDialog: true });
        const response = await GoogleSignin.signIn();
        if (response.type === 'cancelled') return { type: 'cancelled' };
        if (!response.data.idToken) return { type: 'error', reason: 'failed', cause: new Error('Google sign-in gave no ID token') };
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
  if (!isErrorWithCode(error)) return { type: 'error', reason: 'failed', cause: error };
  switch (error.code) {
    case statusCodes.SIGN_IN_CANCELLED:
    case statusCodes.IN_PROGRESS:
      return { type: 'cancelled' };
    case statusCodes.PLAY_SERVICES_NOT_AVAILABLE:
    case NETWORK_ERROR:
      return { type: 'error', reason: 'unavailable' };
    default:
      // DEVELOPER_ERROR (10) among them: the package and signing SHA-1 match no Android OAuth client (infra/SETUP.md).
      return { type: 'error', reason: 'failed', cause: error };
  }
}
