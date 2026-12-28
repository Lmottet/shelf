import { useLayoutEffect } from 'react';

import { getLocales, useLocales } from 'expo-localization';
import { createInstance } from 'i18next';
import { initReactI18next } from 'react-i18next';

import { sharedNamespaces, resources as sharedResources } from '@shelf/shared';

import { useSession } from '@/libs/session';

import { deviceLanguage, languageToShow } from './language';
import { appNamespaces, appStrings } from './strings';

/** Each language holds the shared `domain` and `errors` namespaces plus the app's own. */
export const resources = {
  fr: { ...sharedResources.fr, ...appStrings.fr },
  en: { ...sharedResources.en, ...appStrings.en },
} as const;

const i18n = createInstance();

void i18n.use(initReactI18next).init({
  resources,
  ns: [...sharedNamespaces, ...appNamespaces],
  defaultNS: 'home',
  lng: deviceLanguage(getLocales()[0].languageCode),
  fallbackLng: 'en',
  interpolation: { escapeValue: false },
});

/** Keeps the app in the language `languageToShow` gives, as Me, the phone's or its per-app language changes. */
export function useAppLanguage(): void {
  const languageCode = useLocales()[0].languageCode;
  const language = useSession((s) => languageToShow(s.me, languageCode));
  // Before the screen is drawn, so a launch never flashes the phone's language.
  useLayoutEffect(() => {
    if (i18n.language !== language) void i18n.changeLanguage(language);
  }, [language]);
}

export default i18n;
