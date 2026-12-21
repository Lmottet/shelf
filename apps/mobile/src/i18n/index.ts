import { useEffect } from 'react';

import { getLocales, useLocales } from 'expo-localization';
import { createInstance } from 'i18next';
import { initReactI18next } from 'react-i18next';

import { sharedNamespaces, resources as sharedResources, type Language } from '@shelf/shared';

import { appNamespaces, appStrings } from './strings';

/** Each language holds the shared `domain` and `errors` namespaces plus the app's own. */
export const resources = {
  en: { ...sharedResources.en, ...appStrings.en },
  fr: { ...sharedResources.fr, ...appStrings.fr },
} as const;

/** The device's language when the app has it, else English (the web app falls back to French, on purpose). */
function deviceLanguage(languageCode: string | null | undefined): Language {
  return languageCode === 'fr' ? 'fr' : 'en';
}

const i18n = createInstance();

void i18n.use(initReactI18next).init({
  resources,
  ns: [...sharedNamespaces, ...appNamespaces],
  defaultNS: 'home',
  lng: deviceLanguage(getLocales()[0]?.languageCode),
  fallbackLng: 'en',
  interpolation: { escapeValue: false },
});

/** Follows a change of the device or per-app language while the app is running. */
export function useDeviceLanguage(): void {
  const languageCode = useLocales()[0]?.languageCode;
  useEffect(() => {
    const next = deviceLanguage(languageCode);
    if (i18n.language !== next) void i18n.changeLanguage(next);
  }, [languageCode]);
}

export default i18n;
