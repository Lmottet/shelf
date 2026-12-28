import * as ExpoSecureStore from 'expo-secure-store';

import type { SecureStore } from './types';

/** The Android Keystore (iOS Keychain) through expo-secure-store. */
export const secureStore: SecureStore = {
  get: (key) => ExpoSecureStore.getItemAsync(key),
  set: (key, value) => ExpoSecureStore.setItemAsync(key, value),
  delete: (key) => ExpoSecureStore.deleteItemAsync(key),
};
